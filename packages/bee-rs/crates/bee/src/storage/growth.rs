use super::charge::{measure, Usage};
use super::reclaim::Actor;
use super::record::stamp;
use super::{audit, shared, Limits, Refusal, Store};
use chrono::{DateTime, Utc};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

pub(crate) const SCRATCH: [&str; 2] = ["tmp", "spikes"];
const MEASURE_TIME: Duration = Duration::from_millis(1500);
const REUSE_MILLIS: i64 = 60_000;
const BASELINE: &str = "baseline";
pub(crate) const BACKGROUND_FLAG: &str = "--background-measure";

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Growth {
    Within { stored_secs_ago: Option<i64> },
    Over { grown: u64, limit: u64, incomplete: bool, stored_secs_ago: Option<i64> },
    Unmeasured,
    BaselineLost(PathBuf),
}

#[derive(Debug, Clone, Copy)]
struct Seen {
    baseline: u64,
    charge: u64,
    incomplete: bool,
    at_millis: i64,
}

#[derive(Debug, Clone, Copy, Default)]
struct Stored {
    seen: Option<Seen>,
    timed_out_at_millis: Option<i64>,
}

enum Read {
    Lost,
    Found(Stored),
}

fn file_of(store: &Store) -> PathBuf {
    Store::runs_of(&store.main).join("growth.json")
}

fn read(store: &Store) -> Read {
    let parsed = match std::fs::read(file_of(store)) {
        Ok(raw) => serde_json::from_slice::<Value>(&raw).ok(),
        Err(e) if e.kind() == ErrorKind::NotFound => {
            let had_one = audit::rows(store).map_or(true, |rows| rows.iter().any(|row| row["action"] == BASELINE));
            return if had_one { Read::Lost } else { Read::Found(Stored::default()) };
        }
        Err(_) => None,
    };
    let Some(value) = parsed else { return Read::Lost };
    let Some(at_millis) = value["seen_at_millis"].as_i64() else { return Read::Lost };
    let seen = value[BASELINE].as_u64().zip(value["charge"].as_u64()).map(|(baseline, charge)| Seen {
        baseline,
        charge,
        incomplete: value["incomplete"] == true,
        at_millis,
    });
    Read::Found(Stored { seen, timed_out_at_millis: value["timed_out_at_millis"].as_i64() })
}

fn write(store: &Store, stored: &Stored, now: DateTime<Utc>) -> Result<(), String> {
    Store::prepare(&store.main).map_err(|why| why.message)?;
    let at_millis = stored.seen.map_or(now.timestamp_millis(), |seen| seen.at_millis);
    let row = json!({
        BASELINE: stored.seen.map(|seen| seen.baseline),
        "charge": stored.seen.map(|seen| seen.charge),
        "incomplete": stored.seen.is_some_and(|seen| seen.incomplete),
        "seen_at_millis": at_millis,
        "seen_at": time_of(at_millis),
        "timed_out_at_millis": stored.timed_out_at_millis,
    });
    let file = file_of(store);
    crate::fsutil::write_json_atomic(&file, &row).map_err(|e| format!("bee cannot write {}: {e}", file.display()))
}

fn time_of(millis: i64) -> Option<String> {
    DateTime::from_timestamp_millis(millis).map(stamp)
}

fn fresh(millis: i64, now: DateTime<Utc>) -> bool {
    (0..REUSE_MILLIS).contains(&(now.timestamp_millis() - millis))
}

fn within_time<T: Send + 'static>(limit: Duration, work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (done, result) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = done.send(work());
    });
    result.recv_timeout(limit).ok()
}

fn scratch_usage(store: Store) -> Usage {
    let mut seen = HashSet::new();
    let mut total = Usage::default();
    for checkout in store.checkouts() {
        for area in SCRATCH {
            total.add(&measure(&checkout.join(".bee").join(area), &mut seen));
        }
    }
    total
}

fn judge(seen: Option<Seen>, limit: u64, stored_secs_ago: Option<i64>) -> Growth {
    let Some(seen) = seen else { return Growth::Unmeasured };
    let grown = seen.charge.saturating_sub(seen.baseline);
    if grown > limit { Growth::Over { grown, limit, incomplete: seen.incomplete, stored_secs_ago } } else { Growth::Within { stored_secs_ago } }
}

fn limit_of(store: &Store) -> u64 {
    Limits::read(&[&store.checkout, &store.main]).test_data_bytes
}

struct Settled {
    stored: Stored,
    not_stored: Option<String>,
}

