use std::fs::File;
use std::path::Path;
use std::process::{Child, ExitStatus};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const SAMPLE_GAP: Duration = Duration::from_millis(100);
#[cfg(unix)]
const GONE_WAIT: Duration = Duration::from_secs(2);
const POLL_GAP: Duration = Duration::from_millis(20);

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

static INTERRUPTED: AtomicBool = AtomicBool::new(false);

#[cfg(unix)]
extern "C" fn interrupted_by(_signal: libc::c_int) {
    INTERRUPTED.store(true, Ordering::SeqCst);
}

pub(crate) fn interrupted() -> bool {
    INTERRUPTED.load(Ordering::SeqCst)
}

#[cfg(unix)]
pub(crate) struct Signals(Vec<(libc::c_int, libc::sighandler_t)>);

#[cfg(unix)]
impl Signals {
    pub(crate) fn watch() -> Signals {
        INTERRUPTED.store(false, Ordering::SeqCst);
        let handler = interrupted_by as extern "C" fn(libc::c_int) as libc::sighandler_t;
        // SAFETY: the handler only stores to an atomic, which is async-signal-safe, and Drop restores what was there.
        Signals([libc::SIGINT, libc::SIGTERM, libc::SIGHUP].into_iter().map(|s| (s, unsafe { libc::signal(s, handler) })).collect())
    }
}

#[cfg(unix)]
impl Drop for Signals {
    fn drop(&mut self) {
        for (signal, before) in &self.0 {
            // SAFETY: `before` is the disposition that libc::signal returned for this same signal.
            unsafe { libc::signal(*signal, *before) };
        }
    }
}

#[cfg(not(unix))]
pub(crate) struct Signals;

#[cfg(not(unix))]
impl Signals {
    pub(crate) fn watch() -> Signals {
        INTERRUPTED.store(false, Ordering::SeqCst);
        Signals
    }
}

#[cfg(target_os = "linux")]
fn parents() -> Vec<(u32, u32)> {
    let Ok(listing) = std::fs::read_dir("/proc") else { return Vec::new() };
    listing
        .flatten()
        .filter_map(|entry| {
            let pid = entry.file_name().to_str()?.parse::<u32>().ok()?;
            let stat = std::fs::read(entry.path().join("stat")).ok()?;
            let rest = String::from_utf8_lossy(stat.get(stat.iter().rposition(|byte| *byte == b')')? + 1..)?).into_owned();
            Some((pid, rest.split_whitespace().nth(1)?.parse().ok()?))
        })
        .collect()
}

#[cfg(all(unix, not(target_os = "linux")))]
fn parents() -> Vec<(u32, u32)> {
    let Ok(out) = std::process::Command::new("ps").args(["-A", "-o", "pid=", "-o", "ppid="]).stdin(std::process::Stdio::null()).output() else { return Vec::new() };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            Some((words.next()?.parse().ok()?, words.next()?.parse().ok()?))
        })
        .collect()
}

#[cfg(unix)]
fn signal_one(pid: u32, signal: libc::c_int) {
    if let Some(pid) = i32::try_from(pid).ok().filter(|pid| *pid > 1) {
        // SAFETY: kill takes plain integers, and a pid above 1 names one process, never a group or all processes.
        unsafe { libc::kill(pid, signal) };
    }
}

#[cfg(unix)]
fn freeze_tree(root: u32) -> Vec<u32> {
    signal_one(root, libc::SIGSTOP);
    let mut frozen = vec![root];
    loop {
        let known = frozen.len();
        for (pid, parent) in parents() {
            if pid != std::process::id() && !frozen.contains(&pid) && frozen.contains(&parent) {
                signal_one(pid, libc::SIGSTOP);
                frozen.push(pid);
            }
        }
        if frozen.len() == known {
            return frozen;
        }
    }
}

#[cfg(unix)]
fn gone(pid: u32) -> bool {
    #[cfg(target_os = "linux")]
    {
        std::fs::read_to_string(format!("/proc/{pid}/stat")).map_or(true, |stat| stat.rsplit_once(')').is_some_and(|(_, rest)| rest.trim_start().starts_with(['Z', 'X'])))
    }
    #[cfg(not(target_os = "linux"))]
    {
        // SAFETY: signal 0 sends nothing and only asks whether the process is there.
        i32::try_from(pid).map_or(true, |pid| unsafe { libc::kill(pid, 0) } != 0)
    }
}

#[cfg(unix)]
fn stop_tree(child: &mut Child) {
    let tree = freeze_tree(child.id());
    kill_group(child.id());
    for pid in &tree {
        signal_one(*pid, libc::SIGKILL);
    }
    let began = Instant::now();
    while began.elapsed() < GONE_WAIT && !tree.iter().all(|pid| gone(*pid)) {
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[cfg(not(unix))]
fn stop_tree(child: &mut Child) {
    let _ = child.kill();
}

pub(crate) fn wait_or_stop<T>(child: &mut Child, mut stop: impl FnMut() -> Option<T>) -> std::io::Result<(ExitStatus, Option<T>)> {
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok((status, None));
        }
        if let Some(why) = stop() {
            stop_tree(child);
            return Ok((child.wait()?, Some(why)));
        }
        std::thread::sleep(POLL_GAP);
    }
}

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
