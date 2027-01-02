// onboard::hooks_wiring — the two rendered hook projections and their merges.
//
// Provenance: onboard_bee.mjs vendoredBeeBinary (l. 2242), repoHookCommand
// (l. 2249), renderRepoHookEntries (l. 2258), isBeeHookEntry (l. 2281),
// mergeRepoSettings (l. 2296), repoOwnsHookCatalog (l. 2344),
// runtimeCoversCodex (l. 2360), codexHookCommand (l. 2364),
// codexWindowsBootstrap (l. 2400), renderCodexHookEntries (l. 2420),
// isBeeCodexHookEntry (l. 2493), mergeCodexHooks (l. 2504),
// codexHookWriteBlocker (l. 2540), codexUserConfigPath (l. 2574),
// codexStatuslineMissing (l. 2578) and statuslineOptIn (l. 1883).
//
// The binary/node feature detection in repoHookCommand + isBeeHookEntry is
// the rust-port R2 behaviour and is ported verbatim: a host WITHOUT a
// vendored `.bee/bin/bee[.exe]` keeps byte-identical node wiring, and a
// re-render replaces EITHER spelling instead of stacking duplicates.

use super::templates::{
    CODEX_BINARY_MISSING_DIAGNOSTIC, CODEX_STATUS_LINE_BLOCK, CODEX_TRANSPORT_DIAGNOSTIC,
};
use super::util::{
    exists, home_dir, lstat_if_exists, read_json_if_exists, read_text_if_exists, split_lines,
};
use crate::hooks::combined::{MODEL_GUARD_MATCHER, STATE_SYNC_MATCHER, WORKER_GUARD_MATCHER, WRITE_GUARD_MATCHER};
use crate::hooks::{HELD_MARKER_VAR, MARKER_VAR};
use crate::jsjson;
use serde_json::{json, Map, Value};
use std::path::Path;

// ── Claude repo projection (.claude/settings.json) ─────────────────────────

/// The main-checkout arm, appended to every projection that resolves the
/// binary from a directory the host hands it.
///
/// A linked git worktree materialises TRACKED files only, and the vendored
/// binary is deliberately untracked (decision 1f4262ca) — so a worktree starts
/// with every hook wired to a path that does not exist, and each one fails
/// open. Nothing bee-side can warn about it either: the thing that would do
/// the warning is the binary that is missing. `--git-common-dir` is the one
/// question git answers usefully from both sides — it names the MAIN
/// repository's `.git`, whose parent is the checkout holding the binary.
/// (`--show-toplevel` does not: from a linked worktree it returns the worktree
/// itself. Measured, git 2.51.2.)
///
/// It runs ONLY after the direct candidates have missed, so an ordinary
/// checkout never pays for the git process.
pub(crate) fn main_checkout_arm(hook_name: &str, dir_expr: &str, args: &str) -> String {
    format!(
        "g=\"$(git -C {dir_expr} rev-parse --path-format=absolute --git-common-dir 2>/dev/null)\"; \
[ -n \"$g\" ] && for b in \"$g/../.bee/bin/bee\" \"$g/../.bee/bin/bee.exe\"; \
do [ -x \"$b\" ] && exec \"$b\" hook {hook_name}{args}; done"
    )
}

/// repoHookCommand (l. 2249).
///
/// ONE shape, whether or not the host already carries a binary. The old
/// vendored-binary fast path rendered a bare `"$CLAUDE_PROJECT_DIR"/.bee/bin/
/// bee hook X`, which in a linked worktree is not a missing candidate the
/// runner can fall past — it is a command that does not exist, so no fallback
/// could ever run behind it. Probing costs two `[ -x ]` tests against a
/// process spawn; the fast path was never worth what it cost here.
pub(crate) fn repo_hook_command(file_name: &str, _repo_root: Option<&Path>) -> String {
    let hook_name =
        file_name.strip_prefix("bee-").unwrap_or(file_name).strip_suffix(".mjs").unwrap_or(file_name);
    if let Some(old_names) = old_names_of(hook_name) {
        return joined_hook_command(hook_name, old_names);
    }
    let arm = main_checkout_arm(hook_name, "\"$CLAUDE_PROJECT_DIR\"", "");
    format!(
        "for b in \"$CLAUDE_PROJECT_DIR/.bee/bin/bee\" \"$CLAUDE_PROJECT_DIR/.bee/bin/bee.exe\"; \
do [ -x \"$b\" ] && exec \"$b\" hook {hook_name}; done; {arm}; \
echo \"{CODEX_BINARY_MISSING_DIAGNOSTIC}\" >&2; exit 0"
    )
}

fn old_names_of(hook_name: &str) -> Option<&'static str> {
    match hook_name {
        "pre-tool" => Some("write-guard model-guard worker-guard activity"),
        "post-tool" => Some("tools-logger activity"),
        _ => None,
    }
}

fn state_sync_of_an_old_program(hook_name: &str) -> String {
    if hook_name != "post-tool" {
        return String::new();
    }
    let tools: Vec<String> = STATE_SYNC_MATCHER.split('|').map(|tool| format!("*'\"{tool}\"'*")).collect();
    format!("case \"$p\" in {}) printf '%s' \"$p\" | \"$1\" hook state-sync;; esac; ", tools.join("|"))
}

