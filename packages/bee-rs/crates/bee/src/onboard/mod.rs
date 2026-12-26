// onboard — Rust port of packages/bee/scripts/onboard_bee.mjs (4332 lines):
// the vendoring/rendering engine that installs and updates bee in a target
// repo.
//
//   bee onboard [--repo-root <path>] [--apply] [--json] [--repo-hooks]
//               [--plugin-source] [--runtime claude|codex|pi|both]
//               [--no-claude-md] [--claude-md] [--global-skills]
//               [--force-downgrade] [--no-statusline] [--no-claude-settings]
//
// The flag set is the .mjs's own parseArgs (l. 4022), verbatim.
//
// ── contracts ─────────────────────────────────────────────────────────────
// Every rendered artifact is byte-identical to Node's: the AGENTS.md block,
// .claude/settings.json (2-space JSON + trailing newline), .codex/hooks.json,
// the skill trees and their render sidecars, the statusline pair, and
// .bee/onboarding.json including the managed sha256 map (hashes of a file's
// UTF-8 STRING content — lib/fsutil.mjs hashFile — not of its raw bytes,
// which walkSkillTree uses instead). Plan mode emits the same action list and
// the same JSON payload, key order included.
//
// ── routing ────────────────────────────────────────────────────────────────
// `try_native` serves `onboard` only when it can locate the bee source
// checkout (see source::Engine::locate). Without one there is nothing
// authoritative to vendor FROM, so the probe returns None before any output
// and the unknown-command refusal reports it. `--help`/`-h` also returns None
// on purpose: the shared `bee --help` surface (verbs::help) owns every help
// shape in this CLI.
//
// ── DELIBERATE DIVERGENCES from Node (logged C2 exceptions) ───────────────
//
// (1) **entryIdentity inode precision — BUG FIX, filed win32 defect.**
//     onboard_bee.mjs builds a skill's physical identity as
//     `${st.dev}:${st.ino}` from fs.Stats, whose fields are JS Numbers
//     (IEEE-754 doubles). On win32 libuv fills st_ino from the 64-bit NTFS
//     file index, so any index above 2^53 loses its low bits and two
//     DIFFERENT skill directories can hash to one identity —
//     detectAliasCollisions then blocks both as a "case-insensitive alias"
//     that does not exist (and, symmetrically, a real alias can slip
//     through). util::entry_identity keeps the volume serial as u64 and the
//     file index as u128, so the comparison is exact. The value was only
//     ever a Map key, never emitted, so no output byte changes: this fixes
//     WHICH skills get blocked, not how a block is reported.
//
// (2) **encodeProjectDir drive colon — FIXED AT CUTOVER; never lived here.**
//     The second filed win32 defect (the encoded transcript-directory name
//     kept the drive colon, e.g. "D:-projects-…", an illegal NTFS directory
//     name, so recovery/transcript resolution was unreachable on win32) lived
//     in packages/bee/lib/perf.mjs `encodeProjectDir`, not in onboard_bee.mjs
//     — this engine never encodes a project dir. Its two Rust mirrors,
//     verbs/status_full.rs::encode_project_dir and
//     hooks/session_close.rs::encode_project_dir, now map ':' to '-' as well,
//     giving "D--projects-…" — what Claude Code itself writes. The fix was
//     held until cutover because it means diverging from Node.
//
// (3) **Node-runtime preflight is structurally unreachable.** main()'s
//     `nodeRuntimeStatus()` check (`missing_runtime`, exit 1) inspects
//     `process.versions.node` — the interpreter running the script. A native
//     binary has no such interpreter, so the branch cannot fire and is not
//     ported. Every other status value is reproduced.
//
// (4) **Unreadable-but-existing text reads as "".** readTextIfExists THROWS
//     on EISDIR/EACCES and main()'s catch turns that into `{"error":
//     "<V8 message>"}`. Reproducing V8 message text is a campaign non-goal
//     (rule 2: refusals whose bytes embed a V8 message delegate), and this
//     path cannot delegate mid-apply, so the port treats such a read as
//     empty. Same reasoning for classifyMigrationRecord's "local record
//     unreadable: <V8 message>" reason, which the port states without the
//     interpreter's wording.

mod agents;
pub(crate) mod agy_belt;
pub(crate) mod apply;
pub(crate) mod hooks_wiring;
mod journal;
mod merge;
mod migration;
mod notices;
mod plan;
mod render;
mod retired_opencode;
mod skills;
mod source;
pub(crate) mod unmarked;
pub(crate) mod templates;
mod util;

