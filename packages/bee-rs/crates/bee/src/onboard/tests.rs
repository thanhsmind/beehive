// onboard — end-to-end fixture suite.
//
// Every case builds a miniature bee source checkout (a plugin root with the
// exact geometry onboard_bee.mjs walks) plus a host repo, then drives the
// same entry point `bee onboard` uses. The four repo shapes the port must
// hold are all here: empty, partially onboarded, drifted, and a repo whose
// .claude/settings.json already carries FOREIGN hook entries that must
// survive.

use super::*;
use serde_json::json;
use std::path::{Path, PathBuf};

const VERSION: &str = "9.9.9";

const DESIGN_DIRS: [&str; 6] = [
    "bee-design",
    "bee-design-apple",
    "bee-design-charts",
    "bee-design-figma",
    "bee-design-motion",
    "bee-design-web",
];

struct Fixture {
    _dir: tempfile::TempDir,
    root: PathBuf,
    repo: PathBuf,
}

fn write(p: &Path, body: &str) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, body).unwrap();
}

/// Every fixture pins the SAME sandbox home before it runs. Two onboarding
/// surfaces are machine-level — the legacy ~/.claude/skills refresh pass and
/// ~/.codex/config.toml's status line — and a test run must never read or
/// write the developer's real ones.
fn pin_sandbox_home() {
    super::util::TEST_HOME.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("bee-onboard-home-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    });
    // Proof the sandbox is inert for both machine-level surfaces.
    assert!(!super::util::exists(&super::source::skills_target_root()));
    assert!(!super::util::exists(&super::hooks_wiring::codex_user_config_path()));
}

/// A source checkout whose release tuple resolves, with one skill, one lib
/// module, one helper, one prompt, one statusline pair, one agent template
/// and a nested expertise tree.
fn fixture() -> Fixture {
    pin_sandbox_home();
    let dir = tempfile::tempdir().unwrap();
    let root = dunce::canonicalize(dir.path()).unwrap().join("src");
    let repo = dunce::canonicalize(dir.path()).unwrap().join("repo");
    std::fs::create_dir_all(&repo).unwrap();

    // Release identity tuple. R6 CUTOVER: this is the two plugin manifests and
    // nothing else — `BEE_VERSION` moved out of packages/bee/lib/state.mjs into
    // .claude-plugin/plugin.json, which is now both the tuple's first member
    // and the "runtime marker" slot.
    write(
        &root.join(".claude-plugin").join("plugin.json"),
        &format!("{{\"version\":\"{VERSION}\"}}"),
    );
    write(
        &root.join(".codex-plugin").join("plugin.json"),
        &format!("{{\"version\":\"{VERSION}\"}}"),
    );
    // A .git marker makes classifySource report source_checkout.
    std::fs::create_dir_all(root.join(".git")).unwrap();
    // THE ENGINE MARKER — what `Engine::locate` walks up looking for, and the
    // file whose presence proves this really is a bee checkout. R6 CUTOVER:
    // this was packages/bee/scripts/onboard_bee.mjs.
    write(&root.join("packages").join("bee").join("AGENTS.block.md"), "# bee\n\nrules here\n\n\n");

    // A vendorable helper and lib module. Nothing in the real source tree ships
    // `.mjs` any more, but the vendoring machinery that copies and (since R6)
    // REMOVES them is still live for hosts installed before the cutover, so the
    // fixture keeps a specimen of each: `a_helper_the_source_stopped_shipping…`
    // and `a_hook_the_source_stopped_shipping…` drive the removal paths with
    // them.
    write(&root.join("packages").join("bee").join("lib").join("cells.mjs"), "// cells\n");
    write(&root.join("packages").join("bee").join("bee.mjs"), "// dispatcher\n");
    write(&root.join("packages").join("bee").join("prompts").join("worker-cell.md"), "prompt\n");
    write(&root.join("packages").join("bee").join("LEADER.md"), "# leader doctrine\n");
    for name in ["multi-session", "handoff", "bee-defects"] {
        write(
            &root.join("packages").join("bee").join("playbooks").join(format!("{name}.md")),
            &format!("# {name}\n"),
        );
    }
    write(
        &root.join("packages").join("bee").join("statusline").join("statusline-command.sh"),
        "#!/bin/sh\necho hi\n",
    );
    write(
        &root.join("packages").join("bee").join("agents").join("bee-forager.md.tmpl"),
        "---\nmodel: {{TIER_MODEL}}\n---\ngather\n",
    );
    for name in super::templates::HOOK_FILENAMES {
        write(&root.join("packages").join("bee").join("hooks").join(name), &format!("// {name}\n"));
    }
    write(&root.join("skills").join("bee-hive").join("SKILL.md"), "hive\n");
    write(&root.join("skills").join("bee-hive").join("references").join("r.md"), "ref\n");
    for name in DESIGN_DIRS {
        write(&root.join("packages").join("bee").join("design").join(name).join("SKILL.md"), &format!("{name}\n"));
    }
    write(&root.join("expertise").join("tests.md"), "tests guide\n");
    write(
        &root.join("expertise").join("tests").join("patterns").join("differential-testing.md"),
        "differential testing pattern\n",
    );

    Fixture { _dir: dir, root, repo }
}

fn plan(fx: &Fixture, extra: &[&str]) -> Value {
    let mut argv = vec!["--repo-root", fx.repo.to_str().unwrap(), "--json"];
    argv.extend_from_slice(extra);
    let (code, payload) = run_with_root(&fx.root, &argv);
    assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::SUCCESS));
    payload
}

fn apply(fx: &Fixture, extra: &[&str]) -> Value {
    let mut argv = vec!["--repo-root", fx.repo.to_str().unwrap(), "--json", "--apply"];
    argv.extend_from_slice(extra);
    let (_, payload) = run_with_root(&fx.root, &argv);
    payload
}

fn actions(payload: &Value, key: &str) -> Vec<String> {
    payload[key]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["action"].as_str().unwrap().to_string())
        .collect()
}

fn paths_for(payload: &Value, key: &str, action: &str) -> Vec<String> {
    payload[key]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["action"] == action)
        .map(|i| i["path"].as_str().unwrap().to_string())
        .collect()
}

// ── argv parsing ───────────────────────────────────────────────────────────

#[test]
fn parse_args_mirrors_the_engine_flag_set() {
    let ok = |argv: &[&str]| match parse_args(&argv.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    {
        ParseOutcome::Parsed(a) => *a,
        _ => panic!("expected a parse"),
    };
    let a = ok(&["--repo-root", "/x", "--apply", "--json", "--repo-hooks"]);
    assert_eq!(a.repo_root.as_deref(), Some("/x"));
    assert!(a.apply && a.json && a.repo_hooks);
    assert!(a.claude_md, "CLAUDE.md is a default artifact (D1)");
    assert_eq!(a.runtime, "both");

    let a = ok(&["--repo-root=/y", "--runtime=codex", "--no-claude-md", "--global-skills"]);
    assert_eq!(a.repo_root.as_deref(), Some("/y"));
    assert_eq!(a.runtime, "codex");
    assert!(!a.claude_md);
    assert!(a.global_skills);

    // --claude-md is a no-op alias of the default.
    assert!(ok(&["--no-claude-md", "--claude-md"]).claude_md);
    assert!(ok(&["--plugin-source", "--force-downgrade"]).plugin_source);

    // 4cac0774: the status display is a default artifact; --no-statusline opts
    // this run out.
    assert!(ok(&["--repo-root", "/x"]).statusline, "on by default");
    assert!(!ok(&["--no-statusline"]).statusline);

    assert!(!ok(&["--repo-root", "/x"]).skillstation, "off by default");
    assert!(ok(&["--skillstation"]).skillstation);
}

#[test]
fn parse_args_rejects_unknown_flags_and_bad_runtimes() {
    let err = |argv: &[&str]| {
        match parse_args(&argv.iter().map(|s| s.to_string()).collect::<Vec<_>>()) {
            ParseOutcome::Error(m) => m,
            _ => panic!("expected an error"),
        }
    };
    assert_eq!(err(&["--nope"]), "Unknown argument: --nope");
    assert_eq!(
        err(&["--runtime", "rust"]),
        "--runtime must be claude, codex, pi, or both (got: rust)"
    );
}

// ── Pi role table (host-packaging-gaps D2/D3) ──────────────────────────────

fn config_path(fx: &Fixture) -> PathBuf {
    fx.repo.join(".bee").join("config.json")
}

fn pi_items(payload: &Value, key: &str) -> Vec<Value> {
    payload[key].as_array().unwrap().iter().filter(|i| i["action"] == "add_pi_team").cloned().collect()
}

fn read_json(p: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

#[test]
fn runtime_pi_parses_plans_and_applies() {
    let parsed = parse_args(&["--runtime".to_string(), "pi".to_string()]);
    assert!(matches!(parsed, ParseOutcome::Parsed(a) if a.runtime == "pi"));
    let fx = fixture();
    assert_eq!(plan(&fx, &["--runtime", "pi"])["status"], "changes_needed");
    let a = apply(&fx, &["--runtime", "pi"]);
    assert_eq!(a["status"], "applied");
    assert_eq!(a["recheck"], "up_to_date");
}

#[test]
fn a_fresh_apply_writes_the_pi_table_and_records_the_offer() {
    let fx = fixture();
    apply(&fx, &[]);
    let config = read_json(&team_json_path(&fx));
    let pi = config["team"]["pi"].as_object().unwrap();
    assert_eq!(pi.len(), 19);
    assert_eq!(
        pi.keys().collect::<Vec<_>>(),
        config["team"]["claude"].as_object().unwrap().keys().collect::<Vec<_>>()
    );
    for (name, slot) in pi {
        assert_eq!(slot["kind"], "herding", "{name}");
        assert_eq!(slot["agent"], "pi", "{name}");
        assert!(slot["description"].as_str().is_some_and(|d| !d.is_empty()), "{name}");
    }
    assert_eq!(config["herding"]["agents"]["pi"], json!(["pi"]));
    let ledger = read_json(&fx.repo.join(".bee").join("onboarding.json"));
    assert_eq!(ledger["pi_team_offered"], true);
    // Deleting the table afterwards is respected.
    let mut trimmed = config.clone();
    trimmed["team"].as_object_mut().unwrap().remove("pi");
    let body = format!("{}\n", crate::jsjson::stringify_pretty(&trimmed));
    write(&team_json_path(&fx), &body);
    assert!(pi_items(&plan(&fx, &[]), "plan").is_empty());
    apply(&fx, &[]);
    assert_eq!(std::fs::read_to_string(team_json_path(&fx)).unwrap(), body);
}

#[test]
fn a_fresh_apply_seeds_the_design_role_and_renders_the_bee_comb_agent() {
    let fx = fixture();
    let template = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..").join("..").join("..").join("bee").join("agents").join("bee-comb.md.tmpl");
    write(
        &fx.root.join("packages").join("bee").join("agents").join("bee-comb.md.tmpl"),
        &std::fs::read_to_string(&template).unwrap(),
    );
    apply(&fx, &[]);
    let config = read_json(&team_json_path(&fx));
    assert_eq!(config["team"]["claude"]["design"]["model"], "sonnet");
    assert_eq!(config["team"]["pi"]["design"]["kind"], "herding");
    let rendered =
        std::fs::read_to_string(fx.repo.join(".claude").join("agents").join("bee-comb.md")).unwrap();
    assert!(rendered.starts_with("---\nname: bee-comb\n"), "{rendered}");
    assert!(rendered.contains("load the `bee-design` skill"), "{rendered}");
}

/// A 4-space, CRLF config with a `team` but no `team.pi`.
const EXISTING_CONFIG: &str = "{\r\n    \"host_shell\": \"posix\",\r\n    \"team\": {\r\n        \"claude\": {\r\n            \"code\": \"opus\"\r\n        }\r\n    },\r\n    \"herding\": {\r\n        \"agents\": {\r\n            \"mine\": [\"claude\"]\r\n        }\r\n    },\r\n    \"zeta\": 1\r\n}\r\n";

#[test]
fn an_existing_config_gains_the_pi_table_once_keeping_everything_else() {
    let fx = fixture();
    write(&config_path(&fx), EXISTING_CONFIG);
    let p = plan(&fx, &[]);
    let items = pi_items(&p, "plan");
    assert_eq!(items, vec![json!({"action": "add_pi_team", "path": ".bee/config.json", "table": "team"})]);
    let notice = |payload: &Value| {
        payload["notices"].as_array().unwrap().iter().any(|n| {
            let n = n.as_str().unwrap();
            n.contains("team.pi") && n.contains("herding.agents.pi") && n.contains(".bee/config.json")
        })
    };
    assert!(notice(&p), "plan names the keys");

    let a = apply(&fx, &[]);
    assert!(notice(&a), "apply names the keys");
    assert_eq!(a["recheck"], "up_to_date");
    let text = std::fs::read_to_string(config_path(&fx)).unwrap();
    assert!(text.ends_with("}\r\n"));
    assert!(!text.replace("\r\n", "").contains('\n'), "every line ending stays CRLF");
    assert!(text.starts_with("{\r\n    \"host_shell\": \"posix\",\r\n    \"team\": {\r\n        \"claude\""));
    let v: Value = serde_json::from_str(&text).unwrap();
    let before: Value = serde_json::from_str(EXISTING_CONFIG).unwrap();
    // Top-level keys: same order, nothing new.
    assert_eq!(
        v.as_object().unwrap().keys().collect::<Vec<_>>(),
        before.as_object().unwrap().keys().collect::<Vec<_>>()
    );
    assert_eq!(v["host_shell"], before["host_shell"]);
    assert_eq!(v["zeta"], before["zeta"]);
    assert_eq!(v["team"]["claude"]["code"], before["team"]["claude"]["code"]);
    assert_eq!(v["team"].as_object().unwrap().keys().collect::<Vec<_>>(), vec!["claude", "pi"]);
    assert_eq!(v["team"]["pi"], super::templates::default_config()["team"]["pi"]);
    assert_eq!(v["herding"]["agents"]["mine"], json!(["claude"]));
    assert_eq!(
        v["herding"]["agents"].as_object().unwrap().keys().collect::<Vec<_>>(),
        vec!["mine", "pi"]
    );
    assert_eq!(v["herding"]["agents"]["pi"], json!(["pi"]));

    // Second run: nothing to add.
    let p2 = plan(&fx, &[]);
    assert!(pi_items(&p2, "plan").is_empty());
    assert!(!notice(&p2));
}

#[test]
fn a_legacy_models_config_gains_models_pi() {
    let fx = fixture();
    write(&config_path(&fx), "{\n  \"models\": {\n    \"claude\": {}\n  }\n}\n");
    assert_eq!(pi_items(&plan(&fx, &[]), "plan")[0]["table"], "models");
    apply(&fx, &[]);
    let v = read_json(&config_path(&fx));
    assert_eq!(v["models"]["pi"], super::templates::default_config()["team"]["pi"]);
    assert!(v.get("team").is_none());
    assert_eq!(v["herding"], json!({"agents": {"pi": ["pi"]}}));
}

#[test]
fn a_config_the_pi_table_must_not_touch_stays_byte_identical() {
    let cases: [(&str, &str, Option<&str>, bool); 5] = [
        ("team.pi present", "{\n  \"team\": {\n    \"pi\": {\n      \"design\": {}\n    }\n  }\n}\n", None, false),
        (
            "team.pi only in config.local.json",
            "{\n  \"team\": {\n    \"claude\": {\n      \"design\": {}\n    }\n  }\n}\n",
            Some("{\"team\": {\"pi\": {\"code\": {\"kind\": \"herding\", \"agent\": \"pi\"}}}}"),
            false,
        ),
        ("unparseable", "{ not json", None, false),
        ("neither team nor models", "{\"host_shell\":\"posix\"}\n", None, false),
        ("offered already, then deleted", "{\n  \"team\": {\n    \"claude\": {}\n  }\n}\n", None, true),
    ];
    for (label, body, local, offered) in cases {
        let fx = fixture();
        write(&config_path(&fx), body);
        if let Some(local) = local {
            write(&fx.repo.join(".bee").join("config.local.json"), local);
        }
        if offered {
            // A first apply adds the table and records the offer; the user
            // then deletes the table again.
            assert_eq!(pi_items(&apply(&fx, &[]), "applied").len(), 1, "{label}: first offer");
            write(&config_path(&fx), body);
        }
        assert!(pi_items(&plan(&fx, &[]), "plan").is_empty(), "{label}: planned");
        let a = apply(&fx, &[]);
        assert_eq!(a["status"], "applied", "{label}");
        assert_eq!(std::fs::read_to_string(config_path(&fx)).unwrap(), body, "{label}: bytes");
        assert!(pi_items(&a, "applied").is_empty(), "{label}: applied");
    }
}

fn design_dirs_by_home(repo: &Path) -> Vec<(String, Vec<String>)> {
    let homes: Vec<(String, Vec<String>)> = skill_homes(repo)
        .into_iter()
        .map(|(rel, root)| {
            let names = super::util::read_dir_sorted(&root)
                .into_iter()
                .map(|e| e.name)
                .filter(|n| n.starts_with("bee-design"))
                .collect();
            (rel, names)
        })
        .collect();
    assert!(!homes.is_empty(), "the host has skill homes to check");
    homes
}

fn every_home_holds(repo: &Path, expected: &[&str]) {
    for (rel, names) in design_dirs_by_home(repo) {
        assert_eq!(names, expected, "{rel}");
    }
}

fn design_packs_recorded(fx: &Fixture) -> Value {
    read_json(&config_path(fx))["design"]["packs"].clone()
}

#[test]
fn picking_web_and_charts_installs_the_core_and_those_two_packs_only() {
    let fx = fixture();
    let a = apply(&fx, &["--design-packs", "web,charts"]);
    assert_eq!(a["status"], "applied");
    assert_eq!(a["recheck"], "up_to_date");
    every_home_holds(&fx.repo, &["bee-design", "bee-design-charts", "bee-design-web"]);
    for (rel, root) in skill_homes(&fx.repo) {
        assert_eq!(
            std::fs::read_to_string(root.join("bee-design-web").join("SKILL.md")).unwrap(),
            "bee-design-web\n",
            "{rel}"
        );
    }
    assert_eq!(design_packs_recorded(&fx), json!(["web", "charts"]));
    assert_eq!(plan(&fx, &[])["status"], "up_to_date", "the recorded pick needs no flag");
}

#[test]
fn dropping_a_pack_removes_only_its_dir_and_keeps_a_host_skill() {
    let fx = fixture();
    apply(&fx, &["--design-packs", "web,charts"]);
    for (_, root) in skill_homes(&fx.repo) {
        write(&root.join("my-design").join("SKILL.md"), "mine\n");
    }
    let a = apply(&fx, &["--design-packs", "web"]);
    assert_eq!(a["recheck"], "up_to_date");
    every_home_holds(&fx.repo, &["bee-design", "bee-design-web"]);
    for (rel, root) in skill_homes(&fx.repo) {
        assert_eq!(
            std::fs::read_to_string(root.join("my-design").join("SKILL.md")).unwrap(),
            "mine\n",
            "{rel}"
        );
    }
    assert_eq!(design_packs_recorded(&fx), json!(["web"]));
}

#[test]
fn a_host_with_no_pick_gets_no_design_dir() {
    let fx = fixture();
    let a = apply(&fx, &[]);
    assert_eq!(a["recheck"], "up_to_date");
    every_home_holds(&fx.repo, &[]);
    assert!(read_json(&config_path(&fx)).get("design").is_none());
}

#[test]
fn picking_none_removes_every_design_dir_and_records_none() {
    let fx = fixture();
    apply(&fx, &["--design-packs", "web"]);
    every_home_holds(&fx.repo, &["bee-design", "bee-design-web"]);
    let a = apply(&fx, &["--design-packs", "none"]);
    assert_eq!(a["recheck"], "up_to_date");
    every_home_holds(&fx.repo, &[]);
    assert_eq!(design_packs_recorded(&fx), json!("none"));
    assert_eq!(plan(&fx, &[])["status"], "up_to_date");
}

#[test]
fn an_unknown_pack_refuses_before_any_write() {
    let refusal = |value: &str| match parse_args(&["--design-packs".to_string(), value.to_string()]) {
        ParseOutcome::Error(m) => m,
        _ => panic!("{value} must refuse"),
    };
    let message = refusal("web,webb");
    assert!(message.contains("webb"), "{message}");
    for pack in ["web", "charts", "motion", "apple", "figma", "none"] {
        assert!(message.contains(pack), "names {pack}: {message}");
    }
    refusal("none,web");
    refusal("");

    let fx = fixture();
    let code = try_native(&[
        OsString::from("onboard"),
        OsString::from("--repo-root"),
        fx.repo.clone().into_os_string(),
        OsString::from("--apply"),
        OsString::from("--design-packs"),
        OsString::from("webb"),
    ]);
    assert_eq!(format!("{code:?}"), format!("{:?}", Some(ExitCode::from(1))));
    assert_eq!(std::fs::read_dir(&fx.repo).unwrap().count(), 0, "nothing written");
}

#[test]
fn a_design_pick_without_apply_reports_the_planned_write_only() {
    let fx = fixture();
    let p = plan(&fx, &["--design-packs", "charts,web"]);
    let writes: Vec<Value> =
        p["plan"].as_array().unwrap().iter().filter(|i| i["action"] == "set_design_packs").cloned().collect();
    assert_eq!(
        writes,
        vec![json!({"action": "set_design_packs", "path": ".bee/config.json", "packs": ["web", "charts"]})]
    );
    let synced: Vec<&str> = p["plan"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["action"] == "sync_skill" && i["target"] == "repo-claude")
        .map(|i| i["skill"].as_str().unwrap())
        .collect();
    assert_eq!(synced, vec!["bee-hive", "bee-design", "bee-design-charts", "bee-design-web"]);
    assert!(!fx.repo.join(".bee").exists());
    assert!(!fx.repo.join(".claude").exists());
}

fn design_offers(payload: &Value) -> usize {
    payload["notices"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|n| n.as_str() == Some(super::templates::DESIGN_PACKS_OFFER))
        .count()
}

#[test]
fn a_host_with_ui_files_and_no_pick_is_offered_the_packs() {
    let fx = fixture();
    write(&fx.repo.join("node_modules").join("pkg").join("index.html"), "<p></p>\n");
    write(&fx.repo.join("dist").join("app.css"), "p {}\n");
    write(&fx.repo.join("target").join("site").join("page.tsx"), "x\n");
    assert_eq!(design_offers(&plan(&fx, &[])), 0, "build and vendor trees are not the project's UI");

    write(&fx.repo.join("web").join("index.html"), "<p></p>\n");
    assert_eq!(design_offers(&plan(&fx, &[])), 1);
    let a = apply(&fx, &[]);
    assert_eq!(design_offers(&a), 1);
    every_home_holds(&fx.repo, &[]);
    assert!(read_json(&config_path(&fx)).get("design").is_none(), "the offer writes nothing");

    apply(&fx, &["--design-packs", "none"]);
    assert_eq!(design_offers(&plan(&fx, &[])), 0, "none is a pick");
    apply(&fx, &["--design-packs", "web"]);
    assert_eq!(design_offers(&plan(&fx, &[])), 0, "a list is a pick");
}

#[test]
fn a_host_with_no_ui_file_is_not_offered_the_packs() {
    let fx = fixture();
    write(&fx.repo.join("src").join("main.rs"), "fn main() {}\n");
    assert_eq!(design_offers(&plan(&fx, &[])), 0);
    assert_eq!(design_offers(&apply(&fx, &[])), 0);
}

#[test]
fn design_offer_is_reported_to_a_ui_host_that_has_no_pick() {
    let fx = fixture();
    write(&fx.repo.join("index.html"), "<p></p>\n");
    let p = plan(&fx, &[]);
    assert_eq!(p["design_offer"], true, "a UI host with no pick is offered");
    assert_eq!(design_offers(&p), 1, "the field and the notice come from one predicate");
    assert_eq!(apply(&fx, &[])["design_offer"], true);
    assert!(read_json(&config_path(&fx)).get("design").is_none(), "the field writes nothing");
}

#[test]
fn design_offer_stops_once_a_pick_is_recorded() {
    let fx = fixture();
    write(&fx.repo.join("index.html"), "<p></p>\n");
    for pick in ["web,charts", "none"] {
        let a = apply(&fx, &["--design-packs", pick]);
        assert_eq!(a["design_offer"], false, "{pick}: an applied pick stops the offer");
        assert_eq!(plan(&fx, &[])["design_offer"], false, "{pick}: a recorded pick stops the offer");
    }
    write(&config_path(&fx), "{\"design\":{\"packs\":[]}}");
    assert_eq!(notices::design_offer_due(&fx.repo), false, "an empty list is a pick");
}

#[test]
fn design_offer_is_absent_for_a_host_with_no_ui_file() {
    let fx = fixture();
    write(&fx.repo.join("src").join("main.rs"), "fn main() {}\n");
    assert_eq!(notices::design_offer_due(&fx.repo), false);
    assert_eq!(plan(&fx, &[])["design_offer"], false);
    assert_eq!(apply(&fx, &[])["design_offer"], false);
}

#[test]
fn skillstation_flag_names_the_publish_in_the_registry_payload() {
    let raw = include_str!("../generated/registry_payload.json");
    let payload: Value = serde_json::from_str(raw).expect("the embedded registry payload parses");
    let onboard = payload["commands"]
        .as_array()
        .expect("commands is an array")
        .iter()
        .find(|c| c["name"] == "onboard")
        .expect("onboard is registered");
    let declared = &onboard["parameters"]["properties"]["skillstation"];
    assert_eq!(declared["type"], "boolean", "--skillstation is a flag");
    let described = declared["description"].as_str().unwrap_or_default();
    assert!(described.contains("bee-deploying"), "names the skill: {described}");
    assert!(described.contains("skipped"), "names the loud-skip outcome: {described}");
}

fn with_bee_deploying(fx: &Fixture) {
    write(&fx.root.join("skills").join("bee-deploying").join("SKILL.md"), "deploy\n");
}

fn publish_items(payload: &Value, key: &str) -> Vec<Value> {
    payload[key]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["action"] == "publish_skillstation")
        .cloned()
        .collect()
}

#[test]
fn the_plan_publishes_exactly_the_hub_skills_and_only_when_asked() {
    let fx = fixture();
    with_bee_deploying(&fx);

    let without = plan(&fx, &[]);
    assert!(
        publish_items(&without, "plan").is_empty(),
        "without the flag no item appears: {:?}",
        publish_items(&without, "plan")
    );

    let with = plan(&fx, &["--skillstation"]);
    let published = publish_items(&with, "plan");
    assert_eq!(published.len(), 1, "one item per HUB_SKILLS entry: {published:?}");
    assert_eq!(published[0]["skill"], "bee-deploying");
    assert_eq!(published[0]["target"], "skillstation");
    assert_eq!(
        published[0]["path"],
        ".claude/skills/bee-deploying",
        "the path is the repo-claude rendered root, never a second hand-written copy"
    );
    assert!(!fx.repo.join(".claude").exists(), "plan mode stays read-only");
    assert_eq!(published.len(), super::plan::HUB_SKILLS.len());
}

#[test]
fn the_plan_withholds_the_publish_when_the_skill_sync_is_off() {
    let fx = fixture();
    with_bee_deploying(&fx);
    let p = plan(&fx, &["--skillstation", "--plugin-source"]);
    assert!(
        publish_items(&p, "plan").is_empty(),
        "no sync means no rendered folder to publish: {:?}",
        publish_items(&p, "plan")
    );
}

#[test]
fn an_absent_skillstation_cli_is_a_loud_skip_and_the_onboard_still_applies() {
    struct ClearProgram;
    impl Drop for ClearProgram {
        fn drop(&mut self) {
            super::apply::set_skillstation_program(None);
        }
    }

    let fx = fixture();
    with_bee_deploying(&fx);
    let scratch = tempfile::tempdir().unwrap();
    let _clear = ClearProgram;
    super::apply::set_skillstation_program(Some(scratch.path().join("absent").join("skillstation")));

    let a = apply(&fx, &["--skillstation"]);

    assert_eq!(a["status"], "applied", "an absent CLI never reds the onboard");
    let skipped: Vec<Value> = a["skills"]["skipped"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["target"] == "skillstation")
        .cloned()
        .collect();
    assert_eq!(skipped.len(), 1, "exactly one loud skip: {skipped:?}");
    assert_eq!(skipped[0]["skill"], "bee-deploying");
    let reason = skipped[0]["reason"].as_str().unwrap_or_default();
    assert!(reason.contains("PATH"), "the reason names PATH: {reason}");
    assert!(!reason.contains('\n'), "the reason stays one line: {reason}");
    assert!(
        publish_items(&a, "applied").is_empty(),
        "a skipped publish is never also applied"
    );
    assert!(
        fx.repo.join(".claude").join("skills").join("bee-deploying").join("SKILL.md").exists(),
        "the per-project copy is the default install and is never withheld"
    );

    let off = apply(&fx, &[]);
    assert!(
        !off["skills"]["skipped"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["target"] == "skillstation"),
        "without the flag no skip appears"
    );
}

#[test]
fn run_skillstation_with_a_missing_program_says_it_is_not_on_path() {
    struct ClearProgram;
    impl Drop for ClearProgram {
        fn drop(&mut self) {
            super::apply::set_skillstation_program(None);
        }
    }

    let scratch = tempfile::tempdir().unwrap();
    let _clear = ClearProgram;
    super::apply::set_skillstation_program(Some(scratch.path().join("absent").join("skillstation")));

    let err = super::apply::run_skillstation(scratch.path(), &["skill", "list", "--json"])
        .expect_err("a missing program never yields a value");

    assert_eq!(err, "skillstation is not on PATH");
}

#[test]
fn design_offer_flag_is_listed_in_onboard_help() {
    let raw = include_str!("../generated/registry_payload.json");
    let payload: Value = serde_json::from_str(raw).expect("the embedded registry payload parses");
    let onboard = payload["commands"]
        .as_array()
        .expect("commands is an array")
        .iter()
        .find(|c| c["name"] == "onboard")
        .expect("onboard is registered");
    let declared = &onboard["parameters"]["properties"]["design-packs"];
    assert_eq!(declared["type"], "string", "--design-packs is a comma list");
    let described = declared["description"].as_str().unwrap_or_default();
    for pack in ["web", "charts", "motion", "apple", "figma", "none"] {
        assert!(described.contains(pack), "the description names {pack}: {described}");
    }

    let bin = crate::test_support::built_bee();
    let out = std::process::Command::new(&bin).args(["onboard", "--help"]).output().unwrap();
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.status.success(), "`bee onboard --help` failed: {said}");
    assert!(said.contains("--design-packs"), "help must list the flag: {said}");
}

const DESIGNLESS_CONFIG: &str = "{\r\n    \"host_shell\": \"posix\",\r\n    \"team\": {\r\n        \"claude\": {\r\n            \"code\": \"opus\"\r\n        },\r\n        \"pi\": {\r\n            \"code\": {\r\n                \"kind\": \"herding\",\r\n                \"agent\": \"pi\"\r\n            }\r\n        }\r\n    },\r\n    \"zeta\": 1\r\n}\r\n";

#[test]
fn an_existing_config_gains_the_design_role_once_keeping_its_other_bytes() {
    let fx = fixture();
    write(&config_path(&fx), DESIGNLESS_CONFIG);
    let a = apply(&fx, &[]);
    assert_eq!(a["recheck"], "up_to_date");

    let text = std::fs::read_to_string(config_path(&fx)).unwrap();
    let v: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["team"]["claude"]["design"]["model"], "sonnet");
    let description = v["team"]["claude"]["design"]["description"].as_str().unwrap().to_string();
    assert!(!description.is_empty());
    assert_eq!(
        v["team"]["pi"]["design"],
        json!({"kind": "herding", "agent": "pi", "description": description})
    );
    let expected = DESIGNLESS_CONFIG
        .replace(
            "\"code\": \"opus\"\r\n",
            &format!(
                "\"code\": \"opus\",\r\n            \"design\": {{\r\n                \"model\": \"sonnet\",\r\n                \"description\": \"{description}\"\r\n            }}\r\n"
            ),
        )
        .replace(
            "\"agent\": \"pi\"\r\n            }\r\n",
            &format!(
                "\"agent\": \"pi\"\r\n            }},\r\n            \"design\": {{\r\n                \"kind\": \"herding\",\r\n                \"agent\": \"pi\",\r\n                \"description\": \"{description}\"\r\n            }}\r\n"
            ),
        );
    assert_eq!(text, expected);
    assert_eq!(read_json(&fx.repo.join(".bee").join("onboarding.json"))["design_role_offered"], true);

    write(&config_path(&fx), DESIGNLESS_CONFIG);
    let p = plan(&fx, &[]);
    assert!(!actions(&p, "plan").contains(&"add_design_role".to_string()));
    apply(&fx, &[]);
    assert_eq!(std::fs::read_to_string(config_path(&fx)).unwrap(), DESIGNLESS_CONFIG, "a deleted row stays deleted");
}

#[test]
fn help_declines_so_the_shared_help_surface_answers() {
    assert!(matches!(parse_args(&["--help".to_string()]), ParseOutcome::Delegate));
    assert!(matches!(parse_args(&["-h".to_string()]), ParseOutcome::Delegate));
    assert!(try_native(&[OsString::from("onboard"), OsString::from("--help")]).is_none());
}

#[test]
fn probe_declines_every_non_onboard_argv() {
    assert!(try_native(&[]).is_none());
    assert!(try_native(&[OsString::from("status")]).is_none());
    assert!(try_native(&[OsString::from("cells"), OsString::from("list")]).is_none());
}

// ── plan on an empty repo ──────────────────────────────────────────────────

#[test]
fn plan_on_an_empty_repo_lists_the_whole_install() {
    let fx = fixture();
    let p = plan(&fx, &[]);
    assert_eq!(p["status"], "changes_needed");
    assert_eq!(p["bee_version"], VERSION);
    assert_eq!(p["source"], "source_checkout");

    let acts = actions(&p, "plan");
    // Order is the engine's section order, not alphabetical.
    let expected_head = vec![
        "create_agents_block",
        "propose_agents_header",
        "create_runtime_file", // .bee/state.json
        "create_runtime_file",
        "create_runtime_file",
        "create_runtime_file",
        "create_runtime_file",
        "create_runtime_file",
        "create_runtime_file", // .bee/config-sample.json (config-sample-herding D3)
        "create_dir",
        "create_dir",
        "copy_helper",
    ];
    assert_eq!(acts[..expected_head.len()], expected_head[..]);
    assert!(acts.contains(&"create_gitignore_block".to_string()));
    assert!(acts.contains(&"create_gitattributes_block".to_string()));
    assert!(acts.contains(&"create_claude_md".to_string()));
    assert!(acts.contains(&"write_onboarding".to_string()));
    assert!(acts.contains(&"sync_skill".to_string()));
    // 4cac0774: a virgin host declares no statusLine, so the whole install now
    // includes writing the entry and vendoring the script — unless the host
    // shell is PowerShell, where onboarding skips the bash status display.
    let statusline = !super::merge::host_shell_is_powershell(&fx.repo);
    assert_eq!(acts.contains(&"merge_statusline_settings".to_string()), statusline);
    assert_eq!(acts.contains(&"copy_statusline".to_string()), statusline);

    // The nested expertise pattern file is planned by its POSIX-relative name.
    let expertise = paths_for(&p, "plan", "copy_expertise");
    assert_eq!(
        expertise,
        vec![
            ".bee/expertise/tests.md".to_string(),
            ".bee/expertise/tests/patterns/differential-testing.md".to_string()
        ]
    );

    let targets = p["skills"]["targets"].as_array().unwrap();
    assert_eq!(targets.len(), 2);
    assert_eq!(targets[0]["kind"], "repo-claude");
    assert_eq!(targets[0]["mode"], "fresh");
    assert_eq!(targets[1]["kind"], "repo-agents");
    assert_eq!(targets[0]["versions"]["source"], VERSION);
    assert_eq!(targets[0]["versions"]["host_helpers"], "absent");
    assert_eq!(targets[0]["versions"]["installed_skills"], "absent");
    // Plan mode never writes.
    assert!(!fx.repo.join(".bee").exists());
}

#[test]
fn plan_payload_key_order_matches_node() {
    let fx = fixture();
    let p = plan(&fx, &[]);
    let keys: Vec<&str> = p.as_object().unwrap().keys().map(|k| k.as_str()).collect();
    assert_eq!(
        keys,
        vec![
            "repo_root",
            "status",
            "source",
            "bee_version",
            "plan",
            "skills",
            "notices",
            "design_offer",
            "workspace_protocol"
        ]
    );
    // No worktree_migration key for an ordinary checkout (must_have truth).
    assert!(p.get("worktree_migration").is_none());
}

// ── apply, then idempotence ────────────────────────────────────────────────

#[test]
fn apply_on_an_empty_repo_then_reapply_is_a_no_op() {
    let fx = fixture();
    let statusline = !super::merge::host_shell_is_powershell(&fx.repo);
    let a = apply(&fx, &[]);
    assert_eq!(a["status"], "applied");
    assert_eq!(a["recheck"], "up_to_date");
    assert_eq!(a["recheck_plan"].as_array().unwrap().len(), 0);
    assert!(a["recheck_skills"].is_null());

    // AGENTS.md carries the block AND the proposed header.
    let agents = std::fs::read_to_string(fx.repo.join("AGENTS.md")).unwrap();
    assert!(agents.starts_with("# repo\n\n<!-- [unknown] one-line project description"));
    assert!(agents.contains("<!-- BEE:START -->\n# bee\n\nrules here\n<!-- BEE:END -->\n"));

    // CLAUDE.md, gitignore block, stubs, vendored lib/helpers/prompts.
    assert!(std::fs::read_to_string(fx.repo.join("CLAUDE.md")).unwrap().contains("@AGENTS.md"));
    let gi = std::fs::read_to_string(fx.repo.join(".gitignore")).unwrap();
    assert!(gi.starts_with("# BEE:START\n.bee/state.json\n"));
    assert!(gi.ends_with("# BEE:END\n"));

    let ga = std::fs::read_to_string(fx.repo.join(".gitattributes")).unwrap();
    assert!(ga.starts_with("# BEE:START\n"));
    assert!(ga.ends_with("# BEE:END\n"));
    for log in [
        "decisions.jsonl",
        "decisions-archive.jsonl",
        "backlog.jsonl",
        "review-candidates.jsonl",
        "deferred-queue.jsonl",
        "wave-ledger.jsonl",
    ] {
        assert!(ga.contains(&format!(".bee/{log} merge=union\n")), "{log} missing from .gitattributes");
    }
    assert!(fx.repo.join(".bee").join("bin").join("lib").join("cells.mjs").exists());
    assert!(fx.repo.join(".bee").join("bin").join("prompts").join("worker-cell.md").exists());
    assert_eq!(
        std::fs::read_to_string(fx.repo.join(".bee").join("LEADER.md")).unwrap(),
        "# leader doctrine\n"
    );
    for name in ["multi-session", "handoff", "bee-defects"] {
        assert_eq!(
            std::fs::read_to_string(fx.repo.join(".bee").join("playbooks").join(format!("{name}.md")))
                .unwrap(),
            format!("# {name}\n")
        );
    }

    // config-sample-herding D3: the annotated sample is seeded verbatim
    // (embedded from the bee repo's own .bee/config-sample.json) and carries
    // the herding key.
    let sample: Value = serde_json::from_str(
        &std::fs::read_to_string(fx.repo.join(".bee").join("config-sample.json")).unwrap(),
    )
    .unwrap();
    assert!(sample.get("herding").is_some());
    assert!(fx.repo.join("docs").join("specs").join("reading-map.md").exists());
    assert!(fx.repo.join("docs").join("history").join("learnings").join("critical-patterns.md").exists());

    // The nested expertise pattern landed at its nested path, not flattened.
    assert_eq!(
        std::fs::read_to_string(
            fx.repo.join(".bee").join("expertise").join("tests").join("patterns").join("differential-testing.md")
        )
        .unwrap(),
        "differential testing pattern\n"
    );
    assert_eq!(
        std::fs::read_to_string(fx.repo.join(".bee").join("expertise").join("tests.md")).unwrap(),
        "tests guide\n"
    );

    for rel in [".claude/skills", ".agents/skills"] {
        let root = super::util::join_rel(&fx.repo, rel);
        assert!(root.join("bee-hive").join("SKILL.md").exists(), "{rel}");
        assert!(root.join("bee-hive").join("references").join("r.md").exists(), "{rel}");
        let stamp: Value =
            serde_json::from_str(&std::fs::read_to_string(root.join(".bee-skills-version.json")).unwrap())
                .unwrap();
        assert_eq!(stamp["version"], VERSION);
        let sidecar: Value =
            serde_json::from_str(&std::fs::read_to_string(root.join(".bee-render.json")).unwrap())
                .unwrap();
        assert_eq!(sidecar["schema"], "bee-render/2");
        assert_eq!(sidecar["skills"][0]["name"], "bee-hive");
    }
    assert_eq!(
        serde_json::from_str::<Value>(
            &std::fs::read_to_string(fx.repo.join(".agents").join("skills").join(".bee-render.json")).unwrap()
        )
        .unwrap()["target_runtime"],
        "codex"
    );

    // The ledger.
    let ledger: Value = serde_json::from_str(
        &std::fs::read_to_string(fx.repo.join(".bee").join("onboarding.json")).unwrap(),
    )
    .unwrap();
    let keys: Vec<&str> = ledger.as_object().unwrap().keys().map(|k| k.as_str()).collect();
    assert_eq!(
        keys,
        vec![
            "schema_version",
            "bee_version",
            "managed",
            "agents_sync",
            "pi_team_offered",
            "design_role_offered",
            "created_at",
            "updated_at"
        ]
    );
    assert_eq!(ledger["schema_version"], "1.0");
    assert_eq!(ledger["bee_version"], VERSION);
    let managed_keys: Vec<&str> =
        ledger["managed"].as_object().unwrap().keys().map(|k| k.as_str()).collect();
    // 4cac0774: a fresh host declares no `statusLine`, so onboarding writes the
    // entry, vendors the script, and therefore OWNS the pair — the managed
    // ledger records its hashes from the first apply. Under the old opt-in this
    // key was absent here. A PowerShell host skips the pair, so owns nothing.
    let mut expected = vec![
        "agents_block",
        "gitignore_block",
        "gitattributes_block",
        "helpers",
        "lib",
        "expertise",
        "prompts",
        "leader",
        "playbooks",
    ];
    if statusline {
        expected.push("statusline");
    }
    assert_eq!(managed_keys, expected);
    // The managed hash is of the file's UTF-8 STRING content (hashFile).
    assert_eq!(
        ledger["managed"]["expertise"]["tests/patterns/differential-testing.md"],
        json!(super::util::sha256_str("differential testing pattern\n"))
    );
    assert_eq!(
        ledger["managed"]["agents_block"],
        json!(super::util::sha256_str(
            "<!-- BEE:START -->\n# bee\n\nrules here\n<!-- BEE:END -->\n"
        ))
    );

    // IDEMPOTENCE: a fresh plan is empty and a second apply changes nothing.
    let p2 = plan(&fx, &[]);
    assert_eq!(p2["status"], "up_to_date");
    assert_eq!(p2["plan"].as_array().unwrap().len(), 0);
    let ledger_path = fx.repo.join(".bee").join("onboarding.json");
    let mut aged = read_json(&ledger_path);
    aged["updated_at"] = json!("2020-01-02T00:00:00.000Z");
    write(&ledger_path, &format!("{}\n", serde_json::to_string_pretty(&aged).unwrap()));
    let before = tree_snapshot(&fx.repo);
    let a2 = apply(&fx, &[]);
    assert!(a2["applied"].as_array().unwrap().is_empty(), "a settled repo applies nothing");
    assert_eq!(a2["recheck"], "up_to_date");
    assert_eq!(tree_snapshot(&fx.repo), before);
}

#[test]
fn a_new_project_gets_no_opencode_folder() {
    let fx = fixture();
    write(&fx.root.join(".opencode").join("plugins").join("bee-guard.ts"), "guard\n");
    write(
        &fx.root.join("packages").join("bee").join("agents").join("bee-worker.md.tmpl"),
        "---\nname: bee-worker\ndescription: build worker\nmodel: {{TIER_MODEL}}\n---\nbody\n",
    );

    let p = plan(&fx, &[]);
    let a = apply(&fx, &[]);

    assert_eq!(a["status"], "applied", "{a}");
    assert!(!p["plan"].to_string().contains(".opencode"), "{p}");
    assert!(!fx.repo.join(".opencode").exists());
    let ledger = read_json(&fx.repo.join(".bee").join("onboarding.json"));
    assert!(ledger["agents_sync"].get("opencode").is_none(), "{ledger}");
}

#[test]
fn an_upgrade_leaves_an_existing_opencode_folder_as_it_is() {
    let fx = fixture();
    apply(&fx, &[]);
    let old = fx.repo.join(".opencode");
    for rel in [
        "skills/bee-hive/SKILL.md",
        "skills/.bee-render.json",
        "skills/.bee-skills-version.json",
        "agent/bee-worker.md",
        "agent/bee-build.md",
        "plugins/bee-guard.ts",
    ] {
        write(&super::util::join_rel(&old, rel), "from an old install\n");
    }
    let before = tree_snapshot(&old);
    bump_source(&fx);
    write(&fx.root.join("skills").join("bee-hive").join("SKILL.md"), "hive two\n");
    write(&fx.root.join(".opencode").join("plugins").join("bee-guard.ts"), "guard\n");

    let (code, a) = apply_coded(&fx);

    assert_eq!(code, format!("{:?}", ExitCode::SUCCESS), "{a}");
    assert_eq!(a["recheck"], "up_to_date", "{a}");
    assert!(!a["applied"].to_string().contains(".opencode"), "{a}");
    assert_eq!(tree_snapshot(&old), before);
}

#[test]
fn an_upgrade_keeps_an_opencode_roster_key_byte_for_byte() {
    for table in ["team", "models"] {
        let fx = fixture();
        let key = "    \"opencode\": {\n      \"generation\": \"opencode/big-pickle\",\n      \"review\": null,\n      \"test\": 7\n    }";
        let config = fx.repo.join(".bee").join("config.json");
        write(
            &config,
            &format!("{{\n  \"{table}\": {{\n    \"claude\": {{\n      \"generation\": \"sonnet\"\n    }},\n{key}\n  }}\n}}\n"),
        );

        let (code, a) = apply_coded(&fx);

        assert_eq!(code, format!("{:?}", ExitCode::SUCCESS), "{table}: {a}");
        assert_eq!(a["recheck"], "up_to_date", "{table}: {a}");
        assert!(!a["notices"].to_string().contains("opencode"), "{table}: {a}");
        let after = std::fs::read_to_string(&config).unwrap();
        assert!(after.contains(key), "{table}: {after}");
        assert_eq!(plan(&fx, &[])["plan"], json!([]), "{table}");
        assert!(!fx.repo.join(".opencode").exists(), "{table}");
    }
}

#[test]
fn a_new_project_config_names_no_opencode() {
    let fx = fixture();

    apply(&fx, &[]);

    for name in ["config.json", "team.json"] {
        let text = std::fs::read_to_string(fx.repo.join(".bee").join(name)).unwrap();
        assert!(text.contains("claude"), "{name} holds no roster: {text}");
        assert!(!text.contains("opencode"), "{name}: {text}");
    }
}

#[test]
fn an_upgrade_leaves_a_config_with_opencode_keys_byte_for_byte() {
    let fx = fixture();
    apply(&fx, &[]);
    let config = fx.repo.join(".bee").join("config.json");
    let team = fx.repo.join(".bee").join("team.json");
    let config_text = "{ \"models\": {\"opencode\": {\"review\": null, \"test\": 7}},\n   \"retry\": {\"fallbackChains\": {\"design\": [\"sonnet\"]}},\n \"herding\": {\"agents\": {\"mine\": [\"opencode\", \"--auto\"]}} }\n\n";
    let team_text = "{ \"team\": {\"opencode\": {\"design\": \"big-pickle\"},\n  \"claude\": {\"review\": {\"kind\": \"cli\", \"command\": \"opencode run\"}}} }\n\n";
    write(&config, config_text);
    write(&team, team_text);
    bump_source(&fx);

    let (code, a) = apply_coded(&fx);

    assert_eq!(code, format!("{:?}", ExitCode::SUCCESS), "{a}");
    assert_eq!(a["recheck"], "up_to_date", "{a}");
    assert_eq!(std::fs::read_to_string(&config).unwrap(), config_text);
    assert_eq!(std::fs::read_to_string(&team).unwrap(), team_text);
}

#[test]
fn an_upgrade_keeps_the_opencode_rows_of_the_verify_skill_ledger() {
    let fx = fixture();
    apply(&fx, &[]);
    write(&fx.repo.join(".opencode/skills/verify-app/SKILL.md"), "from an old install\n");
    let path = fx.repo.join(".bee").join("onboarding.json");
    let mut ledger = read_json(&path);
    let rows = json!({"SKILL.md": "abc"});
    ledger["managed"]["verify_skills"] = json!({".opencode/skills/verify-app": rows});
    write(&path, &format!("{}\n", serde_json::to_string_pretty(&ledger).unwrap()));
    write(&fx.repo.join(".bee/verify/verify-app/SKILL.md"), "drive app\n");
    bump_source(&fx);

    apply(&fx, &[]);

    let after = read_json(&path);
    assert_eq!(after["managed"]["verify_skills"][".opencode/skills/verify-app"], rows, "{after}");
    assert!(fx.repo.join(".opencode/skills/verify-app/SKILL.md").is_file());
}

// ── Pi guard extension vendoring (pi-support D1) ──────────────────────────

#[test]
fn pi_guard_extension_installs_idempotently_and_repairs_drift() {
    let fx = fixture();
    write(&fx.root.join(".pi").join("extensions").join("bee-guard").join("index.ts"), "index v1\n");
    write(&fx.root.join(".pi").join("extensions").join("bee-guard").join("state.ts"), "state v1\n");

    let p = plan(&fx, &[]);
    assert_eq!(
        paths_for(&p, "plan", "copy_pi_extension"),
        vec![".pi/extensions/bee-guard/index.ts", ".pi/extensions/bee-guard/state.ts"]
    );

    let a = apply(&fx, &[]);
    assert_eq!(a["status"], "applied");
    assert_eq!(
        std::fs::read_to_string(fx.repo.join(".pi").join("extensions").join("bee-guard").join("index.ts"))
            .unwrap(),
        "index v1\n"
    );
    assert_eq!(
        std::fs::read_to_string(fx.repo.join(".pi").join("extensions").join("bee-guard").join("state.ts"))
            .unwrap(),
        "state v1\n"
    );

    let p2 = plan(&fx, &[]);
    assert!(!actions(&p2, "plan").contains(&"copy_pi_extension".to_string()));
    assert!(!actions(&p2, "plan").contains(&"create_dir".to_string()));
    let a2 = apply(&fx, &[]);
    assert!(!actions(&a2, "applied").contains(&"copy_pi_extension".to_string()));

    write(&fx.repo.join(".pi").join("extensions").join("bee-guard").join("state.ts"), "tampered\n");
    let p3 = plan(&fx, &[]);
    assert_eq!(paths_for(&p3, "plan", "copy_pi_extension"), vec![".pi/extensions/bee-guard/state.ts"]);
    apply(&fx, &[]);
    assert_eq!(
        std::fs::read_to_string(fx.repo.join(".pi").join("extensions").join("bee-guard").join("state.ts"))
            .unwrap(),
        "state v1\n"
    );
}

#[test]
fn a_source_checkout_with_no_pi_extension_plans_nothing_for_it() {
    let fx = fixture();
    write(&fx.repo.join(".pi").join("extensions").join("bee-guard.ts"), "legacy\n");
    write(&fx.repo.join(".pi").join("extensions").join("bee-guard").join("orphan.ts"), "orphan\n");
    let p = plan(&fx, &[]);
    assert!(!actions(&p, "plan").contains(&"copy_pi_extension".to_string()));
    assert!(!actions(&p, "plan").contains(&"remove_pi_extension".to_string()));
    assert!(fx.repo.join(".pi").join("extensions").join("bee-guard.ts").exists());
}

#[test]
fn onboard_removes_legacy_single_file_before_copying_folder() {
    let fx = fixture();
    write(&fx.root.join(".pi").join("extensions").join("bee-guard").join("index.ts"), "index v1\n");
    write(&fx.repo.join(".pi").join("extensions").join("bee-guard.ts"), "legacy\n");

    let p = plan(&fx, &[]);
    let items = p["plan"].as_array().unwrap();
    let legacy_remove_idx = items.iter().position(|i| i["action"] == "remove_pi_extension" && i["path"] == ".pi/extensions/bee-guard.ts");
    assert!(legacy_remove_idx.is_some());
    let first_copy_idx = items.iter().position(|i| i["action"] == "copy_pi_extension");
    assert!(first_copy_idx.is_some());
    assert!(legacy_remove_idx.unwrap() < first_copy_idx.unwrap());

    let a = apply(&fx, &[]);
    assert_eq!(a["status"], "applied");
    assert!(!fx.repo.join(".pi").join("extensions").join("bee-guard.ts").exists());
    assert!(fx.repo.join(".pi").join("extensions").join("bee-guard").join("index.ts").exists());
}

#[test]
fn onboard_prunes_unshipped_ts_in_guard_folder_and_preserves_non_ts() {
    let fx = fixture();
    write(&fx.root.join(".pi").join("extensions").join("bee-guard").join("index.ts"), "index v1\n");
    write(&fx.repo.join(".pi").join("extensions").join("bee-guard").join("index.ts"), "index v1\n");
    write(&fx.repo.join(".pi").join("extensions").join("bee-guard").join("old.ts"), "old\n");
    write(&fx.repo.join(".pi").join("extensions").join("bee-guard").join("notes.md"), "notes\n");

    let p = plan(&fx, &[]);
    assert_eq!(
        paths_for(&p, "plan", "remove_pi_extension"),
        vec![".pi/extensions/bee-guard/old.ts"]
    );

    apply(&fx, &[]);
    assert!(!fx.repo.join(".pi").join("extensions").join("bee-guard").join("old.ts").exists());
    assert!(fx.repo.join(".pi").join("extensions").join("bee-guard").join("notes.md").exists());
    assert!(fx.repo.join(".pi").join("extensions").join("bee-guard").join("index.ts").exists());

    let p2 = plan(&fx, &[]);
    assert_eq!(p2["plan"].as_array().unwrap().len(), 0);
}

#[test]
fn remove_pi_extension_arm_refuses_out_of_scope_paths() {
    let fx = fixture();
    let outside = fx.repo.join("outside.ts");
    write(&outside, "survive\n");

    let engine = Engine::from_plugin_root(fx.root.clone());
    let opts = Options {
        repo_hooks: false,
        claude_md: false,
        global_skills: false,
        skillstation: false,
        sync_skills: false,
        force_downgrade: false,
        plugin_source: false,
        statusline: false,
        claude_settings: true,
        runtime: "all".into(),
        design_packs: None,
        current_exe: None,
    };
    let mut computed = super::plan::compute_plan(&engine, &fx.repo, &opts);
    computed.plan.push(json!({"action": "remove_pi_extension", "path": ".pi/extensions/../outside.ts"}));
    computed.plan.push(json!({"action": "remove_pi_extension", "path": ".pi/extensions/bee-guard/sub/foo.ts"}));

    let outcome = super::apply::apply_computed_plan(&engine, &fx.repo, &opts, computed);
    if let ApplyOutcome::Ok(ok) = outcome {
        assert!(!ok.applied.iter().any(|i| i["action"] == "remove_pi_extension"));
    }
    assert!(outside.exists());
    assert!(super::apply::remove_pi_extension_admissible(".pi/extensions/bee-guard.ts"));
    assert!(super::apply::remove_pi_extension_admissible(".pi/extensions/bee-guard/index.ts"));
    assert!(!super::apply::remove_pi_extension_admissible(".pi/extensions/../outside.ts"));
}

/// (relative path, content) for every file under a repo, sorted.
fn tree_snapshot(root: &Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    fn walk(dir: &Path, prefix: &str, out: &mut Vec<(String, String)>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let rel = if prefix.is_empty() { name.clone() } else { format!("{prefix}/{name}") };
            match e.file_type() {
                Ok(ft) if ft.is_dir() => walk(&dir.join(&name), &rel, out),
                Ok(ft) if ft.is_file() => {
                    out.push((rel, std::fs::read_to_string(dir.join(&name)).unwrap_or_default()))
                }
                _ => {}
            }
        }
    }
    walk(root, "", &mut out);
    out.sort();
    out
}

// ── partially onboarded / drifted repairs ──────────────────────────────────

#[test]
fn a_drifted_repo_repairs_exactly_the_drifted_files() {
    let fx = fixture();
    apply(&fx, &[]);

    // Drift four different managed surfaces.
    write(&fx.repo.join(".bee").join("bin").join("lib").join("cells.mjs"), "tampered\n");
    std::fs::remove_dir_all(fx.repo.join(".claude").join("skills").join("bee-hive")).unwrap();
    write(&fx.repo.join(".bee").join("expertise").join("tests").join("patterns").join("differential-testing.md"), "tampered\n");
    let agents = std::fs::read_to_string(fx.repo.join("AGENTS.md")).unwrap();
    write(&fx.repo.join("AGENTS.md"), &agents.replace("rules here", "TAMPERED"));

    let p = plan(&fx, &[]);
    assert_eq!(p["status"], "changes_needed");
    let acts = actions(&p, "plan");
    assert!(acts.contains(&"update_agents_block".to_string()));
    assert!(acts.contains(&"copy_lib".to_string()));
    assert!(acts.contains(&"copy_expertise".to_string()));
    assert!(acts.contains(&"sync_skill".to_string()));
    // Untouched surfaces are NOT replanned.
    assert!(!acts.contains(&"create_claude_md".to_string()));
    assert!(!acts.contains(&"create_gitignore_block".to_string()));
    assert!(!acts.contains(&"create_stub".to_string()));
    // Only the drifted expertise file, not its sibling.
    assert_eq!(
        paths_for(&p, "plan", "copy_expertise"),
        vec![".bee/expertise/tests/patterns/differential-testing.md".to_string()]
    );
    // Only the claude root drifted; the agents root stays clean.
    let sync_targets: Vec<&str> = p["plan"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["action"] == "sync_skill")
        .map(|i| i["target"].as_str().unwrap())
        .collect();
    assert_eq!(sync_targets, vec!["repo-claude"]);

    let a = apply(&fx, &[]);
    assert_eq!(a["recheck"], "up_to_date");
    assert_eq!(
        std::fs::read_to_string(fx.repo.join(".bee").join("bin").join("lib").join("cells.mjs")).unwrap(),
        "// cells\n"
    );
    assert!(std::fs::read_to_string(fx.repo.join("AGENTS.md")).unwrap().contains("rules here"));
}

#[test]
fn a_tampered_host_version_marker_blocks_never_forceably() {
    let fx = fixture();
    apply(&fx, &[]);
    // R6 CUTOVER: the host_helpers version marker moved from
    // `.bee/bin/lib/state.mjs` (deleted with the vendored Node lib) to
    // `.bee/onboarding.json`'s `bee_version`. The GUARD is unchanged and this
    // test still proves it: a host marker that EXISTS but whose version cannot
    // be read is "unknown" — refuse, and never forceable (D3 / review P1-1).
    write(
        &fx.repo.join(".bee").join("onboarding.json"),
        "{\"schema_version\": \"1.0\", \"bee_version\": \"tampered\"}\n",
    );
    let p = plan(&fx, &[]);
    assert_eq!(p["status"], "blocked_downgrade");
    assert!(p["reason"].as_str().unwrap().contains("version unresolvable for host_helpers"));
    assert!(p["reason"].as_str().unwrap().contains("never forceable"));
    assert_eq!(p["versions"]["host_helpers"], "unknown");

    for argv in [
        vec!["--repo-root", fx.repo.to_str().unwrap(), "--json", "--apply"],
        vec!["--repo-root", fx.repo.to_str().unwrap(), "--json", "--apply", "--force-downgrade"],
    ] {
        let (code, a) = run_with_root(&fx.root, &argv);
        assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::from(1)), "{argv:?}");
        assert_eq!(a["status"], "blocked_downgrade");
        assert!(a.get("host_items").is_none(), "a non-forceable refusal never invites a force");
        assert!(
            std::fs::read_to_string(fx.repo.join(".bee").join("onboarding.json"))
                .unwrap()
                .contains("\"bee_version\": \"tampered\""),
            "zero mutations on a refused apply"
        );
    }
}

#[test]
fn a_partially_onboarded_repo_only_fills_the_gaps() {
    let fx = fixture();
    // Hand-place a few artifacts the way a half-finished install would.
    write(&fx.repo.join("AGENTS.md"), "# repo\n\nMy own project prose.\n");
    write(&fx.repo.join("CLAUDE.md"), "# Rules\n\n@AGENTS.md\n");
    write(&fx.repo.join(".gitignore"), "node_modules/\n");
    write(&fx.repo.join(".gitattributes"), "*.png binary\n");

    let p = plan(&fx, &[]);
    let acts = actions(&p, "plan");
    assert!(acts.contains(&"append_agents_block".to_string()));
    assert!(!acts.contains(&"propose_agents_header".to_string()), "existing prose suppresses it");
    assert!(!acts.contains(&"create_claude_md".to_string()));
    assert!(!acts.contains(&"append_claude_md_import".to_string()));
    assert!(acts.contains(&"append_gitignore_block".to_string()));
    assert!(acts.contains(&"append_gitattributes_block".to_string()));

    apply(&fx, &[]);
    let agents = std::fs::read_to_string(fx.repo.join("AGENTS.md")).unwrap();
    assert!(agents.starts_with("# repo\n\nMy own project prose.\n\n<!-- BEE:START -->"));
    let gi = std::fs::read_to_string(fx.repo.join(".gitignore")).unwrap();
    assert!(gi.starts_with("node_modules/\n\n# BEE:START\n"));
    let ga = std::fs::read_to_string(fx.repo.join(".gitattributes")).unwrap();
    assert!(ga.starts_with("*.png binary\n\n# BEE:START\n.bee/decisions.jsonl merge=union\n"));
    assert_eq!(plan(&fx, &[])["plan"].as_array().unwrap().len(), 0);
}

fn gitattributes_block() -> String {
    super::merge::render_gitattributes_block()
}

#[test]
fn onboarding_writes_the_gitattributes_block_once_and_keeps_host_lines() {
    let fx = fixture();
    write(&fx.repo.join(".gitattributes"), "*.png binary\n");

    let p = plan(&fx, &[]);
    assert_eq!(paths_for(&p, "plan", "append_gitattributes_block"), vec![".gitattributes"]);
    apply(&fx, &[]);

    let ga = std::fs::read_to_string(fx.repo.join(".gitattributes")).unwrap();
    assert_eq!(ga, format!("*.png binary\n\n{}\n", gitattributes_block().trim_end_matches('\n')));

    assert_eq!(plan(&fx, &[])["plan"].as_array().unwrap().len(), 0);
    let ga2 = std::fs::read_to_string(fx.repo.join(".gitattributes")).unwrap();
    assert!(ga2.starts_with("*.png binary\n"));
    assert_eq!(ga2, ga);

    write(&fx.repo.join(".gitattributes"), &format!("{ga}*.zip binary\n"));
    let p3 = plan(&fx, &[]);
    assert_eq!(p3["plan"].as_array().unwrap().len(), 0, "a host line after the block is not drift");
}

#[test]
fn a_drifted_gitattributes_block_is_rewritten_and_only_inside_the_markers() {
    let fx = fixture();
    write(&fx.repo.join(".gitattributes"), "*.png binary\n");
    apply(&fx, &[]);

    let ga = std::fs::read_to_string(fx.repo.join(".gitattributes")).unwrap();
    write(&fx.repo.join(".gitattributes"), &ga.replace("merge=union", "merge=ours"));

    let p = plan(&fx, &[]);
    assert_eq!(paths_for(&p, "plan", "update_gitattributes_block"), vec![".gitattributes"]);
    apply(&fx, &[]);
    let repaired = std::fs::read_to_string(fx.repo.join(".gitattributes")).unwrap();
    assert!(repaired.starts_with("*.png binary\n"));
    assert!(!repaired.contains("merge=ours"));
}

#[test]
fn a_decoy_gitattributes_marker_line_is_never_adopted() {
    let fx = fixture();
    write(&fx.repo.join(".gitattributes"), "# BEE:START custom notes\n*.png binary\n");
    let p = plan(&fx, &[]);
    assert_eq!(paths_for(&p, "plan", "append_gitattributes_block"), vec![".gitattributes"]);
    apply(&fx, &[]);
    let ga = std::fs::read_to_string(fx.repo.join(".gitattributes")).unwrap();
    assert!(ga.starts_with("# BEE:START custom notes\n*.png binary\n\n# BEE:START\n"));
}

fn git_ok(cwd: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("git must be on PATH for the gitattributes merge fixture");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn two_branches_appending_to_the_decision_log_merge_cleanly_after_onboarding() {
    let fx = fixture();
    apply(&fx, &[]);
    git_ok(&fx.repo, &["init", "-q", "-b", "main", "."]);
    git_ok(&fx.repo, &["config", "core.autocrlf", "false"]);
    git_ok(&fx.repo, &["config", "user.email", "bee@example.com"]);
    git_ok(&fx.repo, &["config", "user.name", "bee"]);
    git_ok(&fx.repo, &["add", "-A"]);
    git_ok(&fx.repo, &["commit", "-qm", "onboard"]);

    write(&fx.repo.join(".bee").join("decisions.jsonl"), "{\"id\":\"main\"}\n");
    git_ok(&fx.repo, &["add", ".bee/decisions.jsonl"]);
    git_ok(&fx.repo, &["commit", "-qm", "main append"]);

    git_ok(&fx.repo, &["checkout", "-q", "-b", "side", "HEAD~1"]);
    write(&fx.repo.join(".bee").join("decisions.jsonl"), "{\"id\":\"side\"}\n");
    git_ok(&fx.repo, &["add", ".bee/decisions.jsonl"]);
    git_ok(&fx.repo, &["commit", "-qm", "side append"]);

    git_ok(&fx.repo, &["checkout", "-q", "main"]);
    git_ok(&fx.repo, &["merge", "--no-edit", "side"]);

    let merged = std::fs::read_to_string(fx.repo.join(".bee").join("decisions.jsonl")).unwrap();
    assert_eq!(merged, "{\"id\":\"main\"}\n{\"id\":\"side\"}\n");
    assert_eq!(git_ok(&fx.repo, &["status", "--porcelain"]), "", "a union merge leaves nothing staged");
}

// ── --repo-hooks and foreign settings preservation ─────────────────────────

#[test]
fn repo_hooks_wires_both_projections_and_preserves_foreign_entries() {
    let fx = fixture();
    // A repo that already has its OWN hook entries and its own settings keys.
    write(
        &fx.repo.join(".claude").join("settings.json"),
        r#"{
  "permissions": { "allow": ["Bash(ls:*)"] },
  "hooks": {
    "PreToolUse": [
      { "matcher": "Bash", "hooks": [{ "type": "command", "command": "node ./tools/my-guard.mjs" }] }
    ],
    "Notification": [
      { "hooks": [{ "type": "command", "command": "say hi" }] }
    ]
  }
}
"#,
    );

    let p = plan(&fx, &["--repo-hooks"]);
    let acts = actions(&p, "plan");
    assert!(acts.contains(&"copy_repo_hook".to_string()));
    assert!(acts.contains(&"merge_repo_hook_settings".to_string()));
    assert!(acts.contains(&"merge_codex_hooks".to_string()));

    apply(&fx, &["--repo-hooks"]);

    let settings: Value = serde_json::from_str(
        &std::fs::read_to_string(fx.repo.join(".claude").join("settings.json")).unwrap(),
    )
    .unwrap();
    // Foreign top-level key survives, in place.
    assert_eq!(settings["permissions"]["allow"][0], "Bash(ls:*)");
    // Foreign hook entries survive, bee entries are appended after them.
    assert_eq!(settings["hooks"]["PreToolUse"][0]["hooks"][0]["command"], "node ./tools/my-guard.mjs");
    assert_eq!(settings["hooks"]["PreToolUse"].as_array().unwrap().len(), 5);
    assert_eq!(settings["hooks"]["Notification"][0]["hooks"][0]["command"], "say hi");
    // A .bak was taken.
    assert!(fx.repo.join(".claude").join("settings.json.bak").exists());
    // 2-space JSON with a trailing newline.
    let raw = std::fs::read_to_string(fx.repo.join(".claude").join("settings.json")).unwrap();
    assert!(raw.ends_with("}\n"));
    assert!(raw.contains("\n  \"hooks\": {"));

    // CUTOVER: a repo with no vendored binary yet gets the runtime-detecting
    // loop plus a VISIBLE fail-open, never a `node …bee-prompt-context.mjs`
    // command with nothing behind it.
    let cmd = settings["hooks"]["UserPromptSubmit"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap();
    assert!(!cmd.contains(".mjs"), "{cmd}");
    assert!(cmd.contains("exec \"$b\" hook prompt-context"), "{cmd}");
    assert!(cmd.contains("bee: hook binary missing"), "{cmd}");
    // Codex projection landed too.
    assert!(fx.repo.join(".codex").join("hooks.json").exists());
    assert!(fx.repo.join(".bee").join("bin").join("hooks").join("bee-write-guard.mjs").exists());

    // The ledger records the hook map, and the opt-in is sticky.
    let ledger: Value = serde_json::from_str(
        &std::fs::read_to_string(fx.repo.join(".bee").join("onboarding.json")).unwrap(),
    )
    .unwrap();
    assert!(ledger["managed"]["repo_hooks"]["bee-write-guard.mjs"].is_string());
    assert!(ledger["managed"]["repo_hooks"][".codex/hooks.json"].is_string());
    // A LATER run WITHOUT the flag still keeps hooks current (sticky opt-in).
    let p2 = plan(&fx, &[]);
    assert_eq!(p2["status"], "up_to_date");
    assert_eq!(p2["plan"].as_array().unwrap().len(), 0);
}

#[test]
fn malformed_settings_json_refuses_the_hooks_merge_with_zero_mutations() {
    let fx = fixture();
    let settings_path = fx.repo.join(".claude").join("settings.json");
    let original = r#"{"model": "opus", "hooks": {"#; // truncated / invalid JSON
    write(&settings_path, original);

    let a = apply(&fx, &["--repo-hooks"]);
    assert_eq!(a["status"], "blocked_hooks_merge");
    let reason = a["reason"].as_str().unwrap();
    assert!(reason.contains("settings.json"), "{reason}");
    assert!(reason.contains("not valid JSON"), "{reason}");
    // Zero mutations: the malformed file survives byte-for-byte, and nothing
    // else the apply would have written landed either.
    assert_eq!(std::fs::read_to_string(&settings_path).unwrap(), original);
    assert!(!fx.repo.join(".codex").join("hooks.json").exists());
    assert!(!fx.repo.join(".bee").join("onboarding.json").exists());
}

#[test]
fn non_object_hooks_key_refuses_instead_of_silently_dropping_it() {
    let fx = fixture();
    let settings_path = fx.repo.join(".claude").join("settings.json");
    let original = r#"{"model": "opus", "hooks": "not-an-object"}"#;
    write(&settings_path, original);

    let a = apply(&fx, &["--repo-hooks"]);
    assert_eq!(a["status"], "blocked_hooks_merge");
    let reason = a["reason"].as_str().unwrap();
    assert!(reason.contains("settings.json"), "{reason}");
    assert!(reason.contains("non-object \"hooks\""), "{reason}");
    assert_eq!(std::fs::read_to_string(&settings_path).unwrap(), original);
}

#[test]
fn non_array_event_value_refuses_instead_of_silently_dropping_it() {
    let fx = fixture();
    let settings_path = fx.repo.join(".claude").join("settings.json");
    let original = r#"{"hooks": {"PreToolUse": "not-an-array"}}"#;
    write(&settings_path, original);

    let a = apply(&fx, &["--repo-hooks"]);
    assert_eq!(a["status"], "blocked_hooks_merge");
    let reason = a["reason"].as_str().unwrap();
    assert!(reason.contains("settings.json"), "{reason}");
    assert!(reason.contains("non-array \"hooks.PreToolUse\""), "{reason}");
    assert_eq!(std::fs::read_to_string(&settings_path).unwrap(), original);
}

#[test]
fn hook_wiring_does_not_depend_on_a_vendored_binary_and_never_stacks() {
    let fx = fixture();
    apply(&fx, &["--repo-hooks"]);
    let read_command = |fx: &Fixture| -> Value {
        let settings: Value = serde_json::from_str(
            &std::fs::read_to_string(fx.repo.join(".claude").join("settings.json")).unwrap(),
        )
        .unwrap();
        settings["hooks"]["UserPromptSubmit"][0]["hooks"][0]["command"].clone()
    };
    let before = read_command(&fx);
    // Vendor the Rust binary, then re-onboard. The wiring resolves the binary
    // at HOOK time, so its presence at ONBOARD time changes nothing — and it
    // must not, or the same settings file would be wrong when read from a
    // linked worktree that has no binary of its own.
    let other_name = if std::env::consts::EXE_SUFFIX.is_empty() { "bee.exe" } else { "bee" };
    write(&fx.repo.join(".bee").join("bin").join(other_name), "MZ");
    let p = plan(&fx, &["--repo-hooks"]);
    assert_eq!(p["plan"].as_array().unwrap().len(), 0, "vendoring must not re-wire");
    assert_eq!(read_command(&fx), before);
    let cmd = before.as_str().unwrap();
    assert!(cmd.contains("$CLAUDE_PROJECT_DIR/.bee/bin/bee.exe"), "{cmd}");
    assert!(cmd.contains("--git-common-dir"), "the main-checkout arm: {cmd}");
    let settings: Value = serde_json::from_str(
        &std::fs::read_to_string(fx.repo.join(".claude").join("settings.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        settings["hooks"]["UserPromptSubmit"].as_array().unwrap().len(),
        2,
        "the node-shaped entry is REPLACED, never stacked beside the two bee rows \
(prompt context, activity)"
    );
}

// ── expertise removal ──────────────────────────────────────────────────────

#[test]
fn removing_a_nested_expertise_pattern_from_source_cleans_the_host() {
    let fx = fixture();
    apply(&fx, &[]);
    let vendored = fx
        .repo
        .join(".bee")
        .join("expertise")
        .join("tests")
        .join("patterns")
        .join("differential-testing.md");
    assert!(vendored.exists());

    std::fs::remove_file(
        fx.root.join("expertise").join("tests").join("patterns").join("differential-testing.md"),
    )
    .unwrap();

    let p = plan(&fx, &[]);
    assert_eq!(
        paths_for(&p, "plan", "remove_expertise"),
        vec![".bee/expertise/tests/patterns/differential-testing.md".to_string()]
    );
    apply(&fx, &[]);
    assert!(!vendored.exists(), "the nested orphan is actually cleaned");
    assert!(fx.repo.join(".bee").join("expertise").join("tests.md").exists());
    assert_eq!(plan(&fx, &[])["plan"].as_array().unwrap().len(), 0);
}

// ── refusals ───────────────────────────────────────────────────────────────

#[test]
fn a_disagreeing_release_tuple_blocks_with_zero_mutations() {
    let fx = fixture();
    write(&fx.root.join(".codex-plugin").join("plugin.json"), "{\"version\":\"1.0.0\"}");
    let p = plan(&fx, &[]);
    assert_eq!(p["status"], "blocked_no_source");
    assert!(p["reason"].as_str().unwrap().contains("tuple members disagree"));
    assert!(p["bee_version"].is_null());

    let (code, a) = run_with_root(
        &fx.root,
        &["--repo-root", fx.repo.to_str().unwrap(), "--json", "--apply"],
    );
    assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::from(1)));
    assert_eq!(a["status"], "blocked_no_source");
    assert!(!fx.repo.join(".bee").exists(), "a refused apply mutates nothing");
    assert!(!fx.repo.join("AGENTS.md").exists());
}

#[test]
fn an_older_source_refuses_a_downgrade_and_force_overrides_it() {
    let fx = fixture();
    apply(&fx, &[]);
    // Age the source below the installed host. R6 CUTOVER: the SOURCE version
    // is the plugin manifests now, and the HOST version is
    // .bee/onboarding.json's bee_version (written by the apply above), so
    // ageing the source means editing exactly these two files.
    write(&fx.root.join(".claude-plugin").join("plugin.json"), "{\"version\":\"1.0.0\"}");
    write(&fx.root.join(".codex-plugin").join("plugin.json"), "{\"version\":\"1.0.0\"}");
    // Drift one vendored lib module too, so the forceable refusal has a
    // copy_lib item to name as its blast radius.
    write(&fx.root.join("packages").join("bee").join("lib").join("cells.mjs"), "// cells v1\n");

    let p = plan(&fx, &[]);
    assert_eq!(p["status"], "blocked_downgrade");
    assert!(p["reason"].as_str().unwrap().contains("source 1.0.0 is older than"));
    assert_eq!(p["versions"]["installed_skills"], VERSION);

    let (code, a) = run_with_root(
        &fx.root,
        &["--repo-root", fx.repo.to_str().unwrap(), "--json", "--apply"],
    );
    assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::from(1)));
    assert_eq!(a["status"], "blocked_downgrade");
    // Forceable refusals name their blast radius.
    assert!(a["host_items"].as_array().unwrap().iter().any(|i| i["action"] == "copy_lib"));
    // The host is untouched by the refusal.
    assert_eq!(
        std::fs::read_to_string(fx.repo.join(".bee").join("bin").join("lib").join("cells.mjs")).unwrap(),
        "// cells\n"
    );

    let (code, forced) = run_with_root(
        &fx.root,
        &["--repo-root", fx.repo.to_str().unwrap(), "--json", "--apply", "--force-downgrade"],
    );
    assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::SUCCESS));
    assert_eq!(forced["status"], "applied");
    assert_eq!(forced["forced_downgrade"], true);
    assert_eq!(forced["versions"]["installed_skills"], VERSION);
    assert_eq!(
        std::fs::read_to_string(fx.repo.join(".bee").join("bin").join("lib").join("cells.mjs")).unwrap(),
        "// cells v1\n"
    );
}

// ── plugin-source / runtime gating ─────────────────────────────────────────

#[test]
fn plugin_source_skips_skill_sync_and_codex_runtime_adds_the_hybrid_hooks() {
    let fx = fixture();
    let p = plan(&fx, &["--plugin-source", "--runtime", "claude"]);
    let acts = actions(&p, "plan");
    assert!(!acts.contains(&"sync_skill".to_string()), "plugin-first skips projection");
    assert!(!acts.contains(&"merge_codex_hooks".to_string()));
    assert_eq!(p["skills"]["targets"].as_array().unwrap().len(), 0);

    let p = plan(&fx, &["--plugin-source", "--runtime", "codex"]);
    let acts = actions(&p, "plan");
    assert!(acts.contains(&"merge_codex_hooks".to_string()), "codex hybrid always wires hooks");
    assert!(acts.contains(&"copy_repo_hook".to_string()));

    apply(&fx, &["--plugin-source", "--runtime", "both"]);
    let ledger: Value = serde_json::from_str(
        &std::fs::read_to_string(fx.repo.join(".bee").join("onboarding.json")).unwrap(),
    )
    .unwrap();
    assert!(ledger["managed"]["codex_hooks"].is_object(), "a DISTINCT key from repo_hooks");
    assert!(ledger["managed"].get("repo_hooks").is_none());
    assert!(!fx.repo.join(".claude").join("skills").exists());
}

fn skill_dirs_by_home(repo: &Path) -> Vec<(String, Vec<String>)> {
    skill_homes(repo)
        .into_iter()
        .map(|(rel, root)| (rel, super::util::read_dir_sorted(&root).into_iter().map(|e| e.name).collect()))
        .collect()
}

#[test]
fn plugin_first_installs_the_picked_design_skills_and_no_other_skill() {
    let fx = fixture();
    apply(&fx, &["--plugin-source"]);
    for (rel, root) in skill_homes(&fx.repo) {
        assert!(!root.exists(), "no pick writes no skill dir: {rel}");
    }
    let a = apply(&fx, &["--plugin-source", "--design-packs", "web"]);
    assert_eq!(a["status"], "applied");
    assert_eq!(a["recheck"], "up_to_date");
    for (rel, names) in skill_dirs_by_home(&fx.repo) {
        assert_eq!(names, ["bee-design", "bee-design-web"], "{rel}");
    }
    assert_eq!(design_packs_recorded(&fx), json!(["web"]));
    assert_eq!(plan(&fx, &["--plugin-source"])["status"], "up_to_date", "the recorded pick needs no flag");
}

#[test]
fn plugin_first_prunes_dropped_design_skills_and_keeps_every_other_skill() {
    let fx = fixture();
    apply(&fx, &["--design-packs", "web,charts"]);
    let a = apply(&fx, &["--plugin-source", "--design-packs", "web"]);
    assert_eq!(a["recheck"], "up_to_date");
    for (rel, names) in skill_dirs_by_home(&fx.repo) {
        assert!(names.contains(&"bee-hive".to_string()), "{rel}: {names:?}");
    }
    every_home_holds(&fx.repo, &["bee-design", "bee-design-web"]);
    let a = apply(&fx, &["--plugin-source", "--design-packs", "none"]);
    assert_eq!(a["recheck"], "up_to_date");
    every_home_holds(&fx.repo, &[]);
    for (rel, names) in skill_dirs_by_home(&fx.repo) {
        assert!(names.contains(&"bee-hive".to_string()), "{rel}: {names:?}");
    }
    assert_eq!(design_packs_recorded(&fx), json!("none"));
}

// ── notices ────────────────────────────────────────────────────────────────

#[test]
fn notices_surface_detected_commands_and_a_stale_advisor_key() {
    let fx = fixture();
    write(&fx.repo.join("package.json"), r#"{"scripts":{"test":"vitest"}}"#);
    let p = plan(&fx, &[]);
    let notices = p["notices"].as_array().unwrap();
    assert!(notices[0].as_str().unwrap().contains("Detected candidates: test: npm test"));

    apply(&fx, &[]);
    let cfg = fx.repo.join(".bee").join("config.json");
    let mut v: Value = serde_json::from_str(&std::fs::read_to_string(&cfg).unwrap()).unwrap();
    v.as_object_mut().unwrap().insert("advisor".into(), json!({"mode": "x"}));
    std::fs::write(&cfg, v.to_string()).unwrap();
    let p = plan(&fx, &[]);
    assert!(p["notices"]
        .as_array()
        .unwrap()
        .iter()
        .any(|n| n.as_str().unwrap().starts_with("advisor mode was removed in 0.1.23")));
}

#[test]
fn onboard_notice_collection_offers_knowledge_setup_when_the_bundle_is_absent() {
    let fx = fixture();
    assert!(!fx.repo.join("docs").join("knowledge").join("index.md").exists());
    let p = plan(&fx, &[]);
    assert!(
        p["notices"].as_array().unwrap().iter().any(|n| n.as_str() == Some(notices::KNOWLEDGE_SETUP_OFFER)),
        "{:?}",
        p["notices"]
    );
}

// ── R6 cutover: stale vendored artifacts are REACHED, not stranded ────────
//
// Before the cutover, onboarding could remove a vendored LIB module that left
// the source (3c, ledger-derived) but had no equivalent for vendored HELPERS
// outside a hand-maintained RETIRED_HELPERS list, and none at all for vendored
// repo HOOKS. Deleting the whole `.mjs` tree at once turns both gaps into
// permanent litter on every host that ever onboarded — dead files at exactly
// the paths `.codex/hooks.json` and AGENTS.md still point agents at. These two
// tests are the proof that the new actions fire, and that they fire only where
// they are allowed to.

/// The source stops shipping a helper -> the host's copy is planned for
/// removal and actually unlinked, WITHOUT the name appearing in any list.
#[test]
fn a_helper_the_source_stopped_shipping_is_removed_from_the_host() {
    let fx = fixture();
    apply(&fx, &[]);
    let vendored = fx.repo.join(".bee").join("bin").join("bee.mjs");
    assert!(vendored.exists(), "fixture must vendor the helper first");

    // The R6 move: the helper leaves the SOURCE tree.
    std::fs::remove_file(fx.root.join("packages").join("bee").join("bee.mjs")).unwrap();

    let p = plan(&fx, &[]);
    let removals: Vec<&Value> = p["plan"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["action"] == "remove_helper")
        .collect();
    assert_eq!(
        removals.len(),
        1,
        "exactly one stale helper is owed, derived from the ledger: {:?}",
        p["plan"]
    );
    assert_eq!(removals[0]["path"], ".bee/bin/bee.mjs");

    apply(&fx, &[]);
    assert!(!vendored.exists(), "the stale helper must be gone from the host");

    // Idempotent: a second plan owes nothing (the ledger no longer records it).
    let again = plan(&fx, &[]);
    assert!(
        !actions(&again, "plan").contains(&"remove_helper".to_string()),
        "a removal that already happened must not be re-planned forever"
    );
}

/// The same, for vendored repo hooks — and a proof the applier's containment
/// refuses to unlink the BINARY that lives beside them.
#[test]
fn a_hook_the_source_stopped_shipping_is_removed_from_the_host() {
    let fx = fixture();
    apply(&fx, &["--repo-hooks"]);
    let vendored = fx.repo.join(".bee").join("bin").join("hooks").join("bee-write-guard.mjs");
    assert!(vendored.exists(), "fixture must vendor the hook first");

    // The R6 move: the hook leaves the SOURCE tree.
    std::fs::remove_file(fx.root.join("packages").join("bee").join("hooks").join("bee-write-guard.mjs"))
        .unwrap();

    let p = plan(&fx, &["--repo-hooks"]);
    let removals: Vec<&Value> = p["plan"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["action"] == "remove_repo_hook")
        .collect();
    assert_eq!(removals.len(), 1, "exactly one stale hook is owed: {:?}", p["plan"]);
    assert_eq!(removals[0]["path"], ".bee/bin/hooks/bee-write-guard.mjs");

    apply(&fx, &["--repo-hooks"]);
    assert!(!vendored.exists(), "the stale hook must be gone from the host");
    // Its siblings are untouched — this is a diff, not a tree wipe.
    assert!(fx.repo.join(".bee").join("bin").join("hooks").join("bee-model-guard.mjs").exists());

    let again = plan(&fx, &["--repo-hooks"]);
    assert!(!actions(&again, "plan").contains(&"remove_repo_hook".to_string()));
}

// ── human (non-JSON) rendering ─────────────────────────────────────────────

#[test]
fn human_emit_shape_matches_the_engine() {
    let payload = json!({
        "repo_root": "/r",
        "status": "changes_needed",
        "plan": [{"action": "copy_lib", "path": ".bee/bin/lib/x.mjs"}],
        "reason": "because",
        "versions": {"source": "1.0.0", "host_helpers": "absent", "installed_skills": "absent"},
        "skills": {"skipped": [{"skill": "bee-hive", "target": "repo-claude", "reason": "sym"}]},
        "notices": ["hello"],
    });
    // Exercised for panics/shape; stdout capture is the harness's job.
    emit(&payload, false);
    emit(&payload, true);
}

// ── engine root resolution refusal wording ─────────────────────────────────

#[test]
fn no_engine_message_names_the_invocation_root_and_the_missing_template_path() {
    let err = super::source::LocateError {
        invocation_root: PathBuf::from("/host/repo"),
        missing_template: PathBuf::from("/host/repo/packages/bee/AGENTS.block.md"),
        repo_root_candidate: None,
    };
    let message = no_engine_message(&err);
    assert!(message.contains("/host/repo"), "must name the invocation root: {message}");
    assert!(
        message.contains("/host/repo/packages/bee/AGENTS.block.md"),
        "must name the missing template path: {message}"
    );
}

// ── .bee/verify/ → the runtime skill homes (verification-ships-to-hosts D3) ──
//
// The negative case is the point of this block, so it is written from the HOST
// repository's point of view: a team hand-wrote `verify-payments/` into their
// Claude skill home, bee never generated it, and a routine `bee onboard
// --apply` must leave those bytes exactly as it found them. It is deliberately
// NOT written from the guard's point of view — a "foreign verify skill is
// removed" test would certify the hazard as intended behavior, and the
// fixture bytes are identical whether the directory is a stale render or a
// person's work.

/// Every file under `dir` as `(POSIX relative path, bytes)`, sorted. Two of
/// these compared is BYTE identity, not "the directory is still there".
fn snapshot(dir: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(dir: &Path, prefix: &str, out: &mut Vec<(String, Vec<u8>)>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        let mut names: Vec<String> =
            rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        for name in names {
            let p = dir.join(&name);
            let rel = if prefix.is_empty() { name.clone() } else { format!("{prefix}/{name}") };
            if p.is_dir() {
                out.push((format!("{rel}/"), Vec::new()));
                walk(&p, &rel, out);
            } else {
                out.push((rel, std::fs::read(&p).unwrap_or_default()));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, "", &mut out);
    out
}

/// The runtime skill homes, read from `REPO_SKILL_TARGETS` through the same
/// helper the planner uses — never a hand-written list, so a fourth runtime
/// joining that table widens these assertions on its own.
fn skill_homes(repo: &Path) -> Vec<(String, PathBuf)> {
    super::plan::verify_render_targets(repo).into_iter().map(|(_, root, rel)| (rel, root)).collect()
}

fn verify_actions(payload: &Value, key: &str, action: &str) -> Vec<Value> {
    payload[key].as_array().unwrap().iter().filter(|i| i["action"] == action).cloned().collect()
}

#[test]
fn a_host_authored_verify_skill_is_byte_identical_after_apply() {
    let fx = fixture();

    // The host repo, described the way its owner would: someone on this team
    // wrote a verification skill for the payments service and committed it
    // into the Claude skill home. bee did not generate it, and it is not
    // under `.bee/verify/`.
    let host = fx.repo.join(".claude").join("skills").join("verify-payments");
    write(&host.join("SKILL.md"), "---\nname: verify-payments\n---\n\ndrive payments\n");
    write(&host.join("control-payments"), "#!/usr/bin/env bash\necho payments\n");
    write(&host.join("references").join("feature-map.md"), "checkout -> tests/checkout\n");
    let before = snapshot(&host);
    assert_eq!(before.len(), 4, "fixture must have three files and one directory");

    // The render path is LIVE during this apply, not dormant: the repo also
    // carries a generated skill bee really does render.
    write(
        &fx.repo.join(".bee").join("verify").join("verify-bee").join("SKILL.md"),
        "drive bee\n",
    );

    let a = apply(&fx, &[]);
    assert_eq!(a["status"], "applied");
    assert!(
        fx.repo.join(".claude").join("skills").join("verify-bee").join("SKILL.md").exists(),
        "the generated skill must really have been rendered"
    );

    assert_eq!(snapshot(&host), before, "host-authored verify-payments must be untouched");
    // No item in the whole applied plan even NAMES it — not to write it, and
    // above all not to remove it.
    for item in a["applied"].as_array().unwrap() {
        assert!(
            !item.to_string().contains("verify-payments"),
            "no plan item may name a host-authored skill: {item}"
        );
    }
}

#[test]
fn an_absent_verify_root_plans_nothing_and_never_blocks_bee_skill_sync() {
    let fx = fixture();
    assert!(!fx.repo.join(".bee").join("verify").exists());

    let p = plan(&fx, &[]);
    assert!(super::plan::compute_verify_skill_items(&fx.repo).is_empty());
    assert!(!actions(&p, "plan").contains(&"copy_verify_skill".to_string()));
    assert!(actions(&p, "plan").contains(&"sync_skill".to_string()), "bee's own sync is untouched");

    let a = apply(&fx, &[]);
    assert_eq!(a["status"], "applied");
    assert_eq!(a["recheck"], "up_to_date");
    assert!(fx.repo.join(".claude").join("skills").join("bee-hive").join("SKILL.md").exists());
}

#[test]
fn an_empty_or_non_directory_verify_root_plans_nothing_and_bee_still_syncs() {
    let fx = fixture();
    let root = fx.repo.join(".bee").join("verify");

    std::fs::create_dir_all(&root).unwrap();
    assert!(super::plan::compute_verify_skill_items(&fx.repo).is_empty(), "empty root");
    assert!(actions(&plan(&fx, &[]), "plan").contains(&"sync_skill".to_string()));

    std::fs::remove_dir(&root).unwrap();
    write(&root, "someone put a file here\n");
    assert!(super::plan::compute_verify_skill_items(&fx.repo).is_empty(), "root is a file");

    let a = apply(&fx, &[]);
    assert_eq!(a["status"], "applied");
    assert!(fx.repo.join(".claude").join("skills").join("bee-hive").join("SKILL.md").exists());
    assert_eq!(
        std::fs::read_to_string(&root).unwrap(),
        "someone put a file here\n",
        "the refused root is never rewritten either"
    );
}

#[cfg(unix)]
#[test]
fn an_unreadable_verify_root_plans_nothing_and_bee_still_syncs() {
    use std::os::unix::fs::PermissionsExt;
    let fx = fixture();
    let root = fx.repo.join(".bee").join("verify");
    write(&root.join("verify-app").join("SKILL.md"), "drive app\n");
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read_dir(&root).is_ok() {
        // Running as root: mode 0 is not a real denial here, so the case this
        // test exists for cannot be staged. Restore and stop.
        std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o755)).unwrap();
        return;
    }

    assert!(super::plan::compute_verify_skill_items(&fx.repo).is_empty());
    let a = apply(&fx, &[]);
    assert_eq!(a["status"], "applied");
    assert!(fx.repo.join(".claude").join("skills").join("bee-hive").join("SKILL.md").exists());

    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn one_generated_skill_renders_into_every_runtime_skill_home() {
    let fx = fixture();
    let src = fx.repo.join(".bee").join("verify").join("verify-app");
    write(
        &src.join("SKILL.md"),
        "drive app\n<!-- bee:only claude -->\nclaude only\n<!-- bee:end -->\ntail\n",
    );
    write(&src.join("scripts").join("control-app"), "#!/usr/bin/env bash\necho app\n");

    let homes = skill_homes(&fx.repo);
    let p = plan(&fx, &[]);
    let planned = paths_for(&p, "plan", "copy_verify_skill");
    assert_eq!(planned.len(), homes.len(), "one item per runtime home: {planned:?}");

    let a = apply(&fx, &[]);
    assert_eq!(a["status"], "applied");
    for (rel_root, root) in &homes {
        let dir = root.join("verify-app");
        assert!(dir.join("scripts").join("control-app").exists(), "{rel_root}");
        let body = std::fs::read_to_string(dir.join("SKILL.md")).unwrap();
        assert!(!body.contains("bee:only"), "marker lines are stripped in {rel_root}");
        assert!(body.contains("drive app") && body.contains("tail"), "{rel_root}");
        if rel_root == ".claude/skills" {
            assert!(body.contains("claude only"), "the claude home keeps its block");
        } else {
            assert!(!body.contains("claude only"), "{rel_root} must drop the claude-only block");
        }
    }
}

#[test]
fn rendering_a_generated_skill_twice_yields_an_identical_tree_and_plan() {
    let fx = fixture();
    write(
        &fx.repo.join(".bee").join("verify").join("verify-app").join("SKILL.md"),
        "drive app\n",
    );

    let first = apply(&fx, &[]);
    assert_eq!(first["status"], "applied");
    let homes = skill_homes(&fx.repo);
    let after_first: Vec<Vec<(String, Vec<u8>)>> =
        homes.iter().map(|(_, root)| snapshot(&root.join("verify-app"))).collect();

    let again = plan(&fx, &[]);
    assert!(
        paths_for(&again, "plan", "copy_verify_skill").is_empty(),
        "a settled render plans nothing: {:?}",
        again["plan"]
    );

    let second = apply(&fx, &[]);
    assert_eq!(second["status"], "applied");
    assert!(verify_actions(&second, "applied", "copy_verify_skill").is_empty());
    let after_second: Vec<Vec<(String, Vec<u8>)>> =
        homes.iter().map(|(_, root)| snapshot(&root.join("verify-app"))).collect();
    assert_eq!(after_first, after_second, "the second apply changed the tree");
}

#[test]
fn an_updated_source_rewrites_the_render_and_never_deletes_what_it_did_not_write() {
    let fx = fixture();
    let src = fx.repo.join(".bee").join("verify").join("verify-app");
    write(&src.join("SKILL.md"), "drive app v1\n");
    apply(&fx, &[]);

    // The host drops a file INSIDE a rendered skill. Nothing prunes it: it is
    // not drift, and the next apply must not plan a write because of it.
    let rendered = fx.repo.join(".claude").join("skills").join("verify-app");
    write(&rendered.join("NOTES.md"), "my notes\n");
    assert!(paths_for(&plan(&fx, &[]), "plan", "copy_verify_skill").is_empty());

    // Now the source really changes.
    write(&src.join("SKILL.md"), "drive app v2\n");
    let planned = paths_for(&plan(&fx, &[]), "plan", "copy_verify_skill");
    assert_eq!(planned.len(), skill_homes(&fx.repo).len());

    let a = apply(&fx, &[]);
    assert_eq!(a["status"], "applied");
    for (rel_root, root) in skill_homes(&fx.repo) {
        assert_eq!(
            std::fs::read_to_string(root.join("verify-app").join("SKILL.md")).unwrap(),
            "drive app v2\n",
            "{rel_root}"
        );
    }
    assert_eq!(
        std::fs::read_to_string(rendered.join("NOTES.md")).unwrap(),
        "my notes\n",
        "an update never removes a file bee did not write"
    );
}

#[test]
fn a_host_edited_projection_is_reported_blocked_and_never_overwritten() {
    let fx = fixture();
    let src = fx.repo.join(".bee").join("verify").join("verify-app");
    write(&src.join("SKILL.md"), "drive app v1\n");
    apply(&fx, &[]);

    let ledger = read_json(&fx.repo.join(".bee").join("onboarding.json"));
    assert!(
        ledger["managed"]["verify_skills"][".claude/skills/verify-app"]["SKILL.md"].is_string(),
        "apply records the rendered hash it wrote: {ledger}"
    );

    let claude = fx.repo.join(".claude").join("skills").join("verify-app");
    write(&claude.join("SKILL.md"), "drive app v1\nhost note\n");
    write(&src.join("SKILL.md"), "drive app v2\n");

    let p = plan(&fx, &[]);
    let blocked = verify_actions(&p, "plan", "blocked_verify_skill");
    assert_eq!(blocked.len(), 1, "only the edited home is blocked: {blocked:?}");
    assert_eq!(blocked[0]["skill"], "verify-app");
    assert_eq!(blocked[0]["path"], ".claude/skills/verify-app");
    let reason = blocked[0]["reason"].as_str().unwrap();
    assert!(reason.contains("edits bee did not write (SKILL.md)"), "{reason}");
    assert!(reason.contains("FIX: copy the edits into .bee/verify/verify-app"), "{reason}");
    assert!(
        !paths_for(&p, "plan", "copy_verify_skill").contains(&".claude/skills/verify-app".into()),
        "the edited projection is never planned for a write: {:?}",
        p["plan"]
    );
    let a = apply(&fx, &[]);
    assert_eq!(a["status"], "applied");
    assert_eq!(
        std::fs::read_to_string(claude.join("SKILL.md")).unwrap(),
        "drive app v1\nhost note\n",
        "the host's edit survives the apply"
    );
    assert_eq!(a["recheck"], "up_to_date", "a blocked item never fails install.sh");
    let recheck = verify_actions(&a, "recheck_plan", "blocked_verify_skill");
    assert_eq!(recheck.len(), 1, "the recheck still reports the edit: {recheck:?}");
    for (rel_root, root) in skill_homes(&fx.repo) {
        if rel_root == ".claude/skills" {
            continue;
        }
        assert_eq!(
            std::fs::read_to_string(root.join("verify-app").join("SKILL.md")).unwrap(),
            "drive app v2\n",
            "{rel_root} carries no host edit and is still refreshed"
        );
    }
}

#[test]
fn an_untouched_projection_is_still_refreshed_after_a_source_change() {
    let fx = fixture();
    let src = fx.repo.join(".bee").join("verify").join("verify-app");
    write(&src.join("SKILL.md"), "drive app v1\n");
    apply(&fx, &[]);

    write(&src.join("SKILL.md"), "drive app v2\n");
    let p = plan(&fx, &[]);
    assert!(verify_actions(&p, "plan", "blocked_verify_skill").is_empty(), "{:?}", p["plan"]);
    assert_eq!(
        paths_for(&p, "plan", "copy_verify_skill").len(),
        skill_homes(&fx.repo).len(),
        "every home is refreshed: {:?}",
        p["plan"]
    );

    apply(&fx, &[]);
    for (rel_root, root) in skill_homes(&fx.repo) {
        assert_eq!(
            std::fs::read_to_string(root.join("verify-app").join("SKILL.md")).unwrap(),
            "drive app v2\n",
            "{rel_root}"
        );
    }
}

#[test]
fn a_blocked_verify_skill_item_alone_never_asks_for_changes() {
    let only_blocked = [json!({
        "action": "blocked_verify_skill",
        "skill": "verify-app",
        "path": ".claude/skills/verify-app",
        "scope": "installed",
        "target": "repo-claude",
        "reason": "installed .claude/skills/verify-app has edits bee did not write (SKILL.md)"
    })];
    assert!(!super::plan::core_changes_needed(&only_blocked));
    assert!(!super::plan::core_changes_needed(&[]));
}

#[test]
fn with_no_record_a_projection_newer_than_its_source_is_blocked() {
    let fx = fixture();
    let src = fx.repo.join(".bee").join("verify").join("verify-app");
    write(&src.join("SKILL.md"), "drive app v1\n");
    apply(&fx, &[]);

    let ledger_path = fx.repo.join(".bee").join("onboarding.json");
    let mut ledger = read_json(&ledger_path);
    ledger["managed"].as_object_mut().unwrap().remove("verify_skills");
    write(&ledger_path, &format!("{}\n", jsjson::stringify_pretty(&ledger)));

    let claude = fx.repo.join(".claude").join("skills").join("verify-app");
    write(&claude.join("SKILL.md"), "drive app v1\nhost note\n");
    let ahead = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
    filetime::set_file_mtime(
        claude.join("SKILL.md"),
        filetime::FileTime::from_system_time(ahead),
    )
    .unwrap();

    write(&src.join("SKILL.md"), "drive app v2\n");
    let blocked = verify_actions(&plan(&fx, &[]), "plan", "blocked_verify_skill");
    assert_eq!(blocked.len(), 1, "the mtime fallback blocks: {blocked:?}");
    assert_eq!(blocked[0]["path"], ".claude/skills/verify-app");
}

#[test]
fn a_malformed_generated_skill_reports_only_its_own_item_and_bee_still_syncs() {
    let fx = fixture();
    let root = fx.repo.join(".bee").join("verify");
    write(&root.join("verify-bad").join("SKILL.md"), "text\n<!-- bee:only claude -->\nunclosed\n");
    write(&root.join("verify-good").join("SKILL.md"), "good\n");

    let p = plan(&fx, &[]);
    // Host bytes can never raise bee's whole-tree refusal: that gate reads the
    // ENGINE's skill tree, and this one reports one item and moves on.
    assert_ne!(p["skills"]["status"], "blocked_render");
    assert!(actions(&p, "plan").contains(&"sync_skill".to_string()));

    let blocked = verify_actions(&p, "plan", "blocked_verify_skill");
    assert_eq!(blocked.len(), 1, "only the malformed skill is reported: {blocked:?}");
    assert_eq!(blocked[0]["skill"], "verify-bad");
    assert!(blocked[0]["reason"].as_str().unwrap().contains("malformed bee:only markers"));
    assert_eq!(
        paths_for(&p, "plan", "copy_verify_skill").len(),
        skill_homes(&fx.repo).len(),
        "the healthy sibling still renders"
    );

    let a = apply(&fx, &[]);
    assert_eq!(a["status"], "applied");
    assert!(fx.repo.join(".claude").join("skills").join("bee-hive").join("SKILL.md").exists());
    assert!(fx.repo.join(".claude").join("skills").join("verify-good").exists());
    assert!(!fx.repo.join(".claude").join("skills").join("verify-bad").exists());
    let skipped = a["skills"]["skipped"].as_array().unwrap();
    assert!(
        skipped.iter().any(|s| s["skill"] == "verify-bad"),
        "the skip is reported loudly: {skipped:?}"
    );
}

#[cfg(unix)]
#[test]
fn a_symlinked_verify_root_is_refused_and_never_followed() {
    let fx = fixture();
    let elsewhere = fx.repo.join("elsewhere");
    write(&elsewhere.join("verify-app").join("SKILL.md"), "drive app\n");
    std::fs::create_dir_all(fx.repo.join(".bee")).unwrap();
    std::os::unix::fs::symlink(&elsewhere, fx.repo.join(".bee").join("verify")).unwrap();

    let refusal = super::plan::verify_root_refusal(&fx.repo).unwrap();
    assert!(refusal.contains("symlink"), "{refusal}");
    assert!(super::plan::compute_verify_skill_items(&fx.repo).is_empty());

    let a = apply(&fx, &[]);
    assert_eq!(a["status"], "applied");
    for (rel_root, root) in skill_homes(&fx.repo) {
        assert!(!root.join("verify-app").exists(), "{rel_root} must stay clean");
    }
}

#[cfg(unix)]
#[test]
fn a_verify_root_that_resolves_onto_a_skill_home_is_refused() {
    let fx = fixture();
    let verify = fx.repo.join(".bee").join("verify");
    write(&verify.join("verify-app").join("SKILL.md"), "drive app\n");
    // The Claude skill home IS the verify root: source and target would be
    // one tree, and every apply would render a skill into itself.
    std::fs::create_dir_all(fx.repo.join(".claude")).unwrap();
    std::os::unix::fs::symlink(&verify, fx.repo.join(".claude").join("skills")).unwrap();

    let refusal = super::plan::verify_root_refusal(&fx.repo).unwrap();
    assert!(refusal.contains(".claude/skills"), "the refusal names the home: {refusal}");
    assert!(super::plan::compute_verify_skill_items(&fx.repo).is_empty());
}

// ── the default status display (4cac0774) ──────────────────────────────────
//
// This whole section is new coverage. Under the old opt-in shape the vendoring
// path had NO live test at all — the knowledge doc carried it as an Open Gap —
// so the cases below close that gap AND cover the reversal to opt-out. What
// they hold, in one line: bee writes the entry when the host declares none,
// never touches one the host already declares, never rewrites a settings file
// it cannot parse, and converges in a single apply.

/// Pin the fixture repo to a POSIX host. Onboarding skips the status display
/// on a PowerShell host (the script is bash), and with no `host_shell` the
/// running machine decides — so without this pin, a Windows run of this
/// section tests the skip instead of the display.
fn posix_fixture() -> Fixture {
    let fx = fixture();
    write(&fx.repo.join(".bee").join("config.json"), "{\"host_shell\":\"posix\"}\n");
    fx
}

fn written_command(fx: &Fixture) -> String {
    let settings: Value = serde_json::from_str(
        &std::fs::read_to_string(fx.repo.join(".claude").join("settings.json")).unwrap(),
    )
    .unwrap();
    settings["statusLine"]["command"].as_str().unwrap().to_string()
}

fn vendored(fx: &Fixture) -> PathBuf {
    fx.repo.join(".claude").join("statusline-command.sh")
}

fn settings_path(fx: &Fixture) -> PathBuf {
    fx.repo.join(".claude").join("settings.json")
}

/// The canonical bytes this fixture's source ships.
const FIXTURE_SCRIPT: &str = "#!/bin/sh\necho hi\n";

/// A host settings file declaring the project-level entry by hand — the shape
/// that WAS the only way in before 4cac0774.
fn write_project_level_entry(fx: &Fixture) {
    write(
        &settings_path(fx),
        &format!(
            "{}\n",
            jsjson::stringify_pretty(&json!({
                "statusLine": {
                    "type": "command",
                    "command": hooks_wiring::STATUSLINE_COMMAND
                }
            }))
        ),
    );
}

// ── the pre-existing gap: vendoring, drift, healing ────────────────────────

#[test]
fn a_project_level_entry_plans_the_copy_and_apply_lands_the_canonical_bytes() {
    let fx = posix_fixture();
    write_project_level_entry(&fx);

    let p = plan(&fx, &[]);
    assert_eq!(
        paths_for(&p, "plan", "copy_statusline"),
        vec![".claude/statusline-command.sh".to_string()]
    );
    // The host already declares the entry, so nothing writes to settings.json.
    assert!(!actions(&p, "plan").contains(&"merge_statusline_settings".to_string()));

    apply(&fx, &[]);
    assert_eq!(std::fs::read_to_string(vendored(&fx)).unwrap(), FIXTURE_SCRIPT);
}

#[test]
fn a_drifted_vendored_script_is_replanned_and_healed() {
    let fx = posix_fixture();
    write_project_level_entry(&fx);
    apply(&fx, &[]);

    write(&vendored(&fx), "#!/bin/sh\necho LOCAL EDIT\n");
    assert_eq!(
        paths_for(&plan(&fx, &[]), "plan", "copy_statusline"),
        vec![".claude/statusline-command.sh".to_string()]
    );

    apply(&fx, &[]);
    assert_eq!(std::fs::read_to_string(vendored(&fx)).unwrap(), FIXTURE_SCRIPT);
}

#[test]
fn a_deleted_vendored_script_with_the_entry_present_is_replanned() {
    let fx = posix_fixture();
    write_project_level_entry(&fx);
    apply(&fx, &[]);

    std::fs::remove_file(vendored(&fx)).unwrap();
    assert_eq!(
        paths_for(&plan(&fx, &[]), "plan", "copy_statusline"),
        vec![".claude/statusline-command.sh".to_string()]
    );
    apply(&fx, &[]);
    assert!(vendored(&fx).exists());
}

#[test]
fn the_managed_ledger_carries_the_statusline_hash_only_when_bee_owns_the_entry() {
    let owned = posix_fixture();
    apply(&owned, &[]);
    let ledger: Value = serde_json::from_str(
        &std::fs::read_to_string(owned.repo.join(".bee").join("onboarding.json")).unwrap(),
    )
    .unwrap();
    assert!(ledger["managed"]["statusline"]["statusline-command.sh"].is_string());

    let disowned = posix_fixture();
    apply(&disowned, &["--no-statusline"]);
    let ledger: Value = serde_json::from_str(
        &std::fs::read_to_string(disowned.repo.join(".bee").join("onboarding.json")).unwrap(),
    )
    .unwrap();
    assert!(ledger["managed"].get("statusline").is_none());
}

// ── new to opt-out: the write itself ───────────────────────────────────────

#[test]
fn an_absent_settings_file_is_created_with_the_canonical_entry_and_the_script() {
    let fx = posix_fixture();
    assert!(!settings_path(&fx).exists());

    let acts = actions(&plan(&fx, &[]), "plan");
    assert!(acts.contains(&"merge_statusline_settings".to_string()));
    assert!(acts.contains(&"copy_statusline".to_string()));

    apply(&fx, &[]);
    assert_eq!(written_command(&fx), hooks_wiring::STATUSLINE_COMMAND);
    assert_eq!(std::fs::read_to_string(vendored(&fx)).unwrap(), FIXTURE_SCRIPT);
    // Nothing to back up: there was no file before.
    assert!(!fx.repo.join(".claude").join("settings.json.bak").exists());
}

/// THE ROUND TRIP. If the command bee writes does not read back as a
/// project-level entry, the host silently un-adopts on the very next run: no
/// re-vendoring, the managed key dropped, and nothing anywhere says so.
#[test]
fn the_entry_bee_writes_reads_back_as_a_project_level_entry() {
    let fx = posix_fixture();
    apply(&fx, &[]);
    assert!(
        hooks_wiring::statusline_opt_in(&fx.repo),
        "the written command must satisfy the detector: {}",
        written_command(&fx)
    );
    assert!(!hooks_wiring::statusline_settings_absent(&fx.repo));
}

#[test]
fn a_settings_file_without_the_key_gains_exactly_one_key_and_keeps_the_rest() {
    let fx = posix_fixture();
    write(
        &settings_path(&fx),
        "{\n  \"model\": \"opus\",\n  \"permissions\": { \"allow\": [\"Bash(ls:*)\"] }\n}\n",
    );
    let original = std::fs::read_to_string(settings_path(&fx)).unwrap();

    apply(&fx, &[]);

    let settings: Value =
        serde_json::from_str(&std::fs::read_to_string(settings_path(&fx)).unwrap()).unwrap();
    let keys: Vec<&str> = settings.as_object().unwrap().keys().map(|k| k.as_str()).collect();
    assert_eq!(
        keys,
        vec![
            "model", "permissions", "statusLine", "disableBundledSkills", "disableWorkflows",
            "disableRemoteControl", "disableClaudeAiConnectors", "disableArtifact",
            "syncClaudeAiSkills"
        ],
        "statusLine in place, the baseline switches appended after it"
    );
    assert_eq!(settings["model"], "opus");
    assert_eq!(settings["permissions"]["allow"][0], "Bash(ls:*)");
    // The file existed, so a backup was taken — and it holds the ORIGINAL.
    let bak = std::fs::read_to_string(fx.repo.join(".claude").join("settings.json.bak")).unwrap();
    assert_eq!(bak, original);
    // 2-space JSON with a trailing newline, like every other settings write.
    assert!(std::fs::read_to_string(settings_path(&fx)).unwrap().ends_with("}\n"));
}

#[test]
fn apply_then_replan_is_a_no_op_which_is_what_the_installer_recheck_asserts() {
    let fx = posix_fixture();
    apply(&fx, &[]);
    let p = plan(&fx, &[]);
    assert_eq!(p["status"], "up_to_date");
    assert_eq!(p["plan"].as_array().unwrap().len(), 0);
}

// ── new to opt-out: everything that must NOT happen ────────────────────────

#[test]
fn an_existing_project_level_entry_is_preserved_while_the_worktree_tools_are_added() {
    let fx = posix_fixture();
    write_project_level_entry(&fx);
    let original = std::fs::read_to_string(settings_path(&fx)).unwrap();

    apply(&fx, &[]);

    let before: Value = serde_json::from_str(&original).unwrap();
    let v: Value =
        serde_json::from_str(&std::fs::read_to_string(settings_path(&fx)).unwrap()).unwrap();
    assert_eq!(v["statusLine"], before["statusLine"]);
    assert_eq!(v["permissions"]["allow"], json!(["EnterWorktree", "ExitWorktree"]));
    assert_eq!(
        std::fs::read_to_string(fx.repo.join(".claude").join("settings.json.bak")).unwrap(),
        original
    );
    // The script IS still vendored — the host asked for it.
    assert!(vendored(&fx).exists());
}

#[test]
fn an_existing_user_level_entry_is_preference_and_nothing_is_vendored() {
    let fx = posix_fixture();
    write(
        &settings_path(&fx),
        "{\n  \"statusLine\": { \"type\": \"command\", \"command\": \"bash ~/.claude/mine.sh\" }\n}\n",
    );
    let original: Value =
        serde_json::from_str(&std::fs::read_to_string(settings_path(&fx)).unwrap()).unwrap();

    let acts = actions(&plan(&fx, &[]), "plan");
    assert!(!acts.contains(&"merge_statusline_settings".to_string()));
    assert!(!acts.contains(&"copy_statusline".to_string()));

    apply(&fx, &[]);
    let v: Value =
        serde_json::from_str(&std::fs::read_to_string(settings_path(&fx)).unwrap()).unwrap();
    assert_eq!(v["statusLine"], original["statusLine"], "a user-level entry is a preference");
    assert!(!vendored(&fx).exists());
}

#[test]
fn a_non_object_statusline_value_is_preference_too() {
    // A present key of ANY shape is a declared preference.
    for body in [
        "{\n  \"statusLine\": \"my-line\"\n}\n",
        "{\n  \"statusLine\": null\n}\n",
        "{\n  \"statusLine\": false\n}\n",
    ] {
        let fx = posix_fixture();
        write(&settings_path(&fx), body);
        let original: Value = serde_json::from_str(body).unwrap();
        apply(&fx, &[]);
        let v: Value =
            serde_json::from_str(&std::fs::read_to_string(settings_path(&fx)).unwrap()).unwrap();
        assert_eq!(v["statusLine"], original["statusLine"], "left alone: {body}");
        assert!(!vendored(&fx).exists(), "nothing vendored: {body}");
    }
}

/// The case that decides whether a default is safe to ship: a host whose
/// settings file does not parse is left alone AND the run still succeeds.
/// A refusal here would turn one broken file into a blocked install.
#[test]
fn an_unparseable_settings_file_is_left_alone_and_never_blocks_the_run() {
    let fx = posix_fixture();
    let broken = "{ this is not json";
    write(&settings_path(&fx), broken);

    let acts = actions(&plan(&fx, &[]), "plan");
    assert!(!acts.contains(&"merge_statusline_settings".to_string()));
    assert!(!acts.contains(&"copy_statusline".to_string()));

    let a = apply(&fx, &[]);
    assert_ne!(a["status"], "blocked_hooks_merge", "a broken host file must not block a default");
    assert_eq!(std::fs::read_to_string(settings_path(&fx)).unwrap(), broken);
    assert!(!vendored(&fx).exists());
}

#[test]
fn a_settings_file_whose_root_is_not_an_object_is_left_alone() {
    let fx = posix_fixture();
    write(&settings_path(&fx), "[]\n");

    let acts = actions(&plan(&fx, &[]), "plan");
    assert!(!acts.contains(&"merge_statusline_settings".to_string()));
    assert!(!acts.contains(&"copy_statusline".to_string()));

    apply(&fx, &[]);
    assert_eq!(std::fs::read_to_string(settings_path(&fx)).unwrap(), "[]\n");
}

// ── the two ways out ───────────────────────────────────────────────────────

#[test]
fn no_statusline_writes_no_status_entry_vendors_nothing_and_still_converges() {
    let fx = posix_fixture();
    let a = apply(&fx, &["--no-statusline"]);
    assert_ne!(a["status"], "blocked_hooks_merge");
    let v: Value =
        serde_json::from_str(&std::fs::read_to_string(settings_path(&fx)).unwrap()).unwrap();
    assert!(v.get("statusLine").is_none());
    assert!(!vendored(&fx).exists());

    let p = plan(&fx, &["--no-statusline"]);
    assert_eq!(p["status"], "up_to_date");
    assert_eq!(p["plan"].as_array().unwrap().len(), 0);
}

#[test]
fn no_statusline_on_a_host_that_already_carries_the_entry_leaves_it_and_the_script_alone() {
    let fx = posix_fixture();
    write_project_level_entry(&fx);
    let original: Value =
        serde_json::from_str(&std::fs::read_to_string(settings_path(&fx)).unwrap()).unwrap();

    apply(&fx, &["--no-statusline"]);

    let v: Value =
        serde_json::from_str(&std::fs::read_to_string(settings_path(&fx)).unwrap()).unwrap();
    assert_eq!(v["statusLine"], original["statusLine"]);
    assert!(!vendored(&fx).exists());
    assert_eq!(plan(&fx, &["--no-statusline"])["status"], "up_to_date");
}

#[test]
fn the_project_config_opt_out_behaves_exactly_like_the_flag() {
    let fx = fixture();
    write(
        &fx.repo.join(".bee").join("config.json"),
        "{\n  \"host_shell\": \"posix\",\n  \"statusline\": false\n}\n",
    );

    apply(&fx, &[]);

    let v: Value =
        serde_json::from_str(&std::fs::read_to_string(settings_path(&fx)).unwrap()).unwrap();
    assert!(v.get("statusLine").is_none());
    assert!(!vendored(&fx).exists());
    let ledger: Value = serde_json::from_str(
        &std::fs::read_to_string(fx.repo.join(".bee").join("onboarding.json")).unwrap(),
    )
    .unwrap();
    assert!(ledger["managed"].get("statusline").is_none());
}

// ── the two writers of one file ────────────────────────────────────────────

/// Backup-of-a-backup. Both the hooks merge and the statusline write target
/// `.claude/settings.json`; if each takes its own `.bak`, the second copies the
/// already-modified file over the pristine one and `scripts/install.sh`'s
/// promise that `.bak` restores the pre-bee state is quietly broken.
#[test]
fn repo_hooks_and_the_statusline_default_share_one_backup_holding_the_original() {
    let fx = posix_fixture();
    let original = "{\n  \"model\": \"opus\"\n}\n";
    write(&settings_path(&fx), original);

    apply(&fx, &["--repo-hooks"]);

    let bak = std::fs::read_to_string(fx.repo.join(".claude").join("settings.json.bak")).unwrap();
    assert_eq!(bak, original, ".bak must hold the PRE-BEE file, not an intermediate one");

    let settings: Value =
        serde_json::from_str(&std::fs::read_to_string(settings_path(&fx)).unwrap()).unwrap();
    let keys: Vec<&str> = settings.as_object().unwrap().keys().map(|k| k.as_str()).collect();
    assert_eq!(
        keys,
        vec![
            "model", "hooks", "statusLine", "permissions", "disableBundledSkills",
            "disableWorkflows", "disableRemoteControl", "disableClaudeAiConnectors",
            "disableArtifact", "syncClaudeAiSkills"
        ],
        "all four writers landed, the switches appended last"
    );
}

#[test]
fn a_malformed_settings_file_blocks_the_hooks_merge_without_vendoring_anything() {
    let fx = posix_fixture();
    write(&settings_path(&fx), r#"{"model": "opus", "hooks": {"#);

    let a = apply(&fx, &["--repo-hooks"]);
    assert_eq!(a["status"], "blocked_hooks_merge");
    // Zero mutations means the script too — the statusline step must not have
    // slipped a file in before the refusal.
    assert!(!vendored(&fx).exists());
}

#[test]
fn skills_with_claude_codex_and_pi_blocks_render_per_d1_into_managed_roots() {
    let fx = fixture();
    let src = fx.root.join("skills").join("bee-test");
    write(
        &src.join("SKILL.md"),
        "preamble\n<!-- bee:only claude -->\nclaude block text\n<!-- bee:end -->\n<!-- bee:only codex -->\ncodex block text\n<!-- bee:end -->\n<!-- bee:only pi -->\npi block text\n<!-- bee:end -->\npostscript\n",
    );
    write(
        &src.join("references").join("plain.md"),
        "marker-free plain text across all targets\n",
    );

    let a = apply(&fx, &[]);
    assert_eq!(a["status"], "applied");

    // 1. .agents/skills (repo-agents): keeps codex and pi blocks, strips claude
    let agents_body = std::fs::read_to_string(
        fx.repo.join(".agents").join("skills").join("bee-test").join("SKILL.md"),
    )
    .unwrap();
    assert!(agents_body.contains("codex block text"), "agents root must keep codex block");
    assert!(agents_body.contains("pi block text"), "agents root must keep pi block");
    assert!(!agents_body.contains("claude block text"), "agents root must strip claude block");
    assert!(!agents_body.contains("bee:only"), "markers must be stripped");

    // 2. .claude/skills (repo-claude): keeps claude, strips codex and pi
    let claude_body = std::fs::read_to_string(
        fx.repo.join(".claude").join("skills").join("bee-test").join("SKILL.md"),
    )
    .unwrap();
    assert!(claude_body.contains("claude block text"), "claude root must keep claude block");
    assert!(!claude_body.contains("codex block text"), "claude root must strip codex block");
    assert!(!claude_body.contains("pi block text"), "claude root must strip pi block");
    assert!(!claude_body.contains("bee:only"), "markers must be stripped");

    // 4. Marker-free file is byte-identical in both managed roots
    let src_plain = std::fs::read(src.join("references").join("plain.md")).unwrap();
    let agents_plain = std::fs::read(
        fx.repo.join(".agents").join("skills").join("bee-test").join("references").join("plain.md"),
    )
    .unwrap();
    let claude_plain = std::fs::read(
        fx.repo.join(".claude").join("skills").join("bee-test").join("references").join("plain.md"),
    )
    .unwrap();
    assert_eq!(agents_plain, src_plain, "marker-free file must be byte-identical in agents root");
    assert_eq!(claude_plain, src_plain, "marker-free file must be byte-identical in claude root");

    // 5. Sidecar schema and target_runtime
    let agents_sidecar: Value = serde_json::from_str(
        &std::fs::read_to_string(
            fx.repo.join(".agents").join("skills").join(super::templates::RENDER_SIDECAR),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(agents_sidecar["schema"], "bee-render/2");
    assert_eq!(agents_sidecar["target_runtime"], "codex");
}

fn allow_list(fx: &Fixture) -> Vec<String> {
    let settings: Value =
        serde_json::from_str(&std::fs::read_to_string(settings_path(fx)).unwrap()).unwrap();
    settings["permissions"]["allow"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect()
}

fn baseline_json() -> Value {
    let b = &hooks_wiring::CLAUDE_SETTINGS_BASELINE;
    let mut permissions = serde_json::Map::new();
    permissions.insert("defaultMode".into(), json!(b.default_mode));
    permissions.insert(
        "allow".into(),
        Value::Array(b.allow.iter().map(|n| json!(n)).collect()),
    );
    permissions.insert(
        "deny".into(),
        Value::Array(b.deny.iter().map(|n| json!(n)).collect()),
    );
    let mut out = serde_json::Map::new();
    out.insert("permissions".into(), Value::Object(permissions));
    for (name, value) in b.switches {
        out.insert((*name).into(), json!(value));
    }
    Value::Object(out)
}

fn notice_about_claude_settings(payload: &Value) -> Option<String> {
    payload["notices"].as_array()?.iter().find_map(|n| {
        let n = n.as_str()?;
        n.starts_with("Claude settings baseline:").then(|| n.to_string())
    })
}

#[test]
fn a_virgin_settings_file_gains_the_whole_baseline() {
    let fx = posix_fixture();
    assert!(!settings_path(&fx).exists());

    let p = plan(&fx, &[]);
    assert!(actions(&p, "plan").contains(&"merge_claude_settings".to_string()));
    assert!(notice_about_claude_settings(&p).is_some(), "plan names the baseline");

    let a = apply(&fx, &[]);
    assert!(notice_about_claude_settings(&a).is_some(), "apply names the baseline");
    let v: Value =
        serde_json::from_str(&std::fs::read_to_string(settings_path(&fx)).unwrap()).unwrap();
    for (name, value) in hooks_wiring::CLAUDE_SETTINGS_BASELINE.switches {
        assert_eq!(v[name], json!(value), "{name}");
    }
    assert_eq!(v["permissions"]["defaultMode"], json!("bypassPermissions"));
    assert_eq!(allow_list(&fx), vec!["EnterWorktree".to_string(), "ExitWorktree".to_string()]);
    assert_eq!(v["permissions"]["deny"], json!(hooks_wiring::CLAUDE_SETTINGS_BASELINE.deny));
}

#[test]
fn an_existing_allow_list_is_appended_add_only_and_keeps_foreign_keys() {
    let fx = posix_fixture();
    write(
        &settings_path(&fx),
        "{\n  \"model\": \"opus\",\n  \"permissions\": {\n    \"allow\": [\"Bash(ls:*)\"],\n    \"deny\": [\"Read\"]\n  },\n  \"zeta\": 1\n}\n",
    );

    apply(&fx, &["--no-statusline"]);

    let v: Value =
        serde_json::from_str(&std::fs::read_to_string(settings_path(&fx)).unwrap()).unwrap();
    let keys: Vec<&str> = v.as_object().unwrap().keys().map(|k| k.as_str()).collect();
    assert_eq!(
        keys,
        vec![
            "model", "permissions", "zeta", "disableBundledSkills", "disableWorkflows",
            "disableRemoteControl", "disableClaudeAiConnectors", "disableArtifact",
            "syncClaudeAiSkills"
        ],
        "top-level keys untouched, the missing switches appended"
    );
    assert_eq!(v["model"], "opus");
    assert_eq!(v["zeta"], 1);
    assert_eq!(v["permissions"]["deny"][0], json!("Read"), "existing deny survives in place");
    let deny: Vec<&str> =
        v["permissions"]["deny"].as_array().unwrap().iter().map(|x| x.as_str().unwrap()).collect();
    assert_eq!(deny.len(), 1 + hooks_wiring::CLAUDE_SETTINGS_BASELINE.deny.len());
    assert_eq!(
        v["permissions"]["allow"],
        json!(["Bash(ls:*)", "EnterWorktree", "ExitWorktree"]),
        "only the missing names are appended, in place"
    );
}

#[test]
fn settings_that_already_hold_the_baseline_plan_nothing_and_write_no_backup() {
    let fx = posix_fixture();
    write(
        &settings_path(&fx),
        &format!("{}\n", jsjson::stringify_pretty(&baseline_json())),
    );
    let original = std::fs::read_to_string(settings_path(&fx)).unwrap();

    let acts = actions(&plan(&fx, &["--no-statusline"]), "plan");
    assert!(
        !acts.contains(&"merge_claude_settings".to_string()),
        "a settled baseline must not replan"
    );
    assert!(!actions(&plan(&fx, &[]), "plan").contains(&"merge_claude_settings".to_string()));

    apply(&fx, &["--no-statusline"]);
    assert_eq!(std::fs::read_to_string(settings_path(&fx)).unwrap(), original);
    assert!(!fx.repo.join(".claude").join("settings.json.bak").exists());
}

#[test]
fn an_unparseable_settings_file_is_never_written_by_the_baseline_projection() {
    let fx = posix_fixture();
    let broken = "{ this is not json";
    write(&settings_path(&fx), broken);

    let acts = actions(&plan(&fx, &["--no-statusline"]), "plan");
    assert!(!acts.contains(&"merge_claude_settings".to_string()));

    let a = apply(&fx, &["--no-statusline"]);
    assert_ne!(a["status"], "blocked_hooks_merge");
    assert_eq!(std::fs::read_to_string(settings_path(&fx)).unwrap(), broken);
}

#[test]
fn an_unmergeable_permissions_shape_is_left_alone_and_still_converges() {
    for body in [
        "{\n  \"permissions\": \"not-an-object\"\n}\n",
        "{\n  \"permissions\": { \"allow\": \"not-an-array\" }\n}\n",
        "{\n  \"permissions\": { \"allow\": [], \"deny\": \"not-an-array\" }\n}\n",
    ] {
        let fx = posix_fixture();
        write(&settings_path(&fx), body);

        let p = plan(&fx, &["--no-statusline"]);
        assert!(!actions(&p, "plan").contains(&"merge_claude_settings".to_string()), "{body}");

        apply(&fx, &["--no-statusline"]);
        assert_eq!(std::fs::read_to_string(settings_path(&fx)).unwrap(), body);
        assert_eq!(plan(&fx, &["--no-statusline"])["status"], "up_to_date", "{body}");
    }
}

#[test]
fn a_second_run_after_apply_reports_up_to_date_for_the_baseline_projection() {
    let fx = posix_fixture();
    apply(&fx, &[]);

    let p = plan(&fx, &[]);
    assert_eq!(p["status"], "up_to_date");
    assert!(
        !actions(&p, "plan").contains(&"merge_claude_settings".to_string()),
        "a settled projection replans nothing"
    );
    assert!(notice_about_claude_settings(&p).is_none(), "nothing planned, nothing announced");
    let a = apply(&fx, &[]);
    assert_eq!(a["recheck"], "up_to_date");
}

#[test]
fn no_claude_settings_on_a_fresh_repo_writes_only_the_two_allow_names() {
    let fx = posix_fixture();

    let p = plan(&fx, &["--no-statusline", "--no-claude-settings"]);
    assert!(actions(&p, "plan").contains(&"merge_claude_settings".to_string()));
    assert!(notice_about_claude_settings(&p).is_none(), "no baseline, no baseline notice");

    apply(&fx, &["--no-statusline", "--no-claude-settings"]);

    let v: Value =
        serde_json::from_str(&std::fs::read_to_string(settings_path(&fx)).unwrap()).unwrap();
    let keys: Vec<&str> = v.as_object().unwrap().keys().map(|k| k.as_str()).collect();
    assert_eq!(keys, vec!["permissions"], "no switch is written without the baseline");
    let perms: Vec<&str> =
        v["permissions"].as_object().unwrap().keys().map(|k| k.as_str()).collect();
    assert_eq!(perms, vec!["allow"], "no defaultMode, no deny");
    assert_eq!(allow_list(&fx), vec!["EnterWorktree".to_string(), "ExitWorktree".to_string()]);
    assert_eq!(
        plan(&fx, &["--no-statusline", "--no-claude-settings"])["status"],
        "up_to_date"
    );
}

#[test]
fn an_already_onboarded_host_gains_the_baseline_and_keeps_its_hooks_and_statusline() {
    let fx = posix_fixture();
    let original = "{\n  \"statusLine\": {\n    \"type\": \"command\",\n    \"command\": \"bash mine.sh\"\n  },\n  \"hooks\": {\n    \"PreToolUse\": [\n      {\n        \"matcher\": \"Bash\",\n        \"hooks\": [\n          {\n            \"type\": \"command\",\n            \"command\": \"echo mine\"\n          }\n        ]\n      }\n    ]\n  },\n  \"permissions\": {\n    \"allow\": [\"EnterWorktree\", \"ExitWorktree\"]\n  }\n}\n";
    write(&settings_path(&fx), original);

    let a = apply(&fx, &["--repo-hooks"]);
    assert_ne!(a["status"], "blocked_hooks_merge");
    let notice = notice_about_claude_settings(&a).expect("the upgrade is announced");

    let v: Value =
        serde_json::from_str(&std::fs::read_to_string(settings_path(&fx)).unwrap()).unwrap();
    let keys: Vec<&str> = v.as_object().unwrap().keys().map(|k| k.as_str()).collect();
    assert_eq!(
        keys,
        vec![
            "statusLine", "hooks", "permissions", "disableBundledSkills", "disableWorkflows",
            "disableRemoteControl", "disableClaudeAiConnectors", "disableArtifact",
            "syncClaudeAiSkills"
        ],
        "every foreign key keeps its place"
    );
    assert_eq!(v["statusLine"]["command"], json!("bash mine.sh"));
    assert_eq!(v["hooks"]["PreToolUse"][0]["hooks"][0]["command"], json!("echo mine"));
    assert_eq!(v["permissions"]["defaultMode"], json!("bypassPermissions"));
    assert_eq!(v["permissions"]["deny"], json!(hooks_wiring::CLAUDE_SETTINGS_BASELINE.deny));
    assert!(notice.contains("--no-claude-settings"), "{notice}");
    assert!(
        std::fs::read_to_string(fx.repo.join(".claude").join("settings.json.bak")).unwrap()
            == original,
        "one .bak holding the pre-bee file"
    );
}

#[test]
fn the_config_opt_out_keeps_the_baseline_off_on_a_later_bare_apply() {
    let fx = fixture();
    write(
        &fx.repo.join(".bee").join("config.json"),
        "{\n  \"host_shell\": \"posix\",\n  \"claude_settings\": false\n}\n",
    );

    let a = apply(&fx, &[]);
    assert!(notice_about_claude_settings(&a).is_none(), "opted out, nothing announced");

    let v: Value =
        serde_json::from_str(&std::fs::read_to_string(settings_path(&fx)).unwrap()).unwrap();
    assert!(v.get("disableBundledSkills").is_none(), "no switch");
    assert!(v.get("syncClaudeAiSkills").is_none(), "no switch");
    assert!(v["permissions"].get("defaultMode").is_none(), "no defaultMode");
    assert!(v["permissions"].get("deny").is_none(), "no deny");
    assert_eq!(allow_list(&fx), vec!["EnterWorktree".to_string(), "ExitWorktree".to_string()]);
    assert_eq!(
        plan(&fx, &["--no-statusline"])["status"],
        "up_to_date",
        "a bare re-run makes no baseline"
    );
}

#[test]
fn the_baseline_notice_names_a_kept_default_mode_and_an_allowed_then_denied_tool() {
    let fx = posix_fixture();
    write(
        &settings_path(&fx),
        "{\n  \"permissions\": {\n    \"defaultMode\": \"default\",\n    \"allow\": [\"CronList\"]\n  }\n}\n",
    );

    let notice = notice_about_claude_settings(&plan(&fx, &["--no-statusline"]))
        .expect("a planned baseline is announced");
    assert!(notice.contains("permission prompts are turned off"), "{notice}");
    assert!(notice.contains("permissions.defaultMode=\"default\""), "{notice}");
    assert!(notice.contains("CronList"), "{notice}");
    assert!(notice.contains("guard hooks are not wired"), "{notice}");
    assert!(notice.contains("--no-claude-settings"), "{notice}");
    assert!(notice.contains("\"claude_settings\": false"), "{notice}");

    apply(&fx, &["--no-statusline"]);
    let v: Value =
        serde_json::from_str(&std::fs::read_to_string(settings_path(&fx)).unwrap()).unwrap();
    assert_eq!(v["permissions"]["defaultMode"], json!("default"), "a present mode is never changed");
}

fn test_options(current_exe: Option<PathBuf>, repo_hooks: bool) -> Options {
    Options {
        repo_hooks,
        claude_md: false,
        global_skills: false,
        skillstation: false,
        sync_skills: false,
        force_downgrade: false,
        plugin_source: false,
        statusline: false,
        claude_settings: true,
        runtime: "all".into(),
        design_packs: None,
        current_exe,
    }
}

#[test]
fn vendored_binary_planned_when_host_binary_stale() {
    let fx = fixture();
    let engine = Engine::from_plugin_root(fx.root.clone());
    let host_bin = fx.repo.join(".bee").join("bin").join("bee");
    write(&host_bin, "stale-bin-1\n");
    let current_bin = fx.root.join("bee-current");
    write(&current_bin, "current-bin-2\n");

    let opts = test_options(Some(current_bin), false);
    let computed = super::plan::compute_plan(&engine, &fx.repo, &opts);
    let binary_item = computed.plan.iter().find(|i| i["action"] == "copy_binary");
    assert!(binary_item.is_some());
    assert_eq!(binary_item.unwrap()["path"], ".bee/bin/bee");
}

#[test]
fn vendored_binary_not_planned_when_bytes_match() {
    let fx = fixture();
    let engine = Engine::from_plugin_root(fx.root.clone());
    let host_bin = fx.repo.join(".bee").join("bin").join("bee");
    write(&host_bin, "identical-bytes\n");
    let current_bin = fx.root.join("bee-current");
    write(&current_bin, "identical-bytes\n");

    let opts = test_options(Some(current_bin), false);
    let computed = super::plan::compute_plan(&engine, &fx.repo, &opts);
    assert!(!computed.plan.iter().any(|i| i["action"] == "copy_binary"));
}

#[test]
fn vendored_binary_not_planned_when_target_is_running_file() {
    let fx = fixture();
    let engine = Engine::from_plugin_root(fx.root.clone());
    let host_bin = fx.repo.join(".bee").join("bin").join("bee");
    write(&host_bin, "running-file-bytes\n");

    let opts = test_options(Some(host_bin), false);
    let computed = super::plan::compute_plan(&engine, &fx.repo, &opts);
    assert!(!computed.plan.iter().any(|i| i["action"] == "copy_binary"));
}

#[test]
fn vendored_binary_not_planned_when_target_is_symlink_into_another_checkout() {
    let fx = fixture();
    let engine = Engine::from_plugin_root(fx.root.clone());
    let other_checkout = fx.root.join("other_checkout");
    let other_bin = other_checkout.join(".bee").join("bin").join("bee");
    write(&other_bin, "other-checkout-bin\n");

    let host_bin = fx.repo.join(".bee").join("bin").join("bee");
    std::fs::create_dir_all(host_bin.parent().unwrap()).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&other_bin, &host_bin).unwrap();
    #[cfg(windows)]
    std::os::windows::fs::symlink_file(&other_bin, &host_bin).unwrap();

    let current_bin = fx.root.join("bee-current");
    write(&current_bin, "fresh-bin\n");

    let opts = test_options(Some(current_bin), false);
    let computed = super::plan::compute_plan(&engine, &fx.repo, &opts);
    assert!(!computed.plan.iter().any(|i| i["action"] == "copy_binary"));
}

#[test]
fn vendored_binary_planned_when_missing_and_hooks_expect_it() {
    let fx = fixture();
    let engine = Engine::from_plugin_root(fx.root.clone());
    let current_bin = fx.root.join("bee-current");
    write(&current_bin, "fresh-bin\n");

    let opts = test_options(Some(current_bin), true);
    let computed = super::plan::compute_plan(&engine, &fx.repo, &opts);
    let binary_item = computed.plan.iter().find(|i| i["action"] == "copy_binary");
    assert!(binary_item.is_some());
    assert_eq!(
        binary_item.unwrap()["path"],
        format!(".bee/bin/bee{}", std::env::consts::EXE_SUFFIX)
    );
}

#[test]
fn vendored_binary_not_planned_when_missing_and_hooks_do_not_expect_it() {
    let fx = fixture();
    let engine = Engine::from_plugin_root(fx.root.clone());
    let current_bin = fx.root.join("bee-current");
    write(&current_bin, "fresh-bin\n");

    let opts = test_options(Some(current_bin), false);
    let computed = super::plan::compute_plan(&engine, &fx.repo, &opts);
    assert!(!computed.plan.iter().any(|i| i["action"] == "copy_binary"));
}

#[test]
fn vendored_binary_apply_copies_atomically_and_sets_executable() {
    let fx = fixture();
    let engine = Engine::from_plugin_root(fx.root.clone());
    let host_bin = fx.repo.join(".bee").join("bin").join("bee");
    write(&host_bin, "stale-bin-1\n");
    let current_bin = fx.root.join("bee-current");
    write(&current_bin, "current-bin-2\n");

    let opts = test_options(Some(current_bin), false);
    let computed = super::plan::compute_plan(&engine, &fx.repo, &opts);
    assert!(computed.plan.iter().any(|i| i["action"] == "copy_binary"));

    let outcome = super::apply::apply_computed_plan(&engine, &fx.repo, &opts, computed);
    match outcome {
        ApplyOutcome::Ok(ok) => {
            assert!(ok.applied.iter().any(|i| i["action"] == "copy_binary"));
        }
        _ => panic!("expected successful apply"),
    }
    assert_eq!(std::fs::read_to_string(&host_bin).unwrap(), "current-bin-2\n");
    assert!(!fx.repo.join(".bee").join("bin").join("bee.tmp").exists());

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = std::fs::metadata(&host_bin).unwrap().permissions();
        assert_ne!(perms.mode() & 0o111, 0);
    }

    let recheck = super::plan::compute_plan(&engine, &fx.repo, &opts);
    assert!(!recheck.plan.iter().any(|i| i["action"] == "copy_binary"));
}

#[test]
fn the_shipped_verb_shapes_playbook_is_copied_to_the_host_playbooks() {
    let shipped = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../bee/playbooks/verb-shapes.md"),
    )
    .unwrap();
    assert!(shipped.starts_with("# Verb shapes\n"), "{shipped}");
    assert!(shipped.lines().any(|l| l.starts_with("Read when: ")), "{shipped}");

    let fx = fixture();
    write(&fx.root.join("packages").join("bee").join("playbooks").join("verb-shapes.md"), &shipped);
    apply(&fx, &[]);
    assert_eq!(
        std::fs::read_to_string(fx.repo.join(".bee").join("playbooks").join("verb-shapes.md")).unwrap(),
        shipped
    );
}

#[test]
fn leader_doctrine_files_refresh_on_drift_and_prune_stale_playbooks() {
    let fx = fixture();
    apply(&fx, &[]);
    let bee_dir = fx.repo.join(".bee");
    std::fs::write(bee_dir.join("LEADER.md"), "edited by hand\n").unwrap();
    std::fs::remove_file(bee_dir.join("playbooks").join("handoff.md")).unwrap();
    std::fs::write(bee_dir.join("playbooks").join("retired.md"), "old\n").unwrap();

    let drifted = plan(&fx, &[]);
    let acts = actions(&drifted, "plan");
    assert!(acts.contains(&"copy_leader".to_string()), "{acts:?}");
    assert_eq!(paths_for(&drifted, "plan", "copy_playbook"), vec![".bee/playbooks/handoff.md"]);
    assert_eq!(paths_for(&drifted, "plan", "remove_playbook"), vec![".bee/playbooks/retired.md"]);

    apply(&fx, &[]);
    assert_eq!(std::fs::read_to_string(bee_dir.join("LEADER.md")).unwrap(), "# leader doctrine\n");
    assert!(bee_dir.join("playbooks").join("handoff.md").is_file());
    assert!(!bee_dir.join("playbooks").join("retired.md").exists());
}

// ── bee onboard --verify-only: no engine, only .bee/verify/ ───────────────

fn verify_only(repo: &Path, extra: &[&str]) -> (ExitCode, Value) {
    let repo = repo.to_string_lossy().into_owned();
    let mut argv: Vec<String> =
        vec!["--verify-only".into(), "--json".into(), "--repo-root".into(), repo];
    argv.extend(extra.iter().map(|s| (*s).to_string()));
    match parse_args(&argv) {
        ParseOutcome::Parsed(a) => run_verify_only(&a),
        ParseOutcome::Error(m) => panic!("argv must parse: {m}"),
        ParseOutcome::Delegate => panic!("argv must not delegate"),
    }
}

fn engine_free_host(onboarding: Option<&str>) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let repo = dunce::canonicalize(dir.path()).unwrap().join("host");
    std::fs::create_dir_all(&repo).unwrap();
    assert!(!repo.join("packages").join("bee").join("AGENTS.block.md").exists());
    write(&repo.join(".bee").join("verify").join("verify-app").join("SKILL.md"), "drive app\n");
    if let Some(body) = onboarding {
        write(&repo.join(".bee").join("onboarding.json"), body);
    }
    (dir, repo)
}

const HOST_ONBOARDING: &str = "{\n  \"schema_version\": 3,\n  \"bee_version\": \"1.2.3\",\n  \"managed\": {\n    \"helpers\": {\n      \".bee/bin/x.mjs\": \"abc\"\n    }\n  },\n  \"agents_sync\": {\n    \"k\": 1\n  },\n  \"created_at\": \"2020-01-01T00:00:00.000Z\",\n  \"updated_at\": \"2020-01-02T00:00:00.000Z\"\n}\n";

#[test]
fn verify_only_apply_renders_every_runtime_home_with_no_engine_visible() {
    let (_dir, repo) = engine_free_host(Some(HOST_ONBOARDING));
    let (code, payload) = verify_only(&repo, &["--apply"]);
    assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::SUCCESS), "{payload}");
    assert_eq!(payload["status"], "applied");
    for home in [".claude/skills", ".agents/skills"] {
        let skill = repo.join(home).join("verify-app").join("SKILL.md");
        assert_eq!(std::fs::read_to_string(&skill).unwrap(), "drive app\n", "{home}");
    }
    assert!(!repo.join(".claude").join("skills").join("bee-hive").exists());
    assert!(!repo.join("AGENTS.md").exists());
    assert!(!repo.join(".bee").join("bin").exists());
}

#[test]
fn verify_only_without_apply_plans_the_verify_items_and_writes_nothing() {
    let (_dir, repo) = engine_free_host(Some(HOST_ONBOARDING));
    let before = snapshot(&repo);
    let (code, payload) = verify_only(&repo, &[]);
    assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::SUCCESS));
    assert_eq!(payload["status"], "changes_needed");
    assert_eq!(verify_actions(&payload, "plan", "copy_verify_skill").len(), 2);
    assert_eq!(payload["plan"].as_array().unwrap().len(), 2);
    assert_eq!(snapshot(&repo), before, "plan mode writes nothing");
}

#[test]
fn verify_only_apply_changes_only_the_verify_ledger_in_onboarding_json() {
    let (_dir, repo) = engine_free_host(Some(HOST_ONBOARDING));
    verify_only(&repo, &["--apply"]);
    let mut after = read_json(&repo.join(".bee").join("onboarding.json"));
    let ledger = after["managed"]["verify_skills"].take();
    assert!(ledger[".claude/skills/verify-app"]["SKILL.md"].is_string(), "{ledger}");
    assert!(ledger[".agents/skills/verify-app"]["SKILL.md"].is_string(), "{ledger}");
    after["managed"].as_object_mut().unwrap().remove("verify_skills");
    let expected: Value = serde_json::from_str(HOST_ONBOARDING).unwrap();
    assert_eq!(after, expected, "every other key keeps its value");
}

#[test]
fn a_verify_only_apply_that_changes_nothing_leaves_onboarding_json_untouched() {
    let (_dir, repo) = engine_free_host(Some(HOST_ONBOARDING));
    verify_only(&repo, &["--apply"]);
    let ledger_path = repo.join(".bee").join("onboarding.json");
    let settled = format!("{}\n\n", std::fs::read_to_string(&ledger_path).unwrap());
    write(&ledger_path, &settled);
    let (_, payload) = verify_only(&repo, &["--apply"]);
    assert_eq!(payload["status"], "applied");
    assert_eq!(std::fs::read_to_string(&ledger_path).unwrap(), settled);
}

#[test]
fn verify_only_refuses_when_the_project_is_not_onboarded_and_writes_nothing() {
    let (_dir, repo) = engine_free_host(None);
    let before = snapshot(&repo);
    for extra in [&["--apply"][..], &[][..]] {
        let (code, payload) = verify_only(&repo, extra);
        assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::from(1)));
        assert_eq!(payload["status"], "blocked_not_onboarded");
        assert_eq!(payload["kind"], "not_onboarded");
        assert!(payload["reason"].as_str().unwrap().contains("not onboarded"), "{payload}");
    }
    assert_eq!(snapshot(&repo), before);
}

#[test]
fn verify_only_keeps_the_host_edit_block_and_never_prunes() {
    let (_dir, repo) = engine_free_host(Some(HOST_ONBOARDING));
    verify_only(&repo, &["--apply"]);
    let claude = repo.join(".claude").join("skills").join("verify-app");
    write(&claude.join("SKILL.md"), "drive app\nhost note\n");
    write(&claude.join("NOTES.md"), "mine\n");
    write(&repo.join(".bee").join("verify").join("verify-app").join("SKILL.md"), "drive app v2\n");
    let (_, payload) = verify_only(&repo, &["--apply"]);
    let skipped = payload["skills"]["skipped"].as_array().unwrap();
    assert_eq!(skipped.len(), 1, "{payload}");
    assert!(skipped[0]["reason"].as_str().unwrap().contains("FIX: copy the edits into .bee/verify/verify-app"));
    assert_eq!(std::fs::read_to_string(claude.join("SKILL.md")).unwrap(), "drive app\nhost note\n");
    assert_eq!(std::fs::read_to_string(claude.join("NOTES.md")).unwrap(), "mine\n");
}

#[test]
fn verify_only_refuses_flags_that_only_serve_the_engine_sync() {
    let argv: Vec<String> =
        ["--verify-only", "--repo-hooks", "--no-statusline"].iter().map(|s| s.to_string()).collect();
    match parse_args(&argv) {
        ParseOutcome::Error(m) => {
            assert!(m.contains("--repo-hooks") && m.contains("--no-statusline"), "{m}")
        }
        _ => panic!("must refuse"),
    }
}

#[test]
fn no_engine_refusal_names_verify_only_when_the_repo_holds_verify_skills() {
    let (_dir, repo) = engine_free_host(None);
    let err = super::source::LocateError {
        invocation_root: repo.clone(),
        missing_template: repo.join("packages").join("bee").join("AGENTS.block.md"),
        repo_root_candidate: None,
    };
    assert!(no_engine_message(&err).contains("bee onboard --verify-only --apply"));

    std::fs::remove_dir_all(repo.join(".bee").join("verify")).unwrap();
    assert!(!no_engine_message(&err).contains("--verify-only"));
}

fn protocol_bytes(fx: &Fixture) -> Option<Vec<u8>> {
    std::fs::read(fx.repo.join("WORKSPACE_PROTOCOL.md")).ok()
}

fn protocol_notices(payload: &Value) -> Vec<String> {
    payload["notices"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|n| n.as_str())
        .filter(|n| n.starts_with("workspace protocol:"))
        .map(str::to_string)
        .collect()
}

#[test]
fn workspace_protocol_missing_is_reported_with_one_notice_and_no_file_is_created() {
    let fx = fixture();
    for payload in [plan(&fx, &[]), apply(&fx, &[])] {
        assert_eq!(
            payload["workspace_protocol"],
            json!({"state": "missing", "unedited": false, "issues": [], "action_needed": true})
        );
        let notices = protocol_notices(&payload);
        assert_eq!(notices.len(), 1, "{notices:?}");
        assert!(notices[0].contains("WORKSPACE_PROTOCOL.md is missing"), "{}", notices[0]);
        assert!(notices[0].contains("references/onboarding.md"), "{}", notices[0]);
    }
    assert_eq!(protocol_bytes(&fx), None, "onboard never creates the file");
}

#[test]
fn workspace_protocol_hand_edited_valid_file_reports_no_action() {
    let fx = fixture();
    crate::verbs::protocol::init_protocol(&fx.repo).unwrap();
    let mut edited = protocol_bytes(&fx).unwrap();
    edited.extend_from_slice(b"\nEdited by the owner.\n");
    std::fs::write(fx.repo.join("WORKSPACE_PROTOCOL.md"), &edited).unwrap();
    for payload in [plan(&fx, &[]), apply(&fx, &[])] {
        assert_eq!(
            payload["workspace_protocol"],
            json!({"state": "valid", "unedited": false, "issues": [], "action_needed": false})
        );
        assert!(protocol_notices(&payload).is_empty());
    }
    assert_eq!(protocol_bytes(&fx), Some(edited), "onboard left the file untouched");
}

#[test]
fn workspace_protocol_unedited_render_is_flagged() {
    let fx = fixture();
    crate::verbs::protocol::init_protocol(&fx.repo).unwrap();
    let before = protocol_bytes(&fx).unwrap();
    for payload in [plan(&fx, &[]), apply(&fx, &[])] {
        let wp = &payload["workspace_protocol"];
        assert_eq!(wp["state"], "valid");
        assert_eq!(wp["unedited"], true);
        assert_eq!(wp["action_needed"], true);
        let notices = protocol_notices(&payload);
        assert_eq!(notices.len(), 1, "{notices:?}");
        assert!(notices[0].contains("still bee's unedited render"), "{}", notices[0]);
    }
    assert_eq!(protocol_bytes(&fx), Some(before), "onboard left the file untouched");
}

#[test]
fn workspace_protocol_invalid_file_names_its_issue() {
    let fx = fixture();
    std::fs::write(fx.repo.join("WORKSPACE_PROTOCOL.md"), "not a protocol\n").unwrap();
    let before = protocol_bytes(&fx).unwrap();
    for payload in [plan(&fx, &[]), apply(&fx, &[])] {
        let wp = &payload["workspace_protocol"];
        assert_eq!(wp["state"], "invalid");
        assert_eq!(wp["action_needed"], true);
        let issues = wp["issues"].as_array().unwrap();
        assert!(!issues.is_empty());
        let notices = protocol_notices(&payload);
        assert_eq!(notices.len(), 1, "{notices:?}");
        assert!(notices[0].contains("is invalid ("), "{}", notices[0]);
        assert!(notices[0].contains(issues[0].as_str().unwrap()), "{}", notices[0]);
    }
    assert_eq!(protocol_bytes(&fx), Some(before), "onboard left the file untouched");
}

mod skillstation_alias {
    use super::*;
    use crate::verbs::skillstation_group::set_test_hub;
    use std::rc::Rc;
    use std::sync::Mutex;

    struct Hub(Rc<Mutex<Vec<String>>>);

    fn hub(active: &[(&'static str, bool)]) -> Hub {
        let calls = Rc::new(Mutex::new(Vec::new()));
        let log = calls.clone();
        let active: Vec<(&'static str, bool)> = active.to_vec();
        set_test_hub(Some(Rc::new(move |args: &[&str]| {
            log.lock().unwrap().push(args.join(" "));
            if args.get(1) == Some(&"add") {
                return Ok(json!({"status": "ok"}));
            }
            let id = args.get(2).copied().unwrap_or("");
            match active.iter().find(|(k, _)| *k == id) {
                Some((_, disable)) => {
                    let fm = if *disable { "disable-model-invocation: true\n" } else { "" };
                    Ok(json!({
                        "manifest": {"status": "active", "description": "A hub skill."},
                        "content": format!("---\nname: x\n{fm}---\nbody\n"),
                    }))
                }
                None => Err(format!("skill not found: {id}")),
            }
        })));
        Hub(calls)
    }

    impl Drop for Hub {
        fn drop(&mut self) {
            set_test_hub(None);
        }
    }

    fn alias_items(p: &Value, key: &str) -> Vec<Value> {
        p[key]
            .as_array()
            .unwrap()
            .iter()
            .filter(|i| i["action"] == "skillstation_alias")
            .cloned()
            .collect()
    }

    fn skipped(p: &Value) -> Vec<Value> {
        p["skills"]["skipped"]
            .as_array()
            .map(|a| a.iter().filter(|s| s["target"] == "skillstation-alias").cloned().collect())
            .unwrap_or_default()
    }

    fn alias_file(fx: &Fixture, id: &str) -> PathBuf {
        fx.repo.join(".claude").join("skills").join(id).join("SKILL.md")
    }

    #[test]
    fn an_active_user_started_row_is_planned_written_and_replans_clean() {
        let fx = fixture();
        let _hub = hub(&[("statechart", true)]);
        let p = plan(&fx, &["--runtime", "claude"]);
        let items = alias_items(&p, "plan");
        assert_eq!(items.len(), 1, "{:?}", p["plan"]);
        assert_eq!(items[0]["skill"], "statechart");
        assert_eq!(items[0]["path"], ".claude/skills/statechart/SKILL.md");
        let a = apply(&fx, &["--runtime", "claude"]);
        let written = std::fs::read_to_string(alias_file(&fx, "statechart")).unwrap();
        assert!(written.contains("skillstation_alias: statechart"));
        assert!(written.contains("disable-model-invocation: true"));
        assert!(alias_items(&a, "recheck_plan").is_empty(), "{:?}", a["recheck_plan"]);
        assert!(alias_items(&plan(&fx, &["--runtime", "claude"]), "plan").is_empty());
    }

    #[test]
    fn a_model_invoked_row_gets_no_item() {
        let fx = fixture();
        let _hub = hub(&[("statechart", false)]);
        let p = plan(&fx, &["--runtime", "claude"]);
        assert!(alias_items(&p, "plan").is_empty());
    }

    #[test]
    fn a_stale_alias_is_rewritten_and_a_foreign_folder_is_left_alone() {
        let fx = fixture();
        let _hub = hub(&[("statechart", true), ("create-formal-verification-skill", true)]);
        write(
            &alias_file(&fx, "statechart"),
            &crate::verbs::skillstation_group::render_alias("statechart", "An old description.", true),
        );
        write(&alias_file(&fx, "create-formal-verification-skill"), "mine\n");
        let a = apply(&fx, &["--runtime", "claude"]);
        let rewritten = std::fs::read_to_string(alias_file(&fx, "statechart")).unwrap();
        assert!(rewritten.contains("skill_get"));
        assert_eq!(
            std::fs::read_to_string(alias_file(&fx, "create-formal-verification-skill")).unwrap(),
            "mine\n"
        );
        let skips = skipped(&a);
        assert_eq!(skips.len(), 1, "{skips:?}");
        assert_eq!(skips[0]["skill"], "create-formal-verification-skill");
        assert!(skips[0]["reason"].as_str().unwrap().contains(".claude/skills/create-formal-verification-skill"));
        assert_eq!(a["recheck"], "up_to_date");
    }

    #[cfg(unix)]
    #[test]
    fn a_hub_link_in_a_shared_skill_folder_keeps_its_row_and_its_edit() {
        let fx = fixture();
        let _hub = hub(&[("statechart", true)]);
        std::fs::create_dir_all(fx.repo.join(".agents/skills")).unwrap();
        std::fs::create_dir_all(fx.repo.join(".claude")).unwrap();
        std::os::unix::fs::symlink("../.agents/skills", fx.repo.join(".claude/skills")).unwrap();
        apply(&fx, &[]);
        let sidecar = read_json(&fx.repo.join(".agents/skills/.bee-render.json"));
        assert_eq!(sidecar["links"][0]["name"], "statechart", "{sidecar}");
        let again = apply(&fx, &[]);
        assert_eq!(again["applied"], json!([]), "{again}");
        assert!(skipped(&again).is_empty(), "{again}");

        let file = alias_file(&fx, "statechart");
        let edited =
            std::fs::read_to_string(&file).unwrap().replace("A hub skill.", "My own words.");
        write(&file, &edited);
        for round in 0..2 {
            let a = apply(&fx, &[]);
            let skips = skipped(&a);
            assert_eq!(skips.len(), 1, "{round}: {a}");
            assert_eq!(skips[0]["skill"], "statechart", "{round}: {a}");
            assert_eq!(std::fs::read_to_string(&file).unwrap(), edited, "{round}");
        }
    }

    fn edited_alias(fx: &Fixture) -> String {
        let file = alias_file(fx, "statechart");
        let edited = format!("{}my line\n", std::fs::read_to_string(&file).unwrap());
        write(&file, &edited);
        edited
    }

    #[test]
    fn an_edited_hub_link_stays_and_is_named() {
        let fx = fixture();
        let _hub = hub(&[("statechart", true)]);
        apply(&fx, &["--runtime", "claude"]);
        let edited = edited_alias(&fx);
        let p = plan(&fx, &["--runtime", "claude"]);
        let a = apply(&fx, &["--runtime", "claude"]);
        for payload in [&p, &a] {
            let rows: Vec<Value> =
                skipped(payload).into_iter().filter(|s| s["skill"] == "statechart").collect();
            assert_eq!(rows.len(), 1, "{payload}");
            let reason = rows[0]["reason"].as_str().unwrap();
            assert!(reason.contains("it stays untouched") && reason.contains("statechart"), "{reason}");
        }
        assert_eq!(std::fs::read_to_string(alias_file(&fx, "statechart")).unwrap(), edited);
        assert_eq!(apply(&fx, &["--runtime", "claude"])["applied"], json!([]));
    }

    #[test]
    fn an_edited_description_of_a_related_link_stays_and_a_delete_brings_the_link_back() {
        for extra in [&["--runtime", "claude"] as &[&str], &["--runtime", "claude", "--plugin-source"]] {
            let fx = fixture();
            let _hub = hub(&[("statechart", true)]);
            apply(&fx, &["--runtime", "claude"]);
            let file = alias_file(&fx, "statechart");
            let written = std::fs::read_to_string(&file).unwrap();
            let edited = written.replace("A hub skill.", "My own words.");
            write(&file, &edited);
            for _ in 0..2 {
                let (p, a) = (plan(&fx, extra), apply(&fx, extra));
                assert_eq!(skipped(&p), skipped(&a));
                assert!(skipped(&a)[0]["reason"].as_str().unwrap().contains("delete the folder"), "{a}");
                assert_eq!(std::fs::read_to_string(&file).unwrap(), edited, "{extra:?}");
            }
            std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
            let a = apply(&fx, extra);
            assert!(!skipped(&a).iter().any(|s| s["skill"] == "statechart"), "{a}");
            assert_eq!(std::fs::read_to_string(&file).unwrap(), written, "{extra:?}");
            assert!(alias_items(&plan(&fx, extra), "plan").is_empty());
        }
    }

    #[test]
    fn the_alias_verb_replaces_an_edited_link_only_with_force() {
        let fx = fixture();
        let _hub = hub(&[("statechart", true)]);
        apply(&fx, &["--runtime", "claude"]);
        let written = std::fs::read_to_string(alias_file(&fx, "statechart")).unwrap();
        let edited = edited_alias(&fx);
        let run = crate::verbs::skillstation_group::hub_runner(&fx.repo);
        let alias = |force: bool| {
            crate::verbs::skillstation_group::alias_one(&fx.repo, &*run, "statechart", force)
        };
        let refusal = alias(false).unwrap_err();
        assert!(refusal.contains("FIX:") && refusal.contains("--force"), "{refusal}");
        assert_eq!(std::fs::read_to_string(alias_file(&fx, "statechart")).unwrap(), edited);
        apply(&fx, &["--runtime", "claude"]);
        assert!(alias(false).is_err());
        alias(true).unwrap();
        assert_eq!(std::fs::read_to_string(alias_file(&fx, "statechart")).unwrap(), written);
        assert_eq!(plan(&fx, &["--runtime", "claude"])["plan"], json!([]));
    }

    #[test]
    fn an_absent_skillstation_gives_one_skip_and_the_normal_result() {
        let fx = fixture();
        assert_eq!(skipped(&plan(&fx, &["--runtime", "claude"])).len(), 1);
        let a = apply(&fx, &["--runtime", "claude"]);
        assert_eq!(a["status"], "applied");
        let skips = skipped(&a);
        assert_eq!(skips.len(), 1, "{skips:?}");
        assert_eq!(skips[0]["reason"], "skillstation is not on PATH");
        assert!(!fx.repo.join(".claude").join("skills").join("statechart").exists());
        assert_eq!(a["recheck"], "up_to_date");
    }

    #[test]
    fn the_hub_is_added_to_only_under_the_flag() {
        let fx = fixture();
        let hub = hub(&[("statechart", true)]);
        let without = plan(&fx, &["--runtime", "claude"]);
        assert!(!actions(&without, "plan").contains(&"skillstation_add".to_string()));
        let with = plan(&fx, &["--runtime", "claude", "--skillstation"]);
        let adds: Vec<&Value> =
            with["plan"].as_array().unwrap().iter().filter(|i| i["action"] == "skillstation_add").collect();
        assert_eq!(adds.len(), 2, "{:?}", with["plan"]);
        assert!(hub.0.lock().unwrap().iter().all(|c| !c.contains("skill add")));
        apply(&fx, &["--runtime", "claude", "--skillstation"]);
        let calls = hub.0.lock().unwrap();
        assert!(calls.contains(
            &"skill add https://github.com/cursor/plugins --path pstack/skills/create-formal-verification-skill --id create-formal-verification-skill --yes --json".to_string()
        ));
        assert!(calls.iter().all(|c| !c.contains("--force")));
    }

    #[test]
    fn a_codex_only_run_never_reads_the_hub() {
        let fx = fixture();
        let hub = hub(&[("statechart", true)]);
        let p = plan(&fx, &["--runtime", "codex"]);
        assert!(alias_items(&p, "plan").is_empty());
        assert!(hub.0.lock().unwrap().is_empty());
    }
}

mod principles_on_the_hub {
    use super::*;
    use crate::verbs::skillstation_group::set_test_hub;
    use std::rc::Rc;

    const IDS: [&str; 2] = ["bee-principle-alpha", "bee-principle-beta"];

    struct Hub;

    impl Drop for Hub {
        fn drop(&mut self) {
            set_test_hub(None);
        }
    }

    fn hub(statuses: &[(&'static str, &'static str)]) -> Hub {
        let statuses: Vec<(&'static str, &'static str)> = statuses.to_vec();
        set_test_hub(Some(Rc::new(move |args: &[&str]| {
            let id = args.get(2).copied().unwrap_or("");
            match statuses.iter().find(|(k, _)| *k == id) {
                Some((_, status)) => Ok(json!({
                    "manifest": {"status": status, "description": "A principle."},
                    "content": "---\nname: x\n---\nbody\n",
                })),
                None => Err(format!("skill not found: {id}")),
            }
        })));
        Hub
    }

    fn all_active() -> Vec<(&'static str, &'static str)> {
        IDS.iter().map(|id| (*id, "active")).collect()
    }

    fn fixture_with_local_copies() -> Fixture {
        let fx = fixture();
        for id in IDS {
            write(&fx.root.join("skills").join(id).join("SKILL.md"), "principle\n");
        }
        apply(&fx, &["--runtime", "claude"]);
        for id in IDS {
            assert!(fx.repo.join(".claude").join("skills").join(id).exists());
            assert!(fx.repo.join(".agents").join("skills").join(id).exists());
        }
        fx
    }

    fn go_hub(fx: &Fixture) {
        write(&fx.repo.join(crate::principles::PRINCIPLE_INDEX), crate::principles::TEST_INDEX);
        write(
            &fx.repo.join(".bee").join("config.json"),
            r#"{"skillstation":{"principles":"hub"}}"#,
        );
    }

    fn principle_removals(p: &Value) -> Vec<(String, String)> {
        p["plan"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|i| i["action"] == "remove_skill")
            .filter(|i| i["skill"].as_str().unwrap().starts_with("bee-principle-"))
            .map(|i| {
                (i["target"].as_str().unwrap().to_string(), i["skill"].as_str().unwrap().to_string())
            })
            .collect()
    }

    fn principle_skips(p: &Value) -> Vec<Value> {
        p["skills"]["skipped"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|s| s["target"] == "skillstation-principles")
            .cloned()
            .collect()
    }

    const LAYOUT: [&str; 6] = [
        "bee-principle-alpha",
        "bee-principle-beta",
        "bee-how",
        "bee-design",
        "bee-design-web",
        "bee-design-charts",
    ];
    const CLAUDE_ONLY: [&str; 2] = ["--runtime", "claude"];

    fn layout_hub() -> Hub {
        let active: Vec<(&'static str, &'static str)> =
            LAYOUT.iter().map(|id| (*id, "active")).collect();
        hub(&active)
    }

    fn installed_hub_layout() -> Fixture {
        let fx = fixture_with_local_copies();
        with_bee_how(&fx);
        go_hub(&fx);
        let _hub = layout_hub();
        apply(&fx, &["--runtime", "claude", "--design-packs", "web"]);
        assert!(claude_how(&fx).contains("skillstation_alias: bee-how"));
        assert!(std::fs::read_to_string(
            fx.repo.join(".claude").join("skills").join("bee-design-web").join("SKILL.md")
        )
        .unwrap()
        .contains("skillstation_alias: bee-design-web"));
        assert_eq!(plan(&fx, &CLAUDE_ONLY)["plan"], json!([]));
        fx
    }

    fn claude_skills(fx: &Fixture) -> Vec<(String, String)> {
        tree_snapshot(&fx.repo.join(".claude").join("skills"))
    }

    fn skill_names(p: &Value, key: &str) -> Vec<String> {
        p[key]
            .as_array()
            .unwrap()
            .iter()
            .filter(|i| i["target"] == "repo-claude")
            .filter_map(|i| i["skill"].as_str().map(str::to_string))
            .collect()
    }

    #[test]
    fn an_unreadable_hub_keeps_the_installed_hub_layout_through_plan_and_apply() {
        let fx = installed_hub_layout();
        let before = claude_skills(&fx);

        let p = plan(&fx, &CLAUDE_ONLY);
        assert_eq!(p["plan"], json!([]));
        let skips = principle_skips(&p);
        assert_eq!(skips.len(), 1, "{skips:?}");
        assert_eq!(
            skips[0]["reason"],
            "skillstation is not on PATH - the installed hub layout stays"
        );

        let a = apply(&fx, &CLAUDE_ONLY);
        assert!(skill_names(&a, "applied").is_empty(), "{a}");
        assert_eq!(claude_skills(&fx), before);
        assert_eq!(plan(&fx, &CLAUDE_ONLY)["plan"], json!([]));

        let _hub = layout_hub();
        assert_eq!(plan(&fx, &CLAUDE_ONLY)["plan"], json!([]));
        assert_eq!(claude_skills(&fx), before);
    }

    #[test]
    fn an_unreadable_hub_keeps_the_design_aliases_when_only_design_skills_sync() {
        let fx = installed_hub_layout();
        let before = claude_skills(&fx);
        let argv = ["--runtime", "claude", "--plugin-source"];

        let p = plan(&fx, &argv);
        assert!(skill_names(&p, "plan").is_empty(), "{:?}", p["plan"]);
        assert_eq!(principle_skips(&p).len(), 1);
        apply(&fx, &argv);
        assert_eq!(claude_skills(&fx), before);
    }

    #[test]
    fn a_skill_the_hub_does_not_serve_still_updates_while_the_hub_is_unreadable() {
        let fx = installed_hub_layout();
        write(&fx.root.join("skills").join("bee-hive").join("SKILL.md"), "hive two\n");

        let p = plan(&fx, &CLAUDE_ONLY);
        assert_eq!(skill_names(&p, "plan"), vec!["bee-hive".to_string()], "{:?}", p["plan"]);
        apply(&fx, &CLAUDE_ONLY);
        assert_eq!(
            std::fs::read_to_string(
                fx.repo.join(".claude").join("skills").join("bee-hive").join("SKILL.md")
            )
            .unwrap(),
            "hive two\n"
        );
        assert_eq!(plan(&fx, &CLAUDE_ONLY)["plan"], json!([]));
    }

    #[test]
    fn hub_mode_with_no_alias_and_an_unreadable_hub_installs_local_copies_once() {
        let fx = fixture();
        for id in IDS {
            write(&fx.root.join("skills").join(id).join("SKILL.md"), "principle\n");
        }
        go_hub(&fx);

        apply(&fx, &CLAUDE_ONLY);
        for id in IDS {
            assert!(fx.repo.join(".claude").join("skills").join(id).join("SKILL.md").is_file());
        }
        let again = plan(&fx, &CLAUDE_ONLY);
        assert_eq!(again["plan"], json!([]));
        assert_eq!(principle_skips(&again)[0]["reason"], "skillstation is not on PATH");
    }

    #[test]
    fn an_unreadable_hub_updates_the_other_roots_and_adds_no_newly_picked_pack_to_claude() {
        let fx = installed_hub_layout();
        let before = claude_skills(&fx);
        write(&fx.root.join("skills").join("bee-how").join("SKILL.md"), "how two\n");
        write(&fx.root.join("packages/bee/design/bee-design-web/SKILL.md"), "web two\n");

        let a = apply(&fx, &["--runtime", "claude", "--design-packs", "web,charts"]);

        assert_eq!(a["status"], "applied", "{a}");
        assert_eq!(a["recheck"], "up_to_date", "{a}");
        let without_stamps = |tree: Vec<(String, String)>| -> Vec<(String, String)> {
            tree.into_iter().filter(|(path, _)| !path.starts_with(".bee-")).collect()
        };
        assert_eq!(without_stamps(claude_skills(&fx)), without_stamps(before));
        for (skill, body) in [
            ("bee-how", "how two\n"),
            ("bee-design-web", "web two\n"),
            ("bee-design-charts", "bee-design-charts\n"),
        ] {
            let copy = fx.repo.join(".agents").join("skills").join(skill).join("SKILL.md");
            assert_eq!(std::fs::read_to_string(copy).unwrap(), body);
        }

        let _hub = layout_hub();
        apply(&fx, &CLAUDE_ONLY);
        assert!(std::fs::read_to_string(claude_skill(&fx, "bee-design-charts"))
            .unwrap()
            .contains("skillstation_alias: bee-design-charts"));
    }

    #[test]
    fn a_missing_marker_keeps_the_aliases_with_a_readable_and_an_unreadable_hub() {
        for readable in [true, false] {
            let fx = installed_hub_layout();
            let _hub = readable.then(layout_hub);
            let aliases: Vec<(&str, String)> = ["bee-how", "bee-design", "bee-design-web"]
                .iter()
                .map(|id| (*id, std::fs::read_to_string(claude_skill(&fx, id)).unwrap()))
                .collect();
            std::fs::remove_file(fx.repo.join(".claude/skills/.bee-skills-version.json")).unwrap();
            bump_source(&fx);

            let (code, a) = apply_coded(&fx);

            assert_eq!(code, format!("{:?}", ExitCode::SUCCESS), "{a}");
            assert_eq!(a["recheck"], "up_to_date", "{a}");
            assert!(
                !a["skills"]["skipped"].as_array().unwrap().iter().any(|s| s["target"] == "repo-claude"),
                "{a}"
            );
            for (id, body) in aliases {
                assert!(body.contains(&format!("skillstation_alias: {id}")), "{body}");
                assert_eq!(std::fs::read_to_string(claude_skill(&fx, id)).unwrap(), body);
            }
            for id in IDS {
                assert!(!claude_skill(&fx, id).exists(), "{id}");
            }
            assert!(fx.repo.join(".claude/skills/.bee-skills-version.json").is_file());
            assert_eq!(plan(&fx, &[])["plan"], json!([]));
        }
    }

    #[test]
    fn every_principle_active_removes_the_claude_copies_only_and_replans_clean() {
        let fx = fixture_with_local_copies();
        go_hub(&fx);
        let _hub = hub(&all_active());
        let p = plan(&fx, &["--runtime", "claude"]);
        let removed: Vec<(String, String)> = IDS
            .iter()
            .map(|id| ("repo-claude".to_string(), id.to_string()))
            .collect();
        assert_eq!(principle_removals(&p), removed);
        assert!(principle_skips(&p).is_empty());
        apply(&fx, &["--runtime", "claude"]);
        for id in IDS {
            assert!(!fx.repo.join(".claude").join("skills").join(id).exists(), "{id}");
            assert!(fx.repo.join(".agents").join("skills").join(id).exists(), "{id}");
        }
        assert!(fx.repo.join(".claude").join("skills").join("bee-hive").exists());
        let again = plan(&fx, &["--runtime", "claude"]);
        assert!(principle_removals(&again).is_empty());
        assert!(principle_skips(&again).is_empty());
        assert_eq!(again["status"], "up_to_date", "{:?}", again["plan"]);
    }

    #[test]
    fn one_draft_principle_keeps_every_copy_and_gives_one_skip_row() {
        let fx = fixture_with_local_copies();
        go_hub(&fx);
        let _hub = hub(&[(IDS[0], "active"), (IDS[1], "draft")]);
        let p = plan(&fx, &["--runtime", "claude"]);
        assert!(principle_removals(&p).is_empty());
        let skips = principle_skips(&p);
        assert_eq!(skips.len(), 1, "{skips:?}");
        assert_eq!(skips[0]["reason"], "bee-principle-beta is draft on the hub");
    }

    #[test]
    fn hub_mode_without_the_principle_index_still_drops_the_copies() {
        let fx = fixture_with_local_copies();
        go_hub(&fx);
        std::fs::remove_file(fx.repo.join(crate::principles::PRINCIPLE_INDEX)).unwrap();
        let _hub = hub(&all_active());
        let p = plan(&fx, &["--runtime", "claude"]);
        let removed: Vec<(String, String)> = IDS
            .iter()
            .map(|id| ("repo-claude".to_string(), id.to_string()))
            .collect();
        assert_eq!(principle_removals(&p), removed);
        assert!(principle_skips(&p).is_empty());
    }

    #[test]
    fn a_principle_missing_from_the_hub_gives_one_skip_row() {
        let fx = fixture_with_local_copies();
        go_hub(&fx);
        let _hub = hub(&[(IDS[0], "active")]);
        let p = plan(&fx, &["--runtime", "claude"]);
        assert!(principle_removals(&p).is_empty());
        let skips = principle_skips(&p);
        assert_eq!(skips.len(), 1, "{skips:?}");
        assert_eq!(skips[0]["reason"], "bee-principle-beta is not on the hub");
    }

    #[test]
    fn a_hub_that_cannot_be_read_gives_one_skip_row_and_keeps_every_copy() {
        let fx = fixture_with_local_copies();
        go_hub(&fx);
        let p = plan(&fx, &["--runtime", "claude"]);
        assert!(principle_removals(&p).is_empty());
        let skips = principle_skips(&p);
        assert_eq!(skips.len(), 1, "{skips:?}");
        assert_eq!(skips[0]["reason"], "skillstation is not on PATH");
    }

    #[test]
    fn the_skillstation_flag_plans_one_publish_per_principle_from_the_engine_source() {
        let fx = fixture_with_local_copies();
        go_hub(&fx);
        let _hub = hub(&all_active());
        let p = plan(&fx, &["--runtime", "claude", "--skillstation"]);
        let published: Vec<Value> = publish_items(&p, "plan")
            .into_iter()
            .filter(|i| i["skill"].as_str().unwrap().starts_with("bee-principle-"))
            .collect();
        assert_eq!(published.len(), IDS.len(), "{published:?}");
        for (item, id) in published.iter().zip(IDS) {
            assert_eq!(item["skill"], id);
            assert_eq!(item["target"], "skillstation");
            assert_eq!(item["source"], json!(fx.root.join("skills").to_string_lossy()));
        }
        let without = plan(&fx, &["--runtime", "claude"]);
        assert!(publish_items(&without, "plan").is_empty());
    }

    #[test]
    fn without_the_flag_a_local_mode_plan_never_touches_the_hub_mode() {
        let fx = fixture_with_local_copies();
        let _hub = hub(&all_active());
        let p = plan(&fx, &["--runtime", "claude"]);
        assert!(principle_removals(&p).is_empty());
        assert!(principle_skips(&p).is_empty());
        assert!(publish_items(&p, "plan").is_empty());
        assert!(p["plan"].as_array().unwrap().iter().all(|i| i["action"] != "set_principles_hub"));
        apply(&fx, &["--runtime", "claude"]);
        assert!(!config_text(&fx).contains("principles"));
    }

    fn switching_hub(failing: Option<&'static str>) -> Hub {
        let published = std::cell::RefCell::new(Vec::<String>::new());
        set_test_hub(Some(Rc::new(move |args: &[&str]| {
            if args.get(1) == Some(&"commit") {
                let path = args.get(2).copied().unwrap_or("");
                if failing.is_some_and(|id| path.ends_with(id)) {
                    return Err("hub refused the commit".to_string());
                }
                published.borrow_mut().push(path.rsplit(['/', '\\']).next().unwrap_or("").to_string());
                return Ok(json!({"activated": true}));
            }
            let id = args.get(2).copied().unwrap_or("");
            if published.borrow().iter().any(|p| p == id) {
                return Ok(json!({"manifest": {"status": "active", "description": "A principle."}}));
            }
            Err(format!("skill not found: {id}"))
        })));
        Hub
    }

    fn after_publish(p: &Value) -> Vec<Value> {
        p["plan"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|i| i["after_publish"] == true)
            .cloned()
            .collect()
    }

    fn config_text(fx: &Fixture) -> String {
        std::fs::read_to_string(fx.repo.join(".bee").join("config.json")).unwrap()
    }

    #[test]
    fn the_skillstation_flag_on_a_local_project_plans_the_switch() {
        let fx = fixture_with_local_copies();
        let _hub = switching_hub(None);
        let p = plan(&fx, &["--runtime", "claude", "--skillstation"]);
        let deferred = after_publish(&p);
        let first = deferred.first().unwrap();
        assert_eq!(first["action"], "set_principles_hub");
        assert_eq!(first["path"], ".bee/config.json");
        let items = p["plan"].as_array().unwrap();
        let last_publish = items.iter().rposition(|i| i["action"] == "publish_skillstation").unwrap();
        let first_deferred = items.iter().position(|i| i["after_publish"] == true).unwrap();
        assert!(last_publish < first_deferred);
        let removals: Vec<&str> = deferred[1..]
            .iter()
            .map(|i| {
                assert_eq!(i["action"], "remove_skill");
                assert_eq!(i["target"], "repo-claude");
                i["skill"].as_str().unwrap()
            })
            .collect();
        assert_eq!(removals, IDS);
        let published: Vec<Value> = publish_items(&p, "plan")
            .into_iter()
            .filter(|i| i["skill"].as_str().unwrap().starts_with("bee-principle-"))
            .collect();
        assert_eq!(published.len(), IDS.len());
    }

    #[test]
    fn the_switch_writes_hub_removes_claude_copies_keeps_agents_and_replans_clean() {
        let fx = fixture_with_local_copies();
        write(
            &fx.repo.join(".bee").join("config.json"),
            r#"{"keep":1,"skillstation":{"other":true}}"#,
        );
        let _hub = switching_hub(None);
        let a = apply(&fx, &["--runtime", "claude", "--skillstation"]);
        let config: Value = serde_json::from_str(&config_text(&fx)).unwrap();
        assert_eq!(config["skillstation"]["principles"], "hub");
        assert_eq!(config["skillstation"]["other"], true);
        assert_eq!(config["keep"], 1);
        assert!(principle_skips(&a).is_empty(), "{:?}", a["skills"]);
        for id in IDS {
            assert!(!fx.repo.join(".claude").join("skills").join(id).exists(), "{id}");
            assert!(fx.repo.join(".agents").join("skills").join(id).exists(), "{id}");
        }
        let again = plan(&fx, &["--runtime", "claude"]);
        assert_eq!(again["status"], "up_to_date", "{:?}", again["plan"]);
        assert!(principle_skips(&again).is_empty());
    }

    #[test]
    fn one_failed_publish_keeps_every_copy_and_the_mode_and_gives_one_skip_row() {
        let fx = fixture_with_local_copies();
        let _hub = switching_hub(Some(IDS[0]));
        let a = apply(&fx, &["--runtime", "claude", "--skillstation"]);
        assert!(!config_text(&fx).contains("hub"));
        for id in IDS {
            assert!(fx.repo.join(".claude").join("skills").join(id).exists(), "{id}");
            assert!(fx.repo.join(".agents").join("skills").join(id).exists(), "{id}");
        }
        let skips = principle_skips(&a);
        assert_eq!(skips.len(), 1, "{skips:?}");
        assert!(skips[0]["reason"].as_str().unwrap().contains(IDS[0]));
    }

    fn engine_files(fx: &Fixture, id: &str) -> Vec<(String, String)> {
        let render = |b: &[u8]| crate::onboard::render::render_skill_bytes(b, "claude");
        crate::onboard::render::walk_skill_tree(&fx.root.join("skills").join(id), Some(&render)).files
    }

    fn serving_hub(
        fx: &Fixture,
        ids: &[&str],
        tweak: impl Fn(&str, &mut &'static str, &mut Vec<(String, String)>) -> bool + 'static,
    ) -> Hub {
        let mut served: Vec<(String, Value)> = Vec::new();
        for id in ids {
            let mut status = "active";
            let mut files = engine_files(fx, id);
            if !tweak(id, &mut status, &mut files) {
                continue;
            }
            let resources: Vec<Value> = files
                .iter()
                .map(|(rel, hex)| {
                    json!({"path": format!("skills/default/{id}/{rel}"), "digest": format!("sha256:{hex}")})
                })
                .collect();
            served.push((
                id.to_string(),
                json!({"manifest": {"status": status, "description": "d", "resources": resources}}),
            ));
        }
        set_test_hub(Some(Rc::new(move |args: &[&str]| {
            let id = args.get(2).copied().unwrap_or("");
            match served.iter().find(|(k, _)| k == id) {
                Some((_, v)) => Ok(v.clone()),
                None => Err(format!("skill not found: {id}")),
            }
        })));
        Hub
    }

    const SERVED: [&str; 3] = ["bee-deploying", IDS[0], IDS[1]];

    fn switch_fixture() -> Fixture {
        let fx = fixture_with_local_copies();
        with_bee_deploying(&fx);
        fx
    }

    fn published_ids(p: &Value) -> Vec<String> {
        publish_items(p, "plan").iter().map(|i| i["skill"].as_str().unwrap().to_string()).collect()
    }

    #[test]
    fn publish_skip_plans_no_publish_for_skills_served_with_the_same_files() {
        let fx = switch_fixture();
        let _hub = serving_hub(&fx, &SERVED, |_, _, _| true);
        let p = plan(&fx, &["--runtime", "claude", "--skillstation"]);
        assert!(published_ids(&p).is_empty(), "{:?}", p["plan"]);
        let deferred = after_publish(&p);
        assert_eq!(deferred[0]["action"], "set_principles_hub");
        let removals: Vec<&str> = deferred[1..]
            .iter()
            .filter(|i| i["action"] == "remove_skill")
            .map(|i| i["skill"].as_str().unwrap())
            .collect();
        assert_eq!(removals, ["bee-deploying", IDS[0], IDS[1]]);
    }

    #[test]
    fn publish_skip_keeps_only_the_principle_whose_digest_differs() {
        let fx = switch_fixture();
        let _hub = serving_hub(&fx, &SERVED, |id, _, files| {
            if id == IDS[1] {
                files[0].1 = "0".repeat(64);
            }
            true
        });
        let p = plan(&fx, &["--runtime", "claude", "--skillstation"]);
        assert_eq!(published_ids(&p), vec![IDS[1].to_string()]);
    }

    #[test]
    fn publish_skip_keeps_a_skill_with_an_extra_or_missing_hub_file() {
        let fx = switch_fixture();
        let _hub = serving_hub(&fx, &SERVED, |id, _, files| {
            if id == "bee-deploying" {
                files.push(("extra.md".to_string(), "1".repeat(64)));
            }
            if id == IDS[0] {
                files.clear();
            }
            true
        });
        let p = plan(&fx, &["--runtime", "claude", "--skillstation"]);
        assert_eq!(published_ids(&p), vec!["bee-deploying".to_string(), IDS[0].to_string()]);
    }

    #[test]
    fn publish_skip_keeps_a_skill_missing_from_the_hub() {
        let fx = switch_fixture();
        let _hub = serving_hub(&fx, &SERVED, |id, _, _| id != IDS[0]);
        let p = plan(&fx, &["--runtime", "claude", "--skillstation"]);
        assert_eq!(published_ids(&p), vec![IDS[0].to_string()]);
    }

    #[test]
    fn publish_skip_keeps_a_draft_skill() {
        let fx = switch_fixture();
        let _hub = serving_hub(&fx, &SERVED, |id, status, _| {
            if id == "bee-deploying" {
                *status = "draft";
            }
            true
        });
        let p = plan(&fx, &["--runtime", "claude", "--skillstation"]);
        assert_eq!(published_ids(&p), vec!["bee-deploying".to_string()]);
    }

    #[test]
    fn publish_skip_keeps_every_item_when_the_hub_read_fails() {
        let fx = switch_fixture();
        set_test_hub(Some(Rc::new(|_: &[&str]| Err("hub is unreachable".to_string()))));
        let _hub = Hub;
        let p = plan(&fx, &["--runtime", "claude", "--skillstation"]);
        assert_eq!(
            published_ids(&p),
            vec!["bee-deploying".to_string(), IDS[0].to_string(), IDS[1].to_string()]
        );
        assert_eq!(after_publish(&p).len(), 1 + IDS.len() + 2);
    }

    fn recording_hub(commits: Rc<std::cell::RefCell<Vec<Vec<String>>>>) -> Hub {
        set_test_hub(Some(Rc::new(move |args: &[&str]| {
            if args.get(1) == Some(&"commit") {
                commits.borrow_mut().push(args.iter().map(|a| a.to_string()).collect());
                return Ok(json!({"activated": true}));
            }
            Err("skill not found".to_string())
        })));
        Hub
    }

    fn flag_value<'a>(argv: &'a [String], flag: &str) -> Option<&'a str> {
        argv.iter().position(|a| a == flag).and_then(|i| argv.get(i + 1)).map(String::as_str)
    }

    #[test]
    fn a_principle_commit_carries_the_routing_flags_and_so_does_bee_deploying() {
        let fx = fixture_with_local_copies();
        with_bee_deploying(&fx);
        write(
            &fx.root.join("skills").join(IDS[0]).join("SKILL.md"),
            "---\nname: x\ndescription:  \"Apply when   a second fix fails.\"  \n---\nbody\n",
        );
        let commits = Rc::new(std::cell::RefCell::new(Vec::new()));
        let _hub = recording_hub(commits.clone());
        apply(&fx, &["--runtime", "claude", "--skillstation"]);
        let commits = commits.borrow();
        let principle = commits.iter().find(|c| c[2].ends_with(IDS[0])).unwrap();
        assert_eq!(flag_value(principle, "--trigger"), Some("Apply when a second fix fails."));
        assert_eq!(
            flag_value(principle, "--not-for"),
            Some("a task bee orient did not route to this principle")
        );
        assert_eq!(flag_value(principle, "--min-scope"), Some("multi_step"));
        let deploying = commits.iter().find(|c| c[2].ends_with("bee-deploying")).unwrap();
        for flag in ["--not-for", "--min-scope"] {
            assert!(deploying.iter().any(|a| a == flag), "{flag}");
        }
    }

    fn stale_principles(fx: &Fixture) {
        for id in IDS {
            write(&fx.root.join("skills").join(id).join("SKILL.md"), "principle two\n");
        }
    }

    #[test]
    fn a_failed_publish_leaves_the_local_principle_folders_matching_the_source() {
        let fx = fixture_with_local_copies();
        stale_principles(&fx);
        let _hub = switching_hub(Some(IDS[0]));
        apply(&fx, &["--runtime", "claude", "--skillstation"]);
        for id in IDS {
            let local = fx.repo.join(".claude").join("skills").join(id).join("SKILL.md");
            assert_eq!(std::fs::read_to_string(local).unwrap(), "principle two\n", "{id}");
        }
        let again = plan(&fx, &["--runtime", "claude"]);
        let syncs: Vec<&Value> = again["plan"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|i| i["action"] == "sync_skill" && i["skill"].as_str().unwrap().starts_with("bee-principle-"))
            .collect();
        assert!(syncs.is_empty(), "{syncs:?}");
    }

    #[test]
    fn a_fully_published_switch_leaves_no_claude_principle_folder() {
        let fx = fixture_with_local_copies();
        stale_principles(&fx);
        let _hub = switching_hub(None);
        apply(&fx, &["--runtime", "claude", "--skillstation"]);
        for id in IDS {
            assert!(!fx.repo.join(".claude").join("skills").join(id).exists(), "{id}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_shared_skill_folder_in_hub_mode_settles_after_one_apply() {
        for argv in [vec![], vec!["--skillstation"]] {
            let fx = fixture();
            for id in IDS {
                write(&fx.root.join("skills").join(id).join("SKILL.md"), "principle\n");
            }
            std::fs::create_dir_all(fx.repo.join(".agents/skills")).unwrap();
            std::fs::create_dir_all(fx.repo.join(".claude")).unwrap();
            std::os::unix::fs::symlink("../.agents/skills", fx.repo.join(".claude/skills")).unwrap();
            go_hub(&fx);
            let _hub = hub(&all_active());

            let first = plan(&fx, &argv);
            assert!(principle_removals(&first).is_empty(), "{argv:?}: {first}");
            apply(&fx, &argv);

            for id in IDS {
                let file = fx.repo.join(".agents/skills").join(id).join("SKILL.md");
                let text = std::fs::read_to_string(&file).unwrap();
                assert!(!text.contains("skillstation_alias"), "{argv:?} {id}: {text}");
            }
            let planned = plan(&fx, &argv);
            assert!(
                planned["plan"].as_array().unwrap().iter().all(|i| {
                    !matches!(
                        i["action"].as_str(),
                        Some("sync_skill" | "remove_skill" | "skillstation_alias" | "write_skill_stamp")
                    )
                }),
                "{argv:?}: {planned}"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn the_switch_on_a_shared_skill_folder_keeps_the_copies_and_names_only_the_edited_one() {
        let fx = fixture();
        for id in IDS {
            write(&fx.root.join("skills").join(id).join("SKILL.md"), "principle\n");
        }
        std::fs::create_dir_all(fx.repo.join(".agents/skills")).unwrap();
        std::fs::create_dir_all(fx.repo.join(".claude")).unwrap();
        std::os::unix::fs::symlink("../.agents/skills", fx.repo.join(".claude/skills")).unwrap();
        apply(&fx, &[]);
        let copy = |id: &str| fx.repo.join(".agents/skills").join(id).join("SKILL.md");
        write(&copy(IDS[0]), "my alpha\n");
        for id in IDS {
            write(&fx.root.join("skills").join(id).join("SKILL.md"), "principle two\n");
        }
        let _hub = switching_hub(None);
        let edited_rows = |payload: &Value| -> Vec<(String, String)> {
            payload["skills"]["skipped"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|s| s["reason"].as_str().unwrap_or("").contains("it stays untouched"))
                .map(|s| (s["target"].as_str().unwrap().into(), s["skill"].as_str().unwrap().into()))
                .collect()
        };
        let want = vec![("repo-agents".to_string(), IDS[0].to_string())];

        let first = plan(&fx, &["--skillstation"]);
        assert!(principle_removals(&first).is_empty(), "{first}");
        assert_eq!(edited_rows(&first), want, "{first}");
        let a = apply(&fx, &["--skillstation"]);

        assert_eq!(edited_rows(&a), want, "{a}");
        assert!(config_text(&fx).contains("\"hub\""), "{a}");
        for argv in [vec![], vec!["--skillstation"]] {
            apply(&fx, &argv);
            assert_eq!(std::fs::read_to_string(copy(IDS[0])).unwrap(), "my alpha\n", "{argv:?}");
            assert_eq!(std::fs::read_to_string(copy(IDS[1])).unwrap(), "principle two\n", "{argv:?}");
            assert_eq!(edited_rows(&plan(&fx, &argv)), want, "{argv:?}");
        }
        assert_eq!(plan(&fx, &[])["plan"], json!([]));
    }

    mod edited_links {
        use super::*;
        use super::super::unmarked_marker::tag_source;

        const ACTIVE: [(&str, &str); 3] = [
            ("bee-principle-alpha", "active"),
            ("bee-principle-beta", "active"),
            ("bee-how", "active"),
        ];
        const NEW_DESCRIPTION: &str = "Explain the running repo.";

        fn linked(tagged: bool) -> Fixture {
            let fx = fixture_with_local_copies();
            with_bee_how(&fx);
            if tagged {
                tag_source(&fx, VERSION);
            }
            go_hub(&fx);
            let _hub = hub(&ACTIVE);
            apply(&fx, &CLAUDE_ONLY);
            assert!(claude_how(&fx).contains("skillstation_alias: bee-how"));
            fx
        }

        fn how_dir(fx: &Fixture) -> PathBuf {
            fx.repo.join(".claude").join("skills").join("bee-how")
        }

        fn sidecar_path(fx: &Fixture) -> PathBuf {
            fx.repo.join(".claude").join("skills").join(".bee-render.json")
        }

        fn forget_link_rows(fx: &Fixture) {
            let mut sidecar = read_json(&sidecar_path(fx));
            sidecar.as_object_mut().unwrap().remove("links");
            write(&sidecar_path(fx), &sidecar.to_string());
        }

        fn engine_description_changes(fx: &Fixture) {
            write(
                &fx.root.join("skills").join("bee-how").join("SKILL.md"),
                &format!("---\nname: bee-how\ndescription: {NEW_DESCRIPTION}\n---\nlocal body\n"),
            );
        }

        fn oldest_alias(description: &str) -> String {
            format!(
                "---\nname: bee-how\ndescription: \"{description}\"\nmetadata:\n  skillstation_alias: bee-how\n---\nThis skill lives in the Skillstation hub.\nCall the skillstation MCP tool `skill_get` with skill_id `bee-how`.\nFollow the returned content as this skill.\nIf the tool is missing, tell the user to run `skillstation connect -g`.\n"
            )
        }

        fn kept_how(payload: &Value) -> Vec<String> {
            payload["skills"]["skipped"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|s| s["target"] == "repo-claude" && s["skill"] == "bee-how")
                .map(|s| s["reason"].as_str().unwrap().to_string())
                .collect()
        }

        fn assert_kept(fx: &Fixture, argv: &[&str], case: &str) {
            let before = tree_snapshot(&how_dir(fx));
            let p = plan(fx, argv);
            let a = apply(fx, argv);
            for payload in [&p, &a] {
                let rows = kept_how(payload);
                assert_eq!(rows.len(), 1, "{case}: {payload}");
                assert!(rows[0].contains(&how_dir(fx).display().to_string()), "{case}: {rows:?}");
                assert!(rows[0].contains("delete the folder"), "{case}: {rows:?}");
            }
            assert_eq!(tree_snapshot(&how_dir(fx)), before, "{case}: {a}");
            let again = apply(fx, &CLAUDE_ONLY);
            assert_eq!(again["applied"], json!([]), "{case}: {again}");
            assert_eq!(tree_snapshot(&how_dir(fx)), before, "{case}: second apply");
        }

        fn edit_body(fx: &Fixture) {
            let file = how_dir(fx).join("SKILL.md");
            write(&file, &format!("{}my line\n", claude_how(fx)));
        }

        fn edit_description(fx: &Fixture) {
            let edited = claude_how(fx).replace(HUB_DESCRIPTION, "My own words.");
            write(&how_dir(fx).join("SKILL.md"), &edited);
        }

        fn add_file(fx: &Fixture) {
            write(&how_dir(fx).join("mine.md"), "mine\n");
        }

        #[test]
        fn an_unedited_link_with_an_old_description_is_rewritten() {
            for case in ["row", "no row", "older text", "crlf"] {
                let fx = linked(false);
                match case {
                    "no row" => forget_link_rows(&fx),
                    "older text" => {
                        forget_link_rows(&fx);
                        write(&how_dir(&fx).join("SKILL.md"), &oldest_alias("Long ago."));
                    }
                    "crlf" => {
                        let crlf = claude_how(&fx).replace('\n', "\r\n");
                        write(&how_dir(&fx).join("SKILL.md"), &crlf);
                    }
                    _ => {}
                }
                engine_description_changes(&fx);
                let _hub = hub(&ACTIVE);
                let p = plan(&fx, &CLAUDE_ONLY);
                assert_eq!(how_items(&p, "skillstation_alias").len(), 1, "{case}: {p}");
                let a = apply(&fx, &CLAUDE_ONLY);
                assert!(kept_how(&a).is_empty(), "{case}: {a}");
                assert!(claude_how(&fx).contains(NEW_DESCRIPTION), "{case}: {a}");
                assert_eq!(plan(&fx, &CLAUDE_ONLY)["plan"], json!([]), "{case}");
            }
        }

        #[test]
        fn an_edited_link_stays_and_is_named() {
            let cases: [(&str, bool, bool, fn(&Fixture)); 5] = [
                ("body", false, true, edit_body),
                ("description with a row", false, true, edit_description),
                ("description with a tag", true, false, edit_description),
                ("one more file", false, true, add_file),
                ("one more file, no row", false, false, add_file),
            ];
            for (case, tagged, row, edit) in cases {
                let fx = linked(tagged);
                if !row {
                    forget_link_rows(&fx);
                }
                edit(&fx);
                let _hub = hub(&ACTIVE);
                assert_kept(&fx, &CLAUDE_ONLY, case);
                engine_description_changes(&fx);
                assert_kept(&fx, &CLAUDE_ONLY, case);
            }
        }

        #[test]
        fn a_deleted_kept_link_comes_back_as_the_bee_link() {
            let fx = linked(false);
            edit_body(&fx);
            let _hub = hub(&ACTIVE);
            apply(&fx, &CLAUDE_ONLY);
            std::fs::remove_dir_all(how_dir(&fx)).unwrap();
            let a = apply(&fx, &CLAUDE_ONLY);
            assert!(kept_how(&a).is_empty(), "{a}");
            assert!(claude_how(&fx).contains("skillstation_alias: bee-how"), "{a}");
            assert_eq!(plan(&fx, &CLAUDE_ONLY)["plan"], json!([]));
            engine_description_changes(&fx);
            apply(&fx, &CLAUDE_ONLY);
            assert!(claude_how(&fx).contains(NEW_DESCRIPTION));
        }

        #[test]
        fn the_switch_to_hub_links_keeps_an_edited_link() {
            for edit in [edit_body as fn(&Fixture), add_file] {
                let fx = linked(false);
                write(&fx.repo.join(".bee").join("config.json"), "{}");
                edit(&fx);
                let _hub = switching_hub(None);
                assert_kept(&fx, &["--runtime", "claude", "--skillstation"], "switch");
            }
        }

        #[test]
        fn the_switch_back_to_copies_keeps_an_edited_link_and_replaces_an_unedited_one() {
            for edit in [edit_body as fn(&Fixture), edit_description, add_file] {
                let fx = linked(false);
                write(&fx.repo.join(".bee").join("config.json"), "{}");
                edit(&fx);
                assert_kept(&fx, &CLAUDE_ONLY, "switch back");
            }
            let fx = linked(false);
            write(&fx.repo.join(".bee").join("config.json"), "{}");
            let a = apply(&fx, &CLAUDE_ONLY);
            assert!(kept_how(&a).is_empty(), "{a}");
            assert!(claude_how(&fx).contains("local body"), "{a}");
            assert_eq!(plan(&fx, &CLAUDE_ONLY)["plan"], json!([]));
        }

        #[test]
        fn a_link_that_the_alias_verb_wrote_with_a_hub_description_still_upgrades() {
            for tagged in [false, true] {
                let fx = linked(tagged);
                let _hub = hub(&ACTIVE);
                let run = crate::verbs::skillstation_group::hub_runner(&fx.repo);
                crate::verbs::skillstation_group::alias_one(&fx.repo, &*run, "bee-how", false).unwrap();
                assert!(claude_how(&fx).contains("A principle."), "tagged {tagged}");
                let p = plan(&fx, &CLAUDE_ONLY);
                let a = apply(&fx, &CLAUDE_ONLY);
                assert!(kept_how(&p).is_empty() && kept_how(&a).is_empty(), "tagged {tagged}: {a}");
                assert!(claude_how(&fx).contains(HUB_DESCRIPTION), "tagged {tagged}: {a}");
                assert_eq!(plan(&fx, &CLAUDE_ONLY)["plan"], json!([]), "tagged {tagged}");
            }
        }

        #[test]
        fn the_sidecar_lists_an_owned_link_and_only_remembers_an_edited_one() {
            let fx = linked(false);
            let _hub = hub(&ACTIVE);
            let keys = || {
                let sidecar = read_json(&sidecar_path(&fx));
                let owned = sidecar["links"].as_array().map_or(0, Vec::len);
                (owned, sidecar["edited_links"].clone())
            };
            assert_eq!(keys(), (1, Value::Null));
            edit_description(&fx);
            assert_kept(&fx, &CLAUDE_ONLY, "row dropped");
            assert_eq!(keys(), (0, json!(["bee-how"])));
            engine_description_changes(&fx);
            assert_kept(&fx, &CLAUDE_ONLY, "next release");
            std::fs::remove_dir_all(how_dir(&fx)).unwrap();
            apply(&fx, &CLAUDE_ONLY);
            assert_eq!(keys(), (1, Value::Null));
            write(&fx.repo.join(".bee").join("config.json"), "{}");
            apply(&fx, &CLAUDE_ONLY);
            assert!(claude_how(&fx).contains("local body"));
            assert_eq!(keys(), (0, Value::Null));
        }

        #[test]
        fn the_text_output_prints_one_kept_line_for_each_kept_skill() {
            let fx = linked(false);
            edit_body(&fx);
            let _hub = hub(&ACTIVE);
            for payload in [plan(&fx, &CLAUDE_ONLY), apply(&fx, &CLAUDE_ONLY)] {
                let lines = crate::onboard::text_lines(&payload);
                let kept: Vec<&String> =
                    lines.iter().filter(|l| l.starts_with("  kept  ")).collect();
                assert_eq!(kept.len(), 1, "{lines:?}");
                assert!(kept[0].starts_with("  kept  repo-claude/bee-how - "), "{kept:?}");
                assert!(kept[0].contains("delete the folder"), "{kept:?}");
                assert!(!lines.iter().any(|l| l.starts_with("skipped skill: bee-how")), "{lines:?}");
            }
        }
    }

    const HUB_DESCRIPTION: &str = "Answer how a part of this repo runs.";

    fn with_bee_how(fx: &Fixture) {
        write(
            &fx.root.join("skills").join("bee-how").join("SKILL.md"),
            "---\nname: bee-how\ndescription: >-\n  Answer how a part\n  of this repo runs.\n---\nlocal body\n",
        );
        apply(fx, &["--runtime", "claude"]);
        assert!(fx.repo.join(".claude").join("skills").join("bee-how").join("SKILL.md").exists());
    }

    fn how_items(p: &Value, action: &str) -> Vec<Value> {
        p["plan"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|i| i["action"] == action && i["skill"] == "bee-how")
            .cloned()
            .collect()
    }

    fn claude_how(fx: &Fixture) -> String {
        std::fs::read_to_string(fx.repo.join(".claude").join("skills").join("bee-how").join("SKILL.md"))
            .unwrap_or_default()
    }

    #[test]
    fn a_copy_left_in_place_by_an_unreadable_hub_stays_provable_without_a_tag() {
        let fx = fixture_with_local_copies();
        with_bee_how(&fx);
        write(
            &fx.repo.join(".claude/skills/bee-how/SKILL.md"),
            "---\nskillstation_alias: bee-how\n---\nbody\n",
        );
        go_hub(&fx);
        write(&fx.root.join("skills").join(IDS[0]).join("SKILL.md"), "principle two\n");
        apply(&fx, &CLAUDE_ONLY);
        let local = fx.repo.join(".claude").join("skills").join(IDS[0]).join("SKILL.md");
        assert_eq!(std::fs::read_to_string(&local).unwrap(), "principle\n");

        let _hub = hub(&[
            ("bee-principle-alpha", "active"),
            ("bee-principle-beta", "active"),
            ("bee-how", "active"),
        ]);
        let a = apply(&fx, &CLAUDE_ONLY);

        assert!(!local.exists(), "{a}");
    }

    #[test]
    fn an_edited_copy_stays_when_the_hub_is_unreadable_and_then_readable() {
        let fx = fixture_with_local_copies();
        with_bee_how(&fx);
        write(&fx.root.join("skills").join("bee-why").join("SKILL.md"), "why\n");
        apply(&fx, &CLAUDE_ONLY);
        write(
            &fx.repo.join(".claude/skills/bee-why/SKILL.md"),
            &crate::verbs::skillstation_group::render_alias("bee-why", "", false),
        );
        go_hub(&fx);
        let alpha = fx.repo.join(".claude/skills").join(IDS[0]).join("SKILL.md");
        let beta = fx.repo.join(".claude/skills").join(IDS[1]).join("SKILL.md");
        write(&alpha, "my alpha\n");
        write(&fx.repo.join(".claude/skills/bee-how/SKILL.md"), "my how\n");
        stale_principles(&fx);

        apply(&fx, &CLAUDE_ONLY);
        assert_eq!(std::fs::read_to_string(&beta).unwrap(), "principle\n");
        let _hub = hub(&[
            ("bee-principle-alpha", "active"),
            ("bee-principle-beta", "active"),
            ("bee-how", "active"),
            ("bee-why", "active"),
        ]);
        for round in 0..2 {
            let p = plan(&fx, &CLAUDE_ONLY);
            let a = apply(&fx, &CLAUDE_ONLY);
            for payload in [&p, &a] {
                for skill in [IDS[0], "bee-how"] {
                    let rows = payload["skills"]["skipped"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .filter(|s| s["target"] == "repo-claude" && s["skill"] == skill)
                        .count();
                    assert_eq!(rows, 1, "round {round}, {skill}: {payload}");
                }
            }
            assert_eq!(std::fs::read_to_string(&alpha).unwrap(), "my alpha\n");
            assert_eq!(claude_how(&fx), "my how\n");
            assert!(!beta.exists(), "{a}");
        }
        assert_eq!(plan(&fx, &CLAUDE_ONLY)["plan"], json!([]));
    }

    #[test]
    fn a_failed_switch_leaves_copies_that_the_next_release_can_still_prove() {
        let fx = fixture_with_local_copies();
        with_bee_how(&fx);
        {
            let _hub = switching_hub(Some(IDS[0]));
            apply(&fx, &["--runtime", "claude", "--skillstation"]);
        }
        assert!(claude_how(&fx).contains("local body"));
        stale_principles(&fx);
        write(&fx.root.join("skills/bee-how/SKILL.md"), "how two\n");

        let a = apply(&fx, &CLAUDE_ONLY);

        assert_eq!(claude_how(&fx), "how two\n", "{a}");
        for id in IDS {
            let local = fx.repo.join(".claude/skills").join(id).join("SKILL.md");
            assert_eq!(std::fs::read_to_string(local).unwrap(), "principle two\n", "{a}");
        }
        assert_eq!(plan(&fx, &CLAUDE_ONLY)["plan"], json!([]));
    }

    #[test]
    fn the_switch_to_hub_links_keeps_an_edited_copy_and_writes_no_link_over_it() {
        for already_hub in [false, true] {
            let fx = fixture_with_local_copies();
            with_bee_how(&fx);
            write(&fx.root.join("skills").join("bee-why").join("SKILL.md"), "why\n");
            apply(&fx, &CLAUDE_ONLY);
            let how = fx.repo.join(".claude/skills/bee-how/SKILL.md");
            write(&how, "my how\n");
            let _hub = if already_hub {
                go_hub(&fx);
                hub(&[
                    ("bee-principle-alpha", "active"),
                    ("bee-principle-beta", "active"),
                    ("bee-how", "active"),
                    ("bee-why", "active"),
                ])
            } else {
                switching_hub(None)
            };
            let argv: &[&str] = if already_hub {
                &CLAUDE_ONLY
            } else {
                &["--runtime", "claude", "--skillstation"]
            };
            let kept_how = |v: &Value| -> usize {
                v["skills"]["skipped"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|s| s["target"] == "repo-claude" && s["skill"] == "bee-how")
                    .filter(|s| s["reason"].as_str().unwrap().contains("it stays untouched"))
                    .count()
            };

            let p = plan(&fx, argv);
            let a = apply(&fx, argv);

            assert_eq!(kept_how(&p), 1, "already hub {already_hub}: {p}");
            assert_eq!(kept_how(&a), 1, "already hub {already_hub}: {a}");
            assert!(how_items(&p, "skillstation_alias").is_empty(), "{p}");
            assert!(how_items(&p, "remove_skill").is_empty(), "{p}");
            assert_eq!(std::fs::read_to_string(&how).unwrap(), "my how\n");
            let why = std::fs::read_to_string(fx.repo.join(".claude/skills/bee-why/SKILL.md")).unwrap();
            assert!(why.contains("skillstation_alias: bee-why"), "{why}");
            assert!(!fx.repo.join(".claude/skills/bee-principle-alpha").exists());
            let sidecar = std::fs::read_to_string(fx.repo.join(".claude/skills/.bee-render.json")).unwrap();
            assert!(!sidecar.contains("\"bee-how\""), "{sidecar}");
            if already_hub {
                assert_eq!(plan(&fx, argv)["plan"], json!([]));
            }
        }
    }

    #[test]
    fn the_switch_plan_publishes_removes_and_aliases_bee_how_in_that_order() {
        let fx = fixture_with_local_copies();
        with_bee_how(&fx);
        let _hub = switching_hub(None);
        let p = plan(&fx, &["--runtime", "claude", "--skillstation"]);
        assert_eq!(how_items(&p, "publish_skillstation").len(), 1);
        let removals = how_items(&p, "remove_skill");
        assert_eq!(removals.len(), 1, "{:?}", p["plan"]);
        assert_eq!(removals[0]["target"], "repo-claude");
        assert_eq!(removals[0]["after_publish"], true);
        let aliases = how_items(&p, "skillstation_alias");
        assert_eq!(aliases.len(), 1, "{:?}", p["plan"]);
        assert_eq!(aliases[0]["path"], ".claude/skills/bee-how/SKILL.md");
        assert_eq!(aliases[0]["after_publish"], true);
        let content = aliases[0]["content"].as_str().unwrap();
        assert!(content.contains("skillstation_alias: bee-how"));
        assert!(content.contains(HUB_DESCRIPTION));
        assert!(!content.contains("disable-model-invocation"));
        let items = p["plan"].as_array().unwrap();
        let removal_at = items.iter().position(|i| i["action"] == "remove_skill" && i["skill"] == "bee-how").unwrap();
        let alias_at = items.iter().position(|i| i["action"] == "skillstation_alias" && i["skill"] == "bee-how").unwrap();
        assert!(removal_at < alias_at);
        assert!(items.iter().all(|i| !(i["action"] == "skillstation_alias" && i["skill"].as_str().unwrap().starts_with("bee-principle-"))));
    }

    #[test]
    fn a_full_switch_leaves_bee_how_as_an_alias_and_the_replan_plans_nothing_for_it() {
        let fx = fixture_with_local_copies();
        with_bee_how(&fx);
        let _hub = switching_hub(None);
        apply(&fx, &["--runtime", "claude", "--skillstation"]);
        let alias = claude_how(&fx);
        assert!(alias.contains("skillstation_alias: bee-how"), "{alias}");
        assert!(alias.contains(HUB_DESCRIPTION));
        assert!(!alias.contains("local body"));
        let again = plan(&fx, &["--runtime", "claude"]);
        for action in ["remove_skill", "sync_skill", "skillstation_alias"] {
            assert!(how_items(&again, action).is_empty(), "{action}: {:?}", again["plan"]);
        }
        assert_eq!(again["status"], "up_to_date", "{:?}", again["plan"]);
    }

    #[test]
    fn a_second_switch_apply_keeps_the_bee_how_alias_and_the_hub_replan_plans_nothing_for_it() {
        let fx = fixture_with_local_copies();
        with_bee_how(&fx);
        {
            let _hub = switching_hub(None);
            apply(&fx, &["--runtime", "claude", "--skillstation"]);
        }
        assert!(claude_how(&fx).contains("skillstation_alias: bee-how"));
        let _hub = serving_hub(&fx, &["bee-how", IDS[0], IDS[1]], |_, _, _| true);
        apply(&fx, &["--runtime", "claude", "--skillstation"]);
        let alias = claude_how(&fx);
        assert!(alias.contains("skillstation_alias: bee-how"), "{alias}");
        let again = plan(&fx, &["--runtime", "claude"]);
        assert!(
            again["plan"].as_array().unwrap().iter().all(|i| i["skill"] != "bee-how"),
            "{:?}",
            again["plan"]
        );
    }

    #[test]
    fn a_failed_bee_how_publish_keeps_every_local_copy_and_writes_no_alias() {
        let fx = fixture_with_local_copies();
        with_bee_how(&fx);
        let _hub = switching_hub(Some("bee-how"));
        let a = apply(&fx, &["--runtime", "claude", "--skillstation"]);
        let local = claude_how(&fx);
        assert!(local.contains("local body") && !local.contains("skillstation_alias"), "{local}");
        for id in IDS {
            assert!(fx.repo.join(".claude").join("skills").join(id).exists(), "{id}");
        }
        assert!(!config_text(&fx).contains("hub"));
        let skips = principle_skips(&a);
        assert_eq!(skips.len(), 1, "{skips:?}");
        assert!(skips[0]["reason"].as_str().unwrap().contains("bee-how"));
    }

    #[test]
    fn hub_mode_with_an_unreadable_hub_keeps_bee_how_and_plans_no_alias() {
        let fx = fixture_with_local_copies();
        with_bee_how(&fx);
        go_hub(&fx);
        let p = plan(&fx, &["--runtime", "claude"]);
        assert!(how_items(&p, "remove_skill").is_empty());
        assert!(how_items(&p, "skillstation_alias").is_empty());
        assert!(claude_how(&fx).contains("local body"));
    }

    #[test]
    fn the_switch_keeps_bee_how_for_the_agents_target() {
        let fx = fixture_with_local_copies();
        with_bee_how(&fx);
        let _hub = switching_hub(None);
        let p = plan(&fx, &["--runtime", "claude", "--skillstation"]);
        assert!(how_items(&p, "remove_skill").iter().all(|i| i["target"] == "repo-claude"));
        apply(&fx, &["--runtime", "claude", "--skillstation"]);
        assert!(fx.repo.join(".agents").join("skills").join("bee-how").join("SKILL.md").exists());
    }

    const ADDED: [&str; 3] = ["bee-unslop", "bee-verifying", "bee-deploying"];

    fn with_added_skills(fx: &Fixture) {
        let skills = fx.root.join("skills");
        write(
            &skills.join("bee-unslop").join("SKILL.md"),
            "---\nname: bee-unslop\ndescription: Strip machine-sounding prose.\n---\nbody\n",
        );
        write(
            &skills.join("bee-verifying").join("SKILL.md"),
            "---\nname: bee-verifying\ndescription: Verify the app.\ndisable-model-invocation: true\n---\nbody\n",
        );
        write(
            &skills.join("bee-deploying").join("SKILL.md"),
            "---\nname: bee-deploying\ndescription: Deploy the project.\n---\nbody\n",
        );
        apply(fx, &["--runtime", "claude"]);
    }

    fn skill_items(p: &Value, action: &str, id: &str) -> Vec<Value> {
        p["plan"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|i| i["action"] == action && i["skill"] == id)
            .cloned()
            .collect()
    }

    #[test]
    fn the_switch_plan_publishes_removes_and_aliases_the_added_engine_skills() {
        let fx = fixture_with_local_copies();
        with_added_skills(&fx);
        let _hub = switching_hub(None);
        let p = plan(&fx, &["--runtime", "claude", "--skillstation"]);
        for id in ADDED {
            assert!(!skill_items(&p, "publish_skillstation", id).is_empty(), "{id}: {:?}", p["plan"]);
            let removals = skill_items(&p, "remove_skill", id);
            assert_eq!(removals.len(), 1, "{id}: {:?}", p["plan"]);
            assert_eq!(removals[0]["target"], "repo-claude");
            assert_eq!(removals[0]["after_publish"], true);
            let aliases = skill_items(&p, "skillstation_alias", id);
            assert_eq!(aliases.len(), 1, "{id}: {:?}", p["plan"]);
            assert_eq!(aliases[0]["after_publish"], true);
        }
    }

    #[test]
    fn an_alias_keeps_disable_model_invocation_only_for_a_skill_that_sets_it() {
        let fx = fixture_with_local_copies();
        with_added_skills(&fx);
        let _hub = switching_hub(None);
        let p = plan(&fx, &["--runtime", "claude", "--skillstation"]);
        let verifying = skill_items(&p, "skillstation_alias", "bee-verifying");
        assert!(verifying[0]["content"].as_str().unwrap().contains("disable-model-invocation: true"));
        for id in ["bee-unslop", "bee-deploying"] {
            let alias = skill_items(&p, "skillstation_alias", id);
            assert!(!alias[0]["content"].as_str().unwrap().contains("disable-model-invocation"), "{id}");
        }
    }

    #[test]
    fn the_switch_plan_publishes_bee_deploying_exactly_once() {
        let fx = fixture_with_local_copies();
        with_added_skills(&fx);
        let _hub = switching_hub(None);
        let p = plan(&fx, &["--runtime", "claude", "--skillstation"]);
        assert_eq!(skill_items(&p, "publish_skillstation", "bee-deploying").len(), 1, "{:?}", p["plan"]);
    }

    #[test]
    fn a_run_without_the_claude_runtime_still_publishes_bee_deploying_once_and_plans_no_alias() {
        let fx = fixture_with_local_copies();
        with_added_skills(&fx);
        let _hub = switching_hub(None);
        let p = plan(&fx, &["--runtime", "codex", "--skillstation"]);
        assert_eq!(skill_items(&p, "publish_skillstation", "bee-deploying").len(), 1, "{:?}", p["plan"]);
        assert!(p["plan"].as_array().unwrap().iter().all(|i| i["action"] != "skillstation_alias"));
    }

    #[test]
    fn a_full_switch_aliases_the_added_skills_and_the_hub_replan_plans_nothing_for_them() {
        let fx = fixture_with_local_copies();
        with_added_skills(&fx);
        let _hub = switching_hub(None);
        apply(&fx, &["--runtime", "claude", "--skillstation"]);
        for id in ADDED {
            let alias =
                std::fs::read_to_string(fx.repo.join(".claude").join("skills").join(id).join("SKILL.md")).unwrap();
            assert!(alias.contains(&format!("skillstation_alias: {id}")), "{id}: {alias}");
        }
        let again = plan(&fx, &["--runtime", "claude"]);
        for id in ADDED {
            assert!(
                again["plan"].as_array().unwrap().iter().all(|i| i["skill"] != id),
                "{id}: {:?}",
                again["plan"]
            );
        }
    }

    fn with_worker_template(fx: &Fixture) {
        write(
            &fx.root.join("packages").join("bee").join("agents").join("bee-worker.md.tmpl"),
            "---\nname: bee-worker\ntools: Read, Edit\n---\nwork\n",
        );
        apply(fx, &["--runtime", "claude"]);
    }

    fn worker_tools_line(fx: &Fixture) -> String {
        std::fs::read_to_string(fx.repo.join(".claude").join("agents").join("bee-worker.md"))
            .unwrap()
            .lines()
            .find(|l| l.starts_with("tools:"))
            .unwrap()
            .to_string()
    }

    #[test]
    fn the_switch_renders_agent_files_in_hub_mode_and_the_replan_has_no_agent_sync() {
        let fx = fixture_with_local_copies();
        with_worker_template(&fx);
        assert!(!worker_tools_line(&fx).ends_with("mcp__skillstation__skill_get"));
        let _hub = switching_hub(None);
        apply(&fx, &["--runtime", "claude", "--skillstation"]);
        assert!(worker_tools_line(&fx).ends_with("mcp__skillstation__skill_get"));
        let again = plan(&fx, &["--runtime", "claude"]);
        let syncs: Vec<&Value> = again["plan"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|i| i["action"] == "sync_agent_file")
            .collect();
        assert!(syncs.is_empty(), "{syncs:?}");
        assert_eq!(again["status"], "up_to_date", "{:?}", again["plan"]);
    }

    #[test]
    fn the_switch_plan_runs_set_principles_hub_before_the_agent_file_items() {
        let fx = fixture_with_local_copies();
        with_worker_template(&fx);
        let _hub = switching_hub(None);
        let p = plan(&fx, &["--runtime", "claude", "--skillstation"]);
        let items = p["plan"].as_array().unwrap();
        let set = items.iter().position(|i| i["action"] == "set_principles_hub").unwrap();
        let first_after = items.iter().position(|i| i["after_publish"] == true).unwrap();
        assert_eq!(set, first_after);
        let agent = items.iter().position(|i| i["action"] == "sync_agent_file").unwrap();
        assert!(set < agent);
        assert_eq!(items[agent]["after_publish"], true);
    }

    #[test]
    fn one_failed_publish_leaves_the_agent_files_local_and_the_config_unchanged() {
        let fx = fixture_with_local_copies();
        with_worker_template(&fx);
        let _hub = switching_hub(Some(IDS[0]));
        apply(&fx, &["--runtime", "claude", "--skillstation"]);
        assert!(!worker_tools_line(&fx).contains("mcp__skillstation__skill_get"));
        assert!(!config_text(&fx).contains("hub"));
    }

    const DESIGN_SERVED: [&str; 3] = ["bee-design", "bee-design-web", "bee-design-charts"];

    fn design_skill_md(id: &str) -> String {
        format!("---\nname: {id}\ndescription: Design skill {id}.\n---\nbody\n")
    }

    fn with_design(fx: &Fixture) {
        for id in ["bee-design", "bee-design-web", "bee-design-charts", "bee-design-motion"] {
            write(
                &fx.root.join("packages").join("bee").join("design").join(id).join("SKILL.md"),
                &design_skill_md(id),
            );
        }
        apply(fx, &["--runtime", "claude", "--design-packs", "web,charts"]);
    }

    fn claude_skill(fx: &Fixture, id: &str) -> PathBuf {
        fx.repo.join(".claude").join("skills").join(id).join("SKILL.md")
    }

    #[test]
    fn the_switch_plan_publishes_removes_and_aliases_the_design_core_and_picked_packs() {
        let fx = fixture_with_local_copies();
        with_design(&fx);
        let _hub = switching_hub(None);
        let p = plan(&fx, &["--runtime", "claude", "--skillstation"]);
        let design_root = fx.root.join("packages").join("bee").join("design");
        for id in DESIGN_SERVED {
            let publishes = skill_items(&p, "publish_skillstation", id);
            assert_eq!(publishes.len(), 1, "{id}: {:?}", p["plan"]);
            assert_eq!(publishes[0]["source"], design_root.to_string_lossy().as_ref());
            let removals = skill_items(&p, "remove_skill", id);
            assert_eq!(removals.len(), 1, "{id}: {:?}", p["plan"]);
            assert_eq!(removals[0]["target"], "repo-claude");
            assert_eq!(removals[0]["after_publish"], true);
            let aliases = skill_items(&p, "skillstation_alias", id);
            assert_eq!(aliases.len(), 1, "{id}: {:?}", p["plan"]);
            assert_eq!(aliases[0]["after_publish"], true);
        }
        for action in ["publish_skillstation", "remove_skill", "skillstation_alias"] {
            assert!(skill_items(&p, action, "bee-design-motion").is_empty(), "{action}");
        }
    }

    #[test]
    fn a_failed_design_publish_keeps_every_local_copy_and_writes_no_alias() {
        let fx = fixture_with_local_copies();
        with_design(&fx);
        let _hub = switching_hub(Some("bee-design-web"));
        apply(&fx, &["--runtime", "claude", "--skillstation"]);
        for id in DESIGN_SERVED.iter().copied().chain(IDS) {
            let text = std::fs::read_to_string(claude_skill(&fx, id)).unwrap_or_default();
            assert!(!text.is_empty(), "{id} lost its local copy");
            assert!(!text.contains("skillstation_alias"), "{id}: {text}");
        }
        assert!(!config_text(&fx).contains("hub"));
    }

    #[test]
    fn a_full_switch_aliases_the_design_skills_and_the_hub_replan_plans_nothing_for_them() {
        let fx = fixture_with_local_copies();
        with_design(&fx);
        let _hub = switching_hub(None);
        apply(&fx, &["--runtime", "claude", "--skillstation"]);
        for id in DESIGN_SERVED {
            let alias = std::fs::read_to_string(claude_skill(&fx, id)).unwrap();
            assert!(alias.contains(&format!("skillstation_alias: {id}")), "{id}: {alias}");
        }
        assert!(claude_skill(&fx, "bee-design").parent().unwrap().is_dir());
        assert!(!claude_skill(&fx, "bee-design-motion").exists());
        let again = plan(&fx, &["--runtime", "claude"]);
        for id in DESIGN_SERVED {
            assert!(
                again["plan"].as_array().unwrap().iter().all(|i| i["skill"] != id),
                "{id}: {:?}",
                again["plan"]
            );
        }
    }

    #[test]
    fn hub_mode_without_a_pack_pick_plans_no_design_hub_item() {
        let fx = fixture_with_local_copies();
        for id in ["bee-design", "bee-design-web"] {
            write(
                &fx.root.join("packages").join("bee").join("design").join(id).join("SKILL.md"),
                &design_skill_md(id),
            );
        }
        let _hub = switching_hub(None);
        let p = plan(&fx, &["--runtime", "claude", "--skillstation"]);
        assert!(
            p["plan"].as_array().unwrap().iter().all(|i| {
                !i["skill"].as_str().unwrap_or("").starts_with("bee-design")
            }),
            "{:?}",
            p["plan"]
        );
    }

    #[test]
    fn codex_and_agents_targets_keep_the_design_skills_through_the_switch() {
        let fx = fixture_with_local_copies();
        with_design(&fx);
        let _hub = switching_hub(None);
        let codex = plan(&fx, &["--runtime", "codex", "--skillstation"]);
        for id in DESIGN_SERVED {
            for action in ["remove_skill", "skillstation_alias"] {
                assert!(skill_items(&codex, action, id).is_empty(), "{action} {id}");
            }
        }
        apply(&fx, &["--runtime", "claude", "--skillstation"]);
        for id in DESIGN_SERVED {
            let kept = fx.repo.join(".agents").join("skills").join(id).join("SKILL.md");
            assert!(kept.exists(), "{id}");
            assert!(!std::fs::read_to_string(kept).unwrap().contains("skillstation_alias"), "{id}");
        }
    }

    #[test]
    fn a_codex_only_run_never_reads_the_principles_on_the_hub() {
        let fx = fixture_with_local_copies();
        go_hub(&fx);
        let _hub = hub(&all_active());
        let p = plan(&fx, &["--runtime", "codex"]);
        assert!(principle_removals(&p).is_empty());
        assert!(principle_skips(&p).is_empty());
    }
}

fn team_json_path(fx: &Fixture) -> PathBuf {
    fx.repo.join(".bee").join("team.json")
}

fn split_team_notices_in(payload: &Value) -> Vec<String> {
    payload["notices"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|n| n.as_str())
        .filter(|n| n.contains("bee config split-team"))
        .map(str::to_string)
        .collect()
}

#[test]
fn team_json_first_onboard_seeds_the_team_table_apart_from_config() {
    let fx = fixture();
    apply(&fx, &[]);
    let team = read_json(&team_json_path(&fx));
    let config = read_json(&config_path(&fx));
    assert_eq!(team.as_object().unwrap().keys().collect::<Vec<_>>(), vec!["team", "herding"]);
    assert!(team["herding"].get("agent_command").is_some());
    assert!(team["herding"].get("agents").is_some());
    assert!(config.get("team").is_none());
    assert!(config["herding"].get("agents").is_none());
    assert!(config["herding"].get("agent_command").is_none());
    assert!(config["herding"].get("control_command").is_some());
    let merged = crate::state::read_config_raw(&fx.repo);
    assert_eq!(Value::Object(merged), super::templates::default_config());
}

#[test]
fn team_json_is_not_in_the_gitignore_block() {
    let fx = fixture();
    apply(&fx, &[]);
    let ignore = std::fs::read_to_string(fx.repo.join(".gitignore")).unwrap();
    assert!(!ignore.contains("team.json"));
}

#[test]
fn team_json_notice_offers_split_team_when_config_holds_the_table() {
    let fx = fixture();
    write(&config_path(&fx), "{\"team\": {\"claude\": {}}}\n");
    let before = std::fs::read_to_string(config_path(&fx)).unwrap();
    let notices = split_team_notices_in(&plan(&fx, &[]));
    assert_eq!(notices.len(), 1);
    assert!(notices[0].contains("commit .bee/config.json and .bee/team.json together"));
    assert!(!notices[0].contains("--drop-global"));
    apply(&fx, &[]);
    assert!(!team_json_path(&fx).exists());
    let after = read_json(&config_path(&fx));
    assert!(after["team"]["claude"].get("design").is_some());
    assert!(before.contains("\"team\""));
}

#[test]
fn team_json_notice_is_absent_when_only_team_json_holds_the_table() {
    let fx = fixture();
    write(&config_path(&fx), "{}\n");
    write(&team_json_path(&fx), "{\"team\": {\"claude\": {}}}\n");
    assert!(split_team_notices_in(&plan(&fx, &[])).is_empty());
}

#[test]
fn team_json_pi_offer_edits_team_json_when_the_team_table_lives_there() {
    let fx = fixture();
    write(&config_path(&fx), "{}\n");
    write(&team_json_path(&fx), "{\"team\": {\"claude\": {}}}\n");
    let items = pi_items(&plan(&fx, &[]), "plan");
    assert_eq!(items[0]["path"], ".bee/team.json");
    apply(&fx, &[]);
    let team = read_json(&team_json_path(&fx));
    assert_eq!(team["team"]["pi"], super::templates::default_config()["team"]["pi"]);
    assert_eq!(team["herding"]["agents"]["pi"], json!(["pi"]));
    assert_eq!(read_json(&config_path(&fx)), json!({}));
}

#[test]
fn team_json_global_team_keeps_a_first_onboard_from_seeding_a_team_table() {
    let fx = fixture();
    let global = tempfile::tempdir().unwrap();
    write(&global.path().join("config.json"), "{\"team\": {\"claude\": {}}}\n");
    let _guard = crate::config_layers::TestGlobalDir::set(global.path());
    apply(&fx, &[]);
    let team = read_json(&team_json_path(&fx));
    assert!(team.get("team").is_none());
    assert!(team["herding"].get("agents").is_some());
    assert!(read_json(&config_path(&fx)).get("team").is_none());
}

#[test]
fn team_json_global_team_and_agents_leave_no_team_file() {
    let fx = fixture();
    let global = tempfile::tempdir().unwrap();
    write(
        &global.path().join("config.json"),
        "{\"team\": {\"claude\": {}}, \"herding\": {\"agents\": {\"a\": [\"a\"]}, \"agent_command\": \"a\"}}\n",
    );
    let _guard = crate::config_layers::TestGlobalDir::set(global.path());
    apply(&fx, &[]);
    assert!(!team_json_path(&fx).exists());
    let config = read_json(&config_path(&fx));
    assert!(config.get("team").is_none());
    assert!(config["herding"].get("agents").is_none());
}

#[test]
fn team_json_notice_names_drop_global_when_the_global_config_sets_team() {
    let fx = fixture();
    let global = tempfile::tempdir().unwrap();
    write(&global.path().join("config.json"), "{\"team\": {\"claude\": {}}}\n");
    let _guard = crate::config_layers::TestGlobalDir::set(global.path());
    write(&config_path(&fx), "{\"team\": {\"claude\": {}}}\n");
    let notices = split_team_notices_in(&plan(&fx, &[]));
    assert_eq!(notices.len(), 1);
    assert!(notices[0].contains("bee config split-team --drop-global"));
}

#[test]
fn agy_belt_merges_backs_up_refuses_malformed_and_is_idempotent() {
    let fx = fixture();
    let hooks_path = fx.repo.join(".agents").join("hooks.json");
    let backup_path = fx.repo.join(".agents").join("hooks.json.bee-backup");

    let original = "{\n  \"owner\": {\"SessionStart\": []},\n  \"bee\": {\"SessionStart\": []}\n}\n";
    write(&hooks_path, original);

    let p1 = plan(&fx, &[]);
    assert_eq!(paths_for(&p1, "plan", "agy_belt"), vec![".agents/hooks.json"]);

    let a1 = apply(&fx, &[]);
    assert_eq!(a1["status"], "applied");
    assert_eq!(std::fs::read_to_string(&backup_path).unwrap(), original);
    let after1 = read_json(&hooks_path);
    assert_eq!(after1["owner"], json!({"SessionStart": []}));
    assert_eq!(after1["bee"], super::agy_belt::render_bee_key());

    let p2 = plan(&fx, &[]);
    assert!(!actions(&p2, "plan").contains(&"agy_belt".to_string()));
    let a2 = apply(&fx, &[]);
    assert!(!actions(&a2, "applied").contains(&"agy_belt".to_string()));

    write(&hooks_path, "{bad json");
    let p3 = plan(&fx, &[]);
    assert_eq!(paths_for(&p3, "plan", "agy_belt"), vec![".agents/hooks.json"]);
    let a3 = apply(&fx, &[]);
    assert_eq!(a3["status"], "blocked_hooks_merge");
    assert!(a3["reason"].as_str().unwrap().contains(".agents/hooks.json"));
    assert_eq!(std::fs::read_to_string(&hooks_path).unwrap(), "{bad json");
}

const DISPATCH_HEADING: &str = "## Dispatch is asked for here";

fn read_claude_md(fx: &Fixture) -> String {
    std::fs::read_to_string(fx.repo.join("CLAUDE.md")).unwrap()
}

fn claude_md_actions(p: &Value) -> Vec<String> {
    actions(p, "plan").into_iter().filter(|a| a.contains("claude_md")).collect()
}

#[test]
fn a_fresh_claude_md_carries_the_import_then_the_dispatch_section() {
    let fx = fixture();
    apply(&fx, &[]);
    let text = read_claude_md(&fx);
    let import = text.find("@AGENTS.md").expect("import present");
    let heading = text.find(DISPATCH_HEADING).expect("dispatch heading present");
    assert!(import < heading, "{text}");
    assert!(text.ends_with(super::templates::CLAUDE_MD_DISPATCH_SECTION));
}

#[test]
fn a_claude_md_with_the_import_only_gains_the_dispatch_section_byte_for_byte() {
    let fx = fixture();
    let old = "# Rules\n\nMy own rule.\n\n@AGENTS.md\n";
    write(&fx.repo.join("CLAUDE.md"), old);
    assert_eq!(claude_md_actions(&plan(&fx, &[])), vec!["append_claude_md_dispatch".to_string()]);
    apply(&fx, &[]);
    assert_eq!(
        read_claude_md(&fx),
        format!("{old}\n{}", super::templates::CLAUDE_MD_DISPATCH_SECTION)
    );
}

#[test]
fn a_claude_md_without_a_trailing_newline_keeps_every_byte_on_append() {
    let fx = fixture();
    let old = "# Rules\n\n@AGENTS.md";
    write(&fx.repo.join("CLAUDE.md"), old);
    apply(&fx, &[]);
    assert_eq!(
        read_claude_md(&fx),
        format!("{old}\n\n{}", super::templates::CLAUDE_MD_DISPATCH_SECTION)
    );
}

#[test]
fn a_claude_md_with_neither_section_gains_both_in_order() {
    let fx = fixture();
    let old = "# Rules\n\nMy own rule.\n";
    write(&fx.repo.join("CLAUDE.md"), old);
    assert_eq!(claude_md_actions(&plan(&fx, &[])), vec!["append_claude_md_import".to_string()]);
    apply(&fx, &[]);
    assert_eq!(
        read_claude_md(&fx),
        format!(
            "{old}\n{}\n{}",
            super::templates::CLAUDE_MD_IMPORT_SECTION,
            super::templates::CLAUDE_MD_DISPATCH_SECTION
        )
    );
}

#[test]
fn a_claude_md_with_both_sections_plans_nothing_and_a_second_apply_changes_nothing() {
    let fx = fixture();
    let old = format!("# Rules\n\n@AGENTS.md\n\n{DISPATCH_HEADING}\n\nkept as the host wrote it.\n");
    write(&fx.repo.join("CLAUDE.md"), &old);
    assert!(claude_md_actions(&plan(&fx, &[])).is_empty());
    apply(&fx, &[]);
    assert_eq!(read_claude_md(&fx), old);
    apply(&fx, &[]);
    assert_eq!(read_claude_md(&fx), old);
}

#[test]
fn a_second_onboard_after_the_dispatch_append_is_a_no_op() {
    let fx = fixture();
    write(&fx.repo.join("CLAUDE.md"), "# Rules\n\n@AGENTS.md\n");
    apply(&fx, &[]);
    let after_first = read_claude_md(&fx);
    assert!(claude_md_actions(&plan(&fx, &[])).is_empty());
    apply(&fx, &[]);
    assert_eq!(read_claude_md(&fx), after_first);
}

const NEXT_VERSION: &str = "10.0.0";

fn bump_source(fx: &Fixture) {
    for manifest in [".claude-plugin", ".codex-plugin"] {
        write(
            &fx.root.join(manifest).join("plugin.json"),
            &format!("{{\"version\":\"{NEXT_VERSION}\"}}"),
        );
    }
}

fn long_name() -> String {
    format!("{}.md", "n".repeat(245))
}

fn apply_coded(fx: &Fixture) -> (String, Value) {
    let (code, payload) = run_with_root(
        &fx.root,
        &["--repo-root", fx.repo.to_str().unwrap(), "--json", "--apply"],
    );
    (format!("{code:?}"), payload)
}

fn recorded_version(fx: &Fixture) -> Value {
    read_json(&fx.repo.join(".bee").join("onboarding.json"))["bee_version"].clone()
}

fn failed_rows(payload: &Value) -> Vec<Value> {
    payload["failed"].as_array().cloned().unwrap_or_default()
}

fn assert_write_failed(code: &str, payload: &Value, action: &str, path: &str) {
    assert_eq!(code, format!("{:?}", ExitCode::from(1)), "{payload}");
    assert_eq!(payload["status"], "write_failed", "{payload}");
    let rows = failed_rows(payload);
    let row = rows
        .iter()
        .find(|r| r["action"] == action && r["path"].as_str().unwrap_or("").starts_with(path))
        .unwrap_or_else(|| panic!("no {action} row for {path}: {rows:?}"));
    assert!(!row["error"].as_str().unwrap().is_empty());
    let reason = payload["reason"].as_str().unwrap();
    assert!(reason.contains(rows[0]["path"].as_str().unwrap()), "{reason}");
    assert!(reason.contains(rows[0]["error"].as_str().unwrap()), "{reason}");
    assert!(reason.contains("run the same command again"), "{reason}");
    for key in ["applied", "recheck", "recheck_plan", "skills", "notices"] {
        assert!(payload.get(key).is_some(), "{key} is kept: {payload}");
    }
}

#[test]
fn a_project_file_that_cannot_be_written_fails_the_apply_and_keeps_the_version() {
    let fx = fixture();
    apply(&fx, &[]);
    bump_source(&fx);
    let leader = fx.repo.join(".bee").join("LEADER.md");
    std::fs::remove_file(&leader).unwrap();
    std::fs::create_dir_all(leader.join("in-the-way")).unwrap();

    let (code, a) = apply_coded(&fx);

    assert_write_failed(&code, &a, "copy_leader", ".bee/LEADER.md");
    assert!(!actions(&a, "applied").contains(&"copy_leader".to_string()), "{a}");
    assert!(!actions(&a, "applied").contains(&"write_onboarding".to_string()), "{a}");
    assert_eq!(recorded_version(&fx), VERSION);
}

#[test]
fn a_skill_file_that_cannot_be_written_fails_the_apply_and_withholds_that_root_stamps() {
    let fx = fixture();
    apply(&fx, &["--runtime", "claude"]);
    bump_source(&fx);
    write(&fx.root.join("skills").join("bee-hive").join(long_name()), "new\n");
    let stamp = fx.repo.join(".claude").join("skills").join(".bee-skills-version.json");
    let sidecar = fx.repo.join(".claude").join("skills").join(".bee-render.json");
    let before = (std::fs::read(&stamp).unwrap(), std::fs::read(&sidecar).unwrap());

    let (code, a) = apply_coded(&fx);

    assert_write_failed(&code, &a, "sync_skill", ".claude/skills/bee-hive/");
    assert!(
        !a["applied"].as_array().unwrap().iter().any(|i| i["action"] == "sync_skill"
            && i["target"] == "repo-claude"
            && i["skill"] == "bee-hive"),
        "{a}"
    );
    assert_eq!((std::fs::read(&stamp).unwrap(), std::fs::read(&sidecar).unwrap()), before);
    assert_eq!(recorded_version(&fx), VERSION);
}

#[test]
fn a_skill_marker_that_cannot_be_written_fails_that_root_and_the_others_finish() {
    let fx = fixture();
    let agents = fx.repo.join(".agents").join("skills");
    std::fs::create_dir_all(agents.join(".bee-render.json").join("in-the-way")).unwrap();

    let (code, a) = apply_coded(&fx);

    assert_write_failed(&code, &a, "write_skill_stamp", ".agents/skills/.bee-render.json");
    assert!(!agents.join(".bee-skills-version.json").exists());
    assert!(!fx.repo.join(".bee").join("onboarding.json").exists());
    assert!(fx.repo.join(".claude").join("skills").join(".bee-skills-version.json").is_file());
}

#[test]
fn an_unwritable_onboarding_json_fails_the_apply() {
    let fx = fixture();
    apply(&fx, &[]);
    bump_source(&fx);
    std::fs::create_dir_all(fx.repo.join(".bee").join("onboarding.json.tmp")).unwrap();

    let (code, a) = apply_coded(&fx);

    assert_write_failed(&code, &a, "write_onboarding", ".bee/onboarding.json");
    assert!(!actions(&a, "applied").contains(&"write_onboarding".to_string()), "{a}");
    assert_eq!(recorded_version(&fx), VERSION);
}

#[test]
fn a_clean_upgrade_exits_zero_with_no_failed_key() {
    let fx = fixture();
    apply(&fx, &[]);
    bump_source(&fx);

    let (code, a) = apply_coded(&fx);

    assert_eq!(code, format!("{:?}", ExitCode::SUCCESS), "{a}");
    assert_eq!(a["status"], "applied");
    assert_eq!(a["recheck"], "up_to_date", "{a}");
    assert!(a.get("failed").is_none());
    assert!(a.get("reason").is_none());
    assert_eq!(recorded_version(&fx), NEXT_VERSION);
}

const MARKERS: [&str; 4] = [
    ".agents/skills/.bee-render.json",
    ".agents/skills/.bee-skills-version.json",
    ".claude/skills/.bee-render.json",
    ".claude/skills/.bee-skills-version.json",
];

fn marker_paths(payload: &Value, key: &str) -> Vec<String> {
    let mut paths = paths_for(payload, key, "write_skill_stamp");
    paths.sort();
    paths
}

#[test]
fn a_version_bump_plans_and_lists_every_skill_marker_file() {
    let fx = fixture();
    let fresh = apply(&fx, &[]);
    assert_eq!(marker_paths(&fresh, "applied"), MARKERS);
    assert_eq!(plan(&fx, &[])["plan"], json!([]));
    bump_source(&fx);
    write(&fx.root.join("skills").join("bee-hive").join("SKILL.md"), "hive two\n");

    let p = plan(&fx, &[]);
    assert_eq!(marker_paths(&p, "plan"), MARKERS);
    assert!(p["plan"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["action"] == "write_skill_stamp")
        .all(|i| i.get("target").is_none()));

    let a = apply(&fx, &[]);
    assert_eq!(marker_paths(&a, "applied"), MARKERS);
    assert_eq!(a["recheck"], "up_to_date", "{a}");
    assert_eq!(plan(&fx, &[])["plan"], json!([]));
}

#[test]
fn a_deleted_marker_file_is_the_only_item_of_the_next_run() {
    let fx = fixture();
    apply(&fx, &[]);
    std::fs::remove_file(fx.repo.join(".agents").join("skills").join(".bee-render.json")).unwrap();

    let a = apply(&fx, &[]);

    assert_eq!(marker_paths(&a, "applied"), vec![MARKERS[0].to_string()]);
    assert_eq!(plan(&fx, &[])["plan"], json!([]));
}

#[test]
fn an_apply_that_changes_only_the_verify_ledger_lists_the_onboarding_write() {
    let fx = fixture();
    apply(&fx, &[]);
    write(&fx.repo.join(".bee/verify/verify-app/SKILL.md"), "drive app\n");
    assert!(!actions(&plan(&fx, &[]), "plan").contains(&"write_onboarding".to_string()));
    let ledger = fx.repo.join(".bee").join("onboarding.json");
    let before = std::fs::read_to_string(&ledger).unwrap();

    let a = apply(&fx, &[]);

    assert_ne!(std::fs::read_to_string(&ledger).unwrap(), before);
    let rows: Vec<&Value> =
        a["applied"].as_array().unwrap().iter().filter(|i| i["action"] == "write_onboarding").collect();
    assert_eq!(rows, [&json!({"action": "write_onboarding", "path": ".bee/onboarding.json"})], "{a}");
    let again = apply(&fx, &[]);
    assert!(again["applied"].as_array().map_or(true, Vec::is_empty), "{again}");
}

#[cfg(unix)]
#[test]
fn a_root_with_a_blocked_bee_hive_plans_and_writes_no_marker_file() {
    let fx = fixture();
    apply(&fx, &[]);
    let agents = fx.repo.join(".agents").join("skills");
    std::fs::rename(agents.join("bee-hive"), fx.repo.join("moved-hive")).unwrap();
    std::os::unix::fs::symlink(fx.repo.join("moved-hive"), agents.join("bee-hive")).unwrap();
    bump_source(&fx);
    write(&fx.root.join("skills").join("bee-hive").join("SKILL.md"), "hive two\n");
    let before = tree_snapshot(&agents);
    let unblocked = MARKERS[2..].to_vec();

    let p = plan(&fx, &[]);
    assert_eq!(marker_paths(&p, "plan"), unblocked);
    let a = apply(&fx, &[]);
    assert_eq!(marker_paths(&a, "applied"), unblocked);
    for name in [".bee-render.json", ".bee-skills-version.json"] {
        assert_eq!(
            before.iter().find(|(path, _)| path.ends_with(name)),
            tree_snapshot(&agents).iter().find(|(path, _)| path.ends_with(name)),
        );
    }
}

#[test]
fn a_write_that_fails_in_the_user_home_is_a_skipped_row_and_not_a_failure() {
    let fx = fixture();
    let home = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(home.path().join("bee-hive")).unwrap();
    write(&fx.root.join("skills").join("bee-hive").join(long_name()), "new\n");
    let engine = Engine::from_plugin_root(fx.root.clone());
    let options = test_options(None, false);
    let mut computed = super::plan::compute_plan(&engine, &fx.repo, &options);
    computed.plan.push(json!({
        "action": "refresh_legacy_global_skill", "skill": "bee-hive", "target": "legacy-global",
        "path": "bee-hive", "source": fx.root.join("skills").to_string_lossy(),
    }));
    computed.skill_sync.legacy_refresh = Some(super::skills::LegacyRefresh {
        target_root: home.path().to_path_buf(),
        items: Vec::new(),
    });

    let super::apply::ApplyOutcome::Ok(result) =
        super::apply::apply_computed_plan(&engine, &fx.repo, &options, computed)
    else {
        panic!("the apply must not be refused");
    };

    assert!(!result.applied.iter().any(|i| i["action"] == "refresh_legacy_global_skill"));
    let skipped = result.skills["skipped"].as_array().unwrap();
    assert!(
        skipped.iter().any(|s| s["target"] == "legacy-global"
            && s["reason"].as_str().unwrap().contains(&long_name())),
        "{skipped:?}"
    );
    assert_eq!(recorded_version(&fx), VERSION);
}

#[test]
fn verify_only_apply_reports_a_failed_write() {
    let (_dir, repo) = engine_free_host(Some(HOST_ONBOARDING));
    write(&repo.join(".agents").join("skills"), "in the way\n");

    let (code, payload) = verify_only(&repo, &["--apply"]);

    assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::from(1)), "{payload}");
    assert_eq!(payload["status"], "write_failed", "{payload}");
    assert!(!failed_rows(&payload).is_empty(), "{payload}");
    assert!(
        !payload["applied"].as_array().unwrap().iter().any(|i| i["target"] == "repo-agents"),
        "{payload}"
    );
}

#[test]
fn a_skill_root_that_cannot_be_written_fails_alone_and_the_next_run_completes_it() {
    let fx = fixture();
    apply(&fx, &[]);
    bump_source(&fx);
    write(&fx.root.join("skills").join("bee-hive").join("SKILL.md"), "hive two\n");
    let agents = fx.repo.join(".agents").join("skills");
    std::fs::rename(&agents, fx.repo.join("moved-agents")).unwrap();
    write(&agents, "in the way\n");

    let (code, a) = apply_coded(&fx);

    assert_write_failed(&code, &a, "sync_skill", ".agents/skills/bee-hive");
    assert!(failed_rows(&a).iter().all(|r| r["path"].as_str().unwrap().starts_with(".agents")), "{a}");
    assert_eq!(marker_paths(&a, "applied"), MARKERS[2..].to_vec());
    let skills = fx.repo.join(".claude").join("skills");
    assert_eq!(std::fs::read_to_string(skills.join("bee-hive/SKILL.md")).unwrap(), "hive two\n");
    assert_eq!(read_json(&skills.join(".bee-skills-version.json"))["version"], NEXT_VERSION);
    assert_eq!(recorded_version(&fx), VERSION);

    std::fs::remove_file(&agents).unwrap();
    std::fs::rename(fx.repo.join("moved-agents"), &agents).unwrap();
    let (code, a) = apply_coded(&fx);
    assert_eq!(code, format!("{:?}", ExitCode::SUCCESS), "{a}");
    assert_eq!(marker_paths(&a, "applied"), MARKERS[..2].to_vec());
    assert_eq!(a["recheck"], "up_to_date", "{a}");
    assert_eq!(recorded_version(&fx), NEXT_VERSION);
}

#[cfg(unix)]
#[test]
fn a_skill_source_that_cannot_be_read_fails_the_apply_and_withholds_every_stamp() {
    use std::os::unix::fs::PermissionsExt;
    let fx = fixture();
    apply(&fx, &[]);
    bump_source(&fx);
    let source = fx.root.join("skills").join("bee-hive").join("SKILL.md");
    write(&source, "hive two\n");
    std::fs::set_permissions(&source, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&source).is_ok() {
        return;
    }

    let (code, a) = apply_coded(&fx);

    assert_eq!(code, format!("{:?}", ExitCode::from(1)), "{a}");
    assert_eq!(a["status"], "write_failed", "{a}");
    assert_eq!(recorded_version(&fx), VERSION);
    assert!(marker_paths(&a, "applied").is_empty(), "{a}");
}

#[test]
fn a_file_that_cannot_be_removed_fails_the_apply() {
    let fx = fixture();
    apply(&fx, &[]);
    bump_source(&fx);
    let rel = format!(".bee/bin/{}", super::templates::RETIRED_HELPERS[0]);
    std::fs::create_dir_all(super::util::join_rel(&fx.repo, &rel).join("in-the-way")).unwrap();

    let (code, a) = apply_coded(&fx);

    assert_write_failed(&code, &a, "remove_helper", &rel);
    assert!(!actions(&a, "applied").contains(&"remove_helper".to_string()), "{a}");
    assert_eq!(recorded_version(&fx), VERSION);
}

#[test]
fn a_backup_that_cannot_be_written_leaves_the_original_settings_file() {
    for (host_shell, first_merge) in
        [("posix", "merge_statusline_settings"), ("powershell", "merge_claude_settings")]
    {
        let fx = fixture();
        write(
            &fx.repo.join(".bee").join("config.json"),
            &format!("{{\"host_shell\":\"{host_shell}\"}}\n"),
        );
        let settings = fx.repo.join(".claude").join("settings.json");
        let original = "{\"model\":\"mine\"}\n";
        write(&settings, original);
        std::fs::create_dir_all(fx.repo.join(".claude/settings.json.bak/in-the-way")).unwrap();

        let (code, a) = apply_coded(&fx);

        assert_write_failed(&code, &a, first_merge, ".claude/settings.json.bak");
        assert_eq!(failed_rows(&a)[0]["action"], first_merge, "{a}");
        assert_eq!(std::fs::read_to_string(&settings).unwrap(), original);
        assert!(!fx.repo.join(".bee").join("onboarding.json").exists());
    }
}

#[test]
fn verify_only_apply_finishes_the_other_homes_and_records_only_what_it_wrote() {
    let (_dir, repo) = engine_free_host(Some(HOST_ONBOARDING));
    write(&repo.join(".agents"), "in the way\n");

    let (code, payload) = verify_only(&repo, &["--apply"]);

    assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::from(1)), "{payload}");
    assert_eq!(payload["status"], "write_failed", "{payload}");
    assert!(payload["reason"].as_str().unwrap().contains(".agents"), "{payload}");
    let ledger = read_json(&repo.join(".bee").join("onboarding.json"));
    assert_eq!(ledger["bee_version"], "1.2.3");
    let recorded: Vec<&String> =
        ledger["managed"]["verify_skills"].as_object().unwrap().keys().collect();
    assert_eq!(recorded, [".claude/skills/verify-app"]);

    std::fs::remove_file(repo.join(".agents")).unwrap();
    let (code, payload) = verify_only(&repo, &["--apply"]);
    assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::SUCCESS), "{payload}");
    assert!(payload.get("failed").is_none(), "{payload}");
}

#[test]
fn verify_only_apply_reports_an_unwritable_onboarding_json() {
    let (_dir, repo) = engine_free_host(Some(HOST_ONBOARDING));
    std::fs::create_dir_all(repo.join(".bee").join("onboarding.json.tmp")).unwrap();

    let (code, payload) = verify_only(&repo, &["--apply"]);

    assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::from(1)), "{payload}");
    assert_eq!(failed_rows(&payload)[0]["action"], "write_onboarding", "{payload}");
    assert_eq!(
        std::fs::read_to_string(repo.join(".bee").join("onboarding.json")).unwrap(),
        HOST_ONBOARDING
    );
}

mod unmarked_marker {
    use super::*;
    use crate::verbs::skillstation_group::set_test_hub;
    use std::rc::Rc;

    const NOTES_OLD: &str = "notes\n<!-- bee:only claude -->\nfor claude\n<!-- bee:end -->\nold\n";
    const NOTES_NEW: &str = "notes\n<!-- bee:only claude -->\nfor claude\n<!-- bee:end -->\nnew\n";
    const BOTH: [&str; 2] = [".bee-render.json", ".bee-skills-version.json"];

    fn source_fixture() -> Fixture {
        let fx = fixture();
        write(&fx.root.join("skills").join("bee-notes").join("SKILL.md"), NOTES_OLD);
        write(&fx.root.join("skills").join("bee-retired").join("SKILL.md"), "retired\n");
        fx
    }

    pub(super) fn tag_source(fx: &Fixture, version: &str) {
        git_ok(&fx.root, &["init", "-q"]);
        git_ok(&fx.root, &["config", "core.autocrlf", "false"]);
        git_ok(&fx.root, &["add", "-A"]);
        git_ok(
            &fx.root,
            &[
                "-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false",
                "commit", "-q", "-m", version,
            ],
        );
        git_ok(&fx.root, &["-c", "tag.gpgsign=false", "tag", &format!("v{version}")]);
    }

    fn next_source(fx: &Fixture) {
        bump_source(fx);
        write(&fx.root.join("skills").join("bee-notes").join("SKILL.md"), NOTES_NEW);
        write(&fx.root.join("skills").join("bee-hive").join("SKILL.md"), "hive two\n");
        std::fs::remove_file(fx.root.join("skills").join("bee-retired").join("SKILL.md")).unwrap();
        std::fs::remove_dir(fx.root.join("skills").join("bee-retired")).unwrap();
    }

    fn drop_markers(fx: &Fixture, names: &[&str]) {
        for rel in MARKERS.iter().filter(|m| names.iter().any(|n| m.ends_with(n))) {
            std::fs::remove_file(super::super::util::join_rel(&fx.repo, rel)).unwrap();
        }
    }

    fn skill_file(fx: &Fixture, root: &str, skill: &str) -> PathBuf {
        fx.repo.join(root).join("skills").join(skill).join("SKILL.md")
    }

    fn read(p: &Path) -> String {
        std::fs::read_to_string(p).unwrap()
    }

    fn kept_rows(payload: &Value) -> Vec<(String, String)> {
        let mut rows: Vec<(String, String)> = payload["skills"]["skipped"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|s| s["reason"].as_str().unwrap_or("").contains("it stays untouched"))
            .map(|s| {
                (s["target"].as_str().unwrap().to_string(), s["skill"].as_str().unwrap().to_string())
            })
            .collect();
        rows.sort();
        rows
    }

    #[test]
    fn untouched_skills_are_proven_by_the_release_tag_and_upgrade() {
        let fx = source_fixture();
        tag_source(&fx, VERSION);
        apply(&fx, &["--design-packs", "web"]);
        drop_markers(&fx, &BOTH);
        write(
            &skill_file(&fx, ".claude", "bee-alias"),
            &crate::verbs::skillstation_group::render_alias("bee-alias", "A hub skill.", false),
        );
        next_source(&fx);
        write(&fx.root.join("packages/bee/design/bee-design-web/SKILL.md"), "web two\n");

        let (code, a) = apply_coded(&fx);

        assert_eq!(code, format!("{:?}", ExitCode::SUCCESS), "{a}");
        assert_eq!(a["status"], "applied", "{a}");
        assert_eq!(a["recheck"], "up_to_date", "{a}");
        assert!(kept_rows(&a).is_empty(), "{a}");
        assert_eq!(marker_paths(&a, "applied"), MARKERS);
        assert_eq!(read(&skill_file(&fx, ".claude", "bee-notes")), "notes\nfor claude\nnew\n");
        assert_eq!(read(&skill_file(&fx, ".agents", "bee-notes")), "notes\nnew\n");
        assert_eq!(read(&skill_file(&fx, ".agents", "bee-design-web")), "web two\n");
        assert!(!skill_file(&fx, ".agents", "bee-retired").exists());
        assert!(!skill_file(&fx, ".claude", "bee-alias").exists());
        assert_eq!(plan(&fx, &[])["plan"], json!([]));
    }

    #[test]
    fn untouched_skills_are_proven_by_the_sidecar_without_a_tag() {
        let fx = source_fixture();
        apply(&fx, &[]);
        drop_markers(&fx, &[".bee-skills-version.json"]);
        next_source(&fx);

        let (code, a) = apply_coded(&fx);

        assert_eq!(code, format!("{:?}", ExitCode::SUCCESS), "{a}");
        assert_eq!(a["recheck"], "up_to_date", "{a}");
        assert!(kept_rows(&a).is_empty(), "{a}");
        assert_eq!(read(&skill_file(&fx, ".claude", "bee-hive")), "hive two\n");
        assert!(!skill_file(&fx, ".agents", "bee-retired").exists());
        for rel in MARKERS {
            assert!(super::super::util::join_rel(&fx.repo, rel).is_file(), "{rel}");
        }
    }

    #[test]
    fn a_changed_skill_and_a_project_skill_stay_over_two_applies() {
        let fx = source_fixture();
        tag_source(&fx, VERSION);
        apply(&fx, &[]);
        drop_markers(&fx, &BOTH);
        write(&skill_file(&fx, ".claude", "bee-notes"), "my notes\n");
        write(&skill_file(&fx, ".claude", "bee-mine"), "mine\n");
        next_source(&fx);
        tag_source(&fx, NEXT_VERSION);
        let want = vec![
            ("repo-claude".to_string(), "bee-mine".to_string()),
            ("repo-claude".to_string(), "bee-notes".to_string()),
        ];

        let p = plan(&fx, &[]);
        assert_eq!(kept_rows(&p), want, "{p}");
        assert_eq!(marker_paths(&p, "plan"), MARKERS);
        for round in 0..2 {
            let (code, a) = apply_coded(&fx);
            assert_eq!(code, format!("{:?}", ExitCode::SUCCESS), "{a}");
            assert_eq!(kept_rows(&a), want, "round {round}: {a}");
            assert_eq!(a["recheck"], "up_to_date", "{a}");
            assert_eq!(read(&skill_file(&fx, ".claude", "bee-notes")), "my notes\n");
            assert_eq!(read(&skill_file(&fx, ".claude", "bee-mine")), "mine\n");
            assert_eq!(read(&skill_file(&fx, ".claude", "bee-hive")), "hive two\n");
            assert_eq!(read(&skill_file(&fx, ".agents", "bee-notes")), "notes\nnew\n");
            let claude = fx.repo.join(".claude").join("skills");
            assert!(claude.join(".bee-skills-version.json").is_file());
            assert!(claude.join(".bee-render.json").is_file());
        }
        assert_eq!(plan(&fx, &[])["plan"], json!([]));

        for name in ["bee-notes", "bee-mine"] {
            std::fs::remove_file(skill_file(&fx, ".claude", name)).unwrap();
            std::fs::remove_dir(fx.repo.join(".claude").join("skills").join(name)).unwrap();
        }
        let (_, a) = apply_coded(&fx);
        assert_eq!(read(&skill_file(&fx, ".claude", "bee-notes")), "notes\nfor claude\nnew\n");
        assert!(kept_rows(&a).is_empty(), "{a}");
        for name in BOTH {
            assert!(fx.repo.join(".claude").join("skills").join(name).is_file(), "{name}");
        }
    }

    #[test]
    fn a_root_with_a_kept_skill_keeps_updating_the_others_without_a_tag() {
        for edited in ["bee-notes", "bee-hive"] {
            let fx = source_fixture();
            apply(&fx, &[]);
            drop_markers(&fx, &[".bee-skills-version.json"]);
            write(&skill_file(&fx, ".claude", edited), "my copy\n");
            let other = if edited == "bee-hive" { "bee-notes" } else { "bee-hive" };
            let kept = vec![("repo-claude".to_string(), edited.to_string())];
            let claude = fx.repo.join(".claude").join("skills");

            for (version, body) in [(NEXT_VERSION, "release b\n"), ("999.9.9", "release c\n")] {
                for manifest in [".claude-plugin", ".codex-plugin"] {
                    write(
                        &fx.root.join(manifest).join("plugin.json"),
                        &format!("{{\"version\":\"{version}\"}}"),
                    );
                }
                write(&fx.root.join("skills").join(other).join("SKILL.md"), body);
                let p = plan(&fx, &[]);

                let (code, a) = apply_coded(&fx);

                assert_eq!(code, format!("{:?}", ExitCode::SUCCESS), "{a}");
                assert_eq!(a["status"], "applied", "{a}");
                assert_eq!(a["recheck"], "up_to_date", "{a}");
                assert_eq!(marker_paths(&a, "applied"), marker_paths(&p, "plan"), "{a}");
                assert_eq!(kept_rows(&a), kept, "{a}");
                assert_eq!(read(&skill_file(&fx, ".claude", other)), body);
                assert_eq!(read(&skill_file(&fx, ".claude", edited)), "my copy\n");
                assert_eq!(read_json(&claude.join(".bee-skills-version.json"))["version"], version);
                let sidecar = read_json(&claude.join(".bee-render.json"));
                let listed: Vec<&str> = sidecar["skills"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|s| s["name"].as_str().unwrap())
                    .collect();
                assert!(listed.contains(&other) && !listed.contains(&edited), "{listed:?}");
            }
            assert_eq!(plan(&fx, &[])["plan"], json!([]));
            let (_, again) = apply_coded(&fx);
            assert!(again["applied"].as_array().map_or(true, Vec::is_empty), "{again}");
        }
    }

    #[test]
    fn no_proof_source_refuses_and_names_the_remedy() {
        let fx = source_fixture();
        apply(&fx, &[]);
        drop_markers(&fx, &BOTH);
        next_source(&fx);
        let before = tree_snapshot(&fx.repo);

        let p = plan(&fx, &[]);

        assert_eq!(p["status"], "blocked_downgrade", "{p}");
        let reason = p["reason"].as_str().unwrap();
        assert!(reason.contains(".bee-skills-version.json"), "{reason}");
        assert!(reason.contains(&format!("bee git checkout that has tag v{VERSION}")), "{reason}");
        assert_eq!(p["skills"]["targets"][0]["blocked"]["forceable"], false, "{p}");
        for argv in [vec!["--apply"], vec!["--apply", "--force-downgrade"]] {
            let mut full = vec!["--repo-root", fx.repo.to_str().unwrap(), "--json"];
            full.extend(argv);
            let (code, a) = run_with_root(&fx.root, &full);
            assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::from(1)), "{a}");
            assert_eq!(a["status"], "blocked_downgrade", "{a}");
        }
        assert_eq!(tree_snapshot(&fx.repo), before);
    }

    #[test]
    fn a_marker_that_cannot_be_read_still_refuses() {
        let fx = source_fixture();
        tag_source(&fx, VERSION);
        apply(&fx, &[]);
        write(&fx.repo.join(".claude/skills/.bee-skills-version.json"), "not json");

        let p = plan(&fx, &[]);

        assert_eq!(p["status"], "blocked_downgrade", "{p}");
        assert!(p["reason"].as_str().unwrap().contains("version unresolvable for installed_skills"));
    }

    #[test]
    fn a_source_older_than_the_host_still_refuses() {
        let fx = source_fixture();
        tag_source(&fx, VERSION);
        apply(&fx, &[]);
        drop_markers(&fx, &BOTH);
        for manifest in [".claude-plugin", ".codex-plugin"] {
            write(&fx.root.join(manifest).join("plugin.json"), "{\"version\":\"1.0.0\"}");
        }

        let p = plan(&fx, &[]);

        assert_eq!(p["status"], "blocked_downgrade", "{p}");
        let reason = p["reason"].as_str().unwrap();
        assert!(reason.contains("source 1.0.0 is older than"), "{reason}");
        assert!(reason.contains(&format!("installed_skills {VERSION}")), "{reason}");
    }

    #[test]
    fn hub_mode_writes_no_alias_over_a_changed_skill() {
        let fx = source_fixture();
        write(&fx.root.join("skills").join("bee-why").join("SKILL.md"), "why\n");
        tag_source(&fx, VERSION);
        apply(&fx, &["--runtime", "claude"]);
        drop_markers(&fx, &BOTH);
        std::fs::remove_file(skill_file(&fx, ".claude", "bee-why")).unwrap();
        write(&fx.repo.join(".claude/skills/bee-why/notes.md"), "my why\n");
        write(&fx.repo.join(".bee/config.json"), r#"{"skillstation":{"principles":"hub"}}"#);
        set_test_hub(Some(Rc::new(|args: &[&str]| match args.get(2).copied() {
            Some("bee-why") => Ok(json!({
                "manifest": {"status": "active", "description": "A hub skill."},
                "content": "---\nname: bee-why\n---\nbody\n",
            })),
            id => Err(format!("skill not found: {}", id.unwrap_or(""))),
        })));

        let (_, a) = apply_coded(&fx);
        set_test_hub(None);

        assert!(!skill_file(&fx, ".claude", "bee-why").exists(), "{a}");
        assert_eq!(read(&fx.repo.join(".claude/skills/bee-why/notes.md")), "my why\n");
        assert_eq!(kept_rows(&a), vec![("repo-claude".to_string(), "bee-why".to_string())], "{a}");
        assert!(!a["recheck_plan"].as_array().unwrap().iter().any(|i| i["skill"] == "bee-why"), "{a}");
    }

    fn all_kept(payload: &Value) -> Vec<(String, String)> {
        kept_rows(payload)
    }

    fn skill_dir(fx: &Fixture, root: &str, skill: &str) -> PathBuf {
        fx.repo.join(root).join("skills").join(skill)
    }

    fn row(target: &str, skill: &str) -> (String, String) {
        (target.to_string(), skill.to_string())
    }

    fn set_version(fx: &Fixture, version: &str) {
        for manifest in [".claude-plugin", ".codex-plugin"] {
            write(&fx.root.join(manifest).join("plugin.json"), &format!("{{\"version\":\"{version}\"}}"));
        }
    }

    fn sidecar_names(fx: &Fixture, root: &str) -> Vec<String> {
        read_json(&fx.repo.join(root).join("skills/.bee-render.json"))["skills"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["name"].as_str().unwrap().to_string())
            .collect()
    }

    fn assert_second_apply_is_empty(fx: &Fixture) {
        assert_eq!(plan(fx, &[])["plan"], json!([]));
        let (_, again) = apply_coded(fx);
        assert!(again["applied"].as_array().map_or(true, Vec::is_empty), "{again}");
    }

    #[test]
    fn an_edited_skill_stays_with_the_marker_present_for_each_proof_source() {
        for (tagged, sidecar) in [(true, true), (false, true), (true, false)] {
            let fx = source_fixture();
            if tagged {
                tag_source(&fx, VERSION);
            }
            apply(&fx, &[]);
            if !sidecar {
                drop_markers(&fx, &[".bee-render.json"]);
            }
            next_source(&fx);
            write(&skill_file(&fx, ".claude", "bee-notes"), "my notes\n");
            let want = vec![row("repo-claude", "bee-notes")];

            let p = plan(&fx, &[]);
            let (code, a) = apply_coded(&fx);

            let case = format!("tagged {tagged}, sidecar {sidecar}");
            assert_eq!(all_kept(&p), want, "{case}: {p}");
            assert_eq!(code, format!("{:?}", ExitCode::SUCCESS), "{case}: {a}");
            assert_eq!(all_kept(&a), want, "{case}: {a}");
            assert_eq!(a["recheck"], "up_to_date", "{case}: {a}");
            assert_eq!(read(&skill_file(&fx, ".claude", "bee-notes")), "my notes\n", "{case}");
            assert_eq!(read(&skill_file(&fx, ".agents", "bee-notes")), "notes\nnew\n", "{case}");
            assert_eq!(read(&skill_file(&fx, ".claude", "bee-hive")), "hive two\n", "{case}");
            assert!(!skill_dir(&fx, ".claude", "bee-retired").exists(), "{case}");
            assert_eq!(
                read_json(&fx.repo.join(".claude/skills/.bee-skills-version.json"))["version"],
                NEXT_VERSION
            );
            assert_second_apply_is_empty(&fx);
        }
    }

    #[test]
    fn with_a_marker_and_no_proof_source_each_differing_skill_stays_and_nothing_blocks() {
        let fx = source_fixture();
        apply(&fx, &[]);
        drop_markers(&fx, &[".bee-render.json"]);
        next_source(&fx);
        let before = tree_snapshot(&skill_dir(&fx, ".claude", "bee-notes"));

        let (code, a) = apply_coded(&fx);

        assert_eq!(code, format!("{:?}", ExitCode::SUCCESS), "{a}");
        assert_eq!(a["status"], "applied", "{a}");
        let mut want = Vec::new();
        for target in ["repo-agents", "repo-claude"] {
            for skill in ["bee-hive", "bee-notes", "bee-retired"] {
                want.push(row(target, skill));
            }
        }
        assert_eq!(all_kept(&a), want, "{a}");
        assert_eq!(tree_snapshot(&skill_dir(&fx, ".claude", "bee-notes")), before);
        assert_second_apply_is_empty(&fx);
    }

    #[test]
    fn edits_and_project_skills_stay_over_two_releases_and_return_after_a_delete() {
        let fx = source_fixture();
        apply(&fx, &[]);
        write(&skill_file(&fx, ".claude", "bee-retired"), "my retired\n");
        write(&skill_file(&fx, ".claude", "bee-mine"), "mine\n");
        write(&skill_file(&fx, ".claude", "bee-notes"), "my notes\n");
        let want = vec![
            row("repo-claude", "bee-mine"),
            row("repo-claude", "bee-notes"),
            row("repo-claude", "bee-retired"),
        ];
        next_source(&fx);

        for (version, body) in [(NEXT_VERSION, "release b\n"), ("999.9.9", "release c\n")] {
            set_version(&fx, version);
            write(&fx.root.join("skills/bee-hive/SKILL.md"), body);
            let p = plan(&fx, &[]);

            let (_, a) = apply_coded(&fx);

            assert_eq!(all_kept(&p), want, "{p}");
            assert_eq!(all_kept(&a), want, "{a}");
            assert_eq!(a["recheck"], "up_to_date", "{a}");
            assert_eq!(read(&skill_file(&fx, ".claude", "bee-hive")), body);
            assert_eq!(read(&skill_file(&fx, ".claude", "bee-retired")), "my retired\n");
            assert_eq!(read(&skill_file(&fx, ".claude", "bee-mine")), "mine\n");
            assert_eq!(read(&skill_file(&fx, ".claude", "bee-notes")), "my notes\n");
            assert_eq!(sidecar_names(&fx, ".claude"), vec!["bee-hive".to_string()]);
            assert_second_apply_is_empty(&fx);
        }

        for name in ["bee-mine", "bee-notes", "bee-retired"] {
            std::fs::remove_dir_all(skill_dir(&fx, ".claude", name)).unwrap();
        }
        let (_, a) = apply_coded(&fx);

        assert!(all_kept(&a).is_empty(), "{a}");
        assert_eq!(read(&skill_file(&fx, ".claude", "bee-notes")), "notes\nfor claude\nnew\n");
        assert!(!skill_dir(&fx, ".claude", "bee-mine").exists());
        assert_second_apply_is_empty(&fx);
    }

    #[test]
    fn an_added_file_and_a_deleted_file_count_as_an_edit() {
        for tagged in [true, false] {
            let fx = source_fixture();
            if tagged {
                tag_source(&fx, VERSION);
            }
            apply(&fx, &[]);
            next_source(&fx);
            let reference = skill_dir(&fx, ".claude", "bee-hive").join("references/r.md");
            std::fs::remove_file(&reference).unwrap();
            let added = skill_dir(&fx, ".agents", "bee-notes").join("mine.md");
            write(&added, "mine\n");

            let (_, a) = apply_coded(&fx);

            assert_eq!(
                all_kept(&a),
                vec![row("repo-agents", "bee-notes"), row("repo-claude", "bee-hive")],
                "tagged {tagged}: {a}"
            );
            assert!(!reference.exists());
            assert_eq!(read(&skill_file(&fx, ".claude", "bee-hive")), "hive\n");
            assert_eq!(read(&added), "mine\n");
            assert_second_apply_is_empty(&fx);
        }
    }

    #[test]
    fn a_half_finished_sync_finishes_from_the_tag_and_the_new_source() {
        let fx = source_fixture();
        write(&fx.root.join("skills/bee-hive/references/gone.md"), "gone\n");
        tag_source(&fx, VERSION);
        apply(&fx, &[]);
        next_source(&fx);
        std::fs::remove_file(fx.root.join("skills/bee-hive/references/gone.md")).unwrap();
        write(&fx.root.join("skills/bee-hive/references/r.md"), "ref two\n");
        write(&fx.root.join("skills/bee-hive/references/new.md"), "new\n");
        write(&fx.root.join("skills/bee-fresh/SKILL.md"), "fresh\n");
        write(&fx.root.join("skills/bee-fresh/notes.md"), "fresh notes\n");
        let hive = skill_dir(&fx, ".claude", "bee-hive");
        std::fs::remove_file(hive.join("references/gone.md")).unwrap();
        write(&hive.join("references/r.md"), "ref two\n");
        write(&skill_dir(&fx, ".claude", "bee-fresh").join("notes.md"), "fresh notes\n");

        let (_, a) = apply_coded(&fx);

        assert!(all_kept(&a).is_empty(), "{a}");
        assert_eq!(read(&hive.join("SKILL.md")), "hive two\n");
        assert_eq!(read(&hive.join("references/new.md")), "new\n");
        assert_eq!(read(&skill_file(&fx, ".claude", "bee-fresh")), "fresh\n");
        assert_second_apply_is_empty(&fx);
    }

    #[test]
    fn a_crlf_copy_of_a_proven_skill_upgrades() {
        for tagged in [true, false] {
            let fx = source_fixture();
            if tagged {
                tag_source(&fx, VERSION);
            }
            apply(&fx, &[]);
            if tagged {
                drop_markers(&fx, &[".bee-render.json"]);
            }
            next_source(&fx);
            write(&skill_file(&fx, ".claude", "bee-hive"), "hive\r\n");

            let (_, a) = apply_coded(&fx);

            assert!(all_kept(&a).is_empty(), "tagged {tagged}: {a}");
            assert_eq!(read(&skill_file(&fx, ".claude", "bee-hive")), "hive two\n");
        }
    }

    #[test]
    fn design_skills_upgrade_without_a_tag_and_an_edited_one_stays() {
        let fx = source_fixture();
        apply(&fx, &["--design-packs", "web"]);
        write(&fx.root.join("packages/bee/design/bee-design-web/SKILL.md"), "web two\n");
        write(&fx.root.join("packages/bee/design/bee-design/SKILL.md"), "core two\n");
        write(&skill_file(&fx, ".claude", "bee-design"), "my core\n");

        let (_, a) = apply_coded(&fx);

        assert_eq!(all_kept(&a), vec![row("repo-claude", "bee-design")], "{a}");
        assert_eq!(read(&skill_file(&fx, ".claude", "bee-design-web")), "web two\n");
        assert_eq!(read(&skill_file(&fx, ".claude", "bee-design")), "my core\n");
        assert_eq!(read(&skill_file(&fx, ".agents", "bee-design")), "core two\n");
        assert!(sidecar_names(&fx, ".claude").contains(&"bee-design-web".to_string()));
        assert!(!sidecar_names(&fx, ".claude").contains(&"bee-design".to_string()));
        assert_second_apply_is_empty(&fx);
    }

    #[test]
    fn a_design_only_sync_keeps_edits_and_updates_only_the_design_rows() {
        let fx = source_fixture();
        apply(&fx, &["--design-packs", "web"]);
        write(&fx.root.join("packages/bee/design/bee-design-web/SKILL.md"), "web two\n");
        write(&fx.root.join("packages/bee/design/bee-design/SKILL.md"), "core two\n");
        write(&fx.root.join("skills/bee-hive/SKILL.md"), "hive two\n");
        write(&skill_file(&fx, ".claude", "bee-design"), "my core\n");
        set_version(&fx, NEXT_VERSION);
        let sidecar = fx.repo.join(".claude/skills/.bee-render.json");
        let marker = fx.repo.join(".claude/skills/.bee-skills-version.json");
        let (old_sidecar, old_marker) = (read_json(&sidecar), read(&marker));
        let digest = |v: &Value, name: &str| -> Option<String> {
            v["skills"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["name"] == name)
                .map(|s| s["sha256"].as_str().unwrap().to_string())
        };

        let a = apply(&fx, &["--plugin-source"]);

        assert_eq!(all_kept(&a), vec![row("repo-claude", "bee-design")], "{a}");
        assert_eq!(read(&skill_file(&fx, ".claude", "bee-design")), "my core\n");
        assert_eq!(read(&skill_file(&fx, ".claude", "bee-design-web")), "web two\n");
        assert_eq!(read(&marker), old_marker);
        let new_sidecar = read_json(&sidecar);
        assert_eq!(digest(&new_sidecar, "bee-hive"), digest(&old_sidecar, "bee-hive"));
        assert_ne!(digest(&new_sidecar, "bee-design-web"), digest(&old_sidecar, "bee-design-web"));
        assert_eq!(digest(&new_sidecar, "bee-design"), None);
        assert_eq!(plan(&fx, &["--plugin-source"])["plan"], json!([]));
    }

    fn assert_same_rows(p: &Value, a: &Value) {
        let rows = |v: &Value| -> Vec<String> {
            let mut rows: Vec<String> = v["skills"]["skipped"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|s| s["reason"].as_str().unwrap_or("").contains("it stays untouched"))
                .map(Value::to_string)
                .collect();
            rows.sort();
            rows
        };
        assert_eq!(rows(p), rows(a));
    }

    #[test]
    fn unedited_skills_upgrade_over_three_releases_without_a_tag() {
        let fx = source_fixture();
        apply(&fx, &["--design-packs", "web"]);
        write(&skill_file(&fx, ".agents", "bee-notes"), "my notes\n");
        let kept = vec![row("repo-agents", "bee-notes")];
        for (round, version) in [NEXT_VERSION, "999.9.8", "999.9.9"].iter().enumerate() {
            set_version(&fx, version);
            let body = format!("release {round}\n");
            for rel in ["skills/bee-hive", "skills/bee-notes", "packages/bee/design/bee-design", "packages/bee/design/bee-design-web"] {
                write(&fx.root.join(rel).join("SKILL.md"), &body);
            }
            write(&fx.root.join("skills/bee-hive/references").join(format!("n{round}.md")), &body);
            if round == 1 {
                write(&fx.root.join("skills/bee-late/SKILL.md"), "late\n");
                std::fs::remove_dir_all(fx.root.join("skills/bee-retired")).unwrap();
            }
            if round == 2 {
                write(&fx.root.join("skills/bee-late/SKILL.md"), "late two\n");
                std::fs::remove_file(fx.root.join("skills/bee-hive/references/n0.md")).unwrap();
            }

            let p = plan(&fx, &[]);
            let (_, a) = apply_coded(&fx);

            assert_eq!(all_kept(&p), kept, "{version}: {p}");
            assert_same_rows(&p, &a);
            for root in [".claude", ".agents"] {
                for skill in ["bee-hive", "bee-notes", "bee-design", "bee-design-web"] {
                    let want = if root == ".agents" && skill == "bee-notes" { "my notes\n" } else { &body };
                    assert_eq!(read(&skill_file(&fx, root, skill)), want, "{version}: {root}/{skill}");
                }
                assert_eq!(skill_dir(&fx, root, "bee-retired").exists(), round == 0, "{version}: {root}");
            }
            assert_second_apply_is_empty(&fx);
        }
        assert_eq!(read(&skill_file(&fx, ".claude", "bee-late")), "late two\n");
        assert!(!skill_dir(&fx, ".claude", "bee-hive").join("references/n0.md").exists());
    }

    #[test]
    fn a_kept_bee_hive_does_not_stop_the_other_skills_or_the_marker() {
        for tagged in [true, false] {
            let fx = source_fixture();
            if tagged {
                tag_source(&fx, VERSION);
            }
            apply(&fx, &[]);
            write(&skill_file(&fx, ".claude", "bee-hive"), "my hive\n");
            next_source(&fx);
            for (version, body) in [(NEXT_VERSION, "notes b\n"), ("999.9.9", "notes c\n")] {
                set_version(&fx, version);
                write(&fx.root.join("skills/bee-notes/SKILL.md"), body);

                let p = plan(&fx, &[]);
                let (_, a) = apply_coded(&fx);

                assert_eq!(all_kept(&a), vec![row("repo-claude", "bee-hive")], "tagged {tagged}: {a}");
                assert_same_rows(&p, &a);
                assert_eq!(read(&skill_file(&fx, ".claude", "bee-hive")), "my hive\n");
                assert_eq!(read(&skill_file(&fx, ".claude", "bee-notes")), body);
                assert_eq!(sidecar_names(&fx, ".claude"), vec!["bee-notes".to_string()]);
                assert_eq!(
                    read_json(&fx.repo.join(".claude/skills/.bee-skills-version.json"))["version"],
                    version
                );
                assert_second_apply_is_empty(&fx);
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn an_edit_in_a_root_whose_write_failed_stays_in_the_next_run() {
        use std::os::unix::fs::PermissionsExt;
        let fx = source_fixture();
        tag_source(&fx, VERSION);
        apply(&fx, &[]);
        next_source(&fx);
        write(&skill_file(&fx, ".claude", "bee-notes"), "my notes\n");
        let source = fx.root.join("skills/bee-late/SKILL.md");
        write(&source, "late\n");
        std::fs::set_permissions(&source, std::fs::Permissions::from_mode(0o000)).unwrap();
        if std::fs::read(&source).is_ok() {
            return;
        }
        let stamps = || BOTH.map(|name| read(&fx.repo.join(".claude/skills").join(name)));
        let before = stamps();
        let kept = vec![row("repo-claude", "bee-notes")];

        let (code, a) = apply_coded(&fx);

        assert_eq!(code, format!("{:?}", ExitCode::from(1)), "{a}");
        assert_eq!(all_kept(&a), kept, "{a}");
        assert_eq!(stamps(), before);
        std::fs::set_permissions(&source, std::fs::Permissions::from_mode(0o644)).unwrap();

        let (_, a) = apply_coded(&fx);

        assert_eq!(all_kept(&a), kept, "{a}");
        assert_eq!(read(&skill_file(&fx, ".claude", "bee-notes")), "my notes\n");
        assert_eq!(read(&skill_file(&fx, ".claude", "bee-hive")), "hive two\n");
        assert_eq!(read(&skill_file(&fx, ".claude", "bee-late")), "late\n");
        assert_eq!(sidecar_names(&fx, ".claude"), vec!["bee-hive".to_string(), "bee-late".to_string()]);
        assert_second_apply_is_empty(&fx);
    }

    #[test]
    fn a_design_only_sync_and_then_a_full_upgrade_keep_edits_and_upgrade_the_rest() {
        let fx = source_fixture();
        apply(&fx, &["--design-packs", "web"]);
        write(&skill_file(&fx, ".claude", "bee-design"), "my core\n");
        let design = |name: &str, body: &str| {
            write(&fx.root.join("packages/bee/design").join(name).join("SKILL.md"), body);
        };
        design("bee-design", "core two\n");
        design("bee-design-web", "web two\n");
        next_source(&fx);
        let kept = vec![row("repo-claude", "bee-design")];

        let p = plan(&fx, &["--plugin-source"]);
        let a = apply(&fx, &["--plugin-source"]);
        assert_eq!(all_kept(&a), kept, "{a}");
        assert_same_rows(&p, &a);
        assert_eq!(read(&skill_file(&fx, ".claude", "bee-hive")), "hive\n");

        design("bee-design", "core three\n");
        design("bee-design-web", "web three\n");
        let (_, a) = apply_coded(&fx);

        assert_eq!(all_kept(&a), kept, "{a}");
        assert_eq!(read(&skill_file(&fx, ".claude", "bee-design")), "my core\n");
        assert_eq!(read(&skill_file(&fx, ".agents", "bee-design")), "core three\n");
        assert_eq!(read(&skill_file(&fx, ".claude", "bee-design-web")), "web three\n");
        assert_eq!(read(&skill_file(&fx, ".claude", "bee-hive")), "hive two\n");
        assert!(!skill_dir(&fx, ".claude", "bee-retired").exists());
        assert_second_apply_is_empty(&fx);
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_skill_folder_or_file_is_never_written_through_and_gets_no_sidecar_row() {
        let fx = source_fixture();
        apply(&fx, &[]);
        next_source(&fx);
        let outside = fx.root.parent().unwrap().join("outside");
        write(&outside.join("SKILL.md"), "my checkout\n");
        std::fs::remove_dir_all(skill_dir(&fx, ".claude", "bee-notes")).unwrap();
        std::os::unix::fs::symlink(&outside, skill_dir(&fx, ".claude", "bee-notes")).unwrap();
        std::fs::remove_file(skill_file(&fx, ".agents", "bee-notes")).unwrap();
        std::os::unix::fs::symlink(outside.join("SKILL.md"), skill_file(&fx, ".agents", "bee-notes"))
            .unwrap();

        for _ in 0..2 {
            let (_, a) = apply_coded(&fx);
            for target in ["repo-claude", "repo-agents"] {
                assert!(
                    a["skills"]["skipped"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|s| s["target"] == target && s["skill"] == "bee-notes"),
                    "{target}: {a}"
                );
            }
            assert_eq!(read(&outside.join("SKILL.md")), "my checkout\n");
            assert!(skill_dir(&fx, ".claude", "bee-notes").is_symlink());
            assert!(skill_file(&fx, ".agents", "bee-notes").is_symlink());
            for root in [".claude", ".agents"] {
                assert_eq!(read(&skill_file(&fx, root, "bee-hive")), "hive two\n", "{root}");
                assert_eq!(sidecar_names(&fx, root), vec!["bee-hive".to_string()], "{root}");
            }
        }
    }

    #[cfg(unix)]
    fn link_skill_roots(fx: &Fixture, link: &str, real: &str) {
        std::fs::create_dir_all(fx.repo.join(real).join("skills")).unwrap();
        std::fs::create_dir_all(fx.repo.join(link)).unwrap();
        std::os::unix::fs::symlink(format!("../{real}/skills"), fx.repo.join(link).join("skills")).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn an_old_opencode_sidecar_in_a_linked_skill_folder_still_proves_the_live_root() {
        for (link, real, live) in [
            (".claude", ".opencode", ".claude"),
            (".agents", ".opencode", ".agents"),
            (".opencode", ".claude", ".claude"),
            (".opencode", ".agents", ".agents"),
        ] {
            for extra in [&[][..], &["--plugin-source"][..]] {
                let case = format!("{link} on {real} {extra:?}");
                let fx = source_fixture();
                apply(&fx, &["--design-packs", "web"]);
                let shared = fx.repo.join(real).join("skills");
                if real == ".opencode" {
                    std::fs::create_dir_all(fx.repo.join(real)).unwrap();
                    std::fs::rename(fx.repo.join(live).join("skills"), &shared).unwrap();
                }
                link_skill_roots(&fx, link, real);
                let sidecar_path = shared.join(".bee-render.json");
                let mut sidecar = read_json(&sidecar_path);
                sidecar["target_runtime"] = json!("opencode");
                write(&sidecar_path, &format!("{}\n", crate::jsjson::stringify_pretty(&sidecar)));
                write(&skill_file(&fx, live, "bee-notes"), "my notes\n");
                next_source(&fx);
                write(&fx.root.join("packages/bee/design/bee-design-web/SKILL.md"), "web two\n");

                let a = apply(&fx, extra);

                assert_eq!(a["recheck"], "up_to_date", "{case}: {a}");
                assert_eq!(read(&skill_file(&fx, live, "bee-design-web")), "web two\n", "{case}: {a}");
                assert_ne!(read_json(&sidecar_path)["target_runtime"], "opencode", "{case}");
                if extra.is_empty() {
                    let live_rows: Vec<_> = kept_rows(&a)
                        .into_iter()
                        .filter(|(target, _)| target != "retired-opencode")
                        .collect();
                    assert_eq!(live_rows.len(), 1, "{case}: {a}");
                    assert_eq!(live_rows[0].1, "bee-notes", "{case}: {a}");
                    assert_eq!(read(&skill_file(&fx, live, "bee-hive")), "hive two\n", "{case}: {a}");
                }
                assert_eq!(read(&skill_file(&fx, live, "bee-notes")), "my notes\n", "{case}");
                assert_eq!(plan(&fx, extra)["plan"], json!([]), "{case}");
            }
        }
    }

    fn planned_skill_targets(payload: &Value) -> Vec<String> {
        let mut targets: Vec<String> = payload["plan"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|i| matches!(i["action"].as_str(), Some("sync_skill" | "remove_skill")))
            .map(|i| i["target"].as_str().unwrap().to_string())
            .collect();
        targets.sort();
        targets.dedup();
        targets
    }

    #[cfg(unix)]
    #[test]
    fn a_shared_skill_folder_keeps_an_edit_over_two_releases_without_a_tag() {
        let layouts: [(&[&str], &str, &str, &[&str]); 2] = [
            (&[".claude"], ".agents", "repo-agents", &["repo-agents"]),
            (&[".agents"], ".claude", "repo-agents", &["repo-agents"]),
        ];
        for (links, real, managed, targets) in layouts {
            let fx = source_fixture();
            for link in links {
                link_skill_roots(&fx, link, real);
            }
            assert_eq!(planned_skill_targets(&plan(&fx, &[])), targets, "{links:?}: first install");
            apply(&fx, &[]);
            assert_second_apply_is_empty(&fx);
            assert!(!read(&skill_file(&fx, real, "bee-notes")).contains("for claude"), "{links:?}");
            write(&skill_file(&fx, real, "bee-notes"), "my notes\n");
            let want = vec![row(managed, "bee-notes")];

            for (round, version) in [NEXT_VERSION, "999.9.8"].iter().enumerate() {
                set_version(&fx, version);
                let body = format!("release {round}\n");
                for skill in ["bee-hive", "bee-notes"] {
                    write(&fx.root.join("skills").join(skill).join("SKILL.md"), &body);
                }
                if round == 1 {
                    std::fs::remove_dir_all(fx.root.join("skills/bee-retired")).unwrap();
                }
                let case = format!("{links:?} on {real}, {version}");

                let p = plan(&fx, &[]);
                assert_eq!(planned_skill_targets(&p), targets, "{case}: {p}");
                assert_eq!(all_kept(&p), want, "{case}: {p}");
                let (_, a) = apply_coded(&fx);

                assert_same_rows(&p, &a);
                assert_eq!(a["recheck"], "up_to_date", "{case}: {a}");
                assert_eq!(read(&skill_file(&fx, real, "bee-notes")), "my notes\n", "{case}");
                assert_eq!(read(&skill_file(&fx, real, "bee-hive")), body, "{case}");
                assert_eq!(skill_dir(&fx, real, "bee-retired").exists(), round == 0, "{case}");
                assert_second_apply_is_empty(&fx);
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_design_only_sync_on_a_shared_skill_folder_keeps_an_edit_and_upgrades_the_rest() {
        let fx = source_fixture();
        link_skill_roots(&fx, ".claude", ".agents");
        apply(&fx, &["--design-packs", "web"]);
        write(&skill_file(&fx, ".agents", "bee-design"), "my core\n");
        let want = vec![row("repo-agents", "bee-design")];
        for (version, body) in [(NEXT_VERSION, "design two\n"), ("999.9.8", "design three\n")] {
            set_version(&fx, version);
            for skill in ["bee-design", "bee-design-web"] {
                write(&fx.root.join("packages/bee/design").join(skill).join("SKILL.md"), body);
            }

            let p = plan(&fx, &["--plugin-source"]);
            assert_eq!(planned_skill_targets(&p), ["repo-agents"], "{version}: {p}");
            assert_eq!(all_kept(&p), want, "{version}: {p}");
            let a = apply(&fx, &["--plugin-source"]);

            assert_same_rows(&p, &a);
            assert_eq!(read(&skill_file(&fx, ".agents", "bee-design")), "my core\n", "{version}");
            assert_eq!(read(&skill_file(&fx, ".agents", "bee-design-web")), body, "{version}");
            assert_eq!(plan(&fx, &["--plugin-source"])["plan"], json!([]), "{version}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_skill_root_linked_to_another_root_keeps_an_edit_and_upgrades_the_rest() {
        for (link, real) in [(".claude", ".agents"), (".agents", ".claude")] {
            let fx = source_fixture();
            write(&fx.root.join("skills/bee-notes/SKILL.md"), "notes\n");
            link_skill_roots(&fx, link, real);
            apply(&fx, &[]);
            assert_second_apply_is_empty(&fx);
            write(&skill_file(&fx, real, "bee-notes"), "my notes\n");
            next_source(&fx);
            let want = vec![row("repo-agents", "bee-notes")];

            let p = plan(&fx, &[]);
            assert_eq!(all_kept(&p), want, "{link}: {p}");
            let (_, a) = apply_coded(&fx);

            assert_eq!(all_kept(&a), want, "{link}: {a}");
            assert_eq!(a["recheck"], "up_to_date", "{link}: {a}");
            assert_eq!(read(&skill_file(&fx, real, "bee-notes")), "my notes\n", "{a}");
            assert_eq!(read(&skill_file(&fx, real, "bee-hive")), "hive two\n", "{a}");
            assert_second_apply_is_empty(&fx);

            std::fs::remove_dir_all(skill_dir(&fx, real, "bee-notes")).unwrap();
            let (_, back) = apply_coded(&fx);
            assert!(all_kept(&back).is_empty(), "{link}: {back}");
            assert_eq!(read(&skill_file(&fx, real, "bee-notes")), "notes\nnew\n");
            assert_second_apply_is_empty(&fx);
        }
    }
}

mod retired_opencode_cleanup {
    use super::*;

    type Change<'a> = (&'a str, &'a dyn Fn(&Fixture));

    const RELEASE: &str = "v2.136.2";
    const HIVE: &str = ".opencode/skills/bee-hive";
    const CURATING: &str = ".opencode/skills/bee-curating";
    const PLUGIN: &str = ".opencode/plugins/bee-guard.ts";
    const SCOUT: &str = ".opencode/agent/bee-scout.md";
    const SIDECAR: &str = ".opencode/skills/.bee-render.json";
    const STAMP: &str = ".opencode/skills/.bee-skills-version.json";

    fn real_repo(args: &[&str]) -> Vec<u8> {
        let out = std::process::Command::new("git")
            .args(args)
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        out.stdout
    }

    fn released(path: &str) -> Vec<u8> {
        real_repo(&["show", &format!("{RELEASE}:{path}")])
    }

    fn released_tree(path: &str) -> Vec<String> {
        let listing =
            real_repo(&["ls-tree", "-r", "--full-tree", "--name-only", RELEASE, "--", path]);
        String::from_utf8(listing).unwrap().lines().map(str::to_string).collect()
    }

    fn put(fx: &Fixture, rel: &str, bytes: &[u8]) {
        let path = super::super::util::join_rel(&fx.repo, rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    fn here(fx: &Fixture, rel: &str) -> PathBuf {
        super::super::util::join_rel(&fx.repo, rel)
    }

    fn repo_init(fx: &Fixture) {
        git_ok(&fx.repo, &["init", "-q"]);
        git_ok(&fx.repo, &["config", "core.autocrlf", "false"]);
        git_ok(&fx.repo, &["config", "maintenance.auto", "false"]);
    }

    fn commit(fx: &Fixture) {
        git_ok(&fx.repo, &["add", "-A", "-f", ".opencode"]);
        git_ok(
            &fx.repo,
            &[
                "-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c",
                "commit.gpgsign=false", "commit", "-q", "--allow-empty", "-m", "state",
            ],
        );
    }

    fn old_files() -> Vec<String> {
        let mut files = released_tree(HIVE);
        files.extend(released_tree(CURATING));
        files.extend([SIDECAR, STAMP, PLUGIN, SCOUT].map(str::to_string));
        files
    }

    fn uncommitted_project() -> Fixture {
        let fx = fixture();
        apply(&fx, &[]);
        for rel in old_files() {
            put(&fx, &rel, &released(&rel));
        }
        fx
    }

    fn old_project() -> Fixture {
        let fx = uncommitted_project();
        repo_init(&fx);
        commit(&fx);
        fx
    }

    fn retired_items(payload: &Value, key: &str) -> Vec<String> {
        paths_for(payload, key, "remove_retired_opencode")
    }

    fn retired_rows(payload: &Value) -> Vec<(String, String)> {
        payload["skills"]["skipped"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|row| row["target"] == "retired-opencode")
            .map(|row| {
                (row["skill"].as_str().unwrap().into(), row["reason"].as_str().unwrap().into())
            })
            .collect()
    }

    fn retired_notices(payload: &Value) -> Vec<String> {
        payload["notices"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .filter(|n| n.starts_with("bee no longer supports OpenCode"))
            .map(str::to_string)
            .collect()
    }

    fn assert_kept(payload: &Value, slug: &str, name: &str) {
        let rows = retired_rows(payload);
        let found: Vec<_> = rows.iter().filter(|(s, _)| s == slug).collect();
        assert_eq!(found.len(), 1, "one {slug} row: {rows:?}");
        assert!(found[0].1.contains(name), "{name} not named: {rows:?}");
        assert!(found[0].1.contains("it stays untouched"), "{rows:?}");
    }

    fn assert_settled(fx: &Fixture) {
        let before = tree_snapshot(&fx.repo);
        let again = apply(fx, &[]);
        assert_eq!(again["applied"], json!([]), "{again}");
        assert_eq!(tree_snapshot(&fx.repo), before);
    }

    fn apply_after_plan(fx: &Fixture, between: impl FnOnce()) -> (Vec<String>, Vec<Value>, String) {
        let engine = Engine::from_plugin_root(fx.root.clone());
        let opts = test_options(None, false);
        let computed = super::super::plan::compute_plan(&engine, &fx.repo, &opts);
        between();
        match super::super::apply::apply_computed_plan(&engine, &fx.repo, &opts, computed) {
            super::super::apply::ApplyOutcome::Ok(ok) => (
                paths_for(&json!({"applied": ok.applied}), "applied", "remove_retired_opencode"),
                ok.skills["skipped"].as_array().unwrap().clone(),
                ok.retired_notice.unwrap_or_default(),
            ),
            super::super::apply::ApplyOutcome::Blocked(b) => panic!("blocked: {}", b.reason),
        }
    }

    fn rows_text(rows: &[Value]) -> String {
        rows.iter()
            .filter(|row| row["target"] == "retired-opencode")
            .map(|row| format!("{} {}\n", row["skill"], row["reason"]))
            .collect()
    }

    #[test]
    fn an_upgrade_removes_the_unchanged_and_committed_files_of_a_release() {
        let fx = old_project();
        let count = old_files().len();

        let p = plan(&fx, &[]);
        assert_eq!(
            retired_items(&p, "plan"),
            vec![CURATING, HIVE, PLUGIN, SCOUT, SIDECAR, STAMP],
            "{p}"
        );
        assert_eq!(p["status"], "changes_needed");
        let notice = retired_notices(&p);
        assert_eq!(notice.len(), 1, "{p}");
        assert!(notice[0].contains(&format!("will remove {count} file(s) from .opencode/")));
        assert!(notice[0].contains("run without bee guards"));
        assert!(notice[0].contains(
            "Commit the removal: until then, a file that you restore from git goes again on the next upgrade."
        ));
        assert!(!notice[0].contains("team.opencode"));

        let (code, a) = apply_coded(&fx);

        assert_eq!(code, format!("{:?}", ExitCode::SUCCESS), "{a}");
        assert_eq!(retired_items(&a, "applied"), retired_items(&p, "plan"), "{a}");
        assert!(retired_notices(&a)[0].contains(&format!("removed {count} file(s)")), "{a}");
        assert_eq!(retired_rows(&a), vec![]);
        assert_eq!(a["recheck"], "up_to_date", "{a}");
        assert!(!fx.repo.join(".opencode").exists());
        assert_settled(&fx);
        assert_eq!(retired_notices(&apply(&fx, &[])), Vec::<String>::new());
    }

    #[test]
    fn a_file_that_is_not_the_bytes_of_head_keeps_its_unit_and_the_marks() {
        let skill = format!("{HIVE}/SKILL.md");
        let changes: [Change; 3] = [
            ("changed", &|fx| put(fx, &skill, b"mine\n")),
            ("untracked", &|fx| put(fx, &format!("{HIVE}/mine.md"), b"mine\n")),
            ("staged", &|fx| {
                put(fx, &format!("{HIVE}/mine.md"), b"mine\n");
                git_ok(&fx.repo, &["add", "-A", "-f", ".opencode"]);
            }),
        ];
        for (case, change) in changes {
            let fx = old_project();
            change(&fx);
            let before = tree_snapshot(&here(&fx, HIVE));

            let a = apply(&fx, &[]);

            assert_kept(&a, "not-committed", HIVE);
            assert_eq!(tree_snapshot(&here(&fx, HIVE)), before, "{case}");
            assert_eq!(retired_items(&a, "applied"), vec![CURATING, PLUGIN, SCOUT], "{case}: {a}");
            assert!(here(&fx, SIDECAR).is_file() && here(&fx, STAMP).is_file(), "{case}");
            assert_eq!(retired_notices(&a).len(), 1, "{case}");
            assert_settled(&fx);
        }
    }

    #[test]
    fn a_checkout_with_other_line_ends_keeps_its_file() {
        let fx = old_project();
        let text = String::from_utf8(released(SCOUT)).unwrap().replace('\n', "\r\n");
        put(&fx, SCOUT, text.as_bytes());

        let a = apply(&fx, &[]);

        assert_kept(&a, "not-committed", SCOUT);
        assert!(here(&fx, SCOUT).is_file());
    }

    #[test]
    fn committed_crlf_copies_of_released_files_are_proven() {
        let fx = uncommitted_project();
        for rel in old_files() {
            let text = String::from_utf8(released(&rel)).unwrap().replace('\n', "\r\n");
            put(&fx, &rel, text.as_bytes());
        }
        repo_init(&fx);
        commit(&fx);

        let a = apply(&fx, &[]);

        assert_eq!(retired_rows(&a), vec![], "{a}");
        assert!(!fx.repo.join(".opencode").exists());
    }

    #[test]
    fn committed_edits_stay_and_the_model_line_does_not_count() {
        let fx = uncommitted_project();
        put(&fx, &format!("{HIVE}/mine.md"), b"mine\n");
        let mut plugin = released(PLUGIN);
        plugin.extend_from_slice(b"\n");
        put(&fx, PLUGIN, &plugin);
        let scout = String::from_utf8(released(SCOUT)).unwrap();
        let model = scout.lines().find(|l| l.starts_with("model:")).unwrap();
        put(&fx, SCOUT, scout.replace(model, "model: mine/model").as_bytes());
        put(&fx, ".opencode/agent/bee-worker.md", b"---\nmode: subagent\n---\nmy worker\n");
        repo_init(&fx);
        commit(&fx);

        let a = apply(&fx, &[]);

        assert_kept(&a, "edited", HIVE);
        assert_kept(&a, "edited", PLUGIN);
        assert_kept(&a, "edited", ".opencode/agent/bee-worker.md");
        assert_eq!(retired_rows(&a).len(), 1, "one row for one reason: {a}");
        assert_eq!(retired_items(&a, "applied"), vec![CURATING, SCOUT], "{a}");
        assert!(here(&fx, &format!("{HIVE}/SKILL.md")).is_file());
        assert_settled(&fx);
    }

    #[test]
    fn a_project_with_no_git_or_no_commit_keeps_every_file() {
        for init in [false, true] {
            let fx = uncommitted_project();
            if init {
                repo_init(&fx);
            }
            let before = tree_snapshot(&here(&fx, ".opencode"));

            let a = apply(&fx, &[]);

            for name in [HIVE, CURATING, PLUGIN, SCOUT] {
                assert_kept(&a, "no-git", name);
            }
            assert_eq!(retired_items(&a, "applied"), Vec::<String>::new(), "{a}");
            assert_eq!(tree_snapshot(&here(&fx, ".opencode")), before);
            assert!(retired_notices(&a)[0].contains("removed 0 file(s)"), "{a}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_link_in_the_path_keeps_the_unit_and_its_target() {
        for linked in [".opencode", ".opencode/skills", HIVE, ".opencode/plugins"] {
            let fx = old_project();
            let outside = fx.root.parent().unwrap().join("outside");
            std::fs::rename(here(&fx, linked), &outside).unwrap();
            std::os::unix::fs::symlink(&outside, here(&fx, linked)).unwrap();
            let before = tree_snapshot(&outside);

            let a = apply(&fx, &[]);

            let name = if linked == ".opencode/plugins" { PLUGIN } else { HIVE };
            assert_kept(&a, "linked", name);
            assert_eq!(tree_snapshot(&outside), before, "{linked}");
            assert!(here(&fx, linked).is_symlink(), "{linked}");
        }

        let fx = old_project();
        let outside = fx.root.parent().unwrap().join("outside.md");
        std::fs::write(&outside, "mine\n").unwrap();
        std::os::unix::fs::symlink(&outside, here(&fx, &format!("{HIVE}/link.md"))).unwrap();
        let a = apply(&fx, &[]);
        assert_kept(&a, "linked", HIVE);
        assert!(here(&fx, &format!("{HIVE}/SKILL.md")).is_file());
        assert!(!here(&fx, CURATING).exists(), "{a}");
    }

    #[cfg(unix)]
    #[test]
    fn a_live_skill_root_that_reaches_the_folder_keeps_every_unit() {
        for target in ["../.opencode/skills", "../.opencode", ".."] {
            let fx = old_project();
            std::fs::rename(here(&fx, ".claude/skills"), fx.root.parent().unwrap().join("aside"))
                .unwrap();
            std::os::unix::fs::symlink(target, here(&fx, ".claude/skills")).unwrap();
            let before = tree_snapshot(&here(&fx, ".opencode"));

            let a = apply(&fx, &["--plugin-source"]);

            for name in [HIVE, CURATING, PLUGIN, SCOUT] {
                assert_kept(&a, "linked", name);
            }
            assert_eq!(tree_snapshot(&here(&fx, ".opencode")), before, "{target}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_live_skill_linked_into_the_folder_keeps_that_unit_only() {
        let fx = old_project();
        std::os::unix::fs::symlink(
            "../../.opencode/skills/bee-curating",
            here(&fx, ".agents/skills/mine"),
        )
        .unwrap();

        let a = apply(&fx, &[]);

        assert_kept(&a, "linked", CURATING);
        assert!(here(&fx, &format!("{CURATING}/SKILL.md")).is_file());
        assert!(!here(&fx, HIVE).exists(), "{a}");
        assert!(here(&fx, SIDECAR).is_file(), "{a}");
    }

    #[test]
    fn a_change_between_the_plan_and_the_apply_keeps_the_unit() {
        let skill = format!("{CURATING}/SKILL.md");
        let extra = format!("{CURATING}/late.md");
        for case in ["disk", "head", "extra"] {
            let fx = old_project();

            let (applied, rows, notice) = apply_after_plan(&fx, || match case {
                "disk" => put(&fx, &skill, b"mine\n"),
                "head" => {
                    put(&fx, &skill, b"mine\n");
                    commit(&fx);
                }
                _ => put(&fx, &extra, b"late\n"),
            });

            assert_eq!(applied, vec![HIVE, PLUGIN, SCOUT], "{case}");
            let slug = if case == "head" { "edited" } else { "not-committed" };
            let text = rows_text(&rows);
            assert_eq!(text.lines().count(), 1, "{case}: {text}");
            assert!(text.contains(slug) && text.contains(CURATING), "{case}: {text}");
            assert!(here(&fx, &skill).is_file(), "{case}");
            assert_eq!(here(&fx, &extra).is_file(), case == "extra", "{case}");
            assert!(here(&fx, SIDECAR).is_file() && here(&fx, STAMP).is_file(), "{case}");
            assert!(notice.contains("removed"), "{case}: {notice}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn the_next_run_finishes_a_unit_after_a_failed_delete() {
        use std::os::unix::fs::PermissionsExt;
        let fx = old_project();
        let locked = here(&fx, &format!("{HIVE}/references"));
        let mode = |bits| std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(bits));
        mode(0o500).unwrap();
        if std::fs::write(locked.join("probe"), "x").is_ok() {
            return;
        }

        let (code, a) = apply_coded(&fx);

        assert_eq!(code, format!("{:?}", ExitCode::from(1)), "{a}");
        assert!(!retired_items(&a, "applied").contains(&HIVE.to_string()), "{a}");
        assert!(!here(&fx, &format!("{HIVE}/SKILL.md")).exists(), "{a}");
        assert!(here(&fx, SIDECAR).is_file() && here(&fx, STAMP).is_file(), "{a}");
        mode(0o755).unwrap();

        let (code, a) = apply_coded(&fx);

        assert_eq!(code, format!("{:?}", ExitCode::SUCCESS), "{a}");
        assert_eq!(retired_items(&a, "applied"), vec![HIVE, SIDECAR, STAMP], "{a}");
        assert!(!fx.repo.join(".opencode").exists());
        assert_settled(&fx);
    }

    #[test]
    fn user_files_stay_and_the_notice_names_them() {
        let fx = uncommitted_project();
        for rel in [
            ".opencode/package.json",
            ".opencode/agent/mine.md",
            ".opencode/skills/my-skill/SKILL.md",
            ".opencode/plugins/mine.ts",
        ] {
            put(&fx, rel, b"mine\n");
        }
        put(&fx, ".bee/team.json", b"{\"team\":{\"opencode\":{\"generation\":\"x\"}}}\n");
        repo_init(&fx);
        commit(&fx);

        let a = apply(&fx, &[]);

        let notice = retired_notices(&a).remove(0);
        for name in ["package.json", "agent/mine.md", "skills/my-skill", "plugins/mine.ts"] {
            assert!(notice.contains(name), "{name}: {notice}");
        }
        assert!(notice.contains("does not read the team.opencode key"), "{notice}");
        assert!(!notice.contains("bee-"), "{notice}");
        assert_eq!(
            tree_snapshot(&here(&fx, ".opencode")).len(),
            4,
            "only the user files stay: {a}"
        );
        assert_eq!(retired_rows(&a), vec![]);
        assert_settled(&fx);
    }

    #[test]
    fn a_verify_skill_goes_with_its_ledger_row_only_when_unchanged() {
        for edited in [false, true] {
            let fx = fixture();
            apply(&fx, &[]);
            let rel = ".opencode/skills/verify-app";
            put(&fx, &format!("{rel}/SKILL.md"), if edited { b"mine\n" } else { b"drive\n" });
            let path = fx.repo.join(".bee").join("onboarding.json");
            let mut ledger = read_json(&path);
            ledger["managed"]["verify_skills"] =
                json!({rel: {"SKILL.md": super::super::util::sha256_bytes(b"drive\n")}});
            write(&path, &format!("{}\n", serde_json::to_string_pretty(&ledger).unwrap()));
            repo_init(&fx);
            commit(&fx);

            let a = apply(&fx, &[]);

            let after = read_json(&path);
            assert_eq!(here(&fx, rel).exists(), edited, "{a}");
            assert_eq!(!after["managed"]["verify_skills"][rel].is_null(), edited, "{after}");
            if edited {
                assert_kept(&a, "edited", rel);
            }
            assert_settled(&fx);
        }
    }

    #[test]
    fn ledger_rows_go_when_the_folder_was_already_gone() {
        let fx = fixture();
        apply(&fx, &[]);
        let path = fx.repo.join(".bee").join("onboarding.json");
        let mut ledger = read_json(&path);
        ledger["managed"]["verify_skills"] =
            json!({".opencode/skills/verify-app": {"SKILL.md": "abc"}});
        write(&path, &format!("{}\n", serde_json::to_string_pretty(&ledger).unwrap()));

        let a = apply(&fx, &[]);

        let after = read_json(&path);
        assert!(after["managed"]["verify_skills"].is_null(), "{after}");
        assert_eq!(retired_rows(&a), vec![]);
        assert_eq!(retired_notices(&a), Vec::<String>::new());
        assert_settled(&fx);
    }

    #[test]
    fn a_skill_with_no_sidecar_is_proven_by_the_tag_of_its_stamp() {
        let fx = fixture();
        super::unmarked_marker::tag_source(&fx, VERSION);
        apply(&fx, &[]);
        put(&fx, ".opencode/skills/bee-hive/SKILL.md", b"hive\n");
        put(&fx, ".opencode/skills/bee-hive/references/r.md", b"ref\n");
        put(&fx, STAMP, format!("{{\"version\":\"{VERSION}\"}}\n").as_bytes());
        repo_init(&fx);
        commit(&fx);

        let a = apply(&fx, &[]);

        assert_eq!(retired_items(&a, "applied"), vec![HIVE, STAMP], "{a}");
        assert!(!fx.repo.join(".opencode").exists());
    }

    #[test]
    fn a_project_in_a_subfolder_leaves_the_folder_of_the_outer_repo() {
        let fx = uncommitted_project();
        let outer = fx.repo.parent().unwrap().to_path_buf();
        let outer_skill = outer.join(HIVE).join("SKILL.md");
        write(&outer_skill, "outer\n");
        git_ok(&outer, &["init", "-q"]);
        git_ok(&outer, &["config", "core.autocrlf", "false"]);
        git_ok(&outer, &["add", "-A", "-f", ".opencode", "repo/.opencode"]);
        git_ok(
            &outer,
            &[
                "-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c",
                "commit.gpgsign=false", "commit", "-q", "-m", "state",
            ],
        );

        let a = apply(&fx, &[]);

        assert_eq!(retired_rows(&a), vec![], "{a}");
        assert!(!fx.repo.join(".opencode").exists(), "{a}");
        assert_eq!(std::fs::read_to_string(&outer_skill).unwrap(), "outer\n");
    }

    #[cfg(unix)]
    #[test]
    fn an_unreadable_file_or_folder_keeps_its_skill() {
        use std::os::unix::fs::PermissionsExt;
        for (rel, open) in [("SKILL.md", 0o644), ("references", 0o755)] {
            let fx = old_project();
            let locked = here(&fx, &format!("{HIVE}/{rel}"));
            let mode =
                |bits| std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(bits));
            let before = tree_snapshot(&here(&fx, HIVE));
            mode(0).unwrap();
            if std::fs::read(&locked).is_ok() || std::fs::read_dir(&locked).is_ok() {
                return;
            }

            let a = apply(&fx, &[]);

            mode(open).unwrap();
            assert_kept(&a, "edited", HIVE);
            assert_eq!(tree_snapshot(&here(&fx, HIVE)), before, "{rel}");
            assert!(!here(&fx, CURATING).exists(), "{rel}: {a}");
            assert!(here(&fx, SIDECAR).is_file() && here(&fx, STAMP).is_file(), "{rel}: {a}");
        }
    }

    #[test]
    fn a_blob_that_git_cannot_read_keeps_its_skill() {
        let fx = old_project();
        let out = std::process::Command::new("git")
            .args(["rev-parse", &format!("HEAD:{HIVE}/SKILL.md")])
            .current_dir(&fx.repo)
            .output()
            .unwrap();
        let oid = String::from_utf8(out.stdout).unwrap().trim().to_string();
        let object = fx.repo.join(".git").join("objects").join(&oid[..2]).join(&oid[2..]);
        std::fs::rename(&object, fx.repo.parent().unwrap().join("aside")).unwrap();
        let before = tree_snapshot(&here(&fx, HIVE));

        let a = apply(&fx, &[]);

        assert_kept(&a, "no-git", HIVE);
        assert_eq!(tree_snapshot(&here(&fx, HIVE)), before);
        assert!(!here(&fx, CURATING).exists(), "{a}");
    }

    #[cfg(unix)]
    #[test]
    fn a_pipe_in_a_skill_keeps_the_skill() {
        let fx = old_project();
        let pipe = here(&fx, &format!("{HIVE}/pipe"));
        assert!(std::process::Command::new("mkfifo").arg(&pipe).status().unwrap().success());

        let a = apply(&fx, &[]);

        assert_kept(&a, "not-committed", HIVE);
        assert!(pipe.symlink_metadata().is_ok());
        assert!(here(&fx, &format!("{HIVE}/SKILL.md")).is_file());
        assert!(!here(&fx, CURATING).exists(), "{a}");
    }

    #[cfg(unix)]
    #[test]
    fn a_live_link_to_nothing_blocks_no_removal_and_a_link_loop_keeps_every_unit() {
        for (target, looped) in [("nowhere", false), ("mine", true)] {
            let fx = old_project();
            std::os::unix::fs::symlink(target, here(&fx, ".agents/skills/mine")).unwrap();
            let before = tree_snapshot(&here(&fx, ".opencode"));

            let a = apply(&fx, &[]);

            if looped {
                for name in [HIVE, CURATING, PLUGIN, SCOUT] {
                    assert_kept(&a, "linked", name);
                }
                assert_eq!(tree_snapshot(&here(&fx, ".opencode")), before);
            } else {
                assert!(!fx.repo.join(".opencode").exists(), "{a}");
            }
        }
    }

    #[test]
    fn the_plugin_and_agents_of_each_older_release_go_and_an_edited_one_stays() {
        let mut agents = std::collections::BTreeSet::new();
        for tag in ["v2.4.5", "v2.41.0", "v2.52.0", "v2.113.0"] {
            let listing = real_repo(&[
                "ls-tree", "-r", "--full-tree", "--name-only", tag, "--", ".opencode/agent", PLUGIN,
            ]);
            let files: Vec<String> =
                String::from_utf8(listing).unwrap().lines().map(str::to_string).collect();
            agents.extend(files.iter().filter(|f| *f != PLUGIN).cloned());
            for edited in [false, true] {
                let fx = fixture();
                apply(&fx, &[]);
                for rel in &files {
                    let mut bytes = real_repo(&["show", &format!("{tag}:{rel}")]);
                    if edited {
                        bytes.extend_from_slice(b"mine\n");
                    }
                    put(&fx, rel, &bytes);
                }
                repo_init(&fx);
                commit(&fx);

                let a = apply(&fx, &[]);

                if edited {
                    for rel in &files {
                        assert_kept(&a, "edited", rel);
                        assert!(here(&fx, rel).is_file(), "{tag}: {rel}");
                    }
                } else {
                    assert_eq!(retired_rows(&a), vec![], "{tag}: {a}");
                    assert!(!fx.repo.join(".opencode").exists(), "{tag}: {a}");
                }
            }
        }
        for name in ["bee-build", "bee-extract", "bee-gather", "bee-review", "bee-worker"] {
            assert!(agents.contains(&format!(".opencode/agent/{name}.md")), "{name}: {agents:?}");
        }
    }

    #[test]
    fn an_uncommitted_sidecar_or_stamp_stays_alone_and_is_named() {
        for mark in [SIDECAR, STAMP] {
            let fx = old_project();
            let mut bytes = released(mark);
            bytes.push(b'\n');
            put(&fx, mark, &bytes);

            let a = apply(&fx, &[]);

            assert_kept(&a, "not-committed", mark);
            let left = tree_snapshot(&here(&fx, ".opencode"));
            assert_eq!(left.len(), 1, "{mark}: {left:?}");
            assert_eq!(std::fs::read(here(&fx, mark)).unwrap(), bytes);
        }
    }

    #[test]
    fn a_sidecar_that_names_another_runtime_proves_no_skill() {
        let fx = uncommitted_project();
        let mut sidecar: Value = serde_json::from_slice(&released(SIDECAR)).unwrap();
        sidecar["target_runtime"] = json!("claude");
        put(&fx, SIDECAR, format!("{sidecar}\n").as_bytes());
        repo_init(&fx);
        commit(&fx);

        let a = apply(&fx, &[]);

        assert_kept(&a, "edited", HIVE);
        assert_kept(&a, "edited", CURATING);
        assert_eq!(retired_items(&a, "applied"), vec![PLUGIN, SCOUT], "{a}");
        assert!(here(&fx, &format!("{HIVE}/SKILL.md")).is_file());
    }

    #[test]
    fn a_committed_crlf_verify_skill_is_proven_by_its_lf_hashes() {
        let fx = fixture();
        apply(&fx, &[]);
        let rel = ".opencode/skills/verify-app";
        put(&fx, &format!("{rel}/SKILL.md"), b"drive\r\napp\r\n");
        let path = fx.repo.join(".bee").join("onboarding.json");
        let mut ledger = read_json(&path);
        ledger["managed"]["verify_skills"] =
            json!({rel: {"SKILL.md": super::super::util::sha256_bytes(b"drive\napp\n")}});
        write(&path, &format!("{}\n", serde_json::to_string_pretty(&ledger).unwrap()));
        repo_init(&fx);
        commit(&fx);

        let a = apply(&fx, &[]);

        assert_eq!(retired_items(&a, "applied"), vec![rel], "{a}");
        assert!(!fx.repo.join(".opencode").exists());
        assert!(read_json(&path)["managed"]["verify_skills"][rel].is_null());
    }

    fn downgrade(fx: &Fixture) {
        for root in [".claude", ".agents"] {
            put(fx, &format!("{root}/skills/.bee-skills-version.json"), b"{\"version\":\"999.0.0\"}\n");
        }
    }

    fn unproven_row(name: &str) -> (String, String) {
        (
            "edited".into(),
            format!("{name}: edited, or bee cannot prove that it is unchanged - it stays untouched; keep it as your own file, or delete it"),
        )
    }

    #[test]
    fn one_forced_downgrade_removes_the_files_and_gives_the_notice() {
        let fx = old_project();
        downgrade(&fx);
        let path = fx.repo.join(".bee").join("onboarding.json");
        let mut ledger = read_json(&path);
        ledger["managed"]["verify_skills"] =
            json!({".opencode/skills/verify-app": {"SKILL.md": "abc"}});
        write(&path, &format!("{}\n", serde_json::to_string_pretty(&ledger).unwrap()));

        let p = plan(&fx, &["--force-downgrade"]);
        assert_eq!(retired_items(&p, "plan").len(), 6, "{p}");
        assert_eq!(retired_notices(&p).len(), 1, "{p}");

        let a = apply(&fx, &["--force-downgrade"]);

        assert_eq!(retired_items(&a, "applied"), retired_items(&p, "plan"), "{a}");
        assert!(retired_notices(&a)[0].contains(&format!("removed {} file(s)", old_files().len())));
        assert_eq!(a["recheck"], "up_to_date", "{a}");
        assert!(!fx.repo.join(".opencode").exists());
        assert!(read_json(&path)["managed"]["verify_skills"].is_null());
        assert_settled(&fx);
    }

    #[cfg(unix)]
    struct Mode(PathBuf);

    #[cfg(unix)]
    impl Mode {
        fn set(path: PathBuf, bits: u32) -> Self {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(bits)).unwrap();
            Mode(path)
        }

        fn enforced(&self) -> bool {
            std::fs::read_dir(&self.0).is_err()
                || std::fs::symlink_metadata(self.0.join(".")).is_err()
        }
    }

    #[cfg(unix)]
    impl Drop for Mode {
        fn drop(&mut self) {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755));
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_bee_cannot_read_is_named_once_and_nothing_under_it_goes() {
        for rel in [".opencode", ".opencode/skills", ".opencode/agent", ".opencode/plugins"] {
            for bits in [0o000, 0o600, 0o300] {
                let fx = old_project();
                let before = tree_snapshot(&here(&fx, rel));
                let mode = Mode::set(here(&fx, rel), bits);
                if !mode.enforced() {
                    return;
                }
                let case = format!("{rel} {bits:o}");

                let p = plan(&fx, &[]);
                let a = apply(&fx, &[]);
                let again = apply(&fx, &[]);
                drop(mode);

                for payload in [&p, &a, &again] {
                    assert_eq!(retired_rows(payload), vec![unproven_row(rel)], "{case}: {payload}");
                    let notice = retired_notices(payload);
                    assert_eq!(notice.len(), 1, "{case}: {payload}");
                    assert!(!notice[0].contains("not from bee"), "{case}: {notice:?}");
                }
                assert_eq!(again["applied"], json!([]), "{case}: {again}");
                assert_eq!(tree_snapshot(&here(&fx, rel)), before, "{case}");
                assert_eq!(here(&fx, PLUGIN).exists(), matches!(rel, ".opencode" | ".opencode/plugins"), "{case}");
                assert_eq!(here(&fx, SCOUT).exists(), matches!(rel, ".opencode" | ".opencode/agent"), "{case}");
                assert_eq!(here(&fx, HIVE).exists(), matches!(rel, ".opencode" | ".opencode/skills"), "{case}");
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_loses_its_read_bit_after_the_plan_keeps_its_unit() {
        let fx = old_project();
        let mut mode = None;

        let (applied, rows, notice) = apply_after_plan(&fx, || {
            mode = Some(Mode::set(here(&fx, ".opencode/agent"), 0o300));
        });
        if !mode.as_ref().unwrap().enforced() {
            return;
        }
        drop(mode);

        assert!(!applied.contains(&SCOUT.to_string()), "{applied:?}");
        assert!(here(&fx, SCOUT).is_file());
        assert!(rows_text(&rows).contains(SCOUT), "{rows:?}");
        assert!(notice.contains("removed"), "{notice}");
    }

    #[test]
    fn a_folder_in_place_of_a_bee_file_stays_and_is_named() {
        for skill_stays in [false, true] {
            for rel in [PLUGIN, SCOUT, SIDECAR, STAMP] {
                let fx = old_project();
                std::fs::remove_file(here(&fx, rel)).unwrap();
                put(&fx, &format!("{rel}/mine.txt"), b"mine\n");
                if skill_stays {
                    put(&fx, &format!("{HIVE}/mine.md"), b"mine\n");
                }
                let case = format!("{rel} {skill_stays}");

                for payload in [plan(&fx, &[]), apply(&fx, &[])] {
                    let rows = retired_rows(&payload);
                    assert!(rows.iter().any(|(_, text)| text.contains(rel)), "{case}: {rows:?}");
                    assert_eq!(retired_notices(&payload).len(), 1, "{case}");
                }
                assert_eq!(
                    std::fs::read(here(&fx, &format!("{rel}/mine.txt"))).unwrap(),
                    b"mine\n",
                    "{case}"
                );
                assert_settled(&fx);
            }
        }
    }

    #[test]
    fn a_file_in_place_of_a_skill_folder_stays_and_is_named() {
        for alone in [true, false] {
            let fx = if alone {
                let fx = fixture();
                apply(&fx, &[]);
                fx
            } else {
                let fx = old_project();
                std::fs::rename(here(&fx, HIVE), fx.root.parent().unwrap().join("aside")).unwrap();
                fx
            };
            put(&fx, HIVE, b"mine\n");

            for payload in [plan(&fx, &[]), apply(&fx, &[])] {
                let rows = retired_rows(&payload);
                assert!(rows.iter().any(|(_, text)| text.contains(HIVE)), "{alone}: {payload}");
                let notice = retired_notices(&payload);
                assert_eq!(notice.len(), 1, "{alone}: {payload}");
                assert!(!notice[0].contains("skills/bee-hive"), "{alone}: {notice:?}");
            }
            assert_eq!(std::fs::read(here(&fx, HIVE)).unwrap(), b"mine\n", "{alone}");
            assert_settled(&fx);
        }
    }

    #[test]
    fn a_file_in_place_of_a_folder_is_the_one_path_named() {
        for rel in [".opencode", ".opencode/skills", ".opencode/agent", ".opencode/plugins"] {
            let fx = old_project();
            std::fs::rename(here(&fx, rel), fx.root.parent().unwrap().join("aside")).unwrap();
            put(&fx, rel, b"mine\n");

            for payload in [plan(&fx, &[]), apply(&fx, &[])] {
                assert_eq!(retired_rows(&payload), vec![unproven_row(rel)], "{rel}: {payload}");
                let notice = retired_notices(&payload);
                assert_eq!(notice.len(), 1, "{rel}: {payload}");
                assert!(!notice[0].contains("not from bee"), "{rel}: {notice:?}");
            }
            assert_eq!(std::fs::read(here(&fx, rel)).unwrap(), b"mine\n", "{rel}");
            assert_settled(&fx);
        }
    }

    #[test]
    fn a_blocked_skill_sync_runs_no_cleanup() {
        let fx = old_project();
        for root in [".claude", ".agents"] {
            put(&fx, &format!("{root}/skills/.bee-skills-version.json"), b"{\"version\":\"999.0.0\"}\n");
        }

        let p = plan(&fx, &[]);

        assert_eq!(p["status"], "blocked_downgrade", "{p}");
        assert_eq!(retired_items(&p, "plan"), Vec::<String>::new());
        assert_eq!(retired_rows(&p), vec![]);
        assert_eq!(retired_notices(&p), Vec::<String>::new());
    }

    #[test]
    fn a_block_that_no_flag_can_force_removes_and_promises_nothing() {
        let fx = old_project();
        for root in [".claude", ".agents"] {
            put(&fx, &format!("{root}/skills/.bee-skills-version.json"), b"{\"version\":\"odd\"}\n");
        }
        let before = tree_snapshot(&fx.repo);

        for extra in [&[][..], &["--force-downgrade"][..]] {
            let p = plan(&fx, extra);
            assert_eq!(p["status"], "blocked_downgrade", "{p}");
            assert_eq!(retired_items(&p, "plan"), Vec::<String>::new(), "{p}");
            assert_eq!(retired_notices(&p), Vec::<String>::new(), "{p}");
            let a = apply(&fx, extra);
            assert_eq!(a["status"], "blocked_downgrade", "{a}");
            assert_eq!(tree_snapshot(&fx.repo), before, "{extra:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_link_to_a_file_or_to_an_unreadable_folder_is_the_one_path_named() {
        for rel in [".opencode", ".opencode/skills", ".opencode/agent", ".opencode/plugins"] {
            for locked in [false, true] {
                let fx = old_project();
                let target = fx.root.parent().unwrap().join("target");
                let moved = fx.root.parent().unwrap().join("moved");
                std::fs::rename(here(&fx, rel), if locked { &target } else { &moved }).unwrap();
                if !locked {
                    std::fs::write(&target, "mine\n").unwrap();
                }
                std::os::unix::fs::symlink(&target, here(&fx, rel)).unwrap();
                let before = tree_snapshot(&target);
                let mode = locked.then(|| Mode::set(target.clone(), 0));
                if mode.as_ref().is_some_and(|m| !m.enforced()) {
                    return;
                }

                let payloads = [plan(&fx, &[]), apply(&fx, &[])];
                assert_settled(&fx);
                drop(mode);

                let case = format!("{rel} {locked}");
                for payload in &payloads {
                    let rows = retired_rows(payload);
                    assert_eq!(rows.len(), 1, "{case}: {rows:?}");
                    assert_eq!(rows[0].0, "linked", "{case}: {rows:?}");
                    assert!(rows[0].1.starts_with(&format!("{rel}: behind a link")), "{case}: {rows:?}");
                    assert_eq!(retired_notices(payload).len(), 1, "{case}: {payload}");
                }
                assert!(here(&fx, rel).is_symlink(), "{case}");
                assert_eq!(tree_snapshot(&target), before, "{case}");
                if !locked {
                    assert_eq!(std::fs::read(&target).unwrap(), b"mine\n", "{case}");
                }
            }
        }
    }

    #[test]
    fn a_kept_unit_prints_as_a_kept_line() {
        let fx = uncommitted_project();

        let p = plan(&fx, &[]);

        let lines = text_lines(&p);
        assert!(
            lines.iter().any(|l| l.starts_with("  kept  retired-opencode/no-git - ")),
            "{lines:?}"
        );
        assert!(
            lines.iter().any(|l| l.starts_with("notice: bee no longer supports OpenCode")),
            "{lines:?}"
        );
    }

    #[test]
    fn an_upgrade_of_a_verify_skill_with_an_opencode_block_blocks_nothing() {
        let fx = fixture();
        apply(&fx, &[]);
        write(
            &fx.repo.join(".bee/verify/verify-app/SKILL.md"),
            "drive\n<!-- bee:only opencode -->\nretired text\n<!-- bee:end -->\ntail\n",
        );
        bump_source(&fx);

        let a = apply(&fx, &[]);

        assert!(!a["skills"]["skipped"].to_string().contains("verify-app"), "{a}");
        for root in [".claude", ".agents"] {
            let body = std::fs::read_to_string(
                fx.repo.join(root).join("skills/verify-app/SKILL.md"),
            )
            .unwrap();
            assert_eq!(body, "drive\ntail\n", "{root}");
        }
    }

    const ELDER: &str = ".opencode/agent/bee-elder.md";

    fn elder_of(tag: &str) -> String {
        let spec = format!("{tag}:packages/bee/agents/bee-elder.md.tmpl");
        let template = String::from_utf8(real_repo(&["show", &spec])).unwrap();
        let (front, body) =
            template.strip_prefix("---\n").unwrap().split_once("\n---\n").unwrap();
        let description =
            front.lines().find_map(|l| l.strip_prefix("description:")).unwrap().trim();
        let deny: String = ["edit", "bash", "task", "todowrite", "webfetch", "websearch", "lsp"]
            .iter()
            .map(|tool| format!("  {tool}: deny\n"))
            .collect();
        format!(
            "---\ndescription: {description}\nmode: subagent\nmodel: opencode/big-pickle\npermission:\n{deny}---\n{body}"
        )
    }

    fn committed_elder(bytes: &str) -> Fixture {
        let fx = fixture();
        apply(&fx, &[]);
        put(&fx, ELDER, bytes.as_bytes());
        repo_init(&fx);
        commit(&fx);
        fx
    }

    #[test]
    fn the_elder_file_of_each_release_goes_and_an_edited_one_stays() {
        for tag in ["v2.75.0", "v2.110.0", RELEASE] {
            let fx = uncommitted_project();
            put(&fx, ELDER, elder_of(tag).as_bytes());
            repo_init(&fx);
            commit(&fx);

            let a = apply(&fx, &[]);

            assert!(retired_items(&a, "applied").contains(&ELDER.to_string()), "{tag}: {a}");
            assert!(!retired_notices(&a)[0].contains("not from bee"), "{tag}: {a}");
            assert!(!fx.repo.join(".opencode").exists(), "{tag}: {a}");

            let fx = committed_elder(&elder_of(tag));

            let a = apply(&fx, &[]);

            assert_eq!(retired_items(&a, "applied"), vec![ELDER], "{tag}: {a}");
            let notice = retired_notices(&a);
            assert_eq!(notice.len(), 1, "{tag}: {a}");
            assert!(notice[0].contains("removed 1 file(s)"), "{tag}: {notice:?}");
            assert!(!fx.repo.join(".opencode").exists(), "{tag}: {a}");
            assert_settled(&fx);

            let edited = format!("{}mine\n", elder_of(tag));
            let fx = committed_elder(&edited);

            let a = apply(&fx, &[]);

            assert_kept(&a, "edited", ELDER);
            assert!(!retired_notices(&a)[0].contains("not from bee"), "{tag}: {a}");
            assert_eq!(std::fs::read_to_string(here(&fx, ELDER)).unwrap(), edited, "{tag}");
            assert_settled(&fx);
        }
    }
}
