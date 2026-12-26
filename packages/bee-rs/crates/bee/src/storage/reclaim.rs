use super::charge::device;
use super::limits::FAILED_RUN_HOURS;
use super::record::{stamp, Held, Outcome, Record, State, DATA, KEPT, LOCK_FILE};
use super::store::plain_folder;
use super::{audit, shared, Feature, KeepPath, Refusal, Store};
use chrono::{DateTime, Duration, Utc};
use serde_json::{json, Value};
use std::io::{ErrorKind, IsTerminal};
use std::path::{Path, PathBuf};

const HOST_FILE: &str = "/etc/beehive/storage.json";
const MANAGED_POLICY: [&str; 2] = ["/etc/claude-code/CLAUDE.md", "/etc/claude-code/managed-settings.json"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Actor {
    Person,
    Agent(&'static str),
    Unattended,
}

impl Actor {
    pub(crate) fn current() -> Actor {
        let agent = crate::verbs::team_profiles::AGENT_ENV_VARS.into_iter().find(|var| std::env::var_os(var).is_some_and(|v| !v.is_empty()));
        match agent {
            Some(var) => Actor::Agent(var),
            None if std::io::stdin().is_terminal() => Actor::Person,
            None => Actor::Unattended,
        }
    }

    pub(crate) fn name(&self) -> String {
        match self {
            Actor::Person => "person".to_string(),
            Actor::Agent(var) => format!("agent ({var})"),
            Actor::Unattended => "unattended (no terminal)".to_string(),
        }
    }

    pub(crate) fn may_remove(&self) -> bool {
        *self == Actor::Person || host_answer().0
    }
}

pub(crate) fn host_answer() -> (bool, String) {
    match std::fs::read(HOST_FILE) {
        Ok(raw) => {
            let answer = serde_json::from_slice::<Value>(&raw).ok().and_then(|v| v.get("agent_reclaim").and_then(Value::as_bool));
            answer.map_or_else(|| (false, format!("{HOST_FILE} gives no boolean agent_reclaim")), |a| (a, HOST_FILE.to_string()))
        }
        Err(e) if e.kind() == ErrorKind::NotFound => match MANAGED_POLICY.iter().find(|p| Path::new(p).exists()) {
            Some(policy) => (false, format!("the host has a managed agent policy, {policy}")),
            None => (true, "the host has no managed agent policy".to_string()),
        },
        Err(e) => (false, format!("{HOST_FILE} cannot be read: {e}")),
    }
}

pub(crate) fn owner_command(record: &Record) -> String {
    let checkout = record.checkout.to_string_lossy().replace('\'', "'\\''");
    format!("cd '{checkout}' && bee storage clean --run {} --apply", record.run_id)
}

pub(crate) enum Found {
    Live(Record),
    Ended(Held, State),
    Unexplained(Refusal),
}

pub(crate) fn settle(store: &Store, checkout: &Path, dir: &Path) -> Found {
    let record = match Record::read(store, checkout, dir) {
        Ok(record) => record,
        Err(why) => return Found::Unexplained(why),
    };
    let lock = dir.join(LOCK_FILE);
    let unexplained = |why: String| Found::Unexplained(Refusal::new("no_lock", format!("{}: {why}", lock.display())));
    if !std::fs::symlink_metadata(&lock).is_ok_and(|m| m.is_file()) {
        return unexplained("the lock file is missing or is not a plain file".to_string());
    }
    let file = match shared::lock(&lock, false) {
        Ok(file) => file,
        Err(e) if e.kind() == ErrorKind::WouldBlock => return Found::Live(record),
        Err(e) => return unexplained(format!("bee cannot lock it: {e}")),
    };
    let held = Held::new(record, file);
    match State::read(dir) {
        Ok(Some(state)) => Found::Ended(held, state),
        Ok(None) => {
            let mut state = State::ended(Outcome::Crashed, held.record.now(), None);
            state.keep_problems = keep(&held.record);
            match state.write(dir) {
                Ok(()) => Found::Ended(held, state),
                Err(e) => unexplained(format!("bee cannot write the end of the run: {e}")),
            }
        }
        Err(why) => Found::Unexplained(why),
    }
}

fn walk_plain(top: &Path, parts: &[&str]) -> Result<Option<PathBuf>, String> {
    let top_meta = std::fs::symlink_metadata(top).map_err(|e| e.to_string())?;
    let mut path = top.to_path_buf();
    for (index, part) in parts.iter().enumerate() {
        path.push(part);
        let meta = match std::fs::symlink_metadata(&path) {
            Ok(meta) => meta,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.to_string()),
        };
        if meta.is_symlink() {
            return Err("it passes through a link".to_string());
        }
        if device(&meta) != device(&top_meta) {
            return Err("it crosses a mount".to_string());
        }
        if index + 1 < parts.len() && !meta.is_dir() {
            return Ok(None);
        }
    }
    Ok(Some(path))
}

fn move_kept(dir: &Path, path: &KeepPath) -> Result<(), String> {
    let (data, kept) = (dir.join(DATA), dir.join(KEPT));
    plain_folder(&data).and_then(|()| plain_folder(&kept)).map_err(|why| why.message)?;
    let parts: Vec<&str> = path.as_str().split('/').collect();
    let arrived = walk_plain(&kept, &parts)?.is_some();
    let Some(source) = walk_plain(&data, &parts)? else {
        return if arrived { Ok(()) } else { Err("the run did not make it".to_string()) };
    };
    if arrived {
        return Err("kept/ already has this path".to_string());
    }
    let target = kept.join(path.as_str());
    let parent = target.parent().unwrap_or(&kept);
    std::fs::create_dir_all(parent).and_then(|()| std::fs::rename(&source, &target)).map_err(|e| e.to_string())
}

pub(crate) fn keep(record: &Record) -> Vec<String> {
    let mut paths = record.keep.clone();
    paths.sort();
    let mut done: Vec<KeepPath> = Vec::new();
    let mut problems = Vec::new();
    for path in paths {
        if done.iter().any(|outer| Path::new(path.as_str()).starts_with(outer.as_str())) {
            continue;
        }
        match move_kept(&record.dir(), &path) {
            Ok(()) => done.push(path),
            Err(why) => problems.push(format!("{}: {why}", path.as_str())),
        }
    }
    problems
}

pub(crate) fn free_at(state: &State) -> DateTime<Utc> {
    if state.free_at_once { state.ended_at } else { state.ended_at + Duration::hours(FAILED_RUN_HOURS as i64) }
}

pub(crate) fn has_data(record: &Record) -> bool {
    std::fs::symlink_metadata(record.dir().join(DATA)).is_ok()
}

#[derive(Debug, Default)]
struct Removal {
    files: u64,
    logical_bytes: u64,
    left: Vec<String>,
}

#[cfg(unix)]
fn account(meta: &std::fs::Metadata) -> u32 {
    std::os::unix::fs::MetadataExt::uid(meta)
}

#[cfg(not(unix))]
fn account(_meta: &std::fs::Metadata) -> u32 {
    0
}

#[cfg(unix)]
fn is_device(meta: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::FileTypeExt;
    meta.file_type().is_block_device() || meta.file_type().is_char_device()
}

#[cfg(not(unix))]
fn is_device(_meta: &std::fs::Metadata) -> bool {
    false
}

fn mount_points() -> Vec<PathBuf> {
    let table = std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default();
    table
        .lines()
        .filter_map(|line| line.split(' ').nth(4))
        .map(|field| PathBuf::from(field.replace("\\040", " ").replace("\\011", "\t").replace("\\012", "\n").replace("\\134", "\\")))
        .collect()
}

fn remove_entry_by_entry(data: &Path, top: &std::fs::Metadata) -> Removal {
    let mounts = mount_points();
    let mut removal = Removal::default();
    let mut open = vec![(data.to_path_buf(), false)];
    while let Some((path, emptied)) = open.pop() {
        let mut leave = |why: String| removal.left.push(format!("{}: {why}", path.display()));
        let meta = match std::fs::symlink_metadata(&path) {
            Ok(meta) => meta,
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Err(e) => {
                leave(e.to_string());
                continue;
            }
        };
        if device(&meta) != device(top) || mounts.contains(&path) {
            leave("a mount".to_string());
        } else if account(&meta) != account(top) {
            leave("another account owns it".to_string());
        } else if is_device(&meta) {
            leave("a device node".to_string());
        } else if !meta.is_dir() {
            match std::fs::remove_file(&path) {
                Ok(()) => {
                    removal.files += 1;
                    removal.logical_bytes += meta.len();
                }
                Err(e) => leave(e.to_string()),
            }
        } else if emptied {
            if let Err(e) = std::fs::remove_dir(&path)
                && e.kind() != ErrorKind::DirectoryNotEmpty
            {
                leave(e.to_string());
            }
        } else {
            match std::fs::read_dir(&path).and_then(|listing| listing.map(|e| e.map(|e| (e.path(), false))).collect::<std::io::Result<Vec<_>>>()) {
                Ok(children) => {
                    open.push((path, true));
                    open.extend(children);
                }
                Err(e) => leave(e.to_string()),
            }
        }
    }
    removal
}

pub(crate) enum Freed {
    Nothing,
    Removed(Value),
    WaitsForOwner(String),
}

fn removable(store: &Store, held: &Held) -> Result<(PathBuf, std::fs::Metadata), Refusal> {
    let dir = held.record.dir();
    let now = Record::read(store, &held.record.checkout, &dir)?;
    if now.keep != held.record.keep || now.started_at != held.record.started_at || now.test_clock != held.record.test_clock {
        return Err(Refusal::new("not_owner", format!("the owner record of run {} was changed", now.run_id)));
    }
    if !held.still_holds() {
        return Err(Refusal::new("no_lock", format!("the lock file of run {} was changed", now.run_id)));
    }
    let data = dir.join(DATA);
    plain_folder(&data)?;
    let unreadable = |e: std::io::Error| Refusal::new("unreadable", format!("bee cannot read {}: {e}", data.display()));
    let (top, run) = (std::fs::symlink_metadata(&data).map_err(unreadable)?, std::fs::symlink_metadata(&dir).map_err(unreadable)?);
    if device(&top) != device(&run) || mount_points().contains(&data) || dunce::canonicalize(&data).map_err(unreadable)? != data {
        return Err(Refusal::new("outside_root", format!("{} is a mount or leaves the run folder", data.display())));
    }
    Ok((data, top))
}

pub(crate) fn free(store: &Store, held: &Held, state: &mut State, actor: &Actor, reason: &str) -> Result<Freed, Refusal> {
    let dir = held.record.dir();
    if !has_data(&held.record) {
        return Ok(Freed::Nothing);
    }
    let failed = |e: std::io::Error| Refusal::new("degraded", format!("bee cannot write the record of run {}: {e}", held.record.run_id));
    let checked = removable(store, held);
    if let Err(why) = &checked {
        audit::append(store, Some(&held.record), actor, "refused", why.kind, json!({"asked_for": reason, "why": why.message})).map_err(failed)?;
    }
    let (data, top) = checked?;
    if !actor.may_remove() {
        let command = owner_command(&held.record);
        state.waits_for_owner = true;
        state.write(&dir).map_err(failed)?;
        audit::append(store, Some(&held.record), actor, "refused", "waits_for_owner", json!({"asked_for": reason, "command": command})).map_err(failed)?;
        return Ok(Freed::WaitsForOwner(command));
    }
    let removal = remove_entry_by_entry(&data, &top);
    state.waits_for_owner = false;
    state.left = removal.left.clone();
    state.data_freed_at = removal.left.is_empty().then(|| stamp(held.record.now()));
    state.write(&dir).map_err(failed)?;
    let detail = json!({"files": removal.files, "bytes": removal.logical_bytes, "left": removal.left});
    audit::append(store, Some(&held.record), actor, "removed", reason, detail.clone()).map_err(failed)?;
    Ok(Freed::Removed(detail))
}

#[derive(Default)]
pub(crate) struct Sweep {
    pub(crate) runs: Vec<Value>,
    pub(crate) waits: usize,
    pub(crate) refused: usize,
}

pub(crate) fn sweep(store: &Store, features: &[Feature], only: Option<&str>, apply: bool, actor: &Actor) -> Sweep {
    let mut sweep = Sweep::default();
    for feature in features {
        for (checkout, dir) in store.run_dirs(feature) {
            let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if only.is_some_and(|only| only != name) {
                continue;
            }
            let path = dir.to_string_lossy().into_owned();
            let row = match settle(store, &checkout, &dir) {
                Found::Unexplained(why) => {
                    sweep.refused += 1;
                    json!({"run_id": name, "path": path, "decision": "kept", "kind": why.kind, "reason": why.message})
                }
                Found::Live(_) => {
                    sweep.refused += usize::from(only.is_some());
                    json!({"run_id": name, "path": path, "decision": "kept", "kind": "live", "reason": "the lock of the run is held"})
                }
                Found::Ended(held, mut state) => {
                    if !has_data(&held.record) {
                        continue;
                    }
                    let due = held.record.now() >= free_at(&state);
                    let reason = if only.is_some() && !due { "a named run" } else if state.free_at_once { "passed" } else { "24 hours after the end" };
                    let mut row = json!({"run_id": name, "path": path, "result": state.outcome.as_str(), "free_at": stamp(free_at(&state))});
                    if held.record.test_clock {
                        row["test_clock"] = json!(true);
                    }
                    if !due && only.is_none() {
                        row["decision"] = json!("kept");
                        row["reason"] = json!("the 24 hours did not end");
                    } else if !apply && let Err(why) = removable(store, &held) {
                        sweep.refused += 1;
                        row["decision"] = json!("kept");
                        row["kind"] = json!(why.kind);
                        row["reason"] = json!(why.message);
                    } else if !apply {
                        row["decision"] = json!("would remove");
                        row["reason"] = json!(reason);
                        if !actor.may_remove() {
                            sweep.waits += 1;
                            row["decision"] = json!("waits_for_owner");
                            row["command"] = json!(owner_command(&held.record));
                        }
                    } else {
                        match free(store, &held, &mut state, actor, reason) {
                            Ok(Freed::Nothing) => continue,
                            Ok(Freed::Removed(detail)) => {
                                row["decision"] = json!("removed");
                                row["removed"] = detail;
                            }
                            Ok(Freed::WaitsForOwner(command)) => {
                                sweep.waits += 1;
                                row["decision"] = json!("waits_for_owner");
                                row["command"] = json!(command);
                            }
                            Err(why) => {
                                sweep.refused += 1;
                                row["decision"] = json!("kept");
                                row["kind"] = json!(why.kind);
                                row["reason"] = json!(why.message);
                            }
                        }
                    }
                    row
                }
            };
            sweep.runs.push(row);
        }
    }
    sweep
}
