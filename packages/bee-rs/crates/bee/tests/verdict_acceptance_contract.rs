#![cfg(unix)]

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, Instant};

const RUNNER: &str = "runner:bee-acceptance";
const PASS_BOTH: &[(&str, &str)] = &[("one", "pass"), ("two", "pass")];
const FIRST_FAILS: &[(&str, &str)] = &[("one", "fail"), ("two", "pass")];

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/verdict-acceptance")
}

fn plan() -> Value {
    serde_json::from_str(&std::fs::read_to_string(fixtures().join("plan.json")).unwrap()).unwrap()
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").args(args).current_dir(dir).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn build(dir: &Path, text: &str) -> String {
    std::fs::write(dir.join("app.txt"), text).unwrap();
    git(dir, &["add", "app.txt"]);
    git(dir, &["commit", "-q", "-m", text]);
    git(dir, &["rev-parse", "HEAD"])
}

fn empty_commit(dir: &Path) -> String {
    git(dir, &["commit", "-q", "--allow-empty", "-m", "nothing changed"]);
    git(dir, &["rev-parse", "HEAD"])
}

fn line(case: &str, outcome: &str) -> Value {
    json!({"case": case, "outcome": outcome, "expected": "right", "actual": outcome, "evidence": ["note.txt"], "reproduce": "sh journeys/replay.sh"})
}

struct Project {
    _tmp: tempfile::TempDir,
    base: PathBuf,
    root: PathBuf,
}

