// bee test — Rust port of bee.mjs handleTest (~7745) +
// renderTestCommandLines (~7601), backed by lib/test-runner.mjs
// (declaredTestCommands / runDeclaredTests / firstFailureLine /
// spawnDeclaredCommand / TEST_RESULTS_RELATIVE) and lib/state.mjs
// normalizeCommands (~211). Spec: docs/specs/test-simple.md.
//
// Mirrors bee.mjs's dispatch end to end for the accepted shapes:
//   root resolution -> manifest-drift check (cache write) -> handleTest
//   (runDeclaredTests: run each declared command through a POSIX sh, capture
//   combined output, write .bee/logs/test-results.json) -> emit (drift
//   stderr line, stdout payload) -> timing ("[bee] test Nms").
//
// Verified semantics (bee.mjs + lib/test-runner.mjs):
//   - Declaration: merged .bee/config.json + config.local.json ->
//     commands.test; normalizeCommands keeps a trimmed non-empty string, or
//     (test only) a trimmed non-empty-string array; declaredTestCommands then
//     drops the "none" sentinel entries; empty -> undeclared.
//   - Runner: every command runs sequentially (never short-circuits), cwd =
//     root, via `bash -c <command>` on win32 (probed once — Git Bash) and the
//     platform POSIX sh otherwise. Output is stdout-then-stderr concatenated;
//     failure_excerpt is the last ≤500 UTF-16 units of the JS-trimmed output
//     (null on pass), or "(no output; exit <exit>)" when empty; a signal
//     death records exit null.
//   - Record: {ran_at, green, head, commands:[{command, exit, duration_ms,
//     failure_excerpt}]} written via writeJsonAtomic (pretty + "\n").
//   - Green: text = ✓ lines + "next: green (record: ...)" line, exit 0.
//     Red: ✗ lines carry ", exit N" (or "spawn-failed"), "next: <first
//     failure line> — fix before capping", exit 1 (record still written).
//     Undeclared: 4 fixed lines, {green:null, undeclared:true}, exit 0.
//
// `state::read_config_raw` and `registry::check_manifest_drift` warn
// natively and fall back, and are infallible — a corrupt config reads as no
// config and `bee test` reports "undeclared" after its own warning.
//
// Known divergences (documented, unreachable in practice): a spawn error
// AFTER the successful shell probe embeds Rust's io error text where Node
// embeds "spawnSync ... ENOENT"; Node's 64 MiB maxBuffer kill and its
// 10-second probe timeout are not replicated; a results-file write failure
// after the run reports Rust's io message where Node reports the V8 one
// (the .bee/logs dir is pre-flighted before the drift write to keep that
// path all but impossible).

use crate::fsutil::{self, ensure_dir, write_json_atomic};
use crate::jsjson;
use crate::registry::check_manifest_drift;
use crate::roots::{resolve_store_root_any as resolve_store_root, Roots};
use crate::state::read_config_raw;
use crate::storage::record::Outcome as RunOutcome;
use crate::storage::run::{self as storage_run, Run, EXIT_STOPPED, EXIT_STORAGE_LIMIT};
use crate::storage::{Feature, Refusal, Store};
use crate::verbs::cells::finish_support::{count_before, libtest_tests_run};
use crate::verbs::test_impact::{changed_files, select, Change, Selection};
use crate::verbs::{emit_no_root_error, emit_unsupported_root, record_timing};
use serde_json::{Map, Value};
use std::ffi::OsString;
use std::path::Path;
use std::process::{Command, ExitCode, Output, Stdio};
use std::time::Instant;

/// TEST_RESULTS_RELATIVE (lib/test-runner.mjs:30).
const TEST_RESULTS_RELATIVE: &str = ".bee/logs/test-results.json";

const ZERO_TESTS_EXCERPT: &str = "bee test: this command ran 0 tests, so it proves nothing — fix its filter in test_impact";

enum Request {
    Declared,
    Affected { base: String, committed: bool, dry_run: bool },
}

enum RecordScope {
    Declared,
    Affected { base: String, files: Vec<String> },
    Fallback { base: Option<String>, files: Vec<String>, reason: String },
}

