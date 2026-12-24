use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Said {
    code: i32,
    out: String,
    err: String,
}

impl Said {
    fn json(&self) -> Value {
        serde_json::from_str(&self.out).unwrap_or_else(|e| panic!("{e}: {}{}", self.out, self.err))
    }

    fn all(&self) -> String {
        format!("{}{}", self.out, self.err)
    }
}

fn say(mut command: Command) -> Said {
    let out = command
        .env_remove("BEE_HERDING_WORKER")
        .env_remove("PI_SESSION_ID")
        .env_remove("PASEO_AGENT_ID")
        .env_remove("PASEO_AGENT_CWD")
        .env_remove("PASEO_CLI")
        .output()
        .unwrap();
    Said {
        code: out.status.code().unwrap_or(-1),
        out: String::from_utf8_lossy(&out.stdout).into_owned(),
        err: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

fn bee_in(dir: &Path, args: &[&str]) -> Said {
    let mut command = Command::new(env!("CARGO_BIN_EXE_bee"));
    command.args(args).current_dir(dir);
    say(command)
}

fn git_in(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").args(args).current_dir(dir).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn write_in(dir: &Path, rel: &str, body: &str) {
    let path = dir.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, body).unwrap();
}

struct Project {
    tmp: tempfile::TempDir,
    root: PathBuf,
}

impl Project {
    fn new(config: &Value) -> Project {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("project");
        std::fs::create_dir_all(&root).unwrap();
        let project = Project { tmp, root };
        project.git(&["init", "-q", "-b", "main"]);
        for (key, value) in [
            ("user.name", "t"),
            ("user.email", "t@t"),
            ("commit.gpgsign", "false"),
            ("tag.gpgsign", "false"),
            ("core.autocrlf", "false"),
        ] {
            project.git(&["config", key, value]);
        }
        project.write(".bee/onboarding.json", r#"{"schema_version":"1.0","bee_version":"0.1.0"}"#);
        project.write(".bee/config.json", &config.to_string());
        project.write(".gitignore", ".bee/logs/\n.bee/cache/\n.bee/runtime/\n");
        project.write("a/one.txt", "one\n");
        project.write("b/two.txt", "two\n");
        project.git(&["add", "-A"]);
        project.git(&["commit", "-q", "-m", "init"]);
        project
    }

    fn git(&self, args: &[&str]) -> String {
        git_in(&self.root, args)
    }

    fn write(&self, rel: &str, body: &str) {
        write_in(&self.root, rel, body);
    }

    fn commit(&self, rel: &str, body: &str) -> String {
        self.write(rel, body);
        self.git(&["add", "--", rel]);
        self.git(&["commit", "-q", "-m", rel]);
        self.head()
    }

    fn head(&self) -> String {
        self.git(&["rev-parse", "HEAD"])
    }

    fn bee(&self, args: &[&str]) -> Said {
        bee_in(&self.root, args)
    }

    fn dry(&self, args: &[&str]) -> Value {
        let mut full = vec!["test", "--affected", "--dry-run", "--json"];
        full.extend_from_slice(args);
        let said = self.bee(&full);
        assert_eq!(said.code, 0, "{}", said.all());
        said.json()
    }

    fn test_record(&self) -> Option<Value> {
        let text = std::fs::read_to_string(self.root.join(".bee/logs/test-results.json")).ok()?;
        Some(serde_json::from_str(&text).unwrap())
    }

    fn record(&self, from: &str, to: &str, scope: &str, outcome: &str, faults: &str, serious: &str) -> Value {
        self.write("docs/report.md", "report\n");
        let said = self.bee(&[
            "deep-verify", "record", "--from", from, "--to", to, "--scope", scope, "--outcome", outcome, "--faults",
            faults, "--serious", serious, "--actor", "bot", "--report", "docs/report.md", "--json",
        ]);
        assert_eq!(said.code, 0, "{}", said.all());
        said.json()
    }

    fn range(&self, extra: &[&str]) -> Value {
        let mut args = vec!["deep-verify", "range", "--json"];
        args.extend_from_slice(extra);
        let said = self.bee(&args);
        assert_eq!(said.code, 0, "{}", said.all());
        said.json()
    }

    fn deep_due(&self) -> (i32, Value) {
        let said = self.bee(&["upkeep", "due", "--kind", "deep", "--json"]);
        (said.code, said.json()["items"][0].clone())
    }

    fn bee_files(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        let mut found = BTreeMap::new();
        let mut dirs = vec![self.root.join(".bee")];
        while let Some(dir) = dirs.pop() {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    dirs.push(path);
                } else {
                    found.insert(path.clone(), std::fs::read(path).unwrap());
                }
            }
        }
        found
    }
}

