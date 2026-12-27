use super::config::{Programs, Settings};
use super::lang::{Group, Language, Pin, ProjectFiles};
use super::model::{Commits, Reason, SERENA_COMMIT, SERENA_PIN, WORKSPACE_COMMIT, WORKSPACE_PIN};
use super::overview::{self, Outline};
use super::paths::{self, Content, Root};
use super::process::{self, Proc};
use super::text::Unit;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::ffi::OsString;
use std::io::{Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const PROGRAM: &str = include_str!("program.py");
const SOCKET_LIMIT: usize = 100;
const CONFIG_FILES: usize = 200;
const PING: Duration = Duration::from_secs(3);
const BEAT: Duration = Duration::from_secs(1);

#[derive(Debug, Deserialize)]
struct Record {
    #[serde(default)]
    group: String,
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

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reach {
    Start,
    Attach,
}

pub(crate) struct Spec<'a> {
    pub(crate) reach: Reach,
    pub(crate) root: &'a Root,
    pub(crate) programs: &'a Programs,
    pub(crate) settings: Settings,
    pub(crate) leave: Option<Instant>,
}

impl Spec<'_> {
    fn left(&self) -> bool {
        self.leave.is_some_and(|at| Instant::now() >= at)
    }

    pub(crate) fn bounded(&self, limit: Duration) -> Duration {
        self.leave.map_or(limit, |at| limit.min(at.saturating_duration_since(Instant::now())))
    }
}

struct Prepared<'a> {
    spec: &'a Spec<'a>,
    root: &'a str,
    folder: PathBuf,
    socket: PathBuf,
    digest: String,
    manifests: Vec<String>,
}

pub(crate) struct Answered {
    pub(crate) value: Value,
    pub(crate) started: bool,
    pub(crate) config_limit: bool,
    pub(crate) resident_mb: u64,
}

fn config_digest(root: &Root, listed: &HashSet<String>, idle_secs: u64, group: Group) -> Result<(String, bool), Reason> {
    let mut seen = format!("idle {idle_secs}\n").into_bytes();
    let dir = match paths::git(root.path(), &["rev-parse", "--absolute-git-dir"]) {
        Ok(out) => String::from_utf8(out).ok(),
        Err(paths::Git::Hung) => return Err(Reason::GitHung),
        Err(paths::Git::Failed) => None,
    };
    let head = dir
        .and_then(|dir| std::fs::read(Path::new(dir.trim_end_matches('\n')).join("HEAD")).ok());
    seen.extend(head.unwrap_or_default());
    let files = project_files(root, listed, group);
    for name in files.iter().take(CONFIG_FILES) {
        if let Some(digest) = file_state(root, name) {
            seen.extend(format!("\n{name} {digest}").into_bytes());
        }
    }
    Ok((paths::digest(&seen), files.len() > CONFIG_FILES))
}

fn file_state(root: &Root, name: &str) -> Option<String> {
    let full = root.path().join(name);
    match full.canonicalize() {
        Ok(real) if real.starts_with(root.path()) && real.is_file() => {
            let mut bytes = Vec::new();
            std::fs::File::open(real).ok()?.take(paths::FILE_LIMIT).read_to_end(&mut bytes).ok()?;
            Some(paths::digest(&bytes))
        }
        _ => std::fs::read_link(full).ok().map(|target| target.to_string_lossy().into_owned()),
    }
}

pub(crate) fn project_files(root: &Root, listed: &HashSet<String>, group: Group) -> Vec<String> {
    match &group.spec().project_files {
        ProjectFiles::Listed(wanted) => {
            let mut found: Vec<String> =
                listed.iter().filter(|path| wanted(path.rsplit('/').next().unwrap_or(path))).cloned().collect();
            found.sort();
            found
        }
        ProjectFiles::OnDisk(names) => {
            let mut folders = BTreeSet::from([""]);
            for path in listed {
                let mut held = path.as_str();
                while let Some((above, _)) = held.rsplit_once('/') {
                    if !folders.insert(above) {
                        break;
                    }
                    held = above;
                }
            }
            folders
                .iter()
                .flat_map(|folder| {
                    names.iter().map(move |name| if folder.is_empty() { name.to_string() } else { format!("{folder}/{name}") })
                })
                .filter(|name| std::fs::symlink_metadata(root.path().join(name)).is_ok())
                .collect()
        }
    }
}

