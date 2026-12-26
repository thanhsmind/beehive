use super::Project;
use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;
use std::process::Stdio;
use std::time::{Duration, Instant};

const PAGE: &str = ".bee/verify/verify-app/features/send.md";
const INDEX: &str = ".bee/verify/verify-app/features/README.md";
const COPY: &str = ".claude/skills/verify-app/features/send.md";

const HAND_PAGE: &str = "# Send\n\nA note of the owner: keep me.\n\n## How to get to it\n\n- Send button\n\n## Driving it\n\n```json bee-map\n{\n    \"paths\": [\"src/**\"],\n    \"behaviors\": [\n        {\"id\": \"send\", \"line\": \"Send button\",\n         \"criteria\": [\"a mail leaves\"], \"result\": \"sent\", \"risk\": \"low\",\n         \"checks\": [{\"id\": \"api\", \"method\": \"command\", \"run\": \"node check.js\", \"expect\": [{\"contains\": \"sent\"}]}]}\n    ]\n}\n```\n\n## Gotchas\n\n- slow on Mondays\n";

fn behavior(id: &str, run: &str) -> Value {
    json!({"id": id, "line": format!("{id} button"), "checks": [{"id": "api", "method": "command", "run": run, "expect": [{"contains": "ok"}], "cost": {"secs": 2, "starts": []}}]})
}

fn proposal(behaviors: Vec<Value>) -> Value {
    json!({"feature": "send", "title": "Send", "paths": ["src/**"], "behaviors": behaviors})
}

fn actions(report: &Value) -> Vec<String> {
    report["actions"].as_array().unwrap().iter().map(|a| a["action"].as_str().unwrap().to_string()).collect()
}

fn mode(project: &Project, path: &str, bits: u32) {
    std::fs::set_permissions(project.root.join(path), std::fs::Permissions::from_mode(bits)).unwrap();
}

#[test]
fn a_preview_writes_nothing_also_in_a_read_only_project() {
    let project = Project::new();
    let file = project.propose("send", &proposal(vec![behavior("send", "node check.js")]));
    project.commit();
    let folders = ["", ".bee", "src"];
    for folder in folders {
        mode(&project, folder, 0o555);
    }
    let before = project.bytes();
    let (code, report) = project.map(&["--proposal", &file]);
    let repair = project.map(&[]);
    let after = project.bytes();
    for folder in folders {
        mode(&project, folder, 0o755);
    }
    assert_eq!((code, repair.0), (0, 0), "{report}");
    assert_eq!(before, after);
    assert_eq!(report["files_written"], json!([]));
    assert!(report["actions"].as_array().unwrap().iter().all(|a| a["written"] == false), "{report}");
    assert!(actions(&report).contains(&"create".to_string()), "{report}");
}

#[test]
fn a_proposal_makes_one_page_one_link_and_the_copy_and_a_second_run_changes_no_byte() {
    let project = Project::new();
    let file = project.propose("send", &proposal(vec![behavior("send", "node check.js")]));
    let (code, report) = project.map(&["--proposal", &file, "--apply"]);
    assert_eq!(code, 0, "{report}");
    assert!(project.read(PAGE).contains("```json bee-map"));
    assert_eq!(project.read(INDEX).matches("(send.md)").count(), 1);
    assert_eq!(project.read(COPY), project.read(PAGE));
    let first = project.bytes();
    let (code, report) = project.map(&["--proposal", &file, "--apply"]);
    assert_eq!(code, 0, "{report}");
    assert_eq!(report["files_written"], json!([]));
    assert_eq!(first, project.bytes());
}

#[test]
fn a_new_behavior_leaves_each_other_byte_of_a_hand_written_page() {
    let project = Project::new();
    project.write(PAGE, HAND_PAGE);
    let file = project.propose("more", &json!({"feature": "send", "behaviors": [{"id": "resend", "line": "Resend link"}]}));
    let (code, report) = project.map(&["--proposal", &file, "--apply"]);
    assert_eq!(code, 0, "{report}");
    let expected = HAND_PAGE
        .replace("- Send button\n", "- Send button\n- Resend link\n")
        .replace("\"sent\"}]}]}\n", "\"sent\"}]}]},\n        {\n            \"id\": \"resend\",\n            \"line\": \"Resend link\"\n        }\n")
        + "\n## Sub-features\n\n- `resend`\n";
    assert_eq!(project.read(PAGE), expected);
}

