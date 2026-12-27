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
    let next = report["next"].as_array().unwrap().iter().filter_map(Value::as_str).find(|n| n.starts_with("different: ")).unwrap_or_else(|| panic!("{report}"));
    let said = report["next"].to_string();
    assert!(said.contains("you may end with unverified") && said.contains("is a note and no approval") && !said.contains("bee decisions log --decision"), "{report}");
    next.split_once("; token ").unwrap().1.to_string()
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
fn a_first_business_value_of_a_report_has_its_token_and_is_named_once() {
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
    assert!(report["actions"].to_string().contains("a logged decision is a note and no approval, so acceptance stays unverified"), "{report}");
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

fn bee_in(project: &Project, folder: &str, args: &[&str]) -> Value {
    let out = project.command(&[]).get_envs().fold(std::process::Command::new(env!("CARGO_BIN_EXE_bee")), |mut command, (key, value)| {
        command.env(key, value.unwrap());
        command
    })
    .args(args)
    .arg("--json")
    .current_dir(project.root.join(folder))
    .output()
    .unwrap();
    serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{args:?}: {}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
}

fn state_in(project: &Project, folder: &str, id: &str) -> String {
    let report = bee_in(project, folder, &["verify", "map"]);
    report["behaviors"].as_array().unwrap().iter().find(|b| b["behavior"] == id).unwrap()["state"].as_str().unwrap().to_string()
}

fn proof_page(behaviors: Vec<(&str, &str, &str)>) -> String {
    let behaviors: Vec<Value> = behaviors
        .into_iter()
        .map(|(id, stage, wanted)| {
            json!({"id": id, "line": format!("{id} button"), "criteria": [format!("{id} works")], "result": "sent", "risk": "low", "paths": [format!("src/{id}.js")],
                "checks": [{"id": "c", "method": "command", "stage": stage, "run": format!("cat src/{id}.js"), "expect": [{"contains": wanted}], "cost": {"secs": 1, "starts": []}}]})
        })
        .collect();
    format!("# Send\n\n```json bee-map\n{}\n```\n", json!({"behaviors": behaviors}))
}

#[test]
fn a_line_that_a_person_saves_during_a_write_is_merged_and_kept() {
    let project = Project::new();
    project.write("src/old.js", "export default 1\n");
    project.write(PAGE, &HAND_PAGE.replace("src/**", "src/old.js"));
    project.commit();
    project.git(&["mv", "src/old.js", "src/new.js"]);
    let found = std::process::Command::new("sh").args(["-c", "command -v git"]).output().unwrap();
    let real = String::from_utf8(found.stdout).unwrap().trim().to_string();
    let shim = format!("#!/bin/sh\ncase \" $* \" in *\" diff -M \"*) [ -e ../saved ] || {{ : > ../saved; echo 'A line of a person.' >> {PAGE}; }};; esac\nexec {real} \"$@\"\n");
    project.write("../shim/git", &shim);
    mode(&project, "../shim/git", 0o755);
    let path = format!("{}:{}", project.root.join("../shim").display(), std::env::var("PATH").unwrap());
    let out = project.command(&["--apply"]).env("PATH", path).output().unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stdout));
    assert!(project.root.join("../saved").exists());
    let page = project.read(PAGE);
    assert!(page.contains("A line of a person.") && page.contains("src/new.js"), "{page}");
    assert_eq!(project.read(COPY), page);
}

#[test]
fn a_run_in_another_worktree_does_not_hide_the_proof_of_this_one() {
    let project = Project::new();
    project.write(PAGE, &proof_page(vec![("send", "affected", "value")]));
    project.write("src/send.js", "value 0\n");
    project.commit();
    for name in ["one", "two"] {
        project.git(&["worktree", "add", "-q", "-b", name, &format!("../{name}")]);
        project.write(&format!("../{name}/src/send.js"), &format!("value {name}\n"));
        project.git(&["-C", &format!("../{name}"), "commit", "-q", "-am", name]);
    }
    bee_in(&project, "../one", &["verify", "affected", "--base", "main"]);
    assert_eq!(state_in(&project, "../one", "send"), "verified");
    bee_in(&project, "../two", &["verify", "affected", "--base", "main"]);
    assert_eq!(state_in(&project, "../two", "send"), "verified");
    assert_eq!(state_in(&project, "../one", "send"), "verified");
}