impl RecordScope {
    fn fields(&self) -> [(&'static str, Value); 4] {
        let (scope, base, files, reason) = match self {
            RecordScope::Declared => ("full", None, None, None),
            RecordScope::Affected { base, files } => ("affected", Some(base), Some(files), None),
            RecordScope::Fallback { base, files, reason } => ("full", base.as_ref(), Some(files), Some(reason)),
        };
        [
            ("scope", Value::from(scope)),
            ("base", base.map_or(Value::Null, |b| Value::from(b.clone()))),
            ("files", files.map_or(Value::Null, |f| Value::from(f.clone()))),
            ("full_reason", reason.map_or(Value::Null, |r| Value::from(r.clone()))),
        ]
    }

    fn summary(&self, commands: usize) -> Option<String> {
        match self {
            RecordScope::Declared => None,
            RecordScope::Affected { base, files } => Some(scope_line("affected", commands, files, Some(base))),
            RecordScope::Fallback { base, files, reason } => Some(format!(
                "{}\nfull suite because {reason}",
                scope_line("full", commands, files, base.as_deref())
            )),
        }
    }
}

fn scope_line(scope: &str, commands: usize, files: &[String], base: Option<&str>) -> String {
    format!(
        "scope: {scope} — {commands} command(s) for {} changed file(s) since {}",
        files.len(),
        base.unwrap_or("an unreadable base")
    )
}

enum Plan {
    Undeclared,
    Nothing(Change),
    Run { commands: Vec<String>, scope: RecordScope },
}

fn plan(root: &Path, request: &Request) -> Plan {
    let Some(declared) = declared_test_commands(root) else {
        return Plan::Undeclared;
    };
    let Request::Affected { base, committed, .. } = request else {
        return Plan::Run { commands: declared, scope: RecordScope::Declared };
    };
    let change = match changed_files(root, base, *committed) {
        Ok(change) => change,
        Err(cause) => {
            return Plan::Run {
                commands: declared,
                scope: RecordScope::Fallback {
                    base: None,
                    files: Vec::new(),
                    reason: format!("the base cannot be read: {cause}"),
                },
            }
        }
    };
    scoped(root, declared, change)
}

fn scoped(root: &Path, declared: Vec<String>, change: Change) -> Plan {
    match select(&read_config_raw(root), &declared, &change.files) {
        Selection::Nothing => Plan::Nothing(change),
        Selection::Affected { commands } => Plan::Run {
            commands,
            scope: RecordScope::Affected { base: change.base, files: change.files },
        },
        Selection::Full { reason } => Plan::Run {
            commands: declared,
            scope: RecordScope::Fallback { base: Some(change.base), files: change.files, reason },
        },
    }
}

fn parse_args(args: &[OsString]) -> Option<(Result<Request, String>, bool)> {
    let mut use_json = false;
    let mut affected = false;
    let mut committed = false;
    let mut dry_run = false;
    let mut base: Option<String> = None;
    let mut rest = args.iter();
    while let Some(a) = rest.next() {
        match a.to_str()? {
            "--json" => use_json = true,
            "--affected" => affected = true,
            "--committed" => committed = true,
            "--dry-run" => dry_run = true,
            "--base" => base = Some(rest.next()?.to_str()?.to_string()),
            _ => return None, // unknown flags/positionals/--json=x — Node's error paths
        }
    }
    let request = match (affected, base) {
        (true, Some(base)) => Ok(Request::Affected { base, committed, dry_run }),
        (true, None) => Err("bee test --affected needs --base <ref>".to_string()),
        (false, None) if !committed && !dry_run => Ok(Request::Declared),
        (false, _) => Err("--base, --committed and --dry-run need bee test --affected".to_string()),
    };
    Some((request, use_json))
}

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    if args.first()?.to_str()? != "test" {
        return None;
    }
    match parse_args(&args[1..])? {
        (Ok(request), use_json) => run(request, use_json, t0),
        (Err(message), use_json) => Some(emit_error(&message, use_json)),
    }
}

