#![cfg(unix)]

use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct Project {
    _tmp: tempfile::TempDir,
    root: PathBuf,
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").args(args).current_dir(dir).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

fn page(block: &Value) -> String {
    format!("# Feature\n\n## How to get to it\n\n- Approve button\n\n```json bee-map\n{block}\n```\n")
}

fn check(id: &str, run: &str) -> Value {
    json!({"id": id, "method": "command", "run": run, "expect": [{"contains": "ok"}], "cost": {"secs": 2, "starts": []}})
}

fn approve(checks: Vec<Value>) -> Value {
    json!({
        "paths": ["packages/ui/**"],
        "depends_on": ["shared/rules.txt"],
        "behaviors": [{"id": "list", "line": "Approve button", "criteria": ["AC-01"], "result": "stored", "risk": "high", "checks": checks}]
    })
}

impl Project {
    fn new() -> Project {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap().join("repo");
        let project = Project { _tmp: tmp, root };
        project.write(".bee/onboarding.json", r#"{"version":1,"completed":true}"#);
        project.write(".bee/config.json", "{}");
        project.write(".gitignore", ".bee/*\n!.bee/config.json\n!.bee/onboarding.json\n!.bee/verify/\n");
        for (name, needs) in [("perm", ""), ("core", "@x/perm"), ("ui", "@x/core")] {
            let deps = if needs.is_empty() { json!({}) } else { json!({needs: "*"}) };
            project.write(&format!("packages/{name}/package.json"), &json!({"name": format!("@x/{name}"), "dependencies": deps}).to_string());
            project.write(&format!("packages/{name}/index.js"), "export default 1\n");
        }
        project.write("shared/rules.txt", "rules\n");
        git(&project.root, &["init", "-q", "-b", "main"]);
        git(&project.root, &["config", "user.email", "t@example.com"]);
        git(&project.root, &["config", "user.name", "t"]);
        project
    }

    fn write(&self, path: &str, text: &str) {
        let full = self.root.join(path);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, text).unwrap();
    }

    fn map(&self, block: &Value) {
        self.write(".bee/verify/verify-app/features/approve.md", &page(block));
    }

    fn commit(&self) {
        git(&self.root, &["add", "-A"]);
        git(&self.root, &["commit", "-q", "--allow-empty", "-m", "step"]);
    }

    fn branch(&self) {
        self.commit();
        git(&self.root, &["checkout", "-q", "-b", "work"]);
        git(&self.root, &["update-ref", "refs/remotes/origin/work", "HEAD"]);
    }

    fn bee(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_bee"))
            .args(args)
            .current_dir(&self.root)
            .env("HOME", self.root.parent().unwrap())
            .env("BEEHIVE_CONFIG_DIR", self.root.parent().unwrap().join("config"))
            .output()
            .unwrap()
    }

    fn plan(&self, args: &[&str]) -> Value {
        let out = self.bee(&[&["verify", "impact", "--json"], args].concat());
        assert!(out.status.success(), "{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        serde_json::from_slice(&out.stdout).unwrap()
    }

    fn tree(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        let mut out = BTreeMap::new();
        let mut open = vec![self.root.clone()];
        while let Some(dir) = open.pop() {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.file_name().is_some_and(|n| n == ".git") {
                    continue;
                }
                if path.is_dir() {
                    out.insert(path.clone(), Vec::new());
                    open.push(path);
                } else {
                    out.insert(path.clone(), std::fs::read(&path).unwrap());
                }
            }
        }
        out
    }
}

fn names(plan: &Value, list: &str) -> Vec<String> {
    plan[list]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| format!("{} {}", i["check"].as_str().unwrap(), i["reason"].as_str().unwrap_or("-")))
        .collect()
}

fn gaps(plan: &Value) -> Vec<String> {
    plan["map"]["gaps"].as_array().unwrap().iter().map(|g| g["kind"].as_str().unwrap().to_string()).collect()
}

