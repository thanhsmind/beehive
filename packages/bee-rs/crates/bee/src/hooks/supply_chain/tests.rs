use super::osv::{OsvClient, Query};
use super::parse::{parse_command, Ecosystem, SpecKind};
use super::{evaluate, Output};
use serde_json::json;

struct Fake(Option<Vec<Vec<String>>>);

impl OsvClient for Fake {
    fn query_batch(&self, _queries: &[Query]) -> Option<Vec<Vec<String>>> {
        self.0.clone()
    }
}

fn fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join(".bee")).unwrap();
    std::fs::write(dir.path().join(".bee").join("onboarding.json"), "{}\n").unwrap();
    dir
}

fn pre_bash(dir: &tempfile::TempDir, command: &str) -> String {
    json!({
        "hook_event_name": "PreToolUse",
        "tool_name": "Bash",
        "tool_input": {"command": command},
        "cwd": dir.path(),
    })
    .to_string()
}

#[test]
fn parses_a_pinned_npm_install() {
    let parsed = parse_command("npm install left-pad@1.3.0 && echo ok");
    assert!(parsed.package_manager);
    assert_eq!(parsed.specs.len(), 1);
    assert_eq!(parsed.specs[0].ecosystem, Ecosystem::Npm);
    assert_eq!(parsed.specs[0].name, "left-pad");
    assert_eq!(parsed.specs[0].version.as_deref(), Some("1.3.0"));
    assert_eq!(parsed.specs[0].kind, SpecKind::Registry);
}

#[test]
fn a_pinned_spec_with_a_malware_id_is_denied() {
    let dir = fixture();
    let client = Fake(Some(vec![vec!["MAL-2024-1".to_string()]]));
    let out = evaluate(&pre_bash(&dir, "npm install left-pad@1.3.0"), &client, 1_000);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("left-pad@1.3.0"), "{}", out.stderr);
    assert!(out.stderr.contains("MAL-2024-1"), "{}", out.stderr);
    assert!(out.stderr.contains("guards.supply_chain_allow"), "{}", out.stderr);
    let again = evaluate(&pre_bash(&dir, "npm install left-pad@1.3.0"), &Fake(None), 1_001);
    assert_eq!(again.code, 2);
}

#[test]
fn a_failed_lookup_allows_with_a_skipped_warning() {
    let dir = fixture();
    let out = evaluate(&pre_bash(&dir, "npm install left-pad@1.3.0"), &Fake(None), 1_000);
    assert_eq!(out.code, 0);
    assert!(out.stdout.contains("verification skipped"), "{}", out.stdout);
    assert_ne!(out, Output::default());
}
