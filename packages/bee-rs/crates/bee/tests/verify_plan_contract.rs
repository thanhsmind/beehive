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
fn a_recipe_that_make_reaches_in_another_way_does_not_hide_a_stack() {
    let dear = "\t@docker compose up -d\n";
    let ways = [
        ("include tools/*.mk\n".to_string(), format!("up:\n{dear}")),
        ("include $(wildcard tools/*.mk)\n".to_string(), format!("up:\n{dear}")),
        (format!("up:\nifndef CI\n{dear}endif\n"), String::new()),
        ("up: ; @docker compose up -d\n".to_string(), String::new()),
        ("PARTS = tools\ninclude $(PARTS)/b.mk\n".to_string(), format!("up:\n{dear}")),
        ("DC := docker compose\nup:\n\t@$(DC) up -d\n".to_string(), String::new()),
        ("ifdef CI\nDC = true\nelse\nDC = docker compose\nendif\nup:\n\t${DC} up -d\n".to_string(), String::new()),
    ];
    for (makefile, part) in ways {
        let project = Project::new();
        project.write("Makefile", &makefile);
        project.write("tools/b.mk", &part);
        project.write("harmless.mk", "SAY = echo\nlook: ; $(SAY) ok\n");
        project.map("packages/api", vec![check("dear", "make up"), check("cheap", "make -f harmless.mk look")]);
        project.branch();

        let plan = project.plan(&["--files", "packages/api/send.js"]);
        assert_eq!(names(&plan, "deferred"), ["dear cost_contradicted"], "{makefile}: {plan}");
        assert_eq!(names(&plan, "planned"), ["cheap -"], "{makefile}: {plan}");
    }
}

fn moved(before: &[(&str, &str)], page: &dyn Fn(&Project), after: &dyn Fn(&Project)) -> (Vec<String>, Value) {
    let project = Project::new();
    for (path, text) in before {
        project.write(path, text);
    }
    page(&project);
    project.branch();
    project.git(&["mv", "packages/api", "packages/gateway"]);
    after(&project);
    project.commit();
    let run = project.verify("affected", &["--base", "main", "--with-full-tests", "no test map"]);
    let lost = run["map"]["gaps"].as_array().unwrap().iter().filter(|g| g["kind"] == "map_weakened").map(|g| g["detail"].as_str().unwrap().to_string()).collect();
    (lost, run)
}

fn page(project: &Project, feature: &str, folder: &str, behavior: Value) {
    let block = json!({"paths": [format!("{folder}/**")], "behaviors": [behavior]});
    let text = format!("# Feature\n\n## How to get to it\n\n- Send button\n\n```json bee-map\n{block}\n```\n");
    project.write(&format!(".bee/verify/verify-app/features/{feature}.md"), &text);
}

#[test]
fn a_move_keeps_each_e2e_glob_that_still_matches_and_follows_the_new_paths() {
    let behavior = |folder: &str, when: &[&str]| {
        let mut journey = check("journey", &format!("cat {folder}/sent.txt bin/mail.txt"));
        journey["method"] = json!("e2e");
        journey["expect"] = json!([{"contains": "sent once"}, {"absent": "sent twice"}]);
        json!({"id": "send", "risk": "low", "checks": [check("value", "echo ok"), journey], "e2e": {"when": when}})
    };
    let cases: [(&[&str], &[&str], &str, Option<&str>); 5] = [
        (&["packages/api/**", "bin/**"], &["README.md"], "sent twice", None),
        (&["packages/api/**"], &["README.md"], "sent twice", None),
        (&["packages/api/**", "bin/**"], &["packages/gateway/**", "bin/**"], "sent twice", Some("rejected")),
        (&["packages/api/**", "bin/**"], &["packages/gateway/**", "bin/**"], "sent once", Some("verified")),
        (&["packages/api/**"], &["packages/gateway/**"], "sent once", Some("verified")),
    ];
    for (was, now, mail, conclusion) in cases {
        let (lost, run) = moved(
            &[("packages/api/sent.txt", "sent once\n"), ("bin/mail.txt", "mail\n")],
            &|p| {
                page(p, "api", "packages/api", behavior("packages/api", was));
                page(p, "command", "bin", json!({"id": "mail", "risk": "low", "checks": [check("mail", "echo ok")]}));
            },
            &|p| {
                p.write("bin/mail.txt", &format!("{mail}\n"));
                page(p, "api", "packages/gateway", behavior("packages/gateway", now));
            },
        );
        match conclusion {
            Some(conclusion) => {
                assert!(lost.is_empty(), "{run}");
                assert_eq!(run["conclusion"], conclusion, "{run}");
            }
            None => {
                assert_eq!(lost, ["the e2e rule is absent or different"], "{run}");
                assert_ne!(run["conclusion"], "verified", "{run}");
            }
        }
    }
}

