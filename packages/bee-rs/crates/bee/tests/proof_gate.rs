// The proof gate's own contracts.
//
// bee's central claim is "green caps the cell; red refuses the cap". That
// claim is only worth as much as the command behind it, so the command itself
// needs pinning — twice over:
//
//   1. CI must run the command a local `bee cells finish` runs. It did not:
//      ci.yml appended `-- --test-threads=1` to a declared command that has no
//      such flag, so the suite CI proved green was a DIFFERENT suite from the
//      one gating cells — and the parallel one was the red one.
//   2. CI must run on the change it is gating. Both workflows were
//      schedule-only while the session preamble told agents to "check CI
//      instead of running anything locally", i.e. to trust evidence that could
//      predate the change by a day.
//
// Both are cheap to state and were expensive to miss, so they are laws here
// rather than review habits.

use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    // …/beehive/packages/bee-rs/crates/bee -> …/beehive
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).ancestors().nth(4).unwrap().to_path_buf()
}

fn read(root: &Path, rel: &str) -> String {
    std::fs::read_to_string(root.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// The declared commands, minus any leading `VAR=...` environment prefix (CI
/// already has cargo on PATH; a local session may not). `commands.test` is a
/// string or a list of strings.
fn declared_test_invocations(root: &Path) -> Vec<String> {
    let config: serde_json::Value =
        serde_json::from_str(&read(root, ".bee/config.json")).expect(".bee/config.json parses");
    test_invocations(&config["commands"]["test"])
}

fn test_invocations(test: &serde_json::Value) -> Vec<String> {
    let raws: Vec<&str> = match test {
        serde_json::Value::String(s) => vec![s.as_str()],
        serde_json::Value::Array(items) => items
            .iter()
            .map(|v| {
                v.as_str()
                    .expect(".bee/config.json commands.test entries are strings")
            })
            .collect(),
        _ => panic!(".bee/config.json declares commands.test as a string or a list of strings"),
    };
    raws.into_iter().map(strip_env_prefix).collect()
}

fn entries_without_a_ci_run_line(entries: &[String], ci: &str) -> Vec<String> {
    entries
        .iter()
        .filter(|c| !c.starts_with("cargo test"))
        .filter(|c| !run_lines(ci, c).contains(c))
        .cloned()
        .collect()
}

fn declared_test_invocation(root: &Path) -> String {
    declared_test_invocations(root)
        .into_iter()
        .find(|c| c.starts_with("cargo test"))
        .expect(".bee/config.json commands.test has no cargo test entry")
}

fn strip_env_prefix(command: &str) -> String {
    let mut rest = command.trim();
    // `NAME=value ` assignments, value possibly quoted, repeated.
    while let Some(eq) = rest.find('=') {
        let name = &rest[..eq];
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_uppercase() || c == '_') {
            break;
        }
        let after = &rest[eq + 1..];
        let end = if let Some(stripped) = after.strip_prefix('"') {
            match stripped.find('"') {
                Some(close) => eq + 1 + 1 + close + 1,
                None => break,
            }
        } else {
            match after.find(' ') {
                Some(sp) => eq + 1 + sp,
                None => break,
            }
        };
        rest = rest[end..].trim_start();
    }
    rest.strip_prefix("bash scripts/own-profile.sh ")
        .unwrap_or(rest)
        .to_string()
}

fn cargo_test_lines(workflow: &str) -> Vec<String> {
    run_lines(workflow, "cargo test")
}

fn run_lines(workflow: &str, needle: &str) -> Vec<String> {
    workflow
        .lines()
        .map(str::trim)
        .filter(|l| !l.starts_with('#'))
        .filter(|l| l.contains(needle))
        .map(|l| {
            // `run: <cmd>`, redirections and pipeline tails are plumbing
            // around the invocation, not flags passed to it.
            let l = l.strip_prefix("run:").unwrap_or(l).trim();
            let l = l.split('|').next().unwrap_or(l).trim();
            let l = l.split(" 2>&1").next().unwrap_or(l).trim();
            l.trim_end_matches('\\').trim().to_string()
        })
        .collect()
}

const WORKFLOWS: [&str; 2] = [".github/workflows/ci.yml", ".github/workflows/windows.yml"];

#[test]
fn ci_runs_the_declared_test_command_and_adds_no_flags_to_it() {
    let root = repo_root();
    let declared = declared_test_invocation(&root);
    let ci = read(&root, WORKFLOWS[0]);
    let missing = entries_without_a_ci_run_line(&declared_test_invocations(&root), &ci);
    assert!(
        missing.is_empty(),
        "{} has no run line equal to the declared test entries {missing:?}",
        WORKFLOWS[0]
    );
    assert!(
        declared.starts_with("cargo test"),
        "commands.test is expected to be a cargo invocation; got {declared:?}"
    );
    for wf in WORKFLOWS {
        let lines = cargo_test_lines(&read(&root, wf));
        assert!(!lines.is_empty(), "{wf} runs no cargo test at all");
        for line in lines {
            assert_eq!(
                line, declared,
                "{wf} runs a different suite from .bee/config.json commands.test.\n\
                 A gate whose CI proof is a different command from the local one proves \
                 nothing about the local one — that is exactly how `-- --test-threads=1` \
                 kept a flaky parallel suite green on CI for the whole cutover."
            );
        }
    }
}

#[test]
fn a_list_valued_test_path_fails_parity_when_ci_has_no_run_line_for_its_clippy_entry() {
    let clippy = "cargo clippy --manifest-path packages/bee-rs/Cargo.toml";
    let suite = "cargo test --release --manifest-path packages/bee-rs/Cargo.toml";
    let entries = test_invocations(&serde_json::json!([
        format!("PATH=\"x:$PATH\" {clippy}"),
        format!("PATH=\"x:$PATH\" {suite}"),
    ]));
    assert_eq!(entries, vec![clippy.to_string(), suite.to_string()]);

    let without = format!("steps:\n  - name: Run tests\n    run: {suite}\n");
    assert_eq!(entries_without_a_ci_run_line(&entries, &without), vec![clippy.to_string()]);

    let commented = format!("steps:\n  # run: {clippy}\n  - name: Run tests\n    run: {suite}\n");
    assert_eq!(entries_without_a_ci_run_line(&entries, &commented), vec![clippy.to_string()]);

    let flagged = format!(
        "steps:\n  - name: Clippy\n    run: {clippy} -- -D warnings\n  - name: Run tests\n    run: {suite}\n"
    );
    assert_eq!(entries_without_a_ci_run_line(&entries, &flagged), vec![clippy.to_string()]);

    let with =
        format!("steps:\n  - name: Clippy\n    run: {clippy}\n  - name: Run tests\n    run: {suite}\n");
    assert!(entries_without_a_ci_run_line(&entries, &with).is_empty());
}

#[test]
fn a_string_valued_test_path_still_reads_as_one_entry() {
    let entries = test_invocations(&serde_json::json!("PATH=\"x:$PATH\" cargo test --release"));
    assert_eq!(entries, vec!["cargo test --release".to_string()]);
    assert!(entries_without_a_ci_run_line(&entries, "steps: []\n").is_empty());
}

#[cfg(unix)]
fn release_lines(script: &str, from: &str, to: &str) -> String {
    let start = script
        .find(from)
        .unwrap_or_else(|| panic!("scripts/release.sh no longer has {from:?}"));
    let end = start
        + script[start..]
            .find(to)
            .unwrap_or_else(|| panic!("scripts/release.sh has no {to:?} after {from:?}"));
    let end = end + script[end..].find('\n').expect("a line end");
    script[start..end].to_string()
}

#[cfg(unix)]
fn release_harness(body: &str) -> String {
    let script = read(&repo_root(), "scripts/release.sh");
    format!(
        "set -euo pipefail\n{}\n{}\n{body}\n",
        release_lines(&script, "\nlog()  {", "log()  {").trim(),
        release_lines(&script, "\nfail() {", "fail() {").trim(),
    )
}

#[cfg(unix)]
struct ReleaseRepo {
    dir: tempfile::TempDir,
}

#[cfg(unix)]
impl ReleaseRepo {
    fn new(config: serde_json::Value) -> ReleaseRepo {
        let repo = ReleaseRepo { dir: tempfile::tempdir().unwrap() };
        repo.git(&["init", "-q", "-b", "main"]);
        repo.git(&["config", "user.email", "t@t"]);
        repo.git(&["config", "user.name", "t"]);
        repo.write(".gitignore", "trace\nharness.sh\n.bee/logs/\n.bee/cache/\n.bee/tmp/\n");
        repo.write(".bee/onboarding.json", "{}\n");
        repo.write(".bee/config.json", &config.to_string());
        repo.write(
            ".bee/verify/verify-app/control-bee",
            "printf '%s %s\\n' \"$1\" \"$VERIFY_HOME\" >> trace\n",
        );
        repo.write("plugin.json", "1.0.0\n");
        repo.git(&["add", "-A"]);
        repo.git(&["commit", "-q", "-m", "base"]);
        repo.git(&["tag", "v1.0.0"]);
        repo
    }

    fn write(&self, rel: &str, body: &str) {
        let path = self.dir.path().join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, body).unwrap();
    }

    fn commit(&self, rel: &str) {
        self.write(rel, "change\n");
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", rel]);
    }

    fn git(&self, args: &[&str]) -> String {
        let out = std::process::Command::new("git")
            .args(args)
            .current_dir(self.dir.path())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    fn run(&self, harness: &str, verify_home: Option<&str>) -> (bool, String, String) {
        self.write("harness.sh", harness);
        let mut cmd = std::process::Command::new("bash");
        cmd.arg("harness.sh")
            .current_dir(self.dir.path())
            .env("BEE", env!("CARGO_BIN_EXE_bee"))
            .env_remove("VERIFY_HOME")
            .stdin(std::process::Stdio::null());
        if let Some(home) = verify_home {
            cmd.env("VERIFY_HOME", home);
        }
        let out = cmd.output().expect("bash runs");
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }

    fn trace(&self) -> Vec<String> {
        let text = std::fs::read_to_string(self.dir.path().join("trace")).unwrap_or_default();
        text.lines().map(str::to_string).collect()
    }

    fn last_subject(&self) -> String {
        self.git(&["log", "-1", "--format=%s"]).trim().to_string()
    }
}

#[cfg(unix)]
fn gate_config(selected: &str) -> serde_json::Value {
    serde_json::json!({
        "commands": { "test": ["echo full >> trace"] },
        "test_impact": { "rules": [
            { "paths": ["a/**"], "commands": [selected] },
            { "paths": ["b/**"], "commands": ["echo other >> trace"] },
        ] },
    })
}

#[cfg(unix)]
fn run_gate_to_the_commit(repo: &ReleaseRepo, verify_home: Option<&str>) -> (bool, String, String) {
    let script = read(&repo_root(), "scripts/release.sh");
    let gate = release_lines(&script, "  # ----- the test gate", "  log \"commit   ");
    repo.write("plugin.json", "1.0.1\n");
    let body = format!(
        "drop_temp() {{ :; }}\n\
         ROOT=\"$(pwd)\"\nRELEASE_BEE=\"$BEE\"\nBEE_CONFIG=.bee/config.json\nBACKUP_DIR=unused\n\
         LAST_TAG=v1.0.0\nRUN_TESTS=1\nARG_VERSION=1.0.1\nCOMMIT_SUBJECT=\"\"\nCHANGED=(plugin.json)\n\
         {gate}\necho GATE-PASSED"
    );
    repo.run(&release_harness(&body), verify_home)
}

#[cfg(unix)]
#[test]
fn a_red_affected_run_stops_the_release_before_the_commit() {
    let repo = ReleaseRepo::new(gate_config("false"));
    repo.commit("a/code.rs");
    let (ok, stdout, stderr) = run_gate_to_the_commit(&repo, None);
    assert!(!ok, "{stderr}");
    assert!(!stdout.contains("GATE-PASSED"), "{stdout}");
    assert!(stderr.contains("the affected tests went RED"), "{stderr}");
    assert_eq!(repo.last_subject(), "a/code.rs", "no release commit after a red run");
    assert!(repo.trace().is_empty(), "no smoke after a red run: {:?}", repo.trace());
}

#[cfg(unix)]
#[test]
fn a_green_affected_run_runs_only_the_selected_tests_then_the_smoke_then_commits() {
    let repo = ReleaseRepo::new(gate_config("echo selected >> trace"));
    repo.commit("a/code.rs");
    let (ok, stdout, stderr) = run_gate_to_the_commit(&repo, None);
    assert!(ok, "{stderr}");
    assert!(stdout.contains("GATE-PASSED"), "{stdout}");
    let trace = repo.trace();
    assert_eq!(trace.len(), 2, "{trace:?}");
    assert_eq!(trace[0], "selected", "{stderr}");
    let smoke_home = trace[1].strip_prefix("smoke ").expect("the smoke ran");
    let checkout = repo.dir.path().file_name().unwrap().to_string_lossy().into_owned();
    assert!(
        smoke_home.ends_with(&format!("{checkout}/.bee/tmp/verify-home")),
        "the smoke folder is inside the checkout: {smoke_home}"
    );
    assert_eq!(repo.last_subject(), "Release 1.0.1");
}

#[cfg(unix)]
#[test]
fn a_verify_home_from_the_caller_wins_over_the_folder_in_the_checkout() {
    let repo = ReleaseRepo::new(gate_config("echo selected >> trace"));
    repo.commit("a/code.rs");
    let (ok, _, stderr) = run_gate_to_the_commit(&repo, Some("/caller/home"));
    assert!(ok, "{stderr}");
    assert_eq!(repo.trace().last().unwrap(), "smoke /caller/home");
}

#[cfg(unix)]
#[test]
fn a_release_with_no_declared_test_command_stops_before_the_commit() {
    let repo = ReleaseRepo::new(serde_json::json!({}));
    repo.commit("a/code.rs");
    let (ok, _, stderr) = run_gate_to_the_commit(&repo, None);
    assert!(!ok, "{stderr}");
    assert!(stderr.contains("no `commands.test`"), "{stderr}");
    assert_eq!(repo.last_subject(), "a/code.rs");
}

#[cfg(unix)]
fn run_release_deep_check(gate: &str, changed: &str) -> (bool, String, String) {
    let repo = ReleaseRepo::new(serde_json::json!({
        "deep_verify": { "release_gate": gate, "risk_paths": ["risk/**"] },
    }));
    repo.commit(changed);
    let script = read(&repo_root(), "scripts/release.sh");
    let check = release_lines(&script, "check_deep_debt() {", "\n}\n");
    let body = format!(
        "build_release_bee() {{ RELEASE_BEE=\"$BEE\"; }}\nDEEP_WARNING=\"\"\n{check}\n}}\n\
         check_deep_debt\nprintf 'KEPT<%s>\\n' \"$DEEP_WARNING\""
    );
    repo.run(&release_harness(&body), None)
}

#[cfg(unix)]
#[test]
fn the_release_warns_about_risky_code_with_no_deep_run_and_goes_on() {
    let (ok, stdout, stderr) = run_release_deep_check("after_release", "risk/code.rs");
    assert!(ok, "{stderr}");
    assert!(stderr.contains("risk/code.rs"), "{stderr}");
    let kept = stdout.split_once("KEPT<").expect("the release went on").1;
    assert!(kept.contains("risk/code.rs"), "the warning is kept for the end: {stdout}");

    let (ok, stdout, stderr) = run_release_deep_check("after_release", "safe/code.rs");
    assert!(ok, "{stderr}");
    assert!(stdout.contains("KEPT<>"), "no warning to repeat: {stdout}");
}

#[cfg(unix)]
#[test]
fn a_refusing_deep_check_stops_the_release() {
    let (ok, stdout, stderr) = run_release_deep_check("before_release", "risk/code.rs");
    assert!(!ok, "{stderr}");
    assert!(!stdout.contains("KEPT<"), "{stdout}");
    assert!(stderr.contains("nothing was changed"), "{stderr}");
}

#[test]
fn the_release_checks_the_deep_debt_before_it_writes_and_repeats_the_warning_at_the_end() {
    let script = read(&repo_root(), "scripts/release.sh");
    let at = |needle: &str| {
        script.find(needle).unwrap_or_else(|| panic!("scripts/release.sh has no {needle:?}"))
    };
    assert!(at("\n  check_deep_debt\n") < at("bump_version_field \"$PLUGIN_JSON\""));
    assert!(at("\n  check_deep_debt\nfi\n") < at("git push origin main"));
    assert!(at("printf '%s\\n' \"$DEEP_WARNING\"") < at("log \"OK "));
}

#[test]
fn each_cargo_call_of_the_release_goes_through_the_profile_of_the_checkout() {
    let script = read(&repo_root(), "scripts/release.sh");
    let calls: Vec<&str> = script
        .lines()
        .map(str::trim)
        .filter(|l| !l.starts_with('#') && !l.starts_with("log "))
        .filter(|l| ["cargo build", "cargo run", "cargo test"].iter().any(|c| l.contains(c)))
        .collect();
    assert_eq!(calls.len(), 2, "{calls:?}");
    for call in calls {
        assert!(call.starts_with("bash scripts/own-profile.sh cargo "), "{call}");
    }
}

#[test]
fn ci_runs_on_the_change_it_gates_not_only_on_a_timer() {
    let root = repo_root();
    for wf in WORKFLOWS {
        let text = read(&root, wf);
        // The `on:` block ends at the first column-0 key after it.
        let on = text
            .split_once("\non:")
            .map(|(_, rest)| rest)
            .unwrap_or_else(|| panic!("{wf} has no on: block"));
        let block: String = on
            .lines()
            .take_while(|l| l.is_empty() || l.starts_with(' ') || l.starts_with('#'))
            .collect::<Vec<_>>()
            .join("\n");
        for trigger in ["push:", "pull_request:"] {
            assert!(
                block.lines().map(str::trim).any(|l| l == trigger),
                "{wf} does not trigger on {trigger} — its freshest evidence can predate the \
                 change it gates. Block was:\n{block}"
            );
        }
    }
}

#[test]
fn env_prefix_stripping_only_eats_environment_assignments() {
    assert_eq!(strip_env_prefix("cargo test --release"), "cargo test --release");
    assert_eq!(strip_env_prefix("PATH=\"a:$PATH\" cargo test"), "cargo test");
    assert_eq!(strip_env_prefix("A=1 B=2 cargo test"), "cargo test");
    // Not an assignment: an `=` inside the command itself is left alone.
    assert_eq!(strip_env_prefix("cargo test --cfg x=y"), "cargo test --cfg x=y");
}

// ── the qualified-proof teaching fence ─────────────────────────────────────
//
// `PROOF_RESULT_VALUES` closed the proof line's result segment over three
// values (docs/history/proof-strength-and-expiry, D1). A doc, prompt or
// refusal message still showing the now-refused bare `green` teaches the
// refused form — the reader copies the example and the cap refuses.
//
// This is an ALLOWLIST, `route_class_parity.rs`'s design: it names the sites
// that TEACH the form by example and asserts each one still shows a qualified
// value. It is deliberately NOT a whole-tree denylist — the read path stays
// tolerant of historical bare-`green` caps (D2), and the fixtures in
// `verbs/cells/proof.rs`, `verbs/work.rs`, `verbs/mailbox.rs` and
// `verbs/drivers/close.rs` are that tolerance's in-tree evidence. A denylist
// would forbid the evidence along with the mistake.
//
// The rot guard is the anchor: a listed site whose anchor is gone FAILS
// rather than quietly dropping out of the set.

/// The vocabulary's single home. This file reads it as TEXT — the constant is
/// `pub(crate)` and an integration test cannot import it — and states no value
/// of its own, so the fence cannot agree with a stale copy of itself.
const FINISH_SUPPORT_RS: &str = "packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs";

/// (path, anchor). The anchor identifies the line carrying that site's
/// example; that line must hold one of `PROOF_RESULT_VALUES`. Where a site
/// teaches by example twice, one anchor matches both lines and both are
/// checked.
const TEACHING_SITES: &[(&str, &str)] = &[
    ("packages/bee/prompts/worker-cell.md", "cargo test -p bee"),
    ("skills/bee-swarming/references/worker-details.md", "cargo test -p bee"),
    ("docs/product-description/verification/lifecycle.md", r#""outcome":"note added""#),
    ("docs/product-description/verification/foundations.md", r#"--report "<cmd>"#),
    ("docs/product-description/lifecycle/execution.md", "cargo test -p auth"),
    ("site/guide/vi/cell-lane.html", "cargo test -p auth"),
    (
        "packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs",
        "Test gates disabled by repo declaration",
    ),
    (
        "packages/bee-rs/crates/bee/src/hooks/session_preamble/tests.rs",
        "Test gates disabled by repo declaration",
    ),
    (
        "packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs",
        "refused — --report is required",
    ),
];

/// Read the `const PROOF_RESULT_VALUES: [&str; N] = [ … ];` initializer out of
/// `finish_support.rs` as text. The declared arity is checked against what was
/// found, so a misparse says so instead of fencing a half-read list.
fn proof_result_values(src: &str) -> Vec<String> {
    let decl = "const PROOF_RESULT_VALUES: [&str; ";
    let at = src.find(decl).unwrap_or_else(|| {
        panic!(
            "`PROOF_RESULT_VALUES` is no longer declared as `{decl}...` in {FINISH_SUPPORT_RS}.\n\n\
             FIX: point this parser at the new declaration — do NOT paste the values in here."
        )
    });
    let rest = &src[at + decl.len()..];
    let arity: usize = rest[..rest.find(']').expect("the `[&str; N]` type is unterminated")]
        .trim()
        .parse()
        .expect("`PROOF_RESULT_VALUES` has a non-numeric arity in its type");

    let eq = rest.find('=').expect("the declaration has no `=`");
    let open = eq + rest[eq..].find('[').expect("the initializer has no `[`");
    let close = open + rest[open..].find(']').expect("the initializer has no `]`");
    // One value per line, each on its own line under its meaning comment.
    let values: Vec<String> = rest[open + 1..close]
        .lines()
        .filter_map(|l| l.trim().strip_prefix('"'))
        .filter_map(|l| l.split('"').next())
        .map(str::to_string)
        .collect();

    assert_eq!(
        values.len(),
        arity,
        "read {values:?} out of `PROOF_RESULT_VALUES` but its type declares {arity} value(s) — \
         this fence misparsed the source and would guard the wrong list"
    );
    values
}

#[test]
fn every_site_teaching_the_proof_line_shows_a_qualified_result() {
    let root = repo_root();
    let values = proof_result_values(&read(&root, FINISH_SUPPORT_RS));
    let mut bare: Vec<String> = Vec::new();

    for (rel, anchor) in TEACHING_SITES {
        let text = read(&root, rel);
        let mut anchored = 0usize;
        for (i, line) in text.lines().enumerate() {
            if !line.contains(anchor) {
                continue;
            }
            anchored += 1;
            if !values.iter().any(|v| line.contains(v.as_str())) {
                bare.push(format!("  {rel}:{}\n      {}", i + 1, line.trim()));
            }
        }
        assert!(
            anchored > 0,
            "{rel} no longer carries the anchor {anchor:?}, so this fence stopped reading it.\n\n\
             A site that silently drops out of the allowlist is the drift this test exists to \
             catch. FIX: update the anchor here, or drop the site if that document genuinely \
             stopped teaching the proof line by example."
        );
    }

    assert!(
        bare.is_empty(),
        "site(s) teaching the cap's proof line show a result segment that is not one of [{}] \
         ({FINISH_SUPPORT_RS}):\n\n{}\n\nAn example showing an unqualified `green` teaches the \
         form the cap now REFUSES — the reader copies it and the cap refuses. FIX: qualify the \
         example with the honest value for that site.",
        values.join(" "),
        bare.join("\n"),
    );
}