#[test]
fn each_hit_names_its_reason_and_each_check_is_selected_or_deferred() {
    let project = Project::new();
    let mut slow = check("slow", "true");
    slow["cost"]["secs"] = json!(29);
    let mut e2e = check("journey", "true");
    e2e["method"] = json!("e2e");
    project.map(&approve(vec![check("cheap", "echo ok"), slow, e2e]));
    project.branch();

    for (file, hit) in [("packages/ui/index.js", "direct"), ("shared/rules.txt", "dependency"), ("packages/perm/index.js", "consumer")] {
        let plan = project.plan(&["--files", file]);
        assert_eq!(plan["planned"][0]["why"]["hit"], hit, "{plan}");
        assert_eq!(names(&plan, "planned"), ["cheap -"]);
        assert_eq!(names(&plan, "deferred"), ["journey needs_e2e", "slow over_budget"]);
        assert!(gaps(&plan).is_empty(), "{plan}");
    }
    let plan = project.plan(&["--files", "packages/perm/index.js"]);
    assert_eq!(plan["planned"][0]["why"]["packages"], json!(["@x/perm", "@x/core", "@x/ui"]));

    let affected = project.plan(&["--stage", "affected", "--files", "packages/ui/index.js"]);
    assert_eq!(names(&affected, "planned"), ["cheap -", "slow -", "journey -"]);
    let affected = project.plan(&["--stage", "affected", "--files", "shared/rules.txt"]);
    assert_eq!(names(&affected, "deferred"), ["journey e2e_not_needed"]);

    git(&project.root, &["mv", "packages/perm/index.js", "packages/perm/moved.js"]);
    project.commit();
    assert_eq!(project.plan(&["--stage", "affected"])["planned"][0]["why"]["hit"], "consumer");
    git(&project.root, &["rm", "-q", "packages/perm/moved.js"]);
    project.commit();
    assert_eq!(project.plan(&[])["planned"][0]["why"]["hit"], "consumer");
}