#[test]
fn an_expected_file_that_moves_must_keep_its_content() {
    let behavior = |folder: &str, golden: &str| {
        let mut shown = check("list", &format!("cat {folder}/list.txt"));
        shown["expect"] = json!([{"same_as": golden}]);
        json!({"id": "send", "risk": "low", "checks": [shown]})
    };
    let cases = [
        ("two\n", "packages/gateway/expected.txt", false),
        ("one\n", "packages/gateway/expected.txt", true),
        ("two\n", "packages/gateway/list.txt", false),
    ];
    for (said, golden, kept) in cases {
        let (lost, run) = moved(
            &[("packages/api/list.txt", "one\n"), ("packages/api/expected.txt", "one\n")],
            &|p| page(p, "api", "packages/api", behavior("packages/api", "packages/api/expected.txt")),
            &|p| {
                p.write("packages/gateway/list.txt", said);
                p.write("packages/gateway/expected.txt", said);
                page(p, "api", "packages/gateway", behavior("packages/gateway", golden));
            },
        );
        if kept {
            assert!(lost.is_empty(), "{run}");
            assert_eq!(run["conclusion"], "verified", "{run}");
        } else {
            assert_eq!(lost, ["the expected file packages/api/expected.txt of check list has no equal file at the candidate"], "{run}");
            assert_ne!(run["conclusion"], "verified", "{run}");
        }
    }
}

