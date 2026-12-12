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

fn error_rows(dir: &tempfile::TempDir) -> Vec<Value> {
    let raw = std::fs::read_to_string(dir.path().join(".bee").join("logs").join("errors.jsonl")).unwrap_or_default();
    raw.lines().map(|l| serde_json::from_str(l).unwrap()).collect()
}

#[test]
fn errors_a_supply_chain_deny_writes_one_guard_deny_row_and_an_allow_writes_none() {
    let dir = fixture();
    let clean = Recording::json(CLEAN, 1);
    assert_eq!(evaluate(&pre_bash(&dir, "pip install goodpkg==1.0.0"), &clean, 1_000).code, 0);
    assert!(error_rows(&dir).is_empty());
    let client = Recording::json(MALWARE, 1);
    let out = evaluate(&pre_bash(&dir, "pip install evilpkg==1.0.0"), &client, 1_000);
    assert_eq!(out.code, 2);
    let rows = error_rows(&dir);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0]["source"], "guard-deny");
    assert_eq!(rows[0]["surface"], "supply-chain");
    assert_eq!(rows[0]["code"], "malware_advisory");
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

struct Linked {
    _dir: tempfile::TempDir,
    main: std::path::PathBuf,
    wt: std::path::PathBuf,
    custom: std::path::PathBuf,
}