fn codes(item: &Value, list: &str) -> Vec<String> {
    item[list].as_array().unwrap().iter().map(|r| r["code"].as_str().unwrap().to_string()).collect()
}

fn impact(map: Value) -> Value {
    json!({"commands": {"test": ["echo SUITE"]}, "test_impact": map})
}

fn two_areas() -> Value {
    impact(json!({
        "always": ["echo ALWAYS"],
        "shared": ["shared/**"],
        "rules": [
            {"paths": ["a/**"], "commands": ["echo A"]},
            {"paths": ["b/**"], "commands": ["echo B"]},
        ],
    }))
}

fn assert_full(report: &Value, reason: &str) {
    assert_eq!(report["scope"], "full", "{report}");
    assert_eq!(report["commands"], json!(["echo SUITE"]), "{report}");
    assert!(report["full_reason"].as_str().unwrap().contains(reason), "{report}");
}

#[test]
fn affected_a_rename_counts_both_paths_and_a_delete_counts_its_path() {
    let project = Project::new(&two_areas());
    let base = project.head();
    project.git(&["mv", "a/one.txt", "b/one.txt"]);
    let both = json!(["echo ALWAYS", "echo A", "echo B"]);
    let staged = project.dry(&["--base", &base]);
    assert_eq!((&staged["files"], &staged["commands"]), (&json!(["a/one.txt", "b/one.txt"]), &both));
    project.git(&["commit", "-q", "-m", "rename"]);
    let committed = project.dry(&["--base", &base, "--committed"]);
    assert_eq!((&committed["files"], &committed["commands"]), (&json!(["a/one.txt", "b/one.txt"]), &both));

    let renamed = project.head();
    project.git(&["rm", "-q", "b/two.txt"]);
    let deleted = project.dry(&["--base", &renamed]);
    assert_eq!(deleted["files"], json!(["b/two.txt"]));
    assert_eq!(deleted["commands"], json!(["echo ALWAYS", "echo B"]));
}

#[test]
fn affected_an_untracked_and_an_uncommitted_file_count_only_without_committed() {
    let project = Project::new(&two_areas());
    project.write("a/one.txt", "changed\n");
    project.write("b/new.txt", "new\n");
    let all = project.dry(&["--base", "HEAD"]);
    assert_eq!(all["files"], json!(["a/one.txt", "b/new.txt"]));
    assert_eq!(all["commands"], json!(["echo ALWAYS", "echo A", "echo B"]));
    let committed = project.dry(&["--base", "HEAD", "--committed"]);
    assert_eq!(committed["files"], json!([]));
    assert_eq!(committed["commands"], json!([]));
}

#[test]
fn affected_a_change_that_was_committed_before_the_run_is_still_selected() {
    let project = Project::new(&two_areas());
    let base = project.head();
    project.commit("a/one.txt", "changed\n");
    project.commit("docs/later.md", "later\n");
    let said = project.bee(&["test", "--affected", "--base", &base]);
    assert_eq!(said.code, 0, "{}", said.all());
    assert!(said.out.contains("scope: affected") && said.out.contains(&base), "{}", said.out);
    let record = project.test_record().expect("a record");
    assert_eq!(record["scope"], "affected");
    assert_eq!(record["base"], json!(base));
    assert_eq!(record["files"], json!(["a/one.txt", "docs/later.md"]));
    assert_eq!(record["full_reason"], Value::Null);
}

#[test]
fn affected_a_shared_path_beside_a_mapped_path_runs_the_full_suite_and_records_why() {
    let project = Project::new(&two_areas());
    let base = project.head();
    project.commit("a/one.txt", "changed\n");
    project.commit("shared/lib.txt", "lib\n");
    let said = project.bee(&["test", "--affected", "--base", &base]);
    assert_eq!(said.code, 0, "{}", said.all());
    let record = project.test_record().expect("a record");
    assert_eq!(record["scope"], "full");
    assert_eq!(record["full_reason"], "a shared path changed: shared/lib.txt");
    assert_eq!(record["commands"].as_array().unwrap().len(), 1);
    assert_eq!(record["commands"][0]["command"], "echo SUITE");

    let own = Project::new(&two_areas());
    let mut wider = two_areas();
    wider["test_impact"]["rules"][0]["commands"] = json!(["echo A2"]);
    own.write(".bee/config.json", &wider.to_string());
    assert_full(&own.dry(&["--base", "HEAD"]), "a shared path changed: .bee/config.json");
}

