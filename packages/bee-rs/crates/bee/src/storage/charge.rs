use serde_json::{json, Value};
use std::collections::HashSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

pub(crate) const ENTRY_CHARGE: u64 = 4096;

#[derive(Debug, Clone, Default)]
pub(crate) struct Usage {
    pub(crate) files: u64,
    pub(crate) logical_bytes: u64,
    pub(crate) charge: u64,
    pub(crate) unreadable: Vec<PathBuf>,
}

impl Usage {
    pub(crate) fn add(&mut self, other: &Usage) {
        self.files += other.files;
        self.logical_bytes += other.logical_bytes;
        self.charge += other.charge;
        self.unreadable.extend(other.unreadable.iter().cloned());
    }

    pub(crate) fn json(&self) -> Value {
        json!({
            "files": self.files,
            "logical_bytes": self.logical_bytes,
            "physical_estimate": "not measured",
            "freed": "not measured",
            "charge": self.charge,
            "incomplete": !self.unreadable.is_empty(),
            "unreadable": self.unreadable.iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>(),
        })
    }
}

#[cfg(unix)]
pub(crate) fn device(meta: &std::fs::Metadata) -> u64 {
    std::os::unix::fs::MetadataExt::dev(meta)
}

#[cfg(not(unix))]
pub(crate) fn device(_meta: &std::fs::Metadata) -> u64 {
    0
}

#[cfg(unix)]
fn blocks_and_inode(meta: &std::fs::Metadata) -> (u64, Option<(u64, u64)>) {
    use std::os::unix::fs::MetadataExt;
    let shared = !meta.is_dir() && meta.nlink() > 1;
    (meta.blocks() * 512, shared.then(|| (meta.dev(), meta.ino())))
}

#[cfg(not(unix))]
fn blocks_and_inode(meta: &std::fs::Metadata) -> (u64, Option<(u64, u64)>) {
    (meta.len().div_ceil(ENTRY_CHARGE) * ENTRY_CHARGE, None)
}

pub(crate) fn measure(top: &Path, seen: &mut HashSet<(u64, u64)>) -> Usage {
    let mut usage = Usage::default();
    let Ok(top_meta) = std::fs::symlink_metadata(top) else { return usage };
    let mut open = vec![(top.to_path_buf(), top_meta.clone())];
    while let Some((path, meta)) = open.pop() {
        let (blocks, inode) = blocks_and_inode(&meta);
        let first = inode.is_none_or(|inode| seen.insert(inode));
        usage.charge += if first { blocks.max(ENTRY_CHARGE) } else { ENTRY_CHARGE };
        if !meta.is_dir() {
            usage.files += 1;
            usage.logical_bytes += if first { meta.len() } else { 0 };
            continue;
        }
        if device(&meta) != device(&top_meta) {
            usage.unreadable.push(path);
            continue;
        }
        let listing = match std::fs::read_dir(&path) {
            Ok(listing) => listing,
            Err(e) => {
                if e.kind() != ErrorKind::NotFound {
                    usage.unreadable.push(path);
                }
                continue;
            }
        };
        for entry in listing {
            match entry.and_then(|entry| Ok((entry.path(), std::fs::symlink_metadata(entry.path())?))) {
                Ok(found) => open.push(found),
                Err(e) if e.kind() == ErrorKind::NotFound => {}
                Err(_) => usage.unreadable.push(path.clone()),
            }
        }
    }
    usage
}