#[test]
fn a_cheap_name_that_starts_a_stack_two_levels_down_is_not_selected() {
    let project = Project::new();
    project.write("package.json", r#"{"name":"app","scripts":{"list":"sh scripts/list.sh"}}"#);
    project.write("scripts/list.sh", "#!/bin/sh\nnode scripts/seed.js\n");
    project.write("scripts/seed.js", "const { execFileSync } = require('child_process')\nexecFileSync('docker', ['compose', 'up', '-d'])\n");
    project.map(&approve(vec![check("list", "npm run list")]));
    project.branch();

    let plan = project.plan(&["--files", "packages/ui/index.js"]);
    assert!(names(&plan, "planned").is_empty(), "{plan}");
    assert_eq!(names(&plan, "deferred"), ["list cost_contradicted"]);
    assert_eq!(plan["deferred"][0]["cost"]["basis"], "contradicted: scripts/seed.js:2 starts stack");
}

#[test]
fn a_wrapper_a_flag_or_a_line_break_does_not_hide_an_expensive_start() {
    let project = Project::new();
    project.write("scripts/e2e.sh", "#!/bin/sh\ndocker compose \\\n  up -d\n");
    let runs = [
        "npx jest",
        "python -m pytest",
        "timeout 60 ./scripts/e2e.sh",
        "npm -w @x/ui ci",
        "docker compose --env-file .env up -d",
        "cargo test --manifest-path packages/x/Cargo.toml",
    ];
    let checks = runs
        .iter()
        .enumerate()
        .map(|(i, run)| {
            let mut one = check(&format!("c{i}"), run);
            one["cost"]["starts"] = json!(["build"]);
            one
        })
        .collect();
    project.map(&approve(checks));
    project.branch();

    let plan = project.plan(&["--files", "packages/ui/index.js"]);
    assert!(names(&plan, "planned").is_empty(), "{plan}");
    assert!(names(&plan, "deferred").iter().all(|line| line.ends_with("cost_contradicted")), "{plan}");
}

#[test]
fn a_removed_behavior_does_not_cover_a_file_it_only_depended_on() {
    let project = Project::new();
    project.map(&approve(vec![check("cheap", "echo ok")]));
    project.branch();
    git(&project.root, &["rm", "-q", "-r", "packages/ui", ".bee/verify/verify-app/features/approve.md"]);
    project.write("packages/perm/index.js", "export default 2\n");
    project.commit();

    let plan = project.plan(&["--stage", "affected"]);
    let unmapped: Vec<&str> = plan["map"]["gaps"].as_array().unwrap().iter().filter(|g| g["kind"] == "unmapped").filter_map(|g| g["file"].as_str()).collect();
    assert_eq!(unmapped, ["packages/perm/index.js"], "{plan}");
}

#[test]
fn a_missing_map_an_invalid_block_and_an_unmapped_file_are_named_gaps() {
    let project = Project::new();
    project.branch();
    let none = project.plan(&["--files", "packages/ui/index.js"]);
    assert_eq!(none["map"]["state"], "missing");
    assert_eq!(gaps(&none), ["map_missing", "unmapped"]);

    project.map(&json!({"behaviors": [{"id": "a", "surprise": true}]}));
    let invalid = project.plan(&["--files", "packages/ui/index.js"]);
    assert_eq!(gaps(&invalid), ["map_missing", "page_invalid", "unmapped"]);

    project.map(&approve(vec![check("cheap", "echo ok")]));
    let unmapped = project.plan(&["--files", "tools/new.js"]);
    assert_eq!(gaps(&unmapped), ["unmapped"]);
    assert_eq!(unmapped["map"]["gaps"][0]["file"], "tools/new.js");

    project.write(".bee/config.json", r#"{"verify":{"budgets":{}}}"#);
    assert_eq!(project.bee(&["verify", "impact", "--files", "tools/new.js"]).status.code(), Some(2));
}

#[test]
fn a_weaker_map_in_the_same_change_keeps_the_duty_of_the_base() {
    let project = Project::new();
    project.map(&approve(vec![check("value", "echo ok"), check("text", "echo ok text")]));
    project.branch();
    let mut weaker = check("value", "echo ok");
    weaker["expect"] = json!([{"exit": 0}]);
    project.map(&approve(vec![weaker]));
    project.write("packages/ui/index.js", "export default 2\n");
    project.commit();

    let plan = project.plan(&["--stage", "affected"]);
    assert_eq!(names(&plan, "planned"), ["value -", "value@base -", "text -"]);
    assert_eq!(gaps(&plan), ["map_weakened", "map_weakened"]);

    project.map(&approve(vec![check("value", "echo ok"), check("text", "echo ok text"), check("more", "echo ok more")]));
    project.commit();
    let added = project.plan(&["--stage", "affected"]);
    assert!(gaps(&added).is_empty(), "{added}");
    assert_eq!(names(&added, "planned"), ["value -", "text -", "more -"]);
}

#[test]
fn impact_and_upkeep_write_nothing() {
    let project = Project::new();
    project.map(&approve(vec![check("cheap", "echo ok")]));
    project.branch();
    project.write("packages/ui/index.js", "export default 3\n");
    let before = project.tree();

    project.plan(&[]);
    let upkeep = project.bee(&["verify", "upkeep", "--json"]);
    let report: Value = serde_json::from_slice(&upkeep.stdout).unwrap();
    assert_eq!(report["conclusion"], "clean", "{report}");
    assert_eq!(upkeep.status.code(), Some(0));
    assert_eq!(before, project.tree());

    project.write(".bee/verdict-runs/run-1/record.json", r#"{"schema":"bee-verify/1","stage":"full","conclusion":"rejected"}"#);
    assert_eq!(project.bee(&["verify", "upkeep"]).status.code(), Some(1));
}

impl Project {
    fn verify(&self, args: &[&str]) -> (Value, i32) {
        let out = self.command(args).output().unwrap();
        let report = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)));
        (report, out.status.code().unwrap())
    }

    fn command(&self, args: &[&str]) -> Command {
        let outside = self.root.parent().unwrap();
        std::fs::create_dir_all(outside.join("tmp")).unwrap();
        let path = format!("{}:{}", outside.join("bin").display(), std::env::var("PATH").unwrap());
        let mut command = Command::new(env!("CARGO_BIN_EXE_bee"));
        command
            .arg("verify")
            .args(args)
            .arg("--json")
            .current_dir(&self.root)
            .env("HOME", outside)
            .env("TMPDIR", outside.join("tmp"))
            .env("PATH", path)
            .env("BEEHIVE_CONFIG_DIR", outside.join("config"));
        command
    }

    fn starts(&self) -> usize {
        std::fs::read_to_string(self.root.parent().unwrap().join("starts")).unwrap_or_default().lines().count()
    }

    fn scratch_left(&self) -> usize {
        std::fs::read_dir(self.root.parent().unwrap().join("tmp")).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("bee-acceptance-")).count()
    }
}

fn states(report: &Value, list: &str) -> Vec<String> {
    report[list]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| format!("{} {} {}", i["check"].as_str().unwrap(), i["state"].as_str().unwrap(), i["reason"].as_str().unwrap_or("-")))
        .collect()
}