#[test]
fn a_changed_business_value_waits_for_a_decision_that_names_the_token() {
    let project = Project::new();
    project.write(PAGE, HAND_PAGE);
    let file = project.propose(
        "change",
        &json!({"feature": "send", "behaviors": [{"id": "send", "criteria": ["no mail leaves"], "result": "kept", "risk": "high", "checks": [{"id": "api", "expect": [{"contains": "kept"}]}]}]}),
    );
    let (code, report) = project.map(&["--proposal", &file, "--apply"]);
    assert_eq!(code, 3, "{report}");
    assert_eq!(project.read(PAGE), HAND_PAGE);
    let asked = report["actions"].as_array().unwrap().iter().find(|a| a["action"] == "needs_decision").unwrap();
    assert_eq!(asked["fields"], json!(["criteria", "result", "risk", "checks.api.expect"]));
    assert_eq!(asked["from"]["result"], "sent");
    assert_eq!(asked["to"]["result"], "kept");
    let token = asked["token"].as_str().unwrap().to_string();
    assert!(token.starts_with("send/send@") && token.contains('>'), "{token}");
    let decision = json!({"id": "0b6f0000-0000-4000-8000-000000000001", "type": "decide", "date": "2026-01-01T00:00:00.000Z", "decision": format!("Change {token}."), "rationale": "the owner"});
    project.write(".bee/decisions.jsonl", &format!("{decision}\n"));
    let (code, report) = project.map(&["--proposal", &file, "--apply"]);
    assert_eq!(code, 0, "{report}");
    let page = project.read(PAGE);
    assert!(page.contains("\"result\": \"kept\"") && page.contains("\"risk\": \"high\"") && page.contains("no mail leaves"), "{page}");
}

#[test]
fn a_failed_write_puts_each_file_back_and_the_next_run_completes() {
    let project = Project::new();
    let index = "# Features\n\n## Pages\n";
    project.write(INDEX, index);
    let file = project.propose("send", &proposal(vec![behavior("send", "node check.js")]));
    mode(&project, INDEX, 0o444);
    let (code, report) = project.map(&["--proposal", &file, "--apply"]);
    assert_eq!(code, 1, "{report}");
    assert_eq!(report["files_written"], json!([]));
    assert!(!project.root.join(PAGE).exists());
    assert!(!project.root.join(".bee/verify/verify-app/SKILL.md").exists());
    assert_eq!(project.read(INDEX), index);
    mode(&project, INDEX, 0o644);
    assert_eq!(project.map(&["--proposal", &file, "--apply"]).0, 0);
    project.write(INDEX, index);
    std::fs::remove_file(project.root.join(COPY)).unwrap();
    assert_eq!(project.map(&["--apply"]).0, 0);
    assert_eq!(project.read(INDEX).matches("(send.md)").count(), 1);
    assert_eq!(project.read(COPY), project.read(PAGE));
    let pages = std::fs::read_dir(project.root.join(".bee/verify/verify-app/features")).unwrap().count();
    assert_eq!(pages, 2);
}

#[test]
fn a_check_that_pushes_through_a_script_is_not_written() {
    let project = Project::new();
    project.write("scripts/ship.sh", "#!/bin/sh\ngit push origin main\n");
    let file = project.propose("send", &proposal(vec![behavior("send", "node check.js"), behavior("ship", "sh scripts/ship.sh")]));
    let (code, report) = project.map(&["--proposal", &file, "--apply"]);
    assert_eq!(code, 3, "{report}");
    let blocked = report["actions"].as_array().unwrap().iter().find(|a| a["action"] == "blocked").unwrap();
    assert!(blocked["why"].as_str().unwrap().starts_with("run_refused"), "{blocked}");
    let page = project.read(PAGE);
    assert!(page.contains("node check.js") && !page.contains("ship.sh"), "{page}");
}

#[test]
fn two_processes_that_add_behaviors_at_one_time_keep_both() {
    let project = Project::new();
    project.write(PAGE, HAND_PAGE);
    let names: Vec<String> = (0..6).map(|n| format!("part-{n}")).collect();
    let files: Vec<String> = names.iter().map(|n| project.propose(n, &json!({"feature": "send", "behaviors": [{"id": n, "line": format!("{n} link")}]}))).collect();
    let running: Vec<_> = files.iter().map(|f| project.start(&["--proposal", f, "--apply"])).collect();
    for child in running {
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stdout));
    }
    let page = project.read(PAGE);
    for name in names {
        assert!(page.contains(&format!("\"id\": \"{name}\"")) && page.contains(&format!("- {name} link")), "{name}: {page}");
    }
}