#[test]
fn affected_a_missing_or_malformed_map_runs_the_full_suite_and_names_the_cause() {
    let rule = |rule: Value| json!({"rules": [rule]});
    for (map, cause) in [
        (Value::Null, "no test_impact map"),
        (json!([]), "test_impact is not an object"),
        (json!({"rule": []}), "unknown key \"rule\""),
        (json!({"always": "echo A"}), "always is not an array"),
        (json!({"shared": [""]}), "shared is not an array of non-empty strings"),
        (json!({"rules": {}}), "rules is not an array"),
        (rule(json!({"paths": ["a/**"]})), "rules[0] has no commands"),
        (rule(json!({"paths": ["a/**"], "commands": []})), "rules[0] has no commands"),
        (rule(json!({"commands": ["echo A"]})), "rules[0] has no paths"),
        (rule(json!({"paths": "a/**", "commands": ["echo A"]})), "rules[0].paths is not an array"),
    ] {
        let project = Project::new(&impact(map));
        project.write("a/one.txt", "changed\n");
        assert_full(&project.dry(&["--base", "HEAD"]), cause);
    }
}

#[test]
fn affected_an_unreadable_base_runs_the_full_suite() {
    let project = Project::new(&two_areas());
    project.write("a/one.txt", "changed\n");
    for base in ["no-such-ref", "", "--all"] {
        let report = project.dry(&["--base", base]);
        assert_full(&report, "the base cannot be read");
        assert_eq!(report["base"], Value::Null, "{base:?}");
    }
    project.git(&["checkout", "-q", "--orphan", "cut"]);
    project.git(&["commit", "-q", "-m", "no shared history"]);
    assert_full(&project.dry(&["--base", "main"]), "the base cannot be read");
}

#[test]
fn affected_zero_tests_is_judged_on_the_total_of_one_command() {
    let empty = "echo 'test result: ok. 0 passed; 0 failed; 0 ignored;'";
    let some = "echo 'test result: ok. 0 passed; 0 failed;'; echo 'test result: ok. 3 passed; 0 failed;'";
    let project = Project::new(&impact(json!({"rules": [
        {"paths": ["a/**"], "commands": [some]},
        {"paths": ["b/**"], "commands": [empty]},
    ]})));
    project.write("a/one.txt", "changed\n");
    let green = project.bee(&["test", "--affected", "--base", "HEAD"]);
    assert_eq!(green.code, 0, "{}", green.all());
    project.write("b/two.txt", "changed\n");
    let red = project.bee(&["test", "--affected", "--base", "HEAD"]);
    assert_eq!(red.code, 1, "{}", red.all());
    assert!(red.out.contains("ran 0 tests"), "{}", red.out);
    let record = project.test_record().unwrap();
    assert_eq!(record["green"], json!(false));
    assert!(record["commands"][1]["failure_excerpt"].as_str().unwrap().contains("ran 0 tests"), "{record}");
}

#[test]
fn affected_go_and_node_output_is_red_only_when_no_package_and_no_file_ran_a_test() {
    for (command, code) in [
        (r"printf 'ok  \tx/a\t0.002s\nok  \tx/b\t0.002s [no tests to run]\n?   \tx/c\t[no test files]\n'", 0),
        (r"printf 'ok  \tx/a\t0.002s [no tests to run]\nok  \tx/b\t0.002s [no tests to run]\n'", 1),
        (r"printf '\342\204\271 tests 10\n\342\204\271 pass 10\n'", 0),
        (r"printf '\342\204\271 tests 0\n\342\204\271 pass 0\n'", 1),
        (r"printf '# tests 10\n# pass 10\n'", 0),
        (r"printf 'ok  \tx\t0.002s [no tests to run]\n# tests 10\n'", 0),
    ] {
        let project = Project::new(&impact(json!({"rules": [{"paths": ["a/**"], "commands": [command]}]})));
        project.write("a/one.txt", "changed\n");
        let said = project.bee(&["test", "--affected", "--base", "HEAD"]);
        assert_eq!(said.code, code, "{command}: {}", said.all());
        assert_eq!(project.test_record().unwrap()["green"], json!(code == 0), "{command}");
    }
}

