use super::Project;
use serde_json::{json, Value};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

const FEATURES: &str = ".bee/verify/verify-app/features";
const HOST_ENV: [&str; 2] = ["PASEO_AGENT_ID", "PASEO_CLI"];

fn bee(project: &Project, dir: &std::path::Path, args: &[&str]) -> Output {
    let home = project.root.parent().unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_bee"));
    HOST_ENV.iter().for_each(|name| {
        command.env_remove(name);
    });
    command.args(args).current_dir(dir).env("HOME", home).env("BEEHIVE_CONFIG_DIR", home.join("config")).output().unwrap()
}

fn said(out: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr))
}

fn answer(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{}", said(out)))
}

fn git(dir: &std::path::Path, args: &[&str]) -> String {
    let out = Command::new("git").args(args).current_dir(dir).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", said(&out));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn proposal(feature: &str, behavior: &str, criterion: &str) -> Value {
    json!({"feature": feature, "title": feature, "paths": ["src/**"], "behaviors": [{"id": behavior, "line": format!("Button {behavior}"), "criteria": [criterion], "result": "seen", "risk": "low"}]})
}

fn apply(project: &Project, dir: &std::path::Path, name: &str, value: &Value) {
    let path = project.propose(name, value);
    let path = project.root.join(path);
    let out = bee(project, dir, &["verify", "map", "--apply", "--proposal", path.to_str().unwrap()]);
    assert!(matches!(out.status.code(), Some(0 | 3)), "{}", said(&out));
}

