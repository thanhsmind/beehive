use super::charge::{measure, Usage};
use super::record::{stamp, Held, Outcome, Record, State, TempPath, DATA, KEPT, LOCK_FILE, TEMPLATE};
use super::reclaim::{self, Actor, Freed};
use super::{audit, shared, Feature, KeepPath, Limits, Refusal, Store};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

pub(crate) const EXIT_STORAGE_LIMIT: u8 = 90;
pub(crate) const EXIT_STOPPED: u8 = 130;
#[cfg(unix)]
const GROUP_WAIT: Duration = Duration::from_secs(2);
const PIPE_WAIT: Duration = Duration::from_secs(2);

#[cfg(unix)]
fn group_ended(pid: u32) -> bool {
    let began = Instant::now();
    loop {
        // SAFETY: signal 0 only asks whether the process group that this module made still has a member.
        let gone = unsafe { libc::kill(-(pid as i32), 0) } != 0 && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH);
        if gone || began.elapsed() >= GROUP_WAIT {
            return gone;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[cfg(not(unix))]
fn group_ended(_pid: u32) -> bool {
    false
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Holder {
    pub(crate) run_id: String,
    pub(crate) checkout: PathBuf,
    pub(crate) charge: u64,
}

pub(crate) struct Measured {
    pub(crate) total: Usage,
    pub(crate) holders: Vec<Holder>,
    pub(crate) runs: Vec<(PathBuf, Usage)>,
}

pub(crate) fn measure_feature(store: &Store, feature: &Feature) -> Measured {
    let mut seen = HashSet::new();
    let mut measured = Measured { total: Usage::default(), holders: Vec::new(), runs: Vec::new() };
    for (checkout, dir) in store.run_dirs(feature) {
        let usage = measure(&dir, &mut seen);
        let run_id = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        measured.total.add(&usage);
        measured.holders.push(Holder { run_id, checkout, charge: usage.charge });
        measured.runs.push((dir, usage));
    }
    measured.holders.sort_by_key(|holder| std::cmp::Reverse(holder.charge));
    measured
}

pub(crate) fn limit_text(feature: &Feature, total: u64, limit: u64, holders: &[Holder]) -> String {
    let named: Vec<String> = holders
        .iter()
        .take(5)
        .map(|h| format!("\n  run {} holds {} bytes in {}\n    a person can free an ended run: bee storage clean --run {} --apply", h.run_id, h.charge, h.checkout.display(), h.run_id))
        .collect();
    format!("storage_limit: the test data of feature {} is {total} bytes and the limit is {limit} bytes. `bee storage status` shows all runs.{}", feature.as_str(), named.concat())
}

struct Meter {
    pace: shared::Pace,
    own_when_under: u64,
    total: u64,
}

pub(crate) struct Run {
    store: Store,
    held: Held,
    limits: Limits,
    actor: Actor,
    meter: Meter,
    outcome: Option<Outcome>,
    exit_code: Option<i32>,
    groups_ended: bool,
}

pub(crate) enum Data {
    Freed(Value),
    WaitsForOwner(String),
    Retained(String),
    Refused(Refusal),
}

pub(crate) struct Ended {
    pub(crate) outcome: Outcome,
    pub(crate) data: Data,
    pub(crate) keep_problems: Vec<String>,
    pub(crate) limit_text: Option<String>,
}

fn new_id() -> String {
    let millis = chrono::Utc::now().timestamp_millis();
    format!("r{millis:x}-{}", std::process::id())
}

pub(crate) fn start(store: &Store, feature: Feature, keep: Vec<KeepPath>) -> Result<Run, Refusal> {
    let actor = Actor::current();
    let limits = Limits::read(&[&store.checkout, &store.main]);
    let runs = Store::prepare(&store.checkout)?;
    reclaim::sweep(store, std::slice::from_ref(&feature), None, true, &actor);
    let before = measure_feature(store, &feature);
    let failed = |e: std::io::Error| Refusal::new("degraded", format!("bee cannot make or lock a run folder: {e}"));
    if before.total.charge >= limits.test_data_bytes {
        let text = limit_text(&feature, before.total.charge, limits.test_data_bytes, &before.holders);
        let detail = json!({"feature": feature.as_str(), "charge": before.total.charge, "limit": limits.test_data_bytes});
        audit::append(store, None, &actor, "refused", "storage_limit", detail).map_err(failed)?;
        return Err(Refusal::new("storage_limit", text));
    }
    let folder = runs.join(feature.as_str());
    match std::fs::create_dir(&folder) {
        Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => return Err(failed(e)),
        _ => {}
    }
    super::store::plain_folder(&folder)?;
    let base = new_id();
    let mut run_id = base.clone();
    let mut again = 0;
    loop {
        match std::fs::create_dir(folder.join(&run_id)) {
            Ok(()) => break,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && again < 100 => {
                again += 1;
                run_id = format!("{base}-{again}");
            }
            Err(e) => return Err(failed(e)),
        }
    }
    let mut record = Record::new(store, feature, run_id, keep);
    let dir = record.dir();
    let alive = shared::lock(&dir.join(LOCK_FILE), true).map_err(failed)?;
    record.write().map_err(failed)?;
    for part in [DATA.to_string(), format!("{DATA}/tmp"), KEPT.to_string(), TEMPLATE.to_string()] {
        std::fs::create_dir(dir.join(part)).map_err(failed)?;
    }
    shorten_temp(&mut record).map_err(failed)?;
    let own = measure(&dir, &mut HashSet::new()).charge;
    Ok(Run {
        store: store.clone(),
        held: Held::new(record, alive),
        limits,
        actor,
        meter: Meter { pace: shared::Pace::new(), own_when_under: own, total: 0 },
        outcome: None,
        exit_code: None,
        groups_ended: true,
    })
}

#[cfg(unix)]
fn link_folder(target: &Path, link: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

#[cfg(not(unix))]
fn link_folder(_target: &Path, _link: &Path) -> std::io::Result<()> {
    Err(std::io::Error::other("this system gets no short link"))
}

fn shorten_temp(record: &mut Record) -> std::io::Result<()> {
    let target = record.long_temp();
    let base = std::env::temp_dir();
    let mut why = format!("{} is not an absolute folder", base.display());
    for attempt in 0..16 {
        if !base.is_absolute() {
            break;
        }
        let digest = format!("{:x}", Sha256::digest(format!("{}/{attempt}", target.display()).as_bytes()));
        let link = base.join(format!("bee-{}", &digest[..10]));
        record.temp = Some(TempPath::Short(link.clone()));
        record.write()?;
        match link_folder(&target, &link) {
            Ok(()) => return Ok(()),
            Err(e) => {
                why = format!("bee cannot make {}: {e}", link.display());
                if e.kind() != std::io::ErrorKind::AlreadyExists {
                    break;
                }
            }
        }
    }
    record.temp = Some(TempPath::Long(why));
    record.write()
}

struct Drain {
    bytes: Arc<Mutex<Vec<u8>>>,
    reader: std::thread::JoinHandle<()>,
}

impl Drain {
    fn of<R: Read + Send + 'static>(pipe: Option<R>) -> Drain {
        let bytes = Arc::new(Mutex::new(Vec::new()));
        let held = Arc::downgrade(&bytes);
        let reader = std::thread::spawn(move || {
            let Some(mut pipe) = pipe else { return };
            let mut block = [0; 8192];
            loop {
                match pipe.read(&mut block) {
                    Ok(0) => return,
                    Ok(read) => {
                        if let Some(bytes) = held.upgrade() {
                            bytes.lock().unwrap_or_else(PoisonError::into_inner).extend_from_slice(&block[..read]);
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                    Err(_) => return,
                }
            }
        });
        Drain { bytes, reader }
    }

    fn take_by(self, deadline: Instant) -> Vec<u8> {
        while !self.reader.is_finished() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        std::mem::take(&mut *self.bytes.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

impl Run {
    pub(crate) fn id(&self) -> &str {
        &self.held.record.run_id
    }

    fn over_limit(&mut self) -> bool {
        let began = Instant::now();
        let measured = measure_feature(&self.store, &self.held.record.feature);
        self.meter.pace.ran(began);
        let dir = self.held.record.dir();
        let own = measured.runs.iter().find(|(run, _)| *run == dir).map_or(0, |(_, usage)| usage.charge);
        self.meter.total = measured.total.charge;
        if measured.total.charge <= self.limits.test_data_bytes {
            self.meter.own_when_under = own;
            return false;
        }
        own > self.meter.own_when_under
    }

    pub(crate) fn execute(&mut self, command: &mut Command) -> std::io::Result<Output> {
        if self.outcome == Some(Outcome::StorageLimit) || self.outcome == Some(Outcome::Stopped) {
            return Err(std::io::Error::other("this run was stopped and starts no other command"));
        }
        let dir = self.held.record.dir();
        let data = dir.join(DATA);
        let temp = self.held.record.temp_dir();
        let ceiling = std::env::join_paths([&data, &dir]).map_err(std::io::Error::other)?;
        command
            .env("TMPDIR", &temp)
            .env("TMP", &temp)
            .env("TEMP", &temp)
            .env("GIT_CEILING_DIRECTORIES", ceiling)
            .env("BEE_RUN_DIR", &data)
            .env("GIT_TEMPLATE_DIR", dir.join(TEMPLATE));
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(command, 0);
        command.stdin(Stdio::null());
        self.held.lend_lock(command);
        let _signals = shared::Signals::watch();
        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(e) => {
                self.outcome = Some(Outcome::Failed);
                self.exit_code = Some(127);
                return Err(e);
            }
        };
        let (out, err) = (Drain::of(child.stdout.take()), Drain::of(child.stderr.take()));
        let (status, mut stop) = shared::wait_or_stop(&mut child, || {
            if shared::interrupted() {
                Some(Outcome::Stopped)
            } else {
                (self.meter.pace.due() && self.over_limit()).then_some(Outcome::StorageLimit)
            }
        })?;
        shared::kill_group(child.id());
        self.groups_ended &= group_ended(child.id());
        let deadline = Instant::now() + PIPE_WAIT;
        let (stdout, stderr) = (out.take_by(deadline), err.take_by(deadline));
        if stop.is_none() && self.over_limit() {
            stop = Some(Outcome::StorageLimit);
        }
        if stop.is_none() && shared::interrupted() {
            stop = Some(Outcome::Stopped);
        }
        let outcome = stop.unwrap_or(if status.success() { Outcome::Passed } else { Outcome::Failed });
        let exit_code = status.code().unwrap_or(1);
        if self.outcome.is_none_or(|before| before == Outcome::Passed) {
            self.outcome = Some(outcome);
            self.exit_code = Some(exit_code);
        }
        if stop.is_some() {
            self.outcome = stop;
        }
        Ok(Output { status, stdout, stderr })
    }

    pub(crate) fn end(self) -> Result<Ended, Refusal> {
        let Run { store, held, limits, actor, meter, outcome, exit_code, groups_ended } = self;
        let outcome = outcome.unwrap_or(Outcome::Failed);
        let record = held.record.clone();
        let dir = record.dir();
        let failed = |e: std::io::Error| Refusal::new("degraded", format!("bee cannot write the end of run {}: {e}", record.run_id));
        let mut state = State::ended(outcome, record.now(), exit_code);
        state.keep_problems = reclaim::keep(&record);
        state.write(&dir).map_err(failed)?;
        let held = held.retake().ok();
        let busy = reclaim::in_use(&record, held.is_none());
        if busy.is_none() {
            state.free_at_once = outcome == Outcome::Passed && groups_ended && state.keep_problems.is_empty();
            state.write(&dir).map_err(failed)?;
            if actor.may_remove() {
                reclaim::drop_temp_link(&record);
            }
        }
        let limit_text = (outcome == Outcome::StorageLimit).then(|| {
            let measured = measure_feature(&store, &record.feature);
            limit_text(&record.feature, meter.total, limits.test_data_bytes, &measured.holders)
        });
        if matches!(outcome, Outcome::StorageLimit | Outcome::Stopped) {
            let detail = json!({"charge": meter.total, "limit": limits.test_data_bytes});
            audit::append(&store, Some(&record), &actor, "stopped", outcome.as_str(), detail).map_err(failed)?;
        }
        let data = match (held, busy) {
            (Some(held), None) if state.free_at_once => match reclaim::free(&store, &held, &mut state, &actor, "passed") {
                Ok(Freed::Removed(detail)) => Data::Freed(detail),
                Ok(Freed::Nothing) => Data::Freed(Value::Null),
                Ok(Freed::WaitsForOwner(command)) => Data::WaitsForOwner(command),
                Err(why) => Data::Refused(why),
            },
            (_, Some(why)) if outcome == Outcome::Passed => {
                audit::append(&store, Some(&record), &actor, "refused", why.kind, json!({"asked_for": "passed", "why": why.message})).map_err(failed)?;
                Data::Refused(why)
            }
            _ => Data::Retained(stamp(reclaim::free_at(&state))),
        };
        Ok(Ended { outcome, data, keep_problems: state.keep_problems, limit_text })
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn captured_output_does_not_wait_for_a_descendant_that_keeps_the_pipe() {
        let base = tempfile::tempdir().unwrap().keep();
        let store = Store::of(&base);
        let mut run = start(&store, Feature::parse("f").unwrap(), Vec::new()).unwrap();
        let mut command = Command::new("sh");
        command.args(["-c", "setsid sleep 6 & echo said"]).stdout(Stdio::piped()).stderr(Stdio::piped());
        let began = Instant::now();
        let output = run.execute(&mut command).unwrap();
        let waited = began.elapsed();
        let ended = run.end().unwrap();

        assert!(waited < Duration::from_secs(5), "{waited:?}");
        assert_eq!(output.stdout, b"said\n");
        let Data::Refused(why) = ended.data else { panic!("the holder of the data is not reported") };
        assert_eq!(why.kind, "in_use", "{}", why.message);
        assert!(why.message.contains("process "), "{}", why.message);
    }
}
