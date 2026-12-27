use super::model::Reason;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

pub(crate) const FILE_LIMIT: u64 = 2 * 1024 * 1024;
pub(crate) const GIT_LIMIT: Duration = Duration::from_secs(10);

pub(crate) const INPUT_SILENCE: Duration = Duration::from_secs(10);

#[cfg(unix)]
pub(crate) fn input(limit: u64, silence: Duration) -> (Vec<u8>, bool) {
    let mut held = Vec::new();
    let mut chunk = [0u8; 16 * 1024];
    let wait = i32::try_from(silence.as_millis()).unwrap_or(i32::MAX);
    while (held.len() as u64) < limit {
        let mut ready = libc::pollfd { fd: 0, events: libc::POLLIN, revents: 0 };
        // SAFETY: poll reads and writes the one pollfd that the count names.
        if unsafe { libc::poll(&mut ready, 1, wait) } == 0 {
            return (held, false);
        }
        // SAFETY: read writes at most the length of the buffer into it.
        let count = unsafe { libc::read(0, chunk.as_mut_ptr().cast(), chunk.len()) };
        match usize::try_from(count) {
            Ok(0) | Err(_) => break,
            Ok(count) => held.extend_from_slice(&chunk[..count]),
        }
    }
    held.truncate(usize::try_from(limit).unwrap_or(usize::MAX));
    (held, true)
}

#[derive(Clone, Copy)]
pub(crate) enum Git {
    Hung,
    Failed,
}

impl Git {
    pub(crate) fn or(self, failed: Reason) -> Reason {
        match self {
            Git::Hung => Reason::GitHung,
            Git::Failed => failed,
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

pub(crate) struct Running {
    child: Child,
    out: Receiver<Vec<u8>>,
}

impl Running {
    pub(crate) fn of(command: &mut Command) -> Option<Running> {
        let mut child = command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
        let mut pipe = child.stdout.take()?;
        let (sent, out) = channel();
        std::thread::spawn(move || {
            let mut held = Vec::new();
            if pipe.read_to_end(&mut held).is_ok() {
                let _ = sent.send(held);
            }
        });
        Some(Running { child, out })
    }

    pub(crate) fn within(mut self, limit: Duration) -> Option<(Option<i32>, Vec<u8>)> {
        let until = Instant::now() + limit;
        let out = self.out.recv_timeout(limit).ok();
        while matches!(self.child.try_wait(), Ok(None)) && out.is_some() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(1));
        }
        match (out, self.child.try_wait()) {
            (Some(out), Ok(Some(status))) => Some((status.code(), out)),
            _ => None,
        }
    }
}

pub(crate) fn git(dir: &Path, args: &[&str]) -> Result<Vec<u8>, Git> {
    let running = Running::of(Command::new("git").current_dir(dir).args(args)).ok_or(Git::Failed)?;
    let (code, out) = running.within(GIT_LIMIT).ok_or(Git::Hung)?;
    match code {
        Some(0) => Ok(out),
        _ => Err(Git::Failed),
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Root(PathBuf);

impl Root {
    pub(crate) fn of(cwd: &Path) -> Result<Root, Reason> {
        let out = git(cwd, &["rev-parse", "--show-toplevel"]).map_err(|lost| lost.or(Reason::NoGit))?;
        let top = String::from_utf8(out).map_err(|_| Reason::NoGit)?;
        Path::new(top.trim_end_matches('\n')).canonicalize().map(Root).map_err(|_| Reason::NoGit)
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

    pub(crate) fn everything(&self) -> Result<HashSet<String>, Reason> {
        Ok(self.listed(&[])?.into_iter().collect())
    }

    pub(crate) fn tracked_but_ignored_holds(&self, name: &str) -> bool {
        let out = git(&self.0, &["ls-files", "-z", "--cached", "--ignored", "--exclude-standard"]).unwrap_or_default();
        let ignored: Vec<&str> = out.split(|b| *b == 0).filter(|p| !p.is_empty()).filter_map(|p| std::str::from_utf8(p).ok()).collect();
        if ignored.is_empty() {
            return false;
        }
        let mut args = vec!["--literal-pathspecs", "grep", "-q", "-I", "-w", "-F", "-e", name, "--"];
        args.extend(ignored);
        git(&self.0, &args).is_ok()
    }

    pub(crate) fn listed(&self, specs: &[&str]) -> Result<Vec<String>, Reason> {
        let mut args = vec!["ls-files", "-z", "--cached", "--others", "--exclude-standard", "--"];
        args.extend_from_slice(specs);
        let out = git(&self.0, &args).map_err(|lost| lost.or(Reason::NotListed))?;
        Ok(out.split(|b| *b == 0)
            .filter(|p| !p.is_empty())
            .filter_map(|p| String::from_utf8(p.to_vec()).ok())
            .collect())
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

pub(crate) fn way_up(root: &Root, cwd: &Path) -> String {
    let real = cwd.canonicalize().ok();
    let below = real.as_deref().and_then(|real| crate::path_identity::strip_root_lexical(real, root.path()));
    "../".repeat(below.map_or(0, |below| below.components().count()))
}

pub(crate) fn readable(root: &Root, cwd: &Path, argument: &str) -> Option<String> {
    let (full, relative) = inside(root, cwd, argument).ok()?;
    full.is_file().then_some(relative)
}

pub(crate) fn question(root: &Root, cwd: &Path, argument: &str) -> Result<RepoFile, Reason> {
    let (full, relative) = inside(root, cwd, argument)?;
    let spec = format!(":(literal){relative}");
    if !full.is_file() || !root.listed(&[&spec])?.contains(&relative) {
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

#[cfg(target_os = "linux")]
fn opened_path(file: &std::fs::File) -> Option<PathBuf> {
    use std::os::fd::AsRawFd;
    std::fs::read_link(format!("/proc/self/fd/{}", file.as_raw_fd())).ok()
}

#[cfg(target_os = "macos")]
fn opened_path(file: &std::fs::File) -> Option<PathBuf> {
    use std::os::fd::AsRawFd;
    use std::os::unix::ffi::OsStrExt;
    let mut held = [0u8; libc::PATH_MAX as usize];
    // SAFETY: F_GETPATH writes a path of at most PATH_MAX bytes into the buffer, which has that size.
    if unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETPATH, held.as_mut_ptr()) } == -1 {
        return None;
    }
    let path = std::ffi::CStr::from_bytes_until_nul(&held).ok()?;
    Some(PathBuf::from(std::ffi::OsStr::from_bytes(path.to_bytes())))
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn opened_path(_: &std::fs::File) -> Option<PathBuf> {
    None
}

impl RepoFile {
    pub(crate) fn relative(&self) -> &str {
        &self.relative
    }

    pub(crate) fn read(&self) -> Result<Content, Reason> {
        let file = open(&self.full).map_err(|_| Reason::ContentChanged)?;
        let meta = file.metadata().map_err(|_| Reason::ContentChanged)?;
        if !meta.is_file() || opened_path(&file).as_deref() != Some(self.full.as_path()) {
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