fn seeded() -> Project {
    let project = Project::new();
    project.write(".bee/config.json", r#"{"uat_stop":"off"}"#);
    project.commit();
    project
}

fn branch(project: &Project, feature: &str) -> (String, PathBuf) {
    let made = answer(&bee(project, &project.root, &["worktree", "new", "--feature", feature, "--json"]));
    let id = made["id"].as_str().unwrap_or_else(|| panic!("{made}")).to_string();
    let at = PathBuf::from(made["worktreeRoot"].as_str().or_else(|| made["path"].as_str()).unwrap_or_else(|| panic!("{made}")));
    (id, at)
}

fn work(project: &Project, at: &std::path::Path, name: &str, value: &Value) {
    apply(project, at, name, value);
    git(at, &["add", "-A", "--", ".bee/verify"]);
    git(at, &["commit", "-q", "-m", name]);
}

fn merge(project: &Project, id: &str) -> (bool, Value) {
    let out = bee(project, &project.root, &["worktree", "merge", "--id", id, "--json"]);
    let value = answer(&out);
    (value["ok"] == true, value)
}

fn clean(project: &Project) -> String {
    git(&project.root, &["status", "--porcelain", "--", ".bee/verify", ".claude", ".agents", "shared", "src"])
}

fn once(text: &str, needle: &str) {
    assert_eq!(text.matches(needle).count(), 1, "{needle} in {text}");
}

#[test]
fn two_branches_with_different_behaviors_and_pages_merge_with_each_index_line_once() {
    let project = seeded();
    apply(&project, &project.root, "base", &proposal("drafts", "open-draft", "the draft opens"));
    project.commit();
    let (first, one) = branch(&project, "one");
    let (second, two) = branch(&project, "two");
    work(&project, &one, "one", &proposal("drafts", "send-draft", "the draft is sent"));
    work(&project, &one, "one-page", &proposal("export", "export-csv", "the file arrives"));
    work(&project, &two, "two", &proposal("drafts", "drop-draft", "the draft is gone"));
    work(&project, &two, "two-page", &proposal("search", "find-draft", "the draft is found"));
    for id in [first, second] {
        let (ok, value) = merge(&project, &id);
        assert!(ok, "{value}");
    }
    let page = project.read(&format!("{FEATURES}/drafts.md"));
    for behavior in ["open-draft", "send-draft", "drop-draft"] {
        once(&page, &format!("\"id\": \"{behavior}\""));
        once(&page, &format!("- Button {behavior}"));
    }
    let index = project.read(&format!("{FEATURES}/README.md"));
    for name in ["drafts", "export", "search"] {
        once(&index, &format!("({name}.md)"));
    }
    assert_eq!(project.read(".claude/skills/verify-app/features/README.md"), index);
    assert_eq!(clean(&project), "");
}

#[test]
fn one_criterion_with_two_values_aborts_and_names_both() {
    let project = seeded();
    let block = json!({"behaviors": [{"id": "open-draft", "line": "Button open", "criteria": ["f/c#1: the draft opens"], "result": "seen", "risk": "low"}]});
    project.write(&format!("{FEATURES}/drafts.md"), &format!("# Drafts\n\n```json bee-map\n{}\n```\n", serde_json::to_string_pretty(&block).unwrap()));
    project.commit();
    let (first, one) = branch(&project, "one");
    let (second, two) = branch(&project, "two");
    let changed = |to: &str, at: &std::path::Path| {
        let path = at.join(FEATURES).join("drafts.md");
        let page = std::fs::read_to_string(&path).unwrap().replace("the draft opens", to);
        std::fs::write(&path, page).unwrap();
        git(at, &["commit", "-q", "-am", to]);
    };
    changed("it opens in one second", &one);
    changed("it opens in a new tab", &two);
    assert!(merge(&project, &first).0);
    let before = (git(&project.root, &["rev-parse", "HEAD"]), project.read(&format!("{FEATURES}/drafts.md")));
    let (ok, value) = merge(&project, &second);
    assert!(!ok, "{value}");
    let message = value["message"].as_str().unwrap();
    assert!(message.contains("it opens in one second") && message.contains("it opens in a new tab"), "{message}");
    assert_eq!((git(&project.root, &["rev-parse", "HEAD"]), project.read(&format!("{FEATURES}/drafts.md"))), before);
    assert_eq!(clean(&project), "");
    assert!(!project.root.join(".git/MERGE_HEAD").exists());
}

fn two_edits_of_one_plain_line(first_to: &[&str], second_to: &[&str]) -> (Project, bool, Value) {
    let project = seeded();
    let block = json!({"behaviors": [{"id": "open-draft", "line": "Button open", "criteria": ["the draft opens"], "result": "seen", "risk": "low"}]});
    project.write(&format!("{FEATURES}/drafts.md"), &format!("# Drafts\n\n```json bee-map\n{}\n```\n", serde_json::to_string_pretty(&block).unwrap()));
    project.commit();
    let (first, one) = branch(&project, "one");
    let (second, two) = branch(&project, "two");
    for (at, lines) in [(&one, first_to), (&two, second_to)] {
        let path = at.join(FEATURES).join("drafts.md");
        let to = lines.iter().map(|l| format!("\"{l}\"")).collect::<Vec<_>>().join(", ");
        let page = std::fs::read_to_string(&path).unwrap().replace("\"the draft opens\"", &to);
        std::fs::write(&path, page).unwrap();
        git(at, &["commit", "-q", "-am", "edit"]);
    }
    assert!(merge(&project, &first).0);
    let (ok, value) = merge(&project, &second);
    (project, ok, value)
}

#[test]
fn two_rewrites_of_one_plain_criterion_abort_and_name_both() {
    let (project, ok, value) = two_edits_of_one_plain_line(&["it opens in one second"], &["it opens in a new tab"]);
    assert!(!ok, "{value}");
    let message = value["message"].as_str().unwrap();
    assert!(message.contains("it opens in one second") && message.contains("it opens in a new tab"), "{message}");
    assert_eq!(clean(&project), "");
}

#[test]
fn two_added_criteria_beside_a_plain_one_join() {
    let (project, ok, value) = two_edits_of_one_plain_line(&["the draft opens", "it is titled"], &["the draft opens", "it is dated"]);
    assert!(ok, "{value}");
    let page = project.read(&format!("{FEATURES}/drafts.md"));
    for line in ["the draft opens", "it is titled", "it is dated"] {
        once(&page, line);
    }
}

fn checked(run: &str) -> Project {
    let project = seeded();
    let mut value = proposal("drafts", "open-draft", "the draft opens");
    value["behaviors"][0]["checks"] = json!([{"id": "open", "method": "command", "run": run, "expect": [{"contains": "sent"}], "observe": "the word sent", "cost": {"secs": 1, "starts": []}}]);
    apply(&project, &project.root, "base", &value);
    let page = format!("{FEATURES}/drafts.md");
    let text = project.read(&page);
    let head = "\"id\": \"open-draft\",";
    assert!(text.contains(head), "{text}");
    project.write(&page, &text.replace(head, &format!("{head} \"criteria\": [\"the draft opens\"], \"result\": \"seen\", \"risk\": \"low\",")));
    project.commit();
    project
}

#[test]
fn clean_is_taken_after_a_full_pass() {
    let project = checked("echo sent");
    let full = bee(&project, &project.root, &["verify", "full", "--json"]);
    let out = record(&project, &["--outcome", "clean", "--scope", "drafts"]);
    assert!(out.status.success(), "{}\n{}", said(&full), said(&out));
}

#[test]
fn clean_is_refused_on_a_failed_or_missing_check_of_the_scope() {
    let project = checked("false");
    let full = bee(&project, &project.root, &["verify", "full", "--json"]);
    let refused = record(&project, &["--outcome", "clean", "--scope", "drafts"]);
    assert!(!refused.status.success() && said(&refused).contains("failed drafts/open-draft/open"), "{}\n{}", said(&full), said(&refused));
    assert!(record(&project, &["--outcome", "clean", "--scope", "other"]).status.success());
    let runs = project.root.join(".bee/verdict-runs");
    let at = std::fs::read_dir(&runs).unwrap().next().unwrap().unwrap().path().join("record.json");
    let mut saved: Value = serde_json::from_slice(&std::fs::read(&at).unwrap()).unwrap();
    saved["planned"] = json!([]);
    saved["missing"] = json!([{"feature": "drafts", "behavior": "open-draft", "check": "open", "state": "missing", "reason": "not_run"}]);
    saved["conclusion"] = json!("unverified");
    std::fs::write(&at, saved.to_string()).unwrap();
    let refused = record(&project, &["--outcome", "clean"]);
    assert!(!refused.status.success() && said(&refused).contains("missing drafts/open-draft/open"), "{}", said(&refused));
}

#[test]
fn a_product_conflict_beside_a_map_conflict_aborts() {
    let project = seeded();
    let (first, one) = branch(&project, "one");
    let (second, two) = branch(&project, "two");
    for (at, name) in [(&one, "one"), (&two, "two")] {
        std::fs::write(at.join("src/send.js"), format!("export default '{name}'\n")).unwrap();
        git(at, &["commit", "-q", "-am", name]);
        work(&project, at, name, &proposal(name, "go", "it goes"));
    }
    assert!(merge(&project, &first).0);
    let head = git(&project.root, &["rev-parse", "HEAD"]);
    let (ok, value) = merge(&project, &second);
    assert!(!ok, "{value}");
    assert_eq!(value["code"], "MERGE_CONFLICT");
    assert_eq!(git(&project.root, &["rev-parse", "HEAD"]), head);
    assert_eq!(project.read("src/send.js"), "export default 'one'\n");
    assert_eq!(clean(&project), "");
}

#[test]
fn an_untracked_seed_in_main_does_not_stop_the_first_merge() {
    let project = seeded();
    let (id, at) = branch(&project, "one");
    work(&project, &at, "one", &proposal("drafts", "open-draft", "the draft opens"));
    apply(&project, &project.root, "seed", &proposal("home", "open-home", "home opens"));
    assert_ne!(clean(&project), "");
    let (ok, value) = merge(&project, &id);
    assert!(ok, "{value}");
    let index = project.read(&format!("{FEATURES}/README.md"));
    for name in ["drafts", "home"] {
        once(&index, &format!("({name}.md)"));
    }
    assert_eq!(project.read(".claude/skills/verify-app/features/README.md"), index);
    assert_eq!(clean(&project), "");
}

fn due(project: &Project) -> Value {
    answer(&bee(project, &project.root, &["upkeep", "due", "--kind", "verify", "--json"]))["items"][0].clone()
}

fn codes(item: &Value, key: &str) -> Vec<String> {
    item[key].as_array().unwrap().iter().map(|r| r["code"].as_str().unwrap().to_string()).collect()
}

fn record(project: &Project, args: &[&str]) -> Output {
    let mut all = vec!["upkeep", "record", "--kind", "verify"];
    all.extend_from_slice(args);
    bee(project, &project.root, &all)
}

#[test]
fn a_blocked_run_waits_for_a_changed_condition_and_clean_needs_a_closed_scope() {
    let project = seeded();
    apply(&project, &project.root, "base", &proposal("drafts", "open-draft", "the draft opens"));
    project.commit();
    assert!(codes(&due(&project), "reasons").contains(&"map_gaps".to_string()), "{}", due(&project));
    let refused = record(&project, &["--outcome", "clean", "--scope", "drafts"]);
    assert!(!refused.status.success(), "{}", said(&refused));
    assert!(record(&project, &["--outcome", "blocked", "--note", "no account"]).status.success());
    let item = due(&project);
    assert_eq!(item["due"], false, "{item}");
    assert!(codes(&item, "info").contains(&"blocked_pending".to_string()), "{item}");
    let page = format!("{FEATURES}/drafts.md");
    project.write(&page, &format!("{}\nA new note.\n", project.read(&page)));
    assert_eq!(due(&project)["due"], true, "{}", due(&project));
}

#[test]
fn after_a_blocked_run_a_file_of_an_open_behavior_makes_verify_due_and_another_file_does_not() {
    let project = seeded();
    apply(&project, &project.root, "base", &proposal("drafts", "open-draft", "the draft opens"));
    project.commit();
    let blocked = || {
        assert!(record(&project, &["--outcome", "blocked", "--note", "no account"]).status.success());
        assert_eq!(due(&project)["due"], false, "{}", due(&project));
    };
    blocked();
    for text in ["export default 2\n", "export default 4\n"] {
        project.write("src/send.js", text);
        assert_eq!(due(&project)["due"], true, "{text}: {}", due(&project));
        blocked();
    }
    project.write("tools/other.js", "export default 3\n");
    assert_eq!(due(&project)["due"], false, "{}", due(&project));
}

#[test]
fn a_scoped_clean_run_is_no_success_of_the_whole_project() {
    let project = seeded();
    let mut value = proposal("drafts", "open-draft", "the draft opens");
    value["behaviors"][0]["checks"] = json!([{"id": "open", "method": "command", "run": "true", "expect": [{"exit": 0}], "observe": "the exit code", "cost": {"secs": 1, "starts": []}}]);
    apply(&project, &project.root, "base", &value);
    project.commit();
    let before = codes(&due(&project), "reasons");
    assert!(before.contains(&"never_run".to_string()), "{}", due(&project));
    let out = record(&project, &["--outcome", "clean", "--scope", "other"]);
    assert!(out.status.success(), "{}", said(&out));
    assert!(codes(&due(&project), "reasons").contains(&"never_run".to_string()), "{}", due(&project));
    assert!(record(&project, &["--outcome", "changed"]).status.success());
    assert!(!codes(&due(&project), "reasons").contains(&"never_run".to_string()), "{}", due(&project));
}

#[test]
fn an_old_page_with_no_block_is_information_and_not_a_reason_to_run() {
    let project = seeded();
    project.write(".bee/verify/verify-app/SKILL.md", "# Verify\n");
    project.write(&format!("{FEATURES}/drafts.md"), "# Drafts\n\nOld notes.\n");
    project.commit();
    let item = due(&project);
    assert!(!codes(&item, "reasons").contains(&"map_gaps".to_string()), "{item}");
    assert!(codes(&item, "info").contains(&"map_no_data".to_string()), "{item}");
    let out = record(&project, &["--outcome", "clean"]);
    assert!(out.status.success(), "{}", said(&out));
    let orient = bee(&project, &project.root, &["orient"]);
    assert!(said(&orient).contains("0 open gap"), "{}", said(&orient));
    let map = bee(&project, &project.root, &["verify", "map"]);
    assert!(said(&map).contains("gap drafts: the page has no bee-map block"), "{}", said(&map));
}

#[test]
fn a_missing_cost_does_not_make_upkeep_due_and_does_not_refuse_clean() {
    let project = seeded();
    project.write(".bee/verify/verify-app/SKILL.md", "# Verify\n");
    let block = json!({"paths": ["src/**"], "behaviors": [{"id": "open-draft", "line": "Button open-draft", "criteria": ["the draft opens"], "result": "seen", "risk": "low", "checks": [{"id": "open", "method": "command", "run": "cat src/send.js", "expect": [{"contains": "export"}]}]}]});
    project.write(&format!("{FEATURES}/drafts.md"), &format!("# Drafts\n\n## How to get to it\n\n- Button open-draft\n\n## Driving it\n\n```json bee-map\n{block}\n```\n"));
    project.commit();
    let report = answer(&bee(&project, &project.root, &["verify", "map", "--json"]));
    assert!(report["gaps"].to_string().contains("check open has no cost"), "{report}");
    let item = due(&project);
    assert!(!codes(&item, "reasons").contains(&"map_gaps".to_string()), "{item}");
    let out = record(&project, &["--outcome", "clean"]);
    assert!(out.status.success(), "{}", said(&out));
}

#[test]
fn upkeep_names_the_steps_of_a_renamed_driver_and_writes_nothing() {
    let project = seeded();
    project.write(".bee/verify/verify-app/SKILL.md", "# Verify\n");
    project.write("tools/ask.js", "console.log('export')\n");
    let block = json!({"paths": ["src/**", "tools/ask.js"], "behaviors": [{"id": "open-draft", "line": "Button open-draft", "criteria": ["the draft opens"], "result": "seen", "risk": "low", "checks": [{"id": "open", "method": "command", "run": "node tools/ask.js", "expect": [{"contains": "export"}], "cost": {"secs": 1, "starts": []}}]}]});
    project.write(&format!("{FEATURES}/drafts.md"), &format!("# Drafts\n\n## How to get to it\n\n- Button open-draft\n\n## Driving it\n\n```json bee-map\n{block}\n```\n"));
    project.commit();
    std::fs::rename(project.root.join("tools/ask.js"), project.root.join("tools/drive.js")).unwrap();
    project.commit();
    let before = clean(&project);
    let report = answer(&bee(&project, &project.root, &["verify", "upkeep", "--json"]));
    assert_eq!(report["conclusion"], "changes_needed", "{report}");
    let next = report["next"].to_string();
    for step in [".bee/verify/verify-app/", "keep each criterion and expected result", "bee verify map --apply", "--proposal <file>", "bee verify full", "apart", "bee upkeep record --kind verify --outcome <changed|blocked> --scope drafts"] {
        assert!(next.contains(step), "{step}: {report}");
    }
    let text = said(&bee(&project, &project.root, &["verify", "upkeep"]));
    assert!(text.contains("next: ") && text.contains("bee verify full"), "{text}");
    assert_eq!(due(&project)["invoke"], "bee verify upkeep");
    let listed = said(&bee(&project, &project.root, &["upkeep", "due", "--kind", "verify"]));
    assert!(listed.contains("run: bee verify upkeep") && listed.contains("typed by the owner: /bee-verify-upkeep"), "{listed}");
    assert_eq!(clean(&project), before);
}

fn map_states(project: &Project) -> Vec<(String, String)> {
    let report = answer(&bee(project, &project.root, &["verify", "map", "--json"]));
    report["behaviors"].as_array().unwrap().iter().map(|b| (b["behavior"].as_str().unwrap().to_string(), b["state"].as_str().unwrap().to_string())).collect()
}

fn half_mapped(run: &str) -> Project {
    let project = seeded();
    project.write(".bee/verify/verify-app/SKILL.md", "# Verify\n");
    let block = json!({"paths": ["src/**"], "behaviors": [{"id": "open-draft", "line": "Button open-draft", "criteria": ["the draft opens"], "result": "seen", "risk": "low", "checks": [{"id": "open", "method": "command", "run": run, "expect": [{"contains": "export"}], "cost": {"secs": 1, "starts": []}}]}]});
    project.write(&format!("{FEATURES}/drafts.md"), &format!("# Drafts\n\n## How to get to it\n\n- Button open-draft\n\n## Driving it\n\n```json bee-map\n{block}\n```\n"));
    project.commit();
    project
}

fn change_and_run(project: &Project, text: &str) -> String {
    project.write("src/send.js", text);
    project.write("tools/other.js", "export default 1\n");
    project.commit();
    let out = bee(project, &project.root, &["verify", "affected", "--base", "HEAD~1", "--json"]);
    answer(&out)["conclusion"].as_str().unwrap().to_string()
}

fn state_is(project: &Project, state: &str) {
    assert_eq!(map_states(project), [("open-draft".to_string(), state.to_string())]);
}

#[test]
fn a_proven_behavior_beside_an_unmapped_file_stays_proven_until_its_own_file_changes() {
    let project = half_mapped("cat src/send.js");
    assert_eq!(change_and_run(&project, "export default 2\n"), "unverified");
    state_is(&project, "verified");
    project.write("tools/other.js", "export default 3\n");
    project.commit();
    state_is(&project, "verifiable");
    assert!(!codes(&due(&project), "reasons").contains(&"related_change".to_string()), "{}", due(&project));
    project.write("src/send.js", "export default 4\n");
    project.commit();
    state_is(&project, "stale");
    assert!(codes(&due(&project), "reasons").contains(&"related_change".to_string()), "{}", due(&project));
    let report = answer(&bee(&project, &project.root, &["verify", "upkeep", "--json"]));
    assert_eq!(report["conclusion"], "clean", "{report}");
    assert!(report["next"][0].as_str().unwrap().starts_with("run bee verify full"), "{report}");
}

#[test]
fn a_failed_check_moves_no_baseline_and_a_reverted_file_is_stale() {
    let project = half_mapped("cat src/send.js");
    change_and_run(&project, "nothing\n");
    state_is(&project, "stale");
    change_and_run(&project, "export default 2\n");
    state_is(&project, "verified");
    project.write("src/send.js", "export default 'send'\n");
    project.commit();
    state_is(&project, "stale");
}

fn pile_up(project: &Project, commits: usize) {
    let mut stream = String::from("commit refs/heads/main\ncommitter t <t@example.com> now\ndata 1\nx\nfrom refs/heads/main^0\n\n");
    stream.push_str(&"commit refs/heads/main\ncommitter t <t@example.com> now\ndata 1\nx\n\n".repeat(commits - 1));
    let mut child = Command::new("git")
        .args(["fast-import", "--quiet", "--date-format=now"])
        .current_dir(&project.root)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(stream.as_bytes()).unwrap();
    assert!(child.wait().unwrap().success());
}

fn baseline(project: &Project) -> Value {
    answer(&bee(project, &project.root, &["verify", "map", "--json"]))["baseline"].clone()
}

#[test]
fn a_page_and_a_record_older_than_the_window_give_no_baseline_and_no_stale_behavior() {
    let project = half_mapped("cat src/send.js");
    change_and_run(&project, "export default 2\n");
    project.write("src/send.js", "export default 3\n");
    project.commit();
    state_is(&project, "stale");
    pile_up(&project, 5001);
    state_is(&project, "verifiable");
    let found = baseline(&project);
    assert_eq!((&found["source"], &found["commit"]), (&json!("page"), &Value::Null), "{found}");
    assert!(found["limit"].as_str().unwrap().contains("older than the newest 5000 commits: drafts"), "{found}");
}

#[test]
fn a_record_inside_the_window_gives_a_baseline_also_across_a_parent_outside_it() {
    let project = half_mapped("cat src/send.js");
    git(&project.root, &["branch", "side"]);
    pile_up(&project, 5001);
    git(&project.root, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    project.write("src/send.js", "export default 2\n");
    project.commit();
    let out = bee(&project, &project.root, &["verify", "affected", "--base", "HEAD~1", "--json"]);
    assert_eq!(answer(&out)["conclusion"], "verified", "{}", said(&out));
    state_is(&project, "verified");
    let found = baseline(&project);
    assert_eq!((&found["source"], &found["limit"]), (&json!("record"), &Value::Null), "{found}");
    git(&project.root, &["checkout", "-q", "side"]);
    project.write("src/other.js", "export default 1\n");
    project.commit();
    git(&project.root, &["checkout", "-q", "main"]);
    git(&project.root, &["merge", "-q", "--no-edit", "side"]);
    state_is(&project, "stale");
}

const ABORT: &str = "`git merge --abort`";
const APPLY: &str = "`bee verify map --apply`";
const COMMIT: &str = "commit the map files that stay changed";

fn merged_project(main_adds_a_page: bool) -> (Project, String) {
    let project = seeded();
    apply(&project, &project.root, "base", &proposal("drafts", "open-draft", "the draft opens"));
    project.commit();
    let (id, at) = branch(&project, "one");
    std::fs::write(at.join("src/send.js"), "export default 'one'\n").unwrap();
    git(&at, &["commit", "-q", "-am", "code"]);
    work(&project, &at, "one", &proposal("export", "export-csv", "the file arrives"));
    if main_adds_a_page {
        apply(&project, &project.root, "main-moves", &proposal("search", "find-draft", "the draft is found"));
        project.commit();
    }
    (project, id)
}

fn main_dirty(value: &Value) -> String {
    let message = value["error"].as_str().unwrap_or_else(|| panic!("{value}"));
    assert!(message.starts_with("[WORKTREE_MERGE_MAIN_DIRTY]"), "{value}");
    message.to_string()
}

fn lands_by_the_named_way(project: &Project, id: &str, at: &str) {
    let (mut ok, mut value) = merge(project, id);
    if !ok {
        let message = main_dirty(&value);
        let mid_merge = project.root.join(".git/MERGE_HEAD").exists();
        assert_eq!(message.contains(ABORT), mid_merge, "{at}: {message}");
        assert!(message.contains(APPLY), "{at}: {message}");
        if mid_merge {
            git(&project.root, &["merge", "--abort"]);
        }
        let out = bee(project, &project.root, &["verify", "map", "--apply"]);
        assert!(matches!(out.status.code(), Some(0 | 3)), "{at}: {}", said(&out));
        commit_changed_map_files(project, &message, at);
        (ok, value) = merge(project, id);
    }
    assert!(ok, "{at}: {value}");
    git(&project.root, &["merge-base", "--is-ancestor", "wt/one", "HEAD"]);
    assert_eq!(project.read("src/send.js"), "export default 'one'\n", "{at}");
    let index = project.read(&format!("{FEATURES}/README.md"));
    let added = project.root.join(FEATURES).join("search.md").is_file().then_some("search");
    for name in ["drafts", "export"].into_iter().chain(added) {
        once(&index, &format!("({name}.md)"));
    }
    assert_eq!(project.read(".claude/skills/verify-app/features/README.md"), index, "{at}");
    assert_eq!(clean(project), "", "{at}");
}

fn commit_changed_map_files(project: &Project, message: &str, at: &str) {
    let status = git(&project.root, &["status", "--porcelain", "-z", "-uall", "--", ".bee/verify", ".claude", ".agents"]);
    let changed: Vec<&str> = status.split('\0').filter_map(|row| row.get(3..)).collect();
    if changed.is_empty() {
        return;
    }
    let order: Vec<Option<usize>> = [APPLY, COMMIT, "the same merge"].iter().map(|part| message.find(part)).collect();
    assert!(order.iter().all(Option::is_some) && order.is_sorted(), "{at}: {changed:?} stay changed: {message}");
    git(&project.root, &[&["add", "-A", "--"], changed.as_slice()].concat());
    git(&project.root, &["commit", "-q", "-m", "map files"]);
}

#[test]
fn the_named_way_lands_when_the_index_of_main_lacked_a_page() {
    let (project, id) = merged_project(false);
    project.write(&format!("{FEATURES}/search.md"), "# Search\n");
    project.commit();
    git(&project.root, &["merge", "--no-ff", "--no-commit", "wt/one"]);
    lands_by_the_named_way(&project, &id, "unlinked page");
}

#[test]
fn a_merge_whose_output_file_cannot_be_made_names_the_cause_and_leaves_main() {
    let (project, id) = merged_project(true);
    std::fs::create_dir(project.root.join(".git/bee-merge.out")).unwrap();
    let head = git(&project.root, &["rev-parse", "HEAD"]);
    let (ok, value) = merge(&project, &id);
    assert!(!ok, "{value}");
    let message = value["error"].as_str().unwrap_or_else(|| panic!("{value}"));
    assert!(message.starts_with("[WORKTREE_MERGE_OUTPUT_UNWRITABLE]") && message.contains("bee-merge.out"), "{message}");
    assert_eq!((git(&project.root, &["rev-parse", "HEAD"]), clean(&project)), (head, String::new()));
}

#[cfg(target_os = "linux")]
fn kill_script(at: &std::path::Path) {
    use std::os::unix::fs::PermissionsExt;
    let script = r#"#!/bin/sh
case "$0" in *clean-filter) cat ;; esac
[ -n "$KILL_AT" ] || exit 0
n=$(($(cat "$KILL_COUNT" 2>/dev/null || echo 0) + 1))
echo "$n" > "$KILL_COUNT"
[ "$n" -eq "$KILL_AT" ] || exit 0
child=$$
p=$PPID
while [ "$p" -gt 1 ]; do
  if [ "$(cat /proc/$p/comm)" = bee ]; then
    echo "$child" > "$KILL_COUNT.child"
    kill -9 "$p"
    exit 0
  fi
  child=$p
  p=$(awk '/^PPid:/{print $2}' /proc/$p/status)
done
exit 0
"#;
    std::fs::write(at, script).unwrap();
    std::fs::set_permissions(at, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(target_os = "linux")]
fn kill_bee_from_git(project: &Project, script: &std::path::Path) {
    for name in ["hooks/post-index-change", "hooks/reference-transaction", "hooks/commit-msg", "clean-filter"] {
        let path = project.root.join(".git").join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(script, &path).unwrap();
    }
    std::fs::create_dir_all(project.root.join(".git/info")).unwrap();
    std::fs::write(project.root.join(".git/info/attributes"), ".claude/** filter=kill\n.agents/** filter=kill\n").unwrap();
    let filter = project.root.join(".git/clean-filter");
    git(&project.root, &["config", "filter.kill.clean", &format!("'{}'", filter.display())]);
}

#[cfg(target_os = "linux")]
fn killed_at(project: &Project, id: &str, point: u32) -> bool {
    use std::os::unix::process::ExitStatusExt;
    let home = project.root.parent().unwrap();
    let count = home.join("kill-count");
    let mut command = Command::new(env!("CARGO_BIN_EXE_bee"));
    HOST_ENV.iter().for_each(|name| {
        command.env_remove(name);
    });
    let status = command
        .args(["worktree", "merge", "--id", id, "--json"])
        .current_dir(&project.root)
        .env("HOME", home)
        .env("BEEHIVE_CONFIG_DIR", home.join("config"))
        .env("KILL_AT", point.to_string())
        .env("KILL_COUNT", &count)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    if status.signal().is_none() {
        return false;
    }
    let child = std::fs::read_to_string(home.join("kill-count.child")).unwrap();
    let stat = format!("/proc/{}/stat", child.trim());
    while std::fs::read_to_string(&stat).is_ok_and(|text| !text.contains(") Z ")) {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    expire_leases(&project.root.join(".bee/runtime/leases"));
    for entry in std::fs::read_dir(project.root.join(".bee/locks")).into_iter().flatten() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|ext| ext == "lock") {
            std::fs::remove_file(path).unwrap();
        }
    }
    true
}

#[cfg(target_os = "linux")]
fn expire_leases(dir: &std::path::Path) {
    for path in std::fs::read_dir(dir).into_iter().flatten().map(|entry| entry.unwrap().path()) {
        if path.is_dir() {
            expire_leases(&path);
        } else if let Ok(mut lease) = serde_json::from_slice::<Value>(&std::fs::read(&path).unwrap())
            && lease.get("expires_at").is_some()
        {
            lease["expires_at"] = json!("2000-01-01T00:00:00.000Z");
            std::fs::write(&path, lease.to_string()).unwrap();
        }
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_merge_killed_at_each_git_write_lands_by_the_named_way() {
    use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
    let scripts = tempfile::tempdir().unwrap();
    let script = scripts.path().join("kill");
    kill_script(&script);
    for main_adds_a_page in [true, false] {
        let (next, end) = (AtomicU32::new(1), AtomicU32::new(200));
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| loop {
                    let point = next.fetch_add(1, SeqCst);
                    if point >= end.load(SeqCst) {
                        break;
                    }
                    let (project, id) = merged_project(main_adds_a_page);
                    kill_bee_from_git(&project, &script);
                    if !killed_at(&project, &id, point) {
                        end.fetch_min(point, SeqCst);
                        break;
                    }
                    lands_by_the_named_way(&project, &id, &format!("kill point {point}, main adds a page: {main_adds_a_page}"));
                });
            }
        });
        let points = end.load(SeqCst) - 1;
        assert!((5..199).contains(&points), "{points} kill points");
        eprintln!("{points} kill points, main adds a page: {main_adds_a_page}");
    }
}