fn run(request: Request, use_json: bool, t0: Instant) -> Option<ExitCode> {
    let cwd = std::env::current_dir().ok()?;
    let root = match resolve_store_root(&cwd) {
        Roots::Ordinary(r) => r,
        Roots::Unsupported(why) => {
            return Some(emit_unsupported_root(&cwd, "test", use_json, t0, &why))
        }
        Roots::None => return Some(emit_no_root_error(&cwd, "test", use_json, t0)),
    };
    let plan = plan(&root, &request);
    if matches!(request, Request::Affected { dry_run: true, .. }) {
        let (result, text) = dry_run_report(&plan);
        print_report(result, &text, use_json);
        return Some(ExitCode::SUCCESS);
    }

    // Everything that can still delegate happens BEFORE the drift check: its
    // cache write would otherwise swallow the Node re-run's drift line.
    let shell = if matches!(plan, Plan::Run { .. }) {
        let s = posix_shell()?; // no POSIX sh — Node's cmd.exe fallback owns it
        // Pre-flight the record dir so the post-run writeJsonAtomic (whose
        // failure text is Node-owned) can only fail on a hard race.
        ensure_dir(&root.join(".bee").join("logs")).ok()?;
        Some(s)
    } else {
        None
    };

    let drift = check_manifest_drift(&root);

    // ── handleTest ─────────────────────────────────────────────────────────
    let (result, text, exit_code) = match plan {
        Plan::Undeclared => {
            // runDeclaredTests undeclared: nothing runs, nothing is written.
            let (result, text) = undeclared_report();
            (result, text, 0u8)
        }
        Plan::Nothing(change) => {
            let (result, text) = nothing_report(&change);
            (result, text, 0u8)
        }
        Plan::Run { commands, scope } => {
            let warning = shared_target_warning(
                std::env::var("CARGO_TARGET_DIR").ok().as_deref(),
                &root,
                &live_worktrees_for(&root),
            );
            if let Some(w) = &warning {
                eprintln!("{w}");
            }
            let run = run_recorded(&root, &commands, shell?, &scope);
            if let Some(msg) = &run.write_error {
                // Node: writeJsonAtomic throws -> main's catch -> emitError.
                // (Rust io text, not V8's — see the divergence note above.)
                let code = emit_error(msg, use_json);
                record_timing(&root, "test", t0, false);
                return Some(code);
            }
            let mut lines: Vec<String> = scope.summary(commands.len()).into_iter().collect();
            lines.extend(render_test_command_lines(&run));
            let green = run.green;
            let mut result = Map::new();
            result.insert("green".into(), Value::Bool(green));
            result.insert("undeclared".into(), Value::Bool(false));
            result.insert("ran_at".into(), Value::from(run.ran_at.clone()));
            result.insert(
                "commands".into(),
                Value::Array(run.commands.iter().map(command_result_value).collect()),
            );
            result.insert("results".into(), Value::from(TEST_RESULTS_RELATIVE));
            if !matches!(scope, RecordScope::Declared) {
                result.extend(scope.fields().map(|(k, v)| (k.to_string(), v)));
            }
            if let Some(w) = warning {
                result.insert("shared_target_warning".into(), Value::from(w));
            }
            if green {
                lines.push(format!(
                    "next: green (record: {TEST_RESULTS_RELATIVE}) — back to what you were doing"
                ));
                (result, lines.join("\n"), 0u8)
            } else {
                let first = first_failure_line(&run)
                    .unwrap_or_else(|| "see the failure excerpt in the record".to_string());
                lines.push(format!("next: {first} — fix before capping"));
                (result, lines.join("\n"), run.failure_code)
            }
        }
    };

    // ── emit (bee.mjs ~8373) ───────────────────────────────────────────────
    if drift.manifest_changed {
        eprintln!("manifest_changed: true — {}", drift.hint);
    }
    print_report(result, &text, use_json);
    record_timing(&root, "test", t0, exit_code == 0);
    Some(ExitCode::from(exit_code))
}

fn print_report(result: Map<String, Value>, text: &str, use_json: bool) {
    if use_json {
        println!("{}", jsjson::stringify_pretty(&Value::Object(result)));
    } else {
        println!("{text}");
    }
}

fn undeclared_report() -> (Map<String, Value>, String) {
    let mut result = Map::new();
    result.insert("green".into(), Value::Null);
    result.insert("undeclared".into(), Value::Bool(true));
    let text = [
        "No commands.test declared — nothing ran.",
        "bee test runs the project's ONE declared test path: set commands.test in .bee/config.json (a string, or an array run in order). It is the only declared test command — no local door runs it: each cap records its own proof line, bee close and bee worktree merge check that record and run nothing themselves, and CI runs the declared command on every push.",
        "Once declared, bee cells finish records a proof line, never a boundary run.",
        "next: declare commands.test, then re-run bee test",
    ]
    .join("\n");
    (result, text)
}