#[test]
fn a_behavior_whose_id_is_in_a_new_page_is_compared_as_a_moved_one() {
    let behavior = |folder: &str, status: u16| {
        let mut sent = check("value", &format!("cat {folder}/status.json"));
        sent["expect"] = json!([{"json": "/status", "equals": status}]);
        json!({"id": "send", "risk": "low", "checks": [sent]})
    };
    for (status, kept) in [(200, false), (403, true)] {
        let (lost, run) = moved(
            &[("packages/api/status.json", r#"{"status":403}"#)],
            &|p| page(p, "api", "packages/api", behavior("packages/api", 403)),
            &|p| {
                p.write("packages/gateway/status.json", &format!(r#"{{"status":{status}}}"#));
                p.git(&["rm", "-q", ".bee/verify/verify-app/features/api.md"]);
                page(p, "gateway", "packages/gateway", behavior("packages/gateway", status));
            },
        );
        if kept {
            assert!(lost.is_empty(), "{run}");
            assert_eq!(run["conclusion"], "verified", "{run}");
        } else {
            assert_eq!(lost, ["check value is different"], "{run}");
            assert_ne!(run["conclusion"], "verified", "{run}");
        }
    }
}

fn lost(plan: &Value) -> Vec<String> {
    plan["map"]["gaps"].as_array().unwrap().iter().filter(|g| g["kind"] == "map_weakened").map(|g| g["detail"].as_str().unwrap().to_string()).collect()
}

fn sends(folder: &str, id: &str, status: u16) -> Value {
    let mut sent = check("value", &format!("cat {folder}/status.json"));
    sent["expect"] = json!([{"json": "/status", "equals": status}]);
    json!({"id": id, "risk": "low", "checks": [sent]})
}

#[test]
fn a_page_that_only_gets_a_new_name_is_no_gap() {
    for (status, kept) in [(200, false), (403, true)] {
        let project = Project::new();
        project.write("packages/api/status.json", r#"{"status":403}"#);
        page(&project, "api", "packages/api", sends("packages/api", "send", 403));
        project.branch();
        project.git(&["rm", "-q", ".bee/verify/verify-app/features/api.md"]);
        page(&project, "gateway", "packages/api", sends("packages/api", "send", status));
        project.commit();

        let plan = project.plan(&["--stage", "affected"]);
        assert_eq!(lost(&plan).is_empty(), kept, "{plan}");
    }
}

#[test]
fn a_moved_behavior_is_compared_first_with_the_page_that_matches_its_new_files() {
    for (status, kept) in [(200, false), (403, true)] {
        let (found, run) = moved(
            &[("packages/api/status.json", r#"{"status":403}"#), ("other/status.json", r#"{"status":1}"#)],
            &|p| page(p, "api", "packages/api", sends("packages/api", "send", 403)),
            &|p| {
                p.write("packages/gateway/status.json", &format!(r#"{{"status":{status}}}"#));
                p.git(&["rm", "-q", ".bee/verify/verify-app/features/api.md"]);
                page(p, "gateway", "packages/gateway", sends("packages/gateway", "send", status));
                page(p, "other", "other", sends("other", "send", 1));
            },
        );
        if kept {
            assert!(found.is_empty(), "{run}");
            assert_eq!(run["conclusion"], "verified", "{run}");
        } else {
            assert_eq!(found, ["check value is different"], "{run}");
            assert_ne!(run["conclusion"], "verified", "{run}");
        }
    }
}

#[test]
fn a_dropped_behavior_is_no_gap_only_when_its_files_are_deleted() {
    for deleted in [false, true] {
        let project = Project::new();
        project.write("packages/api/status.json", r#"{"status":403}"#);
        page(&project, "api", "packages/api", sends("packages/api", "send", 403));
        project.branch();
        if deleted {
            project.git(&["rm", "-q", "-r", "packages/api"]);
        } else {
            project.git(&["mv", "packages/api", "packages/gateway"]);
        }
        page(&project, "api", "packages/gateway", sends("packages/gateway", "post", 200));
        project.commit();

        let plan = project.plan(&["--stage", "affected"]);
        let wanted: &[&str] = if deleted { &[] } else { &["the behavior is absent at the candidate"] };
        assert_eq!(lost(&plan), wanted, "{plan}");
    }
}

#[test]
fn paths_and_the_e2e_rule_follow_the_new_names_that_git_gives() {
    let behavior = |file: &str, paths: &str| {
        let mut journey = check("journey", "echo ok");
        journey["method"] = json!("e2e");
        json!({"id": "send", "risk": "low", "paths": [paths], "checks": [check("value", "echo ok"), journey], "e2e": {"when": [file]}})
    };
    let cases = [
        ("src/worker.js", "src/**", None),
        ("src/worker.js", "docs/**", Some("a path or a dependency of the behavior is gone")),
        ("docs/**", "src/**", Some("the e2e rule is absent or different")),
    ];
    for (when, paths, wanted) in cases {
        let project = Project::new();
        project.write("lib/worker.js", "export default 1\n");
        project.write("docs/a.md", "a\n");
        page(&project, "api", "lib", behavior("lib/worker.js", "lib/**"));
        project.branch();
        std::fs::create_dir_all(project.root.join("src")).unwrap();
        project.git(&["mv", "lib/worker.js", "src/worker.js"]);
        page(&project, "api", "src", behavior(when, paths));
        project.commit();

        let plan = project.plan(&["--stage", "affected"]);
        assert_eq!(lost(&plan), wanted.into_iter().collect::<Vec<_>>(), "{plan}");
    }
}

#[test]
fn an_expected_file_that_is_not_utf8_is_compared_by_its_bytes() {
    let behavior = |folder: &str| {
        let mut shown = check("list", &format!("cat {folder}/expected.txt"));
        shown["expect"] = json!([{"same_as": format!("{folder}/expected.txt")}]);
        json!({"id": "send", "risk": "low", "checks": [shown]})
    };
    for (said, kept) in [(b"caf\xea\n", false), (b"caf\xe9\n", true)] {
        let project = Project::new();
        std::fs::write(project.root.join("packages/api/expected.txt"), b"caf\xe9\n").unwrap();
        page(&project, "api", "packages/api", behavior("packages/api"));
        project.branch();
        project.git(&["mv", "packages/api", "packages/gateway"]);
        std::fs::write(project.root.join("packages/gateway/expected.txt"), said).unwrap();
        page(&project, "api", "packages/gateway", behavior("packages/gateway"));
        project.commit();

        let plan = project.plan(&["--stage", "affected"]);
        assert_eq!(lost(&plan).is_empty(), kept, "{plan}");
    }
}

#[test]
fn an_approval_after_a_move_leaves_no_old_path_unmapped() {
    for (said, conclusion) in [(200, "rejected"), (403, "verified")] {
        let (found, run) = {
            let project = Project::new();
            project.write("packages/api/status.json", r#"{"status":403}"#);
            project.write("other/status.json", r#"{"status":1}"#);
            page(&project, "api", "packages/api", sends("packages/api", "send", 403));
            page(&project, "other", "other", sends("other", "ping", 1));
            project.branch();
            project.git(&["mv", "packages/api", "packages/gateway"]);
            project.write("packages/gateway/status.json", &format!(r#"{{"status":{said}}}"#));
            page(&project, "api", "packages/gateway", sends("packages/gateway", "send", 403));
            project.write("other/status.json", r#"{"status":2}"#);
            page(&project, "other", "other", sends("other", "ping", 2));
            project.commit();
            let run = project.verify("affected", &["--base", "main", "--with-full-tests", "no test map", "--accept-map-change", "new ping", "--approved-by", "owner"]);
            (gaps(&run), run)
        };
        assert!(found.is_empty(), "{run}");
        assert_eq!(run["conclusion"], conclusion, "{run}");
    }
}

#[test]
fn make_variables_are_tried_in_each_combination() {
    let crossed = |tool: &str| format!("ifdef DRY\nTOOL = echo\nelse\nTOOL = {tool}\nendif\nifndef STOP\nACTION = up -d\nelse\nACTION = down\nendif\nup:\n\t$(TOOL) $(ACTION)\n");
    let many: String = (0..7).map(|i| format!("V{i} = a\nV{i} = b\n")).collect();
    let wide = |last: &str| format!("{many}DC = echo\nDC = {last}\nup:\n\t$(V0) $(V1) $(V2) $(V3) $(V4) $(V5) $(V6); $(DC)\n");
    let cases = [
        (crossed("docker compose"), "cost_contradicted"),
        (crossed("printf"), "-"),
        (wide("docker compose up -d"), "cost_contradicted"),
        (wide("true"), "-"),
    ];
    for (makefile, wanted) in cases {
        let project = Project::new();
        project.write("Makefile", &makefile);
        project.map("packages/api", vec![check("up", "make up")]);
        project.branch();

        let plan = project.plan(&["--files", "packages/api/send.js"]);
        let found = [names(&plan, "planned"), names(&plan, "deferred")].concat();
        assert_eq!(found, [format!("up {wanted}")], "{makefile}: {plan}");
    }
}

#[test]
fn a_local_config_that_changes_the_proof_is_named() {
    let project = Project::new();
    project.map("packages/api", vec![check("value", "echo ok")]);
    project.write(".bee/config.json", r#"{"commands":{"test":"false"}}"#);
    project.branch();
    let said = |local: &str| {
        project.write(".bee/config.local.json", local);
        let plan = project.plan(&["--stage", "affected", "--files", "packages/api/send.js"]);
        plan["reasons"].as_array().unwrap().iter().filter_map(Value::as_str).filter(|r| r.starts_with("local_config")).map(str::to_string).collect::<Vec<_>>()
    };

    assert_eq!(said(r#"{"commands":{"test":"true"}}"#), ["local_config: .bee/config.local.json changes commands"]);
    assert_eq!(said(r#"{"verify":{"budget":{"quick_secs":1}}}"#), ["local_config: .bee/config.local.json changes verify"]);
    assert!(said(r#"{"commands":{"test":"false"},"gate_bypass":false}"#).is_empty());
    let run = project.verify("affected", &["--base", "main", "--with-full-tests", "no test map"]);
    assert_eq!(run["conclusion"], "rejected", "{run}");
    project.write(".bee/config.local.json", r#"{"commands":{"test":"true"}}"#);
    let run = project.verify("affected", &["--base", "main", "--with-full-tests", "no test map", "--fresh"]);
    assert_eq!(run["conclusion"], "verified", "{run}");
    assert!(run["reasons"].to_string().contains("local_config"), "{run}");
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