#[test]
fn a_stopped_merge_with_changed_copies_names_abort_apply_and_the_same_merge() {
    let (project, id) = merged_project(false);
    git(&project.root, &["merge", "--no-ff", "--no-commit", "wt/one"]);
    let copy = ".claude/skills/verify-app/features/README.md";
    project.write(copy, &format!("{}\nhalf a render\n", project.read(copy)));
    let (ok, value) = merge(&project, &id);
    assert!(!ok, "{value}");
    let message = main_dirty(&value);
    let order: Vec<usize> = [ABORT, APPLY, &format!("`bee worktree merge --id {id}`")].iter().map(|part| message.find(part).unwrap_or_else(|| panic!("{part}: {message}"))).collect();
    assert!(order.is_sorted(), "{message}");
    assert!(project.root.join(".git/MERGE_HEAD").exists(), "bee aborted the merge: {message}");
}

#[test]
fn a_merge_of_a_person_with_a_clean_tree_is_not_aborted() {
    let (project, id) = merged_project(true);
    git(&project.root, &["merge", "-s", "ours", "--no-ff", "--no-commit", "wt/one"]);
    let (ok, value) = merge(&project, &id);
    assert!(!ok, "{value}");
    assert!(main_dirty(&value).contains(ABORT), "{value}");
    assert!(project.root.join(".git/MERGE_HEAD").exists(), "{value}");
}