fn nothing_report(change: &Change) -> (Map<String, Value>, String) {
    let mut result = Map::new();
    result.insert("green".into(), Value::Null);
    result.insert("undeclared".into(), Value::Bool(false));
    result.insert("scope".into(), Value::from("affected"));
    result.insert("base".into(), Value::from(change.base.clone()));
    result.insert("files".into(), Value::from(change.files.clone()));
    result.insert("commands".into(), Value::Array(Vec::new()));
    let text = format!(
        "{}\nnext: nothing to test — no changed code file and no matching rule; nothing ran, no record written",
        scope_line("affected", 0, &change.files, Some(&change.base))
    );
    (result, text)
}

fn dry_run_report(plan: &Plan) -> (Map<String, Value>, String) {
    let (mut result, text) = match plan {
        Plan::Undeclared => undeclared_report(),
        Plan::Nothing(change) => nothing_report(change),
        Plan::Run { commands, scope } => {
            let mut result = Map::new();
            result.extend(scope.fields().map(|(k, v)| (k.to_string(), v)));
            result.insert("commands".into(), Value::from(commands.clone()));
            let mut lines: Vec<String> = scope.summary(commands.len()).into_iter().collect();
            if let RecordScope::Affected { files, .. } | RecordScope::Fallback { files, .. } = scope {
                lines.extend(files.iter().map(|f| format!("file: {f}")));
            }
            lines.extend(commands.iter().map(|c| format!("command: {c}")));
            lines.push("next: dry run — nothing ran, nothing written".to_string());
            (result, lines.join("\n"))
        }
    };
    result.insert("dry_run".into(), Value::Bool(true));
    (result, text)
}

fn live_worktrees_for(root: &Path) -> Vec<String> {
    let control = crate::herding::resolve_main_root(None).unwrap_or_else(|| root.to_path_buf());
    crate::herding::wave_ledger::live_worker_worktrees(
        &control,
        chrono::Utc::now().timestamp_millis(),
        crate::herding::wave_ledger::DEFAULT_STALE_AFTER_MS,
    )
}

fn shared_target_warning(
    target_dir: Option<&str>,
    checkout: &Path,
    live_worktrees: &[String],
) -> Option<String> {
    let dir = target_dir.map(str::trim).filter(|d| !d.is_empty())?;
    let canon_checkout = checkout.canonicalize().unwrap_or_else(|_| checkout.to_path_buf());
    let target = Path::new(dir);
    let target = target.canonicalize().unwrap_or_else(|_| target.to_path_buf());
    if target.starts_with(&canon_checkout) {
        return None;
    }
    let mut others: Vec<String> = Vec::new();
    for w in live_worktrees {
        let p = Path::new(w);
        let canon = p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
        if canon != canon_checkout && !others.contains(w) {
            others.push(w.clone());
        }
    }
    if others.is_empty() {
        return None;
    }
    Some(format!(
        "warning: CARGO_TARGET_DIR {dir} is shared, and the wave ledger counts a live worker in {}; a build there can replace binaries under this suite, so a red here may be false. FIX: wait for those workers, or re-run with a private CARGO_TARGET_DIR.",
        others.join(", ")
    ))
}

/// emitError (bee.mjs ~8385): JSON -> stdout {"error": msg} compact; text ->
/// stderr line. Exit 1.
fn emit_error(message: &str, use_json: bool) -> ExitCode {
    if use_json {
        let mut m = Map::new();
        m.insert("error".into(), Value::from(message));
        println!("{}", jsjson::stringify(&Value::Object(m)));
    } else {
        eprintln!("{message}");
    }
    ExitCode::FAILURE
}

// ── declaration (state.mjs normalizeCommands + test-runner.mjs
//    declaredTestCommands) ──────────────────────────────────────────────────