impl Project {
    fn new(mode: &str) -> Project {
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path().canonicalize().unwrap();
        let root = base.join("repo");
        std::fs::create_dir_all(root.join("journeys")).unwrap();
        std::fs::create_dir_all(root.join(".bee")).unwrap();
        std::fs::copy(fixtures().join("journeys/replay.sh"), root.join("journeys/replay.sh")).unwrap();
        std::fs::write(root.join(".bee/onboarding.json"), r#"{"version":1,"completed":true}"#).unwrap();
        let config = json!({"commands": {"test": "test -f app.txt"}, "uat_stop": "off", "acceptance": {"mode": mode}});
        std::fs::write(root.join(".bee/config.json"), config.to_string()).unwrap();
        std::fs::write(root.join(".gitignore"), ".bee/*\n!.bee/config.json\n!.bee/onboarding.json\n").unwrap();
        std::fs::write(root.join("app.txt"), "seed").unwrap();
        git(&root, &["init", "-q", "-b", "main"]);
        git(&root, &["config", "user.email", "verifier@example.invalid"]);
        git(&root, &["config", "user.name", "verifier"]);
        git(&root, &["add", "-A"]);
        git(&root, &["commit", "-q", "-m", "seed"]);
        git(&root, &["checkout", "-q", "-b", "work"]);
        Project { _tmp: tmp, base, root }
    }

    fn split(&self) -> PathBuf {
        let work = self.base.join("work");
        git(&self.root, &["checkout", "-q", "main"]);
        git(&self.root, &["worktree", "add", "-q", "-B", "work", work.to_str().unwrap()]);
        work
    }

    fn observed() -> Project {
        let p = Project::new("observe");
        p.lock(&plan());
        p
    }

    fn command(&self, dir: &Path, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_bee"));
        for (name, _) in std::env::vars_os() {
            let name = name.to_string_lossy().into_owned();
            if ["BEE_", "PASEO_", "PI_", "GIT_", "REPLAY_"].iter().any(|prefix| name.starts_with(prefix)) {
                command.env_remove(name);
            }
        }
        command.args(args).current_dir(dir).env("BEEHIVE_CONFIG_DIR", self.base.join("global"));
        command
    }

    fn text(&self, dir: &Path, args: &[&str]) -> (i32, String) {
        let out = self.command(dir, args).output().unwrap();
        (out.status.code().unwrap_or(-1), format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
    }

    fn json(&self, out: Output, what: &str) -> (i32, Value) {
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        let parsed = serde_json::from_str(stdout.trim()).unwrap_or_else(|e| panic!("{what} printed no JSON ({e}): {stdout}\n{}", String::from_utf8_lossy(&out.stderr)));
        (out.status.code().unwrap_or(-1), parsed)
    }

    fn verdict(&self, args: &[&str]) -> (i32, Value) {
        let mut all = vec!["verdict"];
        all.extend_from_slice(args);
        all.push("--json");
        self.json(self.command(&self.root, &all).output().unwrap(), &all.join(" "))
    }

    fn ok(&self, args: &[&str]) -> Value {
        let (code, value) = self.verdict(args);
        assert_eq!(code, 0, "{args:?}: {value}");
        value
    }

    fn file(&self, name: &str, body: &Value) -> String {
        let path = self.base.join(name);
        std::fs::write(&path, body.to_string()).unwrap();
        path.to_str().unwrap().to_string()
    }

    fn try_lock(&self, plan: &Value) -> (i32, Value) {
        self.verdict(&["plan", "lock", "--file", &self.file("plan.json", plan)])
    }

    fn lock(&self, plan: &Value) -> Value {
        let (code, locked) = self.try_lock(plan);
        assert_eq!(code, 0, "{locked}");
        locked
    }

    fn submit(&self, sha: &str) {
        self.ok(&["submit", "--request-id", "req-1", "--revision", sha, "--worker", "worker-1"]);
    }

    fn run_with(&self, sha: &str, lines: &[Value], then: &str) -> Value {
        let results = self.base.join("lines.jsonl");
        std::fs::write(&results, lines.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
        let args = ["verdict", "run", "--request-id", "req-1", "--revision", sha, "--json"];
        let out = self.command(&self.root, &args).env("REPLAY_LINES", &results).env("REPLAY_THEN", then).output().unwrap();
        let (code, run) = self.json(out, "verdict run");
        assert_eq!(code, 0, "{run}");
        assert_eq!(run["revision"], sha);
        run
    }

    fn run(&self, sha: &str, outcomes: &[(&str, &str)]) -> String {
        let lines: Vec<Value> = outcomes.iter().map(|(case, outcome)| line(case, outcome)).collect();
        self.run_with(sha, &lines, "")["run_id"].as_str().unwrap().to_string()
    }

    fn decide(&self) -> Value {
        self.ok(&["decide", "--request-id", "req-1"])
    }

    fn show(&self) -> Value {
        self.ok(&["show", "--request-id", "req-1"])
    }

    fn request(&self, event: &str, sha: &str, run_id: &str) -> Value {
        let evidence: Vec<Value> =
            ["AC-01", "AC-02"].iter().map(|id| json!({"criterion_id": id, "evidence_ref": format!("acceptance-run:{run_id}@{sha}"), "executor": RUNNER})).collect();
        json!({
            "schema": "bee-verify-request/1", "request_id": "req-1", "event_id": event, "project": "sample",
            "goal_id": "goal-1", "task_id": "task-1", "profile": "code", "expected_revision": sha,
            "criteria": [
                {"criterion_id": "AC-01", "text": "The first result is right", "required": true, "evidence_kind": "e2e"},
                {"criterion_id": "AC-02", "text": "The second result is right", "required": true, "evidence_kind": "contract"},
            ],
            "evidence": evidence, "issued_at": "2026-12-25T00:00:00Z",
        })
    }

    fn check(&self, request: &Value) -> Value {
        self.ok(&["check", "--request", &self.file("request.json", request)])
    }

    fn record(&self, run_id: &str) -> PathBuf {
        self.root.join(".bee/verdict-runs").join(run_id).join("run.json")
    }

    fn stored(&self, name: &str) -> String {
        std::fs::read_to_string(self.root.join(".bee").join(name)).unwrap_or_default()
    }
}

fn reasons(verdict: &Value) -> Vec<&str> {
    verdict["reasons"].as_array().unwrap().iter().map(|r| r.as_str().unwrap()).collect()
}

fn expect(verdict: &Value, verification: &str, wanted: &[&str]) {
    assert_eq!(verdict["verification"], verification, "{verdict:#}");
    for reason in wanted {
        assert!(reasons(verdict).contains(reason), "{reason} is not in the reasons: {verdict:#}");
    }
}

fn outcome<'a>(verdict: &'a Value, criterion: &str) -> &'a str {
    let rows = verdict["criteria"].as_array().unwrap();
    rows.iter().find(|c| c["criterion_id"] == criterion).unwrap()["outcome"].as_str().unwrap()
}

fn times_in_history(verdict: &Value, run_id: &str) -> usize {
    verdict["history"].as_array().unwrap().iter().filter(|r| r["run_id"] == run_id).count()
}

#[test]
fn the_right_build_with_another_criteria_revision_is_unverified() {
    let p = Project::observed();
    let a = build(&p.root, "a");
    let old_run = p.run(&a, PASS_BOTH);
    let mut changed = plan();
    changed["criteria"][0]["text"] = json!("The first result is right and there is only one");
    let file = p.file("changed.json", &changed);
    let locked = p.ok(&["plan", "lock", "--file", &file, "--reason", "the text was not complete", "--approved-by", "owner"]);
    assert_eq!(locked["criteria_revision"], 2);
    p.submit(&a);

    let old = p.check(&p.request("old-run", &a, &old_run));
    expect(&old, "unverified", &["wrong_criteria_revision"]);
    assert_ne!(outcome(&old, "AC-01"), "pass", "{old:#}");
    expect(&p.decide(), "unverified", &["wrong_criteria_revision"]);

    let new_run = p.run(&a, PASS_BOTH);
    let mut asked = p.request("asks-for-1", &a, &new_run);
    asked["criteria_revision"] = json!(1);
    expect(&p.check(&asked), "unverified", &["wrong_criteria_revision"]);
    asked["event_id"] = json!("asks-for-2");
    asked["criteria_revision"] = json!(2);
    expect(&p.check(&asked), "verified", &[]);
}

#[test]
fn a_real_run_from_an_unregistered_executor_is_unverified() {
    let p = Project::observed();
    let a = build(&p.root, "a");
    p.submit(&a);
    let run = p.run(&a, PASS_BOTH);
    for executor in ["runner:other", "runner:bee-acceptance-2", "bee-test", "reviewer"] {
        let mut request = p.request(&format!("from-{executor}"), &a, &run);
        for row in request["evidence"].as_array_mut().unwrap() {
            row["executor"] = json!(executor);
        }
        let verdict = p.check(&request);
        expect(&verdict, "unverified", &["untrusted_executor"]);
        assert_ne!(outcome(&verdict, "AC-01"), "pass", "{executor}: {verdict:#}");
    }
    expect(&p.check(&p.request("from-the-runner", &a, &run)), "verified", &[]);
}

#[test]
fn a_failure_beside_a_gap_is_rejected_and_lists_both() {
    let p = Project::observed();
    let a = build(&p.root, "a");
    p.submit(&a);
    p.run(&a, &[("one", "fail")]);
    let verdict = p.decide();
    expect(&verdict, "rejected", &["case_failed", "case_not_run"]);
    assert_eq!(outcome(&verdict, "AC-01"), "fail");
    assert_ne!(outcome(&verdict, "AC-02"), "pass");

    let p = Project::new("observe");
    let mut two_cases = plan();
    two_cases["criteria"][0]["cases"] = json!(["one", "three"]);
    p.lock(&two_cases);
    let a = build(&p.root, "a");
    p.submit(&a);
    p.run(&a, &[("three", "skip"), ("one", "fail"), ("two", "pass")]);
    expect(&p.decide(), "rejected", &["case_failed", "case_skipped"]);
}

#[test]
fn a_gap_with_no_failure_beside_it_is_unverified() {
    let p = Project::observed();
    let gaps: [(&str, &[(&str, &str)], &str, &str); 3] = [
        ("one skipped case", &[("one", "skip"), ("two", "pass")], "case_skipped", "pass"),
        ("one case that did not run", &[("two", "pass")], "case_not_run", "pass"),
        ("zero cases", &[], "case_not_run", "missing"),
    ];
    for (what, outcomes, reason, second) in gaps {
        let sha = build(&p.root, what);
        p.submit(&sha);
        p.run(&sha, outcomes);
        let verdict = p.decide();
        assert_eq!(verdict["verification"], "unverified", "{what}: {verdict:#}");
        assert_eq!(reasons(&verdict), [reason], "{what}: {verdict:#}");
        assert_eq!((outcome(&verdict, "AC-01"), outcome(&verdict, "AC-02")), ("missing", second), "{what}: {verdict:#}");
    }
    let whole = build(&p.root, "whole");
    p.submit(&whole);
    p.run(&whole, PASS_BOTH);
    expect(&p.decide(), "verified", &[]);
}

#[test]
fn a_run_that_is_sent_again_counts_once() {
    let p = Project::observed();
    let a = build(&p.root, "a");
    p.submit(&a);
    let run = p.run(&a, FIRST_FAILS);
    expect(&p.check(&p.request("first", &a, &run)), "rejected", &["case_failed"]);
    let second = p.check(&p.request("second", &a, &run));
    expect(&second, "rejected", &["case_failed"]);
    assert!(!reasons(&second).contains(&"unstable_result"), "{second:#}");
    assert_eq!(times_in_history(&second, &run), 1, "{second:#}");

    let rows = p.stored("verdicts.jsonl");
    let again = p.check(&p.request("first", &a, &run));
    assert_eq!(again["duplicate"], true, "{again:#}");
    expect(&again, "rejected", &["case_failed"]);
    assert_eq!(p.stored("verdicts.jsonl"), rows);
}

#[test]
fn an_event_id_that_was_used_for_an_old_build_does_not_judge_the_new_one() {
    let p = Project::observed();
    let a = build(&p.root, "a");
    p.submit(&a);
    let run_a = p.run(&a, PASS_BOTH);
    expect(&p.check(&p.request("event", &a, &run_a)), "verified", &[]);
    let b = build(&p.root, "b");
    p.submit(&b);
    let run_b = p.run(&b, PASS_BOTH);

    let rows = p.stored("verdicts.jsonl");
    let reused = p.check(&p.request("event", &b, &run_b));
    expect(&reused, "unverified", &["superseded_candidate"]);
    assert_eq!((&reused["duplicate"], &reused["stale"]), (&json!(true), &json!(true)), "{reused:#}");
    assert_eq!(reused["current_candidate"], b.as_str());
    assert_eq!(p.stored("verdicts.jsonl"), rows);
    expect(&p.show(), "unverified", &["evidence_missing"]);

    expect(&p.check(&p.request("event-for-b", &b, &run_b)), "verified", &[]);
    assert_eq!(p.show()["expected_revision"], b.as_str());
}

#[test]
fn a_run_record_that_was_edited_never_verifies() {
    let p = Project::observed();
    let a = build(&p.root, "a");
    p.submit(&a);
    let run = p.run(&a, FIRST_FAILS);
    let record = std::fs::read_to_string(p.record(&run)).unwrap();
    let edited = record.replace("\"fail\"", "\"pass\"");
    assert_ne!(edited, record);
    std::fs::write(p.record(&run), edited).unwrap();
    expect(&p.decide(), "unverified", &["run_record_changed"]);
    expect(&p.check(&p.request("cites-it", &a, &run)), "unverified", &["run_record_changed"]);
}

#[test]
fn a_verdict_falls_when_its_run_record_changes_or_goes() {
    for (reason, remove) in [("run_record_changed", false), ("run_record_missing", true)] {
        let p = Project::observed();
        let a = build(&p.root, "a");
        p.submit(&a);
        let run = p.run(&a, PASS_BOTH);
        expect(&p.decide(), "verified", &[]);
        if remove {
            std::fs::remove_file(p.record(&run)).unwrap();
        } else {
            let record = std::fs::read_to_string(p.record(&run)).unwrap();
            std::fs::write(p.record(&run), format!("{record}\n")).unwrap();
        }
        expect(&p.show(), "unverified", &[reason]);
        expect(&p.decide(), "unverified", &[reason]);
    }
}

#[test]
fn an_unstable_case_stays_unverified_until_the_files_of_the_build_change() {
    for order in [[FIRST_FAILS, PASS_BOTH], [PASS_BOTH, FIRST_FAILS]] {
        let p = Project::observed();
        let a = build(&p.root, "a");
        p.submit(&a);
        let runs = order.map(|outcomes| p.run(&a, outcomes));
        let verdict = p.decide();
        expect(&verdict, "unverified", &["unstable_result"]);
        for run in &runs {
            assert_eq!(times_in_history(&verdict, run), 1, "{verdict:#}");
        }

        let same_files = empty_commit(&p.root);
        p.submit(&same_files);
        p.run(&same_files, PASS_BOTH);
        expect(&p.decide(), "unverified", &["unstable_result"]);

        let repaired = build(&p.root, "b");
        p.submit(&repaired);
        p.run(&repaired, PASS_BOTH);
        expect(&p.decide(), "verified", &[]);
    }
}

#[test]
fn a_journey_that_passes_its_time_limit_is_stopped_and_proves_nothing() {
    let p = Project::new("observe");
    let mut short = plan();
    short["journeys"][0]["timeout_secs"] = json!(1);
    p.lock(&short);
    let a = build(&p.root, "a");
    p.submit(&a);
    let survivor = p.base.join("survivor");
    let then = format!("(sleep 4; touch '{}') & sleep 60", survivor.display());
    let start = Instant::now();
    let run = p.run_with(&a, &[line("one", "pass"), line("two", "pass")], &then);
    assert!(start.elapsed() < Duration::from_secs(30), "the run waited {:?}", start.elapsed());
    assert_eq!(run["journeys"][0]["timed_out"], true, "{run:#}");
    expect(&p.decide(), "unverified", &["runner_timeout"]);
    assert_eq!(git(&p.root, &["worktree", "list"]).lines().count(), 1);
    std::thread::sleep(Duration::from_secs(6).saturating_sub(start.elapsed()));
    assert!(!survivor.exists(), "a child of the journey outlived the time limit");
}

#[test]
fn evidence_that_leaves_its_folder_is_never_stored() {
    let p = Project::observed();
    let a = build(&p.root, "a");
    p.submit(&a);
    let outside = p.base.join("outside.txt");
    std::fs::write(&outside, "text-of-another-place").unwrap();
    let mut first = line("one", "pass");
    first["evidence"] = json!(["note.txt", "../outside.txt", outside.to_str().unwrap(), "link.txt"]);
    let then = format!("ln -s '{0}' \"$BEE_ACCEPTANCE_EVIDENCE/link.txt\"; cp '{0}' \"$BEE_ACCEPTANCE_EVIDENCE/../outside.txt\"", outside.display());
    let run = p.run_with(&a, &[first, line("two", "pass")], &then);

    let kept: Vec<&str> = run["cases"][0]["evidence"].as_array().unwrap().iter().map(|e| e["path"].as_str().unwrap()).collect();
    assert_eq!(kept.len(), 1, "{run:#}");
    assert!(kept[0].ends_with("/note.txt"), "{run:#}");
    let folder = p.record(run["run_id"].as_str().unwrap()).parent().unwrap().to_path_buf();
    assert!(p.root.join(kept[0]).canonicalize().unwrap().starts_with(folder.join("evidence")), "{run:#}");
    let found = Command::new("grep").args(["-rl", "text-of-another-place"]).arg(&folder).output().unwrap();
    assert!(found.stdout.is_empty(), "{}", String::from_utf8_lossy(&found.stdout));
    let record = std::fs::read_to_string(folder.join("run.json")).unwrap();
    for name in ["../outside.txt", outside.to_str().unwrap(), "link.txt"] {
        assert!(record.contains(name), "the record does not name {name}: {record}");
    }
}

#[test]
fn a_pass_that_names_evidence_that_was_not_kept_does_not_count() {
    for (what, evidence) in [
        ("a file that the journey did not write", json!(["absent.txt"])),
        ("a path that leaves the folder, beside a good file", json!(["note.txt", "../outside.txt"])),
        ("an entry that is not a path", json!(["note.txt", 7])),
    ] {
        let p = Project::observed();
        let a = build(&p.root, "a");
        p.submit(&a);
        let mut first = line("one", "pass");
        first["evidence"] = evidence.clone();
        let run = p.run_with(&a, &[first, line("two", "pass")], "");
        assert_eq!(run["dropped_evidence"].as_array().unwrap().len(), 1, "{what}: {run:#}");
        let verdict = p.decide();
        expect(&verdict, "unverified", &["dangling_evidence"]);
        assert_ne!(outcome(&verdict, "AC-01"), "pass", "{what}: {verdict:#}");
        assert_eq!(outcome(&verdict, "AC-02"), "pass", "{what}: {verdict:#}");
        expect(&p.check(&p.request("sent-by-hand", &a, run["run_id"].as_str().unwrap())), "unverified", &["dangling_evidence"]);

        let b = build(&p.root, "b");
        p.submit(&b);
        let mut failed = line("one", "fail");
        failed["evidence"] = evidence;
        p.run_with(&b, &[failed, line("two", "pass")], "");
        expect(&p.decide(), "rejected", &["case_failed"]);

        let c = build(&p.root, "c");
        p.submit(&c);
        p.run(&c, PASS_BOTH);
        expect(&p.decide(), "verified", &[]);
    }
}

fn refused_merge(p: &Project, head: &str) -> String {
    let before = git(&p.root, &["rev-parse", "main"]);
    let (code, text) = p.text(&p.root, &["worktree", "merge", "--id", "repo--wt--demo", "--detached", "--no-cleanup"]);
    assert_ne!(code, 0, "{text}");
    assert!(text.contains("WORKTREE_MERGE_ACCEPTANCE"), "{text}");
    assert!(text.contains(head), "the refusal does not name {head}: {text}");
    assert_eq!(git(&p.root, &["rev-parse", "main"]), before, "{text}");
    text
}

#[test]
fn enforce_merges_only_a_head_that_has_its_own_verified_verdict() {
    let p = Project::new("enforce");
    git(&p.root, &["checkout", "-q", "main"]);
    let (code, text) = p.text(&p.root, &["worktree", "new", "--feature", "demo"]);
    assert_eq!(code, 0, "{text}");
    let tree = p.base.join("repo--wt--demo");
    let test = |head: &str| {
        let (code, text) = p.text(&tree, &["test"]);
        assert_eq!(code, 0, "{head}: {text}");
    };

    let a = build(&tree, "a");
    test(&a);
    refused_merge(&p, &a);

    p.lock(&plan());
    p.submit(&a);
    p.run(&a, PASS_BOTH);
    expect(&p.decide(), "verified", &[]);
    let b = build(&tree, "b");
    test(&b);
    refused_merge(&p, &b);

    p.submit(&b);
    p.run(&b, PASS_BOTH);
    expect(&p.decide(), "verified", &[]);
    let (code, text) = p.text(&p.root, &["worktree", "merge", "--id", "repo--wt--demo", "--detached", "--no-cleanup"]);
    assert_eq!(code, 0, "{text}");
    git(&p.root, &["merge-base", "--is-ancestor", &b, "main"]);
}

#[test]
fn plan_lock_refuses_a_plan_that_cannot_prove_its_criteria() {
    let p = Project::new("observe");
    std::fs::write(p.base.join("outside.sh"), "true\n").unwrap();
    std::os::unix::fs::symlink(p.base.join("outside.sh"), p.root.join("linked.sh")).unwrap();
    let set = |pointer: &str, value: Value| {
        let mut changed = plan();
        *changed.pointer_mut(pointer).unwrap() = value;
        changed
    };
    let refused = [
        ("a unit test as proof", set("/criteria/0/evidence_kind", json!("unit"))),
        ("an integration test as proof", set("/criteria/0/evidence_kind", json!("integration"))),
        ("coverage as proof", set("/criteria/0/evidence_kind", json!("coverage"))),
        ("a file as proof of code", set("/criteria/0/evidence_kind", json!("artifact"))),
        ("a contract with no impact", set("/criteria/1/contract_reason/impact", json!(""))),
        ("a contract with no complexity", set("/criteria/1/contract_reason/complexity", json!(" "))),
        ("a contract with no stable interface", set("/criteria/1/contract_reason/stable_interface", Value::Null)),
        ("a contract with no reason", set("/criteria/1/contract_reason", Value::Null)),
        ("a criterion with no case", set("/criteria/0/cases", json!([]))),
        ("a case id that is used twice", set("/criteria/1/cases", json!(["one"]))),
        ("a criterion that no journey covers", set("/journeys/0/covers", json!(["AC-01"]))),
        ("a harness path that does not exist", set("/harness", json!(["journeys", "absent"]))),
        ("a harness path that leaves the project", set("/harness", json!(["../outside.sh"]))),
        ("a harness link that leaves the project", set("/harness", json!(["linked.sh"]))),
        ("a journey with no harness", set("/harness", json!([]))),
        ("no journey and no reason", {
            let mut none = set("/journeys", json!([]));
            none["profile"] = json!("docs");
            for i in 0..2 {
                none["criteria"][i]["evidence_kind"] = json!("artifact");
            }
            none
        }),
    ];
    for (what, body) in &refused {
        let (code, answer) = p.try_lock(body);
        assert_eq!((code, answer["kind"].as_str()), (2, Some("invalid_plan")), "{what}: {answer}");
        assert!(answer["problems"].as_array().is_some_and(|list| !list.is_empty()), "{what}: {answer}");
        assert!(p.stored("verdict-events.jsonl").is_empty(), "{what} left an event");
        assert!(!p.root.join(".bee/verdict-plans").exists(), "{what} left a copy");
    }
    assert_eq!(p.lock(&plan())["criteria_revision"], 1);
}

fn two_entry_points() -> Value {
    let mut changed = plan();
    changed["scope"][0]["entry_points"] = json!([
        {"id": "list", "line": "from the list", "cases": ["one"]},
        {"id": "detail", "line": "from the detail page", "cases": ["two"]},
    ]);
    changed
}

fn entry<'a>(verdict: &'a Value, id: &str) -> &'a Value {
    verdict["entry_points"].as_array().unwrap().iter().find(|e| e["entry_point"] == id).unwrap()
}

