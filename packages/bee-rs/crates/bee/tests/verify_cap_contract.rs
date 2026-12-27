#![cfg(unix)]

use serde_json::{json, Value};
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

fn text(out: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr))
}

fn check(id: &str) -> Value {
    json!({"id": id, "method": "command", "run": format!("cat src/{id}.txt"), "expect": [{"contains": "ok"}], "observe": format!("{id} prints ok"), "cost": {"secs": 1, "starts": []}})
}

fn map(checks: Vec<Value>) -> Value {
    json!({"paths": ["src/**"], "behaviors": [{"id": "list", "checks": checks}]})
}

fn cell(id: &str, role: &str, files: &[&str], verify: &str) -> Value {
    json!({"id": id, "feature": "fx", "title": "t", "lane": "tiny", "role": role, "action": "do it", "verify": verify, "files": files, "must_haves": {"truths": ["t"]}, "deps": [], "affects_skills": [], "affects_specs": []})
}

impl Project {
    fn new(block: Option<Value>) -> Project {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap().join("repo");
        let project = Project { _tmp: tmp, root };
        project.write(".bee/onboarding.json", r#"{"version":1,"completed":true}"#);
        project.write(".bee/config.json", r#"{"commands":{"test":"run-the-whole-suite"}}"#);
        project.write(".gitignore", ".bee/*\n!.bee/config.json\n!.bee/onboarding.json\n!.bee/verify/\n");
        project.write(".bee/state.json", &json!({"phase": "swarming", "feature": "fx", "approved_gates": {"context": true, "shape": true, "execution": true, "review": false}}).to_string());
        project.write("src/a.js", "export default 1\n");
        if let Some(block) = block {
            project.write(".bee/verify/verify-app/features/approve.md", &format!("# Approve\n\n## How to get to it\n\n- Button\n\n```json bee-map\n{block}\n```\n"));
        }
        git(&project.root, &["init", "-q", "-b", "main"]);
        git(&project.root, &["config", "user.email", "t@example.com"]);
        git(&project.root, &["config", "user.name", "t"]);
        project.commit();
        git(&project.root, &["checkout", "-q", "-b", "work"]);
        let out = project.bee(&["state", "route", "--set", "--class", "feature", "--lane", "tiny", "--flags", "", "--files", "1"]);
        assert!(out.status.success(), "{}", text(&out));
        project
    }

    fn write(&self, path: &str, content: &str) {
        let full = self.root.join(path);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, content).unwrap();
    }

    fn commit(&self) {
        git(&self.root, &["add", "-A"]);
        git(&self.root, &["commit", "-q", "--allow-empty", "-m", "step"]);
    }

    fn bee(&self, args: &[&str]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_bee"));
        for (key, _) in std::env::vars() {
            if key.starts_with("BEE_") || key.starts_with("HERDR_") || key == "TMUX" {
                command.env_remove(key);
            }
        }
        command
            .args(args)
            .current_dir(&self.root)
            .env("HOME", self.root.parent().unwrap())
            .env("BEEHIVE_CONFIG_DIR", self.root.parent().unwrap().join("config"))
            .output()
            .unwrap()
    }

    fn add(&self, cell: &Value) {
        let id = cell["id"].as_str().unwrap();
        self.write(&format!(".bee/tmp/{id}.json"), &cell.to_string());
        let out = self.bee(&["cells", "add", "--file", &format!(".bee/tmp/{id}.json")]);
        assert!(out.status.success(), "{}", text(&out));
        let out = self.bee(&["cells", "claim", "--id", id, "--worker", "w1"]);
        assert!(out.status.success(), "{}", text(&out));
    }

    fn prompt(&self, id: &str) -> String {
        let out = self.bee(&["dispatch", "prepare", "--kind", "cell", "--cell", id, "--worker", "w1", "--runtime", "claude", "--json"]);
        assert!(out.status.success(), "{}", text(&out));
        let value: Value = serde_json::from_slice(&out.stdout).unwrap();
        fn find(value: &Value) -> Option<String> {
            match value {
                Value::String(s) if s.contains("Proof rules:") => Some(s.clone()),
                Value::Object(map) => map.values().find_map(find),
                Value::Array(items) => items.iter().find_map(find),
                _ => None,
            }
        }
        find(&value).unwrap_or_else(|| panic!("no prompt in {value}"))
    }

    fn cap(&self, id: &str, proof: &str) -> Output {
        let report = json!({"outcome": "done", "commit": "none", "files": ["src/a.js"], "tests": proof, "deviations": []}).to_string();
        self.bee(&["cells", "cap", "--id", id, "--report", &report, "--files", "src/a.js", "--outcome", "done"])
    }

    fn trace(&self, id: &str) -> Value {
        let out = self.bee(&["cells", "show", "--id", id, "--json"]);
        assert!(out.status.success(), "{}", text(&out));
        serde_json::from_slice::<Value>(&out.stdout).unwrap()["trace"].clone()
    }

    fn record(&self, run_id: &str, conclusion: &str) -> PathBuf {
        let path = format!(".bee/verdict-runs/{run_id}/record.json");
        self.write(&path, &json!({"schema": "bee-verify/1", "stage": "quick", "run_id": run_id, "files": ["src/a.js"], "conclusion": conclusion}).to_string());
        self.root.join(path)
    }

    fn brief(&self, id: &str, extra: &[&str]) -> String {
        let out = self.bee(&[&["herding", "run", "--dry-run", "--json", "--task", "do it", "--cell-id", id, "--agent", "claude"], extra].concat());
        fn find(value: &Value) -> Option<String> {
            match value {
                Value::String(s) if s.contains("standalone executor") => Some(s.clone()),
                Value::Object(map) => map.values().find_map(find),
                Value::Array(items) => items.iter().find_map(find),
                _ => None,
            }
        }
        serde_json::from_slice(&out.stdout).ok().as_ref().and_then(find).unwrap_or_else(|| panic!("no brief in {}", text(&out)))
    }
}

#[test]
fn the_prompt_has_the_stage_of_the_role_and_the_checks_of_the_cell_files() {
    let project = Project::new(Some(map(vec![check("one")])));
    project.add(&cell("fx-1", "code", &["src/a.js"], "true"));
    project.add(&cell("fx-2", "test", &["src/b.js"], "true"));
    project.add(&cell("fx-3", "code", &["docs/x.md"], "true"));

    let code = project.prompt("fx-1");
    assert!(code.contains("Verification plan, stage quick, for the files of this cell:"), "{code}");
    assert!(code.contains("- approve/list/one: `cat src/one.txt` — observe: one prints ok"), "{code}");

    let tester = project.prompt("fx-2");
    assert!(tester.contains("Verification plan, stage affected,"), "{tester}");

    let other = project.prompt("fx-3");
    assert!(other.contains("No check of the feature map covers these files."), "{other}");
    assert!(!other.contains("approve/list/one"), "{other}");
}

#[test]
fn a_deferred_duty_is_named_and_the_block_stops_at_twelve_items() {
    let mut checks: Vec<Value> = (0..14).map(|n| check(&format!("c{n:02}"))).collect();
    checks.push(json!({"id": "crash", "method": "e2e", "run": "playwright test", "expect": [{"contains": "ok"}]}));
    let project = Project::new(Some(map(checks)));
    project.add(&cell("fx-1", "code", &["src/a.js"], "true"));
    let prompt = project.prompt("fx-1");
    assert_eq!(prompt.matches("- approve/list/").count(), 12, "{prompt}");
    assert!(prompt.contains("And 5 more: `bee verify impact --stage quick --files src/a.js`"), "{prompt}");

    let small = Project::new(Some(map(vec![check("one"), json!({"id": "crash", "method": "e2e", "run": "playwright test"})])));
    small.add(&cell("fx-1", "code", &["src/a.js"], "true"));
    let prompt = small.prompt("fx-1");
    assert!(prompt.contains("Left for the verifier:\n- approve/list/crash: needs_e2e"), "{prompt}");
}

#[test]
fn a_project_with_no_map_gets_one_sentence_and_a_cap_that_names_the_gap() {
    let project = Project::new(None);
    project.add(&cell("fx-1", "code", &["src/a.js"], "true"));
    let drafted = project.prompt("fx-1");
    assert!(
        drafted.contains("Verification plan, stage quick, for the files of this cell:\nShow the changed behavior with one cheap real command in this checkout.") && !drafted.contains("map_missing"),
        "{drafted}"
    );
    let mut cleanup = cell("fx-3", "code", &["src/c.js"], "true");
    cleanup["behavior_change"] = json!(false);
    project.add(&cleanup);
    let prompt = project.prompt("fx-3");
    assert!(
        prompt.contains("Verification plan: the project has no feature map data. Show the changed behavior with one cheap real command in this checkout. A script that installs, clones, or starts a stack or a worker, also a `control-* drive` of the verify skill, waits for the tester before the merge; name the gap `map_missing` in your report."),
        "{prompt}"
    );

    project.add(&cell("fx-2", "test", &["src/b.js"], "true"));
    let tester = project.prompt("fx-2");
    assert!(
        tester.contains("Verification plan: the project has no feature map data. As the tester, drive the changed entry points of the project now and name the gap `map_missing` in your report."),
        "{tester}"
    );
    assert!(!tester.contains("waits for the tester"), "{tester}");

    let out = project.cap("fx-3", "true — green:unit — touched a.js");
    assert!(out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("0 open duty(ies) (gap map_missing"), "{}", text(&out));
    let written = project.cap("fx-1", "true — green:unit — touched a.js");
    assert!(written.status.success() && !text(&written).contains("map_missing") && text(&written).contains("no check: fx/t"), "{}", text(&written));
    let verify = project.trace("fx-3")["verify"].clone();
    assert_eq!(verify["acceptance"], "unverified");
    assert_eq!(verify["duties"], json!([]));
    assert!(verify["gap"].as_str().unwrap().starts_with("map_missing"), "{verify}");
}

#[test]
fn a_cell_whose_verify_is_a_control_drive_runs_that_drive_and_no_other() {
    let drive = "bash .bee/verify/verify-app/control-review drive --fast approve";
    let said = format!("The verify command of this cell is its approved proof: run `{drive}` here. Every other script that installs, clones, or starts a stack or a worker, also every other `control-* drive` of the verify skill, waits for the tester before the merge");
    for block in [None, Some(map(vec![check("one")]))] {
        let project = Project::new(block);
        project.add(&cell("fx-1", "code", &["src/a.js"], drive));
        let mut cleanup = cell("fx-2", "code", &["src/c.js"], drive);
        cleanup["behavior_change"] = json!(false);
        project.add(&cleanup);
        for id in ["fx-1", "fx-2"] {
            let prompt = project.prompt(id);
            assert!(prompt.contains(&said), "{prompt}");
            assert!(!prompt.contains("one cheap real command"), "{prompt}");
        }

        let out = project.cap("fx-1", "true — green:unit — touched a.js");
        assert!(!out.status.success() && text(&out).contains("does not match approved cell verify command"), "{}", text(&out));
        assert_eq!(project.trace("fx-1")["capped_at"], Value::Null);
        let out = project.cap("fx-1", &format!("{drive} — green:unit — the approve entry points"));
        assert!(out.status.success(), "{}", text(&out));
    }
}

#[test]
fn a_cell_with_another_verify_command_keeps_the_present_text() {
    let cheap = "Show the changed behavior with one cheap real command in this checkout. A script that installs, clones, or starts a stack or a worker, also a `control-* drive` of the verify skill, waits for the tester before the merge";
    let project = Project::new(None);
    for (id, verify) in [("fx-1", "true"), ("fx-2", "bash .bee/verify/verify-app/control-review doctor"), ("fx-3", "grep -q drive control-review")] {
        project.add(&cell(id, "code", &[&format!("src/{id}.js")], verify));
        let prompt = project.prompt(id);
        assert!(prompt.contains(&format!("for the files of this cell:\n{cheap}.\n")), "{prompt}");
        assert!(!prompt.contains("is its approved proof"), "{prompt}");
    }
}

#[test]
fn a_cap_after_a_green_quick_run_stays_unverified_with_the_open_duties() {
    let project = Project::new(Some(map(vec![check("one"), check("two")])));
    project.add(&cell("fx-1", "code", &["src/a.js"], "true"));
    project.write("src/a.js", "export default 2\n");
    project.commit();
    project.record("q1", "local_pass");

    let out = project.cap("fx-1", "true — green:unit — touched a.js");
    assert!(out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("acceptance unverified, 2 open duty(ies) — bee verify affected"), "{}", text(&out));
    let verify = project.trace("fx-1")["verify"].clone();
    assert_eq!(verify["acceptance"], "unverified");
    assert_eq!(verify["quick"], json!({"run_id": "q1", "conclusion": "local_pass"}));
    assert_eq!(verify["duties"][0]["behavior"], "list");
    assert_eq!(verify["duties"][1]["check"], "two");
    assert!(verify.get("gap").is_none(), "{verify}");
}

#[test]
fn a_live_proof_that_names_a_record_that_is_not_green_is_refused() {
    let project = Project::new(Some(map(vec![check("one")])));
    project.add(&cell("fx-1", "code", &["src/a.js"], "true"));
    for conclusion in ["local_fail", "local_incomplete", "unverified"] {
        let record = project.record("bad", conclusion);
        for proof in [record.clone(), record.parent().unwrap().to_path_buf()] {
            let out = project.cap("fx-1", &format!("true — green:live — approve@Button — {}", proof.display()));
            assert!(!out.status.success(), "{}", text(&out));
            assert!(text(&out).contains(&format!("record with the conclusion {conclusion}")), "{}", text(&out));
        }
        let out = project.cap("fx-1", &format!("true — green:live — seen in {}", record.display()));
        assert!(!out.status.success(), "{}", text(&out));
    }
    let record = project.record("good", "local_pass");
    let out = project.cap("fx-1", &format!("true — green:live — approve@Button — {}", record.display()));
    assert!(out.status.success(), "{}", text(&out));
}

#[test]
fn a_live_proof_that_names_a_record_with_a_self_given_approval_is_refused() {
    let project = Project::new(Some(map(vec![check("one")])));
    project.add(&cell("fx-1", "code", &["src/a.js"], "true"));
    let marks = [("map_approval", json!({"reason": "r", "approved_by": "owner"})), ("reasons", json!(["map_change_accepted: r (approved by owner)"]))];
    for (key, value) in marks {
        for (conclusion, shown) in [("verified", "unverified"), ("local_pass", "unverified"), ("local_fail", "local_fail")] {
            let record = project.record("old", conclusion);
            let mut stored: Value = serde_json::from_slice(&std::fs::read(&record).unwrap()).unwrap();
            stored[key] = value.clone();
            std::fs::write(&record, stored.to_string()).unwrap();
            let out = project.cap("fx-1", &format!("true — green:live — approve@Button — {}", record.display()));
            let said = text(&out);
            assert!(!out.status.success(), "{said}");
            assert!(said.contains(&format!("the conclusion {shown}")), "{said}");
            assert_eq!(said.contains("a claim and no approval"), shown == "unverified", "{said}");
            assert_eq!(said.matches("bee verify affected --base <ref>").count(), usize::from(shown == "unverified"), "{said}");
            assert_eq!(std::fs::read_to_string(&record).unwrap(), stored.to_string());
        }
    }
    let record = project.record("old", "verified");
    let mut stored: Value = serde_json::from_slice(&std::fs::read(&record).unwrap()).unwrap();
    stored["map_approval"] = Value::Null;
    stored["reasons"] = json!(["map_change_claim: r (claimed by owner); the claim is recorded and is no approval"]);
    std::fs::write(&record, stored.to_string()).unwrap();
    let out = project.cap("fx-1", &format!("true — green:live — approve@Button — {}", record.display()));
    assert!(out.status.success(), "{}", text(&out));
}

#[test]
fn a_live_refusal_names_a_fix_with_no_new_run_and_a_run_record_is_a_locator() {
    let project = Project::new(Some(map(vec![check("one")])));
    project.add(&cell("fx-1", "code", &["src/a.js"], "true"));
    let refused = |reason: &str, needle: &str| {
        let out = project.cap("fx-1", &format!("true — green:live — {reason}"));
        let said = text(&out);
        assert!(!out.status.success(), "{said}");
        for part in [needle, "without a new run of the app", "docs/history/<feature>/evidence/", ".bee/verdict-runs/<run_id>/record.json", "green:unit"] {
            assert!(said.contains(part), "{part}: {said}");
        }
        assert!(!said.contains("drive") && !said.contains("control-bee"), "{said}");
    };
    refused("saw ok in the output", "names no evidence locator");
    refused("approve@Button — out/none.txt", "does not exist");
    refused("seen in .bee/verdict-runs/none/record.json", "does not exist");
    project.write(".bee/verdict-runs/other/record.json", "{}");
    refused("seen in .bee/verdict-runs/other/record.json", "not a bee-verify/1 record");

    project.record("bad", "local_fail");
    let out = project.cap("fx-1", "true — green:live — seen in .bee/verdict-runs/bad/record.json");
    assert!(text(&out).contains("record with the conclusion local_fail"), "{}", text(&out));
    assert!(!out.status.success(), "{}", text(&out));

    project.record("good", "local_pass");
    let out = project.cap("fx-1", "true — green:live — seen in .bee/verdict-runs/good/record.json.");
    assert!(out.status.success(), "{}", text(&out));
}

#[test]
fn a_herded_brief_names_the_cell_verify_and_the_verify_commands_of_the_role() {
    let project = Project::new(None);
    project.add(&cell("fx-1", "code", &["src/a.js"], "run-one-test"));
    project.add(&cell("fx-2", "test", &["src/b.js"], "run-one-test"));

    let code = project.brief("fx-1", &[]);
    assert!(code.contains("# Proof command\n\nrun-one-test\n"), "{code}");
    assert!(!code.contains("run-the-whole-suite"), "{code}");
    assert!(code.contains("except `bee herding notify`, `bee principle show`, `bee verify impact` and `bee verify quick`."), "{code}");

    let tester = project.brief("fx-2", &[]);
    assert!(tester.contains("`bee verify quick` and `bee verify affected`."), "{tester}");

    let unknown = project.brief("fx-9", &[]);
    assert!(!unknown.contains("# Proof command"), "{unknown}");
}

fn example_of(prompt: &str) -> String {
    let found = prompt.lines().find_map(|line| line.strip_prefix('`')?.strip_suffix('`').filter(|inner| inner.starts_with("{\"id\"")));
    found.unwrap_or_else(|| panic!("no check example in {prompt}")).to_string()
}

fn offer(checks: Value) -> Value {
    json!({"feature": "list", "paths": ["src/**"], "behaviors": [{"id": "t", "line": "List button", "checks": checks}]})
}

impl Project {
    fn apply(&self, proposal: &Value) -> Output {
        self.write(".bee/tmp/offer.json", &proposal.to_string());
        self.bee(&["verify", "map", "--proposal", ".bee/tmp/offer.json", "--apply", "--json"])
    }