/// Ordered declared commands, or None when the repo declares no test path
/// (absent commands.test, empty after normalization, or only the "none"
/// sentinel).
pub(crate) fn declared_test_commands(root: &Path) -> Option<Vec<String>> {
    let config = read_config_raw(root);
    // normalizeCommands: non-object (or array) commands -> {}.
    let raw_test = config
        .get("commands")
        .and_then(Value::as_object)
        .and_then(|c| c.get("test"));
    let normalized: Vec<String> = match raw_test {
        Some(Value::String(s)) => {
            let t = js_trim(s);
            if t.is_empty() { Vec::new() } else { vec![t] }
        }
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(Value::as_str)
            .map(js_trim)
            .filter(|t| !t.is_empty())
            .collect(),
        _ => Vec::new(),
    };
    // declaredTestCommands: drop the no-test sentinel (decision 55b951e1).
    let cleaned: Vec<String> = normalized.into_iter().filter(|c| c != "none").collect();
    if cleaned.is_empty() { None } else { Some(cleaned) }
}

pub(crate) struct Affected {
    commands: Vec<String>,
    scope: RecordScope,
    pub(crate) full_reason: Option<String>,
    pub(crate) requested: bool,
}

impl Affected {
    pub(crate) fn commands(&self) -> &[String] {
        &self.commands
    }
}

pub(crate) fn affected(root: &Path, base: &str) -> Option<Affected> {
    let request = Request::Affected { base: base.to_string(), committed: true, dry_run: false };
    selection(root, plan(root, &request))
}

pub(crate) fn affected_among(root: &Path, base: String, files: Vec<String>) -> Option<Affected> {
    let declared = declared_test_commands(root)?;
    selection(root, scoped(root, declared, Change { base, files }))
}

fn selection(root: &Path, plan: Plan) -> Option<Affected> {
    match plan {
        Plan::Undeclared | Plan::Nothing(_) => None,
        Plan::Run { commands, scope } => {
            let (full_reason, requested) = match &scope {
                RecordScope::Fallback { files, reason, .. } => (Some(reason.clone()), crate::verbs::test_impact::full_is_requested(&read_config_raw(root), files)),
                RecordScope::Declared | RecordScope::Affected { .. } => (None, false),
            };
            Some(Affected { commands, scope, full_reason, requested })
        }
    }
}

pub(crate) enum Ran {
    Green,
    Red,
    Unstarted,
}

pub(crate) fn run_affected(root: &Path, selected: &Affected) -> Result<Ran, String> {
    let shell = posix_shell().ok_or("no POSIX shell to run the tests with")?;
    ensure_dir(&root.join(".bee").join("logs")).map_err(|e| e.to_string())?;
    let run = run_recorded(root, &selected.commands, shell, &selected.scope);
    if let Some(why) = run.write_error {
        return Err(why);
    }
    let unstarted = run.commands.iter().any(|c| c.failure_excerpt.is_some() && c.exit.is_none_or(|code| code >= 126));
    Ok(match (run.green, unstarted) {
        (true, _) => Ran::Green,
        (false, true) => Ran::Unstarted,
        (false, false) => Ran::Red,
    })
}

// ── runner (test-runner.mjs runDeclaredTests) ──────────────────────────────

struct CommandResult {
    command: String,
    exit: Option<i64>,
    duration_ms: u64,
    failure_excerpt: Option<String>,
    /// full-failure-evidence: the path of the complete-output log for a
    /// failing command (relative, `.bee/logs/test-failure-test-<index>.log`),
    /// or `None` when the command passed or the log write failed.
    failure_log: Option<String>,
}

struct TestRun {
    ran_at: String,
    green: bool,
    commands: Vec<CommandResult>,
    failure_code: u8,
    /// Set when the record write failed (Node throws there).
    write_error: Option<String>,
}

/// Build the `<shell> -c <command>` spawn.
///
/// FIXED (was: PATH set to the parent's own PATH, bare `bash` spawned). That
/// only moved the resolution from CreateProcess's System32-first order to
/// PATH's own order — and on a WSL-enabled host System32 comes FIRST on PATH
/// too, so the proof gate ran the project's test command inside WSL. The
/// resolution now lives in crate::shell, which pins a real Win32 bash at the
/// head of the child's PATH while keeping argv[0] the bare word `bash` (so
/// "bash: line 1: ..." excerpt prefixes are unchanged).
fn shell_command(shell: &str) -> Command {
    crate::shell::command().unwrap_or_else(|| Command::new(shell))
}

/// posixShell: the shared resolver's answer, probed once per process.
fn posix_shell() -> Option<&'static str> {
    crate::shell::posix_shell()
}