#[test]
fn a_killed_write_does_not_delay_the_next_one() {
    let project = Project::new();
    let file = project.propose("send", &proposal(vec![behavior("send", "node check.js")]));
    project.write("../stall/git", "#!/bin/sh\nif ls .bee/locks/feature-map* >/dev/null 2>&1; then : >\"$STALLED\"; exec sleep 30; fi\nPATH=\"$REAL_PATH\" exec git \"$@\"\n");
    mode(&project, "../stall/git", 0o755);
    let stalled = project.root.join("../stalled");
    let real = std::env::var("PATH").unwrap();
    let mut held = project
        .command(&["--proposal", &file, "--apply"])
        .env("PATH", format!("{}:{real}", project.root.join("../stall").display()))
        .env("REAL_PATH", &real)
        .env("STALLED", &stalled)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let waiting = Instant::now();
    while !stalled.exists() {
        assert!(held.try_wait().unwrap().is_none() && waiting.elapsed() < Duration::from_secs(20), "the write never stopped under the lock");
        std::thread::sleep(Duration::from_millis(20));
    }
    held.kill().unwrap();
    held.wait().unwrap();
    let start = Instant::now();
    let (code, report) = project.map(&["--proposal", &file, "--apply"]);
    assert_eq!(code, 0, "{report}");
    assert!(start.elapsed() < Duration::from_secs(4), "{:?}", start.elapsed());
    assert!(project.read(PAGE).contains("node check.js"));
}

#[test]
fn a_cell_draft_shows_its_criteria_and_is_written_only_when_the_cell_is_approved() {
    let project = Project::new();
    project.commit();
    let cell = |status: &str| {
        let cell = json!({"id": "api-1", "feature": "send-mail", "title": "Gửi thư", "role": "code", "status": status, "files": ["src/send.js"], "must_haves": {"truths": ["a mail leaves"]}});
        project.write(".bee/cells/api-1.json", &cell.to_string());
    };
    cell("open");
    let (code, report) = project.map(&["--cell", "api-1", "--apply"]);
    assert_eq!(code, 3, "{report}");
    assert!(!project.root.join(".bee/verify").exists());
    cell("claimed");
    let (code, report) = project.map(&["--cell", "api-1", "--apply"]);
    assert_eq!(code, 0, "{report}");
    let page = project.read(".bee/verify/verify-app/features/send-mail.md");
    assert!(page.contains("send-mail/api-1#1: a mail leaves") && page.contains("\"id\": \"gui-thu\""), "{page}");
}

#[test]
fn a_new_check_with_only_an_exit_code_is_written_with_a_gap_and_stays_mapped() {
    let project = Project::new();
    let checks = HAND_PAGE.lines().find(|line| line.contains("\"checks\"")).unwrap();
    project.write(PAGE, &HAND_PAGE.replace(checks, "         \"checks\": []}"));
    let dead = json!({"id": "code", "method": "command", "run": "node check.js", "expect": [{"exit": 0}], "cost": {"secs": 2, "starts": []}});
    let part = json!({"id": "send", "checks": [dead]});
    let file = project.propose("dead", &json!({"feature": "send", "behaviors": [part]}));
    for extra in [&[][..], &["--apply"][..]] {
        let (_, report) = project.map(&[&["--proposal", file.as_str()], extra].concat());
        let gap = report["gaps"].as_array().unwrap().iter().find(|g| g["detail"].as_str().unwrap().starts_with("check code can never pass"));
        let gap = gap.unwrap_or_else(|| panic!("{report}"));
        assert_eq!((gap["feature"].as_str(), gap["behavior"].as_str()), (Some("send"), Some("send")), "{gap}");
        assert!(["`contains`", "`json` with `equals`", "`same_as`"].iter().all(|fix| gap["detail"].as_str().unwrap().contains(fix)), "{gap}");
    }
    assert!(project.read(PAGE).replace(' ', "").contains("\"id\":\"code\""), "{}", project.read(PAGE));
    let (_, report) = project.map(&[]);
    let state = report["behaviors"].as_array().unwrap().iter().find(|b| b["behavior"] == "send").unwrap();
    assert_eq!(state["state"], "mapped", "{report}");
}

