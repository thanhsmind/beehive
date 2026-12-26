use super::config::{Programs, Settings};
use super::model::{Reason, SERENA_PIN, SERVER_PIN, TYPESCRIPT_PIN, WORKSPACE_PIN};
use super::paths::{self, Root};
use super::process::{self, Proc};
use crate::verbs::verdict::{git, History};
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const PROGRAM: &str = include_str!("program.py");
const SOCKET_LIMIT: usize = 100;
const CONFIG_FILES: usize = 200;

#[derive(Debug, Deserialize)]
struct Record {
    root: String,
    pid: i32,
    start: String,
    digest: String,
    idle_secs: u64,
    started_at: String,
    queries: u64,
    processes: Vec<Proc>,
}

impl Record {
    fn read(folder: &Path) -> Option<Record> {
        serde_json::from_slice(&std::fs::read(folder.join("record.json")).ok()?).ok()
    }

    fn leader(&self) -> Proc {
        Proc { pid: self.pid, start: self.start.clone() }
    }
}

fn uid() -> u32 {
    // SAFETY: getuid takes no argument and cannot fail.
    unsafe { libc::getuid() }
}

fn runtime() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(std::env::temp_dir)
}

fn base() -> PathBuf {
    runtime().join(format!("bee-nav-{}", uid()))
}

fn owned_directory(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.is_dir() && m.uid() == uid())
}

fn private_directory(path: &Path) -> Result<(), Reason> {
    match std::fs::DirBuilder::new().mode(0o700).create(path) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(_) => return Err(Reason::RuntimeUnusable),
    }
    if !owned_directory(path) {
        return Err(Reason::RuntimeUnusable);
    }
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700)).map_err(|_| Reason::RuntimeUnusable)
}

pub(crate) struct Spec<'a> {
    pub(crate) root: &'a Root,
    pub(crate) programs: &'a Programs,
    pub(crate) settings: Settings,
}

struct Prepared<'a> {
    spec: &'a Spec<'a>,
    root: &'a str,
    folder: PathBuf,
    socket: PathBuf,
    digest: String,
}

pub(crate) struct Answered {
    pub(crate) value: Value,
    pub(crate) started: bool,
    pub(crate) config_limit: bool,
    pub(crate) resident_mb: u64,
}

fn config_digest(root: &Root, idle_secs: u64) -> (String, bool) {
    let mut seen = format!("idle {idle_secs}\n").into_bytes();
    let head = git(root.path(), History::AsShown, &["rev-parse", "--absolute-git-dir"])
        .and_then(|out| String::from_utf8(out).ok())
        .and_then(|dir| std::fs::read(Path::new(dir.trim_end_matches('\n')).join("HEAD")).ok());
    seen.extend(head.unwrap_or_default());
    let files = root.listed(&[":(glob)**/tsconfig*.json", ":(glob)**/jsconfig.json"]);
    for name in files.iter().take(CONFIG_FILES) {
        if let Ok(content) = paths::question(root, root.path(), name).and_then(|file| file.read()) {
            seen.extend(format!("\n{name} {}", content.digest).into_bytes());
        }
    }
    (paths::digest(&seen), files.len() > CONFIG_FILES)
}

fn key(root: &str, programs: &Programs) -> String {
    let mut seen = format!("{root}\0{}\0{SERENA_PIN}\0{WORKSPACE_PIN}\0{SERVER_PIN}\0{TYPESCRIPT_PIN}\0{}", uid(), paths::digest(PROGRAM.as_bytes()));
    for (_, path) in programs.named() {
        seen.push('\0');
        seen.push_str(&path.to_string_lossy());
    }
    paths::digest(seen.as_bytes()).chars().take(16).collect()
}

fn prepare<'a>(spec: &'a Spec<'a>) -> Result<(Prepared<'a>, bool), Reason> {
    let root = spec.root.text().ok_or(Reason::RuntimeUnusable)?;
    let base = base();
    private_directory(&base)?;
    let folder = base.join(key(root, spec.programs));
    private_directory(&folder)?;
    let socket = folder.join("s");
    if socket.as_os_str().len() > SOCKET_LIMIT {
        return Err(Reason::RuntimeUnusable);
    }
    let (digest, config_limit) = config_digest(spec.root, spec.settings.idle_secs);
    Ok((Prepared { spec, root, folder, socket, digest }, config_limit))
}

enum Lost {
    Deadline,
    Closed,
}

struct Lines {
    stream: UnixStream,
    held: Vec<u8>,
}

impl Lines {
    fn send(socket: &Path, request: &Value) -> Result<Lines, Lost> {
        let mut stream = UnixStream::connect(socket).map_err(|_| Lost::Closed)?;
        stream.set_write_timeout(Some(Duration::from_secs(5))).map_err(|_| Lost::Closed)?;
        stream.write_all(format!("{request}\n").as_bytes()).map_err(|_| Lost::Closed)?;
        Ok(Lines { stream, held: Vec::new() })
    }

