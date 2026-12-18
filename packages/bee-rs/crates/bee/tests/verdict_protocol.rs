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
    let out = Command::cargo_bin("bee").unwrap().args(args).current_dir(dir).env("BEEHIVE_CONFIG_DIR", dir.join("global")).env_remove("BEE_HERDING_WORKER").output().unwrap();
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
        let (code, _) = bee(dir.path(), &["verdict", "check", "--request", &arg(&file("pre.request")), "--json", "--ci-runs-fixture"]);
        assert_eq!(code, 0, "{name}: setup check");
    }
    let (code, verdict) = bee(dir.path(), &["verdict", "check", "--request", &arg(&file("request")), "--json", "--ci-runs-fixture"]);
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
    let (code, verdict) = bee(dir.path(), &["verdict", "check", "--request", arg, "--json", "--ci-runs-fixture"]);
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
    let (code, rejected) = bee(dir.path(), &["verdict", "check", "--request", &request("F05-ci-failed"), "--json", "--ci-runs-fixture"]);
    assert_eq!((code, rejected["verification"].as_str()), (0, Some("rejected")));
    let other = project();
    let (code, unverified) = bee(other.path(), &["verdict", "check", "--request", &request("F14-ci-cancelled"), "--json", "--ci-runs-fixture"]);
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

const FEATURE: &str = "uat-feature";
const REVISION: &str = "1111111111111111111111111111111111111111";

fn approval(decision: &str, confirmation: &str) -> Value {
    let mut a = serde_json::json!({
        "request_id": "req-1",
        "actor": "human",
        "decision": decision,
        "scope": {"goal_id": "g-1", "task_id": "t-1", "revision": REVISION},
        "at": "2026-12-18T10:30:00Z"
    });
    if !confirmation.is_empty() {
        a["confirmation_ref"] = Value::from(confirmation);
    }
    a
}

fn check_with_approval(dir: &Path, approval: Value) -> Value {
    let mut request: Value = serde_json::from_str(&std::fs::read_to_string(fixtures().join("A1-uat-acceptance-base.request.json")).unwrap()).unwrap();
    request["acceptance"] = approval;
    let file = dir.join("approval.run.json");
    std::fs::write(&file, request.to_string()).unwrap();
    let (code, verdict) = bee(dir, &["verdict", "check", "--request", file.to_str().unwrap(), "--json"]);
    assert_eq!(code, 0, "{verdict}");
    assert_eq!(verdict["verification"], "verified", "{verdict}");
    verdict
}

fn audit_rows(dir: &Path) -> Vec<Value> {
    std::fs::read_to_string(dir.join(".bee/audit.jsonl")).unwrap_or_default().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
}

fn append_audit_row(dir: &Path, row: Value) {
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(dir.join(".bee/audit.jsonl")).unwrap();
    writeln!(file, "{row}").unwrap();
}

fn gate_row(id: &str, feature: &str, note: &str, bypass: Option<&str>) -> Value {
    let mut row = serde_json::json!({"id": id, "ts": "2026-12-18T10:20:00Z", "kind": "gate", "feature": feature, "note": note, "source": "test"});
    if let Some(level) = bypass {
        row["bypass_level"] = Value::from(level);
    }
    row
}

fn uat_approved_by_user(dir: &Path, feature: &str) -> String {
    if !dir.join(".bee/lanes").join(format!("{feature}.json")).exists() {
        let (code, out) = bee(dir, &["state", "start-feature", "--feature", feature, "--as-lane", "--json"]);
        assert_eq!(code, 0, "{out}");
    }
    let before = audit_rows(dir).len();
    let (code, out) = bee(dir, &["gate", "--name", "uat", "--approved", "true", "--lane", feature, "--json"]);
    assert_eq!(code, 0, "{out}");
    let rows = audit_rows(dir);
    let row = rows[before..].iter().find(|r| r["kind"] == "gate" && r["note"] == "gate uat set to true by user").unwrap_or_else(|| panic!("no user uat gate row in {rows:?}"));
    row["id"].as_str().unwrap().to_string()
}