#[test]
fn finish_reads_the_count_of_cargo_pytest_and_npm_proofs() {
    for (verify, proof, capped) in [
        ("cargo test -p x", "test result: ok. 10 passed; 0 failed; 20 filtered out", true),
        ("cargo test -p x", "test result: ok. 0 passed; 0 failed; 9 filtered out", false),
        ("pytest -q", "10 passed in 0.12s", true),
        ("pytest -q", "no tests ran in 0.01s", false),
        ("npm test", "\u{2139} tests 10\n\u{2139} pass 10", true),
        ("npm test", "Tests:       10 passed, 10 total", true),
        ("npm test", "touched a.js, 10 tests green", true),
    ] {
        let config = json!({"commands": {"test": "none"}, "cells": {"cap_proof_mode": "enforce"}});
        let project = Project::new(&config);
        let cell = json!({
            "id": "lab-1", "feature": "lab", "title": "t", "lane": "tiny", "role": "code", "status": "claimed",
            "deps": [], "decisions": [], "files": ["a/one.txt"], "action": "a", "verify": verify,
            "must_haves": {"truths": ["t"], "why": "w", "out_of_scope": [], "prohibitions": []},
            "behavior_change": false, "trace": {"worker": "w1"},
        });
        project.write(".bee/cells/lab-1.json", &cell.to_string());
        project.git(&["commit", "-q", "--allow-empty", "-m", "work\n\ncell: lab-1"]);
        let report = json!({
            "outcome": "o", "commit": "c", "files": ["a/one.txt"], "deviations": [],
            "tests": format!("{verify} \u{2014} green:unit \u{2014} {proof}"),
        });
        let said = project.bee(&[
            "cells", "finish", "--id", "lab-1", "--outcome", "o", "--files", "a/one.txt", "--no-principle-used",
            "--no-knowledge-used", "--report", &report.to_string(),
        ]);
        assert_eq!(said.code == 0, capped, "{verify}, {proof}: {}", said.all());
        assert_eq!(said.all().contains("0 tests run"), !capped, "{verify}, {proof}: {}", said.all());
    }
}

#[test]
fn affected_documents_and_a_dry_run_run_nothing_and_write_no_record() {
    let project = Project::new(&two_areas());
    project.write("docs/note.txt", "note\n");
    project.write("README.md", "readme\n");
    let said = project.bee(&["test", "--affected", "--base", "HEAD"]);
    assert_eq!(said.code, 0, "{}", said.all());
    assert!(said.out.contains("nothing ran, no record written"), "{}", said.out);
    project.write("a/one.txt", "changed\n");
    assert_eq!(project.dry(&["--base", "HEAD"])["scope"], "affected");
    assert_eq!(project.test_record(), None);
}

fn deep(gate: Option<&str>) -> Value {
    let mut block = json!({"enabled": true, "risk_paths": ["risk/**"]});
    if let Some(gate) = gate {
        block["release_gate"] = json!(gate);
    }
    json!({"deep_verify": block})
}

#[test]
fn deep_run_goes_from_never_started_to_due_to_quiet_and_the_risk_mark_needs_its_own_range() {
    let project = Project::new(&deep(None));
    let tagged = project.head();
    project.git(&["tag", "v1.0.0"]);
    let (code, item) = project.deep_due();
    assert_eq!((code, codes(&item, "reasons")), (10, vec!["never_started".to_string()]));

    let started = project.commit("risk/a.txt", "a\n");
    assert_eq!(project.bee(&["deep-verify", "start"]).code, 0);
    let (code, item) = project.deep_due();
    assert_eq!((code, codes(&item, "reasons")), (10, vec!["unverified_risk".to_string()]));

    let to = project.commit("a/one.txt", "changed\n");
    let (code, item) = project.deep_due();
    assert_eq!(code, 10);
    assert_eq!(codes(&item, "reasons"), ["unverified_commits", "unverified_risk"]);

    let all = project.range(&[]);
    assert_eq!((&all["from"], &all["to"]), (&json!(started), &json!(to)));
    assert_eq!(all["files"], json!(["a/one.txt"]));
    assert_eq!(all["risk_first"], json!(["risk/a.txt"]));
    let risk = project.range(&["--risk"]);
    assert_eq!((&risk["from"], &risk["files"]), (&json!(tagged), &json!(["risk/a.txt"])));

    let marks = project.record(&started, &to, "all", "clean", "0", "0");
    assert_eq!((&marks["schedule"], &marks["risk"]), (&json!(to), &json!(tagged)));
    let (code, item) = project.deep_due();
    assert_eq!(code, 0, "{item}");
    assert_eq!(codes(&item, "info"), ["unverified_risk", "cadence_not_elapsed"]);

    let marks = project.record(&tagged, &to, "risk", "clean", "0", "0");
    assert_eq!((&marks["schedule"], &marks["risk"]), (&json!(to), &json!(to)));
    let (code, item) = project.deep_due();
    assert_eq!((code, &item["reasons"], &item["info"]), (0, &json!([]), &json!([])));
    assert_eq!(project.bee(&["deep-verify", "check"]).code, 0);
}