use crate::jsjson;
use crate::verbs::verify::{complete_writes, Saved};
use apply::{ApplyOutcome, ApplyOk};
use plan::{compute_plan, core_changes_needed, Options};
use serde_json::{json, Map, Value};
use source::Engine;
use std::ffi::OsString;
use std::path::Path;
use std::path::PathBuf;
use std::process::ExitCode;

// ── CLI ────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
struct Args {
    repo_root: Option<String>,
    apply: bool,
    json: bool,
    repo_hooks: bool,
    claude_md: bool,
    global_skills: bool,
    skillstation: bool,
    plugin_source: bool,
    force_downgrade: bool,
    statusline: bool,
    claude_settings: bool,
    runtime: String,
    design_packs: Option<Vec<String>>,
    verify_only: bool,
}

impl Default for Args {
    fn default() -> Self {
        Self {
            repo_root: None,
            apply: false,
            json: false,
            repo_hooks: false,
            // D1: CLAUDE.md is a default onboarding artifact; --no-claude-md
            // opts out. --claude-md is still accepted, a no-op alias.
            claude_md: true,
            global_skills: false,
            skillstation: false,
            plugin_source: false,
            force_downgrade: false,
            // 4cac0774: the status display is a DEFAULT onboarding artifact;
            // --no-statusline opts out for this run, and a project opts out
            // permanently with `.bee/config.json` "statusline": false.
            statusline: true,
            claude_settings: true,
            // GH #22 P0-1: default "both" matches install.sh's own default.
            runtime: "both".to_string(),
            design_packs: None,
            verify_only: false,
        }
    }
}

enum ParseOutcome {
    Parsed(Box<Args>),
    Error(String),
    /// `--help`/`-h`: hand the command back to the shared help surface.
    Delegate,
}

/// The project's recorded preference for the status display (4cac0774).
///
/// Recorded once in `.bee/config.json` as `"statusline": false`, read exactly
/// the way `merge::host_shell_is_powershell` reads `host_shell`, and never
/// written by onboarding. Absent or unrecognised means true.
fn statusline_config_preference(repo_root: &Path) -> bool {
    config_bool_preference(repo_root, "statusline")
}

fn claude_settings_config_preference(repo_root: &Path) -> bool {
    config_bool_preference(repo_root, "claude_settings")
}

fn config_bool_preference(repo_root: &Path, key: &str) -> bool {
    let text = util::read_text_if_exists(&repo_root.join(".bee").join("config.json"));
    serde_json::from_str::<Value>(&text).ok().and_then(|v| {
        v.get(key).and_then(Value::as_bool)
    }).unwrap_or(true)
}

fn parse_design_packs(value: &str) -> Result<Vec<String>, String> {
    if value.trim() == "none" {
        return Ok(Vec::new());
    }
    let named: Vec<&str> = value.split(',').map(str::trim).collect();
    if named.iter().any(|p| !templates::DESIGN_PACKS.contains(p)) {
        return Err(format!(
            "--design-packs takes a comma list of {}, or none (got: {value})",
            templates::DESIGN_PACKS.join(", ")
        ));
    }
    Ok(templates::DESIGN_PACKS.iter().filter(|p| named.contains(p)).map(|p| p.to_string()).collect())
}

