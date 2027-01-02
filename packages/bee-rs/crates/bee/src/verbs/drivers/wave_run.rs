use crate::verbs::cells::Extras;
use serde_json::{Map, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::mpsc;

const HERDING_COMMAND: &str = "bee herding run";

pub(crate) struct Spawn {
    exit: Option<i32>,
    stdout: String,
}

pub(crate) type Runner<'a> = &'a (dyn Fn(&str, &str, &Path) -> Spawn + Sync);

pub(crate) type Fill<'a> = &'a mut dyn FnMut(usize, &mut Vec<Value>) -> Vec<(String, Value)>;

pub(crate) fn run_rolling(root: &Path, limit: Option<usize>, fill: Fill<'_>) -> (Value, u8) {
    run_rolling_with(root, limit, fill, &shell_runner)
}

pub(crate) fn run_rolling_with(
    root: &Path,
    limit: Option<usize>,
    fill: Fill<'_>,
    runner: Runner<'_>,
) -> (Value, u8) {
    let mut native: Vec<Value> = Vec::new();
    let mut skipped: Vec<Value> = Vec::new();
    let mut rows: Vec<Value> = Vec::new();
    let mut silent = true;
    let mut started: Vec<String> = Vec::new();
    std::thread::scope(|scope| {
        let (tx, rx) = mpsc::channel::<(String, Spawn, Extras)>();
        let mut live = 0usize;
        loop {
            let slots = limit.map_or(usize::MAX, |n| n.saturating_sub(live));
            if slots > 0 {
                for (id, item) in fill(slots, &mut skipped) {
                    if !is_herding(&item) {
                        native.push(item);
                        continue;
                    }
                    let command = payload_text(&item, "command").to_string();
                    let stdin = payload_text(&item, "stdin").to_string();
                    let tx = tx.clone();
                    let judged = judged_extras(root, &id);
                    live += 1;
                    started.push(id.clone());
                    scope.spawn(move || {
                        let spawn = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            runner(&command, &stdin, root)
                        }))
                        .unwrap_or(Spawn { exit: None, stdout: String::new() });
                        let _ = tx.send((id, spawn, judged));
                    });
                }
            }
            if live == 0 {
                break;
            }
            let Ok((id, spawn, judged)) = rx.recv() else { break };
            live -= 1;
            silent &= is_silent(&spawn);
            rows.push(save_row(root, &id, &spawn, &judged));
        }
    });
    started.retain(|id| !rows.iter().any(|r| r.get("id").and_then(Value::as_str) == Some(id)));
    finish_value(rows, native, &skipped, silent, &started)
}

fn judged_extras(root: &Path, id: &str) -> Extras {
    let Ok(Some(cell)) = crate::verbs::cells::read_cell(root, id) else {
        return Extras::default();
    };
    if cell.get("role").and_then(Value::as_str) != Some("test") {
        return Extras::default();
    }
    let feature = cell.get("feature").and_then(Value::as_str).unwrap_or("");
    Extras {
        commit: crate::verbs::cells::checkout_head(root, feature),
        check_cell: Some(id.to_string()),
        ..Extras::default()
    }
}

fn save_row(root: &Path, id: &str, spawn: &Spawn, judged_at: &Extras) -> Value {
    let path = envelope_path(root, id);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(&path, spawn.stdout.as_bytes());
    let mut value = row(id, spawn, &path);
    let (judged, errors) = record_judge_blocks(root, id, &value, judged_at);
    let capped = crate::verbs::cells::read_cell(root, id)
        .ok()
        .flatten()
        .is_some_and(|cell| cell.get("status").and_then(Value::as_str) == Some("capped"));
    if let Value::Object(m) = &mut value {
        m.insert("capped".into(), Value::Bool(capped));
        m.insert("judged".into(), Value::from(judged));
        if !errors.is_empty() {
            m.insert("judge_errors".into(), Value::from(errors));
        }
    }
    value
}