#[test]
fn deep_a_run_of_an_equal_range_is_accepted_and_never_quiets_the_due_signal() {
    let project = Project::new(&deep(None));
    assert_eq!(project.bee(&["deep-verify", "start"]).code, 0);
    let from = project.head();
    let to = project.commit("a/one.txt", "changed\n");
    for same in [&from, &to] {
        let marks = project.record(same, same, "all", "clean", "0", "0");
        assert_eq!(marks["schedule"], json!(from), "{marks}");
        let (code, item) = project.deep_due();
        assert_eq!((code, codes(&item, "reasons")), (10, vec!["unverified_commits".to_string()]), "{item}");
        assert_eq!(item["last_run"], Value::Null, "{item}");
    }

    project.record(&from, &to, "all", "clean", "0", "0");
    let (code, real) = project.deep_due();
    assert_eq!(code, 0, "{real}");
    assert!(real["last_run"]["note"].as_str().unwrap().contains(&to), "{real}");
    let next = project.commit("a/one.txt", "changed again\n");
    project.record(&next, &next, "all", "clean", "0", "0");
    let (_, after) = project.deep_due();
    assert_eq!(after["last_run"], real["last_run"], "{after}");
    assert_eq!(codes(&after, "info"), ["unverified_commits", "cadence_not_elapsed"]);
}

#[test]
fn deep_record_refuses_a_from_that_is_on_a_side_branch() {
    let project = Project::new(&deep(None));
    let base = project.head();
    project.git(&["switch", "-q", "-c", "side"]);
    let side = project.commit("a/side.txt", "side\n");
    project.git(&["switch", "-q", "main"]);
    assert_eq!(project.bee(&["deep-verify", "start"]).code, 0);
    let to = project.commit("a/one.txt", "changed\n");
    let store = project.root.join(".bee/deep-verify.jsonl");
    let before = std::fs::read(&store).unwrap();
    project.write("docs/report.md", "report\n");
    let said = project.bee(&[
        "deep-verify", "record", "--from", &side, "--to", &to, "--scope", "all", "--outcome", "clean", "--faults", "0",
        "--serious", "0", "--actor", "bot", "--report", "docs/report.md",
    ]);
    assert_eq!(said.code, 1, "{}", said.all());
    assert!(said.err.contains("is not an ancestor of --to"), "{}", said.all());
    assert_eq!(std::fs::read(&store).unwrap(), before);
    assert_eq!(project.record(&base, &to, "all", "clean", "0", "0")["schedule"], json!(to));
}

#[test]
fn deep_upkeep_warns_on_stderr_and_keeps_its_json_for_a_wrong_config_value() {
    let project = Project::new(&json!({"deep_verify": {
        "enabled": true, "cadence_hours": "24", "risk_paths": "risk/**",
    }}));
    let said = project.bee(&["upkeep", "due", "--kind", "deep", "--json"]);
    assert_eq!(said.code, 10, "{}", said.all());
    assert_eq!(codes(&said.json()["items"][0], "reasons"), ["never_started"]);
    for key in ["deep_verify.risk_paths", "deep_verify.cadence_hours"] {
        assert!(said.err.contains(key), "no {key} in {}", said.err);
    }
    let general = project.bee(&["upkeep", "due", "--json"]);
    assert!(!general.err.contains("deep_verify"), "{}", general.err);
}