/// parseArgs (l. 4022).
fn parse_args(argv: &[String]) -> ParseOutcome {
    let mut args = Args::default();
    let mut i = 0usize;
    while i < argv.len() {
        let arg = argv[i].as_str();
        if arg == "--repo-root" {
            args.repo_root = argv.get(i + 1).cloned();
            i += 1;
        } else if let Some(v) = arg.strip_prefix("--repo-root=") {
            args.repo_root = Some(v.to_string());
        } else if arg == "--apply" {
            args.apply = true;
        } else if arg == "--json" {
            args.json = true;
        } else if arg == "--repo-hooks" {
            args.repo_hooks = true;
        } else if arg == "--claude-md" {
            args.claude_md = true;
        } else if arg == "--no-claude-md" {
            args.claude_md = false;
        } else if arg == "--no-statusline" {
            args.statusline = false;
        } else if arg == "--no-claude-settings" {
            args.claude_settings = false;
        } else if arg == "--global-skills" {
            args.global_skills = true;
        } else if arg == "--skillstation" {
            args.skillstation = true;
        } else if arg == "--plugin-source" {
            args.plugin_source = true;
        } else if arg == "--force-downgrade" {
            args.force_downgrade = true;
        } else if arg == "--runtime" {
            match argv.get(i + 1) {
                Some(v) => args.runtime = v.clone(),
                // Node assigns `undefined`, which then fails the validation
                // below with "got: undefined".
                None => args.runtime = "undefined".to_string(),
            }
            i += 1;
        } else if let Some(v) = arg.strip_prefix("--runtime=") {
            args.runtime = v.to_string();
        } else if arg == "--design-packs" || arg.starts_with("--design-packs=") {
            let value = match arg.strip_prefix("--design-packs=") {
                Some(v) => v.to_string(),
                None => {
                    i += 1;
                    argv.get(i).cloned().unwrap_or_default()
                }
            };
            match parse_design_packs(&value) {
                Ok(packs) => args.design_packs = Some(packs),
                Err(message) => return ParseOutcome::Error(message),
            }
        } else if arg == "--verify-only" {
            args.verify_only = true;
        } else if arg == "--help" || arg == "-h" {
            return ParseOutcome::Delegate;
        } else {
            return ParseOutcome::Error(format!("Unknown argument: {arg}"));
        }
        i += 1;
    }
    if !["claude", "codex", "pi", "both"].contains(&args.runtime.as_str()) {
        return ParseOutcome::Error(format!(
            "--runtime must be claude, codex, pi, or both (got: {})",
            args.runtime
        ));
    }
    if args.verify_only {
        let defaults = Args::default();
        let engine_flags = [
            (args.repo_hooks != defaults.repo_hooks, "--repo-hooks"),
            (args.claude_md != defaults.claude_md, "--claude-md/--no-claude-md"),
            (args.statusline != defaults.statusline, "--no-statusline"),
            (args.claude_settings != defaults.claude_settings, "--no-claude-settings"),
            (args.global_skills != defaults.global_skills, "--global-skills"),
            (args.skillstation != defaults.skillstation, "--skillstation"),
            (args.plugin_source != defaults.plugin_source, "--plugin-source"),
            (args.force_downgrade != defaults.force_downgrade, "--force-downgrade"),
            (args.runtime != defaults.runtime, "--runtime"),
            (args.design_packs.is_some(), "--design-packs"),
        ];
        let named: Vec<&str> = engine_flags.iter().filter(|(on, _)| *on).map(|(_, n)| *n).collect();
        if !named.is_empty() {
            return ParseOutcome::Error(format!(
                "--verify-only renders only .bee/verify/ skills and cannot be combined with {}, \
which belong to the full onboard. FIX: drop {} or drop --verify-only.",
                named.join(", "),
                named.join(", ")
            ));
        }
    }
    ParseOutcome::Parsed(Box::new(args))
}

// ── output ─────────────────────────────────────────────────────────────────

/// emit (l. 4086).
pub(crate) fn text_lines(payload: &Value) -> Vec<String> {
    let mut lines = Vec::new();
    let s = |k: &str| payload.get(k).and_then(Value::as_str).unwrap_or("");
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    lines.push(format!("bee onboarding - repo: {}", s("repo_root")));
    lines.push(format!("status: {}", s("status")));
    let empty: Vec<Value> = Vec::new();
    let items = payload
        .get("plan")
        .and_then(Value::as_array)
        .or_else(|| payload.get("applied").and_then(Value::as_array))
        .unwrap_or(&empty);
    for item in items {
        lines.push(format!("  {}  {}", text(item, "action"), text(item, "path")));
    }
    if items.is_empty() {
        lines.push("  (nothing to do)".to_string());
    }
    if let Some(reason) = payload.get("reason").and_then(Value::as_str) {
        lines.push(format!("reason: {reason}"));
    }
    for row in payload.get("failed").and_then(Value::as_array).unwrap_or(&empty) {
        lines.push(format!(
            "failed: {}  {} - {}",
            text(row, "action"),
            text(row, "path"),
            text(row, "error")
        ));
    }
    if let Some(v) = payload.get("versions").filter(|v| !v.is_null()) {
        lines.push(format!(
            "versions: source={} host_helpers={} installed_skills={}",
            text(v, "source"),
            text(v, "host_helpers"),
            text(v, "installed_skills")
        ));
    }
    if let Some(skipped) =
        payload.get("skills").and_then(|s| s.get("skipped")).and_then(Value::as_array)
    {
        for row in skipped {
            let (target, skill, reason) =
                (text(row, "target"), text(row, "skill"), text(row, "reason"));
            if reason.contains("it stays untouched") {
                lines.push(format!("  kept  {target}/{skill} - {reason}"));
                continue;
            }
            let suffix = if target.is_empty() { String::new() } else { format!(" [{target}]") };
            lines.push(format!("skipped skill: {skill}{suffix} - {reason}"));
        }
    }
    if let Some(notices) = payload.get("notices").and_then(Value::as_array) {
        for n in notices {
            lines.push(format!("notice: {}", n.as_str().unwrap_or("")));
        }
    }
    lines
}