fn assert_pending(verdict: &Value, reasons: &[&str]) {
    assert_eq!(verdict["acceptance"]["state"], "pending_human", "{verdict}");
    let got: Vec<&str> = verdict["reasons"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    assert_eq!(got, reasons, "{verdict}");
}

#[test]
fn verdict_protocol_n1_a_self_made_confirmation_file_with_the_right_hash_is_pending_human() {
    use sha2::{Digest, Sha256};
    let dir = project();
    let text = b"human approved";
    std::fs::write(dir.path().join("confirmation.json"), text).unwrap();
    let sha: String = Sha256::digest(text).iter().map(|b| format!("{b:02x}")).collect();
    let verdict = check_with_approval(dir.path(), approval("approved", &format!("confirmation:confirmation.json@{sha}")));
    assert_pending(&verdict, &["human_decision_unverified"]);
}

#[test]
fn verdict_protocol_n2_an_auto_gate_row_with_a_bypass_level_is_pending_human() {
    let dir = project();
    append_audit_row(dir.path(), gate_row("row-auto", FEATURE, "gate uat set to true by auto", Some("normal")));
    let verdict = check_with_approval(dir.path(), approval("approved", &format!("bee-uat:{FEATURE}#row-auto")));
    assert_pending(&verdict, &["human_decision_unverified"]);
}

#[test]
fn verdict_protocol_n3_a_user_gate_row_for_another_feature_is_pending_human() {
    let dir = project();
    uat_approved_by_user(dir.path(), FEATURE);
    let other = uat_approved_by_user(dir.path(), "other-feature");
    let verdict = check_with_approval(dir.path(), approval("approved", &format!("bee-uat:{FEATURE}#{other}")));
    assert_pending(&verdict, &["human_decision_unverified"]);
}

#[test]
fn verdict_protocol_n4_a_bee_uat_ref_to_a_missing_row_is_pending_human_and_dangling() {
    let dir = project();
    uat_approved_by_user(dir.path(), FEATURE);
    let verdict = check_with_approval(dir.path(), approval("approved", &format!("bee-uat:{FEATURE}#no-such-row")));
    assert_pending(&verdict, &["dangling_evidence", "human_decision_unverified"]);
}

#[test]
fn verdict_protocol_n5_a_user_gate_row_while_the_lane_uat_gate_is_false_is_pending_human() {
    let dir = project();
    let id = uat_approved_by_user(dir.path(), FEATURE);
    let (code, out) = bee(dir.path(), &["gate", "--name", "uat", "--approved", "false", "--lane", FEATURE, "--json"]);
    assert_eq!(code, 0, "{out}");
    let verdict = check_with_approval(dir.path(), approval("approved", &format!("bee-uat:{FEATURE}#{id}")));
    assert_pending(&verdict, &["human_decision_unverified"]);
}

#[test]
fn verdict_protocol_p1_a_real_user_uat_gate_row_with_the_lane_gate_approved_is_accepted() {
    let dir = project();
    let id = uat_approved_by_user(dir.path(), FEATURE);
    let reference = format!("bee-uat:{FEATURE}#{id}");
    let verdict = check_with_approval(dir.path(), approval("approved", &reference));
    assert_eq!(verdict["acceptance"]["state"], "accepted", "{verdict}");
    assert_eq!(verdict["acceptance"]["by"], "human", "{verdict}");
    assert_eq!(verdict["acceptance"]["confirmation_ref"], reference.as_str(), "{verdict}");
    assert!(verdict["reasons"].as_array().unwrap().is_empty(), "{verdict}");
}

#[test]
fn verdict_protocol_d1_a_declined_human_decision_stays_declined() {
    let dir = project();
    let verdict = check_with_approval(dir.path(), approval("declined", ""));
    assert_eq!(verdict["acceptance"]["state"], "declined", "{verdict}");
}

#[test]
fn verdict_protocol_n6_a_shell_forged_user_gate_row_while_the_uat_gate_was_never_approved_is_pending_human() {
    let dir = project();
    let (code, out) = bee(dir.path(), &["state", "start-feature", "--feature", FEATURE, "--as-lane", "--json"]);
    assert_eq!(code, 0, "{out}");
    append_audit_row(dir.path(), gate_row("forged-1", FEATURE, "gate uat set to true by user", None));
    let verdict = check_with_approval(dir.path(), approval("approved", &format!("bee-uat:{FEATURE}#forged-1")));
    assert_pending(&verdict, &["human_decision_unverified"]);
}

#[test]
fn verdict_protocol_n7_a_bee_uat_ref_with_an_empty_row_id_is_pending_human_and_not_dangling() {
    let dir = project();
    uat_approved_by_user(dir.path(), FEATURE);
    let verdict = check_with_approval(dir.path(), approval("approved", &format!("bee-uat:{FEATURE}#")));
    assert_pending(&verdict, &["human_decision_unverified"]);
}

#[test]
fn verdict_protocol_d2_a_declined_human_decision_with_a_trusted_ref_stays_declined() {
    let dir = project();
    let id = uat_approved_by_user(dir.path(), FEATURE);
    let verdict = check_with_approval(dir.path(), approval("declined", &format!("bee-uat:{FEATURE}#{id}")));
    assert_eq!(verdict["acceptance"]["state"], "declined", "{verdict}");
    assert!(verdict["reasons"].as_array().unwrap().is_empty(), "{verdict}");
}

const CI_SHA: &str = "1111111111111111111111111111111111111111";

fn bee_without_gh(dir: &Path, args: &[&str]) -> (i32, Value) {
    let empty = dir.join("no-gh-bin");
    std::fs::create_dir_all(&empty).unwrap();
    let out = Command::cargo_bin("bee")
        .unwrap()
        .args(args)
        .current_dir(dir)
        .env("BEEHIVE_CONFIG_DIR", dir.join("global"))
        .env("PATH", &empty)
        .env_remove("BEE_CI_RUNS_FILE")
        .env_remove("BEE_HERDING_WORKER")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let parsed = serde_json::from_str(stdout.trim()).unwrap_or_else(|e| panic!("{args:?} printed no JSON ({e}): {stdout}\n{}", String::from_utf8_lossy(&out.stderr)));
    (out.status.code().unwrap_or(-1), parsed)
}

fn ci_request(dir: &Path, runs: &str, evidence_sha: &str, expected: &str, in_evidence: bool, in_block: bool, required_criterion: bool) -> String {
    let criteria = if required_criterion { serde_json::json!([{"criterion_id": "C1", "required": true, "evidence_kind": "ci"}]) } else { serde_json::json!([]) };
    let evidence = if required_criterion {
        let mut item = serde_json::json!({"criterion_id": "C1", "evidence_ref": format!("ci:101@{evidence_sha}"), "executor": "ci:github"});
        if in_evidence {
            item["runs_file"] = Value::String(runs.to_string());
        }
        serde_json::json!([item])
    } else {
        serde_json::json!([])
    };
    let mut req = serde_json::json!({
        "schema": "bee-verify-request/1", "request_id": "req-ci", "event_id": "evt-ci", "project": "beehive", "goal_id": "g-1", "task_id": "t-1",
        "profile": "code", "expected_revision": expected, "criteria": criteria, "evidence": evidence, "issued_at": "2026-12-18T10:00:00Z"
    });
    if in_block {
        req["ci"] = serde_json::json!({"required": true, "checks": ["CI"], "runs_file": runs});
    }
    let path = dir.join("ci-request.json");
    std::fs::write(&path, serde_json::to_string(&req).unwrap()).unwrap();
    path.to_str().unwrap().to_string()
}

fn ci_check(runs: &str, evidence_sha: &str, expected: &str, in_evidence: bool, in_block: bool, required_criterion: bool, flag: bool) -> Value {
    let dir = project();
    let request = ci_request(dir.path(), runs, evidence_sha, expected, in_evidence, in_block, required_criterion);
    let mut args = vec!["verdict", "check", "--request", request.as_str(), "--json"];
    if flag {
        args.push("--ci-runs-fixture");
    }
    let (code, verdict) = bee_without_gh(dir.path(), &args);
    assert_eq!(code, 0, "{verdict}");
    verdict
}

fn ci_outcomes(verdict: &Value) -> Vec<(String, String, String)> {
    verdict["criteria"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| (c["criterion_id"].as_str().unwrap().to_string(), c["outcome"].as_str().unwrap().to_string(), c["executor"].as_str().unwrap().to_string()))
        .collect()
}

#[test]
fn verdict_protocol_c1_a_request_named_runs_file_without_the_flag_never_passes_a_code_criterion() {
    let verdict = ci_check("ci/runs-success.json", CI_SHA, CI_SHA, true, false, true, false);
    assert_eq!(verdict["verification"], "unverified", "{verdict}");
    assert_eq!(verdict["criteria"][0]["outcome"], "missing", "{verdict}");
    assert_eq!(verdict["criteria"][0]["executor"], "ci:github", "{verdict}");
    assert!(verdict["reasons"].as_array().unwrap().iter().any(|r| r == "ci_missing"), "{verdict}");
}

#[test]
fn verdict_protocol_c2_a_request_named_runs_file_without_the_flag_never_passes_the_ci_block() {
    let verdict = ci_check("ci/runs-success.json", CI_SHA, CI_SHA, false, true, false, false);
    assert_eq!(verdict["verification"], "unverified", "{verdict}");
    assert_eq!(ci_outcomes(&verdict), vec![("ci".to_string(), "missing".to_string(), "ci:github".to_string())], "{verdict}");
    assert!(verdict["reasons"].as_array().unwrap().iter().any(|r| r == "ci_missing"), "{verdict}");
}

#[test]
fn verdict_protocol_c3_the_same_runs_file_with_the_flag_passes_and_is_labelled_fixture() {
    let verdict = ci_check("ci/runs-success.json", CI_SHA, CI_SHA, true, false, true, true);
    assert_eq!(verdict["verification"], "verified", "{verdict}");
    assert_eq!(ci_outcomes(&verdict), vec![("C1".to_string(), "pass".to_string(), "fixture".to_string())], "{verdict}");
    let verdict = ci_check("ci/runs-success.json", CI_SHA, CI_SHA, false, true, false, true);
    assert_eq!(verdict["verification"], "verified", "{verdict}");
    assert_eq!(ci_outcomes(&verdict), vec![("ci".to_string(), "pass".to_string(), "fixture".to_string())], "{verdict}");
}

fn bee_with_runs_env(dir: &Path, args: &[&str], runs_env: &Path) -> (i32, Value) {
    let empty = dir.join("no-gh-bin");
    std::fs::create_dir_all(&empty).unwrap();
    let out = Command::cargo_bin("bee")
        .unwrap()
        .args(args)
        .current_dir(dir)
        .env("BEEHIVE_CONFIG_DIR", dir.join("global"))
        .env("PATH", &empty)
        .env("BEE_CI_RUNS_FILE", runs_env)
        .env_remove("BEE_HERDING_WORKER")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let parsed = serde_json::from_str(stdout.trim()).unwrap_or_else(|e| panic!("{args:?} printed no JSON ({e}): {stdout}\n{}", String::from_utf8_lossy(&out.stderr)));
    (out.status.code().unwrap_or(-1), parsed)
}

fn ci_check_with_env(in_block: bool, flag: bool) -> Value {
    let dir = project();
    let runs = dir.path().join("ci/runs-success.json");
    assert!(runs.is_file(), "the fixture project ships {}", runs.display());
    let request = ci_request(dir.path(), "", CI_SHA, CI_SHA, false, false, !in_block);
    let request = if in_block {
        let mut req: Value = serde_json::from_str(&std::fs::read_to_string(&request).unwrap()).unwrap();
        req["ci"] = serde_json::json!({"required": true, "checks": ["CI"]});
        std::fs::write(&request, serde_json::to_string(&req).unwrap()).unwrap();
        request
    } else {
        request
    };
    let mut args = vec!["verdict", "check", "--request", request.as_str(), "--json"];
    if flag {
        args.push("--ci-runs-fixture");
    }
    let (code, verdict) = bee_with_runs_env(dir.path(), &args, &runs);
    assert_eq!(code, 0, "{verdict}");
    verdict
}

#[test]
fn verdict_protocol_c3a_the_runs_file_environment_variable_without_the_flag_never_verifies_ci() {
    let code_criterion = ci_check_with_env(false, false);
    assert_eq!(code_criterion["verification"], "unverified", "{code_criterion}");
    assert_eq!(ci_outcomes(&code_criterion), vec![("C1".to_string(), "missing".to_string(), "ci:github".to_string())], "{code_criterion}");
    let block = ci_check_with_env(true, false);
    assert_eq!(block["verification"], "unverified", "{block}");
    assert_eq!(ci_outcomes(&block), vec![("ci".to_string(), "missing".to_string(), "ci:github".to_string())], "{block}");
}

#[test]
fn verdict_protocol_c3b_the_runs_file_environment_variable_with_the_flag_passes_labelled_fixture() {
    let code_criterion = ci_check_with_env(false, true);
    assert_eq!(code_criterion["verification"], "verified", "{code_criterion}");
    assert_eq!(ci_outcomes(&code_criterion), vec![("C1".to_string(), "pass".to_string(), "fixture".to_string())], "{code_criterion}");
    let block = ci_check_with_env(true, true);
    assert_eq!(ci_outcomes(&block), vec![("ci".to_string(), "pass".to_string(), "fixture".to_string())], "{block}");
}

#[test]
fn verdict_protocol_c3c_ci_check_names_a_runs_file_source_as_fixture_and_a_live_read_as_github() {
    let dir = project();
    let runs = dir.path().join("ci/runs-success.json");
    let sha = "1111111111111111111111111111111111111111";
    let required = "CI";
    let by_flag = bee_with_runs_env(dir.path(), &["ci", "check", "--sha", sha, "--required", required, "--json"], &runs);
    assert_eq!(by_flag.1["source"], "fixture", "{}", by_flag.1);
    let by_file = bee_without_gh(dir.path(), &["ci", "check", "--sha", sha, "--required", required, "--runs-file", runs.to_str().unwrap(), "--json"]);
    assert_eq!(by_file.1["source"], "fixture", "{}", by_file.1);
    let live = bee_without_gh(dir.path(), &["ci", "check", "--sha", sha, "--required", required, "--json"]);
    assert!(live.1.get("source").is_none() && live.1["error"].is_string(), "{}", live.1);
    let text = Command::cargo_bin("bee")
        .unwrap()
        .args(["ci", "check", "--sha", sha, "--required", required, "--runs-file", runs.to_str().unwrap()])
        .current_dir(dir.path())
        .env("BEEHIVE_CONFIG_DIR", dir.path().join("global"))
        .env_remove("BEE_CI_RUNS_FILE")
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&text.stdout).contains("source fixture"), "{}", String::from_utf8_lossy(&text.stdout));
}

