use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).ancestors().nth(4).unwrap().to_path_buf()
}

fn config() -> Value {
    let text = std::fs::read_to_string(repo_root().join(".bee/config.json")).unwrap();
    serde_json::from_str(&text).expect(".bee/config.json parses")
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .unwrap_or_else(|| panic!("not an array: {value}"))
        .iter()
        .map(|v| v.as_str().unwrap_or_else(|| panic!("not a string: {v}")).to_string())
        .collect()
}

fn globs(map: &Value) -> Vec<String> {
    let rules = map["rules"].as_array().expect("test_impact.rules is an array");
    let mut all = strings(&map["shared"]);
    all.extend(rules.iter().flat_map(|r| strings(&r["paths"])));
    all
}

fn commands(map: &Value) -> Vec<String> {
    let rules = map["rules"].as_array().expect("test_impact.rules is an array");
    let mut all = strings(&map["always"]);
    all.extend(rules.iter().flat_map(|r| strings(&r["commands"])));
    all
}

fn tracked(glob: &str) -> bool {
    let out = Command::new("git")
        .args(["ls-files", "--", &format!(":(glob){glob}")])
        .current_dir(repo_root())
        .output()
        .expect("git runs");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    !out.stdout.is_empty()
}

fn holds_tests(path: &Path) -> bool {
    if path.is_dir() {
        return std::fs::read_dir(path).unwrap().any(|e| holds_tests(&e.unwrap().path()));
    }
    std::fs::read_to_string(path).is_ok_and(|s| s.contains("#[cfg(test)]") || s.contains("#[test]"))
}

fn test_target_faults(command: &str) -> Vec<String> {
    let Some((_, args)) = command.split_once(" cargo test ") else {
        return Vec::new();
    };
    let words: Vec<&str> = args.split_whitespace().collect();
    let after = |flag: &str| {
        words.iter().position(|w| *w == flag).and_then(|i| words.get(i + 1)).copied()
    };
    let package = after("-p").unwrap_or("bee");
    let dir = repo_root().join("packages/bee-rs/crates").join(package);
    let targets =
        words.iter().filter(|w| matches!(**w, "--test" | "--bin" | "--lib")).count();
    let mut faults = Vec::new();
    if targets != 1 {
        faults.push(format!("names {targets} test targets: {command}"));
    }
    if let Some(name) = after("--test") {
        if !dir.join(format!("tests/{name}.rs")).is_file() {
            faults.push(format!("no test target {package}/{name}: {command}"));
        }
    }
    let filters = words.iter().skip_while(|w| **w != "--").skip(1);
    for filter in filters {
        let module = dir.join("src").join(filter.trim_end_matches("::").replace("::", "/"));
        let named = [module.with_extension("rs"), module.join("mod.rs")].iter().any(|p| p.is_file());
        let tested = [module.with_extension("rs"), module.clone()].iter().any(|p| holds_tests(p));
        if !named || !tested {
            faults.push(format!("filter {filter} names no test module: {command}"));
        }
    }
    faults
}

#[test]
fn each_glob_of_the_maps_matches_a_tracked_file() {
    let config = config();
    let mut all = globs(&config["test_impact"]);
    all.extend(strings(&config["deep_verify"]["risk_paths"]));
    let dead: Vec<&String> = all.iter().filter(|g| !tracked(g)).collect();
    assert!(dead.is_empty(), "globs that match no tracked file: {dead:?}");
}

#[test]
fn each_command_of_the_map_names_one_existing_test_target_and_existing_modules() {
    let faults: Vec<String> =
        commands(&config()["test_impact"]).iter().flat_map(|c| test_target_faults(c)).collect();
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn a_dead_filter_a_dead_target_and_two_targets_are_each_a_fault() {
    let fault = |tail: &str| test_target_faults(&format!("x cargo test -p bee {tail}")).len();
    assert_eq!(fault("--bin bee -- devtools::comment_baseline devtools::"), 0);
    assert_eq!(fault("--bin bee -- verbs::nothing::"), 1);
    assert_eq!(fault("--test nothing"), 1);
    assert_eq!(fault("--test specs_fence --test skill_triggers"), 1);
    assert!(!tracked("packages/bee-rs/crates/bee/src/nothing/**"));
}

const TESTS_WITH_NO_RULE: &[(&str, &str)] = &[];

const SCRIPTS_THAT_TOUCH_NO_RELEASE: &[(&str, &str)] =
    &[("scripts/own-profile.sh", "picks the cargo build folder, writes to no release")];

fn files_in(rel: &str, extension: &str) -> Vec<PathBuf> {
    std::fs::read_dir(repo_root().join(rel))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == extension))
        .collect()
}

fn scripts_named_in(text: &str) -> Vec<String> {
    text.match_indices("scripts/")
        .filter_map(|(at, _)| {
            let name: String = text[at..]
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || "/-_.".contains(*c))
                .collect();
            let name = name.trim_end_matches('.');
            (name.ends_with(".sh") || name.ends_with(".ps1")).then(|| name.to_string())
        })
        .collect()
}