fn emit(payload: &Value, as_json: bool) {
    if as_json {
        println!("{}", jsjson::stringify_pretty(payload));
        return;
    }
    for line in text_lines(payload) {
        println!("{line}");
    }
}

/// sourceKindForReport (l. 4118).
fn source_kind_for_report(engine: &Engine) -> &'static str {
    source::classify_source_kind(&engine.skills_root.join("bee-hive"), &util::home_dir())
}

fn error_exit(message: &str) -> ExitCode {
    println!("{}", jsjson::stringify(&json!({ "error": message })));
    ExitCode::from(1)
}

/// `bee onboard` was spelled correctly and this binary cannot see the source
/// checkout it would vendor from. Says so, names the two ways forward, and —
/// because the installer branches on it — carries a machine-readable `kind`
/// rather than prose a caller has to regex.
pub(crate) const NO_ENGINE_KIND: &str = "engine_not_found";

/// The one host-repo remedy that actually runs there: `scripts/install.sh`
/// is not vendored into a target repo (it writes only `$TARGET_DIR/.bee/bin`,
/// see scripts/install.sh:583), so the fetchable one-liner is the only path
/// that works outside a bee checkout. Shared by this refusal and
/// status_full's agent-file-drift remedies so the two strings can never
/// drift apart.
pub(crate) const HOST_REPO_INSTALL_ONE_LINER: &str =
    "curl -fsSL https://raw.githubusercontent.com/thanhsmind/beehive/main/scripts/install.sh | bash -s -- -y";

/// The refusal's prose — a pure function so the test suite can assert both
/// the invocation root and the missing template path are named, without
/// capturing stdout/stderr. B-P2-3: when the caller passed `--repo-root`,
/// that candidate is named too, so a refusal reports every root it tried,
/// never only the cwd walk's.
fn no_engine_message(err: &source::LocateError) -> String {
    let verify_clause = if holds_verify_skill(&err.invocation_root)
        || err.repo_root_candidate.as_deref().is_some_and(holds_verify_skill)
    {
        " To render only this repo's own .bee/verify/ skills without a checkout, run \
`bee onboard --verify-only --apply`."
    } else {
        ""
    };
    let repo_root_clause = match &err.repo_root_candidate {
        Some(r) => format!(" --repo-root ({}) was also tried and also missed the template.", r.display()),
        None => String::new(),
    };
    format!(
        "bee onboard: no bee source checkout is visible from this binary, and onboarding \
vendors its files FROM that checkout — the skills, the expertise layer, the AGENTS.md block. \
Searched upward from the invocation root ({}) for {} and found none.{repo_root_clause} FIX: run \
this from inside a bee checkout (`cd <bee>` first), or re-run the installer, which brings its \
own: {HOST_REPO_INSTALL_ONE_LINER}{verify_clause}",
        err.invocation_root.display(),
        err.missing_template.display()
    )
}

fn holds_verify_skill(repo_root: &Path) -> bool {
    std::fs::read_dir(plan::verify_source_root(repo_root))
        .map(|rd| rd.flatten().any(|e| e.file_type().is_ok_and(|t| t.is_dir())))
        .unwrap_or(false)
}

fn no_engine_refusal(err: &source::LocateError, as_json: bool) -> ExitCode {
    let message = no_engine_message(err);
    if as_json {
        println!(
            "{}",
            jsjson::stringify_pretty(&json!({
                "status": "blocked_no_engine",
                "kind": NO_ENGINE_KIND,
                "error": message,
                "invocation_root": err.invocation_root.to_string_lossy(),
                "missing_template": err.missing_template.to_string_lossy(),
                "repo_root_candidate": err
                    .repo_root_candidate
                    .as_ref()
                    .map(|r| json!(r.to_string_lossy()))
                    .unwrap_or(Value::Null),
            }))
        );
    } else {
        eprintln!("{message}");
    }
    ExitCode::from(1)
}

