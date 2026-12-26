use super::record::{stamp, DATA, KEPT, LOCK_FILE, OWNER_FILE, STATE_FILE, TEMPLATE};
use super::reclaim::{self, Actor, Found};
use super::run::measure_feature;
use super::store::children;
use super::{limits, shared, Limits, Store};
use serde_json::{json, Value};
use std::path::Path;

const KNOWN: [&str; 6] = [OWNER_FILE, STATE_FILE, LOCK_FILE, DATA, KEPT, TEMPLATE];

fn writable(dir: &Path) -> Result<(), String> {
    shared::lock(&dir.join(".probe.lock"), true).map(drop).or_else(|e| match e.kind() {
        std::io::ErrorKind::WouldBlock => Ok(()),
        _ => Err(format!("bee cannot write or lock in {}: {e}", dir.display())),
    })
}

fn scope(store: &Store) -> (&'static str, Option<String>) {
    let shared_dir = limits::shared_cache_dir();
    let checked = Store::prepare(&store.checkout)
        .map_err(|why| why.message)
        .and_then(|runs| writable(&runs))
        .and_then(|()| shared_dir.as_deref().map_or(Ok(()), writable));
    match checked {
        Err(reason) => ("degraded", Some(reason)),
        Ok(()) => (if shared_dir.is_some() { "machine" } else { "account" }, None),
    }
}

fn foreign(dir: &Path) -> Vec<String> {
    children(dir)
        .iter()
        .filter(|path| path.file_name().and_then(|n| n.to_str()).is_none_or(|name| !KNOWN.contains(&name) && !name.ends_with(".tmp")))
        .map(|path| path.to_string_lossy().into_owned())
        .collect()
}

pub(crate) fn report(store: &Store) -> Value {
    let actor = Actor::current();
    let limits = Limits::read(&[&store.checkout, &store.main]);
    let (scope, degraded) = scope(store);
    let (allowed, source) = reclaim::host_answer();
    let mut features = Vec::new();
    for feature in store.features() {
        let mut runs = Vec::new();
        let mut test_clock = false;
        let mut found: Vec<Value> = Vec::new();
        for (checkout, dir) in store.run_dirs(&feature) {
            let mut row = json!({"path": dir.to_string_lossy(), "checkout": checkout.to_string_lossy()});
            match reclaim::settle(store, &checkout, &dir) {
                Found::Unexplained(why) => {
                    row["state"] = json!("kept_unexplained");
                    row["kind"] = json!(why.kind);
                    row["reason"] = json!(why.message);
                }
                Found::Live(record) => {
                    row["run_id"] = json!(record.run_id);
                    row["state"] = json!("live");
                    row["test_clock"] = json!(record.test_clock);
                    test_clock |= record.test_clock;
                }
                Found::Ended(held, state) => {
                    let record = &held.record;
                    let data = reclaim::has_data(record);
                    let due = data && record.now() >= reclaim::free_at(&state);
                    let waits = data && (state.waits_for_owner || due) && !actor.may_remove();
                    row["run_id"] = json!(record.run_id);
                    row["state"] = json!(state.outcome.as_str());
                    row["exit_code"] = json!(state.exit_code);
                    row["ended_at"] = json!(stamp(state.ended_at));
                    row["data"] = json!(data);
                    row["free_at"] = json!(data.then(|| stamp(reclaim::free_at(&state))));
                    row["data_freed_at"] = json!(state.data_freed_at);
                    row["waits_for_owner"] = json!(waits);
                    row["command"] = json!(waits.then(|| reclaim::owner_command(record)));
                    row["left"] = json!(state.left);
                    row["keep_problems"] = json!(state.keep_problems);
                    row["test_clock"] = json!(record.test_clock);
                    test_clock |= record.test_clock;
                }
            }
            row["foreign"] = json!(foreign(&dir));
            found.push(row);
        }
        let measured = measure_feature(store, &feature);
        for mut row in found {
            if let Some((_, usage)) = measured.runs.iter().find(|(dir, _)| row["path"] == *dir.to_string_lossy()) {
                row["usage"] = usage.json();
            }
            runs.push(row);
        }
        features.push(json!({
            "feature": feature.as_str(),
            "limit": limits.test_data_bytes,
            "usage": measured.total.json(),
            "test_clock": test_clock,
            "runs": runs,
        }));
    }
    json!({
        "scope": scope,
        "degraded_reason": degraded,
        "limits": limits.json(),
        "ignored": limits.ignored,
        "actor": actor.name(),
        "may_remove": actor.may_remove(),
        "agent_reclaim": {"answer": allowed, "source": source},
        "features": features,
    })
}