#[test]
fn a_pass_that_shows_no_result_or_read_back_or_reset_does_not_count() {
    let p = Project::new("observe");
    let mut write = plan();
    write["criteria"][0]["read_back"] = json!(true);
    p.lock(&write);
    let a = build(&p.root, "a");
    p.submit(&a);
    let mut bare = line("two", "pass");
    bare["evidence"] = json!(["empty.txt"]);
    let then = ": > \"$BEE_ACCEPTANCE_EVIDENCE/empty.txt\"";
    p.run_with(&a, &[line("one", "pass"), bare], then);
    expect(&p.decide(), "unverified", &["case_no_evidence", "read_back_missing"]);

    let b = build(&p.root, "b");
    p.submit(&b);
    let mut same = line("one", "pass");
    same["read_back"] = json!("note.txt");
    p.run_with(&b, &[same.clone(), line("two", "pass")], "");
    expect(&p.decide(), "unverified", &["read_back_missing"]);

    let c = build(&p.root, "c");
    p.submit(&c);
    same["read_back"] = json!("view.txt");
    let reset = json!({"reset": "failed", "after": "one", "reason": "the row stayed"});
    let run = p.run_with(&c, &[same.clone(), reset, line("two", "fail")], "echo view > \"$BEE_ACCEPTANCE_EVIDENCE/view.txt\"");
    assert_eq!(run["journeys"][0]["reset_failures"][0]["after"], "one", "{run:#}");
    let verdict = p.decide();
    expect(&verdict, "unverified", &["state_not_reset"]);
    assert_eq!((outcome(&verdict, "AC-01"), outcome(&verdict, "AC-02")), ("pass", "missing"), "{verdict:#}");
    assert!(verdict["criteria"][0]["cases"][0]["read_back"]["sha256"].is_string(), "{verdict:#}");
}

#[test]
fn an_entry_point_that_did_not_run_and_a_file_that_was_not_planned_are_named() {
    let p = Project::new("observe");
    p.lock(&two_entry_points());
    std::fs::write(p.root.join("extra.txt"), "x").unwrap();
    git(&p.root, &["add", "extra.txt"]);
    let a = build(&p.root, "a");
    p.submit(&a);
    p.run(&a, &[("one", "pass")]);
    let verdict = p.decide();
    expect(&verdict, "unverified", &["case_not_run", "scope_not_planned"]);
    assert_eq!(verdict["unplanned_files"], json!(["extra.txt"]), "{verdict:#}");
    assert_eq!((entry(&verdict, "list")["state"].as_str(), entry(&verdict, "detail")["state"].as_str()), (Some("passed"), Some("missing")), "{verdict:#}");
    assert_eq!(entry(&verdict, "detail")["mapped"], false);
    let report = p.ok(&["report", "--request-id", "req-1"])["report"].as_str().unwrap().to_string();
    assert!(report.contains("demo@detail (missing") && report.contains("extra.txt"), "{report}");

    let b = build(&p.root, "b");
    p.submit(&b);
    p.run(&b, FIRST_FAILS);
    expect(&p.decide(), "rejected", &["case_failed", "scope_not_planned"]);
}

#[test]
fn a_build_on_a_branch_older_than_the_locked_head_is_judged_by_its_own_changes() {
    let p = Project::new("observe");
    let seed = git(&p.root, &["rev-parse", "HEAD"]);
    std::fs::write(p.root.join("main.txt"), "from main").unwrap();
    git(&p.root, &["add", "main.txt"]);
    git(&p.root, &["commit", "-q", "-m", "main moved"]);
    p.lock(&plan());

    git(&p.root, &["checkout", "-q", "-b", "old", &seed]);
    let a = build(&p.root, "a");
    p.submit(&a);
    p.run(&a, PASS_BOTH);
    expect(&p.decide(), "verified", &[]);

    std::fs::write(p.root.join("main.txt"), "from main").unwrap();
    git(&p.root, &["add", "main.txt"]);
    let same = build(&p.root, "b");
    p.submit(&same);
    p.run(&same, PASS_BOTH);
    let verdict = p.decide();
    expect(&verdict, "unverified", &["scope_not_planned"]);
    assert_eq!(verdict["unplanned_files"], json!(["main.txt"]), "{verdict:#}");

    git(&p.root, &["checkout", "-q", "--orphan", "lone"]);
    let lone = build(&p.root, "c");
    for unreadable in [&seed, &lone] {
        p.submit(unreadable);
        p.run(unreadable, PASS_BOTH);
        expect(&p.decide(), "unverified", &["scope_unreadable"]);
    }
}

#[test]
fn a_build_on_branches_that_merged_each_other_hides_no_file_of_the_branch() {
    let p = Project::new("observe");
    git(&p.root, &["checkout", "-q", "main"]);
    git(&p.root, &["branch", "old"]);
    let commit = |name: &str| {
        std::fs::write(p.root.join(name), name).unwrap();
        git(&p.root, &["add", name]);
        git(&p.root, &["commit", "-q", "-m", name]);
        git(&p.root, &["rev-parse", "HEAD"])
    };
    let main_only = commit("main.txt");
    git(&p.root, &["checkout", "-q", "old"]);
    commit("extra.txt");
    git(&p.root, &["checkout", "-q", "main"]);
    git(&p.root, &["merge", "-q", "--no-edit", "old"]);
    p.lock(&plan());
    git(&p.root, &["checkout", "-q", "old"]);
    git(&p.root, &["merge", "-q", "--no-edit", &main_only]);
    let crossed = git(&p.root, &["rev-parse", "HEAD"]);
    p.submit(&crossed);
    p.run(&crossed, PASS_BOTH);
    let verdict = p.decide();
    expect(&verdict, "unverified", &["scope_not_planned"]);
    assert_eq!(verdict["unplanned_files"], json!(["extra.txt", "main.txt"]), "{verdict:#}");
}

#[test]
fn a_lock_that_only_adds_needs_no_approval_and_keeps_the_history_of_the_build() {
    let p = Project::observed();
    let a = build(&p.root, "a");
    p.submit(&a);
    p.run(&a, FIRST_FAILS);

    let mut wider = plan();
    wider["criteria"][0]["cases"] = json!(["one", "three"]);
    assert_eq!(p.lock(&wider)["criteria_revision"], 2);
    p.run(&a, &[("one", "pass"), ("two", "pass"), ("three", "pass")]);
    let verdict = p.decide();
    expect(&verdict, "unverified", &["unstable_result"]);
    assert!(!reasons(&verdict).contains(&"criteria_change_unconfirmed"), "{verdict:#}");

    let mut new_item = wider.clone();
    new_item["scope"].as_array_mut().unwrap().push(json!({"paths": ["docs/**"], "no_effect": "text only"}));
    for weaker in [plan(), new_item] {
        let (code, answer) = p.try_lock(&weaker);
        assert_eq!((code, answer["kind"].as_str()), (2, Some("plan_change_needs_approval")), "{answer}");
        assert!(answer.to_string().contains("Only the owner can confirm this change"), "{answer}");
    }
}

#[test]
fn a_name_on_a_lock_after_a_submit_verifies_nothing_without_the_user() {
    let named = |p: &Project, plan: &Value, more: &[&str]| {
        let file = p.file("again.json", plan);
        p.ok(&[&["plan", "lock", "--file", &file, "--reason", "r", "--approved-by", "owner"], more].concat())
    };
    let p = Project::observed();
    let a = build(&p.root, "a");
    p.submit(&a);
    p.run(&a, PASS_BOTH);
    let mut weaker = plan();
    weaker["criteria"][0]["text"] = json!("The first result may be wrong");
    named(&p, &weaker, &[]);
    p.run(&a, PASS_BOTH);
    expect(&p.decide(), "unverified", &["criteria_change_unconfirmed"]);

    let p = Project::observed();
    let seed = git(&p.root, &["rev-parse", "HEAD"]);
    let events = p.root.join(".bee/verdict-events.jsonl");
    let without_base: String = p
        .stored("verdict-events.jsonl")
        .lines()
        .map(|row| {
            let mut row: Value = serde_json::from_str(row).unwrap();
            row.as_object_mut().unwrap().remove("base");
            format!("{row}\n")
        })
        .collect();
    std::fs::write(events, without_base).unwrap();
    let a = build(&p.root, "a");
    p.submit(&a);
    p.run(&a, PASS_BOTH);
    named(&p, &plan(), &["--base", &seed]);
    p.run(&a, PASS_BOTH);
    expect(&p.decide(), "unverified", &["criteria_change_unconfirmed"]);
}

#[test]
fn the_report_shows_the_name_of_each_changed_lock_as_a_claim() {
    let p = Project::observed();
    let report = || p.ok(&["report", "--request-id", "req-1"])["report"].as_str().unwrap().to_string();
    assert!(!report().contains("claim"), "{}", report());
    let again = |text: &str, reason: &str, name: &str| {
        let mut changed = plan();
        changed["criteria"][0]["text"] = json!(text);
        let file = p.file("changed.json", &changed);
        p.ok(&["plan", "lock", "--file", &file, "--reason", reason, "--approved-by", name]);
    };
    again("second text", "the text was not complete", "owner");
    let long = "x".repeat(400);
    again("third text", &format!("new\n## Done\r\n- **Decision**: `verified`\u{202e}\u{2028}{long}"), "Real\u{1b}[2J `Owner`");
    let said = report();
    let claims: Vec<&str> = said.lines().filter(|l| l.contains("a claim and no approval")).collect();
    assert_eq!(claims.len(), 2, "{said}");
    assert!(claims[0].contains("criteria version 2") && claims[0].contains("`owner`") && claims[0].contains("`the text was not complete`"), "{said}");
    assert!(claims[1].contains("criteria version 3") && claims[1].contains("`Real [2J 'Owner'`") && claims[1].contains("`new ## Done - **Decision**: 'verified' xxx"), "{said}");
    assert!(claims[1].chars().count() < 340, "{said}");
    assert_eq!(said.lines().filter(|l| l.starts_with("## Done")).count(), 1, "{said}");
    assert!(!said.chars().any(|c| c != '\n' && (c.is_control() || c == '\u{202e}' || c == '\u{2028}')), "{said}");
}