fn version_value(v: &Option<String>) -> Value {
    v.as_ref().map(|s| json!(s)).unwrap_or(Value::Null)
}

// ── main ───────────────────────────────────────────────────────────────────

fn run(engine: &Engine, args: &Args) -> ExitCode {
    let (code, payload) = run_inner(engine, args);
    emit(&payload, args.json);
    code
}

/// Everything main() does except writing to stdout — the seam the in-file
/// suite asserts payloads through.
fn run_inner(engine: &Engine, args: &Args) -> (ExitCode, Value) {
    let repo_root: PathBuf = match &args.repo_root {
        Some(r) => util::path_resolve(r),
        None => util::path_resolve(""),
    };
    // Captured before any apply: "first onboard" means no marker yet.
    let first_onboard = !util::exists(&repo_root.join(".bee").join("onboarding.json"));

    let is_powershell = merge::host_shell_is_powershell(&repo_root);
    let statusline_config_allowed = statusline_config_preference(&repo_root);
    let claude_settings_config_allowed = claude_settings_config_preference(&repo_root);
    let claude_settings_kept = hooks_wiring::claude_settings_kept(
        &repo_root.join(".claude").join("settings.json"),
    );
    let opts = Options {
        // --repo-hooks opts a repo IN; it is not a re-consent owed on every
        // upgrade (the record is sticky).
        repo_hooks: if args.plugin_source {
            false
        } else {
            args.repo_hooks || notices::has_repo_hooks_recorded(&repo_root)
        },
        claude_md: args.claude_md,
        global_skills: args.global_skills,
        skillstation: args.skillstation,
        sync_skills: !args.plugin_source,
        force_downgrade: args.force_downgrade,
        plugin_source: args.plugin_source,
        // 4cac0774: on by default, three ways off — this run's flag, the
        // project's recorded preference, and a PowerShell host.
        statusline: args.statusline && statusline_config_allowed && !is_powershell,
        claude_settings: args.claude_settings && claude_settings_config_allowed,
        runtime: args.runtime.clone(),
        design_packs: args.design_packs.clone(),
        current_exe: None,
    };
    let statusline_skip_notices: Vec<String> =
        if args.statusline && statusline_config_allowed && is_powershell {
            vec![
                "Status display skipped: this project's host shell is PowerShell and \
statusline-command.sh is a bash script. A hook that fails is silent, but a status line that \
fails is drawn on every prompt. Set .bee/config.json \"host_shell\": \"posix\" if this project \
does run a POSIX shell."
                    .to_string(),
            ]
        } else {
            Vec::new()
        };
    let hooks_transition_notices = notices::repo_hooks_transition_notices(
        &repo_root,
        args.plugin_source,
        args.plugin_source && hooks_wiring::runtime_covers_codex(&args.runtime),
    );
    let all_extra_notices: Vec<String> = hooks_transition_notices
        .iter()
        .chain(statusline_skip_notices.iter())
        .cloned()
        .collect();
    let (workspace_protocol, protocol_notice) = notices::workspace_protocol_notice(&repo_root);
    // `items` is the plan (plan mode) or the applied list (apply mode).
    let build_notices = |items: &[Value], retired: Option<String>| -> Value {
        let mut out: Vec<Value> = Vec::new();
        for n in notices::commands_notices(&repo_root, first_onboard) {
            out.push(json!(n));
        }
        for n in notices::split_team_notices(&repo_root) {
            out.push(json!(n));
        }
        for n in notices::stale_advisor_notices(&repo_root) {
            out.push(json!(n));
        }
        for n in notices::knowledge_notices(&repo_root) {
            out.push(json!(n));
        }
        for n in notices::tracked_paths_notices(&repo_root) {
            out.push(json!(n));
        }
        for n in &all_extra_notices {
            out.push(json!(n));
        }
        for n in notices::pi_team_notices(items) {
            out.push(json!(n));
        }
        for n in
            notices::claude_settings_notices(items, &claude_settings_kept, opts.claude_settings)
        {
            out.push(json!(n));
        }
        if let Some(n) = protocol_notice {
            out.push(json!(n));
        }
        if let Some(n) = retired {
            out.push(json!(n));
        }
        Value::Array(out)
    };

    if !args.apply {
        let computed = compute_plan(engine, &repo_root, &opts);
        let migration_blocked = !computed.worktree_migration.conflicts.is_empty();
        let status = if migration_blocked {
            "blocked_worktree_migration_conflict".to_string()
        } else if let Some(b) = &computed.skill_sync.blocked {
            b.status.clone()
        } else if core_changes_needed(&computed.plan) {
            "changes_needed".to_string()
        } else {
            "up_to_date".to_string()
        };
        let mut payload = Map::new();
        payload.insert("repo_root".into(), json!(repo_root.to_string_lossy()));
        payload.insert("status".into(), json!(status));
        payload.insert("source".into(), json!(source_kind_for_report(engine)));
        payload.insert("bee_version".into(), version_value(&computed.bee_version));
        payload.insert("plan".into(), Value::Array(computed.plan.clone()));
        payload.insert(
            "skills".into(),
            json!({
                "source_root": computed.skill_sync.source_root.to_string_lossy(),
                "targets": computed.skill_sync.targets.iter().map(|t| t.to_json()).collect::<Vec<_>>(),
                "skipped": computed.alias_skips,
            }),
        );
        let retired =
            computed.retired.notice(&repo_root, computed.retired.files(), false);
        payload.insert("notices".into(), build_notices(&computed.plan, retired));
        payload.insert("design_offer".into(), json!(notices::design_offer_due(&repo_root)));
        payload.insert("workspace_protocol".into(), workspace_protocol.clone());
        if computed.worktree_migration.applicable {
            payload.insert(
                "worktree_migration".into(),
                json!({
                    "blocked": migration_blocked,
                    "pending": computed.worktree_migration.records.iter()
                        .filter(|r| r.status != migration::RecordStatus::Conflict).count(),
                    "stranded": migration::stranded_json(&computed.worktree_migration.conflicts),
                }),
            );
        }
        if migration_blocked {
            payload.insert(
                "reason".into(),
                json!(migration::build_migration_conflict_reason(
                    &computed.worktree_migration.conflicts
                )),
            );
        } else if let Some(b) = &computed.skill_sync.blocked {
            // Reporting is not failing: plan mode exits 0 with the status.
            payload.insert("reason".into(), json!(b.reason));
            payload.insert("versions".into(), b.versions.clone());
        }
        return (ExitCode::SUCCESS, Value::Object(payload));
    }

    match apply::apply_plan(engine, &repo_root, &opts) {
        ApplyOutcome::Blocked(blocked) => {
            // Refused apply: zero mutations happened; exit nonzero (D3).
            let mut payload = Map::new();
            payload.insert("repo_root".into(), json!(repo_root.to_string_lossy()));
            payload.insert("status".into(), json!(blocked.status));
            payload.insert("bee_version".into(), version_value(&blocked.bee_version));
            payload.insert("reason".into(), json!(blocked.reason));
            // `versions`/`skills` are `undefined` for the migration and
            // hook-collision refusals — JSON.stringify drops the keys.
            if let Some(v) = &blocked.versions {
                payload.insert("versions".into(), v.clone());
            }
            if let Some(s) = &blocked.skills {
                payload.insert("skills".into(), s.clone());
            }
            if let Some(h) = &blocked.host_items {
                payload.insert("host_items".into(), Value::Array(h.clone()));
            }
            if let Some(st) = &blocked.stranded {
                payload.insert(
                    "worktree_migration".into(),
                    json!({ "blocked": true, "stranded": st }),
                );
            }
            (ExitCode::from(1), Value::Object(payload))
        }
        ApplyOutcome::Ok(result) => {
            let ApplyOk {
                applied,
                failed,
                onboarding,
                bee_version,
                forced_downgrade,
                forced_versions,
                skills,
                retired_notice,
            } = *result;
            let notices = build_notices(&applied, retired_notice);
            let recheck = compute_plan(engine, &repo_root, &opts);
            // Review P1-7: blocked-first precedence — a recheck can NEVER
            // read "up_to_date" while ANY target is still blocked.
            let recheck_blocked = recheck.skill_sync.blocked.clone();
            let mut payload = Map::new();
            payload.insert("repo_root".into(), json!(repo_root.to_string_lossy()));
            payload.insert("status".into(), json!("applied"));
            payload.insert("bee_version".into(), version_value(&bee_version));
            payload.insert("applied".into(), Value::Array(applied));
            payload.insert(
                "recheck".into(),
                match &recheck_blocked {
                    Some(b) => json!(b.status),
                    None if core_changes_needed(&recheck.plan) => json!("changes_needed"),
                    None => json!("up_to_date"),
                },
            );
            payload.insert("recheck_plan".into(), Value::Array(recheck.plan.clone()));
            payload.insert(
                "recheck_skills".into(),
                match &recheck_blocked {
                    Some(b) => json!({
                        "blocked": true,
                        "reason": b.reason,
                        "versions": b.versions,
                        "targets": recheck.skill_sync.targets.iter()
                            .map(|t| t.to_recheck_json()).collect::<Vec<_>>(),
                    }),
                    None => Value::Null,
                },
            );
            payload.insert("skills".into(), skills);
            if failed.is_empty() {
                payload.insert("onboarding".into(), onboarding);
            }
            payload.insert("notices".into(), notices);
            payload.insert("design_offer".into(), json!(notices::design_offer_due(&repo_root)));
            payload.insert("workspace_protocol".into(), workspace_protocol);
            if forced_downgrade {
                // F9: a forced apply reports the fact machine-readably.
                payload.insert("forced_downgrade".into(), json!(true));
                payload.insert("versions".into(), forced_versions.unwrap_or(Value::Null));
            }
            if failed.is_empty() {
                return (ExitCode::SUCCESS, Value::Object(payload));
            }
            payload.insert("status".into(), json!(WRITE_FAILED));
            payload.insert("reason".into(), json!(write_failed_reason(&failed)));
            payload.insert("failed".into(), Value::Array(failed));
            (ExitCode::from(1), Value::Object(payload))
        }
    }
}

