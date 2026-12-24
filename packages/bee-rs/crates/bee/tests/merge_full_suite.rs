use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

fn binary() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_bee"))
}

fn run(dir: &Path, args: &[&str]) -> (i32, String) {
    let out = Command::new(binary())
        .args(args)
        .env_remove("BEE_HERDING_WORKER")
        .env_remove("PI_SESSION_ID")
        .env_remove("PASEO_AGENT_ID")
        .env_remove("PASEO_AGENT_CWD")
        .env_remove("PASEO_CLI")
        .current_dir(dir)
        .output()
        .unwrap();
    (
        out.status.code().unwrap_or(-1),
        format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)),
    )
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").args(args).current_dir(dir).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn write(dir: &Path, rel: &str, body: &str) {
    let path = dir.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, body).unwrap();
}

fn commit(dir: &Path, rel: &str, body: &str) {
    write(dir, rel, body);
    git(dir, &["add", rel]);
    git(dir, &["commit", "-q", "-m", &format!("change {rel}")]);
}

struct Fixture {
    _tmp: tempfile::TempDir,
    main: PathBuf,
    wt: PathBuf,
    marker: PathBuf,
    red_flag: PathBuf,
}

const ID: &str = "repo--wt--demo";

fn plain(path: PathBuf) -> PathBuf {
    match path.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(rest) => PathBuf::from(rest),
        None => path,
    }
}

fn shell_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

const SUITE: &str = "test -f src/a.rs";
const TEST_B: &str = "test -f src/b.rs";
const TEST_C: &str = "test -f src/c.rs";

fn fixture(test_command: Option<&str>) -> Fixture {
    build_fixture(test_command, None)
}

fn mapped_fixture() -> Fixture {
    let map = serde_json::json!({"rules": [
        {"paths": ["src/b.rs"], "commands": [TEST_B]},
        {"paths": ["src/c.rs"], "commands": [TEST_C]},
    ]});
    build_fixture(Some(SUITE), Some(map))
}