#[cfg(unix)]
#[test]
fn verdict_protocol_c3d_release_refuses_to_run_with_a_ci_runs_file_set() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).ancestors().nth(4).unwrap().to_path_buf();
    let out = Command::new("bash")
        .arg(root.join("scripts/release.sh"))
        .arg("0.0.1")
        .current_dir(&root)
        .env("BEE_CI_RUNS_FILE", "/tmp/forged-runs.json")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("BEE_CI_RUNS_FILE is set") && err.contains("nothing was changed"), "{err}");
}

#[test]
fn verdict_protocol_c3e_an_empty_runs_file_environment_variable_with_the_flag_reads_github_not_a_fixture() {
    let dir = project();
    let request = ci_request(dir.path(), "", CI_SHA, CI_SHA, false, false, true);
    let (code, verdict) = bee_with_runs_env(dir.path(), &["verdict", "check", "--request", request.as_str(), "--json", "--ci-runs-fixture"], Path::new(""));
    assert_eq!(code, 0, "{verdict}");
    assert_eq!(verdict["verification"], "unverified", "{verdict}");
    assert_eq!(ci_outcomes(&verdict), vec![("C1".to_string(), "missing".to_string(), "ci:github".to_string())], "{verdict}");
}

#[test]
fn verdict_protocol_c3f_ci_check_labels_an_environment_runs_file_fixture_in_text_and_on_a_failure() {
    let dir = project();
    let sha = CI_SHA;
    let failure = dir.path().join("ci/runs-failure.json");
    let (code, report) = bee_with_runs_env(dir.path(), &["ci", "check", "--sha", sha, "--required", "CI", "--json"], &failure);
    assert_eq!(code, 1, "{report}");
    assert_eq!(report["verdict"], "fail", "{report}");
    assert_eq!(report["source"], "fixture", "{report}");
    let empty = dir.path().join("no-gh-bin");
    std::fs::create_dir_all(&empty).unwrap();
    let text = Command::cargo_bin("bee")
        .unwrap()
        .args(["ci", "check", "--sha", sha, "--required", "CI"])
        .current_dir(dir.path())
        .env("BEEHIVE_CONFIG_DIR", dir.path().join("global"))
        .env("PATH", &empty)
        .env("BEE_CI_RUNS_FILE", dir.path().join("ci/runs-success.json"))
        .env_remove("BEE_HERDING_WORKER")
        .output()
        .unwrap();
    assert_eq!(text.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(stdout.contains(&format!("ci check {sha}: pass (source fixture)")), "{stdout}");
}

#[cfg(unix)]
fn release_in_copy(runs_env: &str, args: &[&str]) -> (Option<i32>, String, Vec<PathBuf>) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).ancestors().nth(4).unwrap().to_path_buf();
    let copy = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(copy.path().join("scripts")).unwrap();
    std::fs::copy(root.join("scripts/release.sh"), copy.path().join("scripts/release.sh")).unwrap();
    let out = std::process::Command::new("bash")
        .arg(copy.path().join("scripts/release.sh"))
        .args(args)
        .current_dir(copy.path())
        .env("BEE_CI_RUNS_FILE", runs_env)
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    let mut files = Vec::new();
    let mut stack = vec![copy.path().to_path_buf()];
    while let Some(d) = stack.pop() {
        for entry in std::fs::read_dir(&d).unwrap().flatten() {
            if entry.path().is_dir() {
                stack.push(entry.path());
            } else {
                files.push(entry.path().strip_prefix(copy.path()).unwrap().to_path_buf());
            }
        }
    }
    (out.status.code(), String::from_utf8_lossy(&out.stderr).into_owned(), files)
}