const COUNTED: &str = "echo start >> ../starts; cat list.txt";

fn listing() -> Value {
    let mut one = check("list", COUNTED);
    one["expect"] = json!([{"contains": "w1"}, {"same_as": "expected.txt"}]);
    one
}

fn listed(checks: Vec<Value>) -> Project {
    let project = Project::new();
    project.write("list.txt", "w1 idle\n");
    project.write("expected.txt", "w1 idle\n");
    project.map(&approve(checks));
    project.branch();
    project.write("packages/ui/index.js", "export default 2\n");
    project
}

#[test]
fn quick_judges_the_expectation_and_reuses_only_the_same_content() {
    let mut silent = check("silent", "true");
    silent.as_object_mut().unwrap().remove("expect");
    let mut journey = check("journey", "echo start >> ../starts");
    journey["method"] = json!("e2e");
    let project = listed(vec![listing(), journey]);

    let (first, code) = project.verify(&["quick"]);
    assert_eq!((first["conclusion"].as_str(), code), (Some("local_pass"), 0), "{first}");
    assert_eq!(states(&first, "planned"), ["list passed -"]);
    assert_eq!(states(&first, "deferred"), ["journey deferred needs_e2e"]);
    assert_eq!(project.starts(), 1);

    project.commit();
    let (again, _) = project.verify(&["quick"]);
    assert_eq!(again["planned"][0]["reused_from"], first["run_id"], "{again}");
    assert_eq!(project.starts(), 1);

    project.write("list.txt", "w1 busy\n");
    let (wrong, code) = project.verify(&["quick"]);
    assert_eq!((wrong["conclusion"].as_str(), code), (Some("local_fail"), 1), "{wrong}");
    assert_eq!(states(&wrong, "planned"), ["list failed output_changed"]);
    assert_eq!(project.starts(), 2);

    let quiet = listed(vec![silent]);
    let (unjudged, code) = quiet.verify(&["quick"]);
    assert_eq!((unjudged["conclusion"].as_str(), code), (Some("local_incomplete"), 3), "{unjudged}");
    assert_eq!(states(&unjudged, "planned"), ["silent unjudged no_expectation"]);
    assert_eq!(project.scratch_left(), 0);
}

