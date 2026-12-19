mod authority;
mod decide;
mod evidence;
pub mod fields;
mod request;
mod review;
mod store;
mod uat_ref;

use self::decide::{CritResult, Outcome, Verification};
use self::fields as f;
use self::request::{Parsed, Request};
use crate::jsjson;
use crate::roots::{resolve_store_root_worktree, RootsWt};
use crate::verbs::record_timing;
use serde_json::{json, Value};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

pub const EXIT_USAGE: u8 = 2;
pub const EXIT_NOT_FOUND: u8 = 1;

#[derive(Debug, PartialEq, Eq)]
enum Cmd {
    Check { request: String, json: bool, ci_runs_fixture: bool },
    Lock { request: String, json: bool },
    Show { request_id: String, task_id: Option<String>, json: bool },
}

fn parse(args: &[OsString]) -> Option<Cmd> {
    let words: Vec<&str> = args.iter().map(|a| a.to_str()).collect::<Option<_>>()?;
    let (verb, rest) = match words.as_slice() {
        ["verdict", "check", rest @ ..] => ("check", rest),
        ["verdict", "criteria", "lock", rest @ ..] => ("lock", rest),
        ["verdict", "show", rest @ ..] => ("show", rest),
        _ => return None,
    };
    let (mut json, mut request, mut request_id, mut task_id, mut ci_runs_fixture) = (false, None, None, None, false);
    let mut i = 0;
    while i < rest.len() {
        match rest[i].strip_prefix("--")? {
            "json" => json = true,
            "ci-runs-fixture" if verb == "check" => ci_runs_fixture = true,
            "request" if verb != "show" => {
                i += 1;
                request = Some(rest.get(i)?.to_string());
            }
            "request-id" if verb == "show" => {
                i += 1;
                request_id = Some(rest.get(i)?.to_string());
            }
            "task-id" if verb == "show" => {
                i += 1;
                task_id = Some(rest.get(i)?.to_string());
            }
            _ => return None,
        }
        i += 1;
    }
    Some(match verb {
        "check" => Cmd::Check { request: request?, json, ci_runs_fixture },
        "lock" => Cmd::Lock { request: request?, json },
        _ => Cmd::Show { request_id: request_id?, task_id, json },
    })
}

fn opt(v: &Option<String>) -> Value {
    v.as_ref().map_or(Value::Null, |s| Value::String(s.clone()))
}

fn now() -> String {
    chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

fn criterion_json(r: &CritResult) -> Value {
    let tests = r.tests.as_ref().map_or(Value::Null, |t| json!({(f::RAN): t.ran, (f::PASSED): t.passed, (f::FAILED): t.failed, (f::SKIPPED): t.skipped, (f::EXIT_CODE): t.exit_code}));
    json!({
        (f::CRITERION_ID): r.id,
        (f::REQUIRED): r.required,
        (f::OUTCOME): r.outcome.as_str(),
        (f::EVIDENCE_REF): r.evidence_ref,
        (f::EXECUTOR): r.executor,
        (f::OBSERVED_AT): r.observed_at,
        (f::TESTS): tests,
        (f::REASON): r.reason,
    })
}

struct Decided<'a> {
    root: &'a Path,
    req: &'a Request,
    results: Vec<CritResult>,
    gate: Vec<&'static str>,
    lock_revision: Option<u64>,
    late: bool,
}

fn revision_json(req: &Request) -> Value {
    let seen: Vec<String> = req.evidence.iter().filter_map(|e| e.evidence_ref.as_deref().and_then(evidence::evidence_sha)).collect();
    let expected = req.expected_revision.as_deref();
    let matches = expected.is_some() && seen.iter().all(|s| expected.is_some_and(|e| request::same_sha(s, e)));
    let kind = if expected.is_some() { "git" } else { "none" };
    json!({(f::KIND): kind, (f::SHA): seen.first().map(String::as_str).or(expected), (f::MATCHES_EXPECTED): matches})
}

