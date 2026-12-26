use super::store::plain_folder;
use super::{Feature, KeepPath, Refusal, Store};
use chrono::{DateTime, SecondsFormat, Utc};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

const SCHEMA: &str = "bee-test-run/1";
pub(crate) const OWNER_FILE: &str = "owner.json";
pub(crate) const STATE_FILE: &str = "state.json";
pub(crate) const LOCK_FILE: &str = "alive.lock";
pub(crate) const DATA: &str = "data";
pub(crate) const KEPT: &str = "kept";
pub(crate) const TEMPLATE: &str = "git-template";
const TEST_CLOCK: &str = "BEE_STORAGE_TEST_CLOCK";

fn test_clock() -> Option<DateTime<Utc>> {
    let text = std::env::var(TEST_CLOCK).ok()?;
    Some(DateTime::parse_from_rfc3339(&text).ok()?.with_timezone(&Utc))
}

pub(crate) fn stamp(time: DateTime<Utc>) -> String {
    time.to_rfc3339_opts(SecondsFormat::Millis, true)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TempPath {
    Short(PathBuf),
    Long(String),
}

#[derive(Debug, Clone)]
pub(crate) struct Record {
    pub(crate) run_id: String,
    pub(crate) feature: Feature,
    pub(crate) checkout: PathBuf,
    pub(crate) repository: PathBuf,
    pub(crate) pid: u32,
    pub(crate) started_at: String,
    pub(crate) keep: Vec<KeepPath>,
    pub(crate) test_clock: bool,
    pub(crate) temp: Option<TempPath>,
}

fn seal(body: &Value) -> String {
    format!("{:x}", Sha256::digest(body.to_string().as_bytes()))
}

impl Record {
    pub(crate) fn new(store: &Store, feature: Feature, run_id: String, keep: Vec<KeepPath>) -> Record {
        let test_clock = test_clock();
        Record {
            run_id,
            feature,
            checkout: store.checkout.clone(),
            repository: store.repository.clone(),
            pid: std::process::id(),
            started_at: stamp(test_clock.unwrap_or_else(Utc::now)),
            keep,
            test_clock: test_clock.is_some(),
            temp: None,
        }
    }

    pub(crate) fn now(&self) -> DateTime<Utc> {
        test_clock().filter(|_| self.test_clock).unwrap_or_else(Utc::now)
    }

    pub(crate) fn dir(&self) -> PathBuf {
        Store::runs_of(&self.checkout).join(self.feature.as_str()).join(&self.run_id)
    }

    pub(crate) fn long_temp(&self) -> PathBuf {
        self.dir().join(DATA).join("tmp")
    }

    pub(crate) fn temp_dir(&self) -> PathBuf {
        let long = self.long_temp();
        match &self.temp {
            Some(TempPath::Short(link)) if std::fs::read_link(link).is_ok_and(|to| to == long) => link.clone(),
            _ => long,
        }
    }

    fn body(&self) -> Value {
        let mut body = json!({
            "schema": SCHEMA,
            "run_id": self.run_id,
            "feature": self.feature.as_str(),
            "checkout": self.checkout.to_string_lossy(),
            "repository": self.repository.to_string_lossy(),
            "pid": self.pid,
            "started_at": self.started_at,
            "keep": self.keep.iter().map(KeepPath::as_str).collect::<Vec<_>>(),
            "test_clock": self.test_clock,
        });
        match &self.temp {
            Some(TempPath::Short(link)) => body["temp_link"] = json!(link.to_string_lossy()),
            Some(TempPath::Long(why)) => body["temp_long"] = json!(why),
            None => {}
        }
        body
    }

    pub(crate) fn write(&self) -> std::io::Result<()> {
        let mut body = self.body();
        body["seal"] = Value::String(seal(&self.body()));
        crate::fsutil::write_json_atomic(&self.dir().join(OWNER_FILE), &body)
    }

    pub(crate) fn read(store: &Store, checkout: &Path, dir: &Path) -> Result<Record, Refusal> {
        plain_folder(dir)?;
        let file = dir.join(OWNER_FILE);
        let named = |why: &str| Refusal::new("not_owner", format!("{}: {why}", file.display()));
        if !std::fs::symlink_metadata(&file).is_ok_and(|m| m.is_file()) {
            return Err(named("the owner record is missing or is not a plain file"));
        }
        let raw = std::fs::read(&file).map_err(|_| named("the owner record cannot be read"))?;
        let v: Value = serde_json::from_slice(&raw).map_err(|_| named("the owner record is not JSON"))?;
        let text = |key: &str| v.get(key).and_then(Value::as_str).ok_or_else(|| named("a field of the owner record is missing"));
        let keep = v.get("keep").and_then(Value::as_array).ok_or_else(|| named("a field of the owner record is missing"))?;
        let temp = match (v.get("temp_link").and_then(Value::as_str), v.get("temp_long").and_then(Value::as_str)) {
            (Some(link), _) => Some(TempPath::Short(PathBuf::from(link))),
            (None, why) => why.map(|why| TempPath::Long(why.to_string())),
        };
        let record = Record {
            temp,
            run_id: text("run_id")?.to_string(),
            feature: Feature::parse(text("feature")?)?,
            checkout: PathBuf::from(text("checkout")?),
            repository: PathBuf::from(text("repository")?),
            pid: v.get("pid").and_then(Value::as_u64).and_then(|p| u32::try_from(p).ok()).ok_or_else(|| named("a field of the owner record is missing"))?,
            started_at: text("started_at")?.to_string(),
            keep: keep.iter().map(|k| KeepPath::parse(k.as_str().unwrap_or_default())).collect::<Result<_, _>>()?,
            test_clock: v.get("test_clock").and_then(Value::as_bool).ok_or_else(|| named("a field of the owner record is missing"))?,
        };
        if text("schema")? != SCHEMA || text("seal")? != seal(&record.body()) {
            return Err(named("the owner record was changed"));
        }
        if record.repository != store.repository {
            return Err(named("the owner record names another repository"));
        }
        if record.checkout != checkout || record.dir() != dir {
            return Err(named("the owner record names another folder"));
        }
        Ok(record)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Outcome {
    Passed,
    Failed,
    Stopped,
    StorageLimit,
    Crashed,
}

impl Outcome {
    const ALL: [Outcome; 5] = [Outcome::Passed, Outcome::Failed, Outcome::Stopped, Outcome::StorageLimit, Outcome::Crashed];

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Outcome::Passed => "passed",
            Outcome::Failed => "failed",
            Outcome::Stopped => "stopped",
            Outcome::StorageLimit => "storage_limit",
            Outcome::Crashed => "crashed",
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct State {
    pub(crate) outcome: Outcome,
    pub(crate) ended_at: DateTime<Utc>,
    pub(crate) exit_code: Option<i32>,
    pub(crate) free_at_once: bool,
    pub(crate) waits_for_owner: bool,
    pub(crate) data_freed_at: Option<String>,
    pub(crate) left: Vec<String>,
    pub(crate) keep_problems: Vec<String>,
}

impl State {
    pub(crate) fn ended(outcome: Outcome, ended_at: DateTime<Utc>, exit_code: Option<i32>) -> State {
        State { outcome, ended_at, exit_code, free_at_once: false, waits_for_owner: false, data_freed_at: None, left: Vec::new(), keep_problems: Vec::new() }
    }

    pub(crate) fn write(&self, dir: &Path) -> std::io::Result<()> {
        let body = json!({
            "result": self.outcome.as_str(),
            "ended_at": stamp(self.ended_at),
            "exit_code": self.exit_code,
            "free_at_once": self.free_at_once,
            "waits_for_owner": self.waits_for_owner,
            "data_freed_at": self.data_freed_at,
            "left": self.left,
            "keep_problems": self.keep_problems,
        });
        crate::fsutil::write_json_atomic(&dir.join(STATE_FILE), &body)
    }

    pub(crate) fn read(dir: &Path) -> Result<Option<State>, Refusal> {
        let file = dir.join(STATE_FILE);
        let bad = || Refusal::new("unreadable", format!("{} cannot be read", file.display()));
        match std::fs::symlink_metadata(&file) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Ok(meta) if meta.is_file() => {}
            _ => return Err(bad()),
        }
        let v: Value = serde_json::from_slice(&std::fs::read(&file).map_err(|_| bad())?).map_err(|_| bad())?;
        let strings = |key: &str| v[key].as_array().map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default();
        let outcome = Outcome::ALL.into_iter().find(|o| v["result"] == o.as_str()).ok_or_else(bad)?;
        let ended_at = v["ended_at"].as_str().and_then(|t| DateTime::parse_from_rfc3339(t).ok()).ok_or_else(bad)?;
        Ok(Some(State {
            outcome,
            ended_at: ended_at.with_timezone(&Utc),
            exit_code: v["exit_code"].as_i64().and_then(|c| i32::try_from(c).ok()),
            free_at_once: v["free_at_once"] == true,
            waits_for_owner: v["waits_for_owner"] == true,
            data_freed_at: v["data_freed_at"].as_str().map(str::to_string),
            left: strings("left"),
            keep_problems: strings("keep_problems"),
        }))
    }
}

pub(crate) struct Held {
    pub(crate) record: Record,
    file: File,
}

impl Held {
    pub(crate) fn new(record: Record, file: File) -> Held {
        Held { record, file }
    }

    pub(crate) fn retake(self) -> Result<Held, Record> {
        let Held { record, file } = self;
        drop(file);
        match super::shared::lock(&record.dir().join(LOCK_FILE), false) {
            Ok(file) => Ok(Held { record, file }),
            Err(_) => Err(record),
        }
    }

    #[cfg(unix)]
    pub(crate) fn lend_lock(&self, command: &mut std::process::Command) {
        use std::os::fd::AsRawFd;
        use std::os::unix::process::CommandExt;
        let fd = self.file.as_raw_fd();
        // SAFETY: the closure runs between fork and exec and only calls fcntl, which is async-signal-safe, on the lock handle that this run keeps open.
        unsafe {
            command.pre_exec(move || if libc::fcntl(fd, libc::F_SETFD, 0) == -1 { Err(std::io::Error::last_os_error()) } else { Ok(()) });
        }
    }

    #[cfg(not(unix))]
    pub(crate) fn lend_lock(&self, _command: &mut std::process::Command) {}

    #[cfg(unix)]
    pub(crate) fn still_holds(&self) -> bool {
        use std::os::unix::fs::MetadataExt;
        let held = self.file.metadata();
        let named = std::fs::symlink_metadata(self.record.dir().join(LOCK_FILE));
        matches!((held, named), (Ok(held), Ok(named)) if held.dev() == named.dev() && held.ino() == named.ino())
    }

    #[cfg(not(unix))]
    pub(crate) fn still_holds(&self) -> bool {
        self.file.metadata().is_ok() && std::fs::symlink_metadata(self.record.dir().join(LOCK_FILE)).is_ok_and(|m| m.is_file())
    }
}
