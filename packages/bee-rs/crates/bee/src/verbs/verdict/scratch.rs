use super::policy::Refusal;
use super::runner::RUN_DIR;
use super::{fields as f, store};
use serde_json::{json, Value};
use std::fs::File;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const OWNER_SCHEMA: &str = "bee-acceptance-owner/1";
const OWNER_FILE: &str = "owner.json";
const MARKER: &str = "bee-owner.json";
const LOCK_FILE: &str = "alive.lock";
const PREFIX: &str = "bee-acceptance-";
const SAMPLE_GAP: Duration = Duration::from_millis(100);

#[cfg(target_os = "linux")]
fn seen(pid: u32) -> Option<(char, String)> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let mut fields = stat.get(stat.rfind(')')? + 1..)?.split_whitespace();
    let state = fields.next()?.chars().next()?;
    Some((state, fields.nth(18)?.to_string()))
}

#[cfg(all(unix, not(target_os = "linux")))]
fn seen(pid: u32) -> Option<(char, String)> {
    let out = Command::new("ps").args(["-o", "stat=", "-o", "lstart=", "-p", &pid.to_string()]).env("LC_ALL", "C").env("TZ", "UTC").stdin(Stdio::null()).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let (state, started) = text.split_once(char::is_whitespace)?;
    Some((state.chars().next()?, started.trim().to_string()))
}

#[cfg(not(unix))]
fn seen(pid: u32) -> Option<(char, String)> {
    crate::lock::is_pid_alive(Some(f64::from(pid))).then(|| ('R', "unknown".to_string()))
}

#[cfg(target_os = "linux")]
fn namespace() -> Option<String> {
    let proc_is_mine = std::fs::read_link("/proc/self").ok()? == Path::new(&std::process::id().to_string());
    std::fs::read_link("/proc/self/ns/pid").ok().filter(|_| proc_is_mine).map(|link| link.to_string_lossy().into_owned())
}

#[cfg(not(target_os = "linux"))]
fn namespace() -> Option<String> {
    None
}

fn same_namespace(recorded: Option<&str>) -> bool {
    !cfg!(target_os = "linux") || (recorded.is_some() && recorded == namespace().as_deref())
}

#[derive(Clone)]
struct Process {
    pid: u32,
    started: String,
}

impl Process {
    fn of(pid: u32) -> Process {
        Process { pid, started: seen(pid).map(|(_, started)| started).unwrap_or_default() }
    }

    fn holds_pid(&self) -> bool {
        seen(self.pid).is_some_and(|(_, started)| started == self.started)
    }

    fn runs(&self) -> bool {
        seen(self.pid).is_some_and(|(state, started)| state != 'Z' && started == self.started)
    }

    fn json(&self) -> Value {
        json!({"pid": self.pid, "pid_started": self.started})
    }

    fn parse(v: &Value) -> Option<Process> {
        let pid = u32::try_from(v.get("pid")?.as_u64()?).ok().filter(|pid| *pid > 0 && i32::try_from(*pid).is_ok())?;
        Some(Process { pid, started: v.get("pid_started")?.as_str()?.to_string() })
    }
}

#[cfg(unix)]
pub(super) fn kill_group(pid: u32) {
    // SAFETY: kill takes plain integers; a negative pid names the process group that the runner made for its journey.
    unsafe { libc::kill(-(pid as i32), libc::SIGKILL) };
}

#[cfg(not(unix))]
pub(super) fn kill_group(_pid: u32) {}