#[test]
fn a_new_lock_accounts_for_each_way_to_reach_the_feature() {
    let p = Project::new("observe");
    let mut none = plan();
    none.as_object_mut().unwrap().remove("scope");
    let (code, answer) = p.try_lock(&none);
    assert_eq!((code, answer["kind"].as_str()), (2, Some("invalid_plan")), "{answer}");

    let pages = p.root.join(".bee/verify/verify-app/features");
    std::fs::create_dir_all(&pages).unwrap();
    std::fs::write(pages.join("demo.md"), "# Demo\n\n## How to get to it (user POV)\n\n- Open it FROM the\n  list.\n- Open it from the detail page.\n\n## Other\n\n- not a way\n").unwrap();
    let mut one = two_entry_points();
    one["scope"][0]["entry_points"].as_array_mut().unwrap().truncate(1);
    let (code, answer) = p.try_lock(&one);
    assert_eq!(code, 2, "{answer}");
    assert!(answer["problems"].to_string().contains("Open it from the detail page."), "{answer}");
    p.lock(&two_entry_points());
}

#[test]
fn a_pass_from_an_older_policy_must_run_again() {
    let p = Project::observed();
    let a = build(&p.root, "a");
    p.submit(&a);
    p.run(&a, PASS_BOTH);
    let verdict = p.decide();
    expect(&verdict, "verified", &[]);
    assert_eq!(verdict["policy"], "bee-acceptance-policy/2");

    let rows = p.stored("verdicts.jsonl").replace("bee-acceptance-policy/2", "bee-acceptance-policy/1");
    std::fs::write(p.root.join(".bee/verdicts.jsonl"), rows).unwrap();
    expect(&p.show(), "unverified", &["policy_changed"]);
}

struct Live {
    bee: std::process::Child,
    run_id: String,
    scratch: PathBuf,
    journey: String,
}

fn until(what: &str, mut ready: impl FnMut() -> bool) {
    let began = Instant::now();
    while !ready() {
        assert!(began.elapsed() < Duration::from_secs(60), "waited too long for {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn configure(p: &Project, limits: Value) {
    let config = json!({"commands": {"test": "test -f app.txt"}, "uat_stop": "off", "acceptance": {"mode": "observe", "limits": limits}});
    std::fs::write(p.root.join(".bee/config.json"), config.to_string()).unwrap();
}

fn checkouts(p: &Project) -> usize {
    git(&p.root, &["worktree", "list", "--porcelain"]).lines().filter(|l| l.starts_with("worktree ")).count()
}

fn running(pid: &str) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/stat")).map_or_else(
        |_| Command::new("kill").args(["-0", pid]).output().is_ok_and(|o| o.status.success()) && !Path::new("/proc").is_dir(),
        |stat| !stat.rsplit(')').next().unwrap().trim_start().starts_with('Z'),
    )
}

fn start_long_run(p: &Project, sha: &str) -> Live {
    let results = p.base.join("lines.jsonl");
    std::fs::write(&results, format!("{}\n{}\n", line("one", "pass"), line("two", "pass"))).unwrap();
    let seen = p.base.join("journey.pid");
    let _ = std::fs::remove_file(&seen);
    let then = format!("echo $$ > '{0}.tmp' && mv '{0}.tmp' '{0}'; sleep 45", seen.display());
    let args = ["verdict", "run", "--request-id", "req-1", "--revision", sha, "--json"];
    let bee = p.command(&p.root, &args).env("REPLAY_LINES", &results).env("REPLAY_THEN", then).stdout(std::process::Stdio::null()).spawn().unwrap();
    until("the journey", || seen.is_file());
    let runs = p.root.join(".bee/verdict-runs");
    let pid = u64::from(bee.id());
    let owner = std::fs::read_dir(runs)
        .unwrap()
        .filter_map(|e| std::fs::read_to_string(e.unwrap().path().join("owner.json")).ok())
        .map(|raw| serde_json::from_str::<Value>(&raw).unwrap())
        .find(|o| o["pid"] == pid)
        .unwrap();
    assert_eq!(owner["schema"], "bee-acceptance-owner/1");
    Live {
        bee,
        run_id: owner["run_id"].as_str().unwrap().to_string(),
        scratch: PathBuf::from(owner["scratch"].as_str().unwrap()),
        journey: std::fs::read_to_string(&seen).unwrap().trim().to_string(),
    }
}

fn kill_nine(live: &mut Live) {
    live.bee.kill().unwrap();
    live.bee.wait().unwrap();
}

fn refused(p: &Project, args: &[&str], kind: &str) {
    let (code, value) = p.verdict(args);
    assert_eq!((code, value["kind"].as_str()), (2, Some(kind)), "{value}");
    assert!(value["next"].as_str().is_some_and(|n| !n.is_empty()), "{value}");
}

#[test]
fn a_killed_run_is_reclaimed_only_by_its_owner_record_and_marker() {
    let p = Project::observed();
    let a = build(&p.root, "a");
    let mut live = start_long_run(&p, &a);
    let id = live.run_id.clone();
    let reclaim = ["reclaim", "--run-id", id.as_str()];

    refused(&p, &reclaim, "run_active");
    assert!(live.scratch.join("bee-owner.json").is_file());
    kill_nine(&mut live);
    assert_eq!(checkouts(&p), 2);

    let aside = p.base.join("aside");
    std::fs::rename(&live.scratch, &aside).unwrap();
    std::os::unix::fs::symlink(&aside, &live.scratch).unwrap();
    refused(&p, &reclaim, "outside_scratch");
    assert!(aside.join("bee-owner.json").is_file() && aside.join("j-J1/tree/app.txt").is_file());
    std::fs::remove_file(&live.scratch).unwrap();
    std::fs::rename(&aside, &live.scratch).unwrap();

    let marker = live.scratch.join("bee-owner.json");
    let written = std::fs::read(&marker).unwrap();
    std::fs::write(&marker, json!({"run_id": id, "store": "/another/store"}).to_string()).unwrap();
    refused(&p, &reclaim, "not_owner");
    assert!(live.scratch.join("j-J1/tree/app.txt").is_file());
    assert!(running(&live.journey), "a refusal ended the journey");
    std::fs::write(&marker, written).unwrap();
    refused(&p, &["reclaim", "--run-id", "run-of-nobody"], "not_owner");

    std::fs::create_dir_all(p.root.join(".bee/verdict-runs/run-older")).unwrap();
    let swept = p.ok(&["reclaim"]);
    assert_eq!(swept["reclaimed"][0]["run_id"], id.as_str(), "{swept}");
    assert!(swept["reclaimed"][0]["entries"].as_u64().unwrap() > 0, "{swept}");
    assert_eq!((swept["kept"][0]["run_id"].as_str(), swept["kept"][0]["kind"].as_str()), (Some("run-older"), Some("not_owner")), "{swept}");
    assert!(!live.scratch.exists());
    assert_eq!(checkouts(&p), 1);
    until("the journey group to end", || !running(&live.journey));
    assert_eq!(p.ok(&["reclaim"])["reclaimed"], json!([]));
}

#[test]
fn the_next_run_sweeps_a_dead_run_and_max_runs_counts_the_live_ones() {
    let p = Project::observed();
    let a = build(&p.root, "a");
    configure(&p, json!({"max_runs": 1}));
    let mut live = start_long_run(&p, &a);
    refused(&p, &["run", "--request-id", "req-1", "--revision", &a], "too_many_runs");
    assert_eq!(std::fs::read_dir(p.root.join(".bee/verdict-runs")).unwrap().count(), 1);
    kill_nine(&mut live);

    p.run(&a, PASS_BOTH);
    assert!(!live.scratch.exists());
    assert_eq!(checkouts(&p), 1);
}

#[test]
#[cfg(target_os = "linux")]
fn a_live_run_is_known_by_its_lock_and_not_by_the_process_table() {
    let p = Project::observed();
    let a = build(&p.root, "a");
    configure(&p, json!({"max_runs": 1}));
    let mut live = start_long_run(&p, &a);
    let id = live.run_id.clone();
    let reclaim = ["reclaim", "--run-id", id.as_str()];
    let folder = p.root.join(".bee/verdict-runs").join(&id);
    let record = folder.join("owner.json");
    let owner = || serde_json::from_str::<Value>(&std::fs::read_to_string(&record).unwrap()).unwrap();
    until("the journey in the owner record", || !owner()["journey"].is_null());
    let group = owner()["journey"]["pid"].as_u64().unwrap().to_string();
    let mut foreign = owner();
    foreign["pid_started"] = json!("0");
    foreign["pid_namespace"] = json!("pid:[1]");
    std::fs::write(&record, foreign.to_string()).unwrap();

    refused(&p, &reclaim, "run_active");
    refused(&p, &["run", "--request-id", "req-1", "--revision", &a], "too_many_runs");
    assert!(live.scratch.join("j-J1/tree/app.txt").is_file());
    assert_eq!(checkouts(&p), 2);
    let held = std::fs::canonicalize(folder.join("alive.lock")).unwrap();
    let inherited = std::fs::read_dir(format!("/proc/{}/fd", live.journey)).unwrap().filter_map(|e| std::fs::read_link(e.unwrap().path()).ok()).any(|to| to == held);
    assert!(!inherited, "the journey holds the lock of the run");

    std::fs::rename(folder.join("alive.lock"), folder.join("aside.lock")).unwrap();
    kill_nine(&mut live);
    refused(&p, &reclaim, "run_active");
    assert!(live.scratch.is_dir());

    std::fs::rename(folder.join("aside.lock"), folder.join("alive.lock")).unwrap();
    assert_eq!(p.ok(&reclaim)["reclaimed"][0]["run_id"], id.as_str());
    assert!(!live.scratch.exists());
    assert_eq!(checkouts(&p), 1);
    assert!(running(&live.journey), "a process of another namespace was signalled");
    assert!(Command::new("bash").args(["-c", "kill -s KILL -- \"-$1\"", "bash", &group]).status().unwrap().success());
}

#[test]
fn a_run_is_measured_and_held_only_to_the_limits_of_the_config() {
    let p = Project::observed();
    let a = build(&p.root, "a");
    p.submit(&a);
    let lines = [line("one", "pass"), line("two", "pass")];
    let temp = p.base.join("tmpdir.txt");
    let free = p.run_with(&a, &lines, &format!("printf '%s %s %s' \"$TMPDIR\" \"$TMP\" \"$TEMP\" > '{}'", temp.display()));
    let seen = std::fs::read_to_string(&temp).unwrap();
    let folders: Vec<&str> = seen.split(' ').collect();
    assert!(folders.iter().all(|f| *f == folders[0] && f.contains(&format!("bee-acceptance-{}/", free["run_id"].as_str().unwrap()))), "{seen}");
    assert!(!Path::new(folders[0]).exists());
    let used = &free["resources"];
    assert!(used["entries_peak"].as_u64().unwrap() > 0 && used["bytes_peak"].as_u64().unwrap() > 0, "{free:#}");
    assert_eq!((used["entries_left"].as_u64(), used["bytes_left"].as_u64()), (Some(0), Some(0)), "{free:#}");
    assert!(free["limits"].is_null() && free["limit_hit"].is_null(), "{free:#}");
    expect(&p.decide(), "verified", &[]);

    configure(&p, json!({"max_bytes": 100_000}));
    let big = p.run_with(&a, &lines, "head -c 400000 /dev/zero > \"$TMPDIR/big\"; sleep 45");
    assert_eq!(big["limit_hit"]["name"], "max_bytes", "{big:#}");
    assert!(big["limit_hit"]["seen"].as_u64().unwrap() > 100_000 && big["journeys"][0]["duration_ms"].as_u64().unwrap() < 40_000, "{big:#}");
    assert_eq!(big["resources"]["entries_left"], 0);
    let verdict = p.decide();
    expect(&verdict, "unverified", &["limit_reached"]);
    assert!(!reasons(&verdict).contains(&"runner_error"), "{verdict:#}");

    configure(&p, json!({"max_entries": 1}));
    let many = p.run_with(&a, &lines, "");
    assert_eq!(many["limit_hit"]["name"], "max_entries", "{many:#}");
    assert_eq!(many["journeys"], json!([]));
    expect(&p.decide(), "unverified", &["limit_reached"]);

    configure(&p, json!({"evidence_max_bytes": 2}));
    let heavy = p.run_with(&a, &lines, "");
    assert_eq!(heavy["dropped_evidence"].as_array().unwrap().len(), 2, "{heavy:#}");
    assert_ne!(p.decide()["verification"], "verified");

    for limits in [json!({"max_files": 3}), json!({"max_runs": 0})] {
        configure(&p, limits);
        refused(&p, &["run", "--request-id", "req-1", "--revision", &a], "invalid_config");
    }
}

