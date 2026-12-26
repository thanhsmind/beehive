#![cfg(unix)]

use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::Command;

struct Project {
    _tmp: tempfile::TempDir,
    root: PathBuf,
}

impl Project {
    fn new() -> Project {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap().join("repo");
        let project = Project { _tmp: tmp, root };
        project.write(".bee/onboarding.json", r#"{"version":1,"completed":true}"#);
        project.write(".bee/config.json", "{}");
        project.write(".gitignore", ".bee/*\n!.bee/config.json\n!.bee/onboarding.json\n!.bee/verify/\n");
        project.write("packages/api/send.js", "export default 1\n");
        project.write("fixtures/list.txt", "one\n");
        project.git(&["init", "-q", "-b", "main"]);
        project.git(&["config", "user.email", "t@example.com"]);
        project.git(&["config", "user.name", "t"]);
        project
    }

    fn git(&self, args: &[&str]) {
        let out = Command::new("git").args(args).current_dir(&self.root).output().unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    }

    fn write(&self, path: &str, text: &str) {
        let full = self.root.join(path);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, text).unwrap();
    }

    fn map(&self, folder: &str, checks: Vec<Value>) {
        let block = json!({
            "paths": [format!("{folder}/**")],
            "behaviors": [{"id": "send", "line": "Send button", "risk": "low", "checks": checks}]
        });
        let page = format!("# Feature\n\n## How to get to it\n\n- Send button\n\n```json bee-map\n{block}\n```\n");
        self.write(".bee/verify/verify-app/features/api.md", &page);
    }

    fn commit(&self) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "--allow-empty", "-m", "step"]);
    }

    fn branch(&self) {
        self.commit();
        self.git(&["checkout", "-q", "-b", "work"]);
    }

    fn plan(&self, args: &[&str]) -> Value {
        self.verify("impact", args)
    }

    fn verify(&self, verb: &str, args: &[&str]) -> Value {
        let out = Command::new(env!("CARGO_BIN_EXE_bee"))
            .args(["verify", verb, "--json"])
            .args(args)
            .current_dir(&self.root)
            .env("HOME", self.root.parent().unwrap())
            .env("BEEHIVE_CONFIG_DIR", self.root.parent().unwrap().join("config"))
            .output()
            .unwrap();
        let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{said}"))
    }
}

fn check(id: &str, run: &str) -> Value {
    json!({"id": id, "method": "command", "run": run, "expect": [{"contains": "ok"}], "cost": {"secs": 2, "starts": []}})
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
    plan["map"]["gaps"].as_array().unwrap().iter().filter(|g| g["open"] == true).map(|g| g["kind"].as_str().unwrap().to_string()).collect()
}

#[test]
fn a_folder_that_moves_with_its_page_keeps_no_duty_of_the_base() {
    let project = Project::new();
    project.map("packages/api", vec![check("value", "cat packages/api/send.js")]);
    project.branch();
    project.git(&["mv", "packages/api", "packages/gateway"]);
    project.map("packages/gateway", vec![check("value", "cat packages/gateway/send.js")]);
    project.commit();

    let plan = project.plan(&["--stage", "affected"]);
    assert_eq!(names(&plan, "planned"), ["value -"], "{plan}");
    assert_eq!(plan["planned"][0]["run"], "cat packages/gateway/send.js");
    assert!(gaps(&plan).is_empty(), "{plan}");
}