fn exit_only_page() -> String {
    HAND_PAGE.replace("[{\"contains\": \"sent\"}]", "[{\"exit\": 0}]")
}

fn expecting(project: &Project, name: &str, expect: Value) -> String {
    project.propose(name, &json!({"feature": "send", "behaviors": [{"id": "send", "checks": [{"id": "api", "expect": expect}]}]}))
}

fn next_token(report: &Value) -> String {
    let next = report["next"].as_array().unwrap().iter().filter_map(Value::as_str).find(|n| n.starts_with("bee decisions log")).unwrap_or_else(|| panic!("{report}"));
    next.split('"').nth(1).unwrap().strip_suffix(": <why>").unwrap().to_string()
}

fn decide(project: &Project, token: &str) {
    let decision = json!({"id": "0b6f0000-0000-4000-8000-000000000002", "type": "decide", "date": "2026-01-01T00:00:00.000Z", "decision": format!("Change {token}."), "rationale": "the owner"});
    project.write(".bee/decisions.jsonl", &format!("{decision}\n"));
}

#[test]
fn an_added_expect_item_needs_no_decision_and_a_changed_or_removed_one_does() {
    let project = Project::new();
    project.write(PAGE, &exit_only_page());
    let file = expecting(&project, "add", json!([{"contains": "sent"}, {"exit": 0}]));
    let (code, report) = project.map(&["--proposal", &file, "--apply"]);
    assert_eq!(code, 0, "{report}");
    let page = project.read(PAGE);
    assert!(page.contains("\"expect\": [{\"exit\": 0},"), "{page}");
    assert!(page.replace([' ', '\n'], "").contains("[{\"exit\":0},{\"contains\":\"sent\"}]"), "{page}");
    for (name, expect) in [("changed", json!([{"exit": 0}, {"contains": "kept"}])), ("removed", json!([{"contains": "sent"}])), ("code", json!([{"exit": 1}, {"contains": "sent"}]))] {
        let file = expecting(&project, name, expect);
        let (code, report) = project.map(&["--proposal", &file, "--apply"]);
        assert_eq!(code, 3, "{name}: {report}");
        assert_eq!(project.read(PAGE), page, "{name}");
    }
}

#[test]
fn a_cell_adds_an_expect_item_to_a_present_check_without_a_decision() {
    let project = Project::new();
    project.write(PAGE, &exit_only_page());
    project.commit();
    let part = json!({"id": "send", "checks": [{"id": "api", "expect": [{"exit": 0}, {"contains": "sent"}]}]});
    let cell = json!({"id": "api-1", "feature": "send", "title": "Send", "role": "code", "status": "claimed", "files": ["src/send.js"], "map": {"behaviors": [part]}});
    project.write(".bee/cells/api-1.json", &cell.to_string());
    let (code, report) = project.map(&["--cell", "api-1", "--apply"]);
    assert_eq!(code, 0, "{report}");
    assert!(project.read(PAGE).contains("\"contains\""), "{report}");
}

#[test]
fn a_first_business_value_of_a_report_has_the_decision_command_and_is_named_once() {
    let project = Project::new();
    project.write(PAGE, HAND_PAGE);
    let new = json!({"id": "resend", "line": "Resend link", "result": "sent again", "risk": "low"});
    let file = project.propose("first", &json!({"feature": "send", "behaviors": [new]}));
    for extra in [&[][..], &["--apply"][..], &["--apply"][..]] {
        let (_, report) = project.map(&[&["--proposal", file.as_str()], extra].concat());
        assert!(next_token(&report).starts_with("send/resend@"), "{report}");
        let details: Vec<&str> = report["gaps"].as_array().unwrap().iter().filter(|g| g["behavior"] == "resend").filter_map(|g| g["detail"].as_str()).collect();
        for value in ["criteria", "result", "risk"] {
            assert_eq!(details.iter().flat_map(|d| d.split([' ', ','])).filter(|w| *w == value).count(), 1, "{value}: {details:?}");
        }
    }
    let (_, report) = project.map(&["--proposal", &file]);
    decide(&project, &next_token(&report));
    let (code, report) = project.map(&["--proposal", &file, "--apply"]);
    assert_eq!(code, 0, "{report}");
    assert!(project.read(PAGE).contains("sent again"), "{}", project.read(PAGE));
}