fn record_judge_blocks(root: &Path, id: &str, row: &Value, judged_at: &Extras) -> (Vec<String>, Vec<String>) {
    let mut judged = Vec::new();
    let mut errors = Vec::new();
    let Ok(Some(cell)) = crate::verbs::cells::read_cell(root, id) else {
        return (judged, errors);
    };
    if cell.get("role").and_then(Value::as_str) != Some("test") {
        return (judged, errors);
    }
    let deps: Vec<&str> = cell
        .get("deps")
        .and_then(Value::as_array)
        .map(|list| list.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let Some(report) = row.get("report_path").and_then(Value::as_str) else {
        return (judged, errors);
    };
    let Ok(text) = std::fs::read_to_string(root.join(report)) else {
        return (judged, errors);
    };
    let blocks = match crate::verbs::cells::extract_fenced_verdicts(&text) {
        Ok(blocks) => blocks,
        Err(e) => {
            if !e.starts_with("no json") {
                errors.push(e);
            }
            return (judged, errors);
        }
    };
    for (block_id, body) in blocks {
        if !deps.contains(&block_id.as_str()) {
            continue;
        }
        let body = match body {
            Value::String(raw) => raw,
            other => other.to_string(),
        };
        let one = format!("```json {block_id}\n{body}\n```\n");
        match crate::verbs::cells::process_judge_from_text(
            root,
            &one,
            Some(&block_id),
            None,
            None,
            None,
            false,
            judged_at,
        ) {
            Ok(crate::verbs::reservations::Out::Emit(_, _, 0)) => judged.push(block_id),
            Ok(crate::verbs::reservations::Out::Emit(_, line, _)) => errors.push(line),
            Ok(crate::verbs::reservations::Out::Thrown(msg)) => errors.push(msg),
            Err(_) => errors.push(format!("{block_id}: judge record failed")),
        }
    }
    (judged, errors)
}

fn is_silent(spawn: &Spawn) -> bool {
    spawn.exit.is_none() && spawn.stdout.trim().is_empty()
}

fn finish_value(
    rows: Vec<Value>,
    native: Vec<Value>,
    skipped: &[Value],
    silent: bool,
    lost: &[String],
) -> (Value, u8) {
    let empty_wave = silent && !rows.is_empty();
    let mut no_answer: Vec<Value> = lost.iter().cloned().map(Value::String).collect();
    let (mut done, mut capped, mut done_not_capped) = (0usize, 0usize, 0usize);
    for r in &rows {
        let outcome = r.get("outcome").and_then(Value::as_str);
        let is_capped = r.get("capped").and_then(Value::as_bool) == Some(true);
        if outcome.is_none() {
            no_answer.push(r.get("id").cloned().unwrap_or(Value::Null));
        }
        done += usize::from(outcome == Some("done"));
        capped += usize::from(is_capped);
        done_not_capped += usize::from(outcome == Some("done") && !is_capped);
    }
    let not_done = rows.len() - done + lost.len();
    let state = if rows.is_empty() && lost.is_empty() && native.is_empty() {
        "empty"
    } else if not_done > 0 {
        "incomplete"
    } else if done_not_capped > 0 {
        "needs_settle"
    } else if !native.is_empty() {
        "waiting"
    } else {
        "done"
    };
    let counts = serde_json::json!({
        "total": rows.len() + lost.len() + native.len() + skipped.len(),
        "done": done,
        "capped": capped,
        "done_not_capped": done_not_capped,
        "not_done": not_done,
        "no_answer": no_answer.len(),
        "native": native.len(),
        "skipped": skipped.len(),
    });
    let mut out = Map::new();
    out.insert("state".into(), Value::String(state.into()));
    out.insert("counts".into(), counts);
    out.insert("no_answer".into(), Value::Array(no_answer));
    if empty_wave {
        out.insert("empty_wave".into(), Value::Bool(true));
        out.insert(
            "empty_wave_reason".into(),
            Value::String(
                "every launched worker returned no exit code and no output; nobody answered".into(),
            ),
        );
    }
    out.insert("ran".into(), Value::Array(rows));
    out.insert("native".into(), Value::Array(native));
    out.insert("skipped".into(), Value::Array(skipped.to_vec()));
    (Value::Object(out), u8::from(matches!(state, "empty" | "incomplete")))
}

pub(crate) fn run_wave(root: &Path, items: &[(String, Value)], skipped: &[Value]) -> (Value, u8) {
    run_wave_with(root, items, skipped, &shell_runner)
}

pub(crate) fn run_wave_with(
    root: &Path,
    items: &[(String, Value)],
    skipped: &[Value],
    runner: Runner<'_>,
) -> (Value, u8) {
    let mut herding: Vec<(&str, &Value)> = Vec::new();
    let mut native: Vec<Value> = Vec::new();
    for (id, item) in items {
        if is_herding(item) {
            herding.push((id.as_str(), item));
        } else {
            native.push(item.clone());
        }
    }

    let judged: Vec<Extras> = herding.iter().map(|(id, _)| judged_extras(root, id)).collect();
    let spawned: Vec<Spawn> = std::thread::scope(|scope| {
        let handles: Vec<_> = herding
            .iter()
            .map(|(_, item)| {
                let command = payload_text(item, "command");
                let stdin = payload_text(item, "stdin");
                scope.spawn(move || runner(command, stdin, root))
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| {
                handle
                    .join()
                    .unwrap_or_else(|_| Spawn { exit: None, stdout: String::new() })
            })
            .collect()
    });

    let silent = spawned.iter().all(is_silent);
    let rows: Vec<Value> = herding
        .iter()
        .zip(spawned.iter().zip(judged.iter()))
        .map(|((id, _), (spawn, judged_at))| save_row(root, id, spawn, judged_at))
        .collect();
    finish_value(rows, native, skipped, silent, &[])
}

pub(crate) fn is_herding(item: &Value) -> bool {
    let tool = item.get("tool").and_then(Value::as_str);
    tool == Some("Bash") && payload_text(item, "command").contains(HERDING_COMMAND)
}

fn payload_text<'a>(item: &'a Value, key: &str) -> &'a str {
    item.get("payload")
        .and_then(|p| p.get(key))
        .and_then(Value::as_str)
        .unwrap_or("")
}

