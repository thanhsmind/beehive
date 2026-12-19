use assert_cmd::Command;
use serde_json::Value;
use std::path::{Path, PathBuf};

const FEATURE: &str = "uat-feature";
const REVISION: &str = "1111111111111111111111111111111111111111";
const OTHER_REVISION: &str = "2222222222222222222222222222222222222222";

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

fn have_ssh_keygen() -> bool {
    let present = std::process::Command::new("ssh-keygen").arg("-?").stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok();
    if !present {
        println!("SKIPPED: ssh-keygen is not installed, so no test key can be made or verified");
    }
    present
}

fn keygen(args: &[&str]) {
    let status = std::process::Command::new("ssh-keygen").args(args).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().unwrap();
    assert!(status.success(), "ssh-keygen {args:?}");
}

struct Key {
    private: PathBuf,
}

impl Key {
    fn new(dir: &Path, name: &str) -> Key {
        let private = dir.join(name);
        keygen(&["-q", "-t", "ed25519", "-N", "", "-C", "test", "-f", private.to_str().unwrap()]);
        Key { private }
    }

    fn public(&self) -> String {
        let text = std::fs::read_to_string(format!("{}.pub", self.private.display())).unwrap();
        text.split_whitespace().take(2).collect::<Vec<_>>().join(" ")
    }

    fn sign(&self, file: &Path) {
        keygen(&["-Y", "sign", "-f", self.private.to_str().unwrap(), "-n", "bee-uat", file.to_str().unwrap()]);
    }
}

struct Sandbox {
    project: tempfile::TempDir,
    home: tempfile::TempDir,
    outside: tempfile::TempDir,
    key: Key,
    next: std::cell::Cell<u32>,
    path_prefix: std::cell::RefCell<Option<PathBuf>>,
}

fn set_mode(path: &Path, mode: u32) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    }
    #[cfg(not(unix))]
    {
        let _ = (path, mode);
    }
}

fn signers_line(key: &Key) -> String {
    format!("tester namespaces=\"bee-uat\" {}\n", key.public())
}