fn go_tests_run(proof: &str) -> Option<u64> {
    let (mut tagged, mut untagged, mut warnings, mut seen) = (0u64, 0u64, 0u64, false);
    for line in proof.lines() {
        if is_go_cover_line_without_tests(line) {
            seen = true;
            continue;
        }
        if line.starts_with("testing: warning: no tests to run") {
            warnings += 1;
            continue;
        }
        let mut words = line.split_whitespace();
        let status = words.next().filter(|w| line.starts_with(*w));
        let (Some(status), Some(_package)) = (status, words.next()) else { continue };
        match status {
            "?" if line.trim_end().ends_with("[no test files]") => seen = true,
            "ok" if words.next().is_some_and(is_go_duration) => {
                seen = true;
                if line.trim_end().ends_with("[no tests to run]") {
                    tagged += 1;
                } else {
                    untagged += 1;
                }
            }
            _ => {}
        }
    }
    seen.then(|| untagged.saturating_sub(warnings.saturating_sub(tagged)))
}

fn is_go_duration(word: &str) -> bool {
    word == "(cached)" || word.strip_suffix('s').is_some_and(|n| n.parse::<f64>().is_ok())
}

fn node_tests_run(proof: &str) -> Option<u64> {
    proof
        .lines()
        .filter_map(|line| line.strip_prefix("\u{2139} tests ").or_else(|| line.strip_prefix("# tests ")))
        .filter_map(|count| count.trim_end().parse::<u64>().ok())
        .reduce(u64::saturating_add)
}

fn jest_or_vitest_tests_run(proof: &str) -> Option<u64> {
    proof
        .lines()
        .map(str::trim)
        .filter_map(|line| {
            if line.starts_with("No tests found, exiting with code 0")
                || line.starts_with("No test files found, exiting with code 0")
            {
                return Some(0);
            }
            let jest = line.starts_with("Tests:") && line.ends_with(" total");
            let vitest = line.starts_with("Tests  ") && line.ends_with(')');
            (jest || vitest).then(|| {
                line.split([',', '|', '('])
                    .flat_map(|part| [count_before(part, " passed"), count_before(part, " failed")])
                    .flatten()
                    .sum()
            })
        })
        .reduce(u64::saturating_add)
}

fn is_go_cover_line_without_tests(line: &str) -> bool {
    let columns: Vec<&str> = line.trim_end().split('\t').collect();
    matches!(columns[..], ["", package, "", coverage]
        if !package.is_empty() && coverage.starts_with("coverage: ") && coverage.ends_with("% of statements"))
}

fn pytest_tests_run(output: &str) -> Option<u64> {
    output
        .lines()
        .filter_map(|line| {
            let summary = line.trim().trim_matches(['=', ' ']);
            let (counts, duration) = summary.rsplit_once(" in ")?;
            duration.split_whitespace().next()?.strip_suffix('s')?.parse::<f64>().ok()?;
            if counts == "no tests ran" {
                return Some(0);
            }
            let mut ran = None;
            for part in counts.split(", ") {
                let (number, word) = part.split_once(' ')?;
                let number = number.parse::<u64>().ok()?;
                if matches!(word, "passed" | "failed") {
                    ran = Some(ran.unwrap_or(0u64).saturating_add(number));
                }
            }
            ran
        })
        .reduce(u64::saturating_add)
}

fn strip_ansi(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            plain.push(c);
            continue;
        }
        match chars.next() {
            Some('[') => {
                chars.find(|c| ('@'..='~').contains(c));
            }
            Some(' '..='/') => {
                chars.find(|c| ('0'..='~').contains(c));
            }
            _ => {}
        }
    }
    plain
}

pub(crate) fn output_ran_zero_tests(output: &str) -> bool {
    let plain = strip_ansi(output);
    [libtest_tests_run, go_tests_run, node_tests_run, jest_or_vitest_tests_run, pytest_tests_run]
        .iter()
        .filter_map(|count| count(&plain))
        .reduce(u64::saturating_add)
        == Some(0)
}

struct StorageStop {
    from: usize,
    exit: u8,
    text: String,
}