#[cfg(unix)]
#[test]
fn verdict_protocol_c3g_release_in_a_throwaway_copy_refuses_every_argument_form_and_writes_nothing() {
    for args in [vec![], vec!["0.0.1"], vec!["9.9.9", "--no-test", "--confirm"]] {
        let (code, err, files) = release_in_copy("/tmp/forged-runs.json", &args);
        assert_eq!(code, Some(1), "{args:?}: {err}");
        assert!(err.contains("BEE_CI_RUNS_FILE is set") && err.contains("nothing was changed"), "{args:?}: {err}");
        assert_eq!(files, vec![PathBuf::from("scripts/release.sh")], "{args:?}");
    }
    let (_, err, _) = release_in_copy("", &["0.0.1"]);
    assert!(!err.contains("BEE_CI_RUNS_FILE is set"), "{err}");
}

#[test]
fn verdict_protocol_c4_red_cancelled_wrong_sha_and_missing_keep_their_outcomes_through_the_flag() {
    let red = ci_check("ci/runs-failure.json", CI_SHA, CI_SHA, true, false, true, true);
    assert_eq!((red["verification"].as_str(), red["criteria"][0]["outcome"].as_str(), red["criteria"][0]["reason"].as_str()), (Some("rejected"), Some("fail"), Some("ci_failed")), "{red}");
    let cancelled = ci_check("ci/runs-cancelled.json", CI_SHA, CI_SHA, true, false, true, true);
    assert_eq!((cancelled["criteria"][0]["outcome"].as_str(), cancelled["criteria"][0]["reason"].as_str()), (Some("missing"), Some("ci_cancelled")), "{cancelled}");
    let other = "2222222222222222222222222222222222222222";
    let wrong = ci_check("ci/runs-success.json", CI_SHA, other, true, false, true, true);
    assert_eq!((wrong["verification"].as_str(), wrong["criteria"][0]["outcome"].as_str()), (Some("unverified"), Some("stale")), "{wrong}");
    let wrong_block = ci_check("ci/runs-success.json", other, other, false, true, false, true);
    assert_eq!((wrong_block["criteria"][0]["outcome"].as_str(), wrong_block["criteria"][0]["reason"].as_str()), (Some("stale"), Some("wrong_revision")), "{wrong_block}");
    let gone = ci_check("ci/no-such-runs.json", CI_SHA, CI_SHA, true, false, true, true);
    assert_eq!(gone["criteria"][0]["outcome"], "missing", "{gone}");
    assert_ne!(gone["verification"], "verified", "{gone}");
    let gone_block = ci_check("ci/no-such-runs.json", CI_SHA, CI_SHA, false, true, false, true);
    assert_eq!((gone_block["criteria"][0]["outcome"].as_str(), gone_block["criteria"][0]["reason"].as_str()), (Some("missing"), Some("ci_missing")), "{gone_block}");
}