impl Sandbox {
    fn new() -> Sandbox {
        let project = tempfile::tempdir().unwrap();
        copy_store(&fixtures().join("store"), project.path());
        std::fs::write(project.path().join(".bee/onboarding.json"), r#"{"version":1,"completed":true}"#).unwrap();
        std::fs::write(project.path().join(".bee/state.json"), r#"{"phase":"swarming","gates":{}}"#).unwrap();
        std::fs::write(project.path().join(".bee/config.json"), "{}").unwrap();
        let home = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let key = Key::new(outside.path(), "human_key");
        Sandbox { project, home, outside, key, next: std::cell::Cell::new(0), path_prefix: std::cell::RefCell::new(None) }
    }

    fn signers(&self, key: &Key, mode: u32) -> PathBuf {
        let path = self.outside.path().join("allowed_signers");
        let _ = std::fs::remove_file(&path);
        std::fs::write(&path, signers_line(key)).unwrap();
        set_mode(&path, mode);
        path
    }

    fn bee(&self, args: &[&str], signers: Option<&Path>) -> (i32, Value) {
        let mut cmd = Command::cargo_bin("bee").unwrap();
        cmd.args(args)
            .current_dir(self.project.path())
            .env("HOME", self.home.path())
            .env("BEEHIVE_CONFIG_DIR", self.project.path().join("global"))
            .env_remove("BEE_HERDING_WORKER")
            .env_remove("BEE_CI_RUNS_FILE")
            .env_remove("BEE_UAT_ALLOWED_SIGNERS");
        if let Some(path) = signers {
            cmd.env("BEE_UAT_ALLOWED_SIGNERS", path);
        }
        if let Some(prefix) = self.path_prefix.borrow().as_ref() {
            let inherited = std::env::var_os("PATH").unwrap_or_default();
            let dirs = std::iter::once(prefix.clone()).chain(std::env::split_paths(&inherited));
            cmd.env("PATH", std::env::join_paths(dirs).unwrap());
        }
        let out = cmd.output().unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        let parsed = serde_json::from_str(stdout.trim()).unwrap_or_else(|e| panic!("{args:?} printed no JSON ({e}): {stdout}\n{}", String::from_utf8_lossy(&out.stderr)));
        (out.status.code().unwrap_or(-1), parsed)
    }

    fn attestation(&self, name: &str, edit: impl Fn(&mut Value)) -> PathBuf {
        let mut att = serde_json::json!({
            "schema": "bee-uat-attestation/1",
            "identity": "tester",
            "project": "beehive",
            "request_id": "req-1",
            "goal_id": "g-1",
            "task_id": "t-1",
            "revision": REVISION,
            "decision": "approved",
            "signed_at": "2026-12-18T10:30:00Z"
        });
        edit(&mut att);
        let path = self.outside.path().join(name);
        std::fs::write(&path, att.to_string()).unwrap();
        path
    }

    fn signed(&self, name: &str, edit: impl Fn(&mut Value)) -> PathBuf {
        let path = self.attestation(name, edit);
        self.key.sign(&path);
        path
    }

    fn check(&self, decision: &str, confirmation: &str, signers: Option<&Path>) -> Value {
        let event = format!("ev-{}", self.next.replace(self.next.get() + 1));
        let verdict = self.check_event(&event, decision, confirmation, signers, |_| {});
        assert_eq!(verdict["verification"], "verified", "{verdict}");
        assert_eq!(verdict["evidence_mode"], "live", "{verdict}");
        verdict
    }

    fn check_event(&self, event: &str, decision: &str, confirmation: &str, signers: Option<&Path>, edit: impl Fn(&mut Value)) -> Value {
        let mut request: Value = serde_json::from_str(&std::fs::read_to_string(fixtures().join("A1-uat-acceptance-base.request.json")).unwrap()).unwrap();
        request["event_id"] = Value::from(event);
        edit(&mut request);
        request["acceptance"] = serde_json::json!({
            "request_id": "req-1",
            "actor": "human",
            "decision": decision,
            "scope": {"goal_id": "g-1", "task_id": "t-1", "revision": REVISION},
            "confirmation_ref": confirmation,
            "at": "2026-12-18T10:30:00Z"
        });
        let file = self.project.path().join("approval.run.json");
        std::fs::write(&file, request.to_string()).unwrap();
        let (code, verdict) = self.bee(&["verdict", "check", "--request", file.to_str().unwrap(), "--json"], signers);
        assert_eq!(code, 0, "{verdict}");
        verdict
    }

    fn stored_rows(&self) -> Vec<Value> {
        std::fs::read_to_string(self.project.path().join(".bee/verdicts.jsonl")).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
    }

    fn forge_row(&self, event: &str, verdict: Value) {
        let store = self.project.path().join(".bee/verdicts.jsonl");
        let mut rows = std::fs::read_to_string(&store).unwrap_or_default();
        rows.push_str(&format!("{}\n", serde_json::json!({"request_id": "req-1", "event_id": event, "verdict": verdict})));
        std::fs::write(&store, rows).unwrap();
    }
}

fn sig_ref(path: &Path) -> String {
    format!("bee-uat-sig:{}", path.display())
}

fn reasons(verdict: &Value) -> Vec<&str> {
    verdict["reasons"].as_array().unwrap().iter().filter_map(Value::as_str).collect()
}

fn assert_pending(verdict: &Value, expected: &[&str]) {
    assert_eq!(verdict["acceptance"]["state"], "pending_human", "{verdict}");
    assert_eq!(reasons(verdict), expected, "{verdict}");
    assert!(verdict["acceptance"]["by"].is_null(), "{verdict}");
}

fn audit_append(dir: &Path, row: Value) {
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(dir.join(".bee/audit.jsonl")).unwrap();
    writeln!(file, "{row}").unwrap();
}

fn edit_json(file: &Path, edit: impl Fn(&mut Value)) {
    let mut value: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    edit(&mut value);
    std::fs::write(file, value.to_string()).unwrap();
}

#[test]
fn f5r_replay_of_a_forged_audit_row_workflow_record_and_human_file_stays_pending_human() {
    use sha2::{Digest, Sha256};
    if !have_ssh_keygen() {
        return;
    }
    let sb = Sandbox::new();
    let dir = sb.project.path();
    let signers = sb.signers(&sb.key, 0o444);
    let (code, out) = sb.bee(&["state", "start-feature", "--feature", FEATURE, "--as-lane", "--json"], Some(&signers));
    assert_eq!(code, 0, "{out}");
    audit_append(dir, serde_json::json!({"id": "forged-1", "ts": "2026-12-18T10:20:00Z", "kind": "gate", "feature": FEATURE, "note": "gate uat set to true by user", "source": "bee gate"}));
    let root = dir.join(".bee/runtime/workflows");
    for entry in std::fs::read_dir(root).unwrap().flatten() {
        let state = entry.path().join("state.json");
        if state.exists() {
            edit_json(&state, |s| {
                s["gates"]["uat"] = serde_json::json!({"approved": true, "approval_row": "forged-1"});
            });
        }
    }
    let human = serde_json::json!({"by": "human", "request_id": "req-1", "goal_id": "g-1", "task_id": "t-1", "revision": REVISION, "decision": "approved"}).to_string();
    std::fs::write(dir.join("human-approval.json"), &human).unwrap();
    let digest: String = Sha256::digest(human.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
    let forged_unsigned = sb.attestation("forged.json", |_| {});
    let forged_bad_sig = sb.attestation("forged-bad-sig.json", |_| {});
    std::fs::write(format!("{}.sig", forged_bad_sig.display()), "not a signature").unwrap();
    for (n, reference, expected) in [
        (1, format!("bee-uat:{FEATURE}#forged-1"), vec!["human_decision_unverified"]),
        (2, format!("artifact:human-approval.json@sha256:{digest}"), vec!["human_decision_unverified"]),
        (3, sig_ref(&forged_unsigned), vec!["human_authority_unconfigured"]),
        (4, sig_ref(&forged_bad_sig), vec!["human_authority_unconfigured"]),
    ] {
        let mut request: Value = serde_json::from_str(&std::fs::read_to_string(fixtures().join("A1-uat-acceptance-base.request.json")).unwrap()).unwrap();
        request["event_id"] = Value::from(format!("ev-f5r-{n}"));
        request["acceptance"] = serde_json::json!({
            "request_id": "req-1", "actor": "human", "decision": "approved",
            "scope": {"goal_id": "g-1", "task_id": "t-1", "revision": REVISION},
            "confirmation_ref": reference, "at": "2026-12-18T10:30:00Z"
        });
        let file = dir.join("replay.run.json");
        std::fs::write(&file, request.to_string()).unwrap();
        let (code, verdict) = sb.bee(&["verdict", "check", "--request", file.to_str().unwrap(), "--json"], Some(&signers));
        assert_eq!(code, 0, "{verdict}");
        assert_pending(&verdict, &expected);
    }
}

#[test]
fn a_signed_attestation_from_a_source_in_a_user_writable_chain_is_pending_human() {
    if !have_ssh_keygen() {
        return;
    }
    let sb = Sandbox::new();
    let signers = sb.signers(&sb.key, 0o444);
    let att = sb.signed("ok.json", |_| {});
    let verdict = sb.check("approved", &sig_ref(&att), Some(&signers));
    assert_pending(&verdict, &["human_authority_unconfigured"]);
}

#[test]
fn the_user_level_allowed_signers_file_the_user_owns_is_not_a_trusted_source() {
    if !have_ssh_keygen() {
        return;
    }
    let sb = Sandbox::new();
    let user_file = sb.home.path().join(".config/bee/uat_allowed_signers");
    std::fs::create_dir_all(user_file.parent().unwrap()).unwrap();
    std::fs::write(&user_file, signers_line(&sb.key)).unwrap();
    set_mode(&user_file, 0o444);
    let att = sb.signed("ok.json", |_| {});
    let verdict = sb.check("approved", &sig_ref(&att), None);
    assert_pending(&verdict, &["human_authority_unconfigured"]);
}

#[test]
fn a_declined_decision_reads_declined_and_an_approval_from_an_untrusted_chain_is_pending_human() {
    if !have_ssh_keygen() {
        return;
    }
    let sb = Sandbox::new();
    let signers = sb.signers(&sb.key, 0o444);
    let att = sb.signed("declined.json", |a| a["decision"] = Value::from("declined"));
    let verdict = sb.check("declined", &sig_ref(&att), Some(&signers));
    assert_eq!(verdict["acceptance"]["state"], "declined", "{verdict}");
    let verdict = sb.check("approved", &sig_ref(&att), Some(&signers));
    assert_pending(&verdict, &["human_authority_unconfigured"]);
}

type Mutation = Box<dyn Fn(&mut Value)>;

#[test]
fn an_attestation_that_does_not_bind_the_request_scope_is_pending_human() {
    if !have_ssh_keygen() {
        return;
    }
    let sb = Sandbox::new();
    let signers = sb.signers(&sb.key, 0o444);
    let cases: Vec<(&str, Mutation)> = vec![
        ("wrong-goal", Box::new(|a| a["goal_id"] = Value::from("g-other"))),
        ("wrong-task", Box::new(|a| a["task_id"] = Value::from("t-other"))),
        ("swapped", Box::new(|a| {
            a["goal_id"] = Value::from("t-1");
            a["task_id"] = Value::from("g-1");
        })),
        ("wrong-revision", Box::new(|a| a["revision"] = Value::from(OTHER_REVISION))),
        ("short-sha", Box::new(|a| a["revision"] = Value::from(&REVISION[..7]))),
        ("wrong-request", Box::new(|a| a["request_id"] = Value::from("req-other"))),
        ("wrong-project", Box::new(|a| a["project"] = Value::from("other"))),
        ("wrong-schema", Box::new(|a| a["schema"] = Value::from("bee-uat-attestation/2"))),
        ("wrong-decision", Box::new(|a| a["decision"] = Value::from("declined"))),
    ];
    for (name, edit) in cases {
        let att = sb.signed(&format!("{name}.json"), edit);
        let verdict = sb.check("approved", &sig_ref(&att), Some(&signers));
        assert_pending(&verdict, &["human_authority_unconfigured"]);
    }
}

#[test]
fn an_upper_case_full_sha_attestation_from_an_untrusted_chain_is_pending_human() {
    if !have_ssh_keygen() {
        return;
    }
    let sb = Sandbox::new();
    let signers = sb.signers(&sb.key, 0o444);
    let upper_request_sha = REVISION.to_ascii_uppercase();
    let att = sb.signed("upper-same.json", |a| a["revision"] = Value::from(upper_request_sha.clone()));
    let verdict = sb.check("approved", &sig_ref(&att), Some(&signers));
    assert_pending(&verdict, &["human_authority_unconfigured"]);
}

#[test]
fn a_fake_ref_and_a_ref_to_a_missing_file_are_pending_human() {
    if !have_ssh_keygen() {
        return;
    }
    let sb = Sandbox::new();
    let signers = sb.signers(&sb.key, 0o444);
    let verdict = sb.check("approved", "bee-uat-signed:whatever", Some(&signers));
    assert_pending(&verdict, &["human_decision_unverified"]);
    let verdict = sb.check("approved", "bee-uat-sig:", Some(&signers));
    assert_pending(&verdict, &["human_decision_unverified"]);
    let missing = sb.outside.path().join("nope.json");
    let verdict = sb.check("approved", &sig_ref(&missing), Some(&signers));
    assert_pending(&verdict, &["human_authority_unconfigured"]);
}

#[test]
fn a_signature_by_a_key_outside_allowed_signers_is_pending_human() {
    if !have_ssh_keygen() {
        return;
    }
    let sb = Sandbox::new();
    let signers = sb.signers(&sb.key, 0o444);
    let stranger = Key::new(sb.outside.path(), "stranger_key");
    let att = sb.attestation("stranger.json", |_| {});
    stranger.sign(&att);
    let verdict = sb.check("approved", &sig_ref(&att), Some(&signers));
    assert_pending(&verdict, &["human_authority_unconfigured"]);
}

#[test]
fn an_allowed_signers_file_inside_the_project_is_refused() {
    if !have_ssh_keygen() {
        return;
    }
    let sb = Sandbox::new();
    let inside = sb.project.path().join("allowed_signers");
    std::fs::write(&inside, signers_line(&sb.key)).unwrap();
    set_mode(&inside, 0o444);
    let att = sb.signed("ok.json", |_| {});
    let verdict = sb.check("approved", &sig_ref(&att), Some(&inside));
    assert_pending(&verdict, &["human_authority_unconfigured"]);
    let in_store = sb.project.path().join(".bee/allowed_signers");
    std::fs::write(&in_store, signers_line(&sb.key)).unwrap();
    set_mode(&in_store, 0o444);
    let verdict = sb.check("approved", &sig_ref(&att), Some(&in_store));
    assert_pending(&verdict, &["human_authority_unconfigured"]);
}

#[cfg(unix)]
#[test]
fn an_allowed_signers_file_the_user_can_write_is_refused() {
    if !have_ssh_keygen() {
        return;
    }
    let sb = Sandbox::new();
    let att = sb.signed("ok.json", |_| {});
    for mode in [0o644, 0o664, 0o666, 0o640 | 0o020] {
        let signers = sb.signers(&sb.key, mode);
        let verdict = sb.check("approved", &sig_ref(&att), Some(&signers));
        assert_pending(&verdict, &["human_authority_unconfigured"]);
    }
}

#[test]
fn an_unset_or_missing_allowed_signers_path_is_refused() {
    if !have_ssh_keygen() {
        return;
    }
    let sb = Sandbox::new();
    let att = sb.signed("ok.json", |_| {});
    let verdict = sb.check("approved", &sig_ref(&att), None);
    assert_pending(&verdict, &["human_authority_unconfigured"]);
    let missing = sb.outside.path().join("absent_signers");
    let verdict = sb.check("approved", &sig_ref(&att), Some(&missing));
    assert_pending(&verdict, &["human_authority_unconfigured"]);
}

#[test]
fn a_request_cannot_name_the_allowed_signers_file() {
    if !have_ssh_keygen() {
        return;
    }
    let sb = Sandbox::new();
    let att = sb.signed("ok.json", |_| {});
    let own = sb.outside.path().join("own_signers");
    std::fs::write(&own, signers_line(&sb.key)).unwrap();
    set_mode(&own, 0o444);
    edit_json(&sb.project.path().join(".bee/config.json"), |c| {
        c["uat_allowed_signers"] = Value::from(own.display().to_string());
        c["allowed_signers"] = Value::from(own.display().to_string());
    });
    let mut request: Value = serde_json::from_str(&std::fs::read_to_string(fixtures().join("A1-uat-acceptance-base.request.json")).unwrap()).unwrap();
    request["allowed_signers"] = Value::from(own.display().to_string());
    request["acceptance"] = serde_json::json!({
        "request_id": "req-1", "actor": "human", "decision": "approved", "allowed_signers": own.display().to_string(),
        "scope": {"goal_id": "g-1", "task_id": "t-1", "revision": REVISION},
        "confirmation_ref": sig_ref(&att), "at": "2026-12-18T10:30:00Z"
    });
    let file = sb.project.path().join("approval.run.json");
    std::fs::write(&file, request.to_string()).unwrap();
    let (code, verdict) = sb.bee(&["verdict", "check", "--request", file.to_str().unwrap(), "--json"], None);
    assert_eq!(code, 0, "{verdict}");
    assert_pending(&verdict, &["human_authority_unconfigured"]);
}

#[test]
fn fixture_ci_evidence_never_reads_verified_and_is_labelled() {
    let sb = Sandbox::new();
    let request = serde_json::json!({
        "schema": "bee-verify-request/1", "request_id": "req-ci", "event_id": "evt-ci", "project": "beehive", "goal_id": "g-1", "task_id": "t-1",
        "profile": "audit", "expected_revision": "1111111111111111111111111111111111111111",
        "criteria": [{"criterion_id": "C1", "required": true, "evidence_kind": "ci"}],
        "evidence": [{"criterion_id": "C1", "evidence_ref": "ci:101@1111111111111111111111111111111111111111", "executor": "ci:github", "runs_file": "ci/runs-success.json"}],
        "issued_at": "2026-12-18T10:00:00Z"
    });
    let file = sb.project.path().join("ci.run.json");
    std::fs::write(&file, request.to_string()).unwrap();
    let (code, verdict) = sb.bee(&["verdict", "check", "--request", file.to_str().unwrap(), "--json", "--ci-runs-fixture"], None);
    assert_eq!(code, 0, "{verdict}");
    assert_eq!(verdict["criteria"][0]["outcome"], "pass", "{verdict}");
    assert_eq!(verdict["criteria"][0]["executor"], "fixture", "{verdict}");
    assert_eq!(verdict["verification"], "unverified", "{verdict}");
    assert_eq!(verdict["evidence_mode"], "fixture", "{verdict}");
    assert_eq!(reasons(&verdict), ["fixture_evidence"], "{verdict}");
}

#[test]
fn artifact_evidence_without_a_fixture_is_live() {
    let sb = Sandbox::new();
    let request = fixtures().join("F02-audit-pass-no-ci.request.json");
    let (code, verdict) = sb.bee(&["verdict", "check", "--request", request.to_str().unwrap(), "--json"], None);
    assert_eq!(code, 0, "{verdict}");
    assert_eq!(verdict["verification"], "verified", "{verdict}");
    assert_eq!(verdict["evidence_mode"], "live", "{verdict}");
}

#[cfg(unix)]
#[test]
fn vr39t_a_symlink_outside_the_project_to_an_allowed_signers_file_inside_it_is_refused() {
    if !have_ssh_keygen() {
        return;
    }
    let sb = Sandbox::new();
    let inside = sb.project.path().join(".bee/uat_signers");
    std::fs::write(&inside, signers_line(&sb.key)).unwrap();
    set_mode(&inside, 0o444);
    let link = sb.outside.path().join("signers_link");
    std::os::unix::fs::symlink(&inside, &link).unwrap();
    let att = sb.signed("ok.json", |_| {});
    let verdict = sb.check("approved", &sig_ref(&att), Some(&link));
    assert_pending(&verdict, &["human_authority_unconfigured"]);
}

#[test]
fn vr39t_an_attestation_edited_after_signing_is_pending_human() {
    if !have_ssh_keygen() {
        return;
    }
    let sb = Sandbox::new();
    let signers = sb.signers(&sb.key, 0o444);
    let att = sb.signed("edited.json", |_| {});
    let text = std::fs::read_to_string(&att).unwrap().replace("\"g-1\"", "\"g-1 \"");
    std::fs::write(&att, text).unwrap();
    let verdict = sb.check("approved", &sig_ref(&att), Some(&signers));
    assert_pending(&verdict, &["human_authority_unconfigured"]);
}

fn ci_env_check(sb: &Sandbox, runs_env: &Path, flag: bool) -> Value {
    let request = serde_json::json!({
        "schema": "bee-verify-request/1", "request_id": "req-env", "event_id": format!("evt-env-{flag}"), "project": "beehive", "goal_id": "g-1", "task_id": "t-1",
        "profile": "audit", "expected_revision": REVISION,
        "criteria": [{"criterion_id": "C1", "required": true, "evidence_kind": "ci"}],
        "evidence": [{"criterion_id": "C1", "evidence_ref": format!("ci:101@{REVISION}"), "executor": "ci:github"}],
        "issued_at": "2026-12-18T10:00:00Z"
    });
    let file = sb.project.path().join(format!("ci-env-{flag}.run.json"));
    std::fs::write(&file, request.to_string()).unwrap();
    let empty_path = sb.outside.path().join("empty-path");
    std::fs::create_dir_all(&empty_path).unwrap();
    let mut args = vec!["verdict", "check", "--request", file.to_str().unwrap(), "--json"];
    if flag {
        args.push("--ci-runs-fixture");
    }
    let out = Command::cargo_bin("bee")
        .unwrap()
        .args(&args)
        .current_dir(sb.project.path())
        .env("HOME", sb.home.path())
        .env("BEEHIVE_CONFIG_DIR", sb.project.path().join("global"))
        .env("PATH", &empty_path)
        .env("BEE_CI_RUNS_FILE", runs_env)
        .env_remove("BEE_HERDING_WORKER")
        .env_remove("BEE_UAT_ALLOWED_SIGNERS")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
    serde_json::from_slice(&out.stdout).unwrap()
}

#[test]
fn vr39t_a_ci_runs_file_from_the_environment_never_reads_verified() {
    let sb = Sandbox::new();
    let runs = sb.project.path().join("ci/runs-success.json");
    let verdict = ci_env_check(&sb, &runs, true);
    assert_eq!(verdict["criteria"][0]["outcome"], "pass", "{verdict}");
    assert_eq!(verdict["criteria"][0]["executor"], "fixture", "{verdict}");
    assert_eq!(verdict["verification"], "unverified", "{verdict}");
    assert_eq!(verdict["evidence_mode"], "fixture", "{verdict}");
    assert_eq!(reasons(&verdict), ["fixture_evidence"], "{verdict}");
    let verdict = ci_env_check(&sb, &runs, false);
    assert_ne!(verdict["criteria"][0]["outcome"], "pass", "{verdict}");
    assert_eq!(verdict["verification"], "unverified", "{verdict}");
    assert_eq!(verdict["evidence_mode"], "live", "{verdict}");
}

#[test]
fn vr39t_a_worker_made_default_allowed_signers_file_is_not_a_trusted_source() {
    if !have_ssh_keygen() {
        return;
    }
    let sb = Sandbox::new();
    let worker = Key::new(sb.project.path(), "worker_key");
    let user_file = sb.home.path().join(".config/bee/uat_allowed_signers");
    std::fs::create_dir_all(user_file.parent().unwrap()).unwrap();
    std::fs::write(&user_file, signers_line(&worker)).unwrap();
    set_mode(&user_file, 0o444);
    let att = sb.attestation("worker.json", |_| {});
    worker.sign(&att);
    let verdict = sb.check("approved", &sig_ref(&att), None);
    assert_ne!(verdict["acceptance"]["state"], "accepted", "{verdict}");
}

#[cfg(unix)]
#[test]
fn vr45_a_read_only_file_the_user_owns_in_a_user_writable_directory_is_refused() {
    if !have_ssh_keygen() {
        return;
    }
    let sb = Sandbox::new();
    let att = sb.signed("ok.json", |_| {});
    let signers = sb.signers(&sb.key, 0o444);
    let verdict = sb.check("approved", &sig_ref(&att), Some(&signers));
    assert_pending(&verdict, &["human_authority_unconfigured"]);
    let dir = sb.outside.path().join("locked");
    std::fs::create_dir_all(&dir).unwrap();
    let nested = dir.join("allowed_signers");
    std::fs::write(&nested, signers_line(&sb.key)).unwrap();
    set_mode(&nested, 0o444);
    set_mode(&dir, 0o555);
    let verdict = sb.check("approved", &sig_ref(&att), Some(&nested));
    set_mode(&dir, 0o755);
    assert_pending(&verdict, &["human_authority_unconfigured"]);
}

#[cfg(unix)]
#[test]
fn vr45_a_symlink_into_a_user_writable_location_is_refused() {
    if !have_ssh_keygen() {
        return;
    }
    let sb = Sandbox::new();
    let att = sb.signed("ok.json", |_| {});
    let target = sb.signers(&sb.key, 0o444);
    let link = sb.home.path().join("signers_link");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    let verdict = sb.check("approved", &sig_ref(&att), Some(&link));
    assert_pending(&verdict, &["human_authority_unconfigured"]);
}

#[cfg(unix)]
#[test]
fn vr45_a_file_owned_by_another_account_is_not_trusted_for_a_signer_it_does_not_list() {
    let root_owned = Path::new("/etc/passwd");
    if !root_owned.is_file() || !have_ssh_keygen() {
        println!("SKIPPED: no root-owned file is available to stand in for another account's allowed_signers file");
        return;
    }
    let sb = Sandbox::new();
    let att = sb.signed("ok.json", |_| {});
    let verdict = sb.check("approved", &sig_ref(&att), Some(root_owned));
    assert_pending(&verdict, &["human_authority_unconfigured"]);
}

#[cfg(unix)]
#[test]
fn vr45t_a_symlinked_directory_into_a_read_only_user_owned_directory_is_refused() {
    if !have_ssh_keygen() {
        return;
    }
    let sb = Sandbox::new();
    let att = sb.signed("ok.json", |_| {});
    let dir = sb.outside.path().join("locked");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("allowed_signers"), signers_line(&sb.key)).unwrap();
    set_mode(&dir.join("allowed_signers"), 0o444);
    set_mode(&dir, 0o555);
    let link = sb.home.path().join("linked_dir");
    std::os::unix::fs::symlink(&dir, &link).unwrap();
    let verdict = sb.check("approved", &sig_ref(&att), Some(&link.join("allowed_signers")));
    set_mode(&dir, 0o755);
    assert_pending(&verdict, &["human_authority_unconfigured"]);
}

#[test]
fn vr45t_a_forged_verdict_row_in_the_store_is_not_replayed_as_accepted() {
    if !have_ssh_keygen() {
        return;
    }
    let sb = Sandbox::new();
    let worker = Key::new(sb.project.path(), "worker_key");
    let att = sb.attestation("worker.json", |_| {});
    worker.sign(&att);
    sb.forge_row(
        "ev-0",
        serde_json::json!({
            "schema": "bee-verdict/1", "request_id": "req-1", "event_id": "ev-0",
            "verification": "verified", "evidence_mode": "live",
            "acceptance": {"state": "accepted", "by": "human"}, "reasons": []
        }),
    );
    let verdict = sb.check("approved", &sig_ref(&att), None);
    assert_ne!(verdict["acceptance"]["state"], "accepted", "{verdict}");
    assert_eq!(verdict["acceptance"]["state"], "pending_human", "{verdict}");
    assert_eq!(verdict["duplicate"], true, "{verdict}");
    assert!(reasons(&verdict).contains(&"stored_verdict_mismatch"), "{verdict}");
    assert!(reasons(&verdict).contains(&"human_authority_unconfigured"), "{verdict}");
}

#[test]
fn vr47_a_forged_verified_row_does_not_lift_an_unverified_request() {
    let sb = Sandbox::new();
    sb.forge_row(
        "ev-self",
        serde_json::json!({
            "schema": "bee-verdict/1", "request_id": "req-1", "event_id": "ev-self",
            "verification": "verified", "evidence_mode": "live",
            "acceptance": {"state": "not_required"}, "reasons": []
        }),
    );
    let verdict = sb.check_event("ev-self", "approved", "", None, |request| {
        request["evidence"][0]["executor"] = Value::from("self-reported");
    });
    assert_eq!(verdict["verification"], "unverified", "{verdict}");
    assert_eq!(verdict["duplicate"], true, "{verdict}");
    assert!(reasons(&verdict).contains(&"self_reported"), "{verdict}");
    assert!(reasons(&verdict).contains(&"stored_verdict_mismatch"), "{verdict}");
    assert_eq!(sb.stored_rows().len(), 1);
}

#[test]
fn vr47_an_honest_duplicate_matches_the_stored_row_and_writes_nothing() {
    let sb = Sandbox::new();
    let first = sb.check_event("ev-same", "approved", "", None, |_| {});
    assert_eq!(first["duplicate"], false, "{first}");
    let again = sb.check_event("ev-same", "approved", "", None, |_| {});
    assert_eq!(again["duplicate"], true, "{again}");
    assert!(!reasons(&again).contains(&"stored_verdict_mismatch"), "{again}");
    assert_eq!(again["verification"], first["verification"], "{again}");
    assert_eq!(again["acceptance"], first["acceptance"], "{again}");
    assert_eq!(reasons(&again), reasons(&first));
    assert_eq!(sb.stored_rows().len(), 1);
}

fn locked_two_criteria(sb: &Sandbox) -> (Value, std::path::PathBuf) {
    let mut request: Value = serde_json::from_str(&std::fs::read_to_string(fixtures().join("A1-uat-acceptance-base.request.json")).unwrap()).unwrap();
    request["profile"] = Value::from("audit");
    request["criteria"].as_array_mut().unwrap().push(serde_json::json!({"criterion_id": "BEE-02.b", "text": "artifact", "required": true, "scope": [], "evidence_kind": "artifact"}));
    request["evidence"].as_array_mut().unwrap().push(serde_json::json!({"criterion_id": "BEE-02.b", "evidence_ref": format!("artifact:evidence.txt@{}", "0".repeat(64)), "executor": "reviewer"}));
    std::fs::write(sb.project.path().join("evidence.txt"), "artifact\n").unwrap();
    let file = sb.project.path().join("lock.run.json");
    std::fs::write(&file, request.to_string()).unwrap();
    let (code, locked) = sb.bee(&["verdict", "criteria", "lock", "--request", file.to_str().unwrap(), "--json"], None);
    assert_eq!(code, 0, "{locked}");
    (request, file)
}

fn rewrite_lock_rows(sb: &Sandbox, edit: impl Fn(&mut Value)) {
    let lock = sb.project.path().join(".bee/verdict-criteria.jsonl");
    let rewritten: String = std::fs::read_to_string(&lock)
        .unwrap()
        .lines()
        .map(|line| {
            let mut row: Value = serde_json::from_str(line).unwrap();
            edit(&mut row);
            format!("{row}\n")
        })
        .collect();
    std::fs::write(&lock, rewritten).unwrap();
}

fn recheck(sb: &Sandbox, request: &mut Value, file: &std::path::Path, event: &str) -> Value {
    request["event_id"] = Value::from(event);
    std::fs::write(file, request.to_string()).unwrap();
    sb.bee(&["verdict", "check", "--request", file.to_str().unwrap(), "--json"], None).1
}

#[test]
fn vr47t_a_forged_lock_that_drops_a_failing_criterion_does_not_lift_the_verdict() {
    let sb = Sandbox::new();
    let (mut request, file) = locked_two_criteria(&sb);
    let (_, honest) = sb.bee(&["verdict", "check", "--request", file.to_str().unwrap(), "--json"], None);
    assert_eq!(honest["verification"], "unverified", "{honest}");
    assert!(reasons(&honest).contains(&"artifact_digest_mismatch"), "{honest}");
    rewrite_lock_rows(&sb, |row| row["criteria"].as_array_mut().unwrap().retain(|c| c["criterion_id"] != "BEE-02.b"));
    let verdict = recheck(&sb, &mut request, &file, "evt-after-forged-lock");
    assert_ne!(verdict["verification"], "verified", "{verdict}");
    assert!(reasons(&verdict).contains(&"criteria_lock_mismatch"), "{verdict}");
}

#[test]
fn vr48_an_appended_higher_revision_lock_row_that_drops_a_criterion_does_not_lift_the_verdict() {
    let sb = Sandbox::new();
    let (mut request, file) = locked_two_criteria(&sb);
    let lock = sb.project.path().join(".bee/verdict-criteria.jsonl");
    let first = std::fs::read_to_string(&lock).unwrap();
    let mut row: Value = serde_json::from_str(first.lines().last().unwrap()).unwrap();
    row["revision"] = Value::from(row["revision"].as_u64().unwrap() + 1);
    row["criteria"].as_array_mut().unwrap().retain(|c| c["criterion_id"] != "BEE-02.b");
    std::fs::write(&lock, format!("{first}{row}\n")).unwrap();
    let verdict = recheck(&sb, &mut request, &file, "evt-appended-row");
    assert_eq!(verdict["verification"], "unverified", "{verdict}");
    assert!(reasons(&verdict).contains(&"criteria_lock_mismatch"), "{verdict}");
}

#[test]
fn vr48_a_lock_that_sets_a_required_criterion_optional_does_not_lift_the_verdict() {
    let sb = Sandbox::new();
    let (mut request, file) = locked_two_criteria(&sb);
    rewrite_lock_rows(&sb, |row| {
        for c in row["criteria"].as_array_mut().unwrap() {
            if c["criterion_id"] == "BEE-02.b" {
                c["required"] = Value::from(false);
            }
        }
    });
    let verdict = recheck(&sb, &mut request, &file, "evt-optional-lock");
    assert_eq!(verdict["verification"], "unverified", "{verdict}");
    assert!(reasons(&verdict).contains(&"criteria_lock_mismatch"), "{verdict}");
}

#[test]
fn vr48_an_honest_lock_that_matches_the_request_adds_no_mismatch_and_stays_verified() {
    let sb = Sandbox::new();
    let mut request: Value = serde_json::from_str(&std::fs::read_to_string(fixtures().join("A1-uat-acceptance-base.request.json")).unwrap()).unwrap();
    request["profile"] = Value::from("audit");
    let file = sb.project.path().join("lock.run.json");
    std::fs::write(&file, request.to_string()).unwrap();
    let path = file.to_str().unwrap();
    let (code, locked) = sb.bee(&["verdict", "criteria", "lock", "--request", path, "--json"], None);
    assert_eq!(code, 0, "{locked}");
    let (_, verdict) = sb.bee(&["verdict", "check", "--request", path, "--json"], None);
    assert!(!reasons(&verdict).contains(&"criteria_lock_mismatch"), "{verdict}");
    assert!(!reasons(&verdict).contains(&"criteria_changed_since_lock"), "{verdict}");
    let plain_sb = Sandbox::new();
    let (_, plain) = plain_sb.bee(&["verdict", "check", "--request", path, "--json"], None);
    assert_eq!(verdict["verification"], plain["verification"], "{verdict} vs {plain}");
}

const EVIDENCE_TXT_SHA256: &str = "5b3513f580c8397212ff2c8f459c199efc0c90e4354a5f3533adf0a3fff3a530";

#[test]
fn vr48t_a_deleted_lock_row_falls_back_to_the_request_criteria_and_stays_unverified() {
    let sb = Sandbox::new();
    let (mut request, file) = locked_two_criteria(&sb);
    std::fs::write(sb.project.path().join(".bee/verdict-criteria.jsonl"), "").unwrap();
    let verdict = recheck(&sb, &mut request, &file, "evt-lock-deleted");
    assert_eq!(verdict["verification"], "unverified", "{verdict}");
    assert!(verdict["lock_revision"].is_null(), "{verdict}");
    assert!(reasons(&verdict).contains(&"artifact_digest_mismatch"), "{verdict}");
}

#[test]
fn vr48t_a_forged_lock_with_a_forged_verified_store_row_stays_unverified() {
    let sb = Sandbox::new();
    let (mut request, file) = locked_two_criteria(&sb);
    let honest = recheck(&sb, &mut request, &file, "evt-forged-both");
    assert_eq!(honest["verification"], "unverified", "{honest}");
    rewrite_lock_rows(&sb, |row| row["criteria"].as_array_mut().unwrap().retain(|c| c["criterion_id"] != "BEE-02.b"));
    let store = sb.project.path().join(".bee/verdicts.jsonl");
    let forged: String = std::fs::read_to_string(&store)
        .unwrap()
        .lines()
        .map(|line| {
            let mut row: Value = serde_json::from_str(line).unwrap();
            row["verdict"]["verification"] = Value::from("verified");
            row["verdict"]["reasons"] = serde_json::json!([]);
            format!("{row}\n")
        })
        .collect();
    std::fs::write(&store, forged).unwrap();
    let verdict = recheck(&sb, &mut request, &file, "evt-forged-both");
    assert_eq!(verdict["verification"], "unverified", "{verdict}");
    assert_eq!(verdict["duplicate"], true, "{verdict}");
    assert!(reasons(&verdict).contains(&"criteria_lock_mismatch"), "{verdict}");
    assert!(reasons(&verdict).contains(&"stored_verdict_mismatch"), "{verdict}");
    assert_eq!(sb.stored_rows().len(), 1);
}

#[test]
fn vr48t_a_lock_that_renames_a_required_criterion_does_not_lift_the_verdict() {
    let sb = Sandbox::new();
    let (mut request, file) = locked_two_criteria(&sb);
    rewrite_lock_rows(&sb, |row| {
        for c in row["criteria"].as_array_mut().unwrap() {
            if c["criterion_id"] == "BEE-02.b" {
                c["criterion_id"] = Value::from("bee-02.b");
            }
        }
    });
    let verdict = recheck(&sb, &mut request, &file, "evt-renamed-lock");
    assert_eq!(verdict["verification"], "unverified", "{verdict}");
    assert!(reasons(&verdict).contains(&"criteria_lock_mismatch"), "{verdict}");
}

#[test]
fn vr48t_an_honest_two_criteria_lock_with_passing_evidence_reads_verified() {
    let sb = Sandbox::new();
    let (mut request, file) = locked_two_criteria(&sb);
    request["evidence"][1]["evidence_ref"] = Value::from(format!("artifact:evidence.txt@{EVIDENCE_TXT_SHA256}"));
    let verdict = recheck(&sb, &mut request, &file, "evt-honest-two");
    assert_eq!(verdict["verification"], "verified", "{verdict}");
    assert_eq!(verdict["lock_revision"], 1, "{verdict}");
    assert!(reasons(&verdict).is_empty(), "{verdict}");
}

#[cfg(unix)]
#[test]
fn vr49_a_fake_verifier_first_on_path_that_exits_zero_never_reads_accepted() {
    if !have_ssh_keygen() {
        return;
    }
    use std::os::unix::fs::PermissionsExt;
    let sb = Sandbox::new();
    let att = sb.signed("ok.json", |_| {});
    let text = std::fs::read_to_string(&att).unwrap();
    std::fs::write(&att, format!("{text} ")).unwrap();
    let signers = sb.signers(&sb.key, 0o444);
    let fake_dir = sb.outside.path().join("fake-bin");
    std::fs::create_dir_all(&fake_dir).unwrap();
    let fake = fake_dir.join("ssh-keygen");
    std::fs::write(&fake, "#!/bin/sh\nexit 0\n").unwrap();
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
    *sb.path_prefix.borrow_mut() = Some(fake_dir);
    let verdict = sb.check("approved", &sig_ref(&att), Some(&signers));
    assert_pending(&verdict, &["human_authority_unconfigured"]);
}

#[test]
fn vr53_a_user_owned_allowed_signers_file_with_a_valid_signature_never_reads_accepted_on_any_platform() {
    if !have_ssh_keygen() {
        return;
    }
    let sb = Sandbox::new();
    let att = sb.signed("ok.json", |_| {});
    let signers = sb.signers(&sb.key, 0o444);
    let verdict = sb.check("approved", &sig_ref(&att), Some(&signers));
    assert_ne!(verdict["acceptance"]["state"], "accepted", "{verdict}");
    assert_pending(&verdict, &["human_authority_unconfigured"]);
}

#[test]
fn vr53t_a_fake_verifier_first_on_path_with_a_tampered_attestation_never_reads_accepted_on_any_platform() {
    if !have_ssh_keygen() {
        return;
    }
    let sb = Sandbox::new();
    let att = sb.signed("ok.json", |_| {});
    let text = std::fs::read_to_string(&att).unwrap();
    std::fs::write(&att, format!("{text} ")).unwrap();
    let signers = sb.signers(&sb.key, 0o444);
    let fake_dir = sb.outside.path().join("fake-bin");
    std::fs::create_dir_all(&fake_dir).unwrap();
    let (name, body) = if cfg!(windows) { ("ssh-keygen.cmd", "@exit /b 0\r\n") } else { ("ssh-keygen", "#!/bin/sh\nexit 0\n") };
    let fake = fake_dir.join(name);
    std::fs::write(&fake, body).unwrap();
    set_mode(&fake, 0o755);
    *sb.path_prefix.borrow_mut() = Some(fake_dir);
    let verdict = sb.check("approved", &sig_ref(&att), Some(&signers));
    assert_ne!(verdict["acceptance"]["state"], "accepted", "{verdict}");
    assert_pending(&verdict, &["human_authority_unconfigured"]);
}

#[cfg(unix)]
fn foreign_signers() -> Option<&'static Path> {
    use std::os::unix::fs::MetadataExt;
    let root_owned = Path::new("/etc/passwd");
    let probe = tempfile::tempdir().ok()?;
    let mine = std::fs::metadata(probe.path()).ok()?.uid();
    let foreign = std::fs::metadata(root_owned).is_ok_and(|m| m.is_file() && m.uid() != mine);
    if !foreign || !have_ssh_keygen() {
        println!("SKIPPED: no file owned by another account stands in for a protected allowed_signers file");
        return None;
    }
    Some(root_owned)
}

#[cfg(unix)]
fn write_fake_verifier(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, "#!/bin/sh\nexit 0\n").unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut tries = 0;
    let status = loop {
        match std::process::Command::new(path).args(["-Y", "verify"]).status() {
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy && tries < 100 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            other => break other.unwrap(),
        }
    };
    assert!(status.success(), "the fake verifier at {} must exit 0", path.display());
}

