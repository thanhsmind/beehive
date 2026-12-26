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
    assert!(notices(&applied).contains("bee verify upkeep") && notices(&applied).contains("/bee-verify-upkeep"), "{applied}");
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

const RECORD_BLOCK: &str = ".bee/onboarding.json.tmp";
const EDITS: &str = "has edits bee did not write";

fn seeded() -> Project {
    let project = fresh();
    project.commit();
    onboard(&project, &["--apply"]);
    project
}

fn change(project: &Project, path: &str, line: &str) {
    let text = project.read(path);
    project.write(path, &format!("{text}\n{line}\n"));
}

fn stopped_before_the_record(project: &Project, args: &[&str]) {
    let record = project.read(".bee/onboarding.json");
    std::fs::create_dir(project.root.join(RECORD_BLOCK)).unwrap();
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
    std::fs::remove_dir(project.root.join(RECORD_BLOCK)).unwrap();
    assert!(!out.status.success(), "{}", String::from_utf8_lossy(&out.stdout));
    assert_eq!(project.read(".bee/onboarding.json"), record);
}

fn repairs_after_stops(args: &[&str]) {
    let project = seeded();
    for line in ["second", "third"] {
        change(&project, SKILL, line);
        stopped_before_the_record(&project, args);
        assert_eq!(project.read(COPY), project.read(SKILL));
    }
    change(&project, SKILL, "fourth");
    let repaired = onboard(&project, args);
    assert!(!repaired.to_string().contains(EDITS), "{repaired}");
    assert_eq!(project.read(COPY), project.read(SKILL));
    change(&project, SKILL, "fifth");
    let later = onboard(&project, args);
    assert!(!later.to_string().contains(EDITS), "{later}");
    assert_eq!(project.read(COPY), project.read(SKILL));
}

#[test]
fn a_render_that_stopped_before_its_record_is_repaired() {
    repairs_after_stops(&["--verify-only", "--apply"]);
}

#[test]
fn an_onboard_that_stopped_before_its_record_is_repaired() {
    repairs_after_stops(&["--apply"]);
}

#[test]
fn a_run_with_nothing_to_copy_repairs_the_record_of_a_stopped_run() {
    let project = seeded();
    change(&project, SKILL, "second");
    stopped_before_the_record(&project, &["--verify-only", "--apply"]);
    onboard(&project, &["--verify-only", "--apply"]);
    change(&project, SKILL, "third");
    let later = onboard(&project, &["--verify-only", "--apply"]);
    assert!(!later.to_string().contains(EDITS), "{later}");
    assert_eq!(project.read(COPY), project.read(SKILL));
    settles(&project);
}

#[test]
fn an_edit_of_the_owner_after_a_stopped_run_is_kept_and_named() {
    let project = seeded();
    change(&project, SKILL, "second");
    stopped_before_the_record(&project, &["--verify-only", "--apply"]);
    change(&project, COPY, "owner");
    let mine = project.read(COPY);
    change(&project, SKILL, "third");
    for args in [&["--verify-only", "--apply"][..], &["--apply"][..]] {
        let kept = onboard(&project, args);
        assert!(kept.to_string().contains(EDITS), "{kept}");
        assert!(kept.to_string().contains(".claude/skills/verify-app"), "{kept}");
        assert_eq!(project.read(COPY), mine);
    }
}

const OLD_RECORD: &str = ".bee/onboarding.json";

fn marked(line: &str) -> String {
    format!("---\nname: verify-app\ndescription: Drive.\n---\n<!-- bee:only claude -->\nclaude {line}\n<!-- bee:end -->\n<!-- bee:only codex -->\ncodex {line}\n<!-- bee:end -->\n")
}

fn revised(project: &Project, line: &str) {
    project.write(SKILL, &marked(line));
    project.commit();
}

fn behind_its_record() -> Project {
    let project = seeded();
    revised(&project, "first");
    onboard(&project, &["--apply"]);
    let record = project.read(OLD_RECORD);
    revised(&project, "second");
    onboard(&project, &["--apply"]);
    project.write(OLD_RECORD, &record);
    project.commit();
    project
}

#[test]
fn a_copy_of_a_committed_version_is_updated_past_an_old_record() {
    for args in [&["--verify-only", "--apply"][..], &["--apply"][..]] {
        let project = behind_its_record();
        revised(&project, "third");
        let done = onboard(&project, args);
        assert!(!done.to_string().contains(EDITS), "{done}");
        assert!(project.read(COPY).contains("claude third"), "{}", project.read(COPY));
        assert!(project.read(".agents/skills/verify-app/SKILL.md").contains("codex third"));
        settles(&project);
    }
}

