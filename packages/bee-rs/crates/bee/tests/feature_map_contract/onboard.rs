use super::Project;
use serde_json::{json, Value};
use std::process::Command;
use std::time::{Duration, Instant};

const SKILL: &str = ".bee/verify/verify-app/SKILL.md";
const INDEX: &str = ".bee/verify/verify-app/features/README.md";
const COPY: &str = ".claude/skills/verify-app/SKILL.md";
const LINE: &str = "bee fills this project's feature map";

fn fresh() -> Project {
    let project = Project::new();
    std::fs::remove_file(project.root.join(".bee/onboarding.json")).unwrap();
    project
}

fn onboard(project: &Project, args: &[&str]) -> Value {
    let home = project.root.parent().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_bee"))
        .args(["onboard", "--json", "--repo-root"])
        .arg(&project.root)
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .env("HOME", home)
        .env("BEEHIVE_CONFIG_DIR", home.join("config"))
        .env_remove("BEE_JS_ENTRY")
        .output()
        .unwrap();
    let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success(), "{said}");
    serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{said}"))
}

fn seeds(payload: &Value, key: &str) -> usize {
    payload[key].as_array().unwrap().iter().filter(|i| i["action"] == "seed_feature_map").count()
}

fn notices(payload: &Value) -> String {
    payload["notices"].to_string()
}

fn exists(project: &Project, path: &str) -> bool {
    project.root.join(path).exists()
}

fn settles(project: &Project) {
    let before = project.bytes();
    let again = onboard(project, &["--apply"]);
    assert_eq!(again["recheck"], "up_to_date", "{again}");
    assert_eq!(seeds(&again, "applied"), 0, "{again}");
    let after = project.bytes();
    let changed: Vec<_> = before.keys().chain(after.keys()).filter(|k| before.get(*k) != after.get(*k)).collect();
    assert!(changed.is_empty(), "{changed:?}");
    assert_eq!(onboard(project, &[])["status"], "up_to_date");
}

#[test]
fn a_first_onboard_seeds_the_map_once() {
    let project = fresh();
    project.write("apps/api/package.json", r#"{"name":"api","bin":{"serve":"s.js"}}"#);
    project.commit();
    let before = project.bytes();
    let preview = onboard(&project, &[]);
    assert_eq!(seeds(&preview, "plan"), 1, "{preview}");
    assert!(notices(&preview).contains(LINE), "{preview}");
    assert_eq!(project.bytes(), before);

    let applied = onboard(&project, &["--apply"]);
    assert_eq!(applied["recheck"], "up_to_date", "{applied}");
    assert_eq!(seeds(&applied, "applied"), 1, "{applied}");
    assert!(notices(&applied).contains(LINE), "{applied}");
    assert!(!notices(&applied).contains("bee-verif"), "{applied}");
    assert!(project.read(SKILL).contains("disable-model-invocation: true"));
    assert!(project.read(INDEX).contains("- `apps/api`: package api, entry serve"), "{}", project.read(INDEX));
    assert_eq!(project.read(COPY), project.read(SKILL));
    assert_eq!(std::fs::read_dir(project.root.join(".bee/verify/verify-app/features")).unwrap().count(), 1);
    settles(&project);
}

#[test]
fn an_upgrade_seeds_and_the_write_switch_and_verify_only_do_not() {
    let project = fresh();
    project.write(".bee/config.json", r#"{"feature_map":{"write":"off"}}"#);
    project.commit();
    let off = onboard(&project, &["--apply"]);
    assert_eq!(seeds(&off, "applied"), 0, "{off}");
    assert!(!exists(&project, SKILL));
    assert!(!notices(&off).contains(LINE), "{off}");
    assert!(notices(&off).contains("feature_map.write is \\\"off\\\""), "{off}");
    project.write(".bee/config.json", "{}");
    onboard(&project, &["--verify-only", "--apply"]);
    assert!(!exists(&project, SKILL));

    let preview = onboard(&project, &[]);
    assert_eq!(preview["status"], "changes_needed", "{preview}");
    assert_eq!(seeds(&preview, "plan"), 1, "{preview}");
    onboard(&project, &["--apply"]);
    assert!(exists(&project, SKILL) && exists(&project, INDEX) && exists(&project, COPY));
    assert!(project.read(INDEX).ends_with("## Discovered areas\n"), "{}", project.read(INDEX));
    settles(&project);
}

#[test]
fn a_verify_app_of_the_project_keeps_each_byte_and_gets_the_index() {
    let project = fresh();
    let own = "---\nname: verify-app\ndescription: Drive the product.\n---\n\nRun `make drive`.\n";
    let page = "# Sending\n\nSend a draft.\n";
    project.write(SKILL, own);
    project.write(".bee/verify/verify-app/features/sending.md", page);
    project.write(".bee/verify/verify-other/SKILL.md", "---\nname: verify-other\ndescription: Another.\n---\n");
    project.commit();
    let applied = onboard(&project, &["--apply"]);
    assert_eq!(applied["recheck"], "up_to_date", "{applied}");
    assert_eq!(project.read(SKILL), own);
    assert_eq!(project.read(".bee/verify/verify-app/features/sending.md"), page);
    assert!(project.read(INDEX).contains("- [Sending](sending.md)"), "{}", project.read(INDEX));
    assert_eq!(project.read(".claude/skills/verify-app/features/README.md"), project.read(INDEX));
    assert!(exists(&project, ".claude/skills/verify-other/SKILL.md"));
    assert!(!notices(&applied).contains(LINE), "{applied}");
    assert!(notices(&applied).contains("bee-verify-upkeep"), "{applied}");
    settles(&project);
}

#[test]
fn other_skills_stay_and_the_scaffold_joins_them() {
    let project = fresh();
    let other = "---\nname: verify-other\ndescription: Another.\n---\n";
    project.write(".bee/verify/verify-other/SKILL.md", other);
    project.commit();
    onboard(&project, &["--apply"]);
    assert_eq!(project.read(".bee/verify/verify-other/SKILL.md"), other);
    assert!(exists(&project, SKILL) && exists(&project, COPY));
    settles(&project);
}

#[test]
fn a_verify_app_that_is_a_file_is_left_alone() {
    let project = fresh();
    project.write(".bee/verify/verify-app", "mine\n");
    project.commit();
    let applied = onboard(&project, &["--apply"]);
    assert_eq!(applied["recheck"], "up_to_date", "{applied}");
    assert!(applied["skills"]["skipped"].to_string().contains("not a plain directory"), "{applied}");
    assert_eq!(project.read(".bee/verify/verify-app"), "mine\n");
}

#[test]
fn three_hundred_packages_give_forty_areas_and_the_rest_as_a_number() {
    let project = Project::new();
    for n in 0..300 {
        project.write(&format!("packages/p{n:03}/package.json"), &json!({"name": format!("p{n:03}")}).to_string());
    }
    project.commit();
    let start = Instant::now();
    let (code, out) = project.map(&["--apply"]);
    let took = start.elapsed();
    assert_eq!(code, 0, "{out}");
    let index = project.read(INDEX);
    assert_eq!(index.matches("- `packages/").count(), 40, "{index}");
    let areas = index.split_once("## Discovered areas\n").unwrap().1;
    assert_eq!(areas.lines().filter(|line| line.starts_with("- ")).count(), 40, "{index}");
    assert!(areas.ends_with("\n\n260 more areas were left out.\n"), "{index}");
    assert!(took < Duration::from_secs(2), "{took:?}");
}
