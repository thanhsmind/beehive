mod acceptance;
mod decide;
mod evidence;
pub mod fields;
mod plan;
pub(crate) mod policy;
mod report;
mod request;
mod review;
mod runner;
mod store;

pub(crate) use acceptance::{standing, Standing};

use self::decide::{CritResult, Outcome, Verification};
use self::fields as f;
use self::policy::{Mode, Refusal};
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
    Check { request: String, json: bool },
    Lock { request: String, json: bool },
    Show { request_id: String, task_id: Option<String>, json: bool },
    Planned { step: Step, json: bool },
    Revoke { request_id: String, revision: String, reason: String, by: String, json: bool },
    Report { request_id: String, json: bool },
}

#[derive(Debug, PartialEq, Eq)]
enum Step {
    PlanLock { file: String, reason: Option<String>, approved_by: Option<String> },
    Submit { request_id: String, revision: String, worker: String },
    Run { request_id: String, revision: Option<String> },
    Decide { request_id: String, event_id: Option<String> },
}

impl Step {
    fn label(&self) -> &'static str {
        match self {
            Step::PlanLock { .. } => "verdict plan lock",
            Step::Submit { .. } => "verdict submit",
            Step::Run { .. } => "verdict run",
            Step::Decide { .. } => "verdict decide",
        }
    }
}

fn parse_step(verb: &str, rest: &[&str]) -> Option<Cmd> {
    let known: &[&str] = match verb {
        "lock" => &["file", "reason", "approved-by"],
        "submit" => &["request-id", "revision", "worker"],
        "decide" => &["request-id", "event-id"],
        "revoke" => &["request-id", "revision", "reason", "by"],
        "report" => &["request-id"],
        _ => &["request-id", "revision"],
    };
    let mut json = false;
    let mut flags: std::collections::BTreeMap<&str, String> = Default::default();
    let mut words = rest.iter();
    while let Some(word) = words.next() {
        match word.strip_prefix("--")? {
            "json" => json = true,
            name if known.contains(&name) => {
                flags.insert(name, words.next()?.to_string());
            }
            _ => return None,
        }
    }
    let mut take = |name: &str| flags.remove(name).filter(|v| !v.trim().is_empty());
    if verb == "report" {
        return Some(Cmd::Report { request_id: take("request-id")?, json });
    }
    if verb == "revoke" {
        return Some(Cmd::Revoke { request_id: take("request-id")?, revision: take("revision")?, reason: take("reason")?, by: take("by")?, json });
    }
    let step = match verb {
        "decide" => Step::Decide { request_id: take("request-id")?, event_id: take("event-id") },
        "lock" => Step::PlanLock { file: take("file")?, reason: take("reason"), approved_by: take("approved-by") },
        "submit" => Step::Submit { request_id: take("request-id")?, revision: take("revision")?, worker: take("worker")? },
        _ => Step::Run { request_id: take("request-id")?, revision: take("revision") },
    };
    Some(Cmd::Planned { step, json })
}