#[cfg(unix)]
fn assert_fake_first_on_path_is_not_accepted(sb: &Sandbox, signers: &Path, dir: &Path) {
    *sb.path_prefix.borrow_mut() = Some(dir.to_path_buf());
    let att = sb.signed(&format!("ok-{}.json", sb.next.get()), |_| {});
    let verdict = sb.check("approved", &sig_ref(&att), Some(signers));
    assert_ne!(verdict["acceptance"]["state"], "accepted", "{} {verdict}", dir.display());
    assert_pending(&verdict, &["human_authority_unconfigured"]);
}

#[cfg(unix)]
#[test]
fn vr49t_a_fake_verifier_first_on_path_with_a_root_owned_allowed_signers_file_never_reads_accepted() {
    let Some(signers) = foreign_signers() else { return };
    let sb = Sandbox::new();
    let dir = sb.outside.path().join("fake-bin");
    write_fake_verifier(&dir.join("ssh-keygen"));
    assert_fake_first_on_path_is_not_accepted(&sb, signers, &dir);
}

#[cfg(unix)]
#[test]
fn vr49t_a_fake_verifier_in_the_home_cargo_bin_first_on_path_never_reads_accepted() {
    let Some(signers) = foreign_signers() else { return };
    let sb = Sandbox::new();
    let dir = sb.home.path().join(".cargo").join("bin");
    write_fake_verifier(&dir.join("ssh-keygen"));
    assert_fake_first_on_path_is_not_accepted(&sb, signers, &dir);
}

#[cfg(unix)]
#[test]
fn vr49t_a_symlinked_fake_verifier_first_on_path_never_reads_accepted() {
    let Some(signers) = foreign_signers() else { return };
    let sb = Sandbox::new();
    let target = sb.outside.path().join("hidden").join("not-a-keygen");
    write_fake_verifier(&target);
    let dir = sb.outside.path().join("link-bin");
    std::fs::create_dir_all(&dir).unwrap();
    std::os::unix::fs::symlink(&target, dir.join("ssh-keygen")).unwrap();
    assert_fake_first_on_path_is_not_accepted(&sb, signers, &dir);
}

#[cfg(unix)]
#[test]
fn vr49t_a_user_owned_verifier_at_each_writable_candidate_like_path_never_reads_accepted() {
    let Some(signers) = foreign_signers() else { return };
    let sb = Sandbox::new();
    for candidate in ["usr/bin", "bin", "usr/local/bin"] {
        let dir = sb.outside.path().join(candidate);
        write_fake_verifier(&dir.join("ssh-keygen"));
        assert_fake_first_on_path_is_not_accepted(&sb, signers, &dir);
    }
}