fn key(root: &str, programs: &Programs) -> String {
    let group = programs.group.spec();
    let mut seen = format!("{root}\0{}\0{}\0{SERENA_PIN}\0{WORKSPACE_PIN}\0{}", group.word, uid(), paths::digest(PROGRAM.as_bytes()));
    for held in group.keys {
        if let Pin::Package(pin) | Pin::Beside(pin) | Pin::Printed(pin) = held.pin {
            seen.push('\0');
            seen.push_str(pin);
        }
    }
    for (_, path) in programs.named() {
        seen.push('\0');
        seen.push_str(&path.to_string_lossy());
    }
    paths::digest(seen.as_bytes()).chars().take(16).collect()
}

fn private_path(folder: &Path, programs: &Programs) -> Result<(), Reason> {
    let spec = programs.group.spec();
    let home = folder.join("home");
    private_directory(&home)?;
    for (name, text) in spec.home_files {
        let file = home.join(name);
        if std::fs::read_to_string(&file).is_ok_and(|held| held == *text) {
            continue;
        }
        let parent = file.parent().ok_or(Reason::RuntimeUnusable)?;
        std::fs::create_dir_all(parent).and_then(|()| std::fs::write(&file, text)).map_err(|_| Reason::RuntimeUnusable)?;
    }
    if !spec.private_path {
        return Ok(());
    }
    let links = folder.join("bin");
    private_directory(&links)?;
    for (name, path) in &programs.own {
        if !spec.keys.iter().any(|key| key.linked && key.name == *name) {
            continue;
        }
        let link = links.join(name);
        if std::fs::read_link(&link).is_ok_and(|target| target == *path) {
            continue;
        }
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink(path, &link).map_err(|_| Reason::RuntimeUnusable)?;
    }
    Ok(())
}

fn environment(folder: &Path, programs: &Programs) -> Vec<(&'static str, OsString)> {
    let spec = programs.group.spec();
    let mut found = vec![
        ("PATH", (spec.search_path)(folder, &programs.named())),
        ("HOME", std::env::var_os("HOME").unwrap_or_default()),
        ("LANG", std::env::var_os("LANG").unwrap_or_else(|| "C.UTF-8".into())),
        ("XDG_RUNTIME_DIR", runtime().into_os_string()),
        ("SERENA_HOME", folder.join("serena").into_os_string()),
        ("npm_config_offline", "true".into()),
    ];
    found.extend((spec.environment)(folder));
    found
}

fn folder_of(spec: &Spec) -> Result<PathBuf, Reason> {
    let root = spec.root.text().ok_or(Reason::RuntimeUnusable)?;
    let base = base();
    private_directory(&base)?;
    let folder = base.join(key(root, spec.programs));
    private_directory(&folder)?;
    Ok(folder)
}

pub(crate) struct Checker {
    folder: PathBuf,
    environment: Vec<(&'static str, OsString)>,
    limit: Duration,
}

impl Checker {
    pub(crate) fn new(root: &Root, programs: &Programs, limit: Duration) -> Result<Checker, Reason> {
        let root = root.text().ok_or(Reason::RuntimeUnusable)?;
        let base = base();
        private_directory(&base)?;
        let folder = base.join(key(root, programs));
        private_directory(&folder)?;
        private_path(&folder, programs)?;
        let environment = environment(&folder, programs);
        Ok(Checker { folder, environment, limit })
    }

    pub(crate) fn output(&self, program: &Path, args: &[&str]) -> Option<String> {
        let mut command = Command::new(program);
        command.args(args).env_clear().envs(self.environment.iter().map(|(k, v)| (k, v))).current_dir(&self.folder);
        let (code, out) = paths::Running::of(&mut command)?.within(self.limit)?;
        (code == Some(0)).then(|| String::from_utf8_lossy(&out).trim().to_string())
    }

    pub(crate) fn python_versions(&self, python: &Path) -> Option<Value> {
        serde_json::from_str(&self.output(python, &["-I", "-c", PROGRAM, "probe"])?).ok()
    }