    fn page(&self) -> String {
        std::fs::read_to_string(self.root.join(".bee/verify/verify-app/features/list.md")).unwrap()
    }
}

#[test]
fn the_check_that_the_prompt_shows_is_read_from_a_report_as_it_stands() {
    let project = Project::new(None);
    project.add(&cell("fx-1", "code", &["src/a.js"], "true"));
    project.add(&cell("fx-2", "test", &["src/b.js"], "true"));
    let shown = example_of(&project.prompt("fx-1"));
    assert_eq!(example_of(&project.prompt("fx-2")), shown);
    let check: Value = serde_json::from_str(&shown).unwrap();
    assert!(check["id"].is_string() && check["method"].is_string() && check["run"].is_string() && check["expect"].is_array(), "{shown}");

    let report = json!({"outcome": "done", "commit": "none", "files": ["src/a.js"], "tests": "true — green:unit — touched a.js", "deviations": [], "map": offer(json!([check]))});
    let out = project.bee(&["cells", "cap", "--id", "fx-1", "--report", &report.to_string(), "--files", "src/a.js", "--outcome", "done"]);
    assert!(out.status.success(), "{}", text(&out));
    assert!(project.trace("fx-1")["map"]["pending"].is_null(), "{}", text(&out));
    assert!(project.page().contains(check["run"].as_str().unwrap()), "{}", project.page());
}

#[test]
fn one_expect_object_of_a_proposal_gives_the_page_of_the_list() {
    let pages: Vec<String> = [json!([{"contains": "ok"}]), json!({"contains": "ok"})]
        .into_iter()
        .map(|expect| {
            let project = Project::new(None);
            let out = project.apply(&offer(json!([{"id": "one", "method": "command", "run": "cat src/a.js", "expect": expect}])));
            assert!(out.status.success(), "{}", text(&out));
            project.page()
        })
        .collect();
    assert_eq!(pages[0], pages[1]);
}

#[test]
fn a_refused_check_names_its_field_the_expected_keys_and_the_check_of_the_prompt() {
    let project = Project::new(None);
    project.add(&cell("fx-1", "code", &["src/a.js"], "true"));
    let shown = example_of(&project.prompt("fx-1"));
    let out = project.apply(&offer(json!([{"id": "one", "command": "cat src/a.js"}])));
    let value: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{}", text(&out)));
    assert_eq!((out.status.code(), value["kind"].as_str()), (Some(2), Some("invalid_proposal")), "{value}");
    let said = value.to_string().replace("\\\"", "\"");
    for part in ["behaviors[0].checks[0].command: unknown field `command`", "`run`", shown.as_str()] {
        assert!(said.contains(part), "{part}: {said}");
    }
}

fn every_way(project: &Project, run_id: &str, conclusion: &str) -> Vec<String> {
    let record = project.record(run_id, conclusion);
    let folder = record.parent().unwrap().to_path_buf();
    let inside = format!(".bee/verdict-runs/{run_id}");
    let stored = std::fs::read_to_string(&record).unwrap();
    let copy = format!("evidence/{run_id}.json");
    project.write(&copy, &stored);
    project.write(&format!("evidence/{run_id} copy.json"), &stored);
    let link = project.root.join(format!("evidence/{run_id}.link"));
    if !link.exists() {
        std::os::unix::fs::symlink(&record, &link).unwrap();
    }
    let absolute = project.root.join(&copy);
    vec![
        format!("approve@Button — {}", folder.display()),
        format!("seen in {}", folder.display()),
        format!("approve@Button — {inside}"),
        format!("approve@Button — {inside}/"),
        format!("seen in {}", absolute.display()),
        format!("approve@Button — {copy}"),
        format!("approve@Button — evidence/{run_id} copy.json"),
        format!("seen in {copy}"),
        format!("seen in ./{copy}:12"),
        format!("seen in {copy}:3:7, read it"),
        format!("seen in [the run]({copy})."),
        format!("kept in evidence/ (**{}**)", record.display()),
        format!("record={copy}"),
        format!("kept in evidence/ record:{}#L4", record.display()),
        format!("kept in evidence/ file://{}", record.display()),
        format!("seen in <{copy}>!"),
        format!("seen in evidence/{run_id}.link"),
    ]
}

#[test]
fn each_way_to_name_a_record_that_does_not_show_green_is_refused() {
    let project = Project::new(Some(map(vec![check("one")])));
    project.add(&cell("fx-1", "code", &["src/a.js"], "true"));
    for reason in every_way(&project, "bad", "rejected") {
        let out = project.cap("fx-1", &format!("true — green:live — {reason}"));
        let said = text(&out);
        assert!(!out.status.success(), "{reason}: {said}");
        assert!(said.contains("the conclusion rejected") && said.contains("FIX"), "{reason}: {said}");
    }
}

#[test]
fn a_good_record_and_each_other_kind_of_proof_are_accepted() {
    let project = Project::new(Some(map(vec![check("one")])));
    let mut reasons = every_way(&project, "good", "local_pass");
    project.write("evidence/shot.png", "\u{89}PNG picture");
    project.write("evidence/run.log", "one passed");
    project.write("evidence/data.json", r#"{"schema":"other/1","conclusion":"rejected"}"#);
    project.write("evidence/broken.json", "{not json");
    project.write("evidence/folder/note.txt", "seen");
    project.write("evidence/large.log", &format!("\"bee-verify/1\" {}", "x".repeat(9 * 1024 * 1024)));
    project.write(".bee/verdict-runs/v1/run.json", r#"{"schema":"bee-verdict-run/1","run_id":"v1"}"#);
    project.write(".bee/verdict-runs/v1/evidence/out.log", "ok");
    reasons.extend(
        [
            "approve@Button — evidence/shot.png",
            "seen in evidence/run.log:4 and https://example.com/a/record.json",
            "seen in evidence/data.json and evidence/broken.json",
            "approve@Button — evidence/folder",
            "approve@Button — evidence/large.log",
            "approve@Button — .bee/verdict-runs/v1",
            "approve@Button — .bee/verdict-runs/v1/run.json",
            "seen in .bee/verdict-runs/v1/evidence/out.log",
        ]
        .map(str::to_string),
    );
    for (n, reason) in reasons.iter().enumerate() {
        let id = format!("fx-{}", n + 1);
        project.add(&cell(&id, "code", &["src/a.js"], "true"));
        let out = project.cap(&id, &format!("true — green:live — {reason}"));
        assert!(out.status.success(), "{reason}: {}", text(&out));
    }
}

#[test]
fn a_thing_that_looks_like_a_record_and_cannot_be_read_is_refused() {
    let project = Project::new(Some(map(vec![check("one")])));
    project.add(&cell("fx-1", "code", &["src/a.js"], "true"));
    project.write("evidence/cut.json", r#"{"schema": "bee-verify/1", "conclusion": "#);
    project.write(".bee/verdict-runs/cut/record.json", "{");
    project.write(".bee/verdict-runs/half/run.json", "{");
    project.write(".bee/verdict-runs/empty/note.txt", "x");
    project.write(".bee/verdict-runs/big/record.json", &"x".repeat(9 * 1024 * 1024));
    for (reason, why) in [
        ("seen in evidence/cut.json", "does not parse"),
        ("approve@Button — .bee/verdict-runs/cut", "not a bee-verify/1 record"),
        ("approve@Button — .bee/verdict-runs/half", "does not parse"),
        ("approve@Button — .bee/verdict-runs/empty", "holds no record.json and no run.json"),
        ("approve@Button — .bee/verdict-runs/gone", "does not exist"),
        ("seen in .bee/verdict-runs/big/record.json", "size limit"),
    ] {
        let out = project.cap("fx-1", &format!("true — green:live — {reason}"));
        let said = text(&out);
        assert!(!out.status.success(), "{reason}: {said}");
        assert!(said.contains(why) && said.contains("FIX"), "{reason}: {said}");
    }
}

fn close(project: &Project) -> (bool, Value) {
    let out = project.bee(&["close", "--feature", "fx", "--json"]);
    let value: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{}", text(&out)));
    (out.status.success(), value)
}

fn tests_door(value: &Value) -> Value {
    value["doors"].as_array().unwrap().iter().find(|d| d["door"] == "tests").unwrap().clone()
}

#[test]
fn the_close_reads_the_record_that_a_capped_cell_names() {
    let project = Project::new(Some(map(vec![check("one")])));
    let record = project.record("r1", "local_pass");
    project.add(&cell("fx-1", "code", &["src/a.js"], "true"));
    let out = project.cap("fx-1", &format!("true — green:live — seen in {}", record.display()));
    assert!(out.status.success(), "{}", text(&out));
    project.add(&cell("fx-2", "code", &["src/a.js"], "true"));
    let out = project.cap("fx-2", "true — green:unit — seen in .bee/verdict-runs/none/record.json");
    assert!(out.status.success(), "{}", text(&out));
    let mut tester = cell("fx-3", "test", &["src/a.js"], "true");
    tester["deps"] = json!(["fx-1", "fx-2"]);
    project.add(&tester);
    let out = project.cap("fx-3", "true — green — seen");
    assert!(!out.status.success(), "{}", text(&out));
    let out = project.cap("fx-3", "true — green:unit — seen in .bee/verdict-runs/none/record.json");
    assert!(out.status.success(), "{}", text(&out));
    let (_, value) = close(&project);
    assert_eq!(tests_door(&value)["blocking"], false, "{value}");

    project.record("r1", "rejected");
    let (ok, value) = close(&project);
    assert!(!ok, "{value}");
    let door = tests_door(&value);
    assert_eq!(door["blocking"], true, "{value}");
    let detail = door["detail"].as_str().unwrap();
    for part in ["fx-1", record.to_str().unwrap(), "rejected", "bee cells reopen --id fx-1", "cap"] {
        assert!(detail.contains(part), "{part}: {detail}");
    }
    assert!(!detail.contains("fx-2") && !detail.contains("fx-3"), "{detail}");
    assert_eq!(project.trace("fx-1")["report"]["tests"].as_str().map(|s| s.contains("green:live")), Some(true));

    std::fs::write(&record, "{").unwrap();
    let (_, value) = close(&project);
    assert_eq!(tests_door(&value)["blocking"], true, "{value}");

    std::fs::remove_file(&record).unwrap();
    let (_, value) = close(&project);
    assert_eq!(tests_door(&value)["blocking"], false, "{value}");
    let warned = value["dead_proof_pointers"].as_array().unwrap();
    let ours: Vec<&Value> = warned.iter().filter(|w| w["cell"] == "fx-1").collect();
    assert_eq!(ours.len(), 1, "{value}");
    assert_eq!(ours[0]["path"], record.to_str().unwrap(), "{value}");
}

#[test]
fn a_text_that_only_speaks_of_the_schema_passes_at_the_cap_and_at_the_close() {
    let project = Project::new(Some(map(vec![check("one")])));
    project.write("evidence/note.md", "A record has the schema bee-verify/1 and a conclusion.");
    project.write("evidence/run.log", "wrote {\"schema\": \"bee-verify/1\", \"conclusion\": \"rejected\"}\nthen stopped");
    project.write("evidence/source.rs", "pub(crate) const SCHEMA: &str = \"bee-verify/1\";");
    project.write("evidence/block.js", "{ const schema = \"bee-verify/1\"; }");
    project.write(".bee/verdict-runs/v1/run.json", r#"{"schema":"bee-verdict-run/1","run_id":"v1"}"#);
    project.write(".bee/verdict-runs/v1/evidence/shot.png", &"x".repeat(9 * 1024 * 1024));
    project.write(".bee/verdict-runs/v1/big.png", &"x".repeat(9 * 1024 * 1024));
    let mut capped = Vec::new();
    for (n, reason) in [
        "seen in evidence/note.md",
        "seen in evidence/run.log",
        "seen in evidence/source.rs",
        "seen in evidence/block.js",
        "seen in .bee/verdict-runs/v1/evidence/shot.png",
        "approve@Button — .bee/verdict-runs/v1/big.png",
    ]
    .into_iter()
    .enumerate()
    {
        let id = format!("fx-{}", n + 1);
        project.add(&cell(&id, "code", &["src/a.js"], "true"));
        let out = project.cap(&id, &format!("true — green:live — {reason}"));
        assert!(out.status.success(), "{reason}: {}", text(&out));
        capped.push(id);
    }
    let mut tester = cell("fx-9", "test", &["src/a.js"], "true");
    tester["deps"] = json!(capped);
    project.add(&tester);
    let out = project.cap("fx-9", "true — green:unit — seen");
    assert!(out.status.success(), "{}", text(&out));
    let (_, value) = close(&project);
    assert_eq!(tests_door(&value)["blocking"], false, "{value}");
}

#[test]
fn a_copy_of_a_record_that_is_cut_or_too_large_is_refused() {
    let project = Project::new(Some(map(vec![check("one")])));
    project.add(&cell("fx-1", "code", &["src/a.js"], "true"));
    let large = json!({"schema": "bee-verify/1", "conclusion": "rejected", "pad": "x".repeat(9 * 1024 * 1024)});
    project.write("evidence/cut.json", " \n {\n  \"schema\" : \"bee-verify/1\",\n  \"conclusion\": ");
    project.write("evidence/large.json", &large.to_string());
    for (reason, why) in [("seen in evidence/cut.json", "does not parse"), ("seen in evidence/large.json", "size limit")] {
        let out = project.cap("fx-1", &format!("true — green:live — {reason}"));
        let said = text(&out);
        assert!(!out.status.success(), "{reason}: {said}");
        assert!(said.contains(why) && said.contains("FIX"), "{reason}: {said}");
    }
}
