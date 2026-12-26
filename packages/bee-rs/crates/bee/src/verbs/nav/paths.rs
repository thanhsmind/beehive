use super::model::Reason;
use crate::verbs::verdict::{git, History};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

pub(crate) const FILE_LIMIT: u64 = 2 * 1024 * 1024;

#[derive(Clone, Debug)]
pub(crate) struct Root(PathBuf);

impl Root {
    pub(crate) fn of(cwd: &Path) -> Option<Root> {
        let out = git(cwd, History::AsShown, &["rev-parse", "--show-toplevel"])?;
        let top = String::from_utf8(out).ok()?;
        Path::new(top.trim_end_matches('\n')).canonicalize().ok().map(Root)
    }

    pub(crate) fn path(&self) -> &Path {
        &self.0
    }

    pub(crate) fn text(&self) -> Option<&str> {
        self.0.to_str()
    }

    pub(crate) fn member(&self, listed: &HashSet<String>, relative: &str) -> Option<RepoFile> {
        if !listed.contains(relative) {
            return None;
        }
        let full = self.0.join(relative);
        (full.canonicalize().ok()? == full && full.is_file()).then(|| RepoFile { relative: relative.to_string(), full })
    }

    pub(crate) fn everything(&self) -> HashSet<String> {
        self.listed(&[]).into_iter().collect()
    }

    pub(crate) fn listed(&self, specs: &[&str]) -> Vec<String> {
        let mut args = vec!["ls-files", "-z", "--cached", "--others", "--exclude-standard", "--"];
        args.extend_from_slice(specs);
        let out = git(&self.0, History::AsShown, &args).unwrap_or_default();
        out.split(|b| *b == 0)
            .filter(|p| !p.is_empty())
            .filter_map(|p| String::from_utf8(p.to_vec()).ok())
            .collect()
    }
}

#[derive(Clone, Debug)]
pub(crate) struct RepoFile {
    relative: String,
    full: PathBuf,
}

pub(crate) struct Content {
    pub(crate) text: String,
    pub(crate) digest: String,
}

impl Content {
    pub(crate) fn version(&self) -> String {
        self.digest.chars().take(16).collect()
    }
}

pub(crate) fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

pub(crate) fn inside(root: &Root, cwd: &Path, argument: &str) -> Result<(PathBuf, String), Reason> {
    let joined = cwd.join(argument);
    let full = match joined.canonicalize() {
        Ok(full) => full,
        Err(_) if lexical(&joined).starts_with(root.path()) => return Err(Reason::NotListed),
        Err(_) => return Err(Reason::OutsideRoot),
    };
    let relative = crate::path_identity::strip_root_lexical(&full, root.path()).ok_or(Reason::OutsideRoot)?;
    let relative = relative.to_str().ok_or(Reason::NotListed)?.to_string();
    Ok((full, relative))
}

pub(crate) fn readable(root: &Root, cwd: &Path, argument: &str) -> Option<String> {
    let (full, relative) = inside(root, cwd, argument).ok()?;
    full.is_file().then_some(relative)
}

pub(crate) fn question(root: &Root, cwd: &Path, argument: &str) -> Result<RepoFile, Reason> {
    let (full, relative) = inside(root, cwd, argument)?;
    let spec = format!(":(literal){relative}");
    if !full.is_file() || !root.listed(&[&spec]).contains(&relative) {
        return Err(Reason::NotListed);
    }
    Ok(RepoFile { relative, full })
}

fn open(path: &Path) -> std::io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    options.open(path)
}

impl RepoFile {
    pub(crate) fn relative(&self) -> &str {
        &self.relative
    }

    pub(crate) fn read(&self) -> Result<Content, Reason> {
        let file = open(&self.full).map_err(|_| Reason::ContentChanged)?;
        let meta = file.metadata().map_err(|_| Reason::ContentChanged)?;
        if !meta.is_file() || self.full.canonicalize().ok().as_deref() != Some(self.full.as_path()) {
            return Err(Reason::ContentChanged);
        }
        let mut bytes = Vec::new();
        file.take(FILE_LIMIT + 1).read_to_end(&mut bytes).map_err(|_| Reason::ContentChanged)?;
        if bytes.len() as u64 > FILE_LIMIT {
            return Err(Reason::FileTooLarge);
        }
        let digest = digest(&bytes);
        let text = String::from_utf8(bytes).map_err(|_| Reason::Encoding)?;
        Ok(Content { text, digest })
    }
}