    fn next(&mut self, limit: Duration) -> Result<Value, Lost> {
        let until = Instant::now() + limit;
        let mut chunk = [0u8; 16 * 1024];
        loop {
            if let Some(end) = self.held.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = self.held.drain(..=end).collect();
                return serde_json::from_slice(&line).map_err(|_| Lost::Closed);
            }
            let left = until.checked_duration_since(Instant::now()).filter(|d| !d.is_zero()).ok_or(Lost::Deadline)?;
            self.stream.set_read_timeout(Some(left)).map_err(|_| Lost::Closed)?;
            match self.stream.read(&mut chunk) {
                Ok(0) => return Err(Lost::Closed),
                Ok(n) => self.held.extend_from_slice(&chunk[..n]),
                Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => return Err(Lost::Deadline),
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => return Err(Lost::Closed),
            }
        }
    }
}

fn ping(socket: &Path, limit: Duration) -> bool {
    Lines::send(socket, &json!({"op": "ping"})).and_then(|mut lines| lines.next(limit)).is_ok_and(|v| v["ok"] == true)
}

fn stop_folder(folder: &Path) -> Option<i32> {
    let record = Record::read(folder);
    let socket = folder.join("s");
    let stopped = record.as_ref().filter(|r| r.leader().alive()).map(|r| r.pid);
    if let Some(record) = &record {
        let mut processes = record.processes.clone();
        processes.push(record.leader());
        if record.leader().alive() {
            let _ = Lines::send(&socket, &json!({"op": "shutdown"})).and_then(|mut l| l.next(Duration::from_secs(1)));
        }
        if let Some(later) = Record::read(folder) {
            processes.extend(later.processes);
        }
        if !process::gone_within(&processes, Duration::from_secs(4)) {
            process::end(&processes);
        }
    }
    let _ = std::fs::remove_file(folder.join("record.json"));
    let _ = std::fs::remove_file(socket);
    stopped
}

impl Prepared<'_> {
    fn usable(&self) -> bool {
        Record::read(&self.folder).is_some_and(|r| r.digest == self.digest && r.root == self.root && r.leader().alive())
            && ping(&self.socket, Duration::from_secs(self.spec.settings.query_secs))
    }

    fn spawn(&self, sample: &str) -> Result<Child, Reason> {
        let programs = self.spec.programs;
        let settings = &self.spec.settings;
        let config = json!({
            "folder": self.folder.to_str(),
            "socket": self.socket.to_str(),
            "root": self.root,
            "sample": sample,
            "node": programs.node.to_str(),
            "typescript_language_server": programs.typescript_language_server.to_str(),
            "tsserver": programs.tsserver.to_str(),
            "idle_secs": settings.idle_secs,
            "digest": self.digest,
            "pins": {"serena-agent": SERENA_PIN, "swelsp-workspace": WORKSPACE_PIN},
        });
        let log = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(self.folder.join("backend.log"))
            .map_err(|_| Reason::RuntimeUnusable)?;
        let node_folder = programs.node.parent().and_then(Path::to_str).ok_or(Reason::BackendMissing)?;
        let mut command = Command::new(&programs.python);
        command
            .args(["-I", "-c", PROGRAM, "serve", &config.to_string()])
            .env_clear()
            .env("PATH", format!("{node_folder}:/usr/bin:/bin"))
            .env("HOME", std::env::var_os("HOME").unwrap_or_default())
            .env("LANG", std::env::var_os("LANG").unwrap_or_else(|| "C.UTF-8".into()))
            .env("XDG_RUNTIME_DIR", runtime())
            .env("SERENA_HOME", self.folder.join("serena"))
            .env("npm_config_offline", "true")
            .current_dir(&self.folder)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(log);
        // SAFETY: setsid and fcntl are async-signal-safe and the closure allocates nothing.
        unsafe {
            command.pre_exec(|| {
                libc::setsid();
                for descriptor in 3..1024 {
                    libc::fcntl(descriptor, libc::F_SETFD, libc::FD_CLOEXEC);
                }
                Ok(())
            });
        }
        command.spawn().map_err(|_| Reason::BackendMissing)
    }

    fn start(&self, sample: &str) -> Result<bool, Reason> {
        if self.usable() {
            return Ok(false);
        }
        let limit = Duration::from_secs(self.spec.settings.start_secs);
        let _lock = crate::lock::acquire_kernel_lock(&self.folder.join("start.lock"), limit).ok_or(Reason::Start)?;
        if self.usable() {
            return Ok(false);
        }
        self.interrupt();
        let error = self.folder.join("start-error.json");
        let _ = std::fs::remove_file(&error);
        let mut child = self.spawn(sample)?;
        let until = Instant::now() + limit;
        loop {
            if ping(&self.socket, Duration::from_secs(1)) {
                return Ok(true);
            }
            if !matches!(child.try_wait(), Ok(None)) {
                stop_folder(&self.folder);
                return Err(start_reason(&error));
            }
            if Instant::now() >= until {
                let _ = child.kill();
                stop_folder(&self.folder);
                let _ = child.wait();
                return Err(Reason::Start);
            }
            std::thread::sleep(Duration::from_millis(30));
        }
    }

    fn interrupt(&self) {
        if Record::read(&self.folder).is_some_and(|r| r.leader().alive()) {
            let _ = std::fs::write(self.folder.join("interrupted"), now_nanos().to_string());
        }
        stop_folder(&self.folder);
    }

    fn interrupted_since(&self, moment: u128) -> bool {
        std::fs::read_to_string(self.folder.join("interrupted")).ok().and_then(|t| t.parse::<u128>().ok()).is_some_and(|at| at >= moment)
    }
}