/// The host directories the `.bee/onboarding.json` managed-hash ledger covers,
/// for `verbs/cells.rs`'s regen obligation. Re-exported here so the obligation
/// depends on the onboard MODULE contract rather than reaching into a private
/// submodule.
pub(crate) fn ledger_covered_roots() -> Vec<&'static str> {
    plan::ledger_covered_roots()
}

const NOT_ONBOARDED_KIND: &str = "not_onboarded";
const WRITE_FAILED: &str = "write_failed";

fn write_failed_reason(failed: &[Value]) -> String {
    format!(
        "{} write(s) failed, the first at {} - {}. FIX: make the project writable and run the same command again.",
        failed.len(),
        failed[0]["path"].as_str().unwrap_or(""),
        failed[0]["error"].as_str().unwrap_or("")
    )
}

pub(crate) struct Rendered {
    pub(crate) applied: Vec<Value>,
    pub(crate) skipped: Vec<Value>,
    pub(crate) failed: Vec<Value>,
    pub(crate) wrote: Vec<(Saved, Vec<u8>)>,
    pub(crate) limits: Vec<String>,
}

pub(crate) fn copy_leads_out(repo_root: &Path, rel: &str) -> bool {
    plan::verify_copy_refusal(repo_root, rel).is_some()
}

pub(crate) fn render_verify(repo_root: &Path, only: Option<&str>, may_write: &dyn Fn(&str, &[u8]) -> bool) -> Rendered {
    let onboarding = repo_root.join(".bee").join("onboarding.json");
    if !util::read_json_if_exists(&onboarding).is_some_and(|v| v.is_object()) {
        let skipped = vec![json!({"reason": "the project is not onboarded"})];
        return Rendered { applied: Vec::new(), skipped, failed: Vec::new(), wrote: Vec::new(), limits: Vec::new() };
    }
    let completed = complete_writes(repo_root);
    let (items, judged) = plan::compute_verify_skill_items(repo_root);
    let items: Vec<Value> = items.into_iter().filter(|i| only.is_none_or(|name| i["skill"] == name)).collect();
    let (applied, skipped, mut failed, copies) = apply::apply_verify_only(repo_root, &items, &judged, may_write);
    if let Err(why) = completed {
        failed.push(json!({"action": "copy_verify_skill", "path": ".bee/tmp", "error": why}));
    }
    Rendered { applied, skipped, failed, wrote: copies.wrote, limits: copies.limits }
}