fn joined_hook_command(hook_name: &str, old_names: &str) -> String {
    let state_sync = state_sync_of_an_old_program(hook_name);
    format!(
        "run() {{ if [ -n \"${{{MARKER_VAR}-}}\" ]; then {HELD_MARKER_VAR}=\"${MARKER_VAR}\" {MARKER_VAR}= \"$1\" hook {hook_name}; \
else \"$1\" hook {hook_name}; fi; c=$?; [ \"$c\" -eq 1 ] || exit \"$c\"; p=\"$(cat)\"; r=0; {state_sync}\
for n in {old_names}; do printf '%s' \"$p\" | \"$1\" hook \"$n\"; [ \"$?\" -eq 2 ] && r=2; done; exit \"$r\"; }}; \
for b in \"$CLAUDE_PROJECT_DIR/.bee/bin/bee\" \"$CLAUDE_PROJECT_DIR/.bee/bin/bee.exe\"; do [ -x \"$b\" ] && run \"$b\"; done; \
g=\"$(git -C \"$CLAUDE_PROJECT_DIR\" rev-parse --path-format=absolute --git-common-dir 2>/dev/null)\"; \
[ -n \"$g\" ] && for b in \"$g/../.bee/bin/bee\" \"$g/../.bee/bin/bee.exe\"; do [ -x \"$b\" ] && run \"$b\"; done; \
echo \"{CODEX_BINARY_MISSING_DIAGNOSTIC}\" >&2; exit 0"
    )
}

fn repo_entry(file_name: &str, repo_root: Option<&Path>) -> Value {
    json!({"type": "command", "command": repo_hook_command(file_name, repo_root)})
}

/// renderRepoHookEntries (l. 2258) — event order is the literal's, which
/// drives the merged object's key order for a fresh settings.json.
pub fn render_repo_hook_entries(repo_root: &Path) -> Vec<(&'static str, Value)> {
    let installed = crate::hooks::installed_hook_names(repo_root);
    let joined = ["pre-tool", "post-tool"].iter().all(|name| installed.iter().any(|n| n == name));
    repo_hook_entries(repo_root, joined)
}

fn repo_hook_entries(repo_root: &Path, joined: bool) -> Vec<(&'static str, Value)> {
    let r = Some(repo_root);
    let (pre_tool, post_tool) = if joined {
        (
            json!([{ "hooks": [repo_entry("bee-pre-tool.mjs", r)] }]),
            json!([{ "hooks": [repo_entry("bee-post-tool.mjs", r)] }]),
        )
    } else {
        (
            json!([
                { "matcher": WRITE_GUARD_MATCHER, "hooks": [repo_entry("bee-write-guard.mjs", r)] },
                { "matcher": MODEL_GUARD_MATCHER, "hooks": [repo_entry("bee-model-guard.mjs", r)] },
                { "matcher": WORKER_GUARD_MATCHER, "hooks": [repo_entry("bee-worker-guard.mjs", r)] },
                { "hooks": [repo_entry("bee-activity.mjs", r)] }
            ]),
            json!([
                { "matcher": STATE_SYNC_MATCHER, "hooks": [repo_entry("bee-state-sync.mjs", r)] },
                { "hooks": [repo_entry("bee-tools-logger.mjs", r)] },
                { "hooks": [repo_entry("bee-activity.mjs", r)] }
            ]),
        )
    };
    vec![
        (
            "SessionStart",
            json!([{ "matcher": "startup|resume|clear|compact", "hooks": [repo_entry("bee-session-init.mjs", r)] }]),
        ),
        (
            "UserPromptSubmit",
            json!([
                { "hooks": [repo_entry("bee-prompt-context.mjs", r)] },
                { "hooks": [repo_entry("bee-activity.mjs", r)] }
            ]),
        ),
        ("PreToolUse", pre_tool),
        ("PostToolUse", post_tool),
        // agent-activity-hook D1: PostToolUseFailure / PermissionRequest /
        // Notification carry the activity probe and nothing else. Mirrors the
        // catalog rows in devtools::hook_manifests — same events, same verb.
        ("PostToolUseFailure", json!([{ "hooks": [repo_entry("bee-activity.mjs", r)] }])),
        ("PermissionRequest", json!([{ "hooks": [repo_entry("bee-activity.mjs", r)] }])),
        (
            "SubagentStop",
            json!([{ "hooks": [repo_entry("bee-state-sync.mjs", r), repo_entry("bee-chain-nudge.mjs", r)] }]),
        ),
        ("PreCompact", json!([{ "hooks": [repo_entry("bee-session-close.mjs", r)] }])),
        (
            "Stop",
            json!([
                { "hooks": [repo_entry("bee-state-sync.mjs", r), repo_entry("bee-session-close.mjs", r)] },
                { "hooks": [repo_entry("bee-activity.mjs", r)] }
            ]),
        ),
        ("Notification", json!([{ "hooks": [repo_entry("bee-activity.mjs", r)] }])),
        // SessionEnd: Claude-only (see render_codex_hook_entries — the Codex
        // runtime has no equivalent event to wire this against).
        (
            "SessionEnd",
            json!([
                { "hooks": [repo_entry("bee-session-close.mjs", r)] },
                { "hooks": [repo_entry("bee-activity.mjs", r)] }
            ]),
        ),
    ]
}

