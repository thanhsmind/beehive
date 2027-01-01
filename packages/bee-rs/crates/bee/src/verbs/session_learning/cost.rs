use super::sources::{self, Bound, Role};
use super::store::Store;
use crate::hooks::session_close::{aggregate_usage, event_ms, read_jsonl, running_time_ms};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

const FIELDS: [&str; 8] =
    ["input", "cache_read", "cache_write", "output", "total", "model_turns", "tool_calls", "active_ms"];

type Numbers = [Option<f64>; 8];

fn add(into: &mut Numbers, from: Numbers) {
    for (sum, part) in into.iter_mut().zip(from) {
        *sum = sum.zip(part).map(|(a, b)| a + b);
    }
}

fn numbers(events: &[Value]) -> Numbers {
    let mut out: Numbers = [Some(0.0); 8];
    for (_, acc) in aggregate_usage(events).models.0 {
        let input = (!acc.lacks_input).then_some(acc.input);
        let read = (!acc.lacks_cache_read).then_some(acc.cache_read);
        let write = (!acc.lacks_cache_write).then_some(acc.cache_write);
        let total = input.zip(read).zip(write).map(|((i, r), w)| i + r + w + acc.output);
        let tools = acc.has_tool_source.then_some(acc.tool_calls as f64);
        add(&mut out, [input, read, write, Some(acc.output), total, Some(acc.turns as f64), tools, Some(0.0)]);
    }
    out[7] = Some(running_time_ms(events));
    out
}

fn subagents(transcript: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(transcript.with_extension("").join("subagents")) else { return Vec::new() };
    entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "jsonl")).collect()
}

fn session_numbers(feature: &str, bound: &Bound) -> Numbers {
    let keep = |events: Vec<Value>| -> Vec<Value> {
        events.into_iter().filter(|e| bound.covers(feature, event_ms(e)).is_ok()).collect()
    };
    let mut out = numbers(&keep(read_jsonl(&bound.path)));
    for file in subagents(&bound.path) {
        let mut part = numbers(&keep(read_jsonl(&file)));
        part[7] = Some(0.0);
        add(&mut out, part);
    }
    out
}

fn object(numbers: Option<Numbers>) -> Map<String, Value> {
    FIELDS
        .iter()
        .enumerate()
        .map(|(i, key)| (key.to_string(), numbers.and_then(|n| n[i]).map_or(Value::Null, |v| json!(v.round() as u64))))
        .collect()
}

fn sum(parts: impl Iterator<Item = Numbers>) -> Option<Numbers> {
    parts.reduce(|mut a, b| {
        add(&mut a, b);
        a
    })
}

pub(super) fn cost(main: &Path, feature: &str, store: &Store) -> Value {
    let bound = sources::bind(main, feature, store, false);
    let dev = sum(bound.sessions.iter().map(|b| session_numbers(feature, b)));

    let jobs: Vec<&str> = store.runs.iter().filter_map(|r| r.get("job_id").and_then(Value::as_str)).collect();
    let transcripts: Vec<Bound> = jobs
        .iter()
        .filter_map(|job| {
            let file = main.join(".bee").join("mailbox").join(job).join("activity.json");
            let activity: Value = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
            let path = PathBuf::from(activity.get("transcript_path")?.as_str()?);
            path.is_file().then(|| Bound { sid: String::new(), path, role: Role::Worker { job: job.to_string() } })
        })
        .collect();
    let complete = !jobs.is_empty() && transcripts.len() == jobs.len();
    let upkeep = sum(transcripts.iter().map(|b| session_numbers(feature, b))).filter(|_| complete);
    let wall: Option<u64> = store
        .runs
        .iter()
        .filter_map(|r| r.get("wall_ms").and_then(Value::as_u64))
        .reduce(|a, b| a + b);
    let total = dev.zip(upkeep).map(|(mut a, b)| {
        add(&mut a, b);
        a
    });

    let listed = |key: &str| {
        store.runs.iter().map(|r| r.get(key).and_then(Value::as_u64).unwrap_or(0)).sum::<u64>()
    };
    let mut dev_out = object(dev);
    if dev.is_none() {
        dev_out.insert("reason".into(), json!("no finished bound transcript"));
    }
    let mut upkeep_out = object(upkeep);
    upkeep_out.insert("wall_ms".into(), json!(wall));
    if upkeep.is_none() {
        upkeep_out.insert("reason".into(), json!("no upkeep run, or an upkeep job has no transcript"));
    }
    let mut total_out = object(total);
    if total.is_none() {
        total_out.insert("reason".into(), json!("dev or upkeep is unknown"));
    }
    json!({
        "dev": dev_out,
        "upkeep": upkeep_out,
        "total": total_out,
        "wait_ms": Value::Null,
        "wait_ms_reason": "bee records no developer waiting time",
        "accepted": listed("accepted"),
        "refused": listed("refused_count"),
    })
}