fn work_root(store_root: &Path) -> PathBuf {
    std::env::current_dir()
        .ok()
        .and_then(|cwd| match resolve_store_root_worktree(&cwd) {
            RootsWt::Go(roots) => Some(roots.work_root),
            _ => None,
        })
        .unwrap_or_else(|| store_root.to_path_buf())
}

fn attested_or_store(d: &Decided, scope: &request::Scope, reference: &str) -> decide::Trust {
    if reference.starts_with(f::REF_UAT_SIG) {
        let Some(approval) = d.req.approval.as_ref() else { return decide::Trust::Unverified };
        let project_root = work_root(d.root);
        let places = authority::Places { project_root: &project_root, store_root: d.root };
        let claim = authority::Claim { project: &d.req.project, request_id: &d.req.request_id, scope, decision: approval.decision };
        authority::trust(&places, &claim, reference)
    } else {
        uat_ref::trust(d.root, reference)
    }
}

fn verdict_json(d: &Decided) -> Value {
    let mut verification = decide::verification(&d.results, &d.gate);
    let mut gate = d.gate.clone();
    if d.late {
        verification = Verification::Unverified;
        gate.push(f::R_STALE_RESULT);
    }
    let fixture = d.results.iter().any(|r| r.executor == f::EXEC_FIXTURE);
    if fixture {
        if verification == Verification::Verified {
            verification = Verification::Unverified;
        }
        gate.push(f::R_FIXTURE_EVIDENCE);
    }
    let scope = request::Scope { goal_id: d.req.goal_id.clone(), task_id: d.req.task_id.clone(), revision: d.req.expected_revision.clone() };
    let (acceptance, acceptance_reasons) =
        decide::acceptance(d.req.profile, d.req.approval.as_ref(), &d.req.request_id, &scope, |r| attested_or_store(d, &scope, r));
    gate.extend(acceptance_reasons);
    let reasons = decide::reasons(&d.results, &gate, verification);
    let remaining: Vec<&str> = d.results.iter().filter(|r| r.required && r.outcome != Outcome::Pass).map(|r| r.id.as_str()).collect();
    let required = d.results.iter().filter(|r| r.required).count();
    let proof: Vec<&str> = d.results.iter().filter_map(|r| r.evidence_ref.as_deref()).collect();
    let approved_by = d.req.approval.as_ref().filter(|_| matches!(acceptance, decide::Acceptance::Accepted | decide::Acceptance::Declined));
    json!({
        (f::SCHEMA): f::VERDICT_SCHEMA,
        (f::REQUEST_ID): d.req.request_id,
        (f::EVENT_ID): d.req.event_id,
        (f::PROJECT): d.req.project,
        (f::GOAL_ID): opt(&d.req.goal_id),
        (f::TASK_ID): opt(&d.req.task_id),
        (f::PROFILE): d.req.profile.as_str(),
        (f::EXPECTED_REVISION): opt(&d.req.expected_revision),
        (f::REVISION): revision_json(d.req),
        (f::LOCK_REVISION): d.lock_revision,
        (f::RUN_STATE): decide::run_state(&d.results).as_str(),
        (f::VERIFICATION): verification.as_str(),
        (f::EVIDENCE_MODE): if fixture { f::MODE_FIXTURE } else { f::MODE_LIVE },
        (f::ACCEPTANCE): json!({
            (f::STATE): acceptance.as_str(),
            (f::BY): approved_by.map(|a| a.actor.clone()),
            (f::AT): approved_by.and_then(|a| a.at.clone()),
            (f::SCOPE): json!({(f::GOAL_ID): opt(&scope.goal_id), (f::TASK_ID): opt(&scope.task_id), (f::REVISION): opt(&scope.revision)}),
            (f::CONFIRMATION_REF): approved_by.map_or(Value::Null, |a| opt(&a.confirmation_ref)),
        }),
        (f::CRITERIA): d.results.iter().map(criterion_json).collect::<Vec<_>>(),
        (f::REMAINING): remaining,
        (f::REASONS): reasons,
        (f::REPORT): json!({
            "done": format!("{} of {required} required criteria pass", required - remaining.len()),
            "proof": proof.join(" "),
            "left": remaining.join(" "),
            "where": format!(".bee/{}", f::VERDICT_FILE),
        }),
        (f::DUPLICATE): false,
        (f::STALE): d.late,
        (f::GENERATED_AT): now(),
        (f::BEE_VERSION): env!("CARGO_PKG_VERSION"),
    })
}