fn settle(store: &Store, usage: &Usage, began: DateTime<Utc>, guard: bool) -> Result<Settled, PathBuf> {
    let Read::Found(before) = read(store) else { return Err(file_of(store)) };
    let now = Utc::now();
    let newer = before.seen.is_some_and(|seen| seen.at_millis > began.timestamp_millis());
    let seen = before.seen.filter(|_| newer).unwrap_or(Seen {
        baseline: before.seen.map_or(usage.charge, |seen| if usage.unreadable.is_empty() { seen.baseline.min(usage.charge) } else { seen.baseline }),
        charge: usage.charge,
        incomplete: !usage.unreadable.is_empty(),
        at_millis: now.timestamp_millis(),
    });
    let stored = Stored { seen: Some(seen), timed_out_at_millis: before.timed_out_at_millis.filter(|_| !guard) };
    let not_stored = write(store, &stored, now).err();
    if before.seen.is_none() && not_stored.is_none() {
        let _ = audit::append(store, None, &Actor::current(), BASELINE, "first_measurement", json!({"charge": usage.charge}));
    }
    Ok(Settled { stored, not_stored })
}

fn check_with(store: &Store, measure: impl FnOnce() -> Option<Usage>) -> Growth {
    let limit = limit_of(store);
    let now = Utc::now();
    let ago = |seen: Seen| Some((now.timestamp_millis() - seen.at_millis).max(0) / 1000);
    let Read::Found(stored) = read(store) else { return Growth::BaselineLost(file_of(store)) };
    if stored.seen.is_some_and(|seen| fresh(seen.at_millis, now)) && judge(stored.seen, limit, None) == (Growth::Within { stored_secs_ago: None }) {
        return Growth::Within { stored_secs_ago: None };
    }
    if stored.timed_out_at_millis.is_some_and(|at| fresh(at, now)) {
        return judge(stored.seen, limit, stored.seen.and_then(ago));
    }
    match measure() {
        Some(usage) => match settle(store, &usage, now, true) {
            Ok(settled) => judge(settled.stored.seen, limit, None),
            Err(file) => Growth::BaselineLost(file),
        },
        None => {
            let Read::Found(mut latest) = read(store) else { return Growth::BaselineLost(file_of(store)) };
            latest.timed_out_at_millis = Some(now.timestamp_millis());
            let _ = write(store, &latest, now);
            judge(latest.seen, limit, latest.seen.and_then(ago))
        }
    }
}

pub(crate) fn check(store: &Store) -> Growth {
    let measured = store.clone();
    let mut timed_out = false;
    let judged = check_with(store, || {
        let usage = within_time(MEASURE_TIME, move || scratch_usage(measured));
        timed_out = usage.is_none();
        usage
    });
    if timed_out {
        start_background_measurement(store);
    }
    judged
}

fn start_background_measurement(store: &Store) {
    let Ok(program) = std::env::current_exe() else { return };
    if program.file_stem().is_none_or(|name| name != "bee") {
        return;
    }
    let mut command = Command::new(program);
    command
        .args(["storage", "status", BACKGROUND_FLAG])
        .current_dir(&store.checkout)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let _ = command.spawn();
}

pub(crate) fn measure_alone(store: &Store) {
    if Store::prepare(&store.main).is_err() {
        return;
    }
    let Ok(_only_one) = shared::lock(&Store::runs_of(&store.main).join("growth.lock"), true) else { return };
    measure_now(store);
}

fn view(store: &Store, usage: &Usage, stored: Option<Stored>, not_stored: Option<String>) -> Value {
    let limit = limit_of(store);
    let seen = stored.and_then(|stored| stored.seen);
    let timed_out = stored.and_then(|stored| stored.timed_out_at_millis);
    let grown = seen.map(|seen| usage.charge.saturating_sub(seen.baseline));
    let state = match (stored, grown) {
        (None, _) => "baseline_lost",
        (_, Some(grown)) if grown > limit => "over",
        (_, Some(_)) => "within",
        (_, None) => "no_baseline",
    };
    json!({
        "state": state,
        "baseline": seen.map(|seen| seen.baseline),
        "charge": usage.charge,
        "growth": grown,
        "limit": limit,
        "measured_at": stamp(Utc::now()),
        "incomplete": !usage.unreadable.is_empty(),
        "unreadable": usage.unreadable.iter().map(|path| path.to_string_lossy()).collect::<Vec<_>>(),
        "unmeasured": timed_out.is_some(),
        "guard_timed_out_at": timed_out.and_then(time_of),
        "baseline_lost": stored.is_none().then(|| file_of(store).to_string_lossy().into_owned()),
        "not_stored": not_stored,
        "not_seen": "the guard does not see a write through a hidden target",
    })
}

pub(crate) fn measure_now(store: &Store) -> Value {
    let began = Utc::now();
    let usage = scratch_usage(store.clone());
    match settle(store, &usage, began, false) {
        Ok(settled) => view(store, &usage, Some(settled.stored), settled.not_stored),
        Err(_) => view(store, &usage, None, None),
    }
}

pub(crate) fn owner_command_for_baseline(store: &Store) -> String {
    format!("cd '{}' && bee storage clean --new-baseline --apply", store.checkout.to_string_lossy().replace('\'', "'\\''"))
}

