use std::fs::File;
use std::path::Path;
use std::time::{Duration, Instant};

const SAMPLE_GAP: Duration = Duration::from_millis(100);

pub(crate) fn lock(path: &Path, create: bool) -> std::io::Result<File> {
    let file = File::options().write(true).create(create).truncate(false).open(path)?;
    file.try_lock()?;
    Ok(file)
}

#[cfg(unix)]
pub(crate) fn kill_group(pid: u32) {
    // SAFETY: kill takes plain integers; a negative pid names the process group that the caller made for its own child.
    unsafe { libc::kill(-(pid as i32), libc::SIGKILL) };
}

#[cfg(not(unix))]
pub(crate) fn kill_group(_pid: u32) {}

pub(crate) struct Pace {
    next: Instant,
}

impl Pace {
    pub(crate) fn new() -> Pace {
        Pace { next: Instant::now() }
    }

    pub(crate) fn due(&self) -> bool {
        Instant::now() >= self.next
    }

    pub(crate) fn ran(&mut self, began: Instant) {
        self.next = Instant::now() + SAMPLE_GAP.max(began.elapsed() * 10);
    }
}