fn entry_hook_commands(entry: &Value) -> Vec<String> {
    // `entry?.hooks || []` then `String(hook?.command || "")`.
    entry
        .get("hooks")
        .and_then(Value::as_array)
        .map(|hooks| {
            hooks
                .iter()
                .map(|h| match h.get("command") {
                    Some(Value::String(s)) => s.clone(),
                    Some(v) if !v.is_null() && v != &Value::Bool(false) => jsjson::stringify(v),
                    _ => String::new(),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// isBeeHookEntry (l. 2281): recognizes BOTH wirings (node script and Rust
/// binary) so a re-render replaces either shape instead of stacking.
fn is_bee_hook_entry(entry: &Value) -> bool {
    for command in entry_hook_commands(entry) {
        if command.contains(".bee/bin/hooks/bee-") {
            return true;
        }
        if command.contains(".bee/bin/bee") && command.contains(" hook ") {
            return true;
        }
    }
    false
}

#[derive(Debug)]
pub struct Merged {
    pub text: String,
    pub changed: bool,
}

/// Planning wants a yes/no "does this file need a merge item queued" without
/// deciding the refusal itself — that decision belongs to apply's preflight,
/// which can name the file in a typed refusal. A file that will refuse at
/// apply time still needs its item queued so apply gets the chance to say so.
pub fn merge_needs_apply(result: &Result<Merged, String>) -> bool {
    match result {
        Ok(m) => m.changed,
        Err(_) => true,
    }
}

/// The shared merge body of mergeRepoSettings / mergeCodexHooks: non-bee
/// entries preserved verbatim, stale bee entries replaced, a second apply a
/// no-op. `{...existing, hooks: merged}` keeps `existing`'s key order and
/// overwrites `hooks` in place (appending it only when absent) — IndexMap
/// insert has exactly those semantics.
///
/// A file that EXISTS but is malformed — invalid JSON, a non-object
/// top-level, a non-object `hooks` key, or a non-array `hooks.<Event>`
/// value — refuses instead of being treated as absent: `read_json_if_exists`
/// collapses all of those into `None`, and this function used to inherit
/// that and silently rewrite the file as bare `{"hooks": …}`, destroying
/// whatever else the host had in it. `Err` here means zero writes to `file`.
fn merge_hooks_file(
    file: &Path,
    rendered: Vec<(&'static str, Value)>,
    is_bee: fn(&Value) -> bool,
) -> Result<Merged, String> {
    let label = file.display();
    let text = read_text_if_exists(file);
    let existing = if text.trim().is_empty() {
        Map::new()
    } else {
        let parsed: Value = serde_json::from_str(&text).map_err(|e| {
            format!(
                "hooks merge refused: \"{label}\" exists but is not valid JSON ({e}). \
FIX: repair or remove the file, then retry."
            )
        })?;
        match parsed {
            Value::Object(m) => m,
            _ => {
                return Err(format!(
                    "hooks merge refused: \"{label}\" does not contain a JSON object at the top \
level. FIX: repair or remove the file, then retry."
                ));
            }
        }
    };
    let hooks = match existing.get("hooks") {
        Some(Value::Object(m)) => m.clone(),
        Some(_) => {
            return Err(format!(
                "hooks merge refused: \"{label}\" has a non-object \"hooks\" key. \
FIX: repair or remove the file, then retry."
            ));
        }
        None => Map::new(),
    };
    let mut merged = hooks;
    let mut changed = false;
    for (event_name, entries) in rendered {
        let current: Vec<Value> = match merged.get(event_name) {
            Some(Value::Array(a)) => a.clone(),
            Some(_) => {
                return Err(format!(
                    "hooks merge refused: \"{label}\" has a non-array \"hooks.{event_name}\" \
value. FIX: repair or remove the file, then retry."
                ));
            }
            None => Vec::new(),
        };
        let mut next: Vec<Value> = current.iter().filter(|e| !is_bee(e)).cloned().collect();
        next.extend(entries.as_array().unwrap().iter().cloned());
        if jsjson::stringify(&Value::Array(current)) != jsjson::stringify(&Value::Array(next.clone()))
        {
            changed = true;
        }
        merged.insert(event_name.to_string(), Value::Array(next));
    }
    let mut out = existing;
    out.insert("hooks".into(), Value::Object(merged));
    Ok(Merged { text: format!("{}\n", jsjson::stringify_pretty(&Value::Object(out))), changed })
}

/// mergeRepoSettings (l. 2296). `<repo>/.claude/settings.json -> <repo>` for
/// the vendored-binary probe. `Err` names the file and the problem — see
/// `merge_hooks_file` — and callers must not write on that path.
pub fn merge_repo_settings(settings_path: &Path) -> Result<Merged, String> {
    let repo_root = repo_root_of_settings(settings_path);
    merge_hooks_file(settings_path, render_repo_hook_entries(&repo_root), is_bee_hook_entry)
}

pub fn merge_repo_settings_for_this_program(settings_path: &Path) -> Result<Merged, String> {
    let repo_root = repo_root_of_settings(settings_path);
    merge_hooks_file(settings_path, repo_hook_entries(&repo_root, true), is_bee_hook_entry)
}

fn repo_root_of_settings(settings_path: &Path) -> std::path::PathBuf {
    settings_path
        .parent()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .unwrap_or_else(|| Path::new(".").to_path_buf())
}

// ── Codex repo projection (.codex/hooks.json) ──────────────────────────────

/// repoOwnsHookCatalog (l. 2344): a repo that ships the hook catalog IS bee,
/// and that catalog — not this projection — owns its `.codex/hooks.json`.
/// Writing this HOST projection into bee's own repo silently clobbers the
/// catalog rendering; that is how a release once broke, and this self-skip is
/// what prevents it.
///
/// CUTOVER: the catalog moved into the binary
/// (devtools/hook_manifests.rs), so the marker is now the plugin projection it
/// generates — `packages/bee/hooks/claude-hooks.json`, a file only bee ships.
/// The two `catalog.mjs` locations stay as OR arms so a checkout still on an
/// older bee (pre-cutover, or pre packages-restructure) is correctly
/// self-identified: backward-compatible detection, never forceable.
pub fn repo_owns_hook_catalog(repo_root: &Path) -> bool {
    exists(&repo_root.join("packages").join("bee").join("hooks").join("claude-hooks.json"))
        || exists(&repo_root.join("packages").join("bee").join("hooks").join("catalog.mjs"))
        || exists(&repo_root.join("hooks").join("catalog.mjs"))
}

/// runtimeCoversCodex (l. 2360): reads the PASSED --runtime only.
pub fn runtime_covers_codex(runtime: &str) -> bool {
    runtime == "codex" || runtime == "both"
}

/// `bee-write-guard.mjs` -> `write-guard`. Both arms derive from the hook
/// NAME now that neither names a wrapper file.
fn codex_hook_name(file_name: &str) -> &str {
    file_name.strip_prefix("bee-").unwrap_or(file_name).strip_suffix(".mjs").unwrap_or(file_name)
}

/// codexHookCommand (l. 2364).
///
/// rust-port R6 (cutover): the HOST Codex projection was the FOURTH wiring
/// surface and the last one still naming node. It launches the vendored
/// binary — the only runtime — with a VISIBLE fail-open arm when the host has
/// not built one, matching the no-git-root arm's discipline (spec R2:
/// fail-open must be visible, never silent). Detection is at HOOK TIME, in the
/// host's own shell, because `$r` does not exist until the command runs.
pub(crate) fn codex_hook_command(file_name: &str) -> String {
    let name = codex_hook_name(file_name);
    [
        "r=\"$(git rev-parse --show-toplevel 2>/dev/null)\"".to_string(),
        format!("[ -n \"$r\" ] || {{ echo \"{CODEX_TRANSPORT_DIAGNOSTIC}\" >&2; exit 0; }}"),
        format!(
            "for b in \"$r\"/.bee/bin/bee \"$r\"/.bee/bin/bee.exe; do [ -x \"$b\" ] && exec \"$b\" hook {name} --source=repo; done"
        ),
        // `$r` is --show-toplevel, which in a linked worktree is the WORKTREE,
        // not the checkout carrying the binary. Reach the main one.
        main_checkout_arm(name, "\"$r\"", " --source=repo"),
        format!("echo \"{CODEX_BINARY_MISSING_DIAGNOSTIC}\" >&2; exit 0"),
    ]
    .join("\n")
}

/// codexWindowsBootstrap (l. 2400): one string that cmd.exe and
/// powershell.exe must parse IDENTICALLY, because nothing tells us which of
/// them Codex hands it to. That is the whole constraint, and it bans `$`
/// (PowerShell variables), `%` (cmd variables) and backtick (PowerShell
/// escape) — which also bans both shells' command substitution.
///
/// NODE IS GONE FROM THIS ARM. It used to be `node -e SCRIPT <name>`, kept on
/// the reasoning that "no command substitution" meant the string could not ask
/// git for the repo root, and without the root it could not name the binary —
/// so it needed an interpreter that could do the lookup itself. That reasoning
/// had a hole: it assumed the string must COMPUTE the root. It does not. A git
/// alias prefixed with `!` is run **from the top level of the repository**, so
/// git resolves the root for us and the body can name the binary by a path
/// relative to it. No substitution, no interpreter, no Node — bee ships one
/// binary and now its Windows hook transport needs nothing else installed that
/// git itself did not already require.
///
/// The body runs in the shell git uses for `!` aliases (Git for Windows'
/// bundled `sh`, never the WSL launcher a bare `bash` would reach), so it is
/// the same POSIX shape as the arm above with two deliberate differences:
///
///   * **No `$`.** The two candidate binary paths are unrolled into two
///     statements instead of a `for b in …; do [ -x "$b" ] …` loop, and the
///     no-root check reads `git rev-parse`'s EXIT STATUS rather than capturing
///     its output.
///   * **Single quotes only.** The alias value is wrapped in the one pair of
///     double quotes the outer shell consumes, so the body may not contain
///     another `"`. Both diagnostics are single-quoted; `windows_transport_
///     stays_parseable_by_both_shells` pins that neither ever grows a `'`.
///
/// VISIBLE FAIL-OPEN ON THIS TRANSPORT TOO. Both bail arms print the SAME
/// constants the POSIX arm uses — the wordings cannot drift apart — and exit
/// 0. They once were a bare `process.exit(0)`, which meant a Codex session on
/// Windows that could not resolve its repo or binary lost every guard, the
/// write guard included, without printing one character.
///
/// Measured on Windows 11 / git 2.51.2 across the full matrix — {cmd.exe,
/// powershell.exe} x {repo root, repo subdirectory, repo with no vendored
/// binary, not a repo at all} — all eight launch the binary or print the right
/// diagnostic and exit 0, byte-identically per shell.
pub(crate) fn codex_hook_command_windows(file_name: &str) -> String {
    let name = codex_hook_name(file_name);
    let body = [
        // `|| { … }` on the exit status: capturing the output would need `$`.
        format!(
            "git rev-parse --show-toplevel >/dev/null 2>&1 || {{ echo '{CODEX_TRANSPORT_DIAGNOSTIC}' >&2; exit 0; }}"
        ),
        // Unrolled rather than looped, for the same no-`$` reason. Relative to
        // the repo top level, which is where git runs a `!` alias.
        format!("[ -x .bee/bin/bee ] && exec .bee/bin/bee hook {name} --source=repo"),
        format!("[ -x .bee/bin/bee.exe ] && exec .bee/bin/bee.exe hook {name} --source=repo"),
        format!("echo '{CODEX_BINARY_MISSING_DIAGNOSTIC}' >&2; exit 0"),
    ]
    .join("; ");
    format!("git -c alias.beehook=\"!{body}\" beehook")
}

/// renderCodexHookEntries (l. 2420). Derived from the single source of truth in
/// crate::devtools so host onboarding and repo projections never drift.
pub fn render_codex_hook_entries() -> Vec<(&'static str, Value)> {
    let Some(text) = crate::devtools::render_projection_text_for("codex") else {
        return Vec::new();
    };
    let Ok(Value::Object(top)) = serde_json::from_str::<Value>(&text) else {
        return Vec::new();
    };
    let Some(Value::Object(mut hooks)) = top.get("hooks").cloned() else {
        return Vec::new();
    };
    const ORDER: &[&str] = &[
        "SessionStart",
        "UserPromptSubmit",
        "PreToolUse",
        "PostToolUse",
        "SubagentStart",
        "SubagentStop",
        "PreCompact",
        "Stop",
    ];
    let mut out = Vec::new();
    for &event in ORDER {
        if let Some(val) = hooks.remove(event) {
            out.push((event, val));
        }
    }
    out
}

/// `/hooks\/bee-[a-z-]+\.mjs/` — a bee entry in ANY historical Codex
/// transport shape (isBeeCodexHookEntry, l. 2493).
fn matches_codex_bee_command(command: &str) -> bool {
    let bytes = command.as_bytes();
    let needle = b"hooks/bee-";
    let mut i = 0usize;
    while i + needle.len() <= bytes.len() {
        if &bytes[i..i + needle.len()] == needle {
            let mut j = i + needle.len();
            let start = j;
            while j < bytes.len() && (bytes[j].is_ascii_lowercase() || bytes[j] == b'-') {
                j += 1;
            }
            if j > start && command[j..].starts_with(".mjs") {
                return true;
            }
        }
        i += 1;
    }
    false
}

/// rust-port R6: also recognizes the BINARY spelling (`.bee/bin/bee … hook
/// <name>`), which carries no wrapper filename at all — without this arm a
/// re-render stacks a second copy beside the first and every event
/// double-fires.
fn is_bee_codex_hook_entry(entry: &Value) -> bool {
    entry_hook_commands(entry)
        .iter()
        .any(|c| matches_codex_bee_command(c) || (c.contains(".bee/bin/bee") && c.contains(" hook ")))
}

/// mergeCodexHooks (l. 2504). `Err` names the file and the problem — see
/// `merge_hooks_file` — and callers must not write on that path.
pub fn merge_codex_hooks(hooks_path: &Path) -> Result<Merged, String> {
    merge_hooks_file(hooks_path, render_codex_hook_entries(), is_bee_codex_hook_entry)
}

/// The `.codex/hooks.json` pseudo-entry hashed into managed.repo_hooks /
/// managed.codex_hooks: `sha256(JSON.stringify(renderCodexHookEntries()))`.
pub fn codex_hook_entries_json() -> String {
    let mut m = Map::new();
    for (k, v) in render_codex_hook_entries() {
        m.insert(k.to_string(), v);
    }
    jsjson::stringify(&Value::Object(m))
}

/// codexHookWriteBlocker (l. 2540): a typed preflight for the codex-hybrid
/// write path. Never forceable — there is no downgrade to force through a
/// filesystem collision.
pub fn codex_hook_write_blocker(repo_root: &Path) -> Option<(String, String)> {
    let checks = [
        (repo_root.join(".bee").join("bin").join("hooks"), ".bee/bin/hooks"),
        (repo_root.join(".codex"), ".codex"),
    ];
    for (target, label) in checks {
        if let Some(stat) = lstat_if_exists(&target)
            && !stat.is_dir {
                return Some((
                    "blocked".to_string(),
                    format!(
                        "codex hook apply refused: \"{label}\" exists and is not a directory. FIX: remove or rename it, then retry the hybrid apply, or pass --distribution repo-copy for a plain repo-local install instead."
                    ),
                ));
            }
    }
    None
}

// ── Codex user-config status line ──────────────────────────────────────────

pub fn codex_user_config_path() -> std::path::PathBuf {
    home_dir().join(".codex").join("config.toml")
}

/// `/^[ \t]*status_line[ \t]*=/m`
fn has_status_line_key(text: &str) -> bool {
    split_lines(text).into_iter().any(|line| {
        let rest = line.trim_start_matches([' ', '\t']);
        rest.strip_prefix("status_line")
            .map(|t| t.trim_start_matches([' ', '\t']).starts_with('='))
            .unwrap_or(false)
    })
}

/// codexStatuslineMissing (l. 2578): Codex absent (no user config file) ⇒
/// stay out entirely.
pub fn codex_statusline_missing() -> bool {
    let config_path = codex_user_config_path();
    if !exists(&config_path) {
        return false;
    }
    !has_status_line_key(&read_text_if_exists(&config_path))
}

/// The `[tui]`-aware insertion of ensure_codex_statusline (l. 3820).
pub fn codex_statusline_next_text(text: &str) -> String {
    // `/^\[tui\][ \t]*\r?$/m`, first match only. The matched text INCLUDES a
    // CRLF's `\r` (the regex consumes it), so the replacement must keep it
    // attached to the header line, not to the tail.
    let bytes = text.as_bytes();
    let mut line_start = 0usize;
    loop {
        let line_end = bytes[line_start..]
            .iter()
            .position(|b| *b == b'\n')
            .map(|i| line_start + i)
            .unwrap_or(bytes.len());
        let line = &text[line_start..line_end];
        let is_tui = line.strip_prefix("[tui]").is_some_and(|t| {
            let t = t.strip_suffix('\r').unwrap_or(t);
            t.chars().all(|c| c == ' ' || c == '\t')
        });
        if is_tui {
            return format!(
                "{}{line}\n{}{}",
                &text[..line_start],
                CODEX_STATUS_LINE_BLOCK.trim_end(),
                &text[line_end..]
            );
        }
        if line_end >= bytes.len() {
            break;
        }
        line_start = line_end + 1;
    }
    let sep = if text.is_empty() || text.ends_with('\n') { "" } else { "\n" };
    format!("{text}{sep}\n[tui]\n{CODEX_STATUS_LINE_BLOCK}")
}

pub const WORKTREE_TOOL_ALLOW: [&str; 2] = ["EnterWorktree", "ExitWorktree"];

pub struct ClaudeSettingsBaseline {
    pub allow: &'static [&'static str],
    pub deny: &'static [&'static str],
    pub default_mode: &'static str,
    pub switches: &'static [(&'static str, bool)],
}

pub const CLAUDE_SETTINGS_BASELINE: ClaudeSettingsBaseline = ClaudeSettingsBaseline {
    allow: &WORKTREE_TOOL_ALLOW,
    deny: &[
        "EnterPlanMode",
        "ExitPlanMode",
        "DesignSync",
        "NotebookEdit",
        "SendMessage",
        "PushNotification",
        "RemoteTrigger",
        "ReportFindings",
        "ScheduleWakeup",
        "AskUserQuestion",
        "CronCreate",
        "CronDelete",
        "CronList",
        "Read(**/.env)",
        "Read(**/.env.local)",
        "Read(**/.env.*.local)",
        "Read(**/.env.development)",
        "Read(**/.env.production)",
        "Read(**/.env.staging)",
        "Read(**/.env.test)",
        "Read(**/*.pem)",
        "Read(**/*.p12)",
        "Read(**/*.key)",
        "Read(**/id_rsa*)",
    ],
    default_mode: "bypassPermissions",
    switches: &[
        ("disableBundledSkills", true),
        ("disableWorkflows", true),
        ("disableRemoteControl", true),
        ("disableClaudeAiConnectors", true),
        ("disableArtifact", true),
        ("syncClaudeAiSkills", false),
    ],
};

pub fn claude_settings_missing(repo_root: &Path, full: bool) -> bool {
    let settings_path = repo_root.join(".claude").join("settings.json");
    merge_claude_settings(&settings_path, full).changed
}

pub fn merge_claude_settings(settings_path: &Path, full: bool) -> Merged {
    let text = read_text_if_exists(settings_path);
    let baseline = &CLAUDE_SETTINGS_BASELINE;
    if text.trim().is_empty() {
        let mut permissions = Map::new();
        if full {
            permissions.insert("defaultMode".into(), json!(baseline.default_mode));
        }
        permissions.insert(
            "allow".into(),
            Value::Array(baseline.allow.iter().map(|n| json!(n)).collect()),
        );
        if full {
            permissions.insert(
                "deny".into(),
                Value::Array(baseline.deny.iter().map(|n| json!(n)).collect()),
            );
        }
        let mut out = Map::new();
        out.insert("permissions".into(), Value::Object(permissions));
        if full {
            for (name, value) in baseline.switches {
                out.insert((*name).into(), json!(value));
            }
        }
        return Merged {
            text: format!("{}\n", jsjson::stringify_pretty(&Value::Object(out))),
            changed: true,
        };
    }
    let parsed: Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(_) => return Merged { text, changed: false },
    };
    let mut existing = match parsed {
        Value::Object(m) => m,
        _ => return Merged { text, changed: false },
    };
    let mut permissions = match existing.get("permissions") {
        None => Map::new(),
        Some(Value::Object(p)) => p.clone(),
        Some(_) => return Merged { text, changed: false },
    };
    let mut allow: Vec<Value> = match permissions.get("allow") {
        None => Vec::new(),
        Some(Value::Array(a)) => a.clone(),
        Some(_) => return Merged { text, changed: false },
    };
    let mut deny: Vec<Value> = if full {
        match permissions.get("deny") {
            None => Vec::new(),
            Some(Value::Array(a)) => a.clone(),
            Some(_) => return Merged { text, changed: false },
        }
    } else {
        Vec::new()
    };
    let mut changed = false;
    for name in baseline.allow {
        if !allow.iter().any(|v| v.as_str() == Some(*name)) {
            allow.push(json!(name));
            changed = true;
        }
    }
    if full {
        for name in baseline.deny {
            if !deny.iter().any(|v| v.as_str() == Some(*name)) {
                deny.push(json!(name));
                changed = true;
            }
        }
    }
    let write_default_mode = full && !permissions.contains_key("defaultMode");
    let missing_switches: Vec<&(&'static str, bool)> = if full {
        baseline.switches.iter().filter(|(name, _)| !existing.contains_key(*name)).collect()
    } else {
        Vec::new()
    };
    if !changed && !write_default_mode && missing_switches.is_empty() {
        return Merged { text, changed: false };
    }
    permissions.insert("allow".into(), Value::Array(allow));
    if full {
        if write_default_mode {
            permissions.insert("defaultMode".into(), json!(baseline.default_mode));
        }
        permissions.insert("deny".into(), Value::Array(deny));
    }
    existing.insert("permissions".into(), Value::Object(permissions));
    for (name, value) in missing_switches {
        existing.insert((*name).into(), json!(value));
    }
    Merged {
        text: format!("{}\n", jsjson::stringify_pretty(&Value::Object(existing))),
        changed: true,
    }
}

pub struct ClaudeSettingsKept {
    pub kept_keys: Vec<String>,
    pub allowed_then_denied: Vec<String>,
}

pub fn claude_settings_kept(settings_path: &Path) -> ClaudeSettingsKept {
    let parsed = read_json_if_exists(settings_path);
    let Some(obj) = parsed.as_ref().and_then(Value::as_object) else {
        return ClaudeSettingsKept { kept_keys: Vec::new(), allowed_then_denied: Vec::new() };
    };
    let mut kept_keys: Vec<String> = Vec::new();
    for (name, value) in CLAUDE_SETTINGS_BASELINE.switches {
        if let Some(current) = obj.get(*name)
            && current != &json!(value) {
                kept_keys.push(format!("{name}={}", jsjson::stringify(current)));
            }
    }
    let permissions = obj.get("permissions").and_then(Value::as_object);
    if let Some(mode) = permissions.and_then(|p| p.get("defaultMode"))
        && mode.as_str() != Some(CLAUDE_SETTINGS_BASELINE.default_mode) {
            kept_keys.push(format!("permissions.defaultMode={}", jsjson::stringify(mode)));
        }
    let empty: Vec<Value> = Vec::new();
    let allow = permissions
        .and_then(|p| p.get("allow"))
        .and_then(Value::as_array)
        .unwrap_or(&empty);
    let allowed_then_denied = CLAUDE_SETTINGS_BASELINE
        .deny
        .iter()
        .filter(|name| !name.starts_with("Read(") && allow.iter().any(|v| v.as_str() == Some(**name)))
        .map(|name| (*name).to_string())
        .collect();
    ClaudeSettingsKept { kept_keys, allowed_then_denied }
}

// ── statusline opt-in ──────────────────────────────────────────────────────

/// The canonical statusLine command onboarding writes to .claude/settings.json.
/// Guarded with `[ -f … ] &&` so a teammate's fresh clone or a linked worktree
/// without the vendored script gets silence rather than a shell error on every prompt.
pub const STATUSLINE_COMMAND: &str =
    "[ -f \"${CLAUDE_PROJECT_DIR:-.}/.claude/statusline-command.sh\" ] && bash \"${CLAUDE_PROJECT_DIR:-.}/.claude/statusline-command.sh\"";

/// True ONLY when `<repo>/.claude/settings.json` is missing, empty/whitespace,
/// or parses as a JSON object carrying no `statusLine` key.
/// Returns false when the file exists but does not parse, or parses to something
/// that is not an object at the top level, or when `statusLine` is already present
/// in any shape (user preference).
pub fn statusline_settings_absent(repo_root: &Path) -> bool {
    let settings_path = repo_root.join(".claude").join("settings.json");
    if !exists(&settings_path) {
        return true;
    }
    let text = read_text_if_exists(&settings_path);
    if text.trim().is_empty() {
        return true;
    }
    let parsed: Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(_) => return false,
    };
    match parsed {
        Value::Object(m) => !m.contains_key("statusLine"),
        _ => false,
    }
}

