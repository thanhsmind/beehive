use crate::verbs::verdict::{digest, git, History};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

type Stamp = (u64, Option<SystemTime>, u32, u64);

#[derive(Default)]
pub(super) struct Snapshotter {
    memo: HashMap<PathBuf, (Stamp, String)>,
}

#[cfg(unix)]
fn stamp(meta: &std::fs::Metadata) -> (Stamp, &'static str) {
    use std::os::unix::fs::MetadataExt;
    let mode = if meta.mode() & 0o111 == 0 { "100644" } else { "100755" };
    let changed = (meta.ctime() as u64).wrapping_mul(1_000_000_000).wrapping_add(meta.ctime_nsec() as u64);
    ((meta.len(), meta.modified().ok(), meta.mode(), changed), mode)
}

#[cfg(not(unix))]
fn stamp(meta: &std::fs::Metadata) -> (Stamp, &'static str) {
    ((meta.len(), meta.modified().ok(), 0, 0), "100644")
}

fn listed(root: &Path, args: &[&str]) -> Result<Vec<String>, String> {
    let out = git(root, History::AsShown, args).ok_or_else(|| format!("git {} failed in {}", args.join(" "), root.display()))?;
    Ok(out.split(|b| *b == 0).filter(|p| !p.is_empty()).map(|p| String::from_utf8_lossy(p).into_owned()).collect())
}

fn counts(path: &str) -> bool {
    !path.starts_with(".bee/") || path.starts_with(".bee/verify/")
}

impl Snapshotter {
    pub(super) fn take(&mut self, root: &Path) -> Result<String, String> {
        let files: BTreeSet<String> = listed(root, &["ls-files", "-z", "--cached", "--others", "--exclude-standard"])?.into_iter().filter(|p| counts(p)).collect();
        let mut all = String::new();
        for path in files {
            let full = root.join(&path);
            let Ok(meta) = std::fs::symlink_metadata(&full) else { continue };
            let (mode, id) = if meta.is_symlink() {
                let target = std::fs::read_link(&full).map_err(|e| format!("cannot read the link {path}: {e}"))?;
                ("120000", digest(target.to_string_lossy().as_bytes()))
            } else if meta.is_dir() {
                let head = git(&full, History::AsShown, &["rev-parse", "HEAD"]).map(|out| String::from_utf8_lossy(&out).trim().to_string()).unwrap_or_default();
                ("160000", format!("{head}{}", self.take(&full).unwrap_or_default()))
            } else {
                let (now, mode) = stamp(&meta);
                let id = match self.memo.get(&full) {
                    Some((was, id)) if *was == now => id.clone(),
                    _ => {
                        let id = digest(&std::fs::read(&full).map_err(|e| format!("cannot read {path}: {e}"))?);
                        self.memo.insert(full, (now, id.clone()));
                        id
                    }
                };
                (mode, id)
            };
            all.push_str(&format!("{mode} {id} {path}\0"));
        }
        Ok(digest(all.as_bytes()))
    }
}

pub(super) fn dirty(root: &Path) -> Result<Vec<String>, String> {
    let prefix = git(root, History::AsShown, &["rev-parse", "--show-prefix"]).map(|out| String::from_utf8_lossy(&out).trim().to_string()).unwrap_or_default();
    let entries = listed(root, &["status", "--porcelain", "-z", "--untracked-files=all", "--no-renames"])?;
    Ok(entries
        .iter()
        .filter_map(|entry| entry.get(3..))
        .filter(|path| match path.strip_prefix(prefix.as_str()) {
            Some(own) => own == ".bee/config.json" || counts(own),
            None => !path.starts_with(".bee/"),
        })
        .map(str::to_string)
        .collect())
}