#[test]
fn a_copy_equal_to_its_source_gets_its_record_and_nothing_else() {
    for args in [&["--verify-only"][..], &[][..]] {
        let project = behind_its_record();
        let before = project.bytes();
        let preview = onboard(&project, args);
        let plan = preview["plan"].to_string();
        assert!(plan.contains("record_verify_skill") && !plan.contains("copy_verify_skill"), "{preview}");
        assert_eq!(preview["status"], "changes_needed", "{preview}");
        assert_eq!(project.bytes(), before);
        let mut apply = args.to_vec();
        apply.push("--apply");
        let done = onboard(&project, &apply);
        assert!(done["applied"].to_string().contains("record_verify_skill"), "{done}");
        let after = project.bytes();
        let changed: Vec<_> = after.keys().filter(|k| before.get(*k) != after.get(*k)).collect();
        assert_eq!(changed, [&project.root.join(OLD_RECORD)], "{done}");
        settles(&project);
    }
}

#[test]
fn an_edit_of_the_owner_beside_an_old_copy_is_kept_and_named() {
    let project = behind_its_record();
    let index = project.read(INDEX);
    project.write(INDEX, &format!("{index}\nsecond line\n"));
    project.commit();
    onboard(&project, &["--apply"]);
    project.write(INDEX, &format!("{index}\nthird line\n"));
    revised(&project, "third");
    change(&project, COPY, "owner");
    let mine = project.read(COPY);
    let old_index = project.read(".claude/skills/verify-app/features/README.md");
    for args in [&["--verify-only", "--apply"][..], &["--apply"][..]] {
        let kept = onboard(&project, args).to_string();
        assert!(kept.contains(EDITS) && kept.contains("(SKILL.md)"), "{kept}");
        assert_eq!(project.read(COPY), mine);
        assert_eq!(project.read(".claude/skills/verify-app/features/README.md"), old_index);
    }
}

fn keeps_the_present_rule(project: &Project) {
    let mine = project.read(COPY);
    let kept = onboard(project, &["--verify-only", "--apply"]).to_string();
    assert!(kept.contains(EDITS), "{kept}");
    assert_eq!(project.read(COPY), mine);
}

#[test]
fn no_git_a_shallow_clone_or_an_untracked_source_keeps_the_present_rule() {
    let project = behind_its_record();
    revised(&project, "third");
    std::fs::rename(project.root.join(".git"), project.root.join("../kept-git")).unwrap();
    keeps_the_present_rule(&project);

    let project = behind_its_record();
    revised(&project, "third");
    let head = Command::new("git").args(["rev-parse", "HEAD"]).current_dir(&project.root).output().unwrap();
    project.write(".git/shallow", &String::from_utf8_lossy(&head.stdout));
    keeps_the_present_rule(&project);

    let project = behind_its_record();
    revised(&project, "third");
    project.git(&["rm", "-q", "--cached", SKILL]);
    keeps_the_present_rule(&project);
}

const LEADS_OUT: &str = "leads out of the project through a link";

fn files(dir: &std::path::Path) -> Vec<(std::path::PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap().map(Result::unwrap) {
        if entry.file_type().unwrap().is_dir() {
            out.extend(files(&entry.path()));
        } else {
            out.push((entry.path(), std::fs::read(entry.path()).unwrap()));
        }
    }
    out.sort();
    out
}

#[cfg(unix)]
fn link(project: &Project, at: &str, to: &std::path::Path) {
    let at = project.root.join(at);
    std::fs::rename(&at, project.root.parent().unwrap().join("moved")).unwrap();
    std::os::unix::fs::symlink(to, &at).unwrap();
}

#[cfg(unix)]
#[test]
fn a_copy_behind_a_link_that_leads_out_is_left_alone_and_named() {
    for at in [".claude", ".claude/skills"] {
        let project = seeded();
        let outside = project.root.parent().unwrap().join("outside");
        let copy = outside.join(COPY.strip_prefix(at).unwrap().trim_start_matches('/'));
        std::fs::create_dir_all(copy.parent().unwrap()).unwrap();
        std::fs::write(&copy, project.read(COPY)).unwrap();
        link(&project, at, &outside);
        let before = files(&outside);
        change(&project, SKILL, "second");

        for args in [&["--verify-only"][..], &["--verify-only", "--apply"][..]] {
            let said = onboard(&project, args).to_string();
            assert!(said.contains(LEADS_OUT) && said.contains(".claude/skills/verify-app"), "{at} {args:?} {said}");
            assert_eq!(files(&outside), before, "{at} {args:?}");
        }
        assert_eq!(project.read(".agents/skills/verify-app/SKILL.md"), project.read(SKILL));

        let home = project.root.parent().unwrap();
        let full = Command::new(env!("CARGO_BIN_EXE_bee"))
            .args(["onboard", "--apply", "--json", "--repo-root"])
            .arg(&project.root)
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .env("HOME", home)
            .env("BEEHIVE_CONFIG_DIR", home.join("config"))
            .env_remove("BEE_JS_ENTRY")
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&full.stdout);
        assert!(said.contains("resolves outside the repo root"), "{at} {said}");
        assert_eq!(files(&outside), before, "{at}");

        let (code, out) = project.map(&["--apply"]);
        assert_eq!(code, 0, "{out}");
        assert!(out["limits"].to_string().contains(LEADS_OUT), "{out}");
        assert_eq!(files(&outside), before, "{at}");
    }
}