/// Add-only statusLine settings writer: adds the canonical entry if `statusLine`
/// is absent. Preserves every foreign top-level key and their order.
/// If `statusLine` is already present, returns the file unchanged with changed=false.
/// On a file that does not parse or is not an object, returns unchanged with changed=false.
/// On a missing/empty file, produces a fresh object holding just `statusLine`.
pub fn merge_statusline_settings(settings_path: &Path) -> Merged {
    let text = read_text_if_exists(settings_path);
    if text.trim().is_empty() {
        let mut out = Map::new();
        out.insert(
            "statusLine".into(),
            json!({
                "type": "command",
                "command": STATUSLINE_COMMAND,
            }),
        );
        return Merged {
            text: format!("{}\n", jsjson::stringify_pretty(&Value::Object(out))),
            changed: true,
        };
    }
    let parsed: Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(_) => return Merged { text, changed: false },
    };
    let existing = match parsed {
        Value::Object(m) => m,
        _ => return Merged { text, changed: false },
    };
    if existing.contains_key("statusLine") {
        return Merged { text, changed: false };
    }
    let mut out = existing;
    out.insert(
        "statusLine".into(),
        json!({
            "type": "command",
            "command": STATUSLINE_COMMAND,
        }),
    );
    Merged {
        text: format!("{}\n", jsjson::stringify_pretty(&Value::Object(out))),
        changed: true,
    }
}