fn run_feature(root: &Path) -> Option<Feature> {
    let named = crate::verbs::worktree::resolve_worktree_feature(root).feature;
    named.and_then(|name| Feature::parse(&name).ok()).or_else(|| Feature::parse("bee-test").ok())
}

fn start_run(root: &Path) -> Result<Run, Refusal> {
    let feature = run_feature(root).ok_or_else(|| Refusal::new("bad_feature", "bee test has no safe feature name"))?;
    storage_run::start(&Store::of(root), feature, Vec::new())
}

fn run_managed(managed: &mut Result<Run, Refusal>, command: &mut Command) -> Result<Output, String> {
    match managed {
        Ok(run) => run.execute(command.stdout(Stdio::piped()).stderr(Stdio::piped())).map_err(|e| e.to_string()),
        Err(refusal) => Err(refusal.message.clone()),
    }
}

fn end_run(managed: Result<Run, Refusal>, last_started: usize) -> Option<StorageStop> {
    let ended = match managed {
        Ok(run) => run.end(),
        Err(refusal) => {
            let exit = if refusal.kind == "storage_limit" { EXIT_STORAGE_LIMIT } else { 1 };
            return Some(StorageStop { from: 0, exit, text: refusal.message });
        }
    };
    match ended {
        Ok(ended) if ended.outcome == RunOutcome::StorageLimit => Some(StorageStop {
            from: last_started,
            exit: EXIT_STORAGE_LIMIT,
            text: ended.limit_text.unwrap_or_else(|| "storage_limit: the run passed its limit".to_string()),
        }),
        Ok(ended) if ended.outcome == RunOutcome::Stopped => Some(StorageStop {
            from: last_started,
            exit: EXIT_STOPPED,
            text: "bee test: a signal stopped the run".to_string(),
        }),
        Ok(_) => None,
        Err(refusal) => Some(StorageStop { from: last_started, exit: 1, text: refusal.message }),
    }
}

fn run_recorded(root: &Path, commands: &[String], shell: &str, scope: &RecordScope) -> TestRun {
    let ran_at = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string();
    let mut results: Vec<CommandResult> = Vec::new();
    let mut green = true;
    let mut outputs: Vec<String> = Vec::new();
    let mut managed = start_run(root);
    let mut last_started = 0;
    for (index, command) in commands.iter().enumerate() {
        let started = Instant::now();
        let spawned = run_managed(&mut managed, shell_command(shell).arg("-c").arg(command).current_dir(root));
        if spawned.is_ok() {
            last_started = index;
        }
        let duration_ms = started.elapsed().as_millis() as u64;
        let (mut output, exit, spawn_err) = match &spawned {
            Ok(out) => (
                format!(
                    "{}{}",
                    String::from_utf8_lossy(&out.stdout),
                    String::from_utf8_lossy(&out.stderr)
                ),
                out.status.code().map(i64::from), // signal death -> null, like JS
                None,
            ),
            Err(e) => (String::new(), None, Some(e.clone())),
        };
        if let Some(msg) = spawn_err {
            output.push_str(&format!("\n[bee test] spawn error: {msg}"));
        }
        let exited_clean = spawned.is_ok() && exit == Some(0);
        let ran_nothing = exited_clean
            && matches!(scope, RecordScope::Affected { .. })
            && output_ran_zero_tests(&output);
        let passed = exited_clean && !ran_nothing;
        if !passed {
            green = false;
        }
        let failure_excerpt = if passed {
            None
        } else if ran_nothing {
            Some(ZERO_TESTS_EXCERPT.to_string())
        } else {
            let trimmed = js_trim(&output);
            Some(fsutil::failure_excerpt(&trimmed, exit))
        };
        // full-failure-evidence D1/D3 — see finish_support.rs's own
        // run_declared_tests for the shared rationale.
        let failure_log = if passed {
            fsutil::clear_failure_log(root, "test", index);
            None
        } else {
            fsutil::write_failure_log(root, "test", index, &output)
        };
        outputs.push(output);
        results.push(CommandResult {
            command: command.clone(),
            exit,
            duration_ms,
            failure_excerpt,
            failure_log,
        });
    }
    let mut failure_code = 1;
    if let Some(stop) = end_run(managed, last_started) {
        green = false;
        failure_code = stop.exit;
        for (index, (result, output)) in results.iter_mut().zip(&outputs).enumerate().skip(stop.from) {
            result.exit = Some(i64::from(stop.exit));
            result.failure_excerpt = stop.text.lines().next().map(str::to_string);
            result.failure_log = fsutil::write_failure_log(root, "test", index, &format!("{}\n{output}", stop.text));
        }
    }
    // The ONE normalized record: {ran_at, green, commands}.
    let mut record = Map::new();
    record.insert("ran_at".into(), Value::from(ran_at.clone()));
    record.insert("green".into(), Value::Bool(green));
    record.insert(
        "commands".into(),
        Value::Array(results.iter().map(command_result_value).collect()),
    );
    record.insert("head".into(), checkout_head(root).map_or(Value::Null, Value::from));
    record.extend(scope.fields().map(|(k, v)| (k.to_string(), v)));
    let write_error = write_json_atomic(
        &root.join(".bee").join("logs").join("test-results.json"),
        &Value::Object(record),
    )
    .err()
    .map(|e| e.to_string());
    TestRun {
        ran_at,
        green,
        commands: results,
        failure_code,
        write_error,
    }
}