fn decide_request(root: &Path, req: &Request, ci_fixture: bool) -> Value {
    let lock = store::latest_lock(root, &req.request_id);
    let gate = lock.as_ref().map(|l| store::gate_reasons(l, req)).unwrap_or_default();
    let criteria = match &lock {
        Some(l) => store::effective_criteria(l, req),
        None => req.criteria.clone(),
    };
    let ctx = evidence::Ctx { root, expected: req.expected_revision.as_deref(), ci_fixture };
    let reviews = review::ReviewStore::read(root);
    let request_p1 = reviews.cell_has_open_p1(req.task_id.as_deref());
    let results: Vec<CritResult> = criteria
        .iter()
        .map(|c| {
            if let Some(reason) = gate.first() {
                return CritResult::blank(c, Outcome::Stale, Some(reason));
            }
            let ev = req.evidence.iter().find(|e| e.criterion_id == c.id);
            let mut r = evidence::resolve(&ctx, c, ev);
            if request_p1 || reviews.ref_has_open_p1(ev.and_then(|e| e.evidence_ref.as_deref())) {
                r.outcome = Outcome::Fail;
                r.reason = Some(f::R_OPEN_P1);
                return r;
            }
            if ev.is_none() && !c.required {
                r.outcome = Outcome::NotApplicable;
                r.reason = None;
            }
            r
        })
        .collect();
    let late = store::is_late(root, req);
    let mut results = results;
    if gate.is_empty() {
        results.extend(req.ci.as_ref().and_then(|block| evidence::ci_block(&ctx, block)));
    }
    verdict_json(&Decided { root, req, results, gate, lock_revision: lock.map(|l| l.revision), late })
}

fn unknown_schema_verdict(schema: &str, request_id: &Option<String>, event_id: &Option<String>) -> Value {
    json!({
        (f::SCHEMA): f::VERDICT_SCHEMA,
        (f::REQUEST_ID): opt(request_id),
        (f::EVENT_ID): opt(event_id),
        (f::PROJECT): Value::Null,
        (f::GOAL_ID): Value::Null,
        (f::TASK_ID): Value::Null,
        (f::PROFILE): Value::Null,
        (f::EXPECTED_REVISION): Value::Null,
        (f::RUN_STATE): decide::RunState::Finished.as_str(),
        (f::VERIFICATION): Verification::Unverified.as_str(),
        (f::EVIDENCE_MODE): f::MODE_LIVE,
        (f::ACCEPTANCE): json!({(f::STATE): decide::Acceptance::NotRequired.as_str(), (f::BY): Value::Null, (f::AT): Value::Null}),
        (f::CRITERIA): Vec::<Value>::new(),
        (f::REMAINING): Vec::<Value>::new(),
        (f::REASONS): [f::R_UNKNOWN_SCHEMA],
        (f::REPORT): json!({"done": "nothing was checked", "proof": "", "left": "", "where": format!("request schema `{schema}` is not supported")}),
        (f::DUPLICATE): false,
        (f::STALE): false,
        (f::GENERATED_AT): now(),
        (f::BEE_VERSION): env!("CARGO_PKG_VERSION"),
    })
}