#[test]
fn verdict_protocol_c5_a_request_with_no_required_criterion_and_no_required_ci_never_reads_verified() {
    let dir = project();
    let mut req = serde_json::json!({
        "schema": "bee-verify-request/1", "request_id": "req-empty", "event_id": "evt-empty", "project": "beehive", "goal_id": "g-1", "task_id": "t-1",
        "profile": "code", "expected_revision": CI_SHA, "criteria": [], "evidence": [], "issued_at": "2026-12-18T10:00:00Z"
    });
    let path = dir.path().join("empty.json");
    for ci in [None, Some(serde_json::json!({"required": false, "checks": ["CI"], "runs_file": "ci/runs-success.json"}))] {
        if let Some(block) = ci {
            req["ci"] = block;
        }
        std::fs::write(&path, serde_json::to_string(&req).unwrap()).unwrap();
        for flag in [false, true] {
            let mut args = vec!["verdict", "check", "--request", path.to_str().unwrap(), "--json"];
            if flag {
                args.push("--ci-runs-fixture");
            }
            let (code, verdict) = bee_without_gh(dir.path(), &args);
            assert_eq!(code, 0, "{verdict}");
            assert_eq!(verdict["verification"], "unverified", "{verdict}");
            assert!(verdict["criteria"].as_array().unwrap().is_empty(), "{verdict}");
            assert!(verdict["reasons"].as_array().unwrap().iter().any(|r| r == "no_required_criteria"), "{verdict}");
        }
    }
}