#[cfg(unix)]
#[test]
fn a_copy_behind_a_link_that_stays_inside_is_written() {
    let project = seeded();
    std::fs::create_dir_all(project.root.join("kept")).unwrap();
    std::fs::rename(project.root.join(".claude/skills/verify-app"), project.root.join("kept/verify-app")).unwrap();
    link(&project, ".claude/skills", std::path::Path::new("../kept"));
    change(&project, SKILL, "second");
    let said = onboard(&project, &["--verify-only", "--apply"]).to_string();
    assert!(!said.contains(LEADS_OUT), "{said}");
    assert_eq!(project.read("kept/verify-app/SKILL.md"), project.read(SKILL));
}

const JOURNAL: &str = ".bee/cache/onboard-copy-journal.json";

#[cfg(unix)]
fn mode(project: &Project, path: &str, bits: u32) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(project.root.join(path), std::fs::Permissions::from_mode(bits)).unwrap();
}

#[cfg(unix)]
#[test]
fn a_journal_or_a_copy_that_cannot_be_written_fails_and_names_the_file() {
    for blocked in [JOURNAL, COPY] {
        let project = seeded();
        let folder = ".claude/skills/verify-app";
        if blocked == COPY {
            mode(&project, folder, 0o555);
        } else {
            std::fs::create_dir_all(project.root.join(blocked)).unwrap();
        }
        change(&project, SKILL, "second");
        let home = project.root.parent().unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_bee"))
            .args(["onboard", "--verify-only", "--apply", "--json", "--repo-root"])
            .arg(&project.root)
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .env("HOME", home)
            .env("BEEHIVE_CONFIG_DIR", home.join("config"))
            .env_remove("BEE_JS_ENTRY")
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&out.stdout);
        assert_eq!(out.status.code(), Some(1), "{said}");
        assert!(said.contains("\"failed\"") && said.contains(blocked), "{blocked} {said}");

        let (code, out) = project.map(&["--apply"]);
        assert_eq!(code, 1, "{blocked} {out}");
        assert!(out.to_string().contains(blocked), "{blocked} {out}");
        mode(&project, folder, 0o755);
    }
}

const RENDER: [&str; 2] = ["--verify-only", "--apply"];

#[cfg(target_os = "linux")]
#[test]
fn a_line_saved_in_a_copy_while_a_render_waits_is_kept_and_named() {
    use std::io::Write;
    let project = seeded();
    change(&project, SKILL, "second");
    let mut held = std::fs::File::options().append(true).open(project.root.join(COPY)).unwrap();
    let said = std::thread::scope(|scope| {
        let render = scope.spawn(|| onboard(&project, &RENDER).to_string());
        std::thread::sleep(Duration::from_millis(500));
        held.write_all(b"a line of a person\n").unwrap();
        drop(held);
        render.join().unwrap()
    });
    assert!(said.contains(EDITS), "{said}");
    assert_eq!(project.read(COPY).matches("a line of a person").count(), 1);
    let again = onboard(&project, &RENDER).to_string();
    assert!(again.contains(EDITS), "{again}");
    assert_eq!(project.read(COPY).matches("a line of a person").count(), 1);
    assert_eq!(project.read(".agents/skills/verify-app/SKILL.md"), project.read(SKILL));
}

#[cfg(target_os = "linux")]
#[test]
fn a_copy_that_stays_held_open_is_not_written_and_is_named() {
    let project = seeded();
    let before = project.read(COPY);
    change(&project, SKILL, "second");
    let held = std::fs::File::options().append(true).open(project.root.join(COPY)).unwrap();
    let home = project.root.parent().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_bee"))
        .args(["onboard", "--verify-only", "--apply", "--json", "--repo-root"])
        .arg(&project.root)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .env("HOME", home)
        .env("BEEHIVE_CONFIG_DIR", home.join("config"))
        .env_remove("BEE_JS_ENTRY")
        .output()
        .unwrap();
    drop(held);
    let said = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{said}");
    assert!(said.contains("held open by another program") && said.contains(COPY), "{said}");
    assert_eq!(project.read(COPY), before);
    onboard(&project, &RENDER);
    assert_eq!(project.read(COPY), project.read(SKILL));
}

#[test]
fn a_temp_file_that_vanishes_in_the_source_does_not_stop_a_render() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let project = seeded();
    let features = project.root.join(".bee/verify/verify-app/features");
    let stop = AtomicBool::new(false);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            while !stop.load(Ordering::Relaxed) {
                let names: Vec<_> = (0..40).map(|n| features.join(format!(".v{n}.md.swp"))).collect();
                names.iter().for_each(|at| std::fs::write(at, "x").unwrap());
                names.iter().for_each(|at| std::fs::remove_file(at).unwrap());
            }
        });
        let runs: Vec<_> = (0..30).map(|_| std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| onboard(&project, &RENDER)))).collect();
        stop.store(true, Ordering::Relaxed);
        runs.into_iter().for_each(|run| drop(run.unwrap()));
    });
}