#[test]
fn each_test_file_is_run_by_a_rule_or_has_a_reason() {
    let commands = commands(&config()["test_impact"]);
    let words: Vec<Vec<&str>> = commands.iter().map(|c| c.split_whitespace().collect()).collect();
    let named = |name: &str| words.iter().any(|w| w.windows(2).any(|p| p == ["--test", name]));
    let missing: Vec<String> = files_in("packages/bee-rs/crates/bee/tests", "rs")
        .iter()
        .map(|p| p.file_stem().unwrap().to_string_lossy().into_owned())
        .filter(|name| !named(name))
        .filter(|name| !TESTS_WITH_NO_RULE.iter().any(|(exempt, _)| exempt == name))
        .collect();
    assert!(missing.is_empty(), "test files that no test_impact rule runs: {missing:?}");
}

#[test]
fn each_script_that_can_write_a_release_is_a_risk_path() {
    let mut texts = vec![std::fs::read_to_string(repo_root().join("scripts/release.sh")).unwrap()];
    texts.extend(
        files_in(".github/workflows", "yml")
            .iter()
            .map(|p| std::fs::read_to_string(p).unwrap())
            .filter(|text| text.contains("contents: write")),
    );
    let risky: Vec<String> = strings(&config()["deep_verify"]["risk_paths"])
        .iter()
        .map(|glob| format!(":(glob){glob}"))
        .collect();
    let out = Command::new("git")
        .args(["ls-files", "--"])
        .args(&risky)
        .current_dir(repo_root())
        .output()
        .expect("git runs");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let listed = String::from_utf8(out.stdout).unwrap();
    let held: Vec<&str> = listed.lines().filter(|line| repo_root().join(line).is_file()).collect();
    let missing: std::collections::BTreeSet<String> = texts
        .iter()
        .flat_map(|text| scripts_named_in(text))
        .filter(|script| !held.iter().any(|line| line == script))
        .filter(|script| !SCRIPTS_THAT_TOUCH_NO_RELEASE.iter().any(|(exempt, _)| exempt == script))
        .collect();
    assert!(missing.is_empty(), "release scripts outside deep_verify.risk_paths: {missing:?}");
}

fn selection_for(map: &Value, changed: &str) -> Value {
    let dir = tempfile::tempdir().unwrap();
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .args(["-c", "user.email=t@t", "-c", "user.name=t"])
            .args(args)
            .current_dir(dir.path())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
    };
    let write = |rel: &str, body: &str| {
        let path = dir.path().join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, body).unwrap();
    };
    git(&["init", "-q", "-b", "main"]);
    write(".bee/onboarding.json", "{}\n");
    write(".bee/config.json", &map.to_string());
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "base"]);
    write(changed, "\n");
    let out = Command::new(env!("CARGO_BIN_EXE_bee"))
        .args(["test", "--affected", "--base", "HEAD", "--dry-run", "--json"])
        .current_dir(dir.path())
        .output()
        .expect("bee runs");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    serde_json::from_slice(&out.stdout).expect("dry run prints JSON")
}

fn runs(selection: &Value, target: &str) -> bool {
    let tail = format!("--test {target}");
    selection["commands"].as_array().is_some_and(|all| all.iter().any(|c| c.as_str().is_some_and(|c| c.ends_with(&tail))))
}

#[test]
fn the_binary_reads_the_map_and_selects_from_it() {
    let map = config();
    let product = selection_for(&map, "packages/bee-rs/crates/bee/src/verbs/cells/sample.rs");
    assert_eq!(product["scope"], "affected", "{product}");
    assert!(runs(&product, "integration_queue_contract"), "{product}");
    let distinct: std::collections::BTreeSet<String> = commands(&map["test_impact"]).into_iter().collect();
    assert_eq!(strings(&product["commands"]).len(), distinct.len(), "{product}");

    let unmatched = selection_for(&map, "notes.txt");
    assert_eq!(unmatched["scope"], "full", "{unmatched}");
}

#[test]
fn a_change_of_documents_alone_selects_the_text_rules() {
    let map = config();
    for page in ["docs/knowledge/areas/sample/overview.md", "AGENTS.md"] {
        let selected = selection_for(&map, page);
        assert_eq!(selected["scope"], "affected", "{page}: {selected}");
        assert!(runs(&selected, "repository_text_rules"), "{page}: {selected}");
        assert!(runs(&selected, "instruction_laws"), "{page}: {selected}");
        assert!(!runs(&selected, "integration_queue_contract"), "{page}: {selected}");
    }
    let compiled = selection_for(
        &map,
        "docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md",
    );
    assert!(runs(&compiled, "repository_text_rules"), "{compiled}");
    assert!(runs(&compiled, "integration_queue_contract"), "{compiled}");
}
