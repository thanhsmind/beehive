use super::osv::{parse_response, request_body, OsvClient, Query};
use super::parse::{parse_command, Ecosystem, InstallSpec, Parsed, SpecKind};
use super::{evaluate, Output};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::sync::Mutex;
use std::time::{Duration, Instant};

static OSV_BASE_ENV_LOCK: Mutex<()> = Mutex::new(());

const DAY: u64 = 24 * 60 * 60;
const TEN_MIN: u64 = 10 * 60;

struct Fake(Option<Vec<Vec<String>>>);

impl OsvClient for Fake {
    fn query_batch(&self, _queries: &[Query]) -> Option<Vec<Vec<String>>> {
        self.0.clone()
    }
}

struct Recording {
    answer: Option<Vec<Vec<String>>>,
    calls: RefCell<Vec<Vec<Query>>>,
}

impl Recording {
    fn json(text: &str, expected: usize) -> Self {
        let answer = parse_response(text, expected);
        assert!(answer.is_some(), "fixture OSV JSON must parse: {text}");
        Recording { answer, calls: RefCell::new(Vec::new()) }
    }

    fn offline() -> Self {
        Recording { answer: None, calls: RefCell::new(Vec::new()) }
    }

    fn calls(&self) -> usize {
        self.calls.borrow().len()
    }
}

impl OsvClient for Recording {
    fn query_batch(&self, queries: &[Query]) -> Option<Vec<Vec<String>>> {
        self.calls.borrow_mut().push(queries.to_vec());
        self.answer.clone()
    }
}

const CLEAN: &str = r#"{"results":[{}]}"#;
const MALWARE: &str = r#"{"results":[{"vulns":[{"id":"MAL-2024-1","modified":"2024-01-01T00:00:00Z"}]}]}"#;
const ADVISORIES: &str = r#"{"results":[{"vulns":[{"id":"GHSA-xxxx-yyyy-zzzz"},{"id":"CVE-2024-0001"}]}]}"#;

fn fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join(".bee")).unwrap();
    std::fs::write(dir.path().join(".bee").join("onboarding.json"), "{}\n").unwrap();
    dir
}