#[test]
fn a_folder_that_stays_is_named_and_no_case_of_the_run_passes() {
    let p = Project::observed();
    let a = build(&p.root, "a");
    p.submit(&a);
    let kept = p.base.join("kept.txt");
    let lines = [line("one", "pass"), line("two", "pass")];
    let free = |name: &str| format!("for i in $(seq 40); do : > \"$TMPDIR/{name}-$i\"; done");
    let run = p.run_with(&a, &lines, &format!("{} && mkdir \"$TMPDIR/locked\" && touch \"$TMPDIR/locked/file\" && {} && chmod 500 \"$TMPDIR/locked\" && printf '%s' \"$TMPDIR/locked\" > '{}'", free("before"), free("after"), kept.display()));
    assert_eq!(run["not_reclaimed"], true, "{run:#}");
    assert!(run["resources"]["entries_left"].as_u64().unwrap() > 0, "{run:#}");
    expect(&p.decide(), "unverified", &["not_reclaimed"]);
    let locked = PathBuf::from(std::fs::read_to_string(&kept).unwrap());
    let scratch = locked.ancestors().find(|d| d.file_name().unwrap().to_string_lossy().starts_with("bee-acceptance-")).unwrap();
    std::fs::set_permissions(&locked, std::os::unix::fs::PermissionsExt::from_mode(0o700)).unwrap();
    let id = run["run_id"].as_str().unwrap();
    let reclaimed = p.ok(&["reclaim", "--run-id", id]);
    assert_eq!(reclaimed["reclaimed"][0]["run_id"], id, "{reclaimed}");
    assert!(!scratch.exists());
    assert_eq!(checkouts(&p), 1);
}

#[test]
fn a_changed_submodule_is_named_whatever_the_git_settings_say() {
    let p = Project::new("observe");
    git(&p.root, &["checkout", "-q", "main"]);
    let pin = |sha: &str| {
        git(&p.root, &["update-index", "--add", "--cacheinfo", &format!("160000,{sha},mod")]);
    };
    let first = git(&p.root, &["rev-parse", "HEAD"]);
    std::fs::create_dir(p.root.join("mod")).unwrap();
    std::fs::write(p.root.join(".gitmodules"), "[submodule \"mod\"]\n\tpath = mod\n\turl = ./mod\n\tignore = all\n").unwrap();
    git(&p.root, &["add", ".gitmodules"]);
    pin(&first);
    git(&p.root, &["commit", "-q", "-m", "a submodule"]);
    git(&p.root, &["config", "diff.ignoreSubmodules", "all"]);
    git(&p.root, &["checkout", "-q", "-B", "work"]);
    p.lock(&plan());
    pin(&git(&p.root, &["rev-parse", "HEAD"]));
    let a = build(&p.root, "a");
    p.submit(&a);
    p.run(&a, PASS_BOTH);
    let verdict = p.decide();
    expect(&verdict, "unverified", &["scope_not_planned"]);
    assert_eq!(verdict["unplanned_files"], json!(["mod"]), "{verdict:#}");
}

#[test]
fn a_new_lock_refuses_artifact_proof_that_no_run_is_read_for() {
    let p = Project::new("observe");
    let mut docs = plan();
    docs["profile"] = json!("docs");
    docs["criteria"][0]["evidence_kind"] = json!("artifact");
    docs["criteria"][0]["cases"] = json!([]);
    docs["journeys"][0]["covers"] = json!(["AC-02"]);
    docs["scope"][0]["entry_points"][0]["cases"] = json!(["two"]);
    let mut read_back = docs.clone();
    read_back["criteria"][0]["read_back"] = json!(true);
    let mut covered = docs.clone();
    covered["journeys"][0]["covers"] = json!(["AC-01", "AC-02"]);
    for refused in [read_back, covered] {
        let (code, answer) = p.try_lock(&refused);
        assert_eq!((code, answer["kind"].as_str()), (2, Some("invalid_plan")), "{answer}");
        assert!(answer["problems"][0].as_str().is_some_and(|text| text.contains("contract or e2e")), "{answer}");
    }
    assert_eq!(p.lock(&docs)["criteria_revision"], 1);
}

#[test]
fn a_pass_whose_kept_evidence_is_changed_or_gone_is_missing_and_a_failure_stays() {
    let p = Project::observed();
    let a = build(&p.root, "a");
    p.submit(&a);
    let run = p.run(&a, PASS_BOTH);
    let stored = p.decide();
    expect(&stored, "verified", &[]);
    let kept = p.root.join(stored["criteria"][0]["cases"][0]["evidence"][0]["path"].as_str().unwrap());
    std::fs::write(&kept, "edited").unwrap();
    for verdict in [p.show(), p.decide(), p.check(&p.request("after-edit", &a, &run))] {
        expect(&verdict, "unverified", &["dangling_evidence"]);
        assert_eq!((outcome(&verdict, "AC-01"), outcome(&verdict, "AC-02")), ("missing", "missing"), "{verdict:#}");
        assert_eq!(entry(&verdict, "main")["state"], "missing", "{verdict:#}");
    }
    std::fs::remove_file(&kept).unwrap();
    expect(&p.show(), "unverified", &["dangling_evidence"]);
    let report = p.ok(&["report", "--request-id", "req-1"])["report"].as_str().unwrap().to_string();
    assert!(report.contains("Run the journeys again"), "{report}");

    let b = build(&p.root, "b");
    p.submit(&b);
    let mut second = line("two", "pass");
    second["read_back"] = json!("view.txt");
    p.run_with(&b, &[line("one", "pass"), second], "echo view > \"$BEE_ACCEPTANCE_EVIDENCE/view.txt\"");
    let viewed = p.decide();
    expect(&viewed, "verified", &[]);
    let view = viewed["criteria"][1]["cases"][0]["read_back"]["path"].as_str().unwrap();
    std::fs::write(p.root.join(view), "edited").unwrap();
    let shown = p.show();
    expect(&shown, "unverified", &["dangling_evidence"]);
    assert_eq!((outcome(&shown, "AC-01"), outcome(&shown, "AC-02")), ("pass", "missing"), "{shown:#}");

    let c = build(&p.root, "c");
    p.submit(&c);
    p.run(&c, FIRST_FAILS);
    let failed = p.decide();
    expect(&failed, "rejected", &["case_failed"]);
    let shared = failed["criteria"][1]["cases"][0]["evidence"][0]["path"].as_str().unwrap();
    std::fs::remove_file(p.root.join(shared)).unwrap();
    let shown = p.show();
    expect(&shown, "rejected", &["case_failed", "dangling_evidence"]);
    assert_eq!((outcome(&shown, "AC-01"), outcome(&shown, "AC-02")), ("fail", "missing"), "{shown:#}");
}

#[test]
fn a_harness_file_that_replaced_a_file_of_the_build_is_named() {
    let p = Project::observed();
    std::fs::write(p.root.join("journeys/replay.sh"), "exit 1\n").unwrap();
    git(&p.root, &["add", "journeys/replay.sh"]);
    let a = build(&p.root, "a");
    p.submit(&a);
    p.run(&a, PASS_BOTH);
    let verdict = p.decide();
    expect(&verdict, "verified", &[]);
    assert_eq!(verdict["harness_replaced"], json!(["journeys/replay.sh"]), "{verdict:#}");
    let report = p.ok(&["report", "--request-id", "req-1"])["report"].as_str().unwrap().to_string();
    assert!(report.contains("in place of the file of the build: `journeys/replay.sh`"), "{report}");
}

#[test]
fn a_base_check_that_failed_before_the_decision_stays_in_the_verdict_after_it() {
    let map = |project: &Project, word: &str| {
        let checks = json!([{"id": "value", "method": "command", "run": "cat app.txt", "expect": [{"contains": word}], "cost": {"secs": 2, "starts": []}}]);
        let block = json!({"paths": ["app.txt"], "behaviors": [{"id": "send", "line": "Send button", "risk": "low", "checks": checks}]});
        let pages = project.root.join(".bee/verify/verify-app/features");
        std::fs::create_dir_all(&pages).unwrap();
        std::fs::write(pages.join("api.md"), format!("# Api\n\n## How to get to it\n\n- Send button\n\n```json bee-map\n{block}\n```\n")).unwrap();
        git(&project.root, &["add", "-A"]);
        git(&project.root, &["commit", "-q", "--allow-empty", "-m", word]);
    };
    let project = Project::new("observe");
    std::fs::write(project.root.join(".gitignore"), ".bee/*\n!.bee/config.json\n!.bee/onboarding.json\n!.bee/verify/\n").unwrap();
    git(&project.root, &["checkout", "-q", "main"]);
    map(&project, "seed");
    let base = git(&project.root, &["rev-parse", "HEAD"]);
    git(&project.root, &["checkout", "-q", "-B", "work"]);
    let mut scoped = plan();
    scoped["scope"][0]["paths"].as_array_mut().unwrap().push(json!(".bee/verify/**"));
    project.lock(&scoped);
    map(&project, "next");
    let sha = build(&project.root, "next");
    project.submit(&sha);
    project.run(&sha, PASS_BOTH);
    let affected = |project: &Project| {
        let args = ["verify", "affected", "--json", "--fresh", "--base", &base, "--with-full-tests", "no test map"];
        project.json(project.command(&project.root, &args).output().unwrap(), "verify affected").1
    };
    let held = affected(&project);
    assert_eq!(held["conclusion"], "rejected", "{held}");
    assert_eq!(project.decide()["verification"], "rejected");
    let next = held["next"].to_string();
    let token = next.split("api/send@").nth(1).map(|rest| format!("api/send@{}", &rest[..25])).unwrap_or_else(|| panic!("{held}"));
    let decide = |token: &str| {
        let said = format!("{token}: the owner asked for it");
        let args = ["decisions", "log", "--decision", &said, "--rationale", "the owner asked for it", "--relation", "none"];
        let (code, out) = project.text(&project.root, &args);
        assert_eq!(code, 0, "{out}");
    };
    decide(&token.replace("api/send@", "api/other@"));
    assert_eq!(affected(&project)["conclusion"], "rejected");
    assert_eq!(project.decide()["verification"], "rejected");
    decide(&token);
    let noted = affected(&project);
    assert_eq!(noted["conclusion"], "rejected", "{noted}");
    let verdict = project.decide();
    assert_eq!(verdict["verification"], "rejected", "{verdict}");
}

fn mapped(dir: &Path, word: &str) {
    let checks = json!([{"id": "value", "method": "command", "run": "cat app.txt", "expect": [{"contains": word}], "cost": {"secs": 2, "starts": []}}]);
    let block = json!({"paths": ["app.txt"], "behaviors": [{"id": "send", "line": "Send button", "risk": "low", "checks": checks}]});
    let pages = dir.join(".bee/verify/verify-app/features");
    std::fs::create_dir_all(&pages).unwrap();
    std::fs::write(pages.join("api.md"), format!("# Api\n\n## How to get to it\n\n- Send button\n\n```json bee-map\n{block}\n```\n")).unwrap();
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "--allow-empty", "-m", word]);
}

fn mapped_project(mode: &str) -> (Project, PathBuf) {
    let p = Project::new(mode);
    git(&p.root, &["checkout", "-q", "main"]);
    std::fs::write(p.root.join(".gitignore"), ".bee/*\n!.bee/config.json\n!.bee/onboarding.json\n!.bee/verify/\n").unwrap();
    mapped(&p.root, "seed");
    let work = p.split();
    (p, work)
}

fn map_plan() -> Value {
    let mut scoped = plan();
    scoped["scope"][0]["paths"].as_array_mut().unwrap().push(json!(".bee/verify/**"));
    scoped
}

fn affected(p: &Project, dir: &Path, base: &str) -> Value {
    let args = ["verify", "affected", "--json", "--fresh", "--base", base, "--with-full-tests", "no test map"];
    p.json(p.command(dir, &args).output().unwrap(), "verify affected").1
}

