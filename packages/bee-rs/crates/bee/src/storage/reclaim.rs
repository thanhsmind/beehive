use super::charge::device;
use super::limits::FAILED_RUN_HOURS;
use super::record::{stamp, Held, Outcome, Record, State, TempPath, DATA, KEPT, LOCK_FILE};
use super::store::plain_folder;
use super::{audit, shared, Feature, KeepPath, Refusal, Store};
use chrono::{DateTime, Duration, Utc};
use serde_json::{json, Value};
use std::io::{ErrorKind, IsTerminal};
use std::path::{Path, PathBuf};

const REMOVAL_PROVED: bool = false;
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
    answer_of(std::fs::read(HOST_FILE))
}

fn answer_of(host_file: std::io::Result<Vec<u8>>) -> (bool, String) {
    match host_file {
        Ok(raw) => {
            let answer = serde_json::from_slice::<Value>(&raw).ok().and_then(|v| v.get("agent_reclaim").and_then(Value::as_bool));
            answer.map_or_else(|| (false, format!("{HOST_FILE} gives no boolean agent_reclaim")), |a| (a, HOST_FILE.to_string()))
        }
        Err(e) if e.kind() == ErrorKind::NotFound && !REMOVAL_PROVED => {
            (false, format!("there is no {HOST_FILE}, and a real removal has no proof yet, so bee removes nothing by itself"))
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
pub(crate) struct Removal {
    pub(crate) files: u64,
    pub(crate) logical_bytes: u64,
    pub(crate) left: Vec<String>,
}

pub(crate) fn remove_folder(folder: &Path) -> std::io::Result<Removal> {
    plain_folder(folder).map_err(|why| std::io::Error::other(why.message))?;
    let above = folder.parent().ok_or_else(|| std::io::Error::other("the folder has no parent"))?;
    let (top, parent) = (std::fs::symlink_metadata(folder)?, std::fs::symlink_metadata(above)?);
    Ok(remove_entry_by_entry(folder, &top, &parent))
}

fn mount_points() -> Vec<PathBuf> {
    let table = std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default();
    table
        .lines()
        .filter_map(|line| line.split(' ').nth(4))
        .map(|field| PathBuf::from(field.replace("\\040", " ").replace("\\011", "\t").replace("\\012", "\n").replace("\\134", "\\")))
        .collect()
}

#[cfg(unix)]
mod handle {
    use std::ffi::{CStr, CString, OsStr};
    use std::fs::File;
    use std::io::{Error, ErrorKind, Result};
    use std::os::fd::{AsRawFd, FromRawFd, IntoRawFd};
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::MetadataExt;
    use std::path::Path;

    #[derive(Debug, Clone, Copy)]
    pub(super) struct Seen {
        pub(super) device: u64,
        pub(super) inode: u64,
        pub(super) account: u32,
        pub(super) folder: bool,
        pub(super) device_node: bool,
        pub(super) len: u64,
    }

    pub(super) fn name(text: &OsStr) -> Result<CString> {
        CString::new(text.as_bytes()).map_err(|_| Error::new(ErrorKind::InvalidInput, "a name with a zero byte"))
    }

    pub(super) fn path_of(name: &CStr) -> &Path {
        Path::new(OsStr::from_bytes(name.to_bytes()))
    }

    fn at(parent: Option<&File>) -> libc::c_int {
        parent.map_or(libc::AT_FDCWD, |dir| dir.as_raw_fd())
    }

    #[allow(clippy::unnecessary_cast)]
    pub(super) fn look(parent: &File, name: &CStr) -> Result<Seen> {
        let mut found = std::mem::MaybeUninit::<libc::stat>::uninit();
        // SAFETY: the handle is open, the name ends with a zero byte and `found` has room for one stat.
        if unsafe { libc::fstatat(parent.as_raw_fd(), name.as_ptr(), found.as_mut_ptr(), libc::AT_SYMLINK_NOFOLLOW) } != 0 {
            return Err(Error::last_os_error());
        }
        // SAFETY: fstatat returned 0, so it filled `found`.
        let found = unsafe { found.assume_init() };
        let kind = found.st_mode & libc::S_IFMT;
        Ok(Seen {
            device: found.st_dev as u64,
            inode: found.st_ino as u64,
            account: found.st_uid,
            folder: kind == libc::S_IFDIR,
            device_node: kind == libc::S_IFBLK || kind == libc::S_IFCHR,
            len: found.st_size as u64,
        })
    }

    pub(super) fn open_dir(parent: Option<&File>, name: &CStr, expected: (u64, u64)) -> Result<File> {
        let flags = libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC;
        // SAFETY: the parent handle is open or is AT_FDCWD, and the name ends with a zero byte.
        let fd = unsafe { libc::openat(at(parent), name.as_ptr(), flags) };
        if fd < 0 {
            return Err(Error::other(format!("it is a link or is no folder now: {}", Error::last_os_error())));
        }
        // SAFETY: openat returned a new handle that nothing else owns.
        let dir = unsafe { File::from_raw_fd(fd) };
        let meta = dir.metadata()?;
        if (meta.dev(), meta.ino()) != expected {
            return Err(Error::other("another folder took its place after the check"));
        }
        Ok(dir)
    }

    pub(super) fn names(dir: &File) -> Result<Vec<CString>> {
        let fd = dir.try_clone()?.into_raw_fd();
        // SAFETY: `fd` is an open folder handle that fdopendir takes over.
        let stream = unsafe { libc::fdopendir(fd) };
        if stream.is_null() {
            let error = Error::last_os_error();
            // SAFETY: fdopendir failed, so `fd` is still ours to close.
            unsafe { libc::close(fd) };
            return Err(error);
        }
        let mut found = Vec::new();
        loop {
            // SAFETY: `stream` is open until closedir below.
            let entry = unsafe { libc::readdir(stream) };
            if entry.is_null() {
                break;
            }
            // SAFETY: readdir gave an entry whose name ends with a zero byte and stays valid until the next call.
            let name = unsafe { CStr::from_ptr((*entry).d_name.as_ptr()) };
            if name.to_bytes() != b"." && name.to_bytes() != b".." {
                found.push(name.to_owned());
            }
        }
        // SAFETY: `stream` came from fdopendir and is closed one time.
        unsafe { libc::closedir(stream) };
        Ok(found)
    }

    pub(super) fn unlink(parent: &File, name: &CStr, folder: bool) -> Result<()> {
        let flags = if folder { libc::AT_REMOVEDIR } else { 0 };
        // SAFETY: the handle is open and the name ends with a zero byte.
        if unsafe { libc::unlinkat(parent.as_raw_fd(), name.as_ptr(), flags) } != 0 {
            return Err(Error::last_os_error());
        }
        Ok(())
    }
}

#[cfg(unix)]
fn remove_entry_by_entry(data: &Path, top: &std::fs::Metadata, run: &std::fs::Metadata) -> Removal {
    use std::ffi::CString;
    use std::os::unix::fs::MetadataExt;

    struct Frame {
        dir: std::fs::File,
        path: PathBuf,
        name: CString,
        pending: Vec<CString>,
        noted: usize,
    }

    let mounts = mount_points();
    let mut removal = Removal::default();
    let opened = || -> std::io::Result<(std::fs::File, Frame)> {
        let parts = (data.parent(), data.file_name());
        let (Some(run_dir), Some(leaf)) = parts else { return Err(std::io::Error::other("data/ has no parent")) };
        let run_dir = handle::open_dir(None, &handle::name(run_dir.as_os_str())?, (run.dev(), run.ino()))?;
        let name = handle::name(leaf)?;
        let dir = handle::open_dir(Some(&run_dir), &name, (top.dev(), top.ino()))?;
        let pending = handle::names(&dir)?;
        Ok((run_dir, Frame { dir, path: data.to_path_buf(), name, pending, noted: 0 }))
    };
    let (run_dir, first) = match opened() {
        Ok(found) => found,
        Err(e) => {
            removal.left.push(format!("{}: {e}", data.display()));
            return removal;
        }
    };
    let mut stack = vec![first];
    while let Some(frame) = stack.last_mut() {
        let Some(name) = frame.pending.pop() else {
            let Some(done) = stack.pop() else { break };
            let parent = stack.last().map_or(&run_dir, |frame| &frame.dir);
            match handle::unlink(parent, &done.name, true) {
                Err(e) if e.kind() == ErrorKind::NotFound => {}
                Err(e) if e.kind() == ErrorKind::DirectoryNotEmpty && removal.left.len() > done.noted => {}
                Err(e) => removal.left.push(format!("{}: {e}", done.path.display())),
                Ok(()) => {}
            }
            continue;
        };
        let path = frame.path.join(handle::path_of(&name));
        let noted = removal.left.len();
        let mut leave = |why: String| removal.left.push(format!("{}: {why}", path.display()));
        let seen = match handle::look(&frame.dir, &name) {
            Ok(seen) => seen,
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Err(e) => {
                leave(e.to_string());
                continue;
            }
        };
        if seen.device != top.dev() || mounts.contains(&path) {
            leave("a mount".to_string());
        } else if seen.account != top.uid() {
            leave("another account owns it".to_string());
        } else if seen.device_node {
            leave("a device node".to_string());
        } else if !seen.folder {
            match handle::unlink(&frame.dir, &name, false) {
                Ok(()) => {
                    removal.files += 1;
                    removal.logical_bytes += seen.len;
                }
                Err(e) => leave(e.to_string()),
            }
        } else {
            match handle::open_dir(Some(&frame.dir), &name, (seen.device, seen.inode)).and_then(|dir| handle::names(&dir).map(|pending| (dir, pending))) {
                Ok((dir, pending)) => stack.push(Frame { dir, path, name, pending, noted }),
                Err(e) => leave(e.to_string()),
            }
        }
    }
    removal
}

#[cfg(not(unix))]
fn parents_are_plain(data: &Path, path: &Path) -> bool {
    path.ancestors().skip(1).take_while(|dir| dir.starts_with(data)).all(|dir| plain_folder(dir).is_ok())
}

#[cfg(not(unix))]
fn remove_entry_by_entry(data: &Path, top: &std::fs::Metadata, _run: &std::fs::Metadata) -> Removal {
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
        if device(&meta) != device(top) {
            leave("a mount".to_string());
        } else if !parents_are_plain(data, &path) {
            leave("a parent folder is a link now".to_string());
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

#[cfg(target_os = "linux")]
pub(crate) fn users(run_dir: &Path, with_lock: bool) -> Vec<u32> {
    use std::os::unix::ffi::OsStrExt;
    let (data, lock) = (run_dir.join(DATA), run_dir.join(LOCK_FILE));
    let inside = |path: &Path| path.starts_with(&data) || (with_lock && path == lock);
    let uses = |process: &Path| {
        let linked = |link: PathBuf| std::fs::read_link(link).is_ok_and(|to| inside(&to));
        linked(process.join("cwd"))
            || linked(process.join("root"))
            || std::fs::read_dir(process.join("fd")).is_ok_and(|fds| fds.flatten().any(|fd| linked(fd.path())))
            || std::fs::read(process.join("environ")).is_ok_and(|all| {
                all.split(|byte| *byte == 0)
                    .filter_map(|pair| pair.strip_prefix(b"BEE_RUN_DIR="))
                    .any(|value| Path::new(std::ffi::OsStr::from_bytes(value)).starts_with(&data))
            })
    };
    let Ok(listing) = std::fs::read_dir("/proc") else { return Vec::new() };
    let mut found: Vec<u32> = listing
        .flatten()
        .filter_map(|entry| Some((entry.file_name().to_str()?.parse::<u32>().ok()?, entry.path())))
        .filter(|(pid, process)| *pid != std::process::id() && uses(process))
        .map(|(pid, _)| pid)
        .collect();
    found.sort_unstable();
    found
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn users(_run_dir: &Path, _with_lock: bool) -> Vec<u32> {
    Vec::new()
}

pub(crate) fn named(pids: &[u32]) -> String {
    pids.iter().map(|pid| format!("process {pid}")).collect::<Vec<_>>().join(", ")
}

pub(crate) fn in_use(record: &Record, lock_held_elsewhere: bool) -> Option<Refusal> {
    let pids = users(&record.dir(), lock_held_elsewhere);
    if pids.is_empty() && !lock_held_elsewhere {
        return None;
    }
    let who = if pids.is_empty() { "a process that bee cannot see".to_string() } else { named(&pids) };
    Some(Refusal::new("in_use", format!("run {} is still used by {who}; bee keeps data/ and does not stop it", record.run_id)))
}

pub(crate) fn drop_temp_link(record: &Record) {
    if let Some(TempPath::Short(link)) = &record.temp
        && std::fs::read_link(link).is_ok_and(|to| to == record.long_temp())
    {
        let _ = std::fs::remove_file(link);
    }
}

#[cfg(unix)]
#[allow(clippy::unnecessary_cast)]
fn free_bytes(path: &Path) -> Option<u64> {
    let path = handle::name(path.as_os_str()).ok()?;
    let mut found = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: the path ends with a zero byte and `found` has room for one statvfs.
    if unsafe { libc::statvfs(path.as_ptr(), found.as_mut_ptr()) } != 0 {
        return None;
    }
    // SAFETY: statvfs returned 0, so it filled `found`.
    let found = unsafe { found.assume_init() };
    Some(found.f_bavail as u64 * found.f_frsize as u64)
}

#[cfg(not(unix))]
fn free_bytes(_path: &Path) -> Option<u64> {
    None
}

fn measured(bytes: Option<u64>) -> Value {
    bytes.map_or_else(|| json!("not measured"), |bytes| json!(bytes))
}

pub(crate) enum Freed {
    Nothing,
    Removed(Value),
    WaitsForOwner(String),
}

fn removable(store: &Store, held: &Held) -> Result<(PathBuf, std::fs::Metadata, std::fs::Metadata), Refusal> {
    let dir = held.record.dir();
    let now = Record::read(store, &held.record.checkout, &dir)?;
    if now.keep != held.record.keep || now.started_at != held.record.started_at || now.test_clock != held.record.test_clock || now.temp != held.record.temp {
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
    match in_use(&held.record, false) {
        Some(why) => Err(why),
        None => Ok((data, top, run)),
    }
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
    let (data, top, run) = checked?;
    if !actor.may_remove() {
        let command = owner_command(&held.record);
        state.waits_for_owner = true;
        state.write(&dir).map_err(failed)?;
        audit::append(store, Some(&held.record), actor, "refused", "waits_for_owner", json!({"asked_for": reason, "command": command})).map_err(failed)?;
        return Ok(Freed::WaitsForOwner(command));
    }
    let before = free_bytes(&dir);
    let removal = remove_entry_by_entry(&data, &top, &run);
    let after = free_bytes(&dir);
    state.waits_for_owner = false;
    state.left = removal.left.clone();
    state.data_freed_at = removal.left.is_empty().then(|| stamp(held.record.now()));
    state.write(&dir).map_err(failed)?;
    let detail = json!({
        "files": removal.files,
        "bytes": removal.logical_bytes,
        "left": removal.left,
        "fs_free_before": measured(before),
        "fs_free_after": measured(after),
        "fs_free_note": "other programs change the free bytes too",
    });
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
                    let pids = users(&dir, true);
                    let holders = if pids.is_empty() { String::new() } else { format!("; {} uses it", named(&pids)) };
                    json!({"run_id": name, "path": path, "decision": "kept", "kind": "live", "reason": format!("the lock of the run is held{holders}"), "processes": pids})
                }
                Found::Ended(held, mut state) => {
                    if apply && actor.may_remove() && users(&dir, false).is_empty() {
                        drop_temp_link(&held.record);
                    }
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

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::MetadataExt;

    #[test]
    fn a_parent_that_becomes_a_link_is_refused_and_an_open_handle_stays_inside() {
        let base = std::fs::canonicalize(tempfile::tempdir().unwrap().keep()).unwrap();
        let (data, outside) = (base.join("data"), base.join("outside"));
        std::fs::create_dir_all(data.join("parent")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(data.join("parent/inside"), "i").unwrap();
        std::fs::write(outside.join("precious"), "p").unwrap();
        let meta = std::fs::symlink_metadata(&data).unwrap();
        let top = handle::open_dir(None, &handle::name(data.as_os_str()).unwrap(), (meta.dev(), meta.ino())).unwrap();
        let name = handle::name("parent".as_ref()).unwrap();
        let checked = handle::look(&top, &name).unwrap();
        let held = handle::open_dir(Some(&top), &name, (checked.device, checked.inode)).unwrap();

        std::fs::rename(data.join("parent"), data.join("moved")).unwrap();
        std::os::unix::fs::symlink(&outside, data.join("parent")).unwrap();

        assert!(handle::open_dir(Some(&top), &name, (checked.device, checked.inode)).is_err());
        assert_eq!(handle::names(&held).unwrap(), [handle::name("inside".as_ref()).unwrap()]);

        std::fs::rename(data.join("parent"), data.join("link")).unwrap();
        std::fs::create_dir(data.join("parent")).unwrap();
        let other = handle::open_dir(Some(&top), &name, (checked.device, checked.inode));
        assert!(other.unwrap_err().to_string().contains("took its place"));
    }

    #[test]
    fn with_no_host_file_the_answer_is_no_and_a_host_file_decides() {
        let (answer, why) = answer_of(Err(std::io::Error::from(ErrorKind::NotFound)));
        assert!(!answer && why.contains("no proof yet"), "{why}");
        for (raw, expected) in [(r#"{"agent_reclaim": true}"#, true), (r#"{"agent_reclaim": false}"#, false), ("{}", false)] {
            assert_eq!(answer_of(Ok(raw.as_bytes().to_vec())).0, expected, "{raw}");
        }
        assert!(!answer_of(Err(std::io::Error::from(ErrorKind::PermissionDenied))).0);
    }

    #[test]
    fn the_free_bytes_of_the_file_system_are_read() {
        assert!(free_bytes(&std::env::temp_dir()).is_some_and(|bytes| bytes > 0));
        assert_eq!(measured(None), json!("not measured"));
    }
}
