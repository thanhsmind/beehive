use super::record::{stamp, DATA, KEPT, LOCK_FILE, OWNER_FILE, STATE_FILE, TEMPLATE};
use super::reclaim::{self, Actor, Found};
use super::run::measure_feature;
use super::store::{children, plain_folder};
use super::{cache, growth, limits, logs, shared, Feature, Limits, Store};
use serde_json::{json, Value};
use std::path::Path;
use std::process::{Command, Stdio};

const KNOWN: [&str; 6] = [OWNER_FILE, STATE_FILE, LOCK_FILE, DATA, KEPT, TEMPLATE];

fn writable(dir: &Path) -> Result<(), String> {
    shared::lock(&dir.join(".probe.lock"), true).map(drop).or_else(|e| match e.kind() {
        std::io::ErrorKind::WouldBlock => Ok(()),
        _ => Err(format!("bee cannot write or lock in {}: {e}", dir.display())),
    })
}

pub(crate) fn scope(store: &Store) -> (&'static str, Option<String>) {
    let shared_dir = limits::shared_cache_dir();
    let checked = Store::prepare(&store.checkout)
        .map_err(|why| why.message)
        .and_then(|runs| writable(&runs))
        .and_then(|()| shared_dir.as_deref().map_or(Ok(()), writable))
        .and_then(|()| cache::dir().filter(|dir| shared_dir.is_none() && dir.is_dir()).map_or(Ok(()), |dir| writable(&dir)));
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

fn exclusive_and_set_shared(table: &str) -> Option<u64> {
    let mut lines = table.lines();
    let header: Vec<&str> = lines.next()?.split_whitespace().collect();
    if header != ["Total", "Exclusive", "Set", "shared", "Filename"] {
        return None;
    }
    let mut row = lines.next()?.split_whitespace().skip(1).map(str::parse::<u64>);
    row.next()?.ok()?.checked_add(row.next()?.ok()?)
}

fn physical(folder: &Path) -> Option<u64> {
    plain_folder(folder).ok()?;
    let out = Command::new("btrfs").args(["filesystem", "du", "-s", "--raw", "--"]).arg(folder).env("LC_ALL", "C").stdin(Stdio::null()).output().ok()?;
    if !out.status.success() {
        return None;
    }
    exclusive_and_set_shared(&String::from_utf8_lossy(&out.stdout))
}

fn physical_of_feature(store: &Store, feature: &Feature) -> Option<u64> {
    let folders = store.checkouts().into_iter().map(|checkout| Store::runs_of(&checkout).join(feature.as_str()));
    folders.filter(|folder| std::fs::symlink_metadata(folder).is_ok()).try_fold(0, |sum: u64, folder| sum.checked_add(physical(&folder)?))
}

pub(crate) fn report(store: &Store, with_physical: bool) -> Value {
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
                    row["processes"] = json!(reclaim::users(&dir, true));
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
                    row["processes"] = json!(if data { reclaim::users(&dir, false) } else { Vec::new() });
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
            if let Some((dir, usage)) = measured.runs.iter().find(|(dir, _)| row["path"] == *dir.to_string_lossy()) {
                row["usage"] = usage.json();
                if let Some(bytes) = physical(dir).filter(|_| with_physical) {
                    row["usage"]["physical_estimate"] = json!(bytes);
                }
            }
            runs.push(row);
        }
        let mut usage = measured.total.json();
        if let Some(bytes) = with_physical.then(|| physical_of_feature(store, &feature)).flatten() {
            usage["physical_estimate"] = json!(bytes);
        }
        features.push(json!({
            "feature": feature.as_str(),
            "limit": limits.test_data_bytes,
            "usage": usage,
            "test_clock": test_clock,
            "runs": runs,
        }));
    }
    let waiting_logs: Vec<Value> = store
        .checkouts()
        .iter()
        .flat_map(|checkout| logs::dropping(checkout).into_iter().map(move |log| (checkout, log)))
        .map(|(checkout, log)| {
            json!({
                "path": log.file.to_string_lossy(),
                "bytes": log.bytes,
                "limit": log.limit,
                "waits_for_owner": !actor.may_remove(),
                "command": logs::owner_command(checkout),
            })
        })
        .collect();
    json!({
        "logs": waiting_logs,
        "scope": scope,
        "degraded_reason": degraded,
        "limits": limits.json(),
        "ignored": limits.ignored,
        "actor": actor.name(),
        "may_remove": actor.may_remove(),
        "agent_reclaim": {"answer": allowed, "source": source},
        "features": features,
        "scratch": growth::measure_now(store),
    })
}

#[cfg(test)]
mod tests {
    use super::exclusive_and_set_shared;

    #[test]
    fn the_estimate_is_exclusive_plus_set_shared_and_anything_else_is_not_a_number() {
        let table = "     Total   Exclusive  Set shared  Filename\n     12288        4096        8000  /a b\n";
        assert_eq!(exclusive_and_set_shared(table), Some(12096));
        assert_eq!(exclusive_and_set_shared("ERROR: not a btrfs file system\n"), None);
        assert_eq!(exclusive_and_set_shared("     Total   Exclusive  Set shared  Filename\n 1 - - /a\n"), None);
    }
}