fn start_reason(file: &Path) -> Reason {
    let value: Option<Value> = std::fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok());
    match value.as_ref().and_then(|v| v["reason"].as_str()) {
        Some("backend_version") => Reason::BackendVersion,
        Some("backend_incompatible") => Reason::BackendIncompatible,
        _ => Reason::BackendFailed,
    }
}

fn now_nanos() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos())
}

pub(crate) fn query(spec: &Spec, request: &Value, sample: &str) -> Result<Answered, Reason> {
    let (prepared, config_limit) = prepare(spec)?;
    let limit = Duration::from_secs(spec.settings.query_secs);
    let mut request = request.clone();
    request["limit"] = json!(spec.settings.query_secs);
    let mut started = false;
    for attempt in 0..2 {
        started |= prepared.start(sample)?;
        let moment = now_nanos();
        let outcome = Lines::send(&prepared.socket, &request).and_then(|mut lines| {
            match lines.next(limit) {
                Ok(_) => {}
                Err(Lost::Deadline) => return Ok(None),
                Err(Lost::Closed) => return Err(Lost::Closed),
            }
            lines.next(limit).map(Some)
        });
        match outcome {
            Ok(Some(value)) => {
                let resident = Record::read(&prepared.folder)
                    .map_or(0, |r| r.processes.iter().filter(|p| p.alive()).map(|p| process::resident_kb(p.pid)).sum::<u64>());
                return Ok(Answered { value, started, config_limit, resident_mb: resident / 1024 });
            }
            Ok(None) => return Err(Reason::Busy),
            Err(Lost::Deadline) => {
                prepared.interrupt();
                return Err(Reason::Query);
            }
            Err(Lost::Closed) => {
                if attempt > 0 || !prepared.interrupted_since(moment) {
                    break;
                }
            }
        }
    }
    stop_folder(&prepared.folder);
    Err(Reason::BackendFailed)
}

fn folders(root: Option<&Root>) -> Vec<PathBuf> {
    let base = base();
    if !owned_directory(&base) {
        return Vec::new();
    }
    let mut found: Vec<PathBuf> = std::fs::read_dir(&base)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|folder| owned_directory(folder))
        .filter(|folder| match Record::read(folder) {
            Some(record) => root.is_none_or(|r| r.text() == Some(record.root.as_str())),
            None => false,
        })
        .collect();
    found.sort();
    found
}

pub(crate) fn stop(root: Option<&Root>) -> Vec<i32> {
    folders(root)
        .iter()
        .filter_map(|folder| {
            let _lock = crate::lock::acquire_kernel_lock(&folder.join("start.lock"), Duration::from_secs(10));
            stop_folder(folder)
        })
        .collect()
}

pub(crate) fn status(root: &Root) -> Value {
    let live = folders(Some(root)).iter().filter_map(|f| Record::read(f)).find(|r| r.leader().alive());
    match live {
        Some(record) => {
            let alive: Vec<&Proc> = record.processes.iter().filter(|p| p.alive()).collect();
            let resident: u64 = alive.iter().map(|p| process::resident_kb(p.pid)).sum();
            json!({"running": true, "pid": record.pid, "processes": alive.len(), "rss_mb": resident / 1024, "started_at": record.started_at, "idle_secs": record.idle_secs, "queries": record.queries})
        }
        None => json!({"running": false, "pid": null, "processes": 0, "rss_mb": 0, "started_at": null, "idle_secs": null, "queries": 0}),
    }
}

fn output_within(command: &mut Command, limit: Duration) -> Option<String> {
    let mut child = command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let until = Instant::now() + limit;
    while matches!(child.try_wait(), Ok(None)) {
        if Instant::now() >= until {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let out = child.wait_with_output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

pub(crate) fn python_versions(python: &Path, limit: Duration) -> Option<Value> {
    let out = output_within(Command::new(python).args(["-I", "-c", PROGRAM, "probe"]).env_clear(), limit)?;
    serde_json::from_str(&out).ok()
}

pub(crate) fn node_version(node: &Path, limit: Duration) -> Option<String> {
    output_within(Command::new(node).arg("--version").env_clear(), limit)
}
