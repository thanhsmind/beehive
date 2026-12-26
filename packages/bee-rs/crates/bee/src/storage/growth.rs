use super::charge::{measure, Usage};
use super::reclaim::Actor;
use super::record::stamp;
use super::{audit, Limits, Store};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

pub(crate) const SCRATCH: [&str; 2] = ["tmp", "spikes"];
const MEASURE_TIME: Duration = Duration::from_millis(1500);
const REUSE_MILLIS: i64 = 60_000;
const BASELINE: &str = "baseline";

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Growth {
    Within,
    Over { grown: u64, limit: u64, incomplete: bool },
    Unmeasured,
    BaselineLost(PathBuf),
}

enum Stored {
    Never,
    Lost,
    Seen { baseline: Option<u64>, charge: Option<u64>, at_millis: i64 },
}

fn read(store: &Store, file: &PathBuf) -> Stored {
    let parsed = match std::fs::read(file) {
        Ok(raw) => serde_json::from_slice::<Value>(&raw).ok(),
        Err(e) if e.kind() == ErrorKind::NotFound => {
            let had_one = audit::rows(store).map_or(true, |rows| rows.iter().any(|row| row["action"] == BASELINE));
            return if had_one { Stored::Lost } else { Stored::Never };
        }
        Err(_) => None,
    };
    let Some(value) = parsed else { return Stored::Lost };
    let Some(at_millis) = value["seen_at_millis"].as_i64() else { return Stored::Lost };
    Stored::Seen { baseline: value[BASELINE].as_u64(), charge: value["charge"].as_u64(), at_millis }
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

fn judge(baseline: u64, charge: u64, limit: u64, incomplete: bool) -> Growth {
    let grown = charge.saturating_sub(baseline);
    if grown > limit { Growth::Over { grown, limit, incomplete } } else { Growth::Within }
}

pub(crate) fn check(store: &Store) -> Growth {
    let limit = Limits::read(&[&store.checkout, &store.main]).test_data_bytes;
    let file = Store::runs_of(&store.main).join("growth.json");
    let now = chrono::Utc::now();
    let baseline = match read(store, &file) {
        Stored::Lost => return Growth::BaselineLost(file),
        Stored::Never => None,
        Stored::Seen { baseline, charge, at_millis } => {
            if (0..REUSE_MILLIS).contains(&(now.timestamp_millis() - at_millis)) {
                match (baseline, charge) {
                    (_, None) => return Growth::Unmeasured,
                    (Some(baseline), Some(charge)) if judge(baseline, charge, limit, false) == Growth::Within => return Growth::Within,
                    _ => {}
                }
            }
            baseline
        }
    };
    let measured = {
        let store = store.clone();
        within_time(MEASURE_TIME, move || scratch_usage(store))
    };
    let charge = measured.as_ref().map(|usage| usage.charge);
    let first = baseline.is_none() && charge.is_some();
    let baseline = baseline.or(charge);
    if Store::prepare(&store.main).is_ok() {
        let row = json!({BASELINE: baseline, "charge": charge, "seen_at_millis": now.timestamp_millis(), "seen_at": stamp(now)});
        if crate::fsutil::write_json_atomic(&file, &row).is_ok() && first {
            let _ = audit::append(store, None, &Actor::current(), BASELINE, "first_measurement", json!({"charge": charge}));
        }
    }
    match (baseline, measured) {
        (Some(baseline), Some(usage)) => judge(baseline, usage.charge, limit, !usage.unreadable.is_empty()),
        _ => Growth::Unmeasured,
    }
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
        assert_eq!(judge(1_000, 1_100, 100, false), Growth::Within);
        assert_eq!(judge(1_000, 500, 100, false), Growth::Within);
        assert_eq!(judge(1_000, 1_101, 100, false), Growth::Over { grown: 101, limit: 100, incomplete: false });
    }
}