#[test]
fn verdict_protocol_c6_the_fixture_flag_is_a_check_flag_only() {
    let dir = project();
    let (code, _) = bee(dir.path(), &["verdict", "criteria", "lock", "--request", "x.json", "--ci-runs-fixture", "--json"]);
    assert_ne!(code, 0);
}

fn ci_reasons(verdict: &Value) -> Vec<(String, String, String)> {
    verdict["criteria"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| (c["criterion_id"].as_str().unwrap().to_string(), c["outcome"].as_str().unwrap().to_string(), c["reason"].as_str().unwrap_or("").to_string()))
        .collect()
}

fn triple(a: &str, b: &str, c: &str) -> (String, String, String) {
    (a.to_string(), b.to_string(), c.to_string())
}

#[test]
fn verdict_protocol_c7_a_runs_file_named_in_both_evidence_and_ci_block_is_honoured_only_with_the_flag() {
    let off = ci_check("ci/runs-success.json", CI_SHA, CI_SHA, true, true, true, false);
    assert_eq!(off["verification"], "unverified", "{off}");
    assert_eq!(ci_outcomes(&off), vec![triple("C1", "missing", "ci:github"), triple("ci", "missing", "ci:github")], "{off}");
    assert_eq!(ci_reasons(&off), vec![triple("C1", "missing", "ci_missing"), triple("ci", "missing", "ci_missing")], "{off}");
    let on = ci_check("ci/runs-success.json", CI_SHA, CI_SHA, true, true, true, true);
    assert_eq!(on["verification"], "verified", "{on}");
    assert_eq!(ci_outcomes(&on), vec![triple("C1", "pass", "fixture"), triple("ci", "pass", "fixture")], "{on}");
}