pub(crate) fn envelope_path(root: &Path, id: &str) -> PathBuf {    root.join(".bee")
        .join("workers")
        .join(format!("{id}-wave-run.json"))
}

fn row(id: &str, spawn: &Spawn, envelope_path: &Path) -> Value {
    let envelope = parse_envelope(&spawn.stdout);
    let env = envelope.as_ref();
    let mut m = Map::new();
    m.insert("id".into(), Value::String(id.to_string()));
    m.insert(
        "exit".into(),
        spawn.exit.map(Value::from).unwrap_or(Value::Null),
    );
    m.insert("outcome".into(), plain(env, &["outcome"]));
    m.insert("job_id".into(), plain(env, &["job_id"]));
    m.insert("report_path".into(), plain(env, &["report_path"]));
    m.insert("head_sha".into(), plain(env, &["git", "head_sha"]));
    m.insert("changed_paths".into(), changed_paths_count(env));
    m.insert("retryable".into(), plain(env, &["retryable"]));
    for key in ["skipped", "unknowns", "found", "stopped"] {
        if let Some(value) = at(env, &[key]) {
            m.insert(key.into(), value.clone());
        }
    }
    m.insert(
        "envelope_path".into(),
        Value::String(envelope_path.to_string_lossy().into_owned()),
    );
    Value::Object(m)
}

fn parse_envelope(stdout: &str) -> Option<Value> {
    let text = stdout.trim();
    if let Ok(value) = serde_json::from_str::<Value>(text) {
        return Some(value);
    }
    let start = text.find('{')?;
    let end = text.rfind('}')?;
    if end <= start {
        return None;
    }
    serde_json::from_str(&text[start..=end]).ok()
}

fn at<'a>(value: Option<&'a Value>, path: &[&str]) -> Option<&'a Value> {
    let mut current = value?;
    for key in path {
        current = current.get(*key)?;
    }
    Some(current)
}

fn plain(value: Option<&Value>, path: &[&str]) -> Value {
    at(value, path).cloned().unwrap_or(Value::Null)
}

fn changed_paths_count(value: Option<&Value>) -> Value {
    match at(value, &["git", "changed_paths"]).and_then(Value::as_array) {
        Some(list) => Value::from(list.len() as u64),
        None => Value::Null,
    }
}