fn parse(args: &[OsString]) -> Option<Cmd> {
    let words: Vec<&str> = args.iter().map(|a| a.to_str()).collect::<Option<_>>()?;
    let (verb, rest) = match words.as_slice() {
        ["verdict", "plan", "lock", rest @ ..] => return parse_step("lock", rest),
        ["verdict", "submit", rest @ ..] => return parse_step("submit", rest),
        ["verdict", "run", rest @ ..] => return parse_step("run", rest),
        ["verdict", "decide", rest @ ..] => return parse_step("decide", rest),
        ["verdict", "revoke", rest @ ..] => return parse_step("revoke", rest),
        ["verdict", "report", rest @ ..] => return parse_step("report", rest),
        ["verdict", "check", rest @ ..] => ("check", rest),
        ["verdict", "criteria", "lock", rest @ ..] => ("lock", rest),
        ["verdict", "show", rest @ ..] => ("show", rest),
        _ => return None,
    };
    let (mut json, mut request, mut request_id, mut task_id) = (false, None, None, None);
    let mut i = 0;
    while i < rest.len() {
        match rest[i].strip_prefix("--")? {
            "json" => json = true,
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
        "check" => Cmd::Check { request: request?, json },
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
    req: &'a Request,
    results: Vec<CritResult>,
    gate: Vec<&'static str>,
    lock_revision: Option<u64>,
    late: bool,
    acceptance: decide::Acceptance,
}

fn revision_json(req: &Request) -> Value {
    let seen: Vec<String> = req.evidence.iter().filter_map(|e| e.evidence_ref.as_deref().and_then(evidence::evidence_sha)).collect();
    let expected = req.expected_revision.as_deref();
    let matches = expected.is_some() && seen.iter().all(|s| expected.is_some_and(|e| request::same_sha(s, e)));
    let kind = if expected.is_some() { "git" } else { "none" };
    json!({(f::KIND): kind, (f::SHA): seen.first().map(String::as_str).or(expected), (f::MATCHES_EXPECTED): matches})
}

fn verdict_json(d: &Decided) -> Value {
    let mut verification = decide::verification(&d.results, &d.gate);
    let mut gate = d.gate.clone();
    if d.late {
        verification = Verification::Unverified;
        gate.push(f::R_STALE_RESULT);
    }
    let reasons = decide::reasons(&d.results, &gate, verification);
    let scope = request::Scope { goal_id: d.req.goal_id.clone(), task_id: d.req.task_id.clone(), revision: d.req.expected_revision.clone() };
    let acceptance = d.acceptance;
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
        (f::BEE_VERSION): crate::version::BEE_VERSION,
    })
}