#[test]
fn a_record_with_a_self_given_approval_verifies_no_behavior() {
    let project = Project::new();
    project.write(PAGE, &proof_page(vec![("send", "affected", "value")]));
    project.write("src/send.js", "value 0\n");
    project.commit();
    project.write("src/send.js", "value 1\n");
    project.commit();
    let run = bee_in(&project, "", &["verify", "affected", "--base", "HEAD~1"]);
    assert_eq!(state_in(&project, "", "send"), "verified");
    let path = format!(".bee/verdict-runs/{}/record.json", run["run_id"].as_str().unwrap());
    let clean = project.read(&path);
    let marks = [("map_approval", json!({"reason": "r", "approved_by": "owner"})), ("reasons", json!(["map_change_accepted: r (approved by owner)"]))];
    for (key, value) in marks {
        let mut stored: Value = serde_json::from_str(&clean).unwrap();
        stored[key] = value;
        project.write(&path, &stored.to_string());
        assert_ne!(state_in(&project, "", "send"), "verified", "{key}");
        assert_eq!(project.read(&path), stored.to_string());
    }
    project.write(&path, &clean);
    assert_eq!(state_in(&project, "", "send"), "verified");
}

#[test]
fn a_behavior_with_only_full_checks_is_proven_by_a_full_run_that_fails_elsewhere() {
    let project = Project::new();
    project.write("src/send.js", "value 1\n");
    project.write("src/other.js", "value 1\n");
    project.write(PAGE, &proof_page(vec![("send", "full", "value"), ("other", "affected", "never")]));
    project.commit();
    project.write("src/send.js", "value 2\n");
    project.commit();
    bee_in(&project, "", &["verify", "full"]);
    assert_eq!(state_in(&project, "", "send"), "verified");
    project.write("src/send.js", "value 3\n");
    project.commit();
    assert_eq!(state_in(&project, "", "send"), "stale");
    bee_in(&project, "", &["verify", "full"]);
    assert_eq!(state_in(&project, "", "send"), "verified");
}

#[test]
fn a_journal_that_cannot_be_written_is_a_failed_write_that_names_it() {
    let project = Project::new();
    let file = project.propose("send", &proposal(vec![behavior("send", "node check.js")]));
    assert_eq!(project.map(&["--proposal", &file, "--apply"]).0, 0);
    let page = format!("{}more\n", project.read(PAGE));
    project.write(PAGE, &page);
    std::fs::create_dir_all(project.root.join(".bee/cache")).unwrap();
    mode(&project, ".bee/cache", 0o555);
    let (code, report) = project.map(&["--apply"]);
    mode(&project, ".bee/cache", 0o755);
    assert_eq!(code, 1, "{report}");
    assert!(report["limits"].to_string().contains("onboard-copy-journal.json"), "{report}");
    assert_eq!(project.read(PAGE), page);
}

#[test]
fn a_write_keeps_the_line_end_of_each_line_of_a_page_with_both_kinds() {
    let notes_crlf = HAND_PAGE.replacen("# Send\n\nA note of the owner: keep me.\n", "# Send\r\n\r\nA note of the owner: keep me.\r\n", 1);
    let block_crlf = HAND_PAGE.replace('\n', "\r\n").replace("- slow on Mondays\r\n", "- slow on Mondays\n");
    for before in [notes_crlf, block_crlf] {
        let project = Project::new();
        project.write(PAGE, &before);
        let file = project.propose("more", &json!({"feature": "send", "behaviors": [{"id": "resend", "line": "Resend link"}]}));
        let (code, report) = project.map(&["--proposal", &file, "--apply"]);
        assert_eq!(code, 0, "{report}");
        let after = project.read(PAGE);
        let mut lines = after.split_inclusive('\n');
        for line in before.split_inclusive('\n') {
            let joined = line.replacen(['\r', '\n'], "", 2);
            assert!(lines.any(|now| now == line || (now.replacen(['\r', '\n'], "", 2) == format!("{joined},") && now.ends_with("\r\n") == line.ends_with("\r\n"))), "lost {line:?} in {after:?}");
        }
        let block = after.split("```json bee-map").nth(1).unwrap().split("```").next().unwrap();
        let crlf = before.contains("\"paths\": [\"src/**\"],\r\n");
        assert_eq!(block.matches("\r\n").count(), if crlf { block.matches('\n').count() } else { 0 }, "{block:?}");
    }
}