pub(crate) fn set_baseline(store: &Store, actor: &Actor, apply: bool) -> Result<Value, Refusal> {
    let failed = |why: String| Refusal::new("degraded", why);
    if apply && *actor != Actor::Person {
        let detail = json!({"asked_for": "new_baseline"});
        audit::append(store, None, actor, "refused", "owner_only", detail).map_err(|e| failed(e.to_string()))?;
        return Err(Refusal::new(
            "owner_only",
            format!("only a person at a terminal sets a new baseline, because a caller that sets its own baseline has no limit: {}", owner_command_for_baseline(store)),
        ));
    }
    let usage = scratch_usage(store.clone());
    let before = match read(store) {
        Read::Found(stored) => Some(stored),
        Read::Lost => None,
    };
    let old = before.and_then(|stored| stored.seen).map(|seen| seen.baseline);
    let decision = match (old == Some(usage.charge), apply) {
        (true, _) => "unchanged",
        (false, false) => "would set",
        (false, true) => {
            let now = Utc::now();
            let detail = json!({"charge": usage.charge, "before": old});
            audit::append(store, None, actor, BASELINE, "set_by_owner", detail).map_err(|e| failed(e.to_string()))?;
            let seen = Seen { baseline: usage.charge, charge: usage.charge, incomplete: !usage.unreadable.is_empty(), at_millis: now.timestamp_millis() };
            write(store, &Stored { seen: Some(seen), timed_out_at_millis: None }, now).map_err(failed)?;
            "set"
        }
    };
    Ok(json!({
        "apply": apply,
        "actor": actor.name(),
        "decision": decision,
        "baseline_before": old,
        "charge": usage.charge,
        "baseline_lost": before.is_none(),
        "incomplete": !usage.unreadable.is_empty(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_measurement_that_passes_its_time_gives_no_number() {
        let slow = within_time(Duration::from_millis(5), || std::thread::sleep(Duration::from_millis(500)));
        assert_eq!(slow, None);
        assert_eq!(within_time(Duration::from_secs(5), || 7), Some(7));
    }

    #[test]
    fn only_growth_above_the_limit_is_over() {
        let seen = |charge| Some(Seen { baseline: 1_000, charge, incomplete: false, at_millis: 0 });
        let within = Growth::Within { stored_secs_ago: None };
        assert_eq!(judge(seen(1_100), 100, None), within);
        assert_eq!(judge(seen(500), 100, None), within);
        assert_eq!(judge(seen(1_101), 100, None), Growth::Over { grown: 101, limit: 100, incomplete: false, stored_secs_ago: None });
        assert_eq!(judge(None, 100, None), Growth::Unmeasured);
    }

    #[test]
    fn a_guard_that_cannot_measure_judges_the_stored_charge_and_only_a_person_sets_a_new_baseline() {
        let base = tempfile::tempdir().unwrap().keep();
        let scratch = base.join(".bee/tmp");
        std::fs::create_dir_all(&scratch).unwrap();
        std::fs::write(base.join(".bee/config.json"), r#"{"storage": {"test_data_bytes": 100000}}"#).unwrap();
        let store = Store::of(&base);
        assert_eq!(check_with(&store, || None), Growth::Unmeasured);

        assert_eq!(measure_now(&store)["state"], "within");
        std::fs::write(scratch.join("grown"), vec![1u8; 200_000]).unwrap();
        let grown = measure_now(&store);
        assert_eq!((grown["state"].as_str(), grown["unmeasured"].as_bool()), (Some("over"), Some(true)), "{grown}");
        let judged = check_with(&store, || None);
        assert!(matches!(judged, Growth::Over { stored_secs_ago: Some(_), .. }), "{judged:?}");

        let refused = set_baseline(&store, &Actor::Agent("CLAUDECODE"), true).unwrap_err();
        assert_eq!(refused.kind, "owner_only");
        assert_eq!(set_baseline(&store, &Actor::Person, false).unwrap()["decision"], "would set");
        assert_eq!(measure_now(&store)["state"], "over");

        assert_eq!(set_baseline(&store, &Actor::Person, true).unwrap()["decision"], "set");
        std::fs::File::create(scratch.join("grown")).unwrap();
        let smaller = measure_now(&store);
        assert!(smaller["baseline"].as_u64() == smaller["charge"].as_u64() && smaller["growth"] == 0, "{smaller}");

        std::fs::write(file_of(&store), "not json").unwrap();
        assert_eq!(check_with(&store, || None), Growth::BaselineLost(file_of(&store)));
        assert_eq!(measure_now(&store)["state"], "baseline_lost");
        assert_eq!(set_baseline(&store, &Actor::Person, true).unwrap()["decision"], "set");
        assert_eq!(set_baseline(&store, &Actor::Person, true).unwrap()["decision"], "unchanged");
        assert_eq!(measure_now(&store)["state"], "within");
        let set = audit::rows(&store).unwrap().iter().filter(|row| row["reason"] == "set_by_owner").count();
        assert_eq!(set, 2);
    }
}