fn with_config(dir: &tempfile::TempDir, config: Value) {
    std::fs::write(dir.path().join(".bee").join("config.json"), config.to_string()).unwrap();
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

fn context_of(out: &Output) -> String {
    assert_eq!(out.code, 0, "expected an allow, got stderr {}", out.stderr);
    let body: Value = serde_json::from_str(&out.stdout).unwrap_or_else(|_| panic!("stdout is JSON: {}", out.stdout));
    assert_eq!(body["hookSpecificOutput"]["hookEventName"], "PreToolUse");
    body["hookSpecificOutput"]["additionalContext"].as_str().unwrap_or("").to_string()
}

fn only(parsed: &Parsed) -> &InstallSpec {
    assert!(parsed.package_manager, "{parsed:?}");
    assert_eq!(parsed.specs.len(), 1, "{parsed:?}");
    &parsed.specs[0]
}

fn assert_spec(command: &str, ecosystem: Ecosystem, name: &str, version: Option<&str>) {
    let parsed = parse_command(command);
    let spec = only(&parsed);
    assert_eq!(spec.ecosystem, ecosystem, "{command}");
    assert_eq!(spec.name, name, "{command}");
    assert_eq!(spec.version.as_deref(), version, "{command}");
    assert_eq!(spec.kind, SpecKind::Registry, "{command}");
    assert!(!parsed.private_index, "{command}");
}

fn assert_kind(command: &str, kind: SpecKind) {
    let parsed = parse_command(command);
    let spec = only(&parsed);
    assert_eq!(spec.kind, kind, "{command}");
    assert_eq!(spec.version, None, "{command}");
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
fn every_node_manager_and_runner_in_d6_parses_pinned_and_unpinned() {
    assert_spec("npm install @scope/pkg@1.2.3", Ecosystem::Npm, "@scope/pkg", Some("1.2.3"));
    assert_spec("npm i @scope/pkg", Ecosystem::Npm, "@scope/pkg", None);
    assert_spec("npm add lodash@^4.17.0", Ecosystem::Npm, "lodash", None);
    assert_spec("pnpm add react@18.2.0", Ecosystem::Npm, "react", Some("18.2.0"));
    assert_spec("pnpm install react", Ecosystem::Npm, "react", None);
    assert_spec("yarn add chalk@5.3.0", Ecosystem::Npm, "chalk", Some("5.3.0"));
    assert_spec("yarn add chalk", Ecosystem::Npm, "chalk", None);
    assert_spec("bun install zod@3.22.4", Ecosystem::Npm, "zod", Some("3.22.4"));
    assert_spec("bun add zod", Ecosystem::Npm, "zod", None);
    assert_spec("npx cowsay@1.5.0 hello world", Ecosystem::Npm, "cowsay", Some("1.5.0"));
    assert_spec("npx cowsay hello", Ecosystem::Npm, "cowsay", None);
    assert_spec("bunx prettier@3.2.5 --write .", Ecosystem::Npm, "prettier", Some("3.2.5"));
    assert_spec("bunx prettier", Ecosystem::Npm, "prettier", None);
    assert_spec("pnpm dlx create-vite@5.2.0 app", Ecosystem::Npm, "create-vite", Some("5.2.0"));
    assert_spec("pnpm dlx create-vite", Ecosystem::Npm, "create-vite", None);
    assert_spec("yarn dlx degit@2.8.4 user/repo", Ecosystem::Npm, "degit", Some("2.8.4"));
    assert_spec("yarn dlx degit", Ecosystem::Npm, "degit", None);
}

#[test]
fn every_python_manager_and_runner_in_d6_parses_pinned_and_unpinned() {
    assert_spec("pip install name==1.0", Ecosystem::PyPi, "name", Some("1.0"));
    assert_spec("pip install requests", Ecosystem::PyPi, "requests", None);
    assert_spec("pip install 'requests>=2.0'", Ecosystem::PyPi, "requests", None);
    assert_spec("pip3 install \"flask==3.0.2\"", Ecosystem::PyPi, "flask", Some("3.0.2"));
    assert_spec("pip3 install flask", Ecosystem::PyPi, "flask", None);
    assert_spec("python -m pip install numpy==1.26.4", Ecosystem::PyPi, "numpy", Some("1.26.4"));
    assert_spec("python3 -m pip install numpy", Ecosystem::PyPi, "numpy", None);
    assert_spec("uv add httpx==0.27.0", Ecosystem::PyPi, "httpx", Some("0.27.0"));
    assert_spec("uv add httpx", Ecosystem::PyPi, "httpx", None);
    assert_spec("uv pip install rich==13.7.1", Ecosystem::PyPi, "rich", Some("13.7.1"));
    assert_spec("uv pip install rich", Ecosystem::PyPi, "rich", None);
    assert_spec("uvx ruff@0.4.1 check .", Ecosystem::PyPi, "ruff", Some("0.4.1"));
    assert_spec("uvx ruff check .", Ecosystem::PyPi, "ruff", None);
    assert_spec("pipx install black==24.3.0", Ecosystem::PyPi, "black", Some("24.3.0"));
    assert_spec("pipx install black", Ecosystem::PyPi, "black", None);
    assert_spec("pipx run cowsay==6.1 moo", Ecosystem::PyPi, "cowsay", Some("6.1"));
    assert_spec("pipx run cowsay moo", Ecosystem::PyPi, "cowsay", None);
}

#[test]
fn cargo_go_and_gem_in_d6_parse_pinned_and_unpinned() {
    assert_spec("cargo add name@1", Ecosystem::CratesIo, "name", None);
    assert_spec("cargo add serde@1.0.200", Ecosystem::CratesIo, "serde", Some("1.0.200"));
    assert_spec("cargo install ripgrep", Ecosystem::CratesIo, "ripgrep", None);
    assert_spec("cargo install ripgrep --version 14.1.0", Ecosystem::CratesIo, "ripgrep", Some("14.1.0"));
    assert_spec("cargo install ripgrep@14.1.0", Ecosystem::CratesIo, "ripgrep", Some("14.1.0"));
    assert_spec("go get example.com/mod@v1", Ecosystem::Go, "example.com/mod", None);
    assert_spec("go get example.com/mod@v1.2.3", Ecosystem::Go, "example.com/mod", Some("1.2.3"));
    assert_spec("go get example.com/mod", Ecosystem::Go, "example.com/mod", None);
    assert_spec("go install golang.org/x/tools/gopls@latest", Ecosystem::Go, "golang.org/x/tools/gopls", None);
    assert_spec("go install golang.org/x/tools/gopls@v0.15.3", Ecosystem::Go, "golang.org/x/tools/gopls", Some("0.15.3"));
    assert_spec("gem install rails", Ecosystem::RubyGems, "rails", None);
    assert_spec("gem install rails -v 7.1.3", Ecosystem::RubyGems, "rails", Some("7.1.3"));
    assert_spec("gem install rails:7.1.3", Ecosystem::RubyGems, "rails", Some("7.1.3"));
}

#[test]
fn chained_commands_yield_every_spec_in_order() {
    let parsed = parse_command(
        "cd web && npm i a@1.0.0; pip install b==2.0 | tee log || cargo add c\ngo get d@v0.1.0 & gem install e",
    );
    assert!(parsed.package_manager);
    let got: Vec<(Ecosystem, &str, Option<&str>)> = parsed
        .specs
        .iter()
        .map(|s| (s.ecosystem, s.name.as_str(), s.version.as_deref()))
        .collect();
    assert_eq!(
        got,
        vec![
            (Ecosystem::Npm, "a", Some("1.0.0")),
            (Ecosystem::PyPi, "b", Some("2.0")),
            (Ecosystem::CratesIo, "c", None),
            (Ecosystem::Go, "d", Some("0.1.0")),
            (Ecosystem::RubyGems, "e", None),
        ]
    );
}

#[test]
fn a_bare_install_is_a_package_manager_command_with_no_spec() {
    for command in ["npm install", "pnpm install", "yarn add", "bun install", "npm i --frozen-lockfile", "pip install -r requirements.txt"] {
        let parsed = parse_command(command);
        assert!(parsed.package_manager, "{command}");
        assert!(parsed.specs.is_empty(), "{command}: {parsed:?}");
        assert!(!parsed.private_index, "{command}");
    }
}

#[test]
fn a_command_that_is_not_an_install_is_not_a_package_manager_command() {
    for command in ["echo npm install evil", "npm run build", "cargo build", "go test ./...", "git status", "pip list", ""] {
        assert_eq!(parse_command(command), Parsed::default(), "{command}");
    }
}

#[test]
fn flags_are_skipped_and_value_flags_take_their_value() {
    assert_spec("npm install --save-dev -E typescript@5.4.2", Ecosystem::Npm, "typescript", Some("5.4.2"));
    assert_spec("npm i -g --ignore-scripts typescript", Ecosystem::Npm, "typescript", None);
    assert_spec("pip install --upgrade --no-cache-dir requests==2.31.0", Ecosystem::PyPi, "requests", Some("2.31.0"));
    assert_spec("pip install -r requirements.txt requests", Ecosystem::PyPi, "requests", None);
    assert_spec("pip install --target=/tmp/x requests", Ecosystem::PyPi, "requests", None);
    assert_spec("cargo add -F derive serde@1.0.200", Ecosystem::CratesIo, "serde", Some("1.0.200"));
    assert_spec("sudo npm install -g left-pad@1.3.0", Ecosystem::Npm, "left-pad", Some("1.3.0"));
    assert_spec("CI=1 env FOO=bar pip install requests==2.31.0", Ecosystem::PyPi, "requests", Some("2.31.0"));
    assert_spec("/usr/local/bin/npm install left-pad", Ecosystem::Npm, "left-pad", None);
}

#[test]
fn git_url_and_path_specs_are_classified() {
    assert_kind("npm install github:user/repo", SpecKind::Git);
    assert_kind("npm install user/repo", SpecKind::Git);
    assert_kind("npm install git+https://example.com/repo.git", SpecKind::Git);
    assert_kind("pip install git+https://github.com/user/repo.git", SpecKind::Git);
    assert_kind("cargo install --git https://example.com/repo.git tool", SpecKind::Git);
    assert_kind("npm install https://example.com/pkg-1.0.0.tgz", SpecKind::Url);
    assert_kind("pip install https://example.com/simple/pkg.zip", SpecKind::Url);
    assert_kind("npm install ./local-pkg", SpecKind::Path);
    assert_kind("npm install file:../shared", SpecKind::Path);
    assert_kind("pip install ./dist/pkg-1.0-py3-none-any.whl", SpecKind::Path);
    assert_kind("pip install /abs/path/pkg", SpecKind::Path);
    assert_kind("cargo add mylib --path ../mylib", SpecKind::Path);
    assert_kind("gem install ./my.gem", SpecKind::Path);
}

#[test]
fn a_private_index_flag_sets_private_index() {
    for command in [
        "npm install x@1.0.0 --registry https://npm.internal",
        "pnpm add x --registry=https://npm.internal",
        "pip install --index-url https://pypi.internal/simple x==1.0",
        "pip install --index-url=https://pypi.internal/simple x",
        "pip install --extra-index-url https://pypi.internal/simple x",
        "pip install -i https://pypi.internal/simple x",
        "uv pip install --extra-index-url=https://pypi.internal/simple x",
    ] {
        let parsed = parse_command(command);
        assert!(parsed.package_manager, "{command}");
        assert!(parsed.private_index, "{command}");
        assert_eq!(parsed.specs.len(), 1, "{command}: {parsed:?}");
        assert_eq!(parsed.specs[0].name, "x", "{command}");
    }
    assert!(!parse_command("npm install x && echo --registry").private_index);
}

#[test]
fn the_request_body_sends_a_version_only_when_pinned() {
    let body = request_body(&[
        Query { ecosystem: "npm", name: "a".into(), version: Some("1.0.0".into()) },
        Query { ecosystem: "PyPI", name: "b".into(), version: None },
    ]);
    assert_eq!(
        body,
        json!({"queries": [
            {"package": {"name": "a", "ecosystem": "npm"}, "version": "1.0.0"},
            {"package": {"name": "b", "ecosystem": "PyPI"}},
        ]})
    );
}

#[test]
fn a_bad_or_mismatched_osv_answer_parses_to_none() {
    assert_eq!(parse_response("not json", 1), None);
    assert_eq!(parse_response(r#"{"results":[]}"#, 1), None);
    assert_eq!(parse_response(r#"{"nope":[{}]}"#, 1), None);
    assert_eq!(parse_response(CLEAN, 1), Some(vec![vec![]]));
    assert_eq!(parse_response(ADVISORIES, 1), Some(vec![vec!["GHSA-xxxx-yyyy-zzzz".to_string(), "CVE-2024-0001".to_string()]]));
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

#[test]
fn pinned_malware_from_osv_json_is_denied_with_reason_and_remedy() {
    let dir = fixture();
    let client = Recording::json(MALWARE, 1);
    let out = evaluate(&pre_bash(&dir, "pip install evilpkg==1.0.0"), &client, 1_000);
    assert_eq!(out.code, 2, "{out:?}");
    assert!(out.stdout.is_empty());
    for needle in ["blocked", "evilpkg@1.0.0", "PyPI", "MAL-2024-1", "pin a version", "osv.dev", "PyPI:evilpkg", "guards.supply_chain_allow"] {
        assert!(out.stderr.contains(needle), "missing {needle}: {}", out.stderr);
    }
    let calls = client.calls.borrow();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0], vec![Query { ecosystem: "PyPI", name: "evilpkg".into(), version: Some("1.0.0".into()) }]);
}

#[test]
fn unpinned_malware_is_allowed_with_a_warning() {
    let dir = fixture();
    let client = Recording::json(MALWARE, 1);
    let out = evaluate(&pre_bash(&dir, "npm install evilpkg"), &client, 1_000);
    let context = context_of(&out);
    assert!(context.contains("MAL-2024-1"), "{context}");
    assert!(context.contains("evilpkg"), "{context}");
    assert!(context.contains("allowed"), "{context}");
    assert_eq!(client.calls.borrow()[0][0].version, None);
}

#[test]
fn other_advisories_only_allow_with_the_ids_in_additional_context() {
    let dir = fixture();
    let client = Recording::json(ADVISORIES, 1);
    let out = evaluate(&pre_bash(&dir, "npm install lodash@4.17.20"), &client, 1_000);
    let context = context_of(&out);
    assert!(context.contains("GHSA-xxxx-yyyy-zzzz"), "{context}");
    assert!(context.contains("CVE-2024-0001"), "{context}");
    assert!(context.contains("lodash@4.17.20"), "{context}");
    assert!(out.stderr.is_empty());
}

#[test]
fn a_clean_answer_gives_no_opinion() {
    let dir = fixture();
    let client = Recording::json(CLEAN, 1);
    let out = evaluate(&pre_bash(&dir, "npm install left-pad@1.3.0"), &client, 1_000);
    assert_eq!(out, Output::default());
    assert_eq!(client.calls(), 1);
}

#[test]
fn a_missing_client_answer_allows_with_verification_skipped() {
    let dir = fixture();
    let client = Recording::offline();
    let out = evaluate(&pre_bash(&dir, "npm install a@1.0.0 b@2.0.0"), &client, 1_000);
    let context = context_of(&out);
    assert!(context.contains("verification skipped"), "{context}");
    assert_eq!(context.matches("verification skipped").count(), 1, "{context}");
    assert_eq!(client.calls(), 1);
    assert_eq!(client.calls.borrow()[0].len(), 2);
}

#[test]
fn the_batch_answer_maps_back_to_the_spec_in_its_position() {
    let dir = fixture();
    let client = Recording::json(r#"{"results":[{},{"vulns":[{"id":"MAL-2024-9"}]}]}"#, 2);
    let out = evaluate(&pre_bash(&dir, "npm install safe@1.0.0 bad@2.0.0"), &client, 1_000);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("bad@2.0.0"), "{}", out.stderr);
    assert!(!out.stderr.contains("safe@"), "{}", out.stderr);
}

#[test]
fn a_private_index_sends_nothing_to_osv() {
    let dir = fixture();
    let client = Recording::json(MALWARE, 1);
    let out = evaluate(&pre_bash(&dir, "pip install --index-url https://pypi.internal/simple evilpkg==1.0.0"), &client, 1_000);
    let context = context_of(&out);
    assert!(context.contains("private registry"), "{context}");
    assert_eq!(client.calls(), 0);
}

#[test]
fn an_allow_listed_package_sends_nothing_to_osv() {
    let dir = fixture();
    with_config(&dir, json!({"guards": {"supply_chain_allow": ["npm:evilpkg"]}}));
    let client = Recording::json(MALWARE, 1);
    let out = evaluate(&pre_bash(&dir, "npm install evilpkg@1.0.0"), &client, 1_000);
    assert_eq!(out, Output::default());
    assert_eq!(client.calls(), 0);
    let other = evaluate(&pre_bash(&dir, "pip install evilpkg==1.0.0"), &client, 1_000);
    assert_eq!(other.code, 2, "the allow entry is per ecosystem: {other:?}");
    assert_eq!(client.calls(), 1);
}

#[test]
fn a_git_url_or_path_spec_warns_and_sends_nothing() {
    let dir = fixture();
    let client = Recording::json(MALWARE, 1);
    for command in ["npm install github:user/repo", "npm install https://example.com/p.tgz", "pip install ./local"] {
        let context = context_of(&evaluate(&pre_bash(&dir, command), &client, 1_000));
        assert!(context.contains("cannot be checked"), "{command}: {context}");
    }
    assert_eq!(client.calls(), 0);
}

#[test]
fn a_bare_install_or_non_install_sends_nothing() {
    let dir = fixture();
    let client = Recording::json(MALWARE, 1);
    for command in ["npm install", "npm ci", "ls -la", "cargo build"] {
        assert_eq!(evaluate(&pre_bash(&dir, command), &client, 1_000), Output::default(), "{command}");
    }
    assert_eq!(client.calls(), 0);
}

#[test]
fn only_a_pre_tool_use_bash_call_is_judged() {
    let dir = fixture();
    let client = Recording::json(MALWARE, 1);
    let post = json!({
        "hook_event_name": "PostToolUse",
        "tool_name": "Bash",
        "tool_input": {"command": "npm install evilpkg@1.0.0"},
        "cwd": dir.path(),
    });
    assert_eq!(evaluate(&post.to_string(), &client, 1_000), Output::default());
    let other_tool = json!({
        "hook_event_name": "PreToolUse",
        "tool_name": "Write",
        "tool_input": {"command": "npm install evilpkg@1.0.0"},
        "cwd": dir.path(),
    });
    assert_eq!(evaluate(&other_tool.to_string(), &client, 1_000), Output::default());
    assert_eq!(client.calls(), 0);
}

#[test]
fn a_fresh_verdict_skips_the_client() {
    let dir = fixture();
    let client = Recording::json(ADVISORIES, 1);
    let first = evaluate(&pre_bash(&dir, "npm install lodash@4.17.20"), &client, 1_000);
    let second = evaluate(&pre_bash(&dir, "npm install lodash@4.17.20"), &client, 1_000 + DAY - 1);
    assert_eq!(client.calls(), 1);
    assert_eq!(first, second);
    assert!(dir.path().join(".bee/cache/supply-chain-osv.json").is_file());
}

#[test]
fn a_verdict_older_than_a_day_calls_the_client_again() {
    let dir = fixture();
    let client = Recording::json(ADVISORIES, 1);
    evaluate(&pre_bash(&dir, "npm install lodash@4.17.20"), &client, 1_000);
    evaluate(&pre_bash(&dir, "npm install lodash@4.17.20"), &client, 1_000 + DAY);
    assert_eq!(client.calls(), 2);
}

#[test]
fn the_cache_key_separates_versions() {
    let dir = fixture();
    let client = Recording::json(CLEAN, 1);
    evaluate(&pre_bash(&dir, "npm install lodash@4.17.20"), &client, 1_000);
    evaluate(&pre_bash(&dir, "npm install lodash@4.17.21"), &client, 1_001);
    evaluate(&pre_bash(&dir, "npm install lodash"), &client, 1_002);
    assert_eq!(client.calls(), 3);
}

#[test]
fn a_skipped_verification_is_reused_within_ten_minutes_and_not_after() {
    let dir = fixture();
    let offline = Recording::offline();
    evaluate(&pre_bash(&dir, "npm install left-pad@1.3.0"), &offline, 1_000);
    assert_eq!(offline.calls(), 1);

    let online = Recording::json(MALWARE, 1);
    let reused = evaluate(&pre_bash(&dir, "npm install left-pad@1.3.0"), &online, 1_000 + TEN_MIN - 1);
    assert!(context_of(&reused).contains("verification skipped"));
    assert_eq!(online.calls(), 0);

    let expired = evaluate(&pre_bash(&dir, "npm install left-pad@1.3.0"), &online, 1_000 + TEN_MIN);
    assert_eq!(online.calls(), 1);
    assert_eq!(expired.code, 2, "{expired:?}");
}

#[test]
fn supply_chain_off_gives_no_opinion_and_sends_nothing() {
    let dir = fixture();
    with_config(&dir, json!({"guards": {"supply_chain": "off"}}));
    let client = Recording::json(MALWARE, 1);
    let out = evaluate(&pre_bash(&dir, "npm install evilpkg@1.0.0"), &client, 1_000);
    assert_eq!(out, Output::default());
    assert_eq!(client.calls(), 0);
}

#[test]
fn under_the_herding_marker_supply_chain_still_reaches_its_handler() {
    assert!(!crate::hooks::marker_short_circuits("supply-chain"));
    assert!(crate::hooks::HOOK_NAMES.contains(&"supply-chain"));
    let dir = fixture();
    let client = Recording::json(MALWARE, 1);
    let out = evaluate(&pre_bash(&dir, "npm install evilpkg@1.0.0"), &client, 1_000);
    assert_eq!(out.code, 2);
}

#[test]
fn end_to_end_a_closed_osv_port_allows_within_five_seconds_with_the_skipped_warning() {
    let _lock = OSV_BASE_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let port = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    let prior = std::env::var_os("BEE_SUPPLY_CHAIN_OSV_BASE");
    // SAFETY: OSV_BASE_ENV_LOCK serializes every test that touches this var, and only CurlClient reads it.
    unsafe { std::env::set_var("BEE_SUPPLY_CHAIN_OSV_BASE", format!("http://127.0.0.1:{port}")) };

    let dir = fixture();
    let stdin = pre_bash(&dir, "npm install left-pad@1.3.0");
    let started = Instant::now();
    let outcome = super::run(&[], &stdin);
    let elapsed = started.elapsed();

    match prior {
        // SAFETY: see above.
        Some(v) => unsafe { std::env::set_var("BEE_SUPPLY_CHAIN_OSV_BASE", v) },
        // SAFETY: see above.
        None => unsafe { std::env::remove_var("BEE_SUPPLY_CHAIN_OSV_BASE") },
    }

    assert!(elapsed < Duration::from_secs(5), "took {elapsed:?}");
    match outcome {
        crate::hooks::Outcome::Done(code) => {
            assert_eq!(format!("{code:?}"), format!("{:?}", std::process::ExitCode::SUCCESS));
        }
        crate::hooks::Outcome::Delegate => panic!("the hook must decide, not delegate"),
    }
    let cache: Value =
        serde_json::from_str(&std::fs::read_to_string(dir.path().join(".bee/cache/supply-chain-osv.json")).unwrap()).unwrap();
    assert_eq!(cache["npm:left-pad@1.3.0"]["skipped"], true, "{cache}");

    let probe = Recording::json(MALWARE, 1);
    let replay = evaluate(&stdin, &probe, cache["npm:left-pad@1.3.0"]["at"].as_u64().unwrap() + 1);
    assert!(context_of(&replay).contains("verification skipped"));
    assert_eq!(probe.calls(), 0);
}