fn checkout_head(root: &Path) -> Option<String> {
    let out = crate::verbs::worktree::run_git(root, &["rev-parse", "HEAD"]);
    if out.status != Some(0) {
        return None;
    }
    let head = js_trim(&out.stdout.unwrap_or_default());
    if head.is_empty() { None } else { Some(head) }
}

/// {command, exit, duration_ms, failure_excerpt, failure_log} — frozen key
/// order; `failure_log` (full-failure-evidence) is appended LAST so the
/// order grows rather than shifts.
fn command_result_value(c: &CommandResult) -> Value {
    let mut m = Map::new();
    m.insert("command".into(), Value::from(c.command.clone()));
    m.insert(
        "exit".into(),
        match c.exit {
            Some(code) => Value::from(code),
            None => Value::Null,
        },
    );
    m.insert("duration_ms".into(), Value::from(c.duration_ms));
    m.insert(
        "failure_excerpt".into(),
        match &c.failure_excerpt {
            Some(s) => Value::from(s.clone()),
            None => Value::Null,
        },
    );
    m.insert(
        "failure_log".into(),
        match &c.failure_log {
            Some(s) => Value::from(s.clone()),
            None => Value::Null,
        },
    );
    Value::Object(m)
}

// ── rendering (bee.mjs renderTestCommandLines ~7601, firstFailureLine) ─────

fn render_test_command_lines(run: &TestRun) -> Vec<String> {
    run.commands
        .iter()
        .map(|c| {
            // `${((c.duration_ms || 0) / 1000).toFixed(1)}s`
            let secs = format!("{:.1}s", c.duration_ms as f64 / 1000.0);
            match &c.failure_excerpt {
                None => format!("✓ {} ({})", c.command, secs),
                Some(_) => format!(
                    "✗ {} ({}, exit {})",
                    c.command,
                    secs,
                    // c.exit ?? 'spawn-failed'
                    c.exit
                        .map(|e| e.to_string())
                        .unwrap_or_else(|| "spawn-failed".to_string())
                ),
            }
        })
        .collect()
}

fn first_failure_line(run: &TestRun) -> Option<String> {
    let failing = run
        .commands
        .iter()
        .find(|c| c.failure_excerpt.as_deref().is_some_and(|s| !s.is_empty()))?;
    failing
        .failure_excerpt
        .as_deref()?
        .split('\n')
        .map(js_trim)
        .find(|l| !l.is_empty())
}

// ── JS string primitives ───────────────────────────────────────────────────

/// ECMA WhiteSpace ∪ LineTerminator — String.prototype.trim's char set
/// (includes U+FEFF and NBSP, which Rust's str::trim does not).
fn is_js_whitespace(c: char) -> bool {
    matches!(
        c,
        '\u{0009}' | '\u{000A}' | '\u{000B}' | '\u{000C}' | '\u{000D}' | '\u{0020}'
            | '\u{00A0}' | '\u{1680}' | '\u{2000}'..='\u{200A}' | '\u{2028}' | '\u{2029}'
            | '\u{202F}' | '\u{205F}' | '\u{3000}' | '\u{FEFF}'
    )
}

fn js_trim(s: &str) -> String {
    s.trim_matches(is_js_whitespace).to_string()
}