pub(crate) fn verify_copy_dirs(repo_root: &Path) -> Vec<String> {
    plan::verify_render_targets(repo_root).into_iter().map(|(_, _, rel)| rel).collect()
}

pub(crate) fn verify_copy_bytes(repo_root: &Path, path: &str, source: &[u8]) -> Vec<u8> {
    let kind = plan::verify_render_targets(repo_root).into_iter().find(|(_, _, dir)| path.strip_prefix(dir.as_str()).is_some_and(|rest| rest.starts_with('/'))).map_or("", |(kind, _, _)| kind);
    render::render_skill_bytes(source, render::runtime_for_target_kind(kind))
}

fn run_verify_only(args: &Args) -> (ExitCode, Value) {
    let repo_root: PathBuf = match &args.repo_root {
        Some(r) => util::path_resolve(r),
        None => util::path_resolve(""),
    };
    let onboarding = repo_root.join(".bee").join("onboarding.json");
    if !util::read_json_if_exists(&onboarding).is_some_and(|v| v.is_object()) {
        return (
            ExitCode::from(1),
            json!({
                "repo_root": repo_root.to_string_lossy(),
                "status": "blocked_not_onboarded",
                "kind": NOT_ONBOARDED_KIND,
                "reason": format!(
                    "bee onboard --verify-only: this project is not onboarded - {} is absent or unreadable, so nothing was written. FIX: run `bee onboard --apply` from a bee checkout, or the installer, first.",
                    onboarding.display()
                ),
            }),
        );
    }
    if !args.apply {
        let (items, _) = plan::compute_verify_skill_items(&repo_root);
        let status = if items.iter().any(|i| i["action"] != "blocked_verify_skill") {
            "changes_needed"
        } else {
            "up_to_date"
        };
        return (
            ExitCode::SUCCESS,
            json!({
                "repo_root": repo_root.to_string_lossy(),
                "status": status,
                "plan": items,
            }),
        );
    }
    let Rendered { applied, mut skipped, failed, limits, .. } = render_verify(&repo_root, None, &|_, _| true);
    skipped.extend(limits.iter().map(|limit| json!({"reason": limit})));
    let mut payload = json!({
        "repo_root": repo_root.to_string_lossy(),
        "status": "applied",
        "applied": applied,
        "skills": { "skipped": skipped },
    });
    if failed.is_empty() {
        return (ExitCode::SUCCESS, payload);
    }
    payload["status"] = json!(WRITE_FAILED);
    payload["reason"] = json!(write_failed_reason(&failed));
    payload["failed"] = Value::Array(failed);
    (ExitCode::from(1), payload)
}

