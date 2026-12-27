use crate::storage::reclaim::Actor;
use crate::storage::shared::lock;
use crate::storage::{audit, Limits, Store};
use serde_json::json;
use std::fs::{self, File};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const TURNING: [&str; 7] = [
    "compaction.jsonl",
    "contention.jsonl",
    "dispatch.jsonl",
    "errors.jsonl",
    "hooks.jsonl",
    "timings.jsonl",
    "tools.jsonl",
];

const LOCK_FILE: &str = ".turn.lock";
const LOCK_WAIT: Duration = Duration::from_secs(2);
const LOCK_PAUSE: Duration = Duration::from_millis(5);

fn root_of_turning_log(file: &Path) -> Option<&Path> {
    let name = file.file_name()?.to_str()?;
    let logs = file.parent()?;
    let bee = logs.parent()?;
    let named = TURNING.contains(&name) && logs.file_name()? == "logs" && bee.file_name()? == ".bee";
    if named { bee.parent() } else { None }
}

fn old_copy(file: &Path, age: u64) -> PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(format!(".{age}"));
    PathBuf::from(name)
}

fn hold(file: &Path, create: bool) -> Option<File> {
    let path = file.with_file_name(LOCK_FILE);
    let until = Instant::now() + LOCK_WAIT;
    loop {
        match lock(&path, create) {
            Ok(held) => return Some(held),
            Err(e) if e.kind() == ErrorKind::WouldBlock && Instant::now() < until => std::thread::sleep(LOCK_PAUSE),
            Err(_) => return None,
        }
    }
}

fn is_full(file: &Path, incoming: u64, limit: u64) -> bool {
    fs::metadata(file).is_ok_and(|meta| meta.len() > 0 && meta.len().saturating_add(incoming) > limit)
}

fn turn(file: &Path, copies: u64) -> std::io::Result<()> {
    if copies == 0 {
        return fs::remove_file(file);
    }
    for age in (1..copies).rev() {
        match fs::rename(old_copy(file, age), old_copy(file, age + 1)) {
            Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    fs::rename(file, old_copy(file, 1))
}

fn would_drop(file: &Path, copies: u64) -> bool {
    copies == 0 || (1..=copies).all(|age| !fs::symlink_metadata(old_copy(file, age)).is_err_and(|e| e.kind() == ErrorKind::NotFound))
}

fn turn_allowed(root: &Path, file: &Path, incoming: u64, limits: &Limits, actor: &Actor) -> bool {
    let refused = || would_drop(file, limits.log_copies) && !actor.may_remove();
    if refused() {
        return false;
    }
    let Some(_held) = hold(file, true) else { return false };
    if !is_full(file, incoming, limits.log_bytes) || refused() {
        return false;
    }
    let dropped = would_drop(file, limits.log_copies).then(|| {
        let oldest = if limits.log_copies == 0 { file.to_path_buf() } else { old_copy(file, limits.log_copies) };
        (fs::metadata(&oldest).map_or(0, |meta| meta.len()), oldest)
    });
    if turn(file, limits.log_copies).is_err() {
        return false;
    }
    if let Some((bytes, oldest)) = dropped {
        let detail = json!({"path": oldest.to_string_lossy(), "files": 1, "bytes": bytes});
        let _ = audit::append(&Store::of(root), None, actor, "removed", "log turn", detail);
    }
    true
}

pub(crate) fn turn_if_full(file: &Path, incoming: u64) {
    let Some(root) = root_of_turning_log(file) else { return };
    let limits = Limits::read(&[root]);
    if is_full(file, incoming, limits.log_bytes) {
        turn_allowed(root, file, incoming, &limits, &Actor::current());
    }
}

pub(crate) struct Dropping {
    pub(crate) file: PathBuf,
    pub(crate) bytes: u64,
    pub(crate) limit: u64,
}

pub(crate) fn dropping(root: &Path) -> Vec<Dropping> {
    let limits = Limits::read(&[root]);
    TURNING
        .iter()
        .map(|name| root.join(".bee").join("logs").join(name))
        .filter(|file| is_full(file, 0, limits.log_bytes) && would_drop(file, limits.log_copies))
        .map(|file| Dropping { bytes: fs::metadata(&file).map_or(0, |meta| meta.len()), limit: limits.log_bytes, file })
        .collect()
}

pub(crate) fn turn_dropping(root: &Path, file: &Path, actor: &Actor) -> bool {
    turn_allowed(root, file, 0, &Limits::read(&[root]), actor)
}

pub(crate) fn owner_command(root: &Path) -> String {
    format!("cd '{}' && bee storage clean --apply", root.to_string_lossy().replace('\'', "'\\''"))
}

pub(crate) fn read(file: &Path) -> std::io::Result<Vec<u8>> {
    if root_of_turning_log(file).is_none() {
        return fs::read(file);
    }
    let held = hold(file, false);
    let seen = oldest_first(file);
    if held.is_none() && file.with_file_name(LOCK_FILE).exists() {
        let _held = hold(file, false);
        return oldest_first(file);
    }
    seen
}

fn oldest_first(file: &Path) -> std::io::Result<Vec<u8>> {
    let copies = (1..=Limits::default().log_copies).rev().map(|age| old_copy(file, age));
    let mut all = Vec::new();
    let mut found = false;
    for part in copies.chain([file.to_path_buf()]) {
        match fs::read(&part) {
            Ok(bytes) => {
                if all.last().is_some_and(|last| *last != b'\n') {
                    all.push(b'\n');
                }
                all.extend(bytes);
                found = true;
            }
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }
    if found { Ok(all) } else { Err(ErrorKind::NotFound.into()) }
}