#[test]
fn a_moved_behavior_that_keeps_its_id_keeps_its_expectations() {
    let sent = |folder: &str, expect: Value| {
        let mut sent = check("value", &format!("cat {folder}/value.json"));
        sent["expect"] = expect;
        sent
    };
    let shown = |folder: &str| {
        let mut shown = check("list", &format!("cat {folder}/list.txt"));
        shown["expect"] = json!([{"same_as": format!("{folder}/list.txt")}]);
        shown
    };
    let full = json!([{"json": "/n", "equals": 1}, {"contains": "ok"}]);
    let value = |folder: &str| sent(folder, full.clone());
    let moved = "packages/gateway";
    let cases = [
        (vec![value(moved), shown(moved)], "verified", None),
        (vec![sent(moved, json!([{"json": "/n", "equals": 2}, {"contains": "ok"}])), shown(moved)], "", Some("check value is different")),
        (vec![sent(moved, json!([{"json": "/n", "equals": 1}])), shown(moved)], "", Some("check value is different")),
        (vec![value(moved)], "", Some("check list is absent")),
    ];
    for (checks, conclusion, lost) in cases {
        let project = Project::new();
        project.write("packages/api/value.json", r#"{"n":1,"said":"ok"}"#);
        project.write("packages/api/list.txt", "one\n");
        project.map("packages/api", vec![value("packages/api"), shown("packages/api")]);
        project.branch();
        project.git(&["mv", "packages/api", moved]);
        project.map(moved, checks);
        project.commit();

        let plan = project.plan(&["--stage", "affected"]);
        let found: Vec<&str> = plan["map"]["gaps"].as_array().unwrap().iter().filter(|g| g["kind"] == "map_weakened").map(|g| g["detail"].as_str().unwrap()).collect();
        assert_eq!(found, lost.into_iter().collect::<Vec<_>>(), "{plan}");
        if lost.is_none() {
            let run = project.verify("affected", &["--base", "main", "--with-full-tests", "no test map"]);
            assert_eq!(run["conclusion"], conclusion, "{run}");
        }
    }
}

#[test]
fn a_make_file_flag_or_an_include_does_not_hide_a_stack() {
    let project = Project::new();
    project.write("tools/ops.mk", "up:\n\tdocker compose up -d\n");
    project.write("Makefile", "include tools/ops.mk\n\ncheck: up\n");
    project.write("sub/Makefile", "-include ../tools/ops.mk\n");
    let runs = ["make -f tools/ops.mk up", "make -ftools/ops.mk", "make --file=tools/ops.mk up", "make --makefile tools/ops.mk up", "make check", "make -C sub up"];
    project.map("packages/api", runs.iter().enumerate().map(|(i, run)| check(&format!("c{i}"), run)).collect());
    project.branch();

    let plan = project.plan(&["--files", "packages/api/send.js"]);
    assert!(names(&plan, "planned").is_empty(), "{plan}");
    for item in plan["deferred"].as_array().unwrap() {
        assert_eq!(item["cost"]["basis"], "contradicted: tools/ops.mk:2 starts stack", "{plan}");
    }
    assert_eq!(plan["deferred"].as_array().unwrap().len(), runs.len());
}

#[test]
fn a_hit_behavior_with_no_duty_in_affected_is_a_gap() {
    let project = Project::new();
    let mut late = check("late", "echo ok");
    late["stage"] = json!("full");
    let mut journey = check("journey", "echo ok");
    journey["method"] = json!("e2e");
    project.branch();

    for checks in [vec![late.clone(), journey.clone()], vec![journey.clone()]] {
        project.map("packages/api", checks);
        project.commit();
        for stage in ["quick", "affected"] {
            let plan = project.plan(&["--stage", stage, "--files", "packages/api/send.js"]);
            assert_eq!(gaps(&plan), ["no_check"], "{plan}");
        }
    }
    project.map("packages/api", vec![journey, check("value", "echo ok")]);
    project.commit();
    let plan = project.plan(&["--stage", "affected", "--files", "packages/api/send.js"]);
    assert!(gaps(&plan).is_empty(), "{plan}");
}

#[test]
fn an_expected_file_of_the_base_that_changes_weakens_the_map() {
    let weakened = |plan: &Value| gaps(plan).iter().filter(|kind| *kind == "map_weakened").count();
    let project = Project::new();
    let mut listed = check("list", "cat fixtures/list.txt");
    listed["expect"] = json!([{"same_as": "./fixtures/list.txt"}]);
    project.map("packages/api", vec![listed]);
    project.write(
        ".bee/config.json",
        &json!({"verify": {"required": [{"id": "golden", "stage": "affected", "run": "cat fixtures/all.txt", "expect": [{"same_as": "fixtures/all.txt"}]}]}}).to_string(),
    );
    project.write("fixtures/all.txt", "one\n");
    project.branch();
    project.write("fixtures/list.txt", "two\n");
    project.commit();
    let plan = project.plan(&["--stage", "affected"]);
    assert_eq!(weakened(&plan), 1, "{plan}");

    project.git(&["rm", "-q", "fixtures/all.txt"]);
    project.commit();
    let plan = project.plan(&["--stage", "affected"]);
    assert_eq!(weakened(&plan), 2, "{plan}");
}

#[test]
fn a_check_that_calls_affected_or_a_verdict_run_is_an_end_to_end_start() {
    let project = Project::new();
    project.write("scripts/prove.sh", "#!/bin/sh\n.bee/bin/bee verdict run --commit HEAD\n");
    project.map("packages/api", vec![check("affected", "bee verify affected --base main"), check("verdict", "sh scripts/prove.sh")]);
    project.branch();

    let plan = project.plan(&["--files", "packages/api/send.js"]);
    assert_eq!(names(&plan, "deferred"), ["affected cost_contradicted", "verdict cost_contradicted"], "{plan}");
    for item in plan["deferred"].as_array().unwrap() {
        assert!(item["cost"]["basis"].as_str().unwrap().ends_with("starts e2e"), "{plan}");
    }
}