#[test]
fn deep_upkeep_is_absent_when_disabled_and_from_the_general_list() {
    let mut config = deep(None);
    config["deep_verify"]["enabled"] = json!(false);
    let off = Project::new(&config);
    assert_eq!(off.bee(&["deep-verify", "start"]).code, 0);
    off.commit("risk/a.txt", "a\n");
    let (code, item) = off.deep_due();
    assert_eq!(code, 0, "{item}");
    assert_eq!((&item["present"], &item["due"], &item["reasons"]), (&json!(false), &json!(false), &json!([])));

    let on = Project::new(&deep(None));
    let general = on.bee(&["upkeep", "due", "--json"]).json();
    assert!(general["items"].as_array().unwrap().iter().all(|i| i["kind"] != "deep"), "{general}");
}

#[test]
fn deep_check_exit_code_follows_the_gate_with_and_without_a_baseline_and_writes_nothing() {
    for gate in [None, Some("after_release"), Some("before_release")] {
        let blocks = gate == Some("before_release");
        for baseline in [true, false] {
            let project = Project::new(&deep(gate));
            let base = project.head();
            project.git(&["tag", "v1.0.0"]);
            if baseline {
                assert_eq!(project.bee(&["deep-verify", "start"]).code, 0);
            }
            let case = format!("{gate:?} baseline {baseline}");
            let check = |args: &[&str]| {
                let mut full = vec!["deep-verify", "check"];
                full.extend_from_slice(args);
                let before = project.bee_files();
                let said = project.bee(&full);
                assert_eq!(project.bee_files(), before, "{case}: check wrote under .bee");
                said
            };
            project.commit("a/one.txt", "changed\n");
            assert_eq!(check(&["--base", "v1.0.0"]).code, 0, "{case}");

            let head = project.commit("risk/a.txt", "a\n");
            let risky = check(&["--base", "v1.0.0"]);
            assert_eq!(risky.code, i32::from(blocks), "{case}: {}", risky.all());
            for part in [if blocks { "refused: 1 risky" } else { "warning: 1 risky" }, "risk/a.txt", &base, &head] {
                assert!(risky.out.contains(part), "{case}: no {part:?} in {}", risky.out);
            }
            assert_eq!(risky.out.contains("A later deep run takes these paths first."), !blocks, "{case}");
            assert!(risky.out.contains("Next: bee deep-verify range --risk"), "{case}: {}", risky.out);

            let bare = check(&[]).code;
            assert_eq!(bare, if blocks { 1 + i32::from(!baseline) } else { 0 }, "{case}: no --base");
            if !baseline {
                assert_eq!(check(&["--base", "gone"]).code, if blocks { 2 } else { 0 }, "{case}: bad --base");
            }
        }
    }
}

#[test]
fn deep_rewritten_history_needs_start_again_with_a_reason_and_keeps_the_risk_since_the_tag() {
    let project = Project::new(&deep(Some("before_release")));
    let tagged = project.head();
    project.git(&["tag", "v1.0.0"]);
    assert_eq!(project.bee(&["deep-verify", "start"]).code, 0);
    let old = project.commit("risk/a.txt", "a\n");
    let marks = project.record(&tagged, &old, "all", "clean", "0", "0");
    assert_eq!((&marks["schedule"], &marks["risk"]), (&json!(old), &json!(old)));
    project.write("risk/a.txt", "rewritten\n");
    project.git(&["commit", "-q", "-a", "--amend", "-m", "rewritten"]);
    let new = project.head();

    for args in [&["deep-verify", "range"][..], &["deep-verify", "range", "--risk"][..]] {
        let lost = project.bee(args);
        assert_eq!(lost.code, 1, "{}", lost.all());
        assert!(lost.err.contains("bee deep-verify start --again --reason"), "{}", lost.all());
    }
    assert_eq!(project.bee(&["deep-verify", "check"]).code, 1);

    let store = project.root.join(".bee/deep-verify.jsonl");
    let before = std::fs::read(&store).unwrap();
    let plain = project.bee(&["deep-verify", "start", "--json"]);
    assert_eq!((plain.code, &plain.json()["written"]), (0, &json!(false)));
    let mute = project.bee(&["deep-verify", "start", "--again"]);
    assert_eq!(mute.code, 1, "{}", mute.all());
    assert_eq!(std::fs::read(&store).unwrap(), before);

    let again = project.bee(&["deep-verify", "start", "--again", "--reason", "amended", "--json"]);
    assert_eq!(again.code, 0, "{}", again.all());
    let marks = again.json();
    assert_eq!((&marks["schedule"], &marks["risk"]), (&json!(new), &json!(tagged)));
    assert_eq!(project.range(&[])["risk_first"], json!(["risk/a.txt"]));
    let audit = std::fs::read_to_string(project.root.join(".bee/audit.jsonl")).unwrap();
    let last: Value = serde_json::from_str(audit.lines().last().unwrap()).unwrap();
    assert_eq!(last["kind"], "deep-verify");
    assert!(last["note"].as_str().unwrap().contains("amended"), "{last}");
}