fn read_request(cwd: &Path, path: &str) -> Result<String, String> {
    let file: PathBuf = if Path::new(path).is_absolute() { PathBuf::from(path) } else { cwd.join(path) };
    std::fs::read_to_string(&file).map_err(|e| format!("cannot read --request {}: {e}", file.display()))
}

fn emit(value: &Value, json: bool, text: impl FnOnce() -> String) {
    if json {
        println!("{}", jsjson::stringify_pretty(value));
    } else {
        println!("{}", text());
    }
}

fn fail(msg: &str, json: bool) -> ExitCode {
    if json {
        println!("{}", jsjson::stringify_pretty(&json!({(f::SCHEMA): f::VERDICT_SCHEMA, (f::ERROR): msg})));
    } else {
        eprintln!("bee verdict: {msg}");
    }
    ExitCode::from(EXIT_USAGE)
}

fn summary(v: &Value) -> String {
    let reasons: Vec<&str> = v[f::REASONS].as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    let tail = if reasons.is_empty() { String::new() } else { format!(" ({})", reasons.join(", ")) };
    format!("verdict {}: {}{tail}", v[f::REQUEST_ID].as_str().unwrap_or("?"), v[f::VERIFICATION].as_str().unwrap_or("?"))
}

fn mark_duplicate(fresh: &mut Value, stored: &Value) {
    let differs = [f::VERIFICATION, f::ACCEPTANCE, f::REASONS].iter().any(|key| fresh[*key] != stored[*key]);
    fresh[f::DUPLICATE] = Value::Bool(true);
    if differs && let Some(reasons) = fresh[f::REASONS].as_array_mut() {
        reasons.push(Value::String(f::R_STORED_VERDICT_MISMATCH.to_string()));
    }
}

fn run_check(cwd: &Path, root: &Path, request: &str, json: bool, ci_fixture: bool) -> (ExitCode, bool) {
    let raw = match read_request(cwd, request) {
        Ok(r) => r,
        Err(why) => return (fail(&why, json), false),
    };
    let req = match request::parse(&raw) {
        Parsed::Request(r) => r,
        Parsed::UnknownSchema { schema, request_id, event_id } => {
            let v = unknown_schema_verdict(&schema, &request_id, &event_id);
            emit(&v, json, || summary(&v));
            return (ExitCode::from(EXIT_USAGE), true);
        }
        Parsed::Invalid(why) => return (fail(&why, json), false),
    };
    let stored = store::find_duplicate(root, &req.request_id, &req.event_id);
    let mut verdict = decide_request(root, &req, ci_fixture);
    if let Some(stored) = stored {
        mark_duplicate(&mut verdict, &stored);
        emit(&verdict, json, || summary(&verdict));
        return (ExitCode::SUCCESS, true);
    }
    let late = verdict[f::STALE].as_bool() == Some(true);
    if let Err(why) = store::append_verdict(root, &req, late, &verdict) {
        return (fail(&why, json), false);
    }
    emit(&verdict, json, || summary(&verdict));
    (ExitCode::SUCCESS, true)
}

fn run_lock(cwd: &Path, root: &Path, request: &str, json: bool) -> (ExitCode, bool) {
    let raw = match read_request(cwd, request) {
        Ok(r) => r,
        Err(why) => return (fail(&why, json), false),
    };
    let req = match request::parse(&raw) {
        Parsed::Request(r) => r,
        Parsed::UnknownSchema { schema, .. } => return (fail(&format!("{}: `{schema}` is not a supported request schema", f::R_UNKNOWN_SCHEMA), json), false),
        Parsed::Invalid(why) => return (fail(&why, json), false),
    };
    match store::lock_criteria(root, &req) {
        Ok((lock, unchanged)) => {
            let mut out = lock.to_json(&now());
            out[f::UNCHANGED] = Value::Bool(unchanged);
            emit(&out, json, || format!("criteria locked for {} at revision {}{}", lock.request_id, lock.revision, if unchanged { " (unchanged)" } else { "" }));
            (ExitCode::SUCCESS, true)
        }
        Err(why) => (fail(&why, json), false),
    }
}

