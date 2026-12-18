use assert_cmd::Command;
use serde_json::Value;
use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("verdict")
}

fn copy_store(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let name = entry.file_name();
        let name = if name == "dot-bee" { ".bee".into() } else { name };
        let target = to.join(name);
        if entry.path().is_dir() {
            copy_store(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

fn project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_store(&fixtures().join("store"), dir.path());
    std::fs::write(dir.path().join(".bee/onboarding.json"), r#"{"version":1,"completed":true}"#).unwrap();
    std::fs::write(dir.path().join(".bee/state.json"), r#"{"phase":"executing","gates":{}}"#).unwrap();
    std::fs::write(dir.path().join(".bee/config.json"), "{}").unwrap();
    dir
}

fn bee(dir: &Path, args: &[&str]) -> (i32, Value) {
    let out = Command::cargo_bin("bee").unwrap().args(args).current_dir(dir).env("BEEHIVE_CONFIG_DIR", dir.join("global")).output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let parsed = serde_json::from_str(stdout.trim()).unwrap_or_else(|e| panic!("{args:?} printed no JSON ({e}): {stdout}\n{}", String::from_utf8_lossy(&out.stderr)));
    (out.status.code().unwrap_or(-1), parsed)
}

fn subset(expected: &Value, actual: &Value, path: &str, misses: &mut Vec<String>) {
    match (expected, actual) {
        (Value::Object(e), Value::Object(a)) => {
            for (k, v) in e {
                match a.get(k) {
                    Some(av) => subset(v, av, &format!("{path}.{k}"), misses),
                    None => misses.push(format!("{path}.{k} is absent")),
                }
            }
        }
        (Value::Array(e), Value::Array(a)) => {
            if e.len() != a.len() {
                misses.push(format!("{path} has {} items, expected {}", a.len(), e.len()));
                return;
            }
            for (i, (ev, av)) in e.iter().zip(a).enumerate() {
                subset(ev, av, &format!("{path}[{i}]"), misses);
            }
        }
        _ if expected == actual => {}
        _ => misses.push(format!("{path}: expected {expected}, got {actual}")),
    }
}

fn fixture_names() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(fixtures())
        .unwrap()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter_map(|n| n.strip_suffix(".expected.json").map(str::to_string))
        .collect();
    names.sort();
    names
}

fn stored_rows(dir: &Path) -> usize {
    std::fs::read_to_string(dir.join(".bee/verdicts.jsonl")).map(|s| s.lines().count()).unwrap_or(0)
}

fn run_fixture(name: &str) {
    let dir = project();
    let file = |suffix: &str| fixtures().join(format!("{name}.{suffix}.json"));
    let arg = |p: &Path| p.to_str().unwrap().to_string();
    if file("lock.request").exists() {
        let (code, _) = bee(dir.path(), &["verdict", "criteria", "lock", "--request", &arg(&file("lock.request")), "--json"]);
        assert_eq!(code, 0, "{name}: setup lock");
    }
    if file("pre.request").exists() {
        let (code, _) = bee(dir.path(), &["verdict", "check", "--request", &arg(&file("pre.request")), "--json"]);
        assert_eq!(code, 0, "{name}: setup check");
    }
    let (code, verdict) = bee(dir.path(), &["verdict", "check", "--request", &arg(&file("request")), "--json"]);
    let expected: Value = serde_json::from_str(&std::fs::read_to_string(file("expected")).unwrap()).unwrap();
    let mut misses = Vec::new();
    if code as i64 != expected["exit_code"].as_i64().unwrap() {
        misses.push(format!("exit code {code}, expected {}", expected["exit_code"]));
    }
    subset(&expected["verdict"], &verdict, "verdict", &mut misses);
    if let Some(rows) = expected.get("stored_rows").and_then(Value::as_u64) {
        if stored_rows(dir.path()) as u64 != rows {
            misses.push(format!("stored rows {}, expected {rows}", stored_rows(dir.path())));
        }
    }
    if let Some(event) = expected.get("show_event_id").and_then(Value::as_str) {
        let (_, shown) = bee(dir.path(), &["verdict", "show", "--request-id", "req-1", "--json"]);
        if shown["event_id"] != event {
            misses.push(format!("verdict show returned event {}, expected {event}", shown["event_id"]));
        }
    }
    assert!(misses.is_empty(), "{name}:\n  {}\nverdict: {}", misses.join("\n  "), serde_json::to_string_pretty(&verdict).unwrap());
}

#[test]
fn verdict_protocol_ships_fixtures_f01_to_f15() {
    let names = fixture_names();
    assert_eq!(names.len(), 15, "{names:?}");
    for (i, name) in names.iter().enumerate() {
        assert!(name.starts_with(&format!("F{:02}-", i + 1)), "{name}");
        assert!(fixtures().join(format!("{name}.request.json")).exists(), "{name} has no request");
    }
}

#[test]
fn verdict_protocol_every_fixture_produces_its_expected_result() {
    let mut failures = Vec::new();
    for name in fixture_names() {
        let result = std::panic::catch_unwind(|| run_fixture(&name));
        if let Err(e) = result {
            let msg = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
            failures.push(msg);
        }
    }
    assert!(failures.is_empty(), "{} fixtures differ:\n{}", failures.len(), failures.join("\n---\n"));
}

#[test]
fn verdict_protocol_f08_duplicate_keeps_one_stored_row_and_flags_duplicate() {
    run_fixture("F08-duplicate-event");
}

#[test]
fn verdict_protocol_f09_late_result_keeps_the_newer_verdict_on_show() {
    run_fixture("F09-late-result");
}

#[test]
fn verdict_protocol_criteria_lock_history_is_append_only_with_revisions() {
    let dir = project();
    let first = fixtures().join("F10-ci-requirement-lowered-after-lock.lock.request.json");
    let changed = fixtures().join("F10-ci-requirement-lowered-after-lock.request.json");
    let lock = |f: &Path| bee(dir.path(), &["verdict", "criteria", "lock", "--request", f.to_str().unwrap(), "--json"]);
    let (code, one) = lock(&first);
    assert_eq!((code, one["revision"].as_u64(), one["unchanged"].as_bool()), (0, Some(1), Some(false)));
    let (_, again) = lock(&first);
    assert_eq!((again["revision"].as_u64(), again["unchanged"].as_bool()), (Some(1), Some(true)));
    let (_, two) = lock(&changed);
    assert_eq!((two["revision"].as_u64(), two["unchanged"].as_bool()), (Some(2), Some(false)));
    let rows = std::fs::read_to_string(dir.path().join(".bee/verdict-criteria.jsonl")).unwrap();
    assert_eq!(rows.lines().count(), 2);
    let first_row: Value = serde_json::from_str(rows.lines().next().unwrap()).unwrap();
    assert_eq!(first_row["criteria"][0]["required"], true);
}

#[test]
fn verdict_protocol_show_without_a_stored_verdict_exits_1() {
    let dir = project();
    let out = Command::cargo_bin("bee").unwrap().args(["verdict", "show", "--request-id", "nope", "--json"]).current_dir(dir.path()).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
}

fn files_named_pwned(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(files_named_pwned(&path));
        } else if entry.file_name().to_string_lossy().starts_with("PWNED") {
            found.push(path);
        }
    }
    found
}

fn run_adversarial(name: &str) -> (tempfile::TempDir, Value) {
    let dir = project();
    let raw = std::fs::read_to_string(fixtures().join(format!("{name}.request.json"))).unwrap();
    let request = dir.path().join(format!("{name}.run.json"));
    std::fs::write(&request, raw.replace("__MARKER_DIR__", &serde_json::to_string(dir.path().to_str().unwrap()).unwrap().trim_matches('"'))).unwrap();
    let arg = request.to_str().unwrap();
    let (lock_code, _) = bee(dir.path(), &["verdict", "criteria", "lock", "--request", arg, "--json"]);
    assert_eq!(lock_code, 0, "{name}: lock");
    let (code, verdict) = bee(dir.path(), &["verdict", "check", "--request", arg, "--json"]);
    assert_eq!(code, 0, "{name}: check");
    (dir, verdict)
}

#[test]
fn verdict_protocol_x1_shell_text_in_criteria_and_every_ref_kind_is_never_run() {
    let (dir, verdict) = run_adversarial("X1-shell-in-criteria-and-ref");
    assert_ne!(verdict["verification"], "verified", "{verdict}");
    assert_eq!(verdict["criteria"].as_array().unwrap().len(), 6);
    assert!(files_named_pwned(dir.path()).is_empty(), "{:?}", files_named_pwned(dir.path()));
}

#[test]
fn verdict_protocol_x2_a_claimed_pass_from_a_self_reported_executor_stays_unverified() {
    let (dir, verdict) = run_adversarial("X2-claims-pass-self-reported");
    assert_eq!(verdict["verification"], "unverified", "{verdict}");
    assert!(verdict["reasons"].as_array().unwrap().iter().any(|r| r == "self_reported"), "{verdict}");
    assert!(verdict["criteria"].as_array().unwrap().iter().all(|c| c["outcome"] != "pass"), "{verdict}");
    assert!(files_named_pwned(dir.path()).is_empty());
}

#[test]
fn verdict_protocol_r3_exit_codes_are_0_for_any_verdict_1_for_no_stored_verdict_2_for_usage_or_unknown_major() {
    let dir = project();
    let request = |name: &str| fixtures().join(format!("{name}.request.json")).to_str().unwrap().to_string();
    let (code, rejected) = bee(dir.path(), &["verdict", "check", "--request", &request("F05-ci-failed"), "--json"]);
    assert_eq!((code, rejected["verification"].as_str()), (0, Some("rejected")));
    let other = project();
    let (code, unverified) = bee(other.path(), &["verdict", "check", "--request", &request("F14-ci-cancelled"), "--json"]);
    assert_eq!((code, unverified["verification"].as_str()), (0, Some("unverified")));
    let (code, shown) = bee(dir.path(), &["verdict", "show", "--request-id", "req-1", "--json"]);
    assert_eq!((code, shown["event_id"].as_str()), (0, Some("evt-1")));
    let (code, _) = bee(dir.path(), &["verdict", "show", "--request-id", "nope", "--json"]);
    assert_eq!(code, 1);

    let (code, locked) = bee(dir.path(), &["verdict", "criteria", "lock", "--request", &request("F05-ci-failed"), "--json"]);
    assert_eq!((code, locked["unchanged"].as_bool()), (0, Some(false)));
    let (code, locked) = bee(dir.path(), &["verdict", "criteria", "lock", "--request", &request("F05-ci-failed"), "--json"]);
    assert_eq!((code, locked["unchanged"].as_bool()), (0, Some(true)));

    let future = dir.path().join("future.json");
    std::fs::write(&future, r#"{"schema":"bee-verify-request/2","request_id":"req-9","event_id":"evt-9"}"#).unwrap();
    let future = future.to_str().unwrap();
    let (code, verdict) = bee(dir.path(), &["verdict", "check", "--request", future, "--json"]);
    assert_eq!((code, verdict["verification"].as_str()), (2, Some("unverified")));
    assert_eq!(verdict["reasons"][0], "unknown_schema_version");
    let (code, _) = bee(dir.path(), &["verdict", "criteria", "lock", "--request", future, "--json"]);
    assert_eq!(code, 2);
    let (code, _) = bee(dir.path(), &["verdict", "check", "--request", "no-such-file.json", "--json"]);
    assert_eq!(code, 2);
    let (code, _) = bee(dir.path(), &["verdict", "criteria", "lock", "--request", "no-such-file.json", "--json"]);
    assert_eq!(code, 2);
}

#[test]
fn verdict_protocol_r3_the_verdict_echoes_the_seven_identity_fields_verbatim() {
    let dir = project();
    let file = fixtures().join("F01-code-pass.request.json");
    let request: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let (_, verdict) = bee(dir.path(), &["verdict", "check", "--request", file.to_str().unwrap(), "--json"]);
    for key in ["project", "goal_id", "task_id", "request_id", "event_id", "profile", "expected_revision"] {
        assert_eq!(verdict[key], request[key], "{key}");
    }
}