    pub(crate) fn printed(&self, path: &Path, args: &[&str]) -> Option<String> {
        let out = self.output(path, args)?;
        let line = out.lines().next()?;
        let mut words = line.split_whitespace();
        let first = words.next()?;
        Some(words.next().unwrap_or(first).to_string())
    }
}

fn prepare<'a>(spec: &'a Spec<'a>, listed: &HashSet<String>) -> Result<(Prepared<'a>, bool), Reason> {
    let root = spec.root.text().ok_or(Reason::RuntimeUnusable)?;
    let folder = folder_of(spec)?;
    let socket = folder.join("s");
    if socket.as_os_str().len() > SOCKET_LIMIT {
        return Err(Reason::RuntimeUnusable);
    }
    let (digest, config_limit) = config_digest(spec.root, listed, spec.settings.idle_secs, spec.programs.group)?;
    let manifests = match spec.programs.group.spec().project_files {
        ProjectFiles::OnDisk(names) => {
            listed.iter().filter(|path| names.contains(&path.rsplit('/').next().unwrap_or(path))).cloned().collect()
        }
        ProjectFiles::Listed(_) => Vec::new(),
    };
    Ok((Prepared { spec, root, folder, socket, digest, manifests }, config_limit))
}

enum Lost {
    Deadline,
    Closed,
}

struct Lines {
    stream: UnixStream,
    held: Vec<u8>,
}

fn line_full(error: &std::io::Error) -> bool {
    if cfg!(target_os = "linux") {
        error.kind() == std::io::ErrorKind::WouldBlock
    } else {
        error.kind() == std::io::ErrorKind::ConnectionRefused
    }
}