pub(super) fn remove_any(path: &Path) -> std::io::Result<()> {
    let done = match std::fs::symlink_metadata(path) {
        Ok(m) if m.is_dir() => std::fs::remove_dir_all(path).or_else(|_| remove_entries(path, None).and_then(|()| std::fs::remove_dir(path))),
        Ok(_) => std::fs::remove_file(path),
        Err(e) => Err(e),
    };
    match done {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

fn remove_entries(dir: &Path, keep: Option<&str>) -> std::io::Result<()> {
    let mut first = Ok(());
    for entry in std::fs::read_dir(dir)? {
        let done = entry.and_then(|entry| if keep.is_some_and(|name| entry.file_name() == name) { Ok(()) } else { remove_any(&entry.path()) });
        first = first.and(done);
    }
    first
}

fn git(repo: &Path, args: &[&std::ffi::OsStr]) -> Option<String> {
    let out = Command::new("git").current_dir(repo).args(args).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

fn checkouts_under(repo: &Path, dir: &Path) -> Vec<PathBuf> {
    let listed = git(repo, &["worktree".as_ref(), "list".as_ref(), "--porcelain".as_ref()]).unwrap_or_default();
    listed.lines().filter_map(|l| l.strip_prefix("worktree ")).map(PathBuf::from).filter(|p| p.starts_with(dir)).collect()
}

fn forget_gone(repo: &Path, listed: &[PathBuf]) {
    for path in listed.iter().filter(|p| std::fs::symlink_metadata(p).is_err()) {
        git(repo, &["worktree".as_ref(), "remove".as_ref(), "--force".as_ref(), "--force".as_ref(), path.as_os_str()]);
    }
}

pub(super) fn discard(repo: &Path, dir: &Path) {
    let listed = checkouts_under(repo, dir);
    let _ = remove_any(dir);
    forget_gone(repo, &listed);
}

pub(super) fn measure(dir: &Path) -> (u64, u64) {
    let (mut entries, mut bytes) = (0, 0);
    let mut open = vec![dir.to_path_buf()];
    while let Some(next) = open.pop() {
        let Ok(listing) = std::fs::read_dir(&next) else { continue };
        for entry in listing.flatten() {
            let Ok(meta) = entry.metadata() else { continue };
            entries += 1;
            if meta.is_dir() {
                open.push(entry.path());
            } else {
                bytes += meta.len();
            }
        }
    }
    (entries, bytes)
}

pub(super) struct Meter {
    max_entries: Option<u64>,
    max_bytes: Option<u64>,
    pub entries_peak: u64,
    pub bytes_peak: u64,
    pub hit: Option<Value>,
    next: Instant,
}

impl Meter {
    pub fn new(max_entries: Option<u64>, max_bytes: Option<u64>) -> Meter {
        Meter { max_entries, max_bytes, entries_peak: 0, bytes_peak: 0, hit: None, next: Instant::now() }
    }

    pub fn sample(&mut self, dir: &Path) -> bool {
        let began = Instant::now();
        let (entries, bytes) = measure(dir);
        self.next = Instant::now() + SAMPLE_GAP.max(began.elapsed() * 10);
        self.entries_peak = self.entries_peak.max(entries);
        self.bytes_peak = self.bytes_peak.max(bytes);
        let passed = [("max_entries", self.max_entries, entries), ("max_bytes", self.max_bytes, bytes)]
            .into_iter()
            .find_map(|(name, limit, seen)| limit.filter(|limit| seen > *limit).map(|limit| json!({"name": name, "limit": limit, "seen": seen})));
        if self.hit.is_none() {
            self.hit = passed;
        }
        self.hit.is_some()
    }

    pub fn sample_when_due(&mut self, dir: &Path) -> bool {
        if Instant::now() < self.next { self.hit.is_some() } else { self.sample(dir) }
    }
}

struct Owner {
    run_id: String,
    process: Process,
    namespace: Option<String>,
    store: PathBuf,
    repository: PathBuf,
    scratch: PathBuf,
    journey: Option<Process>,
}

impl Owner {
    fn json(&self) -> Value {
        json!({
            (f::SCHEMA): OWNER_SCHEMA,
            (f::RUN_ID): self.run_id,
            "pid": self.process.pid,
            "pid_started": self.process.started,
            "pid_namespace": self.namespace,
            "store": self.store.to_string_lossy(),
            "repository": self.repository.to_string_lossy(),
            "scratch": self.scratch.to_string_lossy(),
            "journey": self.journey.as_ref().map(Process::json),
        })
    }

    fn read(root: &Path, run_id: &str) -> Option<Owner> {
        let raw = std::fs::read(owner_file(root, run_id)).ok()?;
        let v: Value = serde_json::from_slice(&raw).ok()?;
        let text = |key: &str| v.get(key).and_then(Value::as_str);
        if text(f::SCHEMA) != Some(OWNER_SCHEMA) || text(f::RUN_ID) != Some(run_id) || text("store").map(Path::new) != Some(canonical(root).as_path()) {
            return None;
        }
        Some(Owner {
            run_id: run_id.to_string(),
            process: Process::parse(&v)?,
            namespace: text("pid_namespace").map(str::to_string),
            store: PathBuf::from(text("store")?),
            repository: PathBuf::from(text("repository")?),
            scratch: PathBuf::from(text("scratch")?),
            journey: v.get("journey").and_then(Process::parse).filter(|journey| journey.pid > 1),
        })
    }

    fn repo(&self) -> &Path {
        if self.repository.is_dir() { &self.repository } else { &self.store }
    }

    fn folder(&self) -> Folder {
        let dir = &self.scratch;
        let named = dir.is_absolute() && dir.file_name().is_some_and(|name| name == format!("{PREFIX}{}", self.run_id).as_str());
        if !named {
            return Folder::Outside;
        }
        match std::fs::symlink_metadata(dir) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Folder::Gone,
            Ok(meta) if meta.is_dir() && std::fs::canonicalize(dir).is_ok_and(|real| real == *dir) => {}
            _ => return Folder::Outside,
        }
        let marker = dir.join(MARKER);
        let mine = std::fs::symlink_metadata(&marker).is_ok_and(|m| m.is_file())
            && std::fs::read(&marker).ok().and_then(|raw| serde_json::from_slice::<Value>(&raw).ok()).is_some_and(|v| {
                v[f::RUN_ID] == self.run_id.as_str() && v["store"].as_str().map(Path::new) == Some(self.store.as_path())
            });
        let empty = std::fs::read_dir(dir).is_ok_and(|mut entries| entries.next().is_none());
        if mine || empty { Folder::Ours } else { Folder::Foreign }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Folder {
    Gone,
    Ours,
    Outside,
    Foreign,
}

fn canonical(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

fn owner_file(root: &Path, run_id: &str) -> PathBuf {
    root.join(".bee").join(RUN_DIR).join(run_id).join(OWNER_FILE)
}

fn lock_file(root: &Path, run_id: &str) -> PathBuf {
    root.join(".bee").join(RUN_DIR).join(run_id).join(LOCK_FILE)
}

fn lock(path: &Path, create: bool) -> std::io::Result<File> {
    let file = File::options().write(true).create(create).truncate(false).open(path)?;
    file.try_lock()?;
    Ok(file)
}

fn claim(root: &Path, owner: &Owner) -> Result<File, String> {
    let path = lock_file(root, &owner.run_id);
    let held = match lock(&path, false) {
        Err(e) if e.kind() == ErrorKind::NotFound && same_namespace(owner.namespace.as_deref()) && !owner.process.runs() => lock(&path, true),
        other => other,
    };
    let (run_id, pid) = (&owner.run_id, owner.process.pid);
    held.map_err(|e| match e.kind() {
        ErrorKind::WouldBlock => format!("run {run_id} is live in process {pid}"),
        ErrorKind::NotFound => format!("run {run_id} has no lock file and bee cannot prove that process {pid} ended"),
        _ => format!("bee cannot tell that run {run_id} ended: {e}"),
    })
}

fn run_ids(root: &Path) -> Vec<String> {
    let Ok(listing) = std::fs::read_dir(root.join(".bee").join(RUN_DIR)) else { return Vec::new() };
    let mut ids: Vec<String> = listing.flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    ids.sort();
    ids
}

fn empty_out(dir: &Path) -> std::io::Result<()> {
    remove_entries(dir, Some(MARKER))?;
    remove_any(&dir.join(MARKER))?;
    std::fs::remove_dir(dir)
}

pub(super) struct Scratch {
    file: PathBuf,
    owner: Owner,
    _alive: File,
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let folder = self.owner.folder();
        if folder != Folder::Gone && folder != Folder::Ours {
            return;
        }
        let listed = checkouts_under(self.owner.repo(), &self.owner.scratch);
        for _ in 0..20 {
            if self.owner.folder() != Folder::Ours || empty_out(&self.owner.scratch).is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        forget_gone(self.owner.repo(), &listed);
    }
}

impl Scratch {
    pub fn create(root: &Path, work: &Path, run_id: &str, max_runs: Option<u64>) -> Result<Scratch, Refusal> {
        let failed = |what: &str, e: std::io::Error| Refusal::store(format!("{what}: {e}"));
        let _guard = store::lock_store(root).map_err(Refusal::store)?;
        if let Some(max) = max_runs {
            let live = run_ids(root).iter().filter(|id| Owner::read(root, id).is_some_and(|o| claim(root, &o).is_err())).count() as u64;
            if live >= max {
                return Err(Refusal::new("too_many_runs", format!("{live} acceptance runs of this store are live and acceptance.limits.max_runs is {max}")));
            }
        }
        let temp = std::env::temp_dir();
        let temp = std::fs::canonicalize(&temp).map_err(|e| failed("cannot read the temp folder", e))?;
        let runs = root.join(".bee").join(RUN_DIR);
        std::fs::create_dir_all(&runs).and_then(|()| std::fs::create_dir(runs.join(run_id))).map_err(|e| failed("cannot make the run folder", e))?;
        let alive = lock(&lock_file(root, run_id), true).map_err(|e| failed("cannot lock the run folder", e))?;
        let owner = Owner {
            run_id: run_id.to_string(),
            process: Process::of(std::process::id()),
            namespace: namespace(),
            store: canonical(root),
            repository: canonical(work),
            scratch: temp.join(format!("{PREFIX}{run_id}")),
            journey: None,
        };
        let scratch = Scratch { file: owner_file(root, run_id), owner, _alive: alive };
        scratch.write().map_err(|e| failed("cannot write the owner record", e))?;
        std::fs::create_dir(&scratch.owner.scratch).map_err(|e| failed("cannot make a scratch folder", e))?;
        let marker = json!({(f::RUN_ID): run_id, "store": scratch.owner.store.to_string_lossy()});
        std::fs::write(scratch.owner.scratch.join(MARKER), marker.to_string()).map_err(|e| failed("cannot mark the scratch folder", e))?;
        Ok(scratch)
    }

    fn write(&self) -> std::io::Result<()> {
        crate::fsutil::write_text_atomic(&self.file, &format!("{}\n", crate::jsjson::stringify_pretty(&self.owner.json())))
    }

    pub fn dir(&self) -> &Path {
        &self.owner.scratch
    }

    pub fn journey(&mut self, pid: Option<u32>) -> std::io::Result<()> {
        self.owner.journey = pid.map(Process::of);
        self.write()
    }

    pub fn discard(&self, folder: &Path) {
        if self.owner.folder() == Folder::Ours && folder.parent() == Some(self.dir()) {
            discard(self.owner.repo(), folder);
        }
    }

    pub fn release(self) -> bool {
        let dir = self.owner.scratch.clone();
        drop(self);
        std::fs::symlink_metadata(dir).is_err()
    }
}

fn reclaim_one(root: &Path, run_id: &str) -> Result<Option<u64>, Refusal> {
    let unowned = || Refusal::new("not_owner", format!("this store has no owner record for run {run_id}"));
    let found = Owner::read(root, run_id).filter(|_| run_ids(root).iter().any(|id| id == run_id)).ok_or_else(unowned)?;
    let alive = claim(root, &found).map_err(|why| Refusal::new("run_active", why))?;
    let owner = Owner::read(root, run_id).ok_or_else(unowned)?;
    let folder = owner.folder();
    match folder {
        Folder::Outside => return Err(Refusal::new("outside_scratch", format!("{} is a link or is not the scratch folder of run {run_id}", owner.scratch.display()))),
        Folder::Foreign => return Err(Refusal::new("not_owner", format!("{} has no marker of run {run_id} of this store", owner.scratch.display()))),
        Folder::Gone | Folder::Ours => {}
    }
    let orphan = owner.journey.clone().filter(|journey| same_namespace(owner.namespace.as_deref()) && journey.holds_pid());
    if folder == Folder::Gone && orphan.is_none() && checkouts_under(owner.repo(), &owner.scratch).is_empty() {
        return Ok(None);
    }
    if let Some(journey) = orphan {
        kill_group(journey.pid);
        let began = Instant::now();
        while journey.runs() && began.elapsed() < Duration::from_secs(2) {
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    let entries = measure(&owner.scratch).0;
    let scratch = Scratch { file: owner_file(root, run_id), owner, _alive: alive };
    if !scratch.release() {
        return Err(Refusal::new("not_reclaimed", format!("the scratch folder of run {run_id} could not be removed")));
    }
    Ok(Some(entries))
}

pub(super) fn reclaim(root: &Path, run_id: Option<&str>) -> Result<Value, Refusal> {
    let mut reclaimed = Vec::new();
    let mut kept = Vec::new();
    let done = |id: &str, entries: u64| json!({(f::RUN_ID): id, "entries": entries});
    match run_id {
        Some(id) => reclaimed.extend(reclaim_one(root, id)?.map(|entries| done(id, entries))),
        None => {
            for id in run_ids(root) {
                match reclaim_one(root, &id) {
                    Ok(entries) => reclaimed.extend(entries.map(|entries| done(&id, entries))),
                    Err(refusal) => kept.push(json!({(f::RUN_ID): id, (f::KIND): refusal.kind, (f::REASON): refusal.message})),
                }
            }
        }
    }
    Ok(json!({"reclaimed": reclaimed, "kept": kept}))
}