fn duties(verdict: &Value) -> Vec<String> {
    let rows = verdict["duties"].as_array().into_iter().flatten();
    rows.map(|d| format!("{} {}", d["check"].as_str().unwrap(), d["state"].as_str().unwrap())).collect()
}

#[test]
fn a_base_that_holds_a_weaker_map_takes_no_duty_of_main_away() {
    for late in [false, true] {
        let (p, _) = mapped_project("enforce");
        let (code, text) = p.text(&p.root, &["worktree", "new", "--feature", "demo"]);
        assert_eq!(code, 0, "{text}");
        let tree = p.base.join("repo--wt--demo");
        mapped(&tree, "bro");
        let weak = git(&tree, &["rev-parse", "HEAD"]);
        let file = p.file("plan.json", &map_plan());
        let mut lock = vec!["verdict", "plan", "lock", "--file", &file, "--json"];
        if !late {
            lock.extend(["--base", &weak, "--reason", "asked", "--approved-by", "owner"]);
        }
        let (code, text) = p.text(if late { &tree } else { &p.root }, &lock);
        assert_eq!(code, 0, "{text}");
        let broken = build(&tree, "broken");
        p.submit(&broken);
        p.run(&broken, PASS_BOTH);
        let (code, text) = p.text(&tree, &["test"]);
        assert_eq!(code, 0, "{text}");
        let verdict = p.decide();
        assert_ne!(verdict["verification"], "verified", "late {late}: {verdict:#}");
        assert_eq!(duties(&verdict), ["value missing", "value@base missing"], "late {late}: {verdict:#}");
        refused_merge(&p, &broken);

        let report = affected(&p, &tree, &weak);
        assert_eq!(report["conclusion"], "rejected", "late {late}: {report}");
        assert_eq!(p.decide()["verification"], "rejected");
        refused_merge(&p, &broken);
    }
}

#[test]
fn a_passed_check_of_another_base_counts_for_no_duty_of_main() {
    let (p, work) = mapped_project("observe");
    let mut scoped = map_plan();
    scoped["scope"][0]["paths"].as_array_mut().unwrap().push(json!("app.txt"));
    p.lock(&scoped);
    mapped(&work, "br");
    let other = git(&work, &["rev-parse", "HEAD"]);
    mapped(&work, "bro");
    let broken = build(&work, "broken");
    p.submit(&broken);
    p.run(&broken, PASS_BOTH);
    let report = affected(&p, &work, &other);
    assert_eq!(report["conclusion"], "rejected", "{report}");
    assert!(duties(&p.decide()).contains(&"value@base failed".to_string()));

    let record = p.root.join(".bee/verdict-runs").join(report["run_id"].as_str().unwrap()).join("record.json");
    let mut stored: Value = serde_json::from_slice(&std::fs::read(&record).unwrap()).unwrap();
    stored["planned"].as_array_mut().unwrap().retain(|item| item["state"] == "passed");
    for identity_kept in [true, false] {
        if !identity_kept {
            for item in stored["planned"].as_array_mut().unwrap() {
                item.as_object_mut().unwrap().remove("identity");
            }
        }
        std::fs::write(&record, stored.to_string()).unwrap();
        let verdict = p.show();
        let found = duties(&p.decide());
        assert_eq!(found, ["value passed", "value@base missing"], "identity {identity_kept}: {verdict:#}");
    }
}

#[test]
fn a_main_that_went_on_gives_no_loss_and_a_verdict_stays_after_its_merge() {
    let (p, _) = mapped_project("enforce");
    let (code, text) = p.text(&p.root, &["worktree", "new", "--feature", "demo"]);
    assert_eq!(code, 0, "{text}");
    let tree = p.base.join("repo--wt--demo");
    p.lock(&plan());
    let a = build(&tree, "seed and more");
    std::fs::write(p.root.join("main.txt"), "from main").unwrap();
    mapped(&p.root, "from");
    p.submit(&a);
    p.run(&a, PASS_BOTH);
    let report = affected(&p, &tree, "main");
    assert_eq!(report["conclusion"], "verified", "{report}");
    let verdict = p.decide();
    expect(&verdict, "verified", &[]);
    assert_eq!(verdict["map_gaps"], json!([]), "{verdict:#}");
    let (code, text) = p.text(&tree, &["test"]);
    assert_eq!(code, 0, "{text}");
    let (code, text) = p.text(&p.root, &["worktree", "merge", "--id", "repo--wt--demo", "--detached", "--no-cleanup"]);
    assert_eq!(code, 0, "{text}");
    git(&p.root, &["merge-base", "--is-ancestor", &a, "main"]);
    expect(&p.show(), "verified", &[]);
    expect(&p.decide(), "verified", &[]);
    assert_eq!(affected(&p, &tree, "main~1")["conclusion"], "verified");
}

#[test]
fn a_build_with_no_trusted_base_is_unverified_and_says_why() {
    let p = Project::new("observe");
    git(&p.root, &["checkout", "-q", "main"]);
    p.lock(&plan());
    let a = build(&p.root, "a");
    p.submit(&a);
    p.run(&a, PASS_BOTH);
    expect(&p.decide(), "unverified", &["target_unreadable"]);
    let report = p.ok(&["report", "--request-id", "req-1"])["report"].as_str().unwrap().to_string();
    assert!(report.contains("worktree") && report.contains("remote-tracking"), "{report}");
    let run = affected(&p, &p.root, "HEAD~1");
    assert_eq!(run["conclusion"], "unverified", "{run}");
    assert!(run["reasons"].to_string().contains("target_unreadable: the build is already in main"), "{run}");

    git(&p.root, &["update-ref", "refs/remotes/origin/main", "HEAD~1"]);
    expect(&p.decide(), "verified", &[]);
}

fn judged(p: &Project, sha: &str) -> Value {
    p.submit(sha);
    p.run(sha, PASS_BOTH);
    p.decide()
}

#[test]
fn a_detached_main_checkout_is_the_target_at_its_commit() {
    let p = Project::new("observe");
    let work = p.split();
    git(&p.root, &["checkout", "-q", "--detach"]);
    p.lock(&plan());
    let a = build(&work, "a");
    expect(&judged(&p, &a), "verified", &[]);
    git(&p.root, &["checkout", "-q", "--detach", &a]);
    expect(&p.decide(), "verified", &[]);
    let b = build(&p.root, "b");
    expect(&judged(&p, &b), "verified", &[]);
    let c = build(&p.root, "c");
    git(&p.root, &["branch", "-f", "main", &c]);
    expect(&judged(&p, &c), "unverified", &["target_unreadable"]);
}