fn run_show(root: &Path, request_id: &str, task_id: Option<&str>, json: bool) -> (ExitCode, bool) {
    match store::newest(root, request_id, task_id) {
        Some(v) => {
            emit(&v, json, || summary(&v));
            (ExitCode::SUCCESS, true)
        }
        None => {
            let msg = format!("no stored verdict for request {request_id}");
            if json {
                println!("{}", jsjson::stringify_pretty(&json!({(f::SCHEMA): f::VERDICT_SCHEMA, (f::ERROR): msg})));
            } else {
                eprintln!("bee verdict: {msg}");
            }
            (ExitCode::from(EXIT_NOT_FOUND), true)
        }
    }
}

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    let cmd = parse(args)?;
    let json = match &cmd {
        Cmd::Check { json, .. } | Cmd::Lock { json, .. } | Cmd::Show { json, .. } => *json,
    };
    let Ok(cwd) = std::env::current_dir() else {
        return Some(fail("no current directory", json));
    };
    let RootsWt::Go(roots) = resolve_store_root_worktree(&cwd) else {
        return Some(fail("no bee store here: run it inside a project with a .bee directory", json));
    };
    let root = roots.root.clone();
    let (label, (code, ok)) = match &cmd {
        Cmd::Check { request, json, ci_runs_fixture } => ("verdict check", run_check(&cwd, &root, request, *json, *ci_runs_fixture)),
        Cmd::Lock { request, json } => ("verdict criteria lock", run_lock(&cwd, &root, request, *json)),
        Cmd::Show { request_id, task_id, json } => ("verdict show", run_show(&root, request_id, task_id.as_deref(), *json)),
    };
    record_timing(&root, label, t0, ok);
    Some(code)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    fn os(parts: &[&str]) -> Vec<OsString> {
        parts.iter().map(OsString::from).collect()
    }

    fn store() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join(".bee")).unwrap();
        std::fs::write(dir.path().join("a.md"), "hello").unwrap();
        dir
    }

    fn request_text(event: &str, issued: &str, executor: &str) -> String {
        let digest = format!("{:x}", Sha256::digest(b"hello"));
        format!(
            r#"{{"schema":"bee-verify-request/1","request_id":"r","event_id":"{event}","project":"p","goal_id":"g","task_id":"t","profile":"audit","expected_revision":null,
            "criteria":[{{"criterion_id":"a","required":true,"evidence_kind":"artifact"}}],
            "evidence":[{{"criterion_id":"a","evidence_ref":"artifact:a.md@{digest}","executor":"{executor}"}}],"issued_at":"{issued}"}}"#
        )
    }

    fn parsed(text: &str) -> Request {
        match request::parse(text) {
            Parsed::Request(r) => *r,
            other => panic!("{other:?}"),
        }
    }

    fn rows(root: &Path) -> usize {
        store::read_rows(root, f::VERDICT_FILE).len()
    }

    #[test]
    fn verdict_cli_parse_accepts_the_three_verbs_and_declines_the_rest() {
        assert_eq!(parse(&os(&["verdict", "check", "--request", "f.json", "--json"])), Some(Cmd::Check { request: "f.json".into(), json: true, ci_runs_fixture: false }));
        assert_eq!(parse(&os(&["verdict", "criteria", "lock", "--request", "f.json"])), Some(Cmd::Lock { request: "f.json".into(), json: false }));
        assert_eq!(
            parse(&os(&["verdict", "show", "--request-id", "r", "--task-id", "t", "--json"])),
            Some(Cmd::Show { request_id: "r".into(), task_id: Some("t".into()), json: true })
        );
        assert!(parse(&os(&["verdict", "check"])).is_none());
        assert!(parse(&os(&["verdict", "check", "--request-id", "r"])).is_none());
        assert!(parse(&os(&["verdict", "show", "--request", "f"])).is_none());
        assert_eq!(
            parse(&os(&["verdict", "check", "--request", "f.json", "--ci-runs-fixture"])),
            Some(Cmd::Check { request: "f.json".into(), json: false, ci_runs_fixture: true })
        );
        assert!(parse(&os(&["verdict", "criteria", "lock", "--request", "f.json", "--ci-runs-fixture"])).is_none());
        assert!(parse(&os(&["verdict", "bogus"])).is_none());
        assert!(parse(&os(&["ci", "check"])).is_none());
    }

    #[test]
    fn verdict_check_an_audit_artifact_pass_is_verified_with_no_acceptance_needed() {
        let dir = store();
        let v = decide_request(dir.path(), &parsed(&request_text("e1", "2026-12-18T10:00:00Z", "reviewer")), false);
        assert_eq!(v[f::VERIFICATION], "verified");
        assert_eq!(v[f::ACCEPTANCE][f::STATE], "not_required");
        assert_eq!(v[f::CRITERIA][0][f::OUTCOME], "pass");
        assert_eq!(v[f::REASONS], json!([]));
        assert_eq!(v[f::SCHEMA], f::VERDICT_SCHEMA);
    }

    #[test]
    fn verdict_check_a_self_reported_executor_is_unverified_even_with_a_matching_artifact() {
        let dir = store();
        let v = decide_request(dir.path(), &parsed(&request_text("e1", "2026-12-18T10:00:00Z", "self-reported")), false);
        assert_eq!(v[f::VERIFICATION], "unverified");
        assert_eq!(v[f::REASONS], json!([f::R_SELF_REPORTED]));
    }

    #[test]
    fn verdict_check_duplicate_event_is_decided_again_flagged_duplicate_and_writes_nothing() {
        let dir = store();
        let file = dir.path().join("req.json");
        std::fs::write(&file, request_text("e1", "2026-12-18T10:00:00Z", "reviewer")).unwrap();
        let path = file.to_str().unwrap();
        assert_eq!(run_check(dir.path(), dir.path(), path, true, false).0, ExitCode::SUCCESS);
        assert_eq!(rows(dir.path()), 1);
        assert_eq!(run_check(dir.path(), dir.path(), path, true, false).0, ExitCode::SUCCESS);
        assert_eq!(rows(dir.path()), 1);
        let stored = store::find_duplicate(dir.path(), "r", "e1").unwrap();
        assert_eq!(stored[f::DUPLICATE], false);
    }

    #[test]
    fn verdict_check_a_late_result_is_stored_stale_and_never_replaces_the_newer_verdict() {
        let dir = store();
        let newer = parsed(&request_text("e2", "2026-12-18T11:00:00Z", "reviewer"));
        let v2 = decide_request(dir.path(), &newer, false);
        store::append_verdict(dir.path(), &newer, false, &v2).unwrap();
        let older = parsed(&request_text("e1", "2026-12-18T09:00:00Z", "reviewer"));
        let v1 = decide_request(dir.path(), &older, false);
        assert_eq!(v1[f::STALE], true);
        assert_eq!(v1[f::VERIFICATION], "unverified");
        assert!(v1[f::REASONS].as_array().unwrap().contains(&json!(f::R_STALE_RESULT)));
        store::append_verdict(dir.path(), &older, true, &v1).unwrap();
        let shown = store::newest(dir.path(), "r", None).unwrap();
        assert_eq!(shown[f::EVENT_ID], "e2");
        assert_eq!(shown[f::VERIFICATION], "verified");
    }

    #[test]
    fn verdict_check_the_locked_criteria_decide_when_the_request_lowers_them() {
        let dir = store();
        let locked = parsed(&request_text("e1", "2026-12-18T10:00:00Z", "reviewer"));
        store::lock_criteria(dir.path(), &locked).unwrap();
        let mut lowered = request_text("e2", "2026-12-18T10:05:00Z", "reviewer");
        lowered = lowered.replace(r#""required":true"#, r#""required":false"#);
        let v = decide_request(dir.path(), &parsed(&lowered), false);
        assert_eq!(v[f::VERIFICATION], "unverified");
        assert_eq!(v[f::REASONS], json!([f::R_CRITERIA_CHANGED]));
        assert_eq!(v[f::LOCK_REVISION], 1);
        let swapped = request_text("e3", "2026-12-18T10:06:00Z", "reviewer").replace(r#""task_id":"t""#, r#""task_id":"other""#);
        let v = decide_request(dir.path(), &parsed(&swapped), false);
        assert_eq!(v[f::REASONS], json!([f::R_IDENTITY_MISMATCH]));
    }

    #[test]
    fn verdict_check_an_optional_criterion_without_evidence_does_not_block_verified() {
        let dir = store();
        let text = request_text("e1", "2026-12-18T10:00:00Z", "reviewer").replace(
            r#""evidence_kind":"artifact"}]"#,
            r#""evidence_kind":"artifact"},{"criterion_id":"opt","required":false}]"#,
        );
        let v = decide_request(dir.path(), &parsed(&text), false);
        assert_eq!(v[f::VERIFICATION], "verified");
        assert_eq!(v[f::CRITERIA][1][f::OUTCOME], "not_applicable");
    }

    #[test]
    fn verdict_check_unknown_schema_prints_unverified_and_stores_nothing() {
        let dir = store();
        let file = dir.path().join("req.json");
        std::fs::write(&file, r#"{"schema":"bee-verify-request/9","request_id":"r","event_id":"e"}"#).unwrap();
        let (code, ok) = run_check(dir.path(), dir.path(), file.to_str().unwrap(), true, false);
        assert_eq!(code, ExitCode::from(EXIT_USAGE));
        assert!(ok);
        assert_eq!(rows(dir.path()), 0);
        let v = unknown_schema_verdict("bee-verify-request/9", &Some("r".into()), &None);
        assert_eq!(v[f::VERIFICATION], "unverified");
        assert_eq!(v[f::REASONS], json!([f::R_UNKNOWN_SCHEMA]));
    }

    #[test]
    fn verdict_show_returns_the_newest_stored_verdict_or_not_found() {
        let dir = store();
        assert_eq!(run_show(dir.path(), "r", None, true).0, ExitCode::from(EXIT_NOT_FOUND));
        let req = parsed(&request_text("e1", "2026-12-18T10:00:00Z", "reviewer"));
        let v = decide_request(dir.path(), &req, false);
        store::append_verdict(dir.path(), &req, false, &v).unwrap();
        assert_eq!(run_show(dir.path(), "r", Some("t"), true).0, ExitCode::SUCCESS);
        assert_eq!(run_show(dir.path(), "r", Some("x"), true).0, ExitCode::from(EXIT_NOT_FOUND));
    }

    #[test]
    fn verdict_check_no_request_field_is_executed() {
        let dir = store();
        let marker = dir.path().join("pwned");
        let shown = marker.display().to_string().replace('\\', "/");
        let text = request_text("e1", "2026-12-18T10:00:00Z", "reviewer").replace(
            r#""evidence_kind":"artifact"}"#,
            &format!(r#""evidence_kind":"artifact","command":"touch {}","verify":"touch {}","text":"touch {}"}}"#, shown, shown, shown),
        );
        let text = text.replace(r#""issued_at""#, &format!(r#""run":"touch {}","issued_at""#, shown));
        decide_request(dir.path(), &parsed(&text), false);
        let rerun = text.replace("artifact:a.md@", &format!("rerun:touch {} #", shown));
        decide_request(dir.path(), &parsed(&rerun), false);
        assert!(!marker.exists());
    }
}