fn build_fixture(test_command: Option<&str>, test_impact: Option<Value>) -> Fixture {
    let tmp = tempfile::tempdir().unwrap();
    let base = plain(tmp.path().canonicalize().unwrap());
    let main = base.join("repo");
    std::fs::create_dir_all(&main).unwrap();
    let marker = base.join("suite-ran");
    let red_flag = base.join("suite-red");
    git(&main, &["init", "-q", "-b", "main"]);
    git(&main, &["config", "user.email", "t@example.com"]);
    git(&main, &["config", "user.name", "t"]);
    git(&main, &["config", "core.autocrlf", "false"]);
    let command = test_command.map(str::to_string).unwrap_or_else(|| {
        format!("test ! -e '{}' && touch '{}'", shell_path(&red_flag), shell_path(&marker))
    });
    write(&main, ".bee/onboarding.json", r#"{"version":1,"completed":true}"#);
    let mut config = serde_json::json!({"commands": {"test": command}, "uat_stop": "off"});
    if let Some(map) = test_impact {
        config["test_impact"] = map;
    }
    write(&main, ".bee/config.json", &config.to_string());
    write(&main, ".gitignore", ".bee/logs/\n.bee/runtime/\n.bee/cache/\n.bee/locks/\n.bee/cells/\n.bee/state.json\n");
    write(&main, "src/a.rs", "a\n");
    git(&main, &["add", "-A"]);
    git(&main, &["commit", "-q", "-m", "init"]);
    let (code, text) = run(&main, &["worktree", "new", "--feature", "demo"]);
    assert_eq!(code, 0, "{text}");
    let wt = base.join(ID);
    assert!(wt.is_dir(), "worktree missing: {text}");
    Fixture { _tmp: tmp, main, wt, marker, red_flag }
}

fn merge(f: &Fixture, extra: &[&str]) -> (i32, String) {
    let mut args = vec!["worktree", "merge", "--id", ID, "--detached", "--no-cleanup"];
    args.extend_from_slice(extra);
    run(&f.main, &args)
}

fn record(f: &Fixture) -> Value {
    serde_json::from_str(&std::fs::read_to_string(f.wt.join(".bee/logs/test-results.json")).unwrap()).unwrap()
}

#[test]
fn bee_test_stamps_the_checkout_head_into_its_record() {
    let f = fixture(None);
    commit(&f.wt, "src/b.rs", "b\n");
    let (code, text) = run(&f.wt, &["test"]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(record(&f)["head"], git(&f.wt, &["rev-parse", "HEAD"]));
}

#[test]
fn a_code_feature_with_no_test_record_is_refused_naming_bee_test_in_the_worktree() {
    let f = fixture(None);
    commit(&f.wt, "src/b.rs", "b\n");
    let main_head = git(&f.main, &["rev-parse", "HEAD"]);
    let (code, text) = merge(&f, &[]);
    assert_ne!(code, 0, "{text}");
    assert!(text.contains("WORKTREE_MERGE_FULL_SUITE_MISSING"), "{text}");
    assert!(text.contains(&format!("FIX: run bee test in {}", f.wt.display())), "{text}");
    assert!(text.contains("--full-suite-waiver"), "{text}");
    assert_eq!(git(&f.main, &["rev-parse", "HEAD"]), main_head, "main must stay untouched");
}

#[test]
fn a_red_record_is_refused() {
    let f = fixture(None);
    commit(&f.wt, "src/b.rs", "b\n");
    std::fs::write(&f.red_flag, "x").unwrap();
    let (code, _) = run(&f.wt, &["test"]);
    assert_eq!(code, 1);
    let (code, text) = merge(&f, &[]);
    assert_ne!(code, 0, "{text}");
    assert!(text.contains("WORKTREE_MERGE_FULL_SUITE_RED"), "{text}");
}

#[test]
fn a_record_older_than_a_later_code_commit_is_refused() {
    let f = fixture(None);
    commit(&f.wt, "src/b.rs", "b\n");
    assert_eq!(run(&f.wt, &["test"]).0, 0);
    commit(&f.wt, "src/c.rs", "c\n");
    let (code, text) = merge(&f, &[]);
    assert_ne!(code, 0, "{text}");
    assert!(text.contains("WORKTREE_MERGE_FULL_SUITE_STALE"), "{text}");
}

#[test]
fn a_later_docs_only_commit_keeps_the_record_fresh() {
    let f = fixture(None);
    commit(&f.wt, "src/b.rs", "b\n");
    assert_eq!(run(&f.wt, &["test"]).0, 0);
    commit(&f.wt, "docs/history/demo/notes.md", "notes\n");
    commit(&f.wt, "README.md", "readme\n");
    let (code, text) = merge(&f, &[]);
    assert_eq!(code, 0, "{text}");
}

#[test]
fn a_fresh_green_record_merges_and_the_door_runs_no_test() {
    let f = fixture(None);
    commit(&f.wt, "src/b.rs", "b\n");
    assert_eq!(run(&f.wt, &["test"]).0, 0);
    assert!(f.marker.exists(), "bee test itself ran the suite");
    std::fs::remove_file(&f.marker).unwrap();
    let (code, text) = merge(&f, &[]);
    assert_eq!(code, 0, "{text}");
    assert!(!f.marker.exists(), "the merge door must not run the suite: {text}");
    assert!(f.main.join("src/b.rs").is_file());
}

#[test]
fn the_waiver_merges_and_writes_a_merge_audit_row() {
    let f = fixture(None);
    commit(&f.wt, "src/b.rs", "b\n");
    let (code, text) = merge(&f, &["--full-suite-waiver", "owner accepted the risk"]);
    assert_eq!(code, 0, "{text}");
    assert!(f.main.join("src/b.rs").is_file());
    let audit = std::fs::read_to_string(f.main.join(".bee/audit.jsonl")).unwrap();
    let row = audit
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .find(|r| r["kind"] == "merge")
        .unwrap_or_else(|| panic!("no merge audit row in {audit}"));
    assert_eq!(row["feature"], "demo");
    let note = row["note"].as_str().unwrap();
    assert!(note.starts_with("full-suite waiver:"), "{note}");
    assert!(note.contains("owner accepted the risk"), "{note}");
}

#[test]
fn an_empty_waiver_reason_is_refused() {
    let f = fixture(None);
    commit(&f.wt, "src/b.rs", "b\n");
    let (code, text) = merge(&f, &["--full-suite-waiver", " "]);
    assert_ne!(code, 0, "{text}");
    assert!(!f.main.join("src/b.rs").exists(), "{text}");
}

#[test]
fn a_docs_only_feature_merges_with_no_record() {
    let f = fixture(None);
    commit(&f.wt, "docs/history/demo/CONTEXT.md", "context\n");
    commit(&f.wt, "notes.md", "notes\n");
    let (code, text) = merge(&f, &[]);
    assert_eq!(code, 0, "{text}");
    assert!(f.main.join("notes.md").is_file());
}

#[test]
fn a_repo_with_no_declared_test_merges_code_with_no_record() {
    let f = fixture(Some("none"));
    commit(&f.wt, "src/b.rs", "b\n");
    let (code, text) = merge(&f, &[]);
    assert_eq!(code, 0, "{text}");
    assert!(f.main.join("src/b.rs").is_file());
}

fn test_affected(f: &Fixture) {
    let (code, text) = run(&f.wt, &["test", "--affected", "--base", "main"]);
    assert_eq!(code, 0, "{text}");
}

fn merge_base(f: &Fixture) -> String {
    git(&f.wt, &["merge-base", "main", "HEAD"])
}

fn assert_refused(f: &Fixture, code_name: &str) -> String {
    let main_head = git(&f.main, &["rev-parse", "HEAD"]);
    let (code, text) = merge(f, &[]);
    assert_ne!(code, 0, "{text}");
    assert!(text.contains(code_name), "{text}");
    assert_eq!(git(&f.main, &["rev-parse", "HEAD"]), main_head, "main must stay untouched");
    text
}

fn affected_fix(f: &Fixture) -> String {
    format!("FIX: run bee test --affected --base {} in {}", merge_base(f), f.wt.display())
}

fn full_fix(f: &Fixture) -> String {
    format!("FIX: run bee test in {}", f.wt.display())
}

#[test]
fn a_covering_affected_record_merges() {
    let f = mapped_fixture();
    commit(&f.wt, "src/b.rs", "b\n");
    test_affected(&f);
    assert_eq!(record(&f)["scope"], "affected");
    let (code, text) = merge(&f, &[]);
    assert_eq!(code, 0, "{text}");
    assert!(f.main.join("src/b.rs").is_file());
}

#[test]
fn a_mapped_feature_with_no_record_is_told_to_run_the_affected_tests() {
    let f = mapped_fixture();
    commit(&f.wt, "src/b.rs", "b\n");
    let text = assert_refused(&f, "WORKTREE_MERGE_FULL_SUITE_MISSING");
    assert!(text.contains(&affected_fix(&f)), "{text}");
}

#[test]
fn a_record_for_a_smaller_selection_is_refused_and_the_named_command_repairs_it() {
    let f = mapped_fixture();
    commit(&f.wt, "src/b.rs", "b\n");
    test_affected(&f);
    commit(&f.wt, "src/c.rs", "c\n");
    let text = assert_refused(&f, "WORKTREE_MERGE_FULL_SUITE_STALE");
    assert!(text.contains(&format!("misses these selected commands: {TEST_C}")), "{text}");
    assert!(text.contains(&affected_fix(&f)), "{text}");
    test_affected(&f);
    let (code, text) = merge(&f, &[]);
    assert_eq!(code, 0, "{text}");
}

#[test]
fn an_affected_record_is_never_enough_for_a_full_selection() {
    let f = mapped_fixture();
    commit(&f.wt, "src/b.rs", "b\n");
    test_affected(&f);
    commit(&f.wt, "src/unmapped.rs", "u\n");
    let text = assert_refused(&f, "WORKTREE_MERGE_FULL_SUITE_STALE");
    assert!(text.contains("record of the affected tests only"), "{text}");
    assert!(text.contains("no test_impact rule matches: src/unmapped.rs"), "{text}");
    assert!(text.contains(&full_fix(&f)), "{text}");
    assert_eq!(run(&f.wt, &["test"]).0, 0);
    let (code, text) = merge(&f, &[]);
    assert_eq!(code, 0, "{text}");
}

#[test]
fn a_green_full_record_covers_an_affected_selection() {
    let f = mapped_fixture();
    commit(&f.wt, "src/b.rs", "b\n");
    assert_eq!(run(&f.wt, &["test"]).0, 0);
    let (code, text) = merge(&f, &[]);
    assert_eq!(code, 0, "{text}");
}

#[test]
fn a_mapped_project_merges_documents_with_no_record() {
    let f = mapped_fixture();
    commit(&f.wt, "docs/history/demo/CONTEXT.md", "context\n");
    let (code, text) = merge(&f, &[]);
    assert_eq!(code, 0, "{text}");
}

fn rewrite_record(f: &Fixture, change: impl FnOnce(&mut serde_json::Map<String, Value>)) {
    let mut value = record(f);
    change(value.as_object_mut().unwrap());
    write(&f.wt, ".bee/logs/test-results.json", &value.to_string());
}

#[test]
fn with_no_map_a_record_with_no_scope_counts_as_full_and_an_affected_one_does_not() {
    let f = fixture(None);
    commit(&f.wt, "src/b.rs", "b\n");
    assert_eq!(run(&f.wt, &["test"]).0, 0);
    rewrite_record(&f, |r| {
        r.insert("scope".into(), Value::from("affected"));
    });
    let text = assert_refused(&f, "WORKTREE_MERGE_FULL_SUITE_STALE");
    assert!(text.contains(&full_fix(&f)), "{text}");
    rewrite_record(&f, |r| {
        r.remove("scope");
    });
    let (code, text) = merge(&f, &[]);
    assert_eq!(code, 0, "{text}");
}

fn cut_history(f: &Fixture) {
    git(&f.wt, &["checkout", "-q", "--orphan", "cut"]);
    git(&f.wt, &["commit", "-q", "-m", "no shared history"]);
}

#[test]
fn an_unreadable_merge_base_needs_the_full_suite_only_with_a_map() {
    let mapped = mapped_fixture();
    cut_history(&mapped);
    let text = assert_refused(&mapped, "WORKTREE_MERGE_FULL_SUITE_MISSING");
    assert!(text.contains("has a diff that cannot be read"), "{text}");
    assert!(text.contains(&full_fix(&mapped)), "{text}");

    let unmapped = fixture(None);
    cut_history(&unmapped);
    let (_, text) = merge(&unmapped, &[]);
    assert!(!text.contains("WORKTREE_MERGE_FULL_SUITE"), "{text}");
}

#[test]
fn a_malformed_map_of_the_main_checkout_needs_the_full_suite() {
    let f = build_fixture(Some(SUITE), Some(serde_json::json!({"rules": [{"paths": ["src/b.rs"]}]})));
    commit(&f.wt, "src/b.rs", "b\n");
    let text = assert_refused(&f, "WORKTREE_MERGE_FULL_SUITE_MISSING");
    assert!(text.contains(&full_fix(&f)), "{text}");
    assert_eq!(run(&f.wt, &["test"]).0, 0);
    rewrite_record(&f, |r| {
        r.insert("scope".into(), Value::from("affected"));
    });
    let text = assert_refused(&f, "WORKTREE_MERGE_FULL_SUITE_STALE");
    assert!(text.contains("test_impact is malformed: rules[0] has no commands"), "{text}");
}

#[test]
fn a_rename_needs_the_tests_of_both_paths() {
    let f = mapped_fixture();
    commit(&f.main, "src/b.rs", "a body that git sees as one renamed file\n");
    git(&f.wt, &["merge", "-q", "--ff-only", "main"]);
    git(&f.wt, &["mv", "src/b.rs", "src/c.rs"]);
    git(&f.wt, &["commit", "-q", "-m", "rename"]);
    let (_, text) = run(&f.wt, &["test", "--affected", "--base", "main"]);
    assert!(text.contains("2 command(s) for 2 changed file(s)"), "{text}");
    rewrite_record(&f, |r| {
        r.insert("green".into(), Value::from(true));
        r["commands"].as_array_mut().unwrap().retain(|c| c["command"] == TEST_C);
    });
    let text = assert_refused(&f, "WORKTREE_MERGE_FULL_SUITE_STALE");
    assert!(text.contains(&format!("misses these selected commands: {TEST_B}")), "{text}");
}

#[test]
fn a_branch_cannot_narrow_its_own_proof_with_its_own_map() {
    let f = mapped_fixture();
    let mut config: Value =
        serde_json::from_str(&std::fs::read_to_string(f.wt.join(".bee/config.json")).unwrap()).unwrap();
    config["test_impact"]["rules"][0]["commands"] = serde_json::json!(["true"]);
    write(&f.wt, ".bee/config.json", &config.to_string());
    commit(&f.wt, "src/b.rs", "b\n");
    let (code, text) = run(&f.wt, &["test", "--affected", "--base", "main", "--committed"]);
    assert_eq!(code, 0, "{text}");
    git(&f.wt, &["checkout", "-q", "--", ".bee/config.json"]);
    let text = assert_refused(&f, "WORKTREE_MERGE_FULL_SUITE_STALE");
    assert!(text.contains(&format!("misses these selected commands: {TEST_B}")), "{text}");

    git(&f.wt, &["reset", "-q", "--soft", "main"]);
    write(&f.wt, ".bee/config.json", &config.to_string());
    git(&f.wt, &["add", ".bee/config.json", "src/b.rs"]);
    git(&f.wt, &["commit", "-q", "-m", "narrow the map"]);
    test_affected(&f);
    assert_eq!(record(&f)["scope"], "full", "a changed map runs the full suite");
}
