use serde::Deserialize;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub(crate) struct Proc {
    pub(crate) pid: i32,
    pub(crate) start: String,
}

#[cfg(target_os = "linux")]
fn identity(pid: i32) -> Option<String> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let mut fields = stat.rsplit_once(')')?.1.split_whitespace();
    if fields.next()? == "Z" {
        return None;
    }
    fields.nth(18).map(str::to_string)
}

#[cfg(not(target_os = "linux"))]
fn identity(pid: i32) -> Option<String> {
    let out = std::process::Command::new("/bin/ps").args(["-o", "stat=,lstart=", "-p", &pid.to_string()]).output().ok()?;
    let text = String::from_utf8(out.stdout).ok()?;
    let (state, start) = text.trim().split_once(char::is_whitespace)?;
    (!state.starts_with('Z')).then(|| start.trim().to_string())
}

#[cfg(target_os = "linux")]
pub(crate) fn resident_kb(pid: i32) -> u64 {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).unwrap_or_default();
    status
        .lines()
        .find_map(|l| l.strip_prefix("VmRSS:"))
        .and_then(|l| l.split_whitespace().next()?.parse().ok())
        .unwrap_or(0)
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn resident_kb(pid: i32) -> u64 {
    std::process::Command::new("/bin/ps")
        .args(["-o", "rss=", "-p", &pid.to_string()])
        .output()
        .ok()
        .and_then(|out| String::from_utf8_lossy(&out.stdout).trim().parse().ok())
        .unwrap_or(0)
}

impl Proc {
    pub(crate) fn of(pid: i32) -> Option<Proc> {
        identity(pid).map(|start| Proc { pid, start })
    }

    pub(crate) fn alive(&self) -> bool {
        self.pid > 1 && identity(self.pid).as_deref() == Some(self.start.as_str())
    }

    fn signal(&self, number: i32) {
        if !self.alive() {
            return;
        }
        // SAFETY: getpgid, getpgrp, killpg and kill take plain integers and touch no memory.
        unsafe {
            let group = libc::getpgid(self.pid);
            if group > 1 && group != libc::getpgrp() {
                libc::killpg(group, number);
            } else {
                libc::kill(self.pid, number);
            }
        }
    }
}

pub(crate) fn gone_within(processes: &[Proc], limit: Duration) -> bool {
    let until = Instant::now() + limit;
    loop {
        if !processes.iter().any(Proc::alive) {
            return true;
        }
        if Instant::now() >= until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

pub(crate) fn end(processes: &[Proc]) {
    for process in processes {
        process.signal(libc::SIGTERM);
    }
    if gone_within(processes, Duration::from_secs(2)) {
        return;
    }
    for process in processes {
        process.signal(libc::SIGKILL);
    }
    gone_within(processes, Duration::from_secs(1));
}