pub fn try_native(args: &[OsString]) -> Option<ExitCode> {
    if args.first().and_then(|a| a.to_str()) != Some("onboard") {
        return None;
    }
    let argv: Vec<String> = args[1..].iter().map(|a| a.to_string_lossy().into_owned()).collect();
    match parse_args(&argv) {
        ParseOutcome::Delegate => None,
        ParseOutcome::Error(message) => Some(error_exit(&message)),
        ParseOutcome::Parsed(parsed) if parsed.verify_only => {
            let (code, payload) = run_verify_only(&parsed);
            emit(&payload, parsed.json);
            Some(code)
        }
        ParseOutcome::Parsed(parsed) => {
            // Geometry first: without a locatable source checkout there is
            // nothing authoritative to vendor from, so decline the command
            // before producing a byte of output.
            //
            // DECLINING IS NOT THE SAME AS NOT EXISTING. Returning None here
            // used to mean "let Node answer"; since the cutover it drops the
            // argv into `emit_unsupported_shape`, which tells the caller that
            // `bee onboard --repo-root X --json` is an unsupported ARGUMENT
            // SHAPE — pointing at the flags, which are fine. The real answer
            // is that this binary cannot see a bee source checkout from where
            // it is standing. Two callers hit this constantly and neither
            // could act on the old wording: the installer, which runs a
            // downloaded binary from a temp dir while the clone sits
            // elsewhere, and every host repo, where `bee-hive` tells the agent
            // to run exactly this command when onboarding is stale.
            // B-P2-3: a caller-passed `--repo-root` is a locate CANDIDATE
            // too, resolved the same way `run_inner` resolves it for
            // everything else — so `bee onboard --repo-root <checkout>`
            // works from a cwd that shares no ancestry with that checkout.
            let repo_root_candidate: Option<PathBuf> =
                parsed.repo_root.as_deref().map(util::path_resolve);
            let engine = match Engine::locate(repo_root_candidate.as_deref()) {
                Ok(engine) => engine,
                Err(err) => return Some(no_engine_refusal(&err, parsed.json)),
            };
            Some(run(&engine, &parsed))
        }
    }
}