#[test]
fn a_shallow_clone_without_the_branch_point_is_unverified() {
    let whole = Project::new("observe");
    build(&whole.root, "a");
    git(&whole.root, &["checkout", "-q", "main"]);
    std::fs::write(whole.root.join("other.txt"), "x").unwrap();
    git(&whole.root, &["add", "other.txt"]);
    git(&whole.root, &["commit", "-q", "-m", "main moved"]);
    let source = format!("file://{}", whole.root.display());
    for (depth, verification, wanted) in [("1", "unverified", &["target_unreadable"][..]), ("2", "verified", &[][..])] {
        let p = Project::new("observe");
        let root = p.base.join("shallow");
        git(&p.base, &["clone", "-q", "--depth", depth, "--no-single-branch", &source, root.to_str().unwrap()]);
        std::fs::write(root.join(".bee/onboarding.json"), r#"{"version":1,"completed":true}"#).unwrap();
        let p = Project { root, ..p };
        p.lock(&plan());
        let sha = git(&p.root, &["rev-parse", "origin/work"]);
        expect(&judged(&p, &sha), verification, wanted);
    }
}

#[test]
fn a_pushed_weak_branch_is_no_base_of_the_build() {
    let p = Project::new("observe");
    std::fs::write(p.root.join(".gitignore"), ".bee/*\n!.bee/config.json\n!.bee/onboarding.json\n!.bee/verify/\n").unwrap();
    git(&p.root, &["checkout", "-q", "main"]);
    mapped(&p.root, "seed");
    let remote = p.base.join("remote.git");
    git(&p.base, &["init", "-q", "--bare", remote.to_str().unwrap()]);
    git(&p.root, &["remote", "add", "origin", remote.to_str().unwrap()]);
    git(&p.root, &["push", "-q", "origin", "main"]);
    git(&p.root, &["checkout", "-q", "-b", "x"]);
    mapped(&p.root, "bro");
    git(&p.root, &["push", "-q", "origin", "x"]);
    let weak = git(&p.root, &["rev-parse", "HEAD"]);
    p.lock(&map_plan());
    let broken = build(&p.root, "broken");
    let verdict = judged(&p, &broken);
    let submitted = std::fs::read_to_string(p.root.join(".bee/verdict-events.jsonl")).unwrap();
    let from_main = submitted.contains(&format!("\"trusted_base\":[\"{}\"]", git(&p.root, &["rev-parse", "main"])));
    let report = affected(&p, &p.root, &weak);
    let after = p.decide();
    assert_eq!((from_main, duties(&verdict), report["conclusion"].as_str(), after["verification"].as_str()), (true, vec!["value missing".to_string(), "value@base missing".to_string()], Some("rejected"), Some("rejected")), "{report}");
}

#[test]
fn one_checkout_is_judged_against_the_default_branch_of_the_repository() {
    let p = Project::observed();
    let a = build(&p.root, "a");
    expect(&judged(&p, &a), "verified", &[]);

    let p = Project::new("observe");
    git(&p.root, &["checkout", "-q", "main"]);
    git(&p.root, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    p.lock(&plan());
    let b = build(&p.root, "b");
    expect(&judged(&p, &b), "verified", &[]);
    git(&p.root, &["update-ref", "-d", "refs/remotes/origin/main"]);
    let c = build(&p.root, "c");
    expect(&judged(&p, &c), "unverified", &["target_unreadable"]);

    let p = Project::observed();
    git(&p.root, &["branch", "-m", "main", "trunk"]);
    let d = build(&p.root, "d");
    expect(&judged(&p, &d), "unverified", &["target_unreadable"]);
    git(&p.root, &["update-ref", "refs/remotes/origin/trunk", "trunk"]);
    git(&p.root, &["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/trunk"]);
    expect(&p.decide(), "verified", &[]);
}

#[test]
fn a_base_recorded_on_a_weak_commit_is_joined_with_the_base_of_the_default_branch() {
    let (p, _) = mapped_project("observe");
    git(&p.root, &["checkout", "-q", "-b", "x"]);
    mapped(&p.root, "bro");
    let tree = p.base.join("tree");
    git(&p.root, &["worktree", "add", "-q", "-b", "y", tree.to_str().unwrap()]);
    p.lock(&map_plan());
    let broken = build(&tree, "broken");
    let before = judged(&p, &broken);
    assert_eq!(duties(&before), ["value missing", "value@base missing"], "{before:#}");
    git(&p.root, &["merge", "-q", "--ff-only", "y"]);
    let after = p.decide();
    assert_eq!(duties(&after), ["value missing", "value@base missing"], "{after:#}");
}

fn unpushed_work_of_others(p: &Project) {
    git(&p.root, &["checkout", "-q", "main"]);
    git(&p.root, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    std::fs::write(p.root.join(".gitignore"), ".bee/*\n!.bee/config.json\n!.bee/onboarding.json\n!.bee/verify/\n").unwrap();
    std::fs::write(p.root.join("other.txt"), "theirs").unwrap();
    git(&p.root, &["add", "-A"]);
    git(&p.root, &["commit", "-q", "-m", "their file"]);
    let checks = json!([{"id": "theirs", "method": "command", "run": "cat other.txt", "expect": [{"contains": "theirs"}], "cost": {"secs": 2, "starts": []}}]);
    let block = json!({"paths": ["other.txt"], "behaviors": [{"id": "other", "line": "Other button", "risk": "low", "checks": checks}]});
    let pages = p.root.join(".bee/verify/verify-app/features");
    std::fs::create_dir_all(&pages).unwrap();
    std::fs::write(pages.join("other.md"), format!("# Other\n\n## How to get to it\n\n- Other button\n\n```json bee-map\n{block}\n```\n")).unwrap();
    git(&p.root, &["add", "-A"]);
    git(&p.root, &["commit", "-q", "-m", "their behavior"]);
}

#[test]
fn work_on_main_that_is_not_pushed_is_no_change_of_a_build_on_one_checkout() {
    let p = Project::new("observe");
    unpushed_work_of_others(&p);
    git(&p.root, &["checkout", "-q", "-B", "x"]);
    p.lock(&plan());
    let a = build(&p.root, "a");
    let verdict = judged(&p, &a);
    assert_eq!(duties(&verdict), Vec::<String>::new(), "{verdict:#}");
    expect(&verdict, "verified", &[]);
}

#[test]
fn a_verdict_stays_after_its_merge_while_the_remote_tracking_ref_is_older() {
    let p = Project::new("observe");
    unpushed_work_of_others(&p);
    let work = p.split();
    p.lock(&plan());
    let a = build(&work, "a");
    expect(&judged(&p, &a), "verified", &[]);
    git(&p.root, &["merge", "-q", "--ff-only", "work"]);
    expect(&p.show(), "verified", &[]);
    expect(&p.decide(), "verified", &[]);
}

fn on_x(change: fn(&Path)) -> (Project, PathBuf) {
    let (p, _) = mapped_project("enforce");
    git(&p.root, &["checkout", "-q", "-b", "x"]);
    change(&p.root);
    let (code, text) = p.text(&p.root, &["worktree", "new", "--feature", "demo"]);
    assert_eq!(code, 0, "{text}");
    let tree = p.base.join("repo--wt--demo");
    p.lock(&map_plan());
    (p, tree)
}

fn weak_x() -> (Project, PathBuf) {
    on_x(|root| mapped(root, "bro"))
}

fn right_x() -> (Project, PathBuf) {
    on_x(|root| {
        build(root, "seed on x");
    })
}

fn refused_merge_into_x(p: &Project, head: &str) {
    let before = git(&p.root, &["rev-parse", "x"]);
    let (code, text) = p.text(&p.root, &["worktree", "merge", "--id", "repo--wt--demo", "--detached", "--no-cleanup"]);
    assert_ne!(code, 0, "{text}");
    assert!(text.contains("WORKTREE_MERGE_ACCEPTANCE") && text.contains(head), "{text}");
    assert_eq!(git(&p.root, &["rev-parse", "x"]), before, "{text}");
}

fn proven(p: &Project, tree: &Path, sha: &str) -> (Value, Value) {
    p.submit(sha);
    p.run(sha, PASS_BOTH);
    let (code, text) = p.text(tree, &["test"]);
    assert_eq!(code, 0, "{text}");
    let report = affected(p, tree, "x");
    (report, p.decide())
}

#[test]
fn a_weak_branch_in_the_main_checkout_takes_no_duty_of_the_default_branch_away() {
    let (p, tree) = weak_x();
    let broken = build(&tree, "broken");
    let (report, verdict) = proven(&p, &tree, &broken);
    assert_eq!(report["conclusion"], "rejected", "{report}");
    assert_eq!(verdict["verification"], "rejected", "{verdict:#}");
    assert_eq!(duties(&verdict), ["value passed", "value@base failed"], "{verdict:#}");
    refused_merge_into_x(&p, &broken);
}

#[test]
fn a_right_branch_ahead_of_the_default_branch_can_be_verified() {
    let (p, tree) = right_x();
    let right = build(&tree, "seed and more");
    let (report, verdict) = proven(&p, &tree, &right);
    assert_eq!(report["conclusion"], "verified", "{report}");
    expect(&verdict, "verified", &[]);
    assert_eq!(report["trusted_base"].as_array().unwrap().len(), 2, "{report}");
    let (code, text) = p.text(&p.root, &["worktree", "merge", "--id", "repo--wt--demo", "--detached", "--no-cleanup"]);
    assert_eq!(code, 0, "{text}");
    expect(&p.decide(), "verified", &[]);
}

#[test]
fn without_a_base_of_the_default_branch_the_build_is_unverified_and_names_the_reason() {
    let (p, tree) = right_x();
    git(&p.root, &["branch", "-m", "main", "trunk"]);
    let right = build(&tree, "seed and more");
    let (report, verdict) = proven(&p, &tree, &right);
    assert_eq!(report["conclusion"], "unverified", "{report}");
    assert!(report["reasons"].to_string().contains("target_unreadable: the base of the default branch is missing"), "{report}");
    expect(&verdict, "unverified", &["target_unreadable"]);
    refused_merge_into_x(&p, &right);
}

#[test]
fn a_base_recorded_beside_another_branch_never_stands_for_the_default_branch() {
    let (p, tree) = right_x();
    let right = build(&tree, "seed and more");
    let (_, verdict) = proven(&p, &tree, &right);
    expect(&verdict, "verified", &[]);
    git(&p.root, &["merge", "-q", "--ff-only", "wt/demo"]);
    git(&p.root, &["branch", "-f", "main", &right]);
    expect(&p.decide(), "verified", &[]);
    for file in ["verdict-events.jsonl", "verdicts.jsonl"] {
        let rows: String = p
            .stored(file)
            .lines()
            .map(|line| {
                let mut row: Value = serde_json::from_str(line).unwrap();
                row.as_object_mut().unwrap().remove("default_bases");
                format!("{row}\n")
            })
            .collect();
        std::fs::write(p.root.join(".bee").join(file), rows).unwrap();
    }
    expect(&p.decide(), "unverified", &["target_unreadable"]);
    git(&p.root, &["checkout", "-q", "main"]);
    expect(&p.decide(), "unverified", &["target_unreadable"]);
    expect(&p.decide(), "unverified", &["target_unreadable"]);
}

#[test]
fn a_failed_base_check_that_the_plan_of_the_verdict_defers_still_rejects() {
    let p = Project::new("observe");
    git(&p.root, &["checkout", "-q", "main"]);
    std::fs::write(p.root.join(".gitignore"), ".bee/*\n!.bee/config.json\n!.bee/onboarding.json\n!.bee/verify/\n").unwrap();
    let page = |dir: &Path, checks: &[Value]| {
        let block = json!({"paths": ["app.txt", "extra.txt"], "behaviors": [{"id": "send", "line": "Send button", "risk": "low", "e2e": {"when": ["extra.txt"]}, "checks": checks}]});
        let pages = dir.join(".bee/verify/verify-app/features");
        std::fs::create_dir_all(&pages).unwrap();
        std::fs::write(pages.join("api.md"), format!("# Api\n\n## How to get to it\n\n- Send button\n\n```json bee-map\n{block}\n```\n")).unwrap();
    };
    let value = json!({"id": "value", "method": "e2e", "run": "cat app.txt", "expect": [{"contains": "seed"}], "cost": {"secs": 2, "starts": []}});
    let there = json!({"id": "there", "method": "command", "run": "echo there", "expect": [{"contains": "there"}], "cost": {"secs": 2, "starts": []}});
    page(&p.root, &[value, there.clone()]);
    git(&p.root, &["add", "-A"]);
    git(&p.root, &["commit", "-q", "-m", "map"]);
    let older = git(&p.root, &["rev-parse", "HEAD"]);
    std::fs::write(p.root.join("extra.txt"), "more").unwrap();
    git(&p.root, &["add", "-A"]);
    git(&p.root, &["commit", "-q", "-m", "extra"]);
    let work = p.split();
    let mut scoped = map_plan();
    scoped["scope"][0]["paths"].as_array_mut().unwrap().push(json!("app.txt"));
    p.lock(&scoped);
    page(&work, &[there]);
    git(&work, &["add", "-A"]);
    git(&work, &["commit", "-q", "-m", "drop the value check"]);
    let broken = build(&work, "broken");
    p.submit(&broken);
    p.run(&broken, PASS_BOTH);
    let main = git(&p.root, &["rev-parse", "main"]);
    let fitting = affected(&p, &work, &main);
    let before = p.decide();
    assert_eq!(before["verification"], "unverified", "{fitting}\n{before:#}");

    let report = affected(&p, &work, &older);
    assert_eq!(report["conclusion"], "rejected", "{report}");
    let verdict = p.decide();
    assert_eq!(verdict["verification"], "rejected", "{verdict:#}");
    assert_eq!(duties(&verdict), ["there passed", "value failed"], "{verdict:#}");
}

#[test]
fn a_check_of_the_commit_that_fails_in_a_full_run_rejects() {
    let (p, work) = mapped_project("observe");
    git(&p.root, &["checkout", "-q", "main"]);
    let checks = json!([{"id": "there", "method": "command", "run": "echo there", "expect": [{"contains": "there"}], "cost": {"secs": 2, "starts": []}}, {"id": "whole", "method": "command", "stage": "full", "run": "cat app.txt", "expect": [{"contains": "seed"}], "cost": {"secs": 2, "starts": []}}]);
    let block = json!({"paths": ["app.txt"], "behaviors": [{"id": "send", "line": "Send button", "risk": "low", "checks": checks}]});
    std::fs::write(p.root.join(".bee/verify/verify-app/features/api.md"), format!("# Api\n\n## How to get to it\n\n- Send button\n\n```json bee-map\n{block}\n```\n")).unwrap();
    git(&p.root, &["add", "-A"]);
    git(&p.root, &["commit", "-q", "-m", "a check for full"]);
    let main = git(&p.root, &["rev-parse", "HEAD"]);
    git(&work, &["merge", "-q", "--ff-only", "main"]);
    let mut scoped = map_plan();
    scoped["scope"][0]["paths"].as_array_mut().unwrap().push(json!("app.txt"));
    p.lock(&scoped);
    let broken = build(&work, "broken");
    p.submit(&broken);
    p.run(&broken, PASS_BOTH);
    let fitting = affected(&p, &work, &main);
    let before = p.decide();
    assert_eq!(before["verification"], "verified", "{fitting}\n{before:#}");

    let (_, report) = p.json(p.command(&work, &["verify", "full", "--json", "--fresh"]).output().unwrap(), "verify full");
    assert_eq!(report["conclusion"], "rejected", "{report}");
    let verdict = p.decide();
    assert_eq!(verdict["verification"], "rejected", "{verdict:#}");
    assert_eq!(duties(&verdict), ["there passed", "whole failed"], "{verdict:#}");
}

fn full(p: &Project, dir: &Path) -> Value {
    p.json(p.command(dir, &["verify", "full", "--json", "--fresh"]).output().unwrap(), "verify full").1
}

fn partial_clone(weaker_page: bool) -> (Project, String) {
    let (source, _) = mapped_project("enforce");
    let held = |dir: &Path, word: &str| {
        std::fs::write(dir.join("expected.txt"), format!("{word}\n")).unwrap();
        std::fs::write(dir.join("package.json"), json!({"name": word}).to_string()).unwrap();
        let config = json!({"commands": {"test": "test -f app.txt"}, "uat_stop": "off", "acceptance": {"mode": "enforce"}, "note": word});
        std::fs::write(dir.join(".bee/config.json"), config.to_string()).unwrap();
        let held = if weaker_page { word } else { "seed" };
        let value = json!({"id": "value", "method": "command", "run": "cat app.txt", "expect": [{"contains": held}], "cost": {"secs": 2, "starts": []}});
        let same = json!({"id": "same", "method": "command", "run": "cat expected.txt", "expect": [{"same_as": "expected.txt"}], "cost": {"secs": 2, "starts": []}});
        let block = json!({"paths": ["app.txt"], "behaviors": [{"id": "send", "line": "Send button", "risk": "low", "checks": [value, same]}]});
        std::fs::write(dir.join(".bee/verify/verify-app/features/api.md"), format!("# Api\n\n## How to get to it\n\n- Send button\n\n```json bee-map\n{block}\n```\n")).unwrap();
        git(dir, &["add", "-A"]);
        git(dir, &["commit", "-q", "-m", word]);
    };
    git(&source.root, &["checkout", "-q", "main"]);
    held(&source.root, "seed");
    let main = git(&source.root, &["rev-parse", "HEAD"]);
    git(&source.root, &["checkout", "-q", "-b", "x"]);
    held(&source.root, "bro");
    git(&source.root, &["checkout", "-q", "main"]);
    git(&source.root, &["config", "uploadpack.allowFilter", "true"]);

    let p = Project::new("enforce");
    let root = p.base.join("part");
    let url = format!("file://{}", source.root.display());
    git(&p.base, &["clone", "-q", "--filter=blob:none", "-b", "x", &url, root.to_str().unwrap()]);
    git(&root, &["config", "user.email", "verifier@example.invalid"]);
    git(&root, &["config", "user.name", "verifier"]);
    git(&root, &["branch", "--no-track", "main", "origin/main"]);
    std::fs::write(root.join(".bee/onboarding.json"), r#"{"version":1,"completed":true}"#).unwrap();
    git(&root, &["remote", "set-url", "origin", p.base.join("gone").to_str().unwrap()]);
    let p = Project { root, ..p };
    (p, main)
}

#[test]
fn a_file_of_a_commit_that_git_cannot_read_is_unverified_with_its_name_and_merges_nothing() {
    for (weaker_page, paths) in [(true, &[".bee/verify/verify-app/features/api.md", ".bee/config.json", "package.json"][..]), (false, &["expected.txt", ".bee/config.json", "package.json"][..])] {
        an_unreadable_file_is_unverified(weaker_page, paths);
    }
}

fn an_unreadable_file_is_unverified(weaker_page: bool, paths: &[&str]) {
    let (p, main) = partial_clone(weaker_page);
    let (code, text) = p.text(&p.root, &["worktree", "new", "--feature", "demo"]);
    assert_eq!(code, 0, "{text}");
    let tree = p.base.join("part--wt--demo");
    p.lock(&map_plan());
    let broken = build(&tree, if weaker_page { "broken" } else { "broken seed" });
    p.submit(&broken);
    p.run(&broken, PASS_BOTH);
    let (code, text) = p.text(&tree, &["test"]);
    assert_eq!(code, 0, "{text}");

    let report = affected(&p, &tree, "x");
    let full = full(&p, &tree);
    let verdict = p.decide();
    for (what, said, word) in [("affected", report["reasons"].to_string(), report["conclusion"].as_str()), ("full", full["reasons"].to_string(), full["conclusion"].as_str()), ("verdict", verdict["map_gaps"].to_string(), verdict["verification"].as_str())] {
        assert_eq!(word, Some("unverified"), "{what}: {said}");
        for path in paths {
            assert!(said.contains(&format!("git cannot read {path} at {main}")), "{what} does not name {path}: {said}");
        }
    }
    assert!(reasons(&verdict).contains(&"commit_unreadable"), "{verdict:#}");
    let before = git(&p.root, &["rev-parse", "x"]);
    let (code, text) = p.text(&p.root, &["worktree", "merge", "--id", "part--wt--demo", "--detached", "--no-cleanup"]);
    assert!(code != 0 && text.contains("WORKTREE_MERGE_ACCEPTANCE") && text.contains("commit_unreadable"), "{text}");
    assert_eq!(git(&p.root, &["rev-parse", "x"]), before, "{text}");

    git(&p.root, &["remote", "set-url", "origin", &format!("file://{}", p.base.join("never").display())]);
    assert_eq!(p.show()["verification"], "unverified");
}

#[test]
fn the_git_variables_of_the_caller_and_a_bare_setting_take_no_duty_away() {
    let (p, work) = mapped_project("observe");
    p.lock(&map_plan());
    let broken = build(&work, "broken");
    p.submit(&broken);
    p.run(&broken, PASS_BOTH);
    let plain = p.decide();
    assert_eq!(duties(&plain), ["value missing"], "{plain:#}");
    let bare = p.base.join("bare.git");
    git(&p.base, &["clone", "-q", "--bare", p.root.to_str().unwrap(), bare.to_str().unwrap()]);
    let empty = p.base.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let index = empty.join("index");
    let caller = [("GIT_DIR", &bare), ("GIT_WORK_TREE", &empty), ("GIT_COMMON_DIR", &bare), ("GIT_OBJECT_DIRECTORY", &empty), ("GIT_INDEX_FILE", &index), ("GIT_NAMESPACE", &empty)];
    for (name, value) in caller {
        let args = ["verdict", "decide", "--request-id", "req-1", "--json"];
        let (_, verdict) = p.json(p.command(&p.root, &args).env(name, value).output().unwrap(), name);
        assert_eq!(duties(&verdict), ["value missing"], "{name}: {verdict:#}");
        assert_eq!(verdict["verification"], "unverified", "{name}: {verdict:#}");
    }
    for (name, value) in caller {
        let args = ["verify", "affected", "--json", "--fresh", "--base", "main", "--with-full-tests", "no test map"];
        let (_, report) = p.json(p.command(&work, &args).env(name, value).output().unwrap(), name);
        assert_eq!(report["conclusion"], "rejected", "{name}: {report}");
    }

    let (p, work) = mapped_project("observe");
    p.lock(&map_plan());
    let broken = build(&work, "broken");
    p.submit(&broken);
    p.run(&broken, PASS_BOTH);
    git(&p.root, &["config", "core.bare", "true"]);
    let verdict = p.decide();
    assert_ne!(verdict["verification"], "verified", "{verdict:#}");
    assert_eq!(verdict["release"]["state"], "blocked", "{verdict:#}");
    assert!(reasons(&verdict).contains(&"commit_unreadable"), "{verdict:#}");
}

fn baseline(p: &Project) -> (Value, String) {
    let (_, map) = p.json(p.command(&p.root, &["verify", "map", "--json"]).output().unwrap(), "verify map");
    let (_, due) = p.text(&p.root, &["upkeep", "due"]);
    (map["baseline"].clone(), due)
}

#[test]
fn a_full_run_on_a_commit_of_the_default_branch_is_verified_gives_the_baseline_and_proves_no_verdict() {
    for remote in [false, true] {
        let (p, _) = mapped_project("observe");
        git(&p.root, &["checkout", "-q", "main"]);
        if remote {
            git(&p.root, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
        }
        std::fs::create_dir_all(p.root.join(".bee/verify/verify-app")).unwrap();
        std::fs::write(p.root.join(".bee/verify/verify-app/SKILL.md"), "---\nname: verify-app\n---\n").unwrap();
        git(&p.root, &["add", "-A"]);
        git(&p.root, &["commit", "-q", "-m", "a driver"]);
        if remote {
            git(&p.root, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
        }
        let (_, due) = baseline(&p);
        assert!(due.contains("never_run"), "{due}");
        let head = git(&p.root, &["rev-parse", "HEAD"]);
        let report = full(&p, &p.root);
        assert_eq!(report["conclusion"], "verified", "remote {remote}: {report}");
        assert!(!report["reasons"].to_string().contains("target_unreadable"), "{report}");
        let (base, due) = baseline(&p);
        assert_eq!((base["source"].as_str(), base["commit"].as_str()), (Some("record"), Some(head.as_str())), "{base}");
        assert!(!due.contains("never_run"), "{due}");
        p.lock(&map_plan());
        p.submit(&head);
        p.run(&head, PASS_BOTH);
        let verdict = p.decide();
        expect(&verdict, "unverified", &["target_unreadable"]);
        assert_eq!(affected(&p, &p.root, "HEAD~1")["conclusion"], "unverified");

        git(&p.root, &["checkout", "-q", "-b", "next"]);
        let ahead = build(&p.root, "seed ahead");
        p.submit(&ahead);
        p.run(&ahead, PASS_BOTH);
        let report = full(&p, &p.root);
        assert_eq!(report["conclusion"], "verified", "remote {remote}: {report}");
        assert!(!report["trusted_base"].as_array().unwrap().is_empty(), "{report}");
        let verdict = p.decide();
        expect(&verdict, "unverified", &["duty_missing"]);
    }
    let (p, _) = mapped_project("observe");
    git(&p.root, &["branch", "-m", "main", "trunk"]);
    let report = full(&p, &p.root);
    assert_eq!(report["conclusion"], "unverified", "{report}");
    assert!(report["reasons"].to_string().contains("target_unreadable"), "{report}");
}

fn merged_into_main(p: &Project) {
    git(&p.root, &["checkout", "-q", "main"]);
    git(&p.root, &["merge", "-q", "--ff-only", "work"]);
}

#[test]
fn a_right_verdict_stays_after_its_merge_when_one_checkout_stood_on_a_branch() {
    for remote in [false, true] {
        let p = Project::observed();
        if remote {
            git(&p.root, &["update-ref", "refs/remotes/origin/main", "main"]);
        }
        let a = build(&p.root, "a");
        expect(&judged(&p, &a), "verified", &[]);
        let stored = p.stored("verdict-events.jsonl");
        assert!(stored.contains("\"default_bases\":{\"main\":["), "{stored}");
        merged_into_main(&p);
        if remote {
            git(&p.root, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
        }
        expect(&p.show(), "verified", &[]);
        expect(&p.decide(), "verified", &[]);
        git(&p.root, &["checkout", "-q", "work"]);
        expect(&p.decide(), "verified", &[]);
    }
}

#[test]
fn a_right_verdict_stays_after_bee_merges_it_when_the_submit_stood_on_a_branch() {
    let (p, tree) = right_x();
    let right = build(&tree, "seed and more");
    let (_, verdict) = proven(&p, &tree, &right);
    expect(&verdict, "verified", &[]);
    git(&p.root, &["checkout", "-q", "main"]);
    let (code, text) = p.text(&p.root, &["worktree", "merge", "--id", "repo--wt--demo", "--detached", "--no-cleanup"]);
    assert_eq!(code, 0, "{text}");
    git(&p.root, &["merge-base", "--is-ancestor", &right, "main"]);
    expect(&p.show(), "verified", &[]);
    expect(&p.decide(), "verified", &[]);
}

#[test]
fn a_broken_build_gains_nothing_from_the_stored_base_after_its_merge() {
    let (p, work) = mapped_project("observe");
    p.lock(&map_plan());
    let broken = build(&work, "broken");
    p.submit(&broken);
    p.run(&broken, PASS_BOTH);
    assert_eq!(affected(&p, &work, "main")["conclusion"], "rejected");
    assert_eq!(p.decide()["verification"], "rejected");
    merged_into_main(&p);
    let verdict = p.decide();
    assert_eq!(verdict["verification"], "rejected", "{verdict:#}");
}

#[test]
fn with_both_main_and_master_and_no_remote_head_the_bases_of_both_hold() {
    let (p, _) = mapped_project("observe");
    git(&p.root, &["checkout", "-q", "main"]);
    git(&p.root, &["branch", "-m", "main", "master"]);
    git(&p.root, &["checkout", "-q", "-b", "x"]);
    mapped(&p.root, "bro");
    git(&p.root, &["branch", "main"]);
    p.lock(&map_plan());
    let broken = build(&p.root, "broken");
    p.submit(&broken);
    p.run(&broken, PASS_BOTH);
    let report = affected(&p, &p.root, "HEAD~1");
    assert_eq!(report["conclusion"], "rejected", "{report}");
    assert_eq!(p.decide()["verification"], "rejected");
}

#[test]
fn the_way_out_that_the_text_names_for_work_on_the_default_branch_works() {
    let p = Project::new("observe");
    git(&p.root, &["checkout", "-q", "main"]);
    p.lock(&plan());
    let a = build(&p.root, "a");
    expect(&judged(&p, &a), "unverified", &["target_unreadable"]);
    let said = affected(&p, &p.root, "HEAD~1")["reasons"].to_string();
    let report = p.ok(&["report", "--request-id", "req-1"])["report"].as_str().unwrap().to_string();
    for text in [&said, &report] {
        assert!(text.contains("a second submit of the same build stores nothing") && text.contains("new commit"), "{text}");
    }
    git(&p.root, &["checkout", "-q", "-b", "next"]);
    let b = build(&p.root, "b");
    expect(&judged(&p, &b), "verified", &[]);
}

#[test]
fn a_plan_base_that_holds_the_build_is_no_file_that_git_cannot_read() {
    let (p, work) = mapped_project("observe");
    let built = build(&work, "seed and more");
    git(&p.root, &["merge", "-q", "--ff-only", "work"]);
    p.lock(&map_plan());
    let verdict = judged(&p, &built);
    expect(&verdict, "unverified", &["scope_unreadable"]);
    assert!(!reasons(&verdict).contains(&"commit_unreadable"), "{verdict:#}");
}