#[test]
fn verdict_protocol_c8_red_cancelled_and_wrong_sha_files_without_the_flag_read_ci_missing_and_on_the_block_keep_outcomes_with_it() {
    let other = "2222222222222222222222222222222222222222";
    for (runs, evidence_sha, expected) in [("ci/runs-failure.json", CI_SHA, CI_SHA), ("ci/runs-cancelled.json", CI_SHA, CI_SHA), ("ci/runs-success.json", CI_SHA, other)] {
        let off = ci_check(runs, evidence_sha, expected, true, true, true, false);
        assert_eq!(off["verification"], "unverified", "{runs} {expected}: {off}");
        assert_eq!(ci_reasons(&off), vec![triple("C1", "missing", "ci_missing"), triple("ci", "missing", "ci_missing")], "{runs} {expected}: {off}");
    }
    let red = ci_check("ci/runs-failure.json", CI_SHA, CI_SHA, false, true, false, true);
    assert_eq!(red["verification"], "rejected", "{red}");
    assert_eq!(ci_reasons(&red), vec![triple("ci", "fail", "ci_failed")], "{red}");
    assert_eq!(ci_outcomes(&red), vec![triple("ci", "fail", "fixture")], "{red}");
    let cancelled = ci_check("ci/runs-cancelled.json", CI_SHA, CI_SHA, false, true, false, true);
    assert_eq!(cancelled["verification"], "unverified", "{cancelled}");
    assert_eq!(ci_reasons(&cancelled), vec![triple("ci", "missing", "ci_cancelled")], "{cancelled}");
}