fn shell_runner(command: &str, stdin: &str, cwd: &Path) -> Spawn {
    let empty = Spawn { exit: None, stdout: String::new() };
    let Some(mut cmd) = crate::shell::command() else {
        return empty;
    };
    let spawned = cmd
        .arg("-c")
        .arg(command)
        .current_dir(cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let Ok(mut child) = spawned else {
        return empty;
    };
    let brief = stdin.to_string();
    let writer = child.stdin.take().map(|mut pipe| {
        std::thread::spawn(move || {
            let _ = pipe.write_all(brief.as_bytes());
        })
    });
    let out = child.wait_with_output();
    if let Some(handle) = writer {
        let _ = handle.join();
    }
    match out {
        Ok(o) => Spawn {
            exit: o.status.code(),
            stdout: String::from_utf8_lossy(&o.stdout).into_owned(),
        },
        Err(_) => Spawn { exit: None, stdout: String::new() },
    }
}

#[cfg(test)]
mod judge_tests {
    use super::*;
    use crate::verbs::test_inputs::tests::{git, repo, write};
    use serde_json::json;

    #[test]
    fn acceptance_of_a_wave_verdict_names_the_commit_that_the_judge_started_on() {
        let dir = repo(&[("src/a.rs", "one"), (".gitignore", ".bee/\nreport.md\n")]);
        let root = dir.path();
        let product = json!({"id": "p", "feature": "f", "role": "code", "status": "open", "check_rule": 1, "files": ["src/a.rs"], "deps": [], "trace": {}});
        let check = json!({"id": "t", "feature": "f", "role": "test", "status": "claimed", "check_rule": 1, "files": [], "deps": ["p"], "trace": {}});
        write(root, ".bee/cells/p.json", &product.to_string());
        write(root, ".bee/cells/t.json", &check.to_string());
        let head = || crate::verbs::cells::checkout_head(root, "f").unwrap();
        let started = head();
        let runner = |_: &str, _: &str, at: &Path| {
            write(at, "src/later.rs", "a commit during the judge run");
            git(at, &["add", "-A"]);
            git(at, &["commit", "-qm", "later"]);
            let verdict = json!({"schema": "judge-verdict/1", "verdict": "PASS", "checks": [{"id": "c", "status": "PASS", "evidence": "e"}], "failure_signature": null, "fixability": "automatic", "confidence": "high"});
            write(at, "report.md", &format!("```json p\n{verdict}\n```\n"));
            Spawn { exit: Some(0), stdout: json!({"outcome": "done", "report_path": "report.md"}).to_string() }
        };
        let item = json!({"tool": "Bash", "payload": {"command": HERDING_COMMAND, "stdin": ""}});
        let (out, _) = run_wave_with(root, &[("t".to_string(), item)], &[], &runner);
        assert_eq!(out["ran"][0]["judged"], json!(["p"]), "{out}");
        let cell = crate::verbs::cells::read_cell(root, "p").unwrap().unwrap();
        assert_eq!(cell["trace"]["acceptance"]["passes"][0]["evaluations"][0]["commit"], json!(started));
        assert_ne!(head(), started);
    }
}

#[cfg(test)]
mod rolling_tests {
    use super::*;
    use serde_json::json;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn herding_item(id: &str) -> (String, Value) {
        let command = format!("{HERDING_COMMAND} {id}");
        (id.to_string(), json!({"tool": "Bash", "payload": {"command": command, "stdin": ""}}))
    }

    #[test]
    fn rolling_wave_keeps_at_most_the_limit_live_and_starts_the_rest() {
        let tmp = tempfile::tempdir().unwrap();
        let finished = AtomicUsize::new(0);
        let runner = |_: &str, _: &str, _: &Path| {
            finished.fetch_add(1, Ordering::SeqCst);
            Spawn { exit: Some(0), stdout: json!({"outcome": "done"}).to_string() }
        };
        let mut queue = vec![herding_item("a"), herding_item("b"), herding_item("c")];
        let (mut started, mut most_live) = (0usize, 0usize);
        let mut fill = |slots: usize, _: &mut Vec<Value>| {
            let next: Vec<(String, Value)> = queue.drain(..slots.min(queue.len())).collect();
            started += next.len();
            most_live = most_live.max(started - finished.load(Ordering::SeqCst));
            next
        };
        let (out, _) = run_rolling_with(tmp.path(), Some(2), &mut fill, &runner);
        assert_eq!((most_live, started), (2, 3), "{out}");
        assert_eq!(out["counts"]["done"], 3, "{out}");
    }

    #[test]
    fn a_wave_that_nobody_answers_is_incomplete_and_empty() {
        let tmp = tempfile::tempdir().unwrap();
        let runner = |_: &str, _: &str, _: &Path| Spawn { exit: None, stdout: String::new() };
        let mut queue = vec![herding_item("a"), herding_item("b")];
        let mut fill = |_: usize, _: &mut Vec<Value>| std::mem::take(&mut queue);
        let (out, code) = run_rolling_with(tmp.path(), None, &mut fill, &runner);
        assert_eq!(out["state"], "incomplete", "{out}");
        assert_eq!(out["empty_wave"], true, "{out}");
        assert_eq!(code, 1);
    }
}