#[test]
fn affected_names_what_did_not_run_and_does_not_start_a_fallback_suite() {
    let project = listed(vec![listing()]);
    git(&project.root, &["checkout", "-q", "main"]);
    project.write(".bee/config.json", r#"{"commands":{"test":"echo start >> ../starts"}}"#);
    git(&project.root, &["commit", "-q", "-m", "tests", ".bee/config.json"]);
    git(&project.root, &["checkout", "-q", "work"]);
    git(&project.root, &["rebase", "-q", "--autostash", "main"]);
    project.commit();
    project.write("packages/ui/index.js", "export default 3\n");

    let (dirty, code) = project.verify(&["affected", "--base", "main"]);
    assert_eq!((dirty["conclusion"].as_str(), code), (Some("unverified"), 3), "{dirty}");
    assert_eq!(states(&dirty, "planned"), ["list missing dirty_candidate"]);
    assert_eq!(project.starts(), 0);

    project.commit();

    let (missing, code) = project.verify(&["affected", "--base", "main"]);
    assert_eq!((missing["conclusion"].as_str(), code), (Some("unverified"), 3), "{missing}");
    assert_eq!(states(&missing, "missing"), ["tests missing full_suite_not_requested"]);
    assert_eq!(project.starts(), 1);

    let (asked, code) = project.verify(&["affected", "--base", "main", "--with-full-tests", "no map"]);
    assert_eq!((asked["conclusion"].as_str(), code), (Some("verified"), 0), "{asked}");
    assert_eq!(project.starts(), 2);

    project.write("list.txt", "w2\n");
    project.commit();
    let (wrong, code) = project.verify(&["affected", "--base", "main"]);
    assert_eq!((wrong["conclusion"].as_str(), code), (Some("rejected"), 1), "{wrong}");
}

#[test]
fn a_stack_that_only_shows_while_it_runs_ends_the_quick_check() {
    let project = listed(vec![check("hidden", "d=dock; ${d}er compose up; echo ok")]);
    let bin = project.root.parent().unwrap().join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("docker"), "#!/bin/sh\nsleep 20\n").unwrap();
    std::fs::set_permissions(bin.join("docker"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();

    let (report, code) = project.verify(&["quick"]);
    if cfg!(target_os = "linux") {
        assert_eq!(states(&report, "planned"), ["hidden missing cost_exceeded"], "{report}");
        assert_eq!(code, 3);
        assert_eq!(report["cost"]["environments"]["stack"], 1);
    }
}

#[test]
fn a_cancel_passes_nothing_and_a_kill_leaves_nothing_after_reclaim() {
    let project = listed(vec![check("slow", "echo start >> ../starts; sleep 20; echo ok")]);
    for (signal, code) in [("-TERM", Some(3)), ("-KILL", None)] {
        let before = project.starts();
        let child = project.command(&["quick"]).stdout(std::process::Stdio::piped()).spawn().unwrap();
        while project.starts() == before {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(Command::new("kill").args([signal, &child.id().to_string()]).status().unwrap().success());
        let out = child.wait_with_output().unwrap();
        assert_eq!(out.status.code(), code);
        if code.is_some() {
            let report: Value = serde_json::from_slice(&out.stdout).unwrap();
            assert_eq!(states(&report, "planned"), ["slow missing cancelled"], "{report}");
        }
    }
    assert_eq!(project.scratch_left(), 1);
    let bait = project.root.parent().unwrap().join("tmp/bee-acceptance-other");
    std::fs::create_dir_all(&bait).unwrap();
    assert!(project.bee(&["verdict", "reclaim"]).status.success());
    assert_eq!(project.scratch_left(), 1);
    assert!(bait.is_dir());
}

fn locked(checked: Value) -> (Project, PathBuf) {
    locked_on(listed(vec![checked]))
}

fn locked_on(project: Project) -> (Project, PathBuf) {
    project.write(".bee/config.json", r#"{"acceptance":{"mode":"observe"}}"#);
    let lines = project.root.parent().unwrap().join("lines");
    git(&project.root, &["checkout", "-q", "main"]);
    project.write(
        "journeys/replay.sh",
        &format!("printf 'seen\\n' > \"$BEE_ACCEPTANCE_EVIDENCE/note.txt\"\ncat '{}' >> \"$BEE_ACCEPTANCE_RESULTS\"\n", lines.display()),
    );
    let plan = json!({
        "schema": "bee-acceptance-plan/1", "request_id": "req-1", "project": "sample", "goal_id": "g", "task_id": "t", "feature": "approve",
        "profile": "code", "goal": "the list is right", "author": "verifier", "uat_required": false,
        "criteria": [{"criterion_id": "AC-01", "text": "the list is right", "required": true, "evidence_kind": "e2e", "cases": ["one"]}],
        "scope": [{"feature": "approve", "paths": ["packages/ui/**", ".bee/verify/**"], "entry_points": [{"id": "list", "line": "Approve button", "cases": ["one"]}]}],
        "harness": ["journeys"],
        "journeys": [{"id": "J1", "command": "sh journeys/replay.sh", "covers": ["AC-01"], "timeout_secs": 60}],
    });
    std::fs::write(project.root.parent().unwrap().join("plan.json"), plan.to_string()).unwrap();
    git(&project.root, &["add", "journeys"]);
    git(&project.root, &["commit", "-q", "-m", "harness", "journeys"]);
    git(&project.root, &["checkout", "-q", "work"]);
    git(&project.root, &["rebase", "-q", "--autostash", "main"]);
    git(&project.root, &["update-ref", "refs/remotes/origin/work", "HEAD"]);
    project.commit();
    let locked = project.bee(&["verdict", "plan", "lock", "--file", "../plan.json"]);
    assert!(locked.status.success(), "{}{}", String::from_utf8_lossy(&locked.stdout), String::from_utf8_lossy(&locked.stderr));

    (project, lines)
}

#[test]
fn a_duty_with_verdict_cases_runs_once_and_the_conclusion_is_the_lower_one() {
    let (project, lines) = locked(listing());
    for (outcome, conclusion, state, code) in [("pass", "verified", "list passed -", 0), ("fail", "rejected", "list failed verdict_case_failed", 1)] {
        let line = json!({"case": "one", "outcome": outcome, "expected": "a", "actual": outcome, "evidence": ["note.txt"], "reproduce": "sh journeys/replay.sh"});
        std::fs::write(&lines, format!("{line}\n")).unwrap();
        project.write("packages/ui/index.js", &format!("export default '{outcome}'\n"));
        project.commit();
        let (report, exit) = project.verify(&["affected", "--base", "main", "--request-id", "req-1"]);
        assert_eq!((report["conclusion"].as_str(), exit), (Some(conclusion), code), "{report}");
        assert_eq!(states(&report, "planned"), [state]);
        assert_eq!(project.starts(), 0);
    }
}

#[test]
fn no_name_and_no_stored_record_approves_a_map_change_for_the_verdict() {
    let shape = |word: &str| {
        let mut one = check("list", &format!("grep '{word}' packages/ui/index.js"));
        one["expect"] = json!([{"contains": "default"}]);
        one
    };
    let (project, lines) = locked(shape("default 2"));
    let line = json!({"case": "one", "outcome": "pass", "expected": "a", "actual": "a", "evidence": ["note.txt"], "reproduce": "sh journeys/replay.sh"});
    std::fs::write(lines, format!("{line}\n")).unwrap();
    project.write("packages/ui/index.js", "export default 3\n");
    project.map(&approve(vec![shape("default 3")]));
    project.commit();
    let verdict = |args: &[&str]| -> Value {
        let out = project.bee(&[&["verdict"], args, &["--request-id", "req-1", "--json"]].concat());
        serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
    };
    verdict(&["submit", "--revision", "HEAD", "--worker", "builder"]);
    verdict(&["run"]);
    let held = verdict(&["decide"]);
    assert_eq!((held["verification"].as_str(), &held["reasons"]), (Some("unverified"), &json!(["map_gap"])), "{held}");

    let affected = ["affected", "--base", "main"];
    assert_eq!(project.verify(&affected).0["conclusion"], "rejected");
    let refused = |named: &str| {
        let refused = verdict(&["decide"]);
        assert_eq!((refused["verification"].as_str(), &refused["reasons"]), (Some("rejected"), &json!(["duty_failed", "map_gap"])), "{named}: {refused}");
        assert!(refused.get("map_approval").is_none(), "{refused}");
    };
    for name in ["Verifier", "builder", "Nobody Atall", "owner"] {
        let (report, _) = project.verify(&[&affected[..], &["--accept-map-change", "the list shows 3", "--approved-by", name]].concat());
        assert_ne!(report["conclusion"], "verified", "{report}");
        refused(name);
    }

    let (report, _) = project.verify(&affected);
    let record = project.root.join(".bee/verdict-runs").join(report["run_id"].as_str().unwrap()).join("record.json");
    let mut stored: Value = serde_json::from_slice(&std::fs::read(&record).unwrap()).unwrap();
    stored["map_approval"] = json!({"reason": "made by hand", "approved_by": "owner"});
    std::fs::write(&record, stored.to_string()).unwrap();
    refused("a record in the old form");
}

#[test]
fn a_pass_under_a_self_given_approval_never_clears_the_check_of_the_base() {
    let rows = |word: &str| {
        let mut one = check("rows", &format!("grep '{word}' packages/ui/index.js"));
        one["expect"] = json!([{"contains": "default"}]);
        let mut block = approve(vec![check("list", "echo ok")]);
        let mut other = block["behaviors"][0].clone();
        other["id"] = json!("rows");
        other["line"] = json!("Rows button");
        other["checks"] = json!([one]);
        block["behaviors"].as_array_mut().unwrap().push(other);
        block
    };
    let project = Project::new();
    project.map(&rows("default 2"));
    project.branch();
    project.write("packages/ui/index.js", "export default 2\n");
    let (project, lines) = locked_on(project);
    let line = json!({"case": "one", "outcome": "pass", "expected": "a", "actual": "a", "evidence": ["note.txt"], "reproduce": "sh journeys/replay.sh"});
    std::fs::write(lines, format!("{line}\n")).unwrap();
    project.map(&rows("default 3"));
    project.write("packages/ui/index.js", "export default 3\n");
    project.commit();
    project.write("packages/ui/index.js", "export default 3\nexport const more = 1\n");
    project.commit();
    let verdict = |args: &[&str]| -> Value {
        let out = project.bee(&[&["verdict"], args, &["--request-id", "req-1", "--json"]].concat());
        serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
    };
    verdict(&["submit", "--revision", "HEAD", "--worker", "builder"]);
    verdict(&["run"]);
    let (report, _) = project.verify(&["affected", "--base", "HEAD~1"]);
    assert_eq!(states(&report, "planned"), ["list passed -", "rows passed -", "rows@base failed expected_exit"], "{report}");
    let duties = || -> Vec<String> {
        let decided = verdict(&["decide"]);
        assert_ne!(decided["verification"], "verified", "{decided}");
        decided["duties"].as_array().unwrap().iter().map(|d| format!("{} {}", d["check"].as_str().unwrap(), d["state"].as_str().unwrap())).collect()
    };
    let before = duties();
    assert_eq!(before, ["list cases", "rows passed", "rows@base failed"]);
    let record = project.root.join(".bee/verdict-runs").join(report["run_id"].as_str().unwrap()).join("record.json");
    let mut stored: Value = serde_json::from_slice(&std::fs::read(&record).unwrap()).unwrap();
    stored["map_approval"] = json!({"reason": "made by hand", "approved_by": "owner"});
    std::fs::write(&record, stored.to_string()).unwrap();
    assert_eq!(duties(), before);
}

#[test]
fn full_drives_the_pages_with_no_block_and_upkeep_reads_its_failure() {
    let project = listed(vec![listing()]);
    project.write(".bee/verify/verify-app/features/bare.md", "# Bare\n");
    project.write(".bee/verify/verify-app/control-app", "#!/bin/sh\necho \"$@\"\nexit 4\n");
    let script = project.root.join(".bee/verify/verify-app/control-app");
    std::fs::set_permissions(script, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    project.commit();

    let (report, code) = project.verify(&["full"]);
    assert_eq!((report["conclusion"].as_str(), code), (Some("rejected"), 1), "{report}");
    assert_eq!(states(&report, "planned"), ["list passed -", "drive-full failed expected_exit"]);
    assert_eq!(project.verify(&["upkeep"]).1, 1);
    assert_eq!(project.bee(&["verify", "affected"]).status.code(), Some(2));
    assert_eq!(project.bee(&["verify", "quick", "--check", "approve/list"]).status.code(), Some(2));
    let twice = ["verify", "quick", "--check", "approve/list", "--check", "approve/list", "--reason", "r"];
    assert_eq!(project.bee(&twice).status.code(), Some(2));
    assert!(report["limits"].as_array().unwrap().iter().any(|l| l.as_str().unwrap().contains("leaves the group")), "{report}");
}

#[test]
fn an_uncommitted_config_or_map_file_makes_the_candidate_dirty() {
    for path in [".bee/config.json", ".bee/verify/verify-app/note.txt"] {
        let project = listed(vec![listing()]);
        project.commit();
        project.write(path, r#"{"commands":{"test":"true"}}"#);
        let (report, code) = project.verify(&["affected", "--base", "main"]);
        assert_eq!((report["conclusion"].as_str(), code), (Some("unverified"), 3), "{report}");
        assert_eq!(states(&report, "planned"), ["list missing dirty_candidate"]);
        assert_eq!(project.starts(), 0);
    }
}

#[test]
fn impact_and_affected_select_the_same_tests_in_a_subfolder_project() {
    let project = Project::new();
    let app = "services/app";
    project.write(&format!("{app}/.bee/onboarding.json"), r#"{"version":1,"completed":true}"#);
    let config = json!({"commands": {"test": "true"}, "test_impact": {"rules": [{"paths": ["lib/**"], "commands": ["echo unit"]}]}});
    project.write(&format!("{app}/.bee/config.json"), &config.to_string());
    project.write(&format!("{app}/lib/list.js"), "export default 1\n");
    project.branch();
    project.write(&format!("{app}/lib/list.js"), "export default 2\n");
    project.commit();

    let tests = |args: &[&str]| {
        let out = project.command(args).current_dir(project.root.join(app)).output().unwrap();
        let report: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&out.stderr)));
        (report["tests"]["selection"].clone(), report["tests"]["commands"].clone(), report["tests"]["reason"].clone())
    };
    let ran = tests(&["affected", "--base", "main"]);
    assert_eq!(ran.2, "no test_impact rule matches: services/app/lib/list.js");
    assert_eq!(tests(&["impact", "--stage", "affected", "--base", "main"]), ran);
    assert_eq!(tests(&["impact", "--stage", "affected", "--base", "main", "--files", "lib/list.js"]), ran);
}