#[test]
fn verdict_protocol_c9_a_runs_file_stored_in_the_criteria_lock_stays_inert_without_the_flag() {
    for flag in [false, true] {
        let dir = project();
        let request = ci_request(dir.path(), "ci/runs-success.json", CI_SHA, CI_SHA, true, true, true);
        let (code, _) = bee_without_gh(dir.path(), &["verdict", "criteria", "lock", "--request", &request, "--json"]);
        assert_eq!(code, 0);
        let mut args = vec!["verdict", "check", "--request", request.as_str(), "--json"];
        if flag {
            args.push("--ci-runs-fixture");
        }
        let (code, verdict) = bee_without_gh(dir.path(), &args);
        assert_eq!(code, 0, "{verdict}");
        if flag {
            assert_eq!(verdict["verification"], "verified", "{verdict}");
            assert_eq!(ci_outcomes(&verdict), vec![triple("C1", "pass", "fixture"), triple("ci", "pass", "fixture")], "{verdict}");
        } else {
            assert_eq!(verdict["verification"], "unverified", "{verdict}");
            assert_eq!(ci_reasons(&verdict), vec![triple("C1", "missing", "ci_missing"), triple("ci", "missing", "ci_missing")], "{verdict}");
        }
    }
}

#[test]
fn verdict_protocol_c10_with_the_flag_a_missing_or_escaping_runs_file_never_passes() {
    let gone = ci_check("ci/no-such-runs.json", CI_SHA, CI_SHA, true, false, true, true);
    assert_eq!(ci_reasons(&gone), vec![triple("C1", "missing", "dangling_evidence")], "{gone}");
    let outside = tempfile::tempdir().unwrap();
    let forged = outside.path().join("runs.json");
    std::fs::copy(fixtures().join("store/ci/runs-success.json"), &forged).unwrap();
    let forged = forged.to_str().unwrap();
    let escape = ci_check(forged, CI_SHA, CI_SHA, true, false, true, true);
    assert_eq!(escape["verification"], "unverified", "{escape}");
    assert_eq!(ci_reasons(&escape), vec![triple("C1", "missing", "dangling_evidence")], "{escape}");
    let escape_block = ci_check(forged, CI_SHA, CI_SHA, false, true, false, true);
    assert_eq!(escape_block["verification"], "unverified", "{escape_block}");
    assert_eq!(ci_reasons(&escape_block), vec![triple("ci", "missing", "ci_missing")], "{escape_block}");
}