#[test]
fn changed_copies_alone_name_apply_and_other_dirty_files_do_not() {
    let (project, id) = merged_project(true);
    let copy = ".agents/skills/verify-app/features/README.md";
    let kept = project.read(copy);
    project.write(copy, &format!("{kept}\nhalf a render\n"));
    let (ok, value) = merge(&project, &id);
    assert!(!ok, "{value}");
    let message = main_dirty(&value);
    assert!(message.contains(APPLY) && !message.contains(ABORT), "{message}");
    project.write("tools/other.js", "export default 9\n");
    git(&project.root, &["add", "tools/other.js"]);
    let refused = |what: &str| {
        let (ok, value) = merge(&project, &id);
        assert!(!ok, "{what}: {value}");
        let message = main_dirty(&value);
        assert!(!message.contains(APPLY) && !message.contains(ABORT), "{what}: {message}");
    };
    refused("a copy and another file");
    project.write(copy, &kept);
    refused("another file alone");
}

#[cfg(unix)]
fn merge_beside_a_person(project: &Project, id: &str, after_git_merge: &[(&str, &str)]) -> (bool, Value, String) {
    use std::os::unix::fs::PermissionsExt;
    let home = project.root.parent().unwrap();
    let real = Command::new("sh").args(["-c", "command -v git"]).output().unwrap();
    let real = String::from_utf8(real.stdout).unwrap().trim().to_string();
    let saves: String = after_git_merge.iter().map(|(path, line)| format!("printf '%s\\n' '{line}' >> '{path}'; ")).collect();
    let shim = home.join("shim");
    std::fs::create_dir_all(&shim).unwrap();
    std::fs::write(shim.join("git"), format!("#!/bin/sh\nif [ \"$1 $2\" = 'merge --no-ff' ]; then '{real}' \"$@\"; code=$?; {saves}exit $code; fi\nexec '{real}' \"$@\"\n")).unwrap();
    std::fs::set_permissions(shim.join("git"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_bee"));
    HOST_ENV.iter().for_each(|name| {
        command.env_remove(name);
    });
    let path = format!("{}:{}", shim.display(), std::env::var("PATH").unwrap());
    let out = command.args(["worktree", "merge", "--id", id, "--json"]).current_dir(&project.root).env("HOME", home).env("BEEHIVE_CONFIG_DIR", home.join("config")).env("PATH", path).output().unwrap();
    let value = answer(&out);
    (value["ok"] == true, value, String::from_utf8_lossy(&out.stderr).into_owned())
}

#[cfg(unix)]
fn named_copy(message: &str) -> &str {
    message.split("that text is in ").nth(1).and_then(|rest| rest.split(", and ").next()).unwrap_or_else(|| panic!("{message}"))
}

#[cfg(unix)]
fn kept_and_not_committed(project: &Project, path: &str, line: &str) {
    once(&project.read(path), line);
    let committed = git(&project.root, &["show", &format!("HEAD:{path}")]);
    assert!(!committed.contains(line), "{path} in the commit: {committed}");
}

#[cfg(unix)]
#[test]
fn a_line_saved_in_a_copy_during_a_merge_stays_and_is_not_committed() {
    for main_adds_a_page in [true, false] {
        let (project, id) = merged_project(main_adds_a_page);
        let copy = ".claude/skills/verify-app/features/README.md";
        let (ok, value, warned) = merge_beside_a_person(&project, &id, &[(copy, "a note of a person")]);
        assert!(ok, "{value}");
        assert!(warned.contains(copy) || warned.contains(".claude/skills/verify-app"), "{warned}");
        kept_and_not_committed(&project, copy, "a note of a person");
    }
}

#[cfg(unix)]
#[test]
fn a_line_saved_in_a_source_page_during_a_merge_is_not_committed() {
    let (project, id) = merged_project(false);
    let page = format!("{FEATURES}/export.md");
    let (ok, value, warned) = merge_beside_a_person(&project, &id, &[(&page, "a note of a person")]);
    assert!(ok, "{value}");
    kept_and_not_committed(&project, &page, "a note of a person");
    let copy = ".claude/skills/verify-app/features/export.md";
    assert!(!git(&project.root, &["show", &format!("HEAD:{copy}")]).contains("a note of a person"), "{warned}");
    assert!(warned.contains(copy), "{warned}");
}

#[cfg(unix)]
#[test]
fn a_page_in_conflict_that_a_person_wrote_in_stops_the_merge_and_names_the_file_with_the_line() {
    let (project, id) = merged_project(true);
    let page = format!("{FEATURES}/README.md");
    let head = git(&project.root, &["rev-parse", "HEAD"]);
    let (ok, value, _) = merge_beside_a_person(&project, &id, &[(&page, "a note of a person")]);
    assert!(!ok, "{value}");
    assert_eq!(value["code"], "MERGE_CONFLICT", "{value}");
    let message = value["message"].as_str().unwrap();
    assert!(message.contains(&format!("{page}: it has edits bee did not write")), "{value}");
    once(&std::fs::read_to_string(named_copy(message)).unwrap(), "a note of a person");
    assert_eq!((git(&project.root, &["rev-parse", "HEAD"]), clean(&project)), (head, String::new()));
    assert!(!project.root.join(".git/MERGE_HEAD").exists(), "{value}");
}

#[cfg(unix)]
#[test]
fn a_merge_that_git_stops_on_a_product_file_keeps_a_line_saved_in_a_page() {
    let (project, id) = merged_project(true);
    project.write("src/send.js", "export default 'main'\n");
    git(&project.root, &["commit", "-q", "-am", "main code"]);
    let page = format!("{FEATURES}/README.md");
    let copy = ".claude/skills/verify-app/features/README.md";
    let (ok, value, _) = merge_beside_a_person(&project, &id, &[(&page, "a note in the page"), (copy, "a note in the copy")]);
    assert!(!ok, "{value}");
    assert_eq!(value["code"], "MERGE_CONFLICT", "{value}");
    once(&std::fs::read_to_string(named_copy(value["message"].as_str().unwrap())).unwrap(), "a note in the page");
    once(&project.read(copy), "a note in the copy");
    assert!(!project.root.join(".git/MERGE_HEAD").exists(), "{value}");
}

#[test]
fn a_merge_left_in_progress_copies_a_page_a_person_wrote_in_before_it_names_the_abort() {
    let (project, id) = merged_project(true);
    let out = Command::new("git").args(["merge", "--no-ff", "--no-commit", "wt/one"]).current_dir(&project.root).output().unwrap();
    assert!(!out.status.success(), "{}", said(&out));
    let page = format!("{FEATURES}/README.md");
    project.write(&page, &format!("{}\na note of a person\n", project.read(&page)));
    let (ok, value) = merge(&project, &id);
    assert!(!ok, "{value}");
    let message = main_dirty(&value);
    let copy = message.split("(copy in ").nth(1).and_then(|rest| rest.split(')').next()).unwrap_or_else(|| panic!("{message}"));
    once(&std::fs::read_to_string(copy).unwrap(), "a note of a person");
    once(&project.read(&page), "a note of a person");
}

#[cfg(target_os = "linux")]
fn killed_by_git(project: &Project, id: &str, on: &str, git_runs: bool) {
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::process::ExitStatusExt;
    let home = project.root.parent().unwrap();
    let real = Command::new("sh").args(["-c", "command -v git"]).output().unwrap();
    let real = String::from_utf8(real.stdout).unwrap().trim().to_string();
    let shim = home.join("kill-shim");
    std::fs::create_dir_all(&shim).unwrap();
    let run = if git_runs { format!("'{real}' \"$@\"; ") } else { String::new() };
    std::fs::write(shim.join("git"), format!("#!/bin/sh\nif [ \"$1 $2\" = '{on}' ]; then {run}kill -9 $PPID; exit 0; fi\nexec '{real}' \"$@\"\n")).unwrap();
    std::fs::set_permissions(shim.join("git"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_bee"));
    HOST_ENV.iter().for_each(|name| {
        command.env_remove(name);
    });
    let status = command
        .args(["worktree", "merge", "--id", id, "--json"])
        .current_dir(&project.root)
        .env("HOME", home)
        .env("BEEHIVE_CONFIG_DIR", home.join("config"))
        .env("PATH", format!("{}:{}", shim.display(), std::env::var("PATH").unwrap()))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert_eq!(status.signal(), Some(9), "bee was not killed at git {on}");
    for entry in std::fs::read_dir(project.root.join(".bee/locks")).into_iter().flatten() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|ext| ext == "lock") {
            std::fs::remove_file(path).unwrap();
        }
    }
}

#[cfg(target_os = "linux")]
fn dead_merge(main_adds_a_page: bool) -> (Project, String) {
    let (project, id) = merged_project(main_adds_a_page);
    killed_by_git(&project, &id, "merge --no-ff", true);
    assert!(project.root.join(".git/MERGE_HEAD").exists());
    (project, id)
}

#[cfg(target_os = "linux")]
fn lands_by_itself(project: &Project, id: &str, what: &str, undoes: bool) {
    let out = bee(project, &project.root, &["worktree", "merge", "--id", id, "--json"]);
    assert_eq!(answer(&out)["ok"], true, "{what}: {}", said(&out));
    assert_eq!(said(&out).matches("undid the dead merge of wt/one").count(), usize::from(undoes), "{what}: {}", said(&out));
    assert_eq!(git(&project.root, &["rev-list", "--count", "--merges", "HEAD"]).trim(), "1", "{what}");
    assert!(!project.root.join(".git/bee-merge.json").exists(), "{what}");
    lands_by_the_named_way(project, id, what);
}

fn tree_of(project: &Project) -> (String, String, Vec<(String, String)>) {
    let status = git(&project.root, &["status", "--porcelain", "-uall", "--", ".bee/verify", ".bee/onboarding.json", ".claude", ".agents", "src"]);
    let staged = git(&project.root, &["ls-files", "-s", "--", ".bee/verify", ".bee/onboarding.json", ".claude", ".agents", "src"]);
    let texts = status.lines().filter_map(|row| row.get(3..)).map(|path| (path.to_string(), std::fs::read_to_string(project.root.join(path)).unwrap_or_default())).collect();
    (status, staged, texts)
}

#[cfg(target_os = "linux")]
fn refuses_and_changes_nothing(project: &Project, id: &str, what: &str) {
    let before = tree_of(project);
    let merge_head = std::fs::read_to_string(project.root.join(".git/MERGE_HEAD")).ok();
    let (ok, value) = merge(project, id);
    assert!(!ok, "{what}: {value}");
    main_dirty(&value);
    assert_eq!(tree_of(project), before, "{what}");
    assert_eq!(std::fs::read_to_string(project.root.join(".git/MERGE_HEAD")).ok(), merge_head, "{what}");
}

#[cfg(target_os = "linux")]
fn append(project: &Project, path: &str, line: &str) {
    project.write(path, &format!("{}{line}\n", std::fs::read_to_string(project.root.join(path)).unwrap_or_default()));
}

#[cfg(target_os = "linux")]
#[test]
fn a_dead_merge_of_bee_is_undone_and_the_same_command_lands_the_branch() {
    for main_adds_a_page in [false, true] {
        let (project, id) = dead_merge(main_adds_a_page);
        lands_by_itself(&project, &id, &format!("main adds a page: {main_adds_a_page}"), true);
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_line_of_a_person_in_any_changed_file_stops_the_undo() {
    for path in [format!("{FEATURES}/README.md"), format!("{FEATURES}/export.md"), ".claude/skills/verify-app/features/README.md".into(), ".bee/onboarding.json".into(), "src/send.js".into()] {
        let (project, id) = dead_merge(true);
        append(&project, &path, "a line of a person");
        refuses_and_changes_nothing(&project, &id, &path);
        assert!(project.read(&path).contains("a line of a person"), "{path}");
    }
    let (project, id) = dead_merge(true);
    let kept = project.read("src/send.js");
    append(&project, "src/send.js", "a staged line of a person");
    git(&project.root, &["add", "src/send.js"]);
    project.write("src/send.js", &kept);
    refuses_and_changes_nothing(&project, &id, "a staged line");
    let (project, id) = dead_merge(true);
    project.write("tools/mine.js", "export default 3\n");
    git(&project.root, &["add", "tools/mine.js"]);
    refuses_and_changes_nothing(&project, &id, "another tracked file");
}

#[cfg(target_os = "linux")]
#[test]
fn a_copy_that_a_killed_merge_did_not_name_is_named_by_the_next_merge() {
    let (project, id) = dead_merge(true);
    project.write(".bee/tmp/map-kept-1-0-drafts.md", "a line of a person\n");
    let out = bee(&project, &project.root, &["worktree", "merge", "--id", &id, "--json"]);
    assert!(said(&out).contains("map-kept-1-0-drafts.md"), "{}", said(&out));
}

#[cfg(target_os = "linux")]
#[test]
fn an_untracked_file_of_a_person_that_the_branch_writes_stays_after_a_dead_merge() {
    let (project, id) = merged_project(true);
    let at = git(&project.root, &["worktree", "list", "--porcelain"]).lines().filter_map(|row| row.strip_prefix("worktree ")).nth(1).map(PathBuf::from).unwrap();
    std::fs::write(at.join("src/added.js"), "export default 'branch'\n").unwrap();
    git(&at, &["add", "src/added.js"]);
    git(&at, &["commit", "-q", "-m", "a new file"]);
    killed_by_git(&project, &id, "merge --no-ff", false);
    project.write("src/added.js", "export default 'mine'\n");
    refuses_and_changes_nothing(&project, &id, "an untracked file of a person");
    assert_eq!(project.read("src/added.js"), "export default 'mine'\n");
}

#[cfg(target_os = "linux")]
#[test]
fn a_merge_that_bee_did_not_start_is_not_undone() {
    let (project, id) = dead_merge(true);
    git(&project.root, &["merge", "--abort"]);
    git(&project.root, &["merge", "--no-ff", "--no-commit", "-s", "ours", "wt/one"]);
    refuses_and_changes_nothing(&project, &id, "a person merges the same branch");

    let (project, id) = dead_merge(true);
    git(&project.root, &["merge", "--abort"]);
    git(&project.root, &["branch", "side", "HEAD~1"]);
    git(&project.root, &["switch", "-q", "side"]);
    project.write("tools/side.js", "export default 4\n");
    git(&project.root, &["add", "tools/side.js"]);
    git(&project.root, &["commit", "-q", "-m", "side"]);
    git(&project.root, &["switch", "-q", "-"]);
    git(&project.root, &["merge", "--no-ff", "--no-commit", "side"]);
    refuses_and_changes_nothing(&project, &id, "a person merges another branch");

    let (project, id) = dead_merge(true);
    std::fs::remove_file(project.root.join(".git/bee-merge.json")).unwrap();
    refuses_and_changes_nothing(&project, &id, "a bee with no record");
}

#[cfg(target_os = "linux")]
#[test]
fn a_dead_merge_stays_when_the_branch_or_main_moved_or_its_owner_lives() {
    let (project, id) = dead_merge(true);
    let at = git(&project.root, &["worktree", "list", "--porcelain"]).lines().filter_map(|row| row.strip_prefix("worktree ")).nth(1).map(PathBuf::from).unwrap();
    git(&at, &["commit", "-q", "--allow-empty", "-m", "more work"]);
    refuses_and_changes_nothing(&project, &id, "the branch moved");

    let (project, id) = dead_merge(true);
    let moved = git(&project.root, &["commit-tree", "HEAD^{tree}", "-p", "HEAD", "-m", "main moved"]);
    git(&project.root, &["update-ref", "HEAD", moved.trim()]);
    refuses_and_changes_nothing(&project, &id, "main moved");

    let (project, id) = dead_merge(true);
    let lock = std::fs::File::options().write(true).open(project.root.join(".bee/runtime/integration/queue/000001.lock")).unwrap();
    lock.lock().unwrap();
    expire_leases(&project.root.join(".bee/runtime/leases"));
    refuses_and_changes_nothing(&project, &id, "the owner lives");
    drop(lock);
    lands_by_itself(&project, &id, "the owner is gone", true);
}

#[cfg(target_os = "linux")]
#[test]
fn a_kill_in_the_undo_is_recovered_by_the_next_merge() {
    for (on, git_runs) in [("update-index -z", false), ("update-index -z", true), ("merge --quit", false), ("merge --quit", true)] {
        let (project, id) = dead_merge(true);
        killed_by_git(&project, &id, on, git_runs);
        lands_by_itself(&project, &id, &format!("killed in the undo at git {on}, git ran: {git_runs}"), on != "merge --quit" || !git_runs);
    }
}

#[cfg(target_os = "linux")]
#[test]
fn an_index_lock_is_removed_only_when_the_git_that_made_it_is_proved_dead() {
    let cut = |project: &Project| {
        let whole = git(&project.root, &["show", "wt/one:src/send.js"]);
        project.write("src/send.js", &whole[..6]);
    };
    let (project, id) = merged_project(true);
    killed_by_git(&project, &id, "merge --no-ff", false);
    let lock = project.root.join(".git/index.lock");
    std::fs::write(&lock, "").unwrap();
    cut(&project);
    let held = std::fs::File::open(&lock).unwrap();
    let (ok, value) = merge(&project, &id);
    assert!(!ok && lock.exists(), "a program has it open: {value}");
    drop(held);
    std::fs::copy(project.root.join(".git/index"), &lock).unwrap();
    let (ok, value) = merge(&project, &id);
    assert!(!ok && lock.exists(), "a whole index, as a commit that waits for its message has: {value}");
    assert_eq!(project.read("src/send.js"), "export", "{value}");
    std::fs::write(&lock, "").unwrap();
    lands_by_itself(&project, &id, "git died with the lock", true);
}

#[cfg(unix)]
const LINKED: [(&str, &str); 2] = [("../.agents/skills", ".agents/skills"), ("../shared/skills", "shared/skills")];

#[cfg(unix)]
fn link_the_skills(project: &Project, to: &str, real: &str) {
    let skills = project.root.join(".claude/skills");
    if real.starts_with("shared") {
        std::fs::create_dir_all(project.root.join("shared")).unwrap();
        std::fs::rename(&skills, project.root.join(real)).unwrap();
    } else {
        std::fs::rename(&skills, project.root.parent().unwrap().join("moved")).unwrap();
    }
    std::os::unix::fs::symlink(to, &skills).unwrap();
    project.commit();
}

#[cfg(unix)]
fn link_stands(project: &Project, to: &str, real: &str, pages: &[&str]) {
    assert_eq!(std::fs::read_link(project.root.join(".claude/skills")).ok(), Some(PathBuf::from(to)), "{real}");
    let entry = git(&project.root, &["ls-tree", "HEAD", ".claude/skills"]);
    assert!(entry.starts_with("120000 "), "{real}: {entry}");
    for page in pages {
        let source = git(&project.root, &["show", &format!("HEAD:{FEATURES}/{page}.md")]);
        assert_eq!(git(&project.root, &["show", &format!("HEAD:{real}/verify-app/features/{page}.md")]), source, "{real}");
    }
    assert_eq!(clean(project), "", "{real}");
}

#[cfg(unix)]
#[test]
fn two_merges_with_a_linked_skills_folder_keep_the_link_and_commit_the_copy_behind_it() {
    for (to, real) in LINKED {
        let project = seeded();
        apply(&project, &project.root, "base", &proposal("drafts", "open-draft", "the draft opens"));
        project.commit();
        link_the_skills(&project, to, real);
        let (first, one) = branch(&project, "one");
        let (second, two) = branch(&project, "two");
        let (third, three) = branch(&project, "three");
        for (at, text) in [(&one, "export default 'one'\n"), (&three, "export default 'three'\n")] {
            std::fs::write(at.join("src/send.js"), text).unwrap();
            git(at, &["commit", "-q", "-am", "code"]);
        }
        work(&project, &one, "one", &proposal("export", "export-csv", "the file arrives"));
        work(&project, &two, "two", &proposal("search", "find-draft", "the draft is found"));
        work(&project, &three, "three", &proposal("share", "share-draft", "the draft is shared"));
        for (id, pages) in [(first, ["drafts", "export"]), (second, ["export", "search"])] {
            let (ok, value) = merge(&project, &id);
            assert!(ok, "{real}: {value}");
            link_stands(&project, to, real, &pages);
        }
        let (ok, value) = merge(&project, &third);
        assert!(!ok && !project.root.join(".git/MERGE_HEAD").exists(), "{real}: {value}");
        link_stands(&project, to, real, &["drafts", "export", "search"]);
        let index = git(&project.root, &["show", &format!("HEAD:{real}/verify-app/features/README.md")]);
        for name in ["drafts", "export", "search"] {
            once(&index, &format!("({name}.md)"));
        }
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_dead_merge_with_a_linked_skills_folder_is_undone_and_keeps_the_link() {
    for (to, real) in LINKED {
        let project = seeded();
        apply(&project, &project.root, "base", &proposal("drafts", "open-draft", "the draft opens"));
        project.commit();
        link_the_skills(&project, to, real);
        let (id, at) = branch(&project, "one");
        std::fs::write(at.join("src/send.js"), "export default 'one'\n").unwrap();
        git(&at, &["commit", "-q", "-am", "code"]);
        work(&project, &at, "one", &proposal("export", "export-csv", "the file arrives"));
        apply(&project, &project.root, "main-moves", &proposal("search", "find-draft", "the draft is found"));
        project.commit();
        killed_by_git(&project, &id, "merge --no-ff", true);
        lands_by_itself(&project, &id, real, true);
        link_stands(&project, to, real, &["drafts", "export", "search"]);
    }
}