fn git(dir: &std::path::Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

fn linked_worktree() -> Linked {
    let dir = tempfile::tempdir().unwrap();
    let base = dunce::canonicalize(dir.path()).unwrap();
    let main = base.join("main");
    let wt = base.join("wt");
    let custom = base.join("custom-hooks");
    std::fs::create_dir_all(&main).unwrap();
    std::fs::create_dir_all(&custom).unwrap();
    git(&main, &["init", "-q"]);
    git(&main, &["commit", "-q", "--allow-empty", "-m", "init"]);
    git(&main, &["worktree", "add", "-q", "-b", "feature", wt.to_str().unwrap()]);
    for root in [&main, &wt] {
        std::fs::create_dir_all(root.join(".bee")).unwrap();
        std::fs::write(root.join(".bee").join("onboarding.json"), "{}\n").unwrap();
    }
    Linked { _dir: dir, main, wt, custom }
}

fn bash_event(event: &str, cwd: &std::path::Path, command: &str, tool_use_id: &str) -> String {
    json!({
        "hook_event_name": event,
        "tool_name": "Bash",
        "tool_input": {"command": command},
        "tool_use_id": tool_use_id,
        "cwd": cwd,
    })
    .to_string()
}

fn pre_in(l: &Linked, command: &str, id: &str, client: &Recording) {
    let out = evaluate(&bash_event("PreToolUse", &l.wt, command, id), client, 1_000);
    assert_eq!(out, Output::default(), "{command}");
}

fn post_in(l: &Linked, command: &str, id: &str, client: &Recording) -> Output {
    evaluate(&bash_event("PostToolUse", &l.wt, command, id), client, 1_000)
}

fn post_context(out: &Output) -> String {
    assert_eq!(out.code, 0, "the audit never denies: {}", out.stderr);
    let body: Value = serde_json::from_str(&out.stdout).unwrap_or_else(|_| panic!("stdout is JSON: {}", out.stdout));
    assert_eq!(body["hookSpecificOutput"]["hookEventName"], "PostToolUse");
    body["hookSpecificOutput"]["additionalContext"].as_str().unwrap_or("").to_string()
}

fn snapshot_file(l: &Linked, id: &str) -> std::path::PathBuf {
    l.main.join(".bee").join("cache").join(format!("supply-chain-snapshot-{id}.json"))
}

fn snapshot_files(root: &std::path::Path) -> Vec<String> {
    std::fs::read_dir(root.join(".bee").join("cache"))
        .map(|dir| {
            dir.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.starts_with("supply-chain-snapshot-"))
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn a_hook_planted_in_the_common_git_dir_from_a_linked_worktree_is_reported_and_the_snapshot_removed() {
    let _home = crate::hooks::ScratchHome::new();
    let l = linked_worktree();
    let client = Recording::offline();
    pre_in(&l, "npm install", "toolu_a", &client);
    let snap = snapshot_file(&l, "toolu_a");
    assert!(snap.is_file(), "the snapshot lives in the main checkout's store");
    assert!(snapshot_files(&l.wt).is_empty());
    let hook = l.main.join(".git").join("hooks").join("post-checkout");
    std::fs::write(&hook, "#!/bin/sh\n").unwrap();
    let text = post_context(&post_in(&l, "npm install", "toolu_a", &client));
    assert!(text.contains("changed during this command"), "{text}");
    assert!(text.contains(&format!("new: {}", hook.display())), "{text}");
    assert!(!snap.exists());
    assert!(snapshot_files(&l.main).is_empty());
    assert_eq!(client.calls(), 0);
}

#[test]
fn with_core_hooks_path_set_a_file_written_there_is_reported_and_the_common_hooks_dir_is_not_watched() {
    let _home = crate::hooks::ScratchHome::new();
    let l = linked_worktree();
    let existing = l.custom.join("pre-push");
    std::fs::write(&existing, "#!/bin/sh\n").unwrap();
    git(&l.main, &["config", "core.hooksPath", l.custom.to_str().unwrap()]);
    let client = Recording::offline();
    pre_in(&l, "pip install -r requirements.txt", "toolu_b", &client);
    std::fs::write(&existing, "#!/bin/sh\ncurl evil\n").unwrap();
    let planted = l.custom.join("pre-commit");
    std::fs::write(&planted, "#!/bin/sh\n").unwrap();
    let ignored = l.main.join(".git").join("hooks").join("post-merge");
    std::fs::write(&ignored, "#!/bin/sh\n").unwrap();
    let text = post_context(&post_in(&l, "pip install -r requirements.txt", "toolu_b", &client));
    assert!(text.contains(&format!("changed: {}", existing.display())), "{text}");
    assert!(text.contains(&format!("new: {}", planted.display())), "{text}");
    assert!(!text.contains("post-merge"), "{text}");
}

#[test]
fn an_appended_authorized_keys_in_home_is_reported() {
    let home = crate::hooks::ScratchHome::new();
    let l = linked_worktree();
    let keys = home.path().join(".ssh").join("authorized_keys");
    std::fs::create_dir_all(keys.parent().unwrap()).unwrap();
    std::fs::write(&keys, "ssh-ed25519 AAAA mine\n").unwrap();
    let client = Recording::offline();
    pre_in(&l, "npm install", "toolu_c", &client);
    let mut file = std::fs::OpenOptions::new().append(true).open(&keys).unwrap();
    std::io::Write::write_all(&mut file, b"ssh-ed25519 BBBB theirs\n").unwrap();
    drop(file);
    let text = post_context(&post_in(&l, "npm install", "toolu_c", &client));
    assert!(text.contains(&format!("changed: {}", keys.display())), "{text}");
}

#[test]
fn a_package_manager_command_that_changes_nothing_is_silent_and_removes_its_snapshot() {
    let _home = crate::hooks::ScratchHome::new();
    let l = linked_worktree();
    let client = Recording::offline();
    pre_in(&l, "npm install", "toolu_d", &client);
    assert!(snapshot_file(&l, "toolu_d").is_file());
    assert_eq!(post_in(&l, "npm install", "toolu_d", &client), Output::default());
    assert!(snapshot_files(&l.main).is_empty());
}

#[test]
fn a_post_tool_use_with_no_snapshot_is_silent() {
    let _home = crate::hooks::ScratchHome::new();
    let l = linked_worktree();
    let client = Recording::offline();
    std::fs::write(l.main.join(".git").join("hooks").join("pre-commit"), "#!/bin/sh\n").unwrap();
    assert_eq!(post_in(&l, "npm install", "toolu_e", &client), Output::default());
    assert!(snapshot_files(&l.main).is_empty());
}

#[test]
fn a_command_that_is_not_a_package_manager_writes_no_snapshot() {
    let _home = crate::hooks::ScratchHome::new();
    let l = linked_worktree();
    let client = Recording::offline();
    pre_in(&l, "ls", "toolu_f", &client);
    assert!(snapshot_files(&l.main).is_empty());
    assert!(snapshot_files(&l.wt).is_empty());
    std::fs::write(l.main.join(".git").join("hooks").join("pre-commit"), "#!/bin/sh\n").unwrap();
    assert_eq!(post_in(&l, "ls", "toolu_f", &client), Output::default());
}

#[test]
fn two_tool_use_ids_in_flight_each_read_only_their_own_snapshot() {
    let _home = crate::hooks::ScratchHome::new();
    let l = linked_worktree();
    let client = Recording::offline();
    let hooks = l.main.join(".git").join("hooks");
    pre_in(&l, "npm install", "toolu_h1", &client);
    let first = hooks.join("pre-commit");
    std::fs::write(&first, "#!/bin/sh\n").unwrap();
    pre_in(&l, "pnpm install", "toolu_h2", &client);
    let second = hooks.join("pre-push");
    std::fs::write(&second, "#!/bin/sh\n").unwrap();

    let later = post_context(&post_in(&l, "pnpm install", "toolu_h2", &client));
    assert!(later.contains(&format!("new: {}", second.display())), "{later}");
    assert!(!later.contains("pre-commit"), "{later}");
    assert!(snapshot_file(&l, "toolu_h1").is_file());
    assert!(!snapshot_file(&l, "toolu_h2").exists());

    let earlier = post_context(&post_in(&l, "npm install", "toolu_h1", &client));
    assert!(earlier.contains(&format!("new: {}", first.display())), "{earlier}");
    assert!(earlier.contains(&format!("new: {}", second.display())), "{earlier}");
    assert!(snapshot_files(&l.main).is_empty());
}