#[test]
fn a_page_is_never_written_past_the_read_limit_and_a_page_over_it_has_a_gap() {
    const LIMIT: usize = 1024 * 1024;
    let project = Project::new();
    let near = format!("{HAND_PAGE}{}\n", "w".repeat(LIMIT - HAND_PAGE.len() - 60));
    project.write(PAGE, &near);
    let file = project.propose("more", &json!({"feature": "send", "behaviors": [{"id": "resend", "line": "Resend link"}]}));
    let (code, report) = project.map(&["--proposal", &file, "--apply"]);
    assert_eq!(code, 3, "{report}");
    let blocked = report["actions"].as_array().unwrap().iter().find(|a| a["action"] == "blocked").unwrap();
    assert!(blocked["why"].as_str().unwrap().contains("over the read limit of 1048576 bytes"), "{blocked}");
    assert_eq!(project.read(PAGE), near);
    project.write(PAGE, &format!("{near}{}\n", "w".repeat(200)));
    let (_, report) = project.map(&[]);
    assert!(report["gaps"].as_array().unwrap().iter().any(|g| g["feature"] == "send" && g["detail"].as_str().unwrap().contains("over the read limit")), "{report}");
    let ran = bee_in(&project, "", &["verify", "impact", "--stage", "quick", "--files", "src/send.js"]);
    assert!(ran.to_string().contains("over the read limit"), "{ran}");
}

#[cfg(target_os = "linux")]
fn paged() -> (Project, std::fs::File, String) {
    let project = Project::new();
    project.write(PAGE, HAND_PAGE);
    let file = project.propose("more", &json!({"feature": "send", "behaviors": [{"id": "resend", "line": "Resend link"}]}));
    let held = std::fs::File::options().append(true).open(project.root.join(PAGE)).unwrap();
    (project, held, file)
}

#[cfg(target_os = "linux")]
#[test]
fn a_line_written_through_a_handle_that_was_open_before_the_apply_is_in_the_page_one_time() {
    use std::io::Write as _;
    let (project, mut held, file) = paged();
    let running = project.start(&["--proposal", &file, "--apply"]);
    std::thread::sleep(Duration::from_millis(400));
    held.write_all(b"a late line of the owner\n").unwrap();
    drop(held);
    let out = running.wait_with_output().unwrap();
    let page = project.read(PAGE);
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stdout));
    assert_eq!(page.matches("a late line of the owner\n").count(), 1, "{page}");
    assert!(page.contains("Resend link"), "{page}");
}

#[cfg(target_os = "linux")]
#[test]
fn a_page_that_stays_open_is_a_failed_write_that_names_it_and_keeps_the_handle_on_the_page() {
    use std::io::Write as _;
    let (project, mut held, file) = paged();
    let start = Instant::now();
    let (code, report) = project.map(&["--proposal", &file, "--apply"]);
    assert!(start.elapsed() >= Duration::from_secs(2), "{report}");
    assert_eq!(code, 1, "{report}");
    assert!(report["limits"].to_string().contains("features/send.md is held open"), "{report}");
    assert_eq!(project.read(PAGE), HAND_PAGE);
    held.write_all(b"still mine\n").unwrap();
    assert_eq!(project.read(PAGE), format!("{HAND_PAGE}still mine\n"));
}

#[test]
fn the_next_apply_completes_a_write_that_was_killed_after_the_swap() {
    use std::os::unix::fs::MetadataExt as _;
    let project = Project::new();
    let bee_text = HAND_PAGE.replace("# Send", "# Send mail");
    project.write(PAGE, &bee_text);
    let old = ".bee/tmp/map-1-0.tmp";
    project.write(old, &format!("{HAND_PAGE}\nsaved before the kill\n"));
    let ino = std::fs::metadata(project.root.join(PAGE)).unwrap().ino();
    let head = json!({"rel": PAGE, "ino": ino, "base": HAND_PAGE.len(), "ours": bee_text.len()});
    project.write(&format!("{old}.swap"), &format!("{head}\n{HAND_PAGE}{bee_text}"));
    let (code, report) = project.map(&["--apply"]);
    assert_eq!(code, 0, "{report}");
    let page = project.read(PAGE);
    assert_eq!(page.matches("saved before the kill").count(), 1, "{page}");
    assert!(page.starts_with("# Send mail\n"), "{page}");
    assert!(!project.root.join(old).exists() && !project.root.join(format!("{old}.swap")).exists());
}