fn decide_request(root: &Path, req: &Request) -> Value {
    let lock = store::latest_lock(root, &req.request_id);
    let gate = lock.as_ref().map(|l| store::gate_reasons(l, req)).unwrap_or_default();
    let criteria = match &lock {
        Some(l) => l.criteria.clone(),
        None => req.criteria.clone(),
    };
    let ctx = evidence::Ctx { root, expected: req.expected_revision.as_deref() };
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
    let scope = request::Scope { goal_id: req.goal_id.clone(), task_id: req.task_id.clone(), revision: req.expected_revision.clone() };
    let acceptance = decide::acceptance(req.profile, req.approval.as_ref(), &req.request_id, &scope);
    verdict_json(&Decided { req, results, gate, lock_revision: lock.map(|l| l.revision), late, acceptance })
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
        (f::ACCEPTANCE): json!({(f::STATE): decide::Acceptance::NotRequired.as_str(), (f::BY): Value::Null, (f::AT): Value::Null}),
        (f::CRITERIA): Vec::<Value>::new(),
        (f::REMAINING): Vec::<Value>::new(),
        (f::REASONS): [f::R_UNKNOWN_SCHEMA],
        (f::REPORT): json!({"done": "nothing was checked", "proof": "", "left": "", "where": format!("request schema `{schema}` is not supported")}),
        (f::DUPLICATE): false,
        (f::STALE): false,
        (f::GENERATED_AT): now(),
        (f::BEE_VERSION): crate::version::BEE_VERSION,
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

fn run_check(cwd: &Path, root: &Path, request: &str, json: bool) -> (ExitCode, bool) {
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
    match acceptance::check(cwd, root, &req) {
        Ok(Some(verdict)) => {
            emit(&verdict, json, || summary(&verdict));
            return (ExitCode::SUCCESS, true);
        }
        Ok(None) => {}
        Err(refusal) => return (refuse(&refusal, json), false),
    }
    if let Some(mut stored) = store::find_duplicate(root, &req.request_id, &req.event_id) {
        stored[f::DUPLICATE] = Value::Bool(true);
        emit(&stored, json, || summary(&stored));
        return (ExitCode::SUCCESS, true);
    }
    let verdict = decide_request(root, &req);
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
    if let Err(refusal) = acceptance::refuse_criteria_lock(cwd, root, &req.request_id) {
        return (refuse(&refusal, json), false);
    }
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

fn refuse(refusal: &Refusal, json: bool) -> ExitCode {
    if json {
        let mut out = json!({(f::ERROR): refusal.message, (f::KIND): refusal.kind});
        if !refusal.problems.is_empty() {
            out["problems"] = json!(refusal.problems);
        }
        println!("{}", jsjson::stringify_pretty(&out));
    } else {
        eprintln!("bee verdict: {}", refusal.message);
    }
    ExitCode::from(EXIT_USAGE)
}

fn step_output(cwd: &Path, root: &Path, work: &Path, step: &Step) -> Result<(Value, String), Refusal> {
    match step {
        Step::PlanLock { file, reason, approved_by } => {
            let path = cwd.join(file);
            let raw = std::fs::read_to_string(&path).map_err(|e| Refusal::new("unreadable_file", format!("cannot read --file {}: {e}", path.display())))?;
            let approval = reason.clone().zip(approved_by.clone()).map(|(reason, approved_by)| plan::Approval { reason, approved_by });
            let done = plan::lock(root, work, &raw, approval)?;
            let text = format!("plan locked for {} at criteria revision {}{}", done.request_id, done.revision, if done.unchanged { " (unchanged)" } else { "" });
            let out = json!({(f::SCHEMA): plan::PLAN_SCHEMA, (f::REQUEST_ID): done.request_id, "criteria_revision": done.revision, "plan_sha256": done.plan_sha256, (f::UNCHANGED): done.unchanged});
            Ok((out, text))
        }
        Step::Submit { request_id, revision, worker } => {
            let done = runner::submit(root, work, request_id, revision, worker)?;
            let text = format!("{request_id}: candidate is {}{}; this proves nothing until bee verdict run", done.revision.as_str(), if done.unchanged { " (unchanged)" } else { "" });
            let out = json!({(f::REQUEST_ID): request_id, (f::REVISION): done.revision.as_str(), (f::SEQ): done.seq, (f::UNCHANGED): done.unchanged, (f::VERIFICATION): Verification::Unverified.as_str()});
            Ok((out, text))
        }
        Step::Run { request_id, revision } => {
            let record = runner::run(root, work, request_id, revision.as_deref())?;
            let outcomes: Vec<String> = record["cases"].as_array().into_iter().flatten().map(|c| format!("{} {}", c["case"].as_str().unwrap_or("?"), c[f::OUTCOME].as_str().unwrap_or("?"))).collect();
            let text = format!("{} recorded for {request_id}: {}", record["run_id"].as_str().unwrap_or("?"), outcomes.join(", "));
            Ok((record, text))
        }
        Step::Decide { request_id, event_id } => {
            let verdict = acceptance::decide(root, request_id, event_id.as_deref())?;
            let text = summary(&verdict);
            Ok((verdict, text))
        }
    }
}

fn run_planned_show(main: &Path, root: &Path, request_id: &str, task_id: Option<&str>, json: bool) -> (ExitCode, bool) {
    match acceptance::show(main, request_id, task_id) {
        Ok(Some(v)) => {
            emit(&v, json, || summary(&v));
            (ExitCode::SUCCESS, true)
        }
        Ok(None) => run_show(root, request_id, task_id, json),
        Err(refusal) => (refuse(&refusal, json), false),
    }
}

fn run_revoke(root: &Path, work: &Path, request_id: &str, revision: &str, reason: &str, by: &str, json: bool) -> (ExitCode, bool) {
    match acceptance::revoke(root, work, request_id, revision, reason, by) {
        Ok(out) => {
            emit(&out, json, || format!("{request_id}: the verdict of build {} is withdrawn", out[f::REVISION].as_str().unwrap_or("?")));
            (ExitCode::SUCCESS, true)
        }
        Err(refusal) => (refuse(&refusal, json), false),
    }
}

fn run_report(root: &Path, request_id: &str, json: bool) -> (ExitCode, bool) {
    match report::render(root, request_id) {
        Ok(text) => {
            let out = json!({(f::REQUEST_ID): request_id, (f::REPORT): text});
            emit(&out, json, || text);
            (ExitCode::SUCCESS, true)
        }
        Err(refusal) => (refuse(&refusal, json), false),
    }
}

fn run_step(cwd: &Path, root: &Path, work: &Path, step: &Step, json: bool) -> (ExitCode, bool) {
    match step_output(cwd, root, work, step) {
        Ok((out, text)) => {
            emit(&out, json, || text);
            (ExitCode::SUCCESS, true)
        }
        Err(refusal) => (refuse(&refusal, json), false),
    }
}

fn acceptance_on(root: &Path) -> Result<(), Refusal> {
    let mode = policy::mode_from_config(&crate::state::read_config_value(root)).map_err(|why| Refusal::new("invalid_config", why))?;
    match mode {
        Mode::Off => Err(Refusal::new("acceptance_off", "config acceptance.mode is off; set it to observe or enforce")),
        Mode::Observe | Mode::Enforce => Ok(()),
    }
}

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    let cmd = parse(args)?;
    let json = match &cmd {
        Cmd::Check { json, .. } | Cmd::Lock { json, .. } | Cmd::Show { json, .. } | Cmd::Planned { json, .. } | Cmd::Revoke { json, .. } | Cmd::Report { json, .. } => *json,
    };
    let Ok(cwd) = std::env::current_dir() else {
        return Some(fail("no current directory", json));
    };
    let RootsWt::Go(roots) = resolve_store_root_worktree(&cwd) else {
        return Some(fail("no bee store here: run it inside a project with a .bee directory", json));
    };
    let root = roots.root.clone();
    if let Cmd::Planned { .. } = cmd
        && let Err(refusal) = acceptance_on(&roots.main_root())
    {
        return Some(refuse(&refusal, json));
    }
    let (label, (code, ok)) = match &cmd {
        Cmd::Check { request, json } => ("verdict check", run_check(&cwd, &root, request, *json)),
        Cmd::Lock { request, json } => ("verdict criteria lock", run_lock(&cwd, &root, request, *json)),
        Cmd::Show { request_id, task_id, json } => ("verdict show", run_planned_show(&roots.main_root(), &root, request_id, task_id.as_deref(), *json)),
        Cmd::Revoke { request_id, revision, reason, by, json } => ("verdict revoke", run_revoke(&roots.main_root(), &roots.work_root, request_id, revision, reason, by, *json)),
        Cmd::Report { request_id, json } => ("verdict report", run_report(&roots.main_root(), request_id, *json)),
        Cmd::Planned { step, json } => (step.label(), run_step(&cwd, &roots.main_root(), &roots.work_root, step, *json)),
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
        assert_eq!(parse(&os(&["verdict", "check", "--request", "f.json", "--json"])), Some(Cmd::Check { request: "f.json".into(), json: true }));
        assert_eq!(parse(&os(&["verdict", "criteria", "lock", "--request", "f.json"])), Some(Cmd::Lock { request: "f.json".into(), json: false }));
        assert_eq!(
            parse(&os(&["verdict", "show", "--request-id", "r", "--task-id", "t", "--json"])),
            Some(Cmd::Show { request_id: "r".into(), task_id: Some("t".into()), json: true })
        );
        assert!(parse(&os(&["verdict", "check"])).is_none());
        assert!(parse(&os(&["verdict", "check", "--request-id", "r"])).is_none());
        assert!(parse(&os(&["verdict", "show", "--request", "f"])).is_none());
        assert!(parse(&os(&["verdict", "bogus"])).is_none());
        assert!(parse(&os(&["ci", "check"])).is_none());
    }

    #[test]
    fn verdict_check_an_audit_artifact_pass_is_verified_with_no_acceptance_needed() {
        let dir = store();
        let v = decide_request(dir.path(), &parsed(&request_text("e1", "2026-12-18T10:00:00Z", "reviewer")));
        assert_eq!(v[f::VERIFICATION], "verified");
        assert_eq!(v[f::ACCEPTANCE][f::STATE], "not_required");
        assert_eq!(v[f::CRITERIA][0][f::OUTCOME], "pass");
        assert_eq!(v[f::REASONS], json!([]));
        assert_eq!(v[f::SCHEMA], f::VERDICT_SCHEMA);
    }

    #[test]
    fn verdict_check_a_self_reported_executor_is_unverified_even_with_a_matching_artifact() {
        let dir = store();
        let v = decide_request(dir.path(), &parsed(&request_text("e1", "2026-12-18T10:00:00Z", "self-reported")));
        assert_eq!(v[f::VERIFICATION], "unverified");
        assert_eq!(v[f::REASONS], json!([f::R_SELF_REPORTED]));
    }

    #[test]
    fn verdict_check_duplicate_event_returns_the_stored_verdict_and_writes_nothing() {
        let dir = store();
        let file = dir.path().join("req.json");
        std::fs::write(&file, request_text("e1", "2026-12-18T10:00:00Z", "reviewer")).unwrap();
        let path = file.to_str().unwrap();
        assert_eq!(run_check(dir.path(), dir.path(), path, true).0, ExitCode::SUCCESS);
        assert_eq!(rows(dir.path()), 1);
        assert_eq!(run_check(dir.path(), dir.path(), path, true).0, ExitCode::SUCCESS);
        assert_eq!(rows(dir.path()), 1);
        let stored = store::find_duplicate(dir.path(), "r", "e1").unwrap();
        assert_eq!(stored[f::DUPLICATE], false);
    }

    #[test]
    fn verdict_check_a_late_result_is_stored_stale_and_never_replaces_the_newer_verdict() {
        let dir = store();
        let newer = parsed(&request_text("e2", "2026-12-18T11:00:00Z", "reviewer"));
        let v2 = decide_request(dir.path(), &newer);
        store::append_verdict(dir.path(), &newer, false, &v2).unwrap();
        let older = parsed(&request_text("e1", "2026-12-18T09:00:00Z", "reviewer"));
        let v1 = decide_request(dir.path(), &older);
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
        let v = decide_request(dir.path(), &parsed(&lowered));
        assert_eq!(v[f::VERIFICATION], "unverified");
        assert_eq!(v[f::REASONS], json!([f::R_CRITERIA_CHANGED]));
        assert_eq!(v[f::LOCK_REVISION], 1);
        let swapped = request_text("e3", "2026-12-18T10:06:00Z", "reviewer").replace(r#""task_id":"t""#, r#""task_id":"other""#);
        let v = decide_request(dir.path(), &parsed(&swapped));
        assert_eq!(v[f::REASONS], json!([f::R_IDENTITY_MISMATCH]));
    }

    #[test]
    fn verdict_check_an_optional_criterion_without_evidence_does_not_block_verified() {
        let dir = store();
        let text = request_text("e1", "2026-12-18T10:00:00Z", "reviewer").replace(
            r#""evidence_kind":"artifact"}]"#,
            r#""evidence_kind":"artifact"},{"criterion_id":"opt","required":false}]"#,
        );
        let v = decide_request(dir.path(), &parsed(&text));
        assert_eq!(v[f::VERIFICATION], "verified");
        assert_eq!(v[f::CRITERIA][1][f::OUTCOME], "not_applicable");
    }

    #[test]
    fn verdict_check_unknown_schema_prints_unverified_and_stores_nothing() {
        let dir = store();
        let file = dir.path().join("req.json");
        std::fs::write(&file, r#"{"schema":"bee-verify-request/9","request_id":"r","event_id":"e"}"#).unwrap();
        let (code, ok) = run_check(dir.path(), dir.path(), file.to_str().unwrap(), true);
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
        let v = decide_request(dir.path(), &req);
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
        decide_request(dir.path(), &parsed(&text));
        let rerun = text.replace("artifact:a.md@", &format!("rerun:touch {} #", shown));
        decide_request(dir.path(), &parsed(&rerun));
        assert!(!marker.exists());
    }
}