#[test]
fn deep_rows_from_a_linked_worktree_go_to_the_store_of_the_main_checkout() {
    let project = Project::new(&deep(None));
    project.git(&["worktree", "add", "-q", "-b", "side", "../side"]);
    let side = project.tmp.path().join("side");
    let started = bee_in(&side, &["deep-verify", "start"]);
    assert_eq!(started.code, 0, "{}", started.all());
    assert!(project.root.join(".bee/deep-verify.jsonl").is_file());
    assert!(!side.join(".bee/deep-verify.jsonl").exists());

    write_in(&side, "risk/a.txt", "a\n");
    git_in(&side, &["add", "-A"]);
    git_in(&side, &["commit", "-q", "-m", "risky"]);
    let from_side = bee_in(&side, &["deep-verify", "check", "--json"]).json();
    assert_eq!((&from_side["verdict"], &from_side["paths"]), (&json!("warn"), &json!(["risk/a.txt"])));
    assert_eq!(project.bee(&["deep-verify", "check", "--json"]).json()["verdict"], "pass");
    assert_eq!(bee_in(&side, &["deep-verify", "range", "--json"]).json()["to"], json!(project.head()));
}

#[cfg(unix)]
mod schedule {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn run(project: &Project, root: &Path) -> (Said, String) {
        let bin = project.tmp.path().join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let log = project.tmp.path().join("dispatched");
        let fake = bin.join("waggledance");
        std::fs::write(&fake, "#!/bin/sh\nprintf '%s\\n' \"$@\" >> \"$DISPATCHED\"\n").unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let bee = bin.join("bee");
        if !bee.exists() {
            std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_bee"), &bee).unwrap();
        }
        let script = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(4)
            .unwrap()
            .join("skills/bee-deep-verify/scripts/schedule.sh");
        let mut command = Command::new("sh");
        command
            .arg(script)
            .arg("demo")
            .arg(root)
            .args(["--provider", "claude"])
            .env("DISPATCHED", &log)
            .env("PATH", format!("{}:{}", bin.display(), std::env::var("PATH").unwrap()));
        (say(command), std::fs::read_to_string(log).unwrap_or_default())
    }

    #[test]
    fn schedule_dispatches_the_skill_only_when_a_deep_run_is_due() {
        let project = Project::new(&deep(None));
        let (said, sent) = run(&project, &project.root);
        assert_eq!(said.code, 0, "{}", said.all());
        let sent: Vec<&str> = sent.lines().collect();
        assert_eq!(sent[..6], ["dispatch", "--project", "demo", "--leader", "--provider", "claude"]);
        assert_eq!(sent[6], "--request-id");
        assert!(sent[7].starts_with("deep-verify-demo-20") && sent[7].len() == "deep-verify-demo-2026-12-24".len());
        assert_eq!(sent[8..], ["--task", "/bee-deep-verify"]);

        let quiet = Project::new(&deep(None));
        assert_eq!(quiet.bee(&["deep-verify", "start"]).code, 0);
        let (said, sent) = run(&quiet, &quiet.root);
        assert_eq!((said.code, sent.as_str()), (0, ""), "{}", said.all());
    }

    #[test]
    fn schedule_dispatches_nothing_when_the_due_signal_fails() {
        let project = Project::new(&deep(None));
        let outside = tempfile::tempdir().unwrap();
        let (said, sent) = run(&project, outside.path());
        assert!(said.code != 0 && said.code != 10, "{}", said.all());
        assert_eq!(sent, "");
        assert!(said.err.contains("nothing was dispatched"), "{}", said.all());
    }
}