/// statuslineOptIn (l. 1883): a repo opts in by ALREADY pointing its
/// .claude/settings.json statusLine at the project-level script.
pub fn statusline_opt_in(repo_root: &Path) -> bool {
    let settings = read_json_if_exists(&repo_root.join(".claude").join("settings.json"));
    let command = settings
        .as_ref()
        .and_then(|s| s.get("statusLine"))
        .filter(|v| v.is_object())
        .and_then(|v| v.get("command"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let Some(command) = command else { return false };
    if !command.contains(".claude/statusline-command.sh") {
        return false;
    }
    project_dir_anchored(&command) || bare_repo_relative(&command)
}

/// `/\$\{?CLAUDE_PROJECT_DIR[^"'\s{}]*\}?\/\.claude\/statusline-command\.sh/`
fn project_dir_anchored(command: &str) -> bool {
    let mut search = command;
    while let Some(idx) = search.find("$") {
        let after_dollar = &search[idx + 1..];
        let after_brace = after_dollar.strip_prefix('{').unwrap_or(after_dollar);
        if let Some(rest) = after_brace.strip_prefix("CLAUDE_PROJECT_DIR") {
            // `[^"'\s{}]*` greedy, then optional `}`, then the literal tail.
            let run_end = rest
                .find(|c: char| c == '"' || c == '\'' || c.is_whitespace() || c == '{' || c == '}')
                .unwrap_or(rest.len());
            // Backtrack over the greedy run looking for the literal tail,
            // with and without the optional closing brace.
            for take in (0..=run_end).rev() {
                let tail = &rest[take..];
                if tail.starts_with("/.claude/statusline-command.sh")
                    || tail.starts_with("}/.claude/statusline-command.sh")
                {
                    return true;
                }
            }
        }
        search = &search[idx + 1..];
    }
    false
}

/// `/(^|[\s"'=(])\.claude\/statusline-command\.sh/`
fn bare_repo_relative(command: &str) -> bool {
    const NEEDLE: &str = ".claude/statusline-command.sh";
    let mut from = 0usize;
    while let Some(rel) = command[from..].find(NEEDLE) {
        let idx = from + rel;
        if idx == 0 {
            return true;
        }
        let prev = command[..idx].chars().next_back().unwrap();
        if prev.is_whitespace() || prev == '"' || prev == '\'' || prev == '=' || prev == '(' {
            return true;
        }
        from = idx + 1;
    }
    false
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_hook_merge_keeps_host_entries_and_replaces_old_bee_entries_once() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join(".claude").join("settings.json");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let entry = |command: &str| serde_json::json!({"hooks": [{"type": "command", "command": command}]});
        let host = entry(".bee/bin/bee status");
        let old = entry("node .bee/bin/hooks/bee-session-close.mjs");
        std::fs::write(&file, serde_json::json!({"hooks": {"Stop": [host, old]}}).to_string()).unwrap();

        let merged = super::merge_repo_settings(&file).unwrap();
        let value: serde_json::Value = serde_json::from_str(&merged.text).unwrap();
        let stop = value["hooks"]["Stop"].as_array().unwrap();
        let rendered = super::render_repo_hook_entries(tmp.path());
        let bee = rendered.iter().find(|(event, _)| *event == "Stop").unwrap().1.as_array().unwrap();
        assert_eq!(stop[0], host);
        assert_eq!(&stop[1..], &bee[..]);

        std::fs::write(&file, &merged.text).unwrap();
        assert!(!super::merge_repo_settings(&file).unwrap().changed);
    }
}