fn try_connect(socket: &Path) -> std::io::Result<UnixStream> {
    let bytes = socket.as_os_str().as_bytes();
    // SAFETY: sockaddr_un is plain data, so all zeros is a valid value of it.
    let mut address: libc::sockaddr_un = unsafe { std::mem::zeroed() };
    if bytes.len() >= address.sun_path.len() {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    address.sun_family = libc::AF_UNIX as libc::sa_family_t;
    for (held, byte) in address.sun_path.iter_mut().zip(bytes) {
        *held = *byte as libc::c_char;
    }
    // SAFETY: socket takes plain integers.
    let descriptor = unsafe { libc::socket(libc::AF_UNIX, libc::SOCK_STREAM, 0) };
    if descriptor < 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: the descriptor is new and open, and nothing else owns it.
    let stream = UnixStream::from(unsafe { OwnedFd::from_raw_fd(descriptor) });
    // SAFETY: fcntl with F_SETFD takes plain integers.
    unsafe { libc::fcntl(stream.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC) };
    stream.set_nonblocking(true)?;
    let length = std::mem::size_of::<libc::sockaddr_un>() as libc::socklen_t;
    // SAFETY: the address is a whole sockaddr_un that lives over the call, and the length is its size.
    if unsafe { libc::connect(stream.as_raw_fd(), std::ptr::from_ref(&address).cast(), length) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    stream.set_nonblocking(false)?;
    Ok(stream)
}

fn connect(socket: &Path, until: Instant) -> Result<UnixStream, Lost> {
    loop {
        match try_connect(socket) {
            Ok(stream) => return Ok(stream),
            Err(e) if line_full(&e) || e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return Err(Lost::Closed),
        }
        if Instant::now() >= until {
            return Err(Lost::Deadline);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

impl Lines {
    fn send(socket: &Path, request: &Value, limit: Duration) -> Result<Lines, Lost> {
        let mut stream = connect(socket, Instant::now() + limit)?;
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
    let until = Instant::now() + limit;
    Lines::send(socket, &json!({"op": "ping"}), limit)
        .and_then(|mut lines| lines.next(until.saturating_duration_since(Instant::now())))
        .is_ok_and(|v| v["ok"] == true)
}

fn stop_folder(folder: &Path) -> Option<i32> {
    let record = Record::read(folder);
    let socket = folder.join("s");
    let stopped = record.as_ref().filter(|r| r.leader().alive()).map(|r| r.pid);
    if let Some(record) = &record {
        let mut processes = record.processes.clone();
        processes.push(record.leader());
        if record.leader().alive() {
            let _ = Lines::send(&socket, &json!({"op": "shutdown"}), Duration::from_secs(1)).and_then(|mut l| l.next(Duration::from_secs(1)));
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
    fn ping_limit(&self) -> Duration {
        PING.min(Duration::from_secs(self.spec.settings.query_secs))
    }

    fn beating(&self) -> bool {
        std::fs::metadata(self.folder.join("beat"))
            .and_then(|m| m.modified())
            .is_ok_and(|at| at.elapsed().map_or(true, |age| age < BEAT))
    }

    fn name(&self, pid: i32) -> Result<(), Reason> {
        let Some(leader) = Proc::of(pid) else { return Ok(()) };
        let record = json!({
            "group": self.spec.programs.group.word(),
            "root": self.root,
            "pid": leader.pid,
            "start": leader.start,
            "digest": self.digest,
            "idle_secs": self.spec.settings.idle_secs,
            "started_at": chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string(),
            "queries": 0,
            "processes": [{"pid": leader.pid, "start": leader.start}],
        });
        crate::fsutil::write_json_atomic(&self.folder.join("record.json"), &record).map_err(|_| Reason::RuntimeUnusable)
    }

    fn usable(&self) -> bool {
        Record::read(&self.folder).is_some_and(|r| r.digest == self.digest && r.root == self.root && r.leader().alive())
            && ping(&self.socket, self.ping_limit())
    }

    fn replaceable(&self) -> bool {
        Record::read(&self.folder).filter(|r| r.leader().alive()).is_some_and(|r| {
            r.digest != self.digest
                || r.root != self.root
                || (self.socket.exists() && !ping(&self.socket, self.ping_limit()))
        })
    }

    fn spawn(&self, sample: &str, held: std::fs::File) -> Result<Child, Reason> {
        let programs = self.spec.programs;
        let settings = &self.spec.settings;
        private_path(&self.folder, programs)?;
        let mut config = json!({
            "group": programs.group.word(),
            "folder": self.folder.to_str(),
            "socket": self.socket.to_str(),
            "root": self.root,
            "sample": sample,
            "manifests": self.manifests,
            "idle_secs": settings.idle_secs,
            "start_secs": settings.start_secs,
            "load_secs": settings.load_secs,
            "lock": held.as_raw_fd(),
            "digest": self.digest,
            "pins": {"serena-agent": [SERENA_PIN, SERENA_COMMIT], "swelsp-workspace": [WORKSPACE_PIN, WORKSPACE_COMMIT]},
        });
        for (name, path) in &programs.own {
            config[*name] = json!(path.to_str());
        }
        let log = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(self.folder.join("backend.log"))
            .map_err(|_| Reason::RuntimeUnusable)?;
        let mut command = Command::new(&programs.python);
        command
            .args(["-I", "-c", PROGRAM, "serve", &config.to_string()])
            .env_clear()
            .envs(environment(&self.folder, programs))
            .current_dir(&self.folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(log);
        let inherited = held.as_raw_fd();
        // SAFETY: setsid and fcntl are async-signal-safe and the closure allocates nothing.
        unsafe {
            command.pre_exec(move || {
                libc::setsid();
                for descriptor in 3..1024 {
                    libc::fcntl(descriptor, libc::F_SETFD, libc::FD_CLOEXEC);
                }
                libc::fcntl(inherited, libc::F_SETFD, 0);
                Ok(())
            });
        }
        let mut child = command.spawn().map_err(|_| Reason::BackendMissing)?;
        let gate = child.stdin.take();
        let named = i32::try_from(child.id()).map_err(|_| Reason::BackendFailed).and_then(|pid| self.name(pid));
        if let Err(reason) = named {
            drop(gate);
            let _ = child.kill();
            let _ = child.wait();
            return Err(reason);
        }
        if let Some(mut gate) = gate {
            let _ = gate.write_all(b"go\n");
        }
        Ok(child)
    }

    fn start(&self, sample: &str) -> Result<bool, Reason> {
        if self.usable() {
            return Ok(false);
        }
        let limit = Duration::from_secs(self.spec.settings.start_secs);
        let _lock = crate::lock::acquire_kernel_lock(&self.folder.join("start.lock"), self.spec.bounded(limit))
            .ok_or(if self.spec.left() { Reason::Busy } else { Reason::Start })?;
        let until = Instant::now() + limit;
        let held = loop {
            if self.usable() {
                return Ok(false);
            }
            if let Some(held) = crate::lock::acquire_kernel_lock(&self.folder.join("backend.lock"), Duration::ZERO) {
                break held;
            }
            if self.replaceable() {
                self.interrupt();
            }
            if self.spec.left() {
                return Err(Reason::Busy);
            }
            if Instant::now() >= until {
                self.interrupt();
                return Err(Reason::Start);
            }
            std::thread::sleep(Duration::from_millis(30));
        };
        self.interrupt();
        let error = self.folder.join("start-error.json");
        let _ = std::fs::remove_file(&error);
        let mut child = self.spawn(sample, held)?;
        loop {
            if ping(&self.socket, Duration::from_secs(1)) {
                return Ok(true);
            }
            if !matches!(child.try_wait(), Ok(None)) {
                stop_folder(&self.folder);
                return Err(start_reason(&error));
            }
            if self.spec.left() {
                return Err(Reason::Busy);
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

fn query(spec: &Spec, listed: &HashSet<String>, request: &Value, sample: &str, until: &mut Option<Instant>) -> Result<Answered, Reason> {
    let (prepared, config_limit) = prepare(spec, listed)?;
    let limit = Duration::from_secs(spec.settings.query_secs);
    let mut request = request.clone();
    if spec.reach == Reach::Attach {
        request["limit"] = json!(spec.settings.query_secs);
        return attached(&prepared, &request, limit, config_limit);
    }
    let mut started = false;
    for attempt in 0..2 {
        if spec.left() {
            return Err(Reason::Busy);
        }
        let began = Instant::now();
        let fresh = prepared.start(sample)?;
        started |= fresh;
        let deadline = match *until {
            None => Instant::now() + limit,
            Some(deadline) if fresh => deadline + began.elapsed(),
            Some(deadline) => deadline,
        };
        *until = Some(deadline);
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            prepared.interrupt();
            return Err(Reason::Query);
        }
        request["limit"] = json!(left.as_secs_f64());
        let moment = now_nanos();
        let outcome = Lines::send(&prepared.socket, &request, spec.bounded(left)).and_then(|mut lines| {
            let queued = Instant::now();
            match lines.next(spec.bounded(limit)) {
                Ok(_) => {}
                Err(Lost::Deadline) => return Ok(None),
                Err(Lost::Closed) => return Err(Lost::Closed),
            }
            let deadline = deadline + queued.elapsed();
            *until = Some(deadline);
            lines.next(spec.bounded(deadline.saturating_duration_since(Instant::now()))).map(Some)
        });
        match outcome {
            Ok(Some(value)) => {
                if value["ok"] != true && !matches!(value["reason"].as_str(), Some("content_changed" | "encoding" | "loading")) {
                    prepared.interrupt();
                }
                let resident = Record::read(&prepared.folder)
                    .map_or(0, |r| r.processes.iter().filter(|p| p.alive()).map(|p| process::resident_kb(p.pid)).sum::<u64>());
                return Ok(Answered { value, started, config_limit, resident_mb: resident / 1024 });
            }
            Ok(None) => return Err(Reason::Busy),
            Err(Lost::Deadline) if spec.left() => return Err(Reason::Busy),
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

fn attached(prepared: &Prepared, request: &Value, limit: Duration, config_limit: bool) -> Result<Answered, Reason> {
    if !prepared.beating() || !prepared.usable() {
        return Err(Reason::Start);
    }
    let mut lines = Lines::send(&prepared.socket, request, limit).map_err(|_| Reason::BackendFailed)?;
    lines.next(limit).map_err(|_| Reason::Busy)?;
    let value = lines.next(limit).map_err(|_| Reason::Query)?;
    Ok(Answered { value, started: false, config_limit, resident_mb: 0 })
}

const PAUSE_AFTER: u32 = 2;
const PAUSED_NOTE: &str = "the backend is paused for this session after two failures in a row; a new session asks it again";

#[derive(Default, Deserialize, Serialize)]
struct Failures {
    count: u32,
    named: bool,
}

fn failures_file(folder: &Path) -> PathBuf {
    let session = crate::session_identity::env_session_id().unwrap_or_else(|| format!("parent {}", std::os::unix::process::parent_id()));
    folder.join(format!("failures-{}", &paths::digest(session.as_bytes())[..16]))
}

fn failures(file: &Path) -> Failures {
    std::fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn keep(file: &Path, held: &Failures) {
    let _ = serde_json::to_value(held).map(|value| crate::fsutil::write_json_atomic(file, &value));
}

pub(crate) struct File {
    pub(crate) content: Content,
}

pub(crate) struct Client<'a> {
    pub(crate) spec: Spec<'a>,
    pub(crate) reader: &'static dyn Language,
    pub(crate) listed: HashSet<String>,
    files: BTreeMap<String, Rc<File>>,
    pub(crate) unit: Unit,
    pub(crate) commits: Option<Commits>,
    pub(crate) started: bool,
    pub(crate) config_limit: bool,
    pub(crate) resident_mb: u64,
    pub(crate) notes: Vec<String>,
    asked: bool,
    until: Option<Instant>,
}

impl<'a> Client<'a> {
    pub(crate) fn new(spec: Spec<'a>) -> Result<Client<'a>, Reason> {
        let reader = spec.programs.group.spec().reader.ok_or(Reason::Language)?;
        let listed = spec.root.everything()?;
        if !reader.serves(&listed, &project_files(spec.root, &listed, spec.programs.group)) {
            return Err(Reason::Language);
        }
        Ok(Client {
            spec,
            reader,
            listed,
            files: BTreeMap::new(),
            unit: Unit::Utf16,
            commits: None,
            started: false,
            config_limit: false,
            resident_mb: 0,
            notes: Vec::new(),
            asked: false,
            until: None,
        })
    }

    pub(crate) fn group(&self) -> Group {
        self.spec.programs.group
    }

    pub(crate) fn hold(&mut self, name: &str, content: Content) {
        self.files.insert(name.to_string(), Rc::new(File { content }));
    }

    pub(crate) fn load(&mut self, name: &str) -> Result<Rc<File>, Reason> {
        if let Some(file) = self.files.get(name) {
            return Ok(file.clone());
        }
        let content = self.spec.root.member(&self.listed, name).ok_or(Reason::NotListed)?.read()?;
        let file = Rc::new(File { content });
        self.files.insert(name.to_string(), file.clone());
        Ok(file)
    }

    pub(crate) fn seen(&self) -> impl Iterator<Item = (&str, &str)> {
        self.files.iter().map(|(name, file)| (name.as_str(), &file.content.digest[..16]))
    }

    pub(crate) fn unchanged(&self) -> Result<(), Reason> {
        for (name, file) in &self.files {
            let now = self.spec.root.member(&self.listed, name).ok_or(Reason::ContentChanged)?.read();
            if now.is_ok_and(|now| now.digest == file.content.digest) {
                continue;
            }
            return Err(Reason::ContentChanged);
        }
        Ok(())
    }

    fn unpaused(&mut self) -> Result<(), Reason> {
        let file = failures_file(&folder_of(&self.spec)?);
        let held = failures(&file);
        if held.count < PAUSE_AFTER {
            return Ok(());
        }
        if !held.named && self.spec.reach == Reach::Start {
            self.notes.push(PAUSED_NOTE.to_string());
            keep(&file, &Failures { named: true, ..held });
        }
        Err(Reason::BackendPaused)
    }

    pub(crate) fn settle(&mut self, failed: Option<Reason>) {
        if !self.asked {
            return;
        }
        let Ok(folder) = folder_of(&self.spec) else { return };
        let file = failures_file(&folder);
        match failed {
            Some(Reason::Start | Reason::Query | Reason::BackendFailed | Reason::BackendIncompatible | Reason::BackendMissing) => {
                let count = failures(&file).count + 1;
                let named = count >= PAUSE_AFTER;
                if named {
                    self.notes.push(PAUSED_NOTE.to_string());
                }
                keep(&file, &Failures { count, named });
            }
            Some(_) => {}
            None => {
                let _ = std::fs::remove_file(file);
            }
        }
    }

    pub(crate) fn ask(&mut self, request: Value) -> Result<Value, Reason> {
        if !self.asked {
            self.unpaused()?;
            self.asked = true;
        }
        let sample = request["file"].as_str().ok_or(Reason::BackendFailed)?.to_string();
        let answered = query(&self.spec, &self.listed, &request, &sample, &mut self.until)?;
        self.started |= answered.started;
        self.config_limit |= answered.config_limit;
        self.resident_mb = answered.resident_mb;
        let value = answered.value;
        if value["ok"] != true {
            return Err(match value["reason"].as_str() {
                Some("content_changed") => Reason::ContentChanged,
                Some("encoding") => Reason::Encoding,
                Some("loading") => Reason::Loading,
                _ => Reason::BackendFailed,
            });
        }
        let commits = Commits::of(&value["commits"]);
        if commits.refused() {
            return Err(Reason::BackendVersion);
        }
        self.commits = Some(commits);
        for (name, digest) in value["files"].as_object().into_iter().flatten() {
            if digest.as_str() != Some(self.load(name)?.content.digest.as_str()) {
                return Err(Reason::ContentChanged);
            }
        }
        self.unit = value["encoding"].as_str().and_then(Unit::parse).ok_or(Reason::BackendIncompatible)?;
        Ok(value)
    }

    pub(crate) fn outlines(&mut self, names: &[String]) -> Result<BTreeMap<String, Outline>, Reason> {
        let mut found = BTreeMap::new();
        let Some((first, rest)) = names.split_first() else { return Ok(found) };
        let value = self.ask(json!({"op": "symbols", "file": first, "open": rest, "outline": true}))?;
        for name in names {
            let file = self.load(name)?;
            let raw = value["outlines"].get(name).ok_or(Reason::BackendFailed)?;
            found.insert(name.clone(), overview::outline(raw, &file.content.text, self.unit, (self.reader.container(), self.reader.member()))?);
        }
        Ok(found)
    }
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

fn facts(record: Option<&Record>) -> Value {
    match record {
        Some(record) => {
            let alive: Vec<&Proc> = record.processes.iter().filter(|p| p.alive()).collect();
            let resident: u64 = alive.iter().map(|p| process::resident_kb(p.pid)).sum();
            json!({"running": true, "pid": record.pid, "processes": alive.len(), "rss_mb": resident / 1024, "started_at": record.started_at, "idle_secs": record.idle_secs, "queries": record.queries})
        }
        None => json!({"running": false, "pid": null, "processes": 0, "rss_mb": 0, "started_at": null, "idle_secs": null, "queries": 0}),
    }
}

pub(crate) fn live(root: &Root) -> Vec<Group> {
    let records: Vec<Record> =
        folders(Some(root)).iter().filter_map(|f| Record::read(f)).filter(|r| r.leader().alive()).collect();
    Group::ALL.into_iter().filter(|group| records.iter().any(|r| r.group == group.word())).collect()
}

pub(crate) fn status(root: &Root) -> Value {
    let records: Vec<Record> =
        folders(Some(root)).iter().filter_map(|f| Record::read(f)).filter(|r| r.leader().alive()).collect();
    let mut backends = Vec::new();
    let mut running = Vec::new();
    for group in Group::ALL {
        let held = records.iter().find(|r| r.group == group.word());
        let mut entry = facts(held);
        if held.is_some() {
            running.push(entry.clone());
        }
        entry["group"] = json!(group.word());
        backends.push(entry);
    }
    let mut total = running.first().cloned().unwrap_or_else(|| facts(None));
    if running.len() > 1 {
        total["pid"] = Value::Null;
        for key in ["processes", "rss_mb", "queries"] {
            total[key] = json!(running.iter().filter_map(|entry| entry[key].as_u64()).sum::<u64>());
        }
    }
    total["backends"] = json!(backends);
    total
}