#[test]
fn the_token_after_an_apply_that_added_an_expect_item_is_the_one_that_works() {
    let project = Project::new();
    project.write(PAGE, &exit_only_page());
    let part = json!({"id": "send", "result": "kept", "checks": [{"id": "api", "expect": [{"exit": 0}, {"contains": "kept"}]}]});
    let file = project.propose("both", &json!({"feature": "send", "behaviors": [part]}));
    let (code, report) = project.map(&["--proposal", &file, "--apply"]);
    assert_eq!(code, 3, "{report}");
    decide(&project, &next_token(&report));
    let (code, report) = project.map(&["--proposal", &file, "--apply"]);
    assert_eq!(code, 0, "{report}");
    assert!(project.read(PAGE).contains("\"result\": \"kept\""), "{}", project.read(PAGE));
}

#[test]
fn a_proposal_names_only_its_pages_and_counts_the_other_open_points() {
    let project = Project::new();
    project.write(".bee/verify/verify-app/features/other.md", "# Other\n\n```json bee-map\n{\"paths\": [\"gone/**\"], \"behaviors\": [{\"id\": \"lost\"}]}\n```\n");
    project.commit();
    let (_, whole) = project.map(&[]);
    let elsewhere = ["actions", "gaps"].iter().flat_map(|key| whole[*key].as_array().unwrap()).filter(|p| p["feature"] == "other").count();
    assert!(elsewhere > 1, "{whole}");
    let file = project.propose("send", &proposal(vec![behavior("send", "node check.js")]));
    let line = format!("{elsewhere} other open points");
    for extra in [&[][..], &["--apply"][..]] {
        let (_, report) = project.map(&[&["--proposal", file.as_str()], extra].concat());
        let named: Vec<&Value> = ["actions", "gaps"].iter().flat_map(|key| report[*key].as_array().unwrap()).collect();
        assert!(named.iter().all(|p| p["feature"] != "other"), "{report}");
        if extra.is_empty() {
            assert!(report["limits"].to_string().contains(&line), "{line}: {report}");
        }
    }
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_bee"))
        .args(["verify", "map", "--proposal", &file])
        .current_dir(&project.root)
        .env("HOME", project.root.parent().unwrap())
        .env("BEEHIVE_CONFIG_DIR", project.root.parent().unwrap().join("config"))
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(!text.contains("other/") && !text.contains("gap other") && text.contains("other open points"), "{text}");
}

#[test]
fn an_unknown_key_refuses_the_whole_proposal() {
    let project = Project::new();
    let file = project.propose("bad", &json!({"feature": "send", "behaviour": []}));
    let (code, report) = project.map(&["--proposal", &file, "--apply"]);
    assert_eq!((code, report["kind"].as_str()), (2, Some("invalid_proposal")), "{report}");
    assert!(!project.root.join(".bee/verify").exists());
}

fn assert_nothing_written(code: i32, report: &Value) {
    assert_eq!(code, 1, "{report}");
    assert_eq!(report["schema"], "bee-map/1", "{report}");
    assert_eq!(report["files_written"], json!([]), "{report}");
    assert!(actions(report).contains(&"create".to_string()), "{report}");
    assert!(report["actions"].as_array().unwrap().iter().all(|a| a["written"] == false), "{report}");
    assert!(report["limits"].as_array().unwrap().iter().any(|l| l.as_str().unwrap().starts_with("write_failed:")), "{report}");
}

#[test]
fn an_apply_in_a_read_only_project_names_the_actions_that_wait() {
    let project = Project::new();
    let file = project.propose("send", &proposal(vec![behavior("send", "node check.js")]));
    project.commit();
    let folders = ["", ".bee", "src"];
    for folder in folders {
        mode(&project, folder, 0o555);
    }
    let (code, report) = project.map(&["--proposal", &file, "--apply"]);
    for folder in folders {
        mode(&project, folder, 0o755);
    }
    assert_nothing_written(code, &report);
    assert!(!project.root.join(".bee/verify").exists());
}

#[test]
fn an_apply_under_a_busy_lock_names_the_actions_that_wait() {
    let project = Project::new();
    let file = project.propose("send", &proposal(vec![behavior("send", "node check.js")]));
    project.write(".bee/locks/feature-map", "");
    let held = std::fs::File::options().write(true).open(project.root.join(".bee/locks/feature-map")).unwrap();
    held.lock().unwrap();
    let (code, report) = project.map(&["--proposal", &file, "--apply"]);
    drop(held);
    assert_nothing_written(code, &report);
    assert!(!project.root.join(PAGE).exists());
}
