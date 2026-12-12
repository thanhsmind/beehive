use assert_cmd::Command;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const AGENT_VARS: [&str; 9] = [
    "CLAUDECODE",
    "CLAUDE_CODE_SESSION_ID",
    "BEE_SESSION_ID",
    "PI_SESSION_ID",
    "ANTIGRAVITY_CONVERSATION_ID",
    "CODEX_THREAD_ID",
    "BEE_HERDING_WORKER",
    "PASEO_AGENT_ID",
    "BEE_HERDING_JOB_ID",
];

struct Run {
    ok: bool,
    json: Value,
    out: String,
}

fn repo(base: &Path) -> PathBuf {
    let dir = base.join("repo");
    std::fs::create_dir_all(dir.join(".bee").join("logs")).unwrap();
    std::fs::write(dir.join(".bee/onboarding.json"), r#"{"version":1,"completed":true}"#).unwrap();
    std::fs::write(dir.join(".bee/state.json"), r#"{"phase":"executing","gates":{}}"#).unwrap();
    std::fs::write(dir.join(".bee/config.json"), r#"{"commands":{"test":"none"}}"#).unwrap();
    dir
}

fn global_dir(repo: &Path) -> PathBuf {
    repo.parent().unwrap().join("global")
}

fn bee_env(repo: &Path, args: &[&str], env: &[(&str, &str)]) -> Run {
    let mut cmd = Command::cargo_bin("bee").unwrap();
    cmd.args(args).current_dir(repo);
    for name in AGENT_VARS {
        cmd.env_remove(name);
    }
    cmd.env_remove("XDG_CONFIG_HOME").env("BEEHIVE_CONFIG_DIR", global_dir(repo));
    for (name, value) in env {
        cmd.env(name, value);
    }
    let out = cmd.output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    Run {
        ok: out.status.success(),
        json: serde_json::from_str(stdout.trim()).unwrap_or(Value::Null),
        out: format!("{stdout}{stderr}"),
    }
}

fn bee(repo: &Path, args: &[&str]) -> Run {
    bee_env(repo, args, &[])
}

fn put(path: &Path, value: Value) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, serde_json::to_string_pretty(&value).unwrap() + "\n").unwrap();
}

fn read(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn shipped() -> Value {
    serde_json::from_str(include_str!("../src/team_profiles/only-agy.json")).unwrap()
}

#[test]
fn profiles_lists_only_agy() {
    let tmp = tempfile::tempdir().unwrap();
    let r = repo(tmp.path());
    let run = bee(&r, &["team", "profiles", "--json"]);
    assert!(run.ok, "{}", run.out);
    let rows = run.json["profiles"].as_array().expect("profiles array");
    let names: Vec<&str> = rows.iter().filter_map(|p| p["name"].as_str()).collect();
    assert_eq!(names, vec!["only-agy"], "{}", run.out);
    let row = &rows[0];
    assert!(row["description"].as_str().is_some_and(|d| !d.is_empty()));
    let profile = shipped();
    let mut runtimes: Vec<String> = profile["team"].as_object().unwrap().keys().cloned().collect();
    runtimes.sort();
    let mut got: Vec<String> = row["runtimes"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
    got.sort();
    assert_eq!(got, runtimes);
    let mut agents: Vec<String> = profile["herding"]["agents"].as_object().unwrap().keys().cloned().collect();
    agents.sort();
    let mut got: Vec<String> = row["agents"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
    got.sort();
    assert_eq!(got, agents);
    assert!(row["role_count"].as_u64().is_some_and(|n| n > 0), "{}", run.out);
}

#[test]
fn project_apply_writes_team_json_keeps_other_agents_and_is_idempotent() {
    let tmp = tempfile::tempdir().unwrap();
    let r = repo(tmp.path());
    let team_path = r.join(".bee/team.json");
    put(&team_path, json!({"herding":{"agents":{"keeper":{"paseo":{"provider":"pi"}}}}}));

    let run = bee(&r, &["team", "use", "only-agy", "--json"]);
    assert!(run.ok, "{}", run.out);
    assert_eq!(run.json["changed"], json!(true), "{}", run.out);

    let profile = shipped();
    let written = read(&team_path);
    assert_eq!(written["team"], profile["team"]);
    let agents = written["herding"]["agents"].as_object().unwrap();
    for (name, entry) in profile["herding"]["agents"].as_object().unwrap() {
        assert_eq!(agents.get(name), Some(entry), "agent {name}");
    }
    assert_eq!(agents.get("keeper"), Some(&json!({"paseo":{"provider":"pi"}})));
    assert!(!global_dir(&r).join("config.json").exists());

    let before = std::fs::read(&team_path).unwrap();
    let again = bee(&r, &["team", "use", "only-agy", "--json"]);
    assert!(again.ok, "{}", again.out);
    assert_eq!(again.json["changed"], json!(false), "{}", again.out);
    assert_eq!(std::fs::read(&team_path).unwrap(), before);
    let text = bee(&r, &["team", "use", "only-agy"]);
    assert!(text.ok && text.out.contains("nothing changed"), "{}", text.out);
    assert_eq!(std::fs::read(&team_path).unwrap(), before);
}

#[test]
fn global_apply_writes_global_config_keeps_keys_and_names_shadowed_roles() {
    let tmp = tempfile::tempdir().unwrap();
    let r = repo(tmp.path());
    let global = global_dir(&r).join("config.json");
    put(&global, json!({"ship_visibility":"draft-pr"}));
    put(
        &r.join(".bee/config.json"),
        json!({"commands":{"test":"none"},"team":{"pi":{"review":{"kind":"herding","agent":"agy-carbon"}}}}),
    );
    let team_before = r.join(".bee/team.json").exists();

    let run = bee(&r, &["team", "use", "only-agy", "--global", "--json"]);
    assert!(run.ok, "{}", run.out);
    assert_eq!(run.json["changed"], json!(true), "{}", run.out);
    assert_eq!(run.json["global"], json!(true), "{}", run.out);

    let profile = shipped();
    let written = read(&global);
    assert_eq!(written["ship_visibility"], json!("draft-pr"));
    assert_eq!(written["team"], profile["team"]);
    assert_eq!(written["herding"]["agents"], profile["herding"]["agents"]);
    assert_eq!(r.join(".bee/team.json").exists(), team_before);

    let shadowed: Vec<&str> = run.json["shadowed"].as_array().expect("shadowed array").iter().filter_map(Value::as_str).collect();
    assert!(shadowed.contains(&"pi.review"), "{}", run.out);
    assert_eq!(run.json["shadowed_count"], json!(shadowed.len()));

    let text = bee(&r, &["team", "use", "only-agy", "--global"]);
    assert!(text.ok, "{}", text.out);
    assert!(text.out.contains("pi.review") && text.out.contains("FIX:") && text.out.contains("bee team use only-agy"), "{}", text.out);
}

#[test]
fn agent_session_refuses_and_changes_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let r = repo(tmp.path());
    let team_path = r.join(".bee/team.json");
    let global = global_dir(&r).join("config.json");

    for args in [vec!["team", "use", "only-agy"], vec!["team", "use", "only-agy", "--global"]] {
        let run = bee_env(&r, &args, &[("CLAUDE_CODE_SESSION_ID", "s-1")]);
        assert!(!run.ok, "{}", run.out);
        assert!(run.out.contains("refused, nothing changed."), "{}", run.out);
        assert!(run.out.contains("FIX:"), "{}", run.out);
        assert!(!team_path.exists() && !global.exists(), "{}", run.out);
    }

    put(&team_path, json!({"herding":{"agents":{"keeper":{"paseo":{"provider":"pi"}}}}}));
    put(&global, json!({"ship_visibility":"draft-pr"}));
    let team_bytes = std::fs::read(&team_path).unwrap();
    let global_bytes = std::fs::read(&global).unwrap();
    for args in [vec!["team", "use", "only-agy", "--json"], vec!["team", "use", "only-agy", "--global", "--json"]] {
        let run = bee_env(&r, &args, &[("CLAUDE_CODE_SESSION_ID", "s-1")]);
        assert!(!run.ok, "{}", run.out);
        assert!(run.out.contains("refused, nothing changed."), "{}", run.out);
    }
    assert_eq!(std::fs::read(&team_path).unwrap(), team_bytes);
    assert_eq!(std::fs::read(&global).unwrap(), global_bytes);
}

#[test]
fn unknown_profile_refuses_and_names_the_legal_list() {
    let tmp = tempfile::tempdir().unwrap();
    let r = repo(tmp.path());
    let run = bee(&r, &["team", "use", "no-such-profile"]);
    assert!(!run.ok, "{}", run.out);
    assert!(run.out.contains("no-such-profile") && run.out.contains("only-agy"), "{}", run.out);
    assert!(!r.join(".bee/team.json").exists());
}

#[test]
fn team_show_names_the_applied_profile() {
    let tmp = tempfile::tempdir().unwrap();
    let r = repo(tmp.path());
    let run = bee(&r, &["team", "use", "only-agy"]);
    assert!(run.ok, "{}", run.out);

    let show = bee(&r, &["team", "show", "--json"]);
    assert!(show.ok, "{}", show.out);
    let profile = &show.json["profile"];
    assert_eq!(profile["name"], json!("only-agy"), "{}", show.out);
    assert_eq!(profile["applied"], json!(true), "{}", show.out);
    assert_eq!(profile["matched"], profile["total"], "{}", show.out);

    let text = bee(&r, &["team", "show"]);
    let total = profile["total"].as_u64().unwrap();
    assert!(text.out.contains(&format!("profile: only-agy ({total}/{total} roles)")), "{}", text.out);
}

#[test]
fn team_show_counts_applied_when_a_lower_layer_adds_extra_slot_keys() {
    let tmp = tempfile::tempdir().unwrap();
    let r = repo(tmp.path());
    let profile = shipped();
    let mut lower = serde_json::Map::new();
    for (runtime, slots) in profile["team"].as_object().unwrap() {
        let mut extra = serde_json::Map::new();
        for role in slots.as_object().unwrap().keys() {
            extra.insert(role.clone(), json!({"model": "opus", "kind": "direct"}));
        }
        lower.insert(runtime.clone(), Value::Object(extra));
    }
    put(&global_dir(&r).join("config.json"), json!({"team": lower}));

    let run = bee(&r, &["team", "use", "only-agy"]);
    assert!(run.ok, "{}", run.out);

    let show = bee(&r, &["team", "show", "--json"]);
    assert!(show.ok, "{}", show.out);
    let shown = &show.json["profile"];
    assert_eq!(shown["name"], json!("only-agy"), "{}", show.out);
    assert_eq!(shown["matched"], json!(84), "{}", show.out);
    assert_eq!(shown["total"], json!(84), "{}", show.out);
    assert_eq!(shown["applied"], json!(true), "{}", show.out);

    let text = bee(&r, &["team", "show"]);
    assert!(text.out.contains("profile: only-agy (84/84 roles)"), "{}", text.out);
}
