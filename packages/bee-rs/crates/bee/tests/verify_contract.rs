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
