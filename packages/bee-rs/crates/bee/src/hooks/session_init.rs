// bee hook session-init — port of hooks/bee-session-init.mjs (SessionStart:
// startup|resume|clear|compact).
//
// CUTOVER MODULE. Until the Node runtime was deleted this hook's entire real
// path was `Outcome::Delegate`: contract C2 demanded byte-identical output and
// the preamble pulls the whole vendored lib closure. C2 retired with Node, and
// a delegation with nowhere to delegate is a crash — so every branch below is
// native and no `Outcome::Delegate` remains in this file.
//
// WHAT IT DOES, per source (the .mjs's main(), in order):
//   * no resolvable root                          → exit 0, no output
//   * root without .bee/bin/lib/state.mjs         → exit 0, no output
//   * hookEnabled(root, "session-init") === false → exit 0, no output
//   * with a session_id: register/refresh the acting session — resolveContext
//     gives BOTH the control-plane re-root target and the workspace id;
//     createSession-or-heartbeat, then a best-effort registerWorkspace. EVERY
//     failure in that block is FAIL-OPEN: it logs a crash to
//     .bee/logs/hooks.jsonl and never blocks the preamble.
//   * handoff adoption, EVENT-SCOPE PIN intact (fsh-10 panel W1): only
//     "clear"/"startup" may adopt; a "startup" whose handoff.writer_session is
//     the acting session is refused SAME_SESSION_STARTUP; every other source
//     is refused WRONG_SOURCE. An adoption crash falls back to no outcome at
//     all, which renders as today's wait block.
//   * body: `compact` appends the `resume` compaction record and renders the
//     COMPACT CAPSULE; every other source renders the full session preamble.
//     (`resume` deliberately keeps the full preamble — a resume is a fresh
//     human-initiated return; only `compact` is the mid-work interruption.)
//   * lead: on `compact`/`resume` ONLY, the intent anchor is PREPENDED plus a
//     blank line. Fail-open to "" for a missing/corrupt anchor.
//   * stdout only when the output is non-empty after trim. Exit 0, always.
//
// Ported lib functions (source → fn):
//   hooks/adapter.mjs readHookContext/logCrash → crate::hooks::adapter
//   state.mjs hookEnabled                      → hook_enabled_failopen (below)
//   state.mjs resolveContext/controlRootFor    → resolve_context/control_root_for
//   state.mjs adoptHandoff                     → adopt_handoff (below)
//   claims.mjs createSession/heartbeatSession  → create_session/heartbeat_session
//   workspace-store.mjs registerWorkspace      → verbs::workspace_store
//   claims.mjs adoptClaim                      → verbs::state_group::adopt_claim
//   inject.mjs buildSessionPreamble + renderers→ hooks::session_preamble
//   compaction.mjs capsule/record + the state, config, cells, claims, intent
//     and pipeline readers this hook shares with it → hooks::compaction
//
// CORRUPT JSON never delegates: every reader here warns through
// fsutil::warn_corrupt_json and takes the fallback Node's readJson returned.

use crate::hooks::adapter::{log_crash, now_iso, read_hook_context, HookContext};
use crate::hooks::compaction::{
    append_compaction_record, build_compact_capsule_with_runtime,
    read_config_failopen, read_intent, read_session_record, resume_block, well_formed_id,
};
use crate::hooks::session_preamble::{
    build_session_preamble_within, build_supervisor_preamble, onboarding_line, read_handoff,
    read_onboarding, HandoffOutcome, PREAMBLE_BUDGET_BYTES,
};
use crate::hooks::session_role::{resolve_for_session, RoleResolution, SessionRole};
use crate::hooks::Outcome;
use crate::roots::{resolve_roots_core, Resolution};
use crate::verbs::state_group::{adopt_claim, AdoptOutcome};
use crate::verbs::workspace_store::{register_workspace, RegisterSpec};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const HOOK_NAME: &str = "session-init";

/// The fresh-session boundaries D1 names — the ONLY sources that may adopt.
const ADOPT_SOURCES: [&str; 2] = ["clear", "startup"];

/// compaction-hardening cz-6 (D6/D8): the ONE source whose orientation trims
/// to the compact capsule.
const CAPSULE_SOURCE: &str = "compact";

/// intent-anchor ia-1 (D4): the sources that mean "this same task is
/// continuing after its context was compressed". Deliberately DISJOINT from
/// ADOPT_SOURCES — the anchor is a prefix, never a router.
const ANCHOR_LEAD_SOURCES: [&str; 2] = ["compact", "resume"];

const BELT_CONTRACT_LEAD: &str = "bee belt contract:";

/// Allowlist of dispatch runtimes accepted by session-init.
/// Missing, null, non-string, and unknown values fall back to "claude".
pub(crate) fn normalize_dispatch_runtime(value: Option<&Value>) -> &'static str {
    if let Some(Value::String(s)) = value {
        let trimmed = s.trim();
        for &rt in &crate::verbs::drivers::DISPATCH_RUNTIMES {
            if trimmed == rt {
                return rt;
            }
        }
    }
    "claude"
}

pub fn run(argv: &[String], stdin: &str) -> Outcome {
    let ctx = read_hook_context(HOOK_NAME, argv, stdin);
    let Some(root) = ctx.root.clone() else {
        return Outcome::Done(ExitCode::SUCCESS);
    };
    if !crate::hooks::adapter::bee_installed(&root) {
        return Outcome::Done(ExitCode::SUCCESS);
    }
    if !hook_enabled_failopen(&root) {
        return Outcome::Done(ExitCode::SUCCESS);
    }

    if crate::hooks::thin_peer_boot(&root) {
        use std::io::Write;
        let _ = std::io::stdout().write_all(crate::hooks::PEER_BOOT.as_bytes());
        return Outcome::Done(ExitCode::SUCCESS);
    }

    let session_id = trimmed(ctx.payload.get("session_id"));
    let event_source = trimmed(ctx.payload.get("source")).unwrap_or_default();
    let runtime = normalize_dispatch_runtime(ctx.payload.get("runtime"));

    let RoleResolution { role, board, off_reason } =
        resolve_for_session(&control_root_for(&root), session_id.as_deref(), &event_source);
    let supervisor_board = match (role, board) {
        (SessionRole::Supervisor, Some(board)) => Some(board),
        _ => None,
    };

    if let Some(sid) = &session_id {
        let hub = supervisor_board.as_ref().map_or("", |board| board.hub.as_str());
        register_acting_session(&ctx, &root, sid, &event_source, role, hub);
    }

    let handoff_outcome = match (&session_id, &supervisor_board) {
        (Some(sid), None) => handoff_outcome_for(&ctx, &root, &event_source, sid),
        _ => None,
    };

    let belt = belt_contract_line(&root, &ctx.payload);
    let handoff_lines = if supervisor_board.is_some() {
        Vec::new()
    } else {
        off_reason
            .map(str::to_string)
            .into_iter()
            .chain(handoff_check_lines(&root))
            .collect()
    };
    let output = match &supervisor_board {
        Some(board) => build_supervisor_preamble(
            &onboarding_line(read_onboarding(&root).as_ref()),
            board,
        ),
        None => compose_output_budgeted(
            &root,
            &event_source,
            session_id.as_deref(),
            handoff_outcome.as_ref(),
            runtime,
            belt.as_ref().map_or(0, |line| line.len() + 2),
        ),
    };
    let output = match belt {
        Some(line) => format!("{line}\n\n{output}"),
        None => output,
    };
    let output = if handoff_lines.is_empty() {
        output
    } else {
        let extra = handoff_lines.join("\n");
        if output.trim().is_empty() {
            extra
        } else {
            format!("{output}\n\n{extra}")
        }
    };
    if !output.trim().is_empty() {
        use std::io::Write;
        let _ = std::io::stdout().write_all(output.as_bytes());
    }
    Outcome::Done(ExitCode::SUCCESS)
}

fn handoff_check_lines(root: &Path) -> Vec<String> {
    if crate::hooks::herding_worker_marker_set() {
        return Vec::new();
    }
    let main_root = control_root_for(root);
    if crate::verbs::handoff_ledger::read_open_rows(&main_root).is_empty() {
        return Vec::new();
    }
    crate::verbs::handoff_ledger::check_all(&main_root)
        .iter()
        .filter(|r| matches!(r.outcome, crate::verbs::handoff_ledger::CheckOutcome::Unmet { .. }))
        .map(crate::verbs::handoff_ledger::format_report_line)
        .collect()
}

fn belt_contract_line(root: &Path, payload: &Map<String, Value>) -> Option<String> {
    let contract = payload.get("belt_contract")?;
    let belt = contract.get("belt").and_then(Value::as_str)?;
    let version = u32::try_from(contract.get("version")?.as_u64()?).ok()?;
    let (detail, fix) = crate::doctor::belt_contract_check(root, Some(version));
    Some(format!("{BELT_CONTRACT_LEAD} {belt} {detail}. Fix: {}", fix?))
}

/// `typeof v === 'string' && v.trim() ? v.trim() : null`.
fn trimmed(value: Option<&Value>) -> Option<String> {
    match value {
        Some(Value::String(s)) if !s.trim().is_empty() => Some(s.trim().to_string()),
        _ => None,
    }
}

/// state.mjs hookEnabled over the merged tracked+overlay config: enabled
/// unless the file explicitly carries `false`. A corrupt config file warns and
/// reads as `{}` (Node's readJson fallback), which leaves the hook ENABLED —
/// orientation is never a place to fail a session.
fn hook_enabled_failopen(root: &Path) -> bool {
    !matches!(
        read_config_failopen(root).get("hooks").and_then(|h| h.get(HOOK_NAME)),
        Some(Value::Bool(false))
    )
}

// ─────────────── the emitted block (anchor lead + body) ────────────────────

/// intent-anchor ia-1 (D4/D5): PREFIX ONLY. The anchor is prepended ahead of
/// the body on a compact/resume start, and with no anchor the emitted string
/// is the body itself.
#[allow(dead_code)]
pub(crate) fn compose_output(
    root: &Path,
    event_source: &str,
    session_id: Option<&str>,
    handoff_outcome: Option<&HandoffOutcome>,
) -> String {
    compose_output_with_runtime(root, event_source, session_id, handoff_outcome, "claude")
}

pub(crate) fn compose_output_with_runtime(
    root: &Path,
    event_source: &str,
    session_id: Option<&str>,
    handoff_outcome: Option<&HandoffOutcome>,
    runtime: &str,
) -> String {
    compose_output_budgeted(root, event_source, session_id, handoff_outcome, runtime, 0)
}

pub(crate) fn compose_output_budgeted(
    root: &Path,
    event_source: &str,
    session_id: Option<&str>,
    handoff_outcome: Option<&HandoffOutcome>,
    runtime: &str,
    prefix_bytes: usize,
) -> String {
    let anchor = intent_lead_block(root, event_source, session_id);
    let reserved = prefix_bytes
        + if anchor.is_empty() { 0 } else { anchor.len() + 2 };
    let budget = PREAMBLE_BUDGET_BYTES.saturating_sub(reserved);
    let body =
        session_body_within(root, event_source, session_id, handoff_outcome, runtime, budget);
    if anchor.is_empty() {
        body
    } else {
        format!("{anchor}\n\n{body}")
    }
}

/// Read + render the anchor for a compact/resume start. "" for every other
/// source, for a missing/corrupt anchor, and for any failure at all — D5:
/// with no anchor, this hook's output is byte-identical to what it printed
/// before the feature existed.
pub(crate) fn intent_lead_block(
    root: &Path,
    event_source: &str,
    session_id: Option<&str>,
) -> String {
    if !ANCHOR_LEAD_SOURCES.contains(&event_source) {
        return String::new();
    }
    match read_intent(root, session_id) {
        Some(anchor) => resume_block(&anchor),
        None => String::new(),
    }
}

fn session_body_within(
    root: &Path,
    event_source: &str,
    session_id: Option<&str>,
    handoff_outcome: Option<&HandoffOutcome>,
    runtime: &str,
    budget_bytes: usize,
) -> String {
    if event_source == CAPSULE_SOURCE {
        // D5: SessionStart(compact) IS the `resume` event — the other half of
        // the PreCompact record, and the one that proves the session came
        // back. The append is fail-open; it never affects what renders below.
        append_compaction_record(root, "resume", session_id);
        return build_compact_capsule_with_runtime(root, session_id, handoff_outcome, runtime);
    }
    build_session_preamble_within(root, session_id, handoff_outcome, runtime, budget_bytes)
}

// ───────────────────────── handoff adoption ────────────────────────────────

/// fsh-10 (D1, D4) — the ONLY place a planned-next handoff is ever adopted.
/// buildSessionPreamble stays a PURE renderer (PURITY PIN, panel W2); the
/// mutation lives here.
pub(crate) fn handoff_outcome_for(
    ctx: &HookContext,
    root: &Path,
    event_source: &str,
    session_id: &str,
) -> Option<HandoffOutcome> {
    let handoff = read_handoff(root)?;
    if !matches!(handoff.get("kind"), Some(Value::String(k)) if k == "planned-next") {
        return None;
    }
    if !ADOPT_SOURCES.contains(&event_source) {
        let shown = if event_source.is_empty() { "unknown" } else { event_source };
        return Some(HandoffOutcome {
            ok: false,
            code: Some("WRONG_SOURCE".to_string()),
            reason: Some(format!(
                "a planned-next handoff never auto-adopts on source \"{shown}\" — only \"clear\"/\"startup\" qualify (D1)."
            )),
            next_cell: None,
        });
    }
    // A "startup" whose handoff was written by the acting session is ALSO
    // refused without adopting: that is not a fresh-session boundary, just the
    // same session starting up again.
    if event_source == "startup"
        && handoff.get("writer_session") == Some(&Value::String(session_id.to_string()))
    {
        return Some(HandoffOutcome {
            ok: false,
            code: Some("SAME_SESSION_STARTUP".to_string()),
            reason: Some(
                "the acting session is the same session that wrote this handoff — not a fresh-session boundary, never self-adopted."
                    .to_string(),
            ),
            next_cell: None,
        });
    }
    match adopt_handoff(root, session_id) {
        Ok(outcome) => Some(outcome),
        // fail-open: an adoption crash never blocks the preamble; render as if
        // adoption were never attempted (today's wait block).
        Err(message) => {
            log_crash(Some(root), HOOK_NAME, &message, ctx.source);
            None
        }
    }
}

/// state.mjs adoptHandoff(root, sessionId) — clear-after-adopt with idempotent
/// recovery. `Err` is the throw the .mjs's own catch would logCrash.
fn adopt_handoff(root: &Path, session_id: &str) -> Result<HandoffOutcome, String> {
    let refusal = |code: &str, reason: String| HandoffOutcome {
        ok: false,
        code: Some(code.to_string()),
        reason: Some(reason),
        next_cell: None,
    };
    let Some(handoff) = read_handoff(root) else {
        return Ok(refusal("NO_HANDOFF", "no .bee/HANDOFF.json to adopt.".to_string()));
    };
    let kind = match handoff.get("kind") {
        Some(Value::String(k)) => k.clone(),
        _ => "undefined".to_string(),
    };
    if kind != "planned-next" {
        return Ok(refusal(
            "NOT_PLANNED_NEXT",
            format!(
                "handoff kind \"{kind}\" is not \"planned-next\" — a pause handoff is never adopted, it must be surfaced and WAITED on (D1)."
            ),
        ));
    }
    let next_cell = match handoff.get("next_cell") {
        Some(Value::String(s)) => s.trim().to_string(),
        _ => String::new(),
    };
    if next_cell.is_empty() {
        return Ok(refusal(
            "MALFORMED",
            "planned-next handoff has no next_cell to adopt.".to_string(),
        ));
    }

    let control = control_root_for(root);
    match adopt_claim(&control, &next_cell, session_id) {
        // adoptClaim's own typed failure (GATE_HELD / NOT_FOUND) — propagated
        // as-is; neither the claim nor the handoff has been touched. The Rust
        // port carries the reason but not the code, so the code is recovered
        // from the one sentence each refusal owns (only `reason` renders).
        Ok(AdoptOutcome::Fail { reason }) => {
            let code = if reason.contains("gated by another in-flight") {
                "GATE_HELD"
            } else {
                "NOT_FOUND"
            };
            Ok(refusal(code, reason))
        }
        Ok(AdoptOutcome::Adopted { .. }) => {
            let _ = std::fs::remove_file(root.join(".bee").join("HANDOFF.json")); // rmSync force
            Ok(HandoffOutcome {
                ok: true,
                code: None,
                reason: None,
                next_cell: Some(next_cell),
            })
        }
        Err(_) => Err(format!(
            "adoptHandoff: adopting claim \"{next_cell}\" for session \"{session_id}\" failed."
        )),
    }
}

// ───────────────── session registration (msn-19, D2/D3) ────────────────────

/// state.mjs resolveContext's slice this hook and hooks/compaction.rs consume.
pub(crate) struct BeeContext {
    pub(crate) control_root: Option<PathBuf>,
    pub(crate) workspace_root: Option<PathBuf>,
    pub(crate) workspace_id: Option<String>,
    pub(crate) worktree_id: Option<String>,
}

/// state.mjs resolveContext(cwd), reusing crate::roots's resolveRootsCore
/// port. `Err` is the WorktreeLinkInvalidError the .mjs throws.
///
/// workspaceId follows worktree-store.mjs decideWorktreeStore: a linked-valid
/// worktree whose git-verified id is GRANTED in the main store carries its own
/// id, everything else is "main". Grants are already applied by
/// resolveRootsCore (storeRoot === workRoot exactly when granted).
pub(crate) fn resolve_context(cwd: &Path) -> Result<BeeContext, String> {
    match resolve_roots_core(cwd) {
        Resolution::Unresolved => Ok(BeeContext {
            control_root: None,
            workspace_root: None,
            workspace_id: None,
            worktree_id: None,
        }),
        Resolution::Ordinary { work_root, .. } => Ok(BeeContext {
            control_root: Some(work_root.clone()),
            workspace_root: Some(work_root),
            workspace_id: Some("main".to_string()),
            worktree_id: None,
        }),
        Resolution::LinkedValid { store_root, work_root, id, main_root } => {
            let granted = store_root == work_root;
            Ok(BeeContext {
                control_root: Some(main_root),
                workspace_root: Some(work_root),
                workspace_id: Some(if granted { id.clone() } else { "main".to_string() }),
                worktree_id: Some(id),
            })
        }
        Resolution::LinkInvalid { message } => Err(format!("WorktreeLinkInvalidError: {message}")),
    }
}

/// state.mjs controlRootFor(root) — resolveContext(root).controlRoot ?? root.
///
/// DIVERGENCE, named: Node's controlRootFor THROWS on a broken worktree link
/// and every caller in compaction.mjs catches that into "no record". Here the
/// throw resolves to `root` itself instead, which is the same fallback an
/// unresolvable context takes — the fail-open direction, and never a read of
/// somebody else's store.
pub(crate) fn control_root_for(root: &Path) -> PathBuf {
    match resolve_context(root) {
        Ok(ctx) => ctx.control_root.unwrap_or_else(|| root.to_path_buf()),
        Err(_) => root.to_path_buf(),
    }
}

/// The whole registration block, FAIL-OPEN end to end (the .mjs's outer
/// try/catch): every failure logs a crash to .bee/logs/hooks.jsonl and the
/// preamble still renders.
///
/// `event_source` (D4, bh-4) is this SessionStart's own `source` — it gets
/// stamped onto the session record (field `source`) so a later, unrelated
/// call site (`bee state handoff adopt`, in workflow_store::handoff) can read
/// back whether the calling session most recently started from a fresh
/// boundary or from a mid-work resume/compact, without this hook's own
/// in-memory ADOPT_SOURCES check being in scope there.
fn register_acting_session(
    ctx: &HookContext,
    root: &Path,
    session_id: &str,
    event_source: &str,
    role: SessionRole,
    hub: &str,
) {
    let context = match resolve_context(root) {
        Ok(context) => context,
        Err(message) => {
            log_crash(Some(root), HOOK_NAME, &message, ctx.source);
            return;
        }
    };
    // msn-19 (D2/D3): sessions/claims are control-plane — resolveContext gives
    // BOTH the re-root target and the workspaceId to stamp onto the record,
    // from one git-worktree classification. An unresolvable context falls back
    // to `root` itself and a null workspaceId, never a throw.
    let session_root = context.control_root.clone().unwrap_or_else(|| root.to_path_buf());
    // hardening-1-7-10 D5 (Codex session bridge): persist the real hook
    // payload's transcript_path onto the session record at creation time, so
    // recovery can resolve THIS session's transcript from the stored path
    // instead of guessing via Claude's encoded-layout math.
    let transcript_path = match ctx.payload.get("transcript_path") {
        Some(Value::String(s)) => Some(s.as_str()),
        _ => None,
    };
    let note_scope =
        crate::hooks::write_guard::memory_scope(&[ctx.cwd.as_path(), root, session_root.as_path()]);
    match create_session(
        &session_root,
        session_id,
        transcript_path,
        context.workspace_id.as_deref(),
        event_source,
        &note_scope,
        role,
        hub,
    ) {
        Err(message) => {
            log_crash(Some(root), HOOK_NAME, &message, ctx.source);
            return;
        }
        Ok(true) => {}
        Ok(false) => {
            if let Err(message) = heartbeat_session(&session_root, session_id, event_source, role, hub) {
                log_crash(Some(root), HOOK_NAME, &message, ctx.source);
                return;
            }
        }
    }
    // msn-19: "Main checkout auto-registered lazily (first touch)" — this hook
    // is the natural first-touch point for BOTH the main checkout and a linked
    // worktree (a worktree created via createFeatureWorktree already
    // registered itself; this call is then an idempotent no-op).
    // Best-effort: never blocks the preamble.
    if let Some(workspace_id) = &context.workspace_id {
        let workspace_root =
            context.workspace_root.clone().unwrap_or_else(|| root.to_path_buf());
        let spec = RegisterSpec {
            id: workspace_id,
            kind: if context.worktree_id.is_some() { "worktree" } else { "main" },
            root: &workspace_root.to_string_lossy(),
            branch: None,
            base_sha: None,
        };
        if register_workspace(&session_root, spec, &now_iso()).is_err() {
            log_crash(
                Some(root),
                HOOK_NAME,
                &format!("registerWorkspace(\"{workspace_id}\") failed."),
                ctx.source,
            );
        }
    }
}

/// claims.mjs createSession(root, {id, transcript_path, workspace_id}).
/// `Ok(true)` = created, `Ok(false)` = SESSION_EXISTS (the typed failure the
/// caller answers with a heartbeat), `Err` = the throw.
fn create_session(
    root: &Path,
    id: &str,
    transcript_path: Option<&str>,
    workspace_id: Option<&str>,
    source: &str,
    note_scope: &[String],
    role: SessionRole,
    hub: &str,
) -> Result<bool, String> {
    // requireId(id, 'session id')
    if id.trim().is_empty() {
        return Err("session id is required.".to_string());
    }
    if !well_formed_id(id) {
        return Err("session id must be a plain id (no path separators).".to_string());
    }
    let session_id = id.trim();
    let dir = root.join(".bee").join("sessions");
    std::fs::create_dir_all(&dir).map_err(|e| format!("ensureDir({}): {e}", dir.display()))?;

    let now = now_iso();
    let mut session = Map::new();
    session.insert("id".into(), Value::String(session_id.to_string()));
    session.insert("started_at".into(), Value::String(now.clone()));
    session.insert("last_heartbeat".into(), Value::String(now));
    // Both optional and OMITTED when absent/blank — "never write a placeholder".
    if let Some(path) = transcript_path.map(str::trim).filter(|s| !s.is_empty()) {
        session.insert("transcript_path".into(), Value::String(path.to_string()));
    }
    if let Some(workspace) = workspace_id.map(str::trim).filter(|s| !s.is_empty()) {
        session.insert("workspace_id".into(), Value::String(workspace.to_string()));
    }
    // D4 (bh-4): the start source, so `bee state handoff adopt` can later
    // tell a fresh-session boundary from a mid-work resume/compact.
    let source_trimmed = source.trim();
    if !source_trimmed.is_empty() {
        session.insert("source".into(), Value::String(source_trimmed.to_string()));
    }

    session.insert("role".into(), Value::String(role.as_str().to_string()));
    if !hub.is_empty() {
        session.insert("hub".into(), Value::String(hub.to_string()));
    }

    if let Some(home) = crate::hooks::activity::snapshot_home() {
        session.insert(
            "memory_notes_snapshot".into(),
            crate::hooks::activity::snapshot_value(&crate::hooks::write_guard::memory_note_snapshot(&home, note_scope)),
        );
    }

    let file = dir.join(format!("{session_id}.json"));
    let body = format!("{}\n", crate::jsjson::stringify_pretty(&Value::Object(session)));
    match std::fs::OpenOptions::new().write(true).create_new(true).open(&file) {
        Ok(mut handle) => {
            use std::io::Write;
            handle
                .write_all(body.as_bytes())
                .map_err(|e| format!("createSession write {}: {e}", file.display()))?;
            Ok(true)
        }
        // flag 'wx': EEXIST is the typed SESSION_EXISTS failure, not a throw.
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
        Err(e) => Err(format!("createSession open {}: {e}", file.display())),
    }
}

/// claims.mjs heartbeatSession — the write is gated by the same bounded
/// `sessions` store lock the sweeper holds (15 attempts, 20ms apart, NEVER an
/// unbounded wait). LOCK_BUSY and SESSION_MISSING are typed RESULTS, not
/// throws, so both read as Ok here; only a real write failure is an error.
fn heartbeat_session(
    control_root: &Path,
    session_id: &str,
    source: &str,
    role: SessionRole,
    hub: &str,
) -> Result<(), String> {
    const ATTEMPTS: u32 = 15;
    const DELAY_MS: u64 = 20;
    let mut acquired = None;
    for attempt in 0..ATTEMPTS {
        match crate::lock::acquire_store_lock_once(control_root, "sessions") {
            crate::lock::AcquireOnce::Acquired(guard) => {
                acquired = Some(guard);
                break;
            }
            crate::lock::AcquireOnce::Busy { .. } => {
                if attempt + 1 < ATTEMPTS {
                    std::thread::sleep(std::time::Duration::from_millis(DELAY_MS));
                }
            }
        }
    }
    let Some(mut guard) = acquired else {
        return Ok(()); // LOCK_BUSY: a typed refusal, never a throw
    };
    let result = (|| -> Result<(), String> {
        // D10a: the read lives INSIDE the lock.
        let Some(mut session) = read_session_record(control_root, session_id) else {
            return Ok(()); // SESSION_MISSING: a typed refusal
        };
        if session.get("id") != Some(&Value::String(session_id.trim().to_string())) {
            return Ok(());
        }
        session.insert("last_heartbeat".into(), Value::String(now_iso()));
        // ser-3: a SessionStart for an id whose record already exists (the
        // SESSION_EXISTS branch that routes here instead of create_session)
        // is at least as strong a re-engage signal as a UserPromptSubmit —
        // clear any dead/closed/released mark left over from a crash, a
        // clean SessionEnd, or an explicit `state session release`, so a
        // resumed session id never comes back reading as still ended.
        let status = session.get("status").and_then(Value::as_str);
        if status == Some("dead") || status == Some("closed") {
            session.remove("status");
            session.remove("dead_at");
            session.remove("closed_at");
            session.remove("released");
            session.insert("revived_at".into(), Value::String(now_iso()));
        }
        // D4 (bh-4): restamp `source` on every SessionStart, not only at
        // creation — a session that started fresh and later mid-work-
        // compacts must be readable as "no longer at a fresh boundary". A
        // blank/absent source on THIS call never clobbers a previously
        // known value (same "never write a placeholder" rule create_session
        // follows).
        let source_trimmed = source.trim();
        if !source_trimmed.is_empty() {
            session.insert("source".into(), Value::String(source_trimmed.to_string()));
        }
        session.insert("role".into(), Value::String(role.as_str().to_string()));
        if hub.is_empty() {
            session.remove("hub");
        } else {
            session.insert("hub".into(), Value::String(hub.to_string()));
        }
        let file = control_root
            .join(".bee")
            .join("sessions")
            .join(format!("{}.json", session_id.trim()));
        crate::fsutil::write_json_atomic(&file, &Value::Object(session))
            .map_err(|e| format!("heartbeatSession write {}: {e}", file.display()))
    })();
    guard.release();
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A repo where bee IS installed — the marker the activation gate reads.
    fn vendored_repo(dir: &Path) {
        std::fs::create_dir_all(dir.join(".bee")).unwrap();
        std::fs::create_dir_all(dir.join(".git")).unwrap();
        std::fs::write(dir.join(".bee").join("onboarding.json"), "{}\n").unwrap();
    }

    fn payload_for(dir: &Path) -> String {
        payload_with(dir, "startup", Some("s1"))
    }

    fn payload_with(dir: &Path, source: &str, session: Option<&str>) -> String {
        let mut m = serde_json::Map::new();
        m.insert("hook_event_name".into(), json!("SessionStart"));
        m.insert("source".into(), json!(source));
        m.insert("cwd".into(), json!(dir.to_string_lossy()));
        if let Some(s) = session {
            m.insert("session_id".into(), json!(s));
        }
        Value::Object(m).to_string()
    }

    fn hook_ctx(dir: &Path) -> HookContext {
        read_hook_context(HOOK_NAME, &[], &payload_for(dir))
    }

    fn write_handoff(dir: &Path, record: Value) {
        std::fs::create_dir_all(dir.join(".bee")).unwrap();
        std::fs::write(
            dir.join(".bee").join("HANDOFF.json"),
            serde_json::to_string(&record).unwrap(),
        )
        .unwrap();
    }

    fn write_intent(dir: &Path, key: &str, request: &str) {
        let intent = dir.join(".bee").join("intent");
        std::fs::create_dir_all(&intent).unwrap();
        std::fs::write(
            intent.join(format!("{key}.json")),
            serde_json::to_string(&json!({ "request": request, "acceptance": "done" })).unwrap(),
        )
        .unwrap();
    }

    #[test]
    fn a_thin_peer_boot_registers_no_session() {
        let _guard = crate::hooks::herding_env_lock();
        let _env = crate::hooks::tests::MarkerEnv::set(Some("1"));
        let tmp = tempfile::tempdir().unwrap();
        crate::hooks::tests::thin_repo(tmp.path(), Some(true));
        let outcome = run(&[], &payload_for(tmp.path()));
        assert!(matches!(outcome, Outcome::Done(_)));
        assert!(!tmp.path().join(".bee").join("sessions").exists(), "a herded pane is not a live session");
    }

    #[test]
    fn thin_peer_boot_is_on_by_default_and_off_for_an_explicit_false() {
        let _guard = crate::hooks::herding_env_lock();
        for (switch, registers) in [(None, false), (Some(false), true)] {
            let _env = crate::hooks::tests::MarkerEnv::set(Some("1"));
            let tmp = tempfile::tempdir().unwrap();
            vendored_repo(tmp.path());
            if let Some(on) = switch {
                std::fs::write(
                    tmp.path().join(".bee").join("config.json"),
                    json!({"dispatch": {"thin_peer_boot": on}}).to_string(),
                )
                .unwrap();
            }
            let outcome = run(&[], &payload_for(tmp.path()));
            assert!(matches!(outcome, Outcome::Done(_)));
            assert_eq!(tmp.path().join(".bee").join("sessions").exists(), registers, "{switch:?}");
        }
    }

    #[test]
    fn an_explicit_false_in_the_main_config_local_keeps_a_linked_worktree_session_registered() {
        let _guard = crate::hooks::herding_env_lock();
        let _env = crate::hooks::tests::MarkerEnv::set(Some("1"));
        let repo = crate::hooks::tests::linked_repo();
        std::fs::write(
            repo.main.join(".bee").join("config.local.json"),
            json!({"dispatch": {"thin_peer_boot": false}}).to_string(),
        )
        .unwrap();
        let outcome = run(&[], &payload_for(&repo.work));
        assert!(matches!(outcome, Outcome::Done(_)));
        assert!(repo.main.join(".bee").join("sessions").join("s1.json").is_file());
    }

    #[test]
    fn missing_vendored_lib_exits_zero_natively() {
        let _env = crate::hooks::UnherdedEnv::new();
        // Root resolves (a .git dir) but the vendored state.mjs is absent —
        // the presence-gate arm.
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join(".git")).unwrap();
        let outcome = run(&[], &payload_for(tmp.path()));
        assert!(matches!(outcome, Outcome::Done(_)));
        assert!(!tmp.path().join(".bee").join("sessions").exists(), "nothing ran");
    }

    #[test]
    fn disabled_hook_exits_zero_natively() {
        let _env = crate::hooks::UnherdedEnv::new();
        let tmp = tempfile::tempdir().unwrap();
        vendored_repo(tmp.path());
        std::fs::write(
            tmp.path().join(".bee").join("config.json"),
            r#"{"hooks":{"session-init":false}}"#,
        )
        .unwrap();
        let outcome = run(&[], &payload_for(tmp.path()));
        assert!(matches!(outcome, Outcome::Done(_)));
        assert!(
            !tmp.path().join(".bee").join("sessions").exists(),
            "a disabled hook registers nothing"
        );
    }

    /// Was `enabled_hook_delegates_to_node`. There is no Node to delegate to:
    /// the enabled hook now runs its whole path natively and exits 0. The
    /// observable proof that it went native rather than short-circuiting is
    /// the session record it registers.
    #[test]
    fn enabled_hook_runs_natively_and_exits_zero() {
        let _env = crate::hooks::UnherdedEnv::new();
        let tmp = tempfile::tempdir().unwrap();
        vendored_repo(tmp.path());
        let outcome = run(&[], &payload_for(tmp.path()));
        assert!(matches!(outcome, Outcome::Done(_)));
        let record = tmp.path().join(".bee").join("sessions").join("s1.json");
        assert!(record.is_file(), "the acting session must be registered natively");
        let stored: Value = serde_json::from_str(&std::fs::read_to_string(&record).unwrap()).unwrap();
        assert_eq!(stored["id"], json!("s1"));
        assert_eq!(stored["workspace_id"], json!("main"));
        assert!(stored["started_at"].is_string());
        // A second run finds the record and heartbeats instead of failing:
        // createSession's SESSION_EXISTS is a typed result, never a throw.
        assert!(matches!(run(&[], &payload_for(tmp.path())), Outcome::Done(_)));
        let after: Value = serde_json::from_str(&std::fs::read_to_string(&record).unwrap()).unwrap();
        assert_eq!(after["started_at"], stored["started_at"], "never recreated");
        assert!(after["last_heartbeat"].is_string());
    }

    /// Was `corrupt_config_delegates_to_node`. Node's readJson warned and
    /// returned the fallback; so does this, and the hook still runs.
    #[test]
    fn corrupt_config_runs_fail_open_and_warns() {
        let _env = crate::hooks::UnherdedEnv::new();
        let tmp = tempfile::tempdir().unwrap();
        vendored_repo(tmp.path());
        std::fs::write(tmp.path().join(".bee").join("config.json"), "{broken").unwrap();
        // A corrupt config reads as `{}`, so the hook stays ENABLED…
        assert!(hook_enabled_failopen(tmp.path()));
        // …and the whole invocation still completes and exits 0.
        let outcome = run(&[], &payload_for(tmp.path()));
        assert!(matches!(outcome, Outcome::Done(_)));
        assert!(tmp.path().join(".bee").join("sessions").join("s1.json").is_file());
    }

    #[test]
    fn the_emitted_block_never_names_the_node_runtime() {
        let tmp = tempfile::tempdir().unwrap();
        vendored_repo(tmp.path());
        write_intent(tmp.path(), "default", "ship the port");
        for source in ["startup", "resume", "clear", "compact"] {
            let text = compose_output(tmp.path(), source, Some("s1"), None);
            assert!(!text.contains(".mjs"), "source={source} leaked the Node runtime: {text}");
        }
    }

    // ── the three handoff-adoption arms ────────────────────────────────────

    #[test]
    fn a_non_adopting_source_is_refused_wrong_source() {
        let tmp = tempfile::tempdir().unwrap();
        vendored_repo(tmp.path());
        write_handoff(
            tmp.path(),
            json!({"kind": "planned-next", "writer_session": "other", "next_cell": "c1"}),
        );
        let ctx = hook_ctx(tmp.path());
        for source in ["compact", "resume", ""] {
            let outcome = handoff_outcome_for(&ctx, tmp.path(), source, "s1").unwrap();
            assert!(!outcome.ok);
            assert_eq!(outcome.code.as_deref(), Some("WRONG_SOURCE"));
            let shown = if source.is_empty() { "unknown" } else { source };
            assert_eq!(
                outcome.reason.as_deref(),
                Some(
                    format!(
                        "a planned-next handoff never auto-adopts on source \"{shown}\" — only \"clear\"/\"startup\" qualify (D1)."
                    )
                    .as_str()
                )
            );
        }
        // Nothing was adopted: the handoff is still on disk.
        assert!(tmp.path().join(".bee").join("HANDOFF.json").is_file());
    }

    #[test]
    fn a_startup_by_the_writing_session_is_refused_same_session_startup() {
        let tmp = tempfile::tempdir().unwrap();
        vendored_repo(tmp.path());
        write_handoff(
            tmp.path(),
            json!({"kind": "planned-next", "writer_session": "s1", "next_cell": "c1"}),
        );
        let ctx = hook_ctx(tmp.path());
        let outcome = handoff_outcome_for(&ctx, tmp.path(), "startup", "s1").unwrap();
        assert!(!outcome.ok);
        assert_eq!(outcome.code.as_deref(), Some("SAME_SESSION_STARTUP"));
        assert_eq!(
            outcome.reason.as_deref(),
            Some("the acting session is the same session that wrote this handoff — not a fresh-session boundary, never self-adopted.")
        );
        assert!(tmp.path().join(".bee").join("HANDOFF.json").is_file());
    }

    #[test]
    fn a_fresh_boundary_adopts_the_carried_claim_and_clears_the_handoff() {
        let tmp = tempfile::tempdir().unwrap();
        vendored_repo(tmp.path());
        let claims = tmp.path().join(".bee").join("claims");
        std::fs::create_dir_all(&claims).unwrap();
        std::fs::write(
            claims.join("c1.json"),
            serde_json::to_string(&json!({"cell": "c1", "session": "writer"})).unwrap(),
        )
        .unwrap();
        write_handoff(
            tmp.path(),
            json!({"kind": "planned-next", "writer_session": "writer", "next_cell": "c1"}),
        );
        let ctx = hook_ctx(tmp.path());
        let outcome = handoff_outcome_for(&ctx, tmp.path(), "clear", "s1").unwrap();
        assert!(outcome.ok, "a clear IS a fresh-session boundary");
        assert_eq!(outcome.next_cell.as_deref(), Some("c1"));
        let claim: Value =
            serde_json::from_str(&std::fs::read_to_string(claims.join("c1.json")).unwrap()).unwrap();
        assert_eq!(claim["session"], json!("s1"));
        assert_eq!(claim["adopted_from"], json!("writer"));
        assert!(
            !tmp.path().join(".bee").join("HANDOFF.json").exists(),
            "adoption clears the handoff"
        );
    }

    #[test]
    fn a_pause_handoff_never_produces_an_outcome_at_all() {
        let tmp = tempfile::tempdir().unwrap();
        vendored_repo(tmp.path());
        write_handoff(tmp.path(), json!({"kind": "pause", "next_action": "ask the human"}));
        let ctx = hook_ctx(tmp.path());
        for source in ["startup", "clear", "compact", "resume"] {
            assert!(
                handoff_outcome_for(&ctx, tmp.path(), source, "s1").is_none(),
                "source={source}"
            );
        }
    }

    // ── body selection + the anchor lead ───────────────────────────────────

    #[test]
    fn compact_renders_the_capsule_and_appends_the_resume_record() {
        let tmp = tempfile::tempdir().unwrap();
        vendored_repo(tmp.path());
        let body = compose_output(tmp.path(), "compact", Some("s1"), None);
        assert!(body.contains("compact capsule (source=compact)"), "{body}");
        let log = tmp.path().join(".bee").join("logs").join("compaction.jsonl");
        let rows = std::fs::read_to_string(&log).unwrap();
        let record: Value = serde_json::from_str(rows.trim()).unwrap();
        assert_eq!(record["event"], json!("resume"));
        assert_eq!(record["session"], json!("s1"));
    }

    #[test]
    fn startup_renders_the_full_preamble_and_writes_no_compaction_record() {
        let tmp = tempfile::tempdir().unwrap();
        vendored_repo(tmp.path());
        let body = compose_output(tmp.path(), "startup", Some("s1"), None);
        assert!(
            !body.contains("compact capsule (source=compact)"),
            "startup keeps the full preamble: {body}"
        );
        assert!(
            !tmp.path().join(".bee").join("logs").join("compaction.jsonl").exists(),
            "only source=compact appends the resume half of the record"
        );
        // `resume` is deliberately NOT the capsule source either (D6/D8).
        let resumed = compose_output(tmp.path(), "resume", Some("s1"), None);
        assert!(!resumed.contains("compact capsule (source=compact)"), "{resumed}");
    }

    #[test]
    fn the_anchor_leads_on_compact_and_resume_and_on_nothing_else() {
        let tmp = tempfile::tempdir().unwrap();
        vendored_repo(tmp.path());
        write_intent(tmp.path(), "default", "port the hook to Rust");
        for source in ["compact", "resume"] {
            let lead = intent_lead_block(tmp.path(), source, Some("s1"));
            assert!(lead.starts_with("## INTENT ANCHOR"), "source={source}: {lead}");
            assert!(lead.contains("port the hook to Rust"), "source={source}");
            let out = compose_output(tmp.path(), source, Some("s1"), None);
            assert!(out.starts_with(&lead), "the anchor LEADS on source={source}");
            assert!(out[lead.len()..].starts_with("\n\n"), "one blank line after the anchor");
        }
        for source in ["startup", "clear", ""] {
            assert_eq!(
                intent_lead_block(tmp.path(), source, Some("s1")),
                "",
                "source={source} must not lead with the anchor"
            );
        }
    }

    #[test]
    fn a_missing_or_corrupt_anchor_leads_with_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        vendored_repo(tmp.path());
        assert_eq!(intent_lead_block(tmp.path(), "compact", Some("s1")), "");
        let intent = tmp.path().join(".bee").join("intent");
        std::fs::create_dir_all(&intent).unwrap();
        std::fs::write(intent.join("default.json"), "{broken").unwrap();
        assert_eq!(
            intent_lead_block(tmp.path(), "compact", Some("s1")),
            "",
            "a corrupt anchor is fail-open, never a failed session"
        );
    }

    // ── D4 source persistence (bh-4): session-init stamps `source` so a
    // fresh-session-boundary check (workflow_store::handoff) can read it back
    // later, from a completely different call site (`bee state handoff
    // adopt`). ─────────────────────────────────────────────────────────────

    #[test]
    fn the_session_record_persists_the_start_source_and_restamps_on_a_later_heartbeat() {
        let _env = crate::hooks::UnherdedEnv::new();
        let tmp = tempfile::tempdir().unwrap();
        vendored_repo(tmp.path());
        let record = tmp.path().join(".bee").join("sessions").join("s1.json");

        let outcome = run(&[], &payload_with(tmp.path(), "startup", Some("s1")));
        assert!(matches!(outcome, Outcome::Done(_)));
        let stored: Value = serde_json::from_str(&std::fs::read_to_string(&record).unwrap()).unwrap();
        assert_eq!(stored["source"], json!("startup"));

        // The SAME session later mid-work-compacts: the record's `source`
        // restamps to "compact" so a fresh-boundary check downstream sees the
        // session is no longer at a fresh boundary (D4).
        let outcome = run(&[], &payload_with(tmp.path(), "compact", Some("s1")));
        assert!(matches!(outcome, Outcome::Done(_)));
        let after: Value = serde_json::from_str(&std::fs::read_to_string(&record).unwrap()).unwrap();
        assert_eq!(after["source"], json!("compact"), "the heartbeat restamps source");
        assert_eq!(after["started_at"], stored["started_at"], "creation fields never move");
    }

    #[test]
    fn a_session_record_omits_source_when_the_payload_carries_none() {
        let _env = crate::hooks::UnherdedEnv::new();
        let tmp = tempfile::tempdir().unwrap();
        vendored_repo(tmp.path());
        let payload = payload_with(tmp.path(), "", Some("s1"));
        let outcome = run(&[], &payload);
        assert!(matches!(outcome, Outcome::Done(_)));
        let record = tmp.path().join(".bee").join("sessions").join("s1.json");
        let stored: Value = serde_json::from_str(&std::fs::read_to_string(&record).unwrap()).unwrap();
        assert!(stored.get("source").is_none(), "never write a placeholder source");
    }

    #[test]
    fn an_empty_source_heartbeat_leaves_a_previously_stamped_source_untouched() {
        let _env = crate::hooks::UnherdedEnv::new();
        let tmp = tempfile::tempdir().unwrap();
        vendored_repo(tmp.path());
        let record = tmp.path().join(".bee").join("sessions").join("s1.json");
        assert!(matches!(
            run(&[], &payload_with(tmp.path(), "startup", Some("s1"))),
            Outcome::Done(_)
        ));
        // A second call for the same session with no `source` in the payload
        // must not clobber the known value with blank/absent.
        assert!(matches!(
            run(&[], &payload_with(tmp.path(), "", Some("s1"))),
            Outcome::Done(_)
        ));
        let after: Value = serde_json::from_str(&std::fs::read_to_string(&record).unwrap()).unwrap();
        assert_eq!(after["source"], json!("startup"));
    }

    #[test]
    fn an_ordinary_checkout_resolves_to_itself_with_the_main_workspace_id() {
        let tmp = tempfile::tempdir().unwrap();
        vendored_repo(tmp.path());
        let context = resolve_context(tmp.path()).unwrap();
        assert_eq!(context.workspace_id.as_deref(), Some("main"));
        assert!(context.worktree_id.is_none());
        assert_eq!(control_root_for(tmp.path()), context.control_root.unwrap());
    }

    #[test]
    fn normalize_dispatch_runtime_allows_known_and_falls_back_to_claude() {
        assert_eq!(normalize_dispatch_runtime(Some(&json!("pi"))), "pi");
        assert_eq!(normalize_dispatch_runtime(Some(&json!("codex"))), "codex");
        assert_eq!(normalize_dispatch_runtime(Some(&json!("claude"))), "claude");
        assert_eq!(normalize_dispatch_runtime(Some(&json!("  pi  "))), "pi");
        assert_eq!(normalize_dispatch_runtime(Some(&json!("unknown"))), "claude");
        assert_eq!(normalize_dispatch_runtime(Some(&json!(123))), "claude");
        assert_eq!(normalize_dispatch_runtime(Some(&json!(null))), "claude");
        assert_eq!(normalize_dispatch_runtime(None), "claude");
    }

    #[test]
    fn compose_output_with_runtime_propagates_selected_runtime() {
        let tmp = tempfile::tempdir().unwrap();
        vendored_repo(tmp.path());
        std::fs::write(
            tmp.path().join(".bee").join("config.json"),
            json!({
                "team": {
                    "pi": {"generation": {"kind": "herding", "agent": "pi-agent"}},
                    "codex": {"generation": {"model": "gpt-5.6"}},
                    "claude": {"generation": {"model": "sonnet"}}
                }
            }).to_string(),
        ).unwrap();

        // Normal preamble with runtime pi
        let out_pi = compose_output_with_runtime(tmp.path(), "startup", Some("s1"), None, "pi");
        assert!(out_pi.contains("--runtime pi"), "{out_pi}");
        assert!(out_pi.contains("team.pi"), "{out_pi}");

        // Compact capsule with runtime pi
        let out_pi_compact = compose_output_with_runtime(tmp.path(), "compact", Some("s1"), None, "pi");
        assert!(out_pi_compact.contains("--runtime pi"), "{out_pi_compact}");
        assert!(out_pi_compact.contains("team.pi"), "{out_pi_compact}");

        // Normal preamble with runtime codex
        let out_codex = compose_output_with_runtime(tmp.path(), "startup", Some("s1"), None, "codex");
        assert!(out_codex.contains("--runtime codex"), "{out_codex}");

        // Fallback with unknown runtime
        let out_unknown = compose_output_with_runtime(tmp.path(), "startup", Some("s1"), None, "unknown");
        assert!(out_unknown.contains("--runtime claude"), "{out_unknown}");
    }

    fn contract(belt: &str, version: u32) -> Map<String, Value> {
        json!({ "belt_contract": { "belt": belt, "version": version } }).as_object().unwrap().clone()
    }

    #[test]
    fn a_belt_on_the_binary_contract_says_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(belt_contract_line(tmp.path(), &contract("pi", crate::doctor::BELT_CONTRACT)), None);
    }

    #[test]
    fn an_older_belt_is_told_to_onboard() {
        let tmp = tempfile::tempdir().unwrap();
        let line = belt_contract_line(tmp.path(), &contract("pi", crate::doctor::BELT_CONTRACT - 1)).unwrap();
        assert!(line.starts_with(BELT_CONTRACT_LEAD), "{line}");
        assert!(line.contains("pi belt") && line.contains("bee onboard --apply"), "{line}");
        assert!(!line.contains('\n'), "{line}");
    }

    #[test]
    fn an_older_binary_is_told_the_binary_freshness_remedy() {
        let tmp = tempfile::tempdir().unwrap();
        let line =
            belt_contract_line(tmp.path(), &contract("opencode", crate::doctor::BELT_CONTRACT + 1)).unwrap();
        assert!(line.starts_with(BELT_CONTRACT_LEAD), "{line}");
        assert!(line.contains("opencode belt") && line.contains("installer"), "{line}");
        assert!(!line.contains("onboard"), "{line}");
    }

    #[test]
    fn an_absent_or_malformed_contract_is_silent() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(belt_contract_line(tmp.path(), &Map::new()), None);
        let bad = json!({ "belt_contract": "pi" }).as_object().unwrap().clone();
        assert_eq!(belt_contract_line(tmp.path(), &bad), None);
    }

    const THIN_PEER_HOOK_CHILD: &str = "hooks::session_init::tests::thin_peer_hook_child_runs_the_session_init_hook";
    const THIN_PEER_ROOT_ENV: &str = "BEE_TEST_THIN_PEER_ROOT";

    #[test]
    #[ignore = "child process of the_session_init_hook_tells_a_herded_peer_to_read_agents_md_and_still_forbids_claude_md_and_leader_md"]
    fn thin_peer_hook_child_runs_the_session_init_hook() {
        let root = PathBuf::from(std::env::var_os(THIN_PEER_ROOT_ENV).expect("the parent names the repo"));
        let outcome = run(&[], &payload_for(&root));
        assert!(matches!(outcome, Outcome::Done(_)));
    }

    #[test]
    fn the_session_init_hook_tells_a_herded_peer_to_read_agents_md_and_still_forbids_claude_md_and_leader_md() {
        let tmp = tempfile::tempdir().unwrap();
        crate::hooks::tests::thin_repo(tmp.path(), None);
        let out = std::process::Command::new(std::env::current_exe().expect("test binary path"))
            .args(["--exact", THIN_PEER_HOOK_CHILD, "--ignored", "--test-threads", "1", "--nocapture"])
            .env("BEE_HERDING_WORKER", "1")
            .env(THIN_PEER_ROOT_ENV, tmp.path())
            .output()
            .expect("spawn the test binary");
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        assert!(out.status.success(), "child failed:\n{stdout}\n{}", String::from_utf8_lossy(&out.stderr));
        assert!(stdout.contains("1 passed"), "the child test did not run:\n{stdout}");
        assert!(stdout.contains("You are a bee peer."), "the hook printed no peer preamble:\n{stdout}");
        let read_line = stdout
            .lines()
            .find(|l| l.contains("Read AGENTS.md"))
            .unwrap_or_else(|| panic!("the preamble does not send the peer to AGENTS.md:\n{stdout}"));
        assert!(read_line.starts_with("- "), "{read_line}");
        let forbids: Vec<&str> =
            stdout.lines().filter(|l| l.contains("Do not read") || l.contains("Never read")).collect();
        assert!(forbids.iter().all(|l| !l.contains("AGENTS.md")), "{forbids:?}");
        let forbid = forbids
            .iter()
            .find(|l| l.contains("CLAUDE.md"))
            .unwrap_or_else(|| panic!("no line forbids CLAUDE.md:\n{stdout}"));
        assert!(forbid.contains(".bee/LEADER.md"), "{forbid}");
    }

    struct HomeRestore(Option<std::ffi::OsString>, Option<std::ffi::OsString>);

    impl Drop for HomeRestore {
        fn drop(&mut self) {
            match &self.0 {
                Some(v) => unsafe { std::env::set_var("HOME", v) },
                None => unsafe { std::env::remove_var("HOME") },
            }
            match &self.1 {
                Some(v) => unsafe { std::env::set_var("USERPROFILE", v) },
                None => unsafe { std::env::remove_var("USERPROFILE") },
            }
        }
    }

    #[test]
    fn memory_note_snapshot_is_stored_in_the_new_session_record_and_not_rewritten_on_a_heartbeat() {
        let _env = crate::hooks::UnherdedEnv::new();
        let home = tempfile::tempdir().unwrap();
        let prior_home = std::env::var_os("HOME");
        let prior_profile = std::env::var_os("USERPROFILE");
        unsafe {
            std::env::set_var("HOME", home.path());
            std::env::set_var("USERPROFILE", home.path());
        }
        let _restore = HomeRestore(prior_home, prior_profile);
        let tmp = tempfile::tempdir().unwrap();
        crate::hooks::adopt_root(tmp.path());
        let memory = home.path().join(".claude").join("projects").join(crate::hooks::own_key()).join("memory");
        std::fs::create_dir_all(&memory).unwrap();
        let kept = memory.join("kept.md");
        std::fs::write(&kept, "no pointer\n").unwrap();
        let nested = memory.join("topic");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(nested.join("deep.md"), "Home: x\n").unwrap();
        std::fs::write(memory.join("MEMORY.md"), "index\n").unwrap();
        vendored_repo(tmp.path());
        let record = tmp.path().join(".bee").join("sessions").join("s1.json");

        run(&[], &payload_with(tmp.path(), "startup", Some("s1")));
        let stored: Value = serde_json::from_str(&std::fs::read_to_string(&record).unwrap()).unwrap();
        let snap = stored["memory_notes_snapshot"].as_object().unwrap();
        assert_eq!(snap.len(), 2, "{snap:?}");
        assert!(snap.contains_key(kept.to_string_lossy().as_ref()));
        assert!(snap.contains_key(nested.join("deep.md").to_string_lossy().as_ref()));

        std::fs::write(memory.join("later.md"), "x\n").unwrap();
        run(&[], &payload_with(tmp.path(), "compact", Some("s1")));
        let after: Value = serde_json::from_str(&std::fs::read_to_string(&record).unwrap()).unwrap();
        assert_eq!(after["memory_notes_snapshot"], stored["memory_notes_snapshot"]);
    }

    fn memory_note_t12_old(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(86_400);
        std::fs::File::options().write(true).open(path).unwrap().set_modified(old).unwrap();
    }

    fn memory_note_t12_scan(repo: &Path, session: &str) -> String {
        let home = crate::hooks::activity::harness_home().unwrap();
        let since = crate::hooks::activity::session_start(repo, Some(session));
        let listed = crate::hooks::activity::named_notes(repo, Some(session));
        crate::hooks::activity::unhomed_note_reason(&home, since, repo, Some(session), &listed, &crate::hooks::every_project_key(&home)).unwrap_or_default()
    }

    #[test]
    fn memory_note_t12_session_start_snapshot_over_many_projects_lets_the_scan_name_only_what_changed() {
        let _env = crate::hooks::UnherdedEnv::new();
        let home = tempfile::tempdir().unwrap();
        let prior_home = std::env::var_os("HOME");
        let prior_profile = std::env::var_os("USERPROFILE");
        unsafe {
            std::env::set_var("HOME", home.path());
            std::env::set_var("USERPROFILE", home.path());
        }
        let _restore = HomeRestore(prior_home, prior_profile);
        let projects = home.path().join(".claude").join("projects");
        let many: Vec<String> = (0..12).map(|n| format!("-home-u-proj{n}")).collect();
        let scoped: Vec<&str> = many.iter().map(String::as_str).chain(["-home-u-late"]).collect();
        crate::hooks::scope_also(&scoped);
        for n in 0..12 {
            let memory = projects.join(format!("-home-u-proj{n}")).join("memory");
            memory_note_t12_old(&memory.join("old.md"), "no pointer\n");
            memory_note_t12_old(&memory.join("topic").join("deep.md"), "no pointer\n");
        }
        memory_note_t12_old(&home.path().join("stash").join("memory").join("late.md"), "no pointer\n");
        let tmp = tempfile::tempdir().unwrap();
        vendored_repo(tmp.path());
        run(&[], &payload_with(tmp.path(), "startup", Some("t12-many")));
        let record = tmp.path().join(".bee").join("sessions").join("t12-many.json");
        let stored: Value = serde_json::from_str(&std::fs::read_to_string(&record).unwrap()).unwrap();
        assert_eq!(stored["memory_notes_snapshot"].as_object().unwrap().len(), 24);

        assert_eq!(memory_note_t12_scan(tmp.path(), "t12-many"), "");
        let edited = projects.join("-home-u-proj7").join("memory").join("topic").join("deep.md");
        std::fs::write(&edited, "still no pointer\n").unwrap();
        memory_note_t12_old(&edited, "still no pointer\n");
        std::fs::rename(home.path().join("stash"), projects.join("-home-u-late")).unwrap();
        let out = memory_note_t12_scan(tmp.path(), "t12-many");
        let late = projects.join("-home-u-late").join("memory").join("late.md");
        assert!(out.contains(&edited.to_string_lossy().into_owned()), "{out}");
        assert!(out.contains(&late.to_string_lossy().into_owned()), "{out}");
        assert_eq!(out.matches(&format!("{0}memory{0}", std::path::MAIN_SEPARATOR)).count(), 2, "{out}");
    }

    #[test]
    fn memory_note_t12_a_session_started_before_any_projects_dir_names_notes_that_arrive_later() {
        let _env = crate::hooks::UnherdedEnv::new();
        let home = tempfile::tempdir().unwrap();
        let prior_home = std::env::var_os("HOME");
        let prior_profile = std::env::var_os("USERPROFILE");
        unsafe {
            std::env::set_var("HOME", home.path());
            std::env::set_var("USERPROFILE", home.path());
        }
        let _restore = HomeRestore(prior_home, prior_profile);
        let tmp = tempfile::tempdir().unwrap();
        vendored_repo(tmp.path());
        run(&[], &payload_with(tmp.path(), "startup", Some("t12-empty")));
        let record = tmp.path().join(".bee").join("sessions").join("t12-empty.json");
        let stored: Value = serde_json::from_str(&std::fs::read_to_string(&record).unwrap()).unwrap();
        assert_eq!(stored["memory_notes_snapshot"], serde_json::json!({}));
        let staged = home.path().join("staged");
        memory_note_t12_old(&staged.join("p").join("memory").join("old.md"), "no pointer\n");
        memory_note_t12_old(&staged.join("p").join("memory").join("good.md"), "Home: beehive LEADER.md\n");
        std::fs::create_dir_all(home.path().join(".claude")).unwrap();
        std::fs::rename(&staged, home.path().join(".claude").join("projects")).unwrap();
        let out = memory_note_t12_scan(tmp.path(), "t12-empty");
        assert!(out.contains("old.md") && !out.contains("good.md"), "{out}");
    }

    #[cfg(unix)]
    #[test]
    fn memory_note_t13_a_session_start_snapshot_keeps_lossy_colliding_notes_apart_for_the_next_scan() {
        use std::os::unix::ffi::OsStrExt;
        let _env = crate::hooks::UnherdedEnv::new();
        let home = tempfile::tempdir().unwrap();
        let prior_home = std::env::var_os("HOME");
        let prior_profile = std::env::var_os("USERPROFILE");
        unsafe {
            std::env::set_var("HOME", home.path());
            std::env::set_var("USERPROFILE", home.path());
        }
        let _restore = HomeRestore(prior_home, prior_profile);
        let tmp = tempfile::tempdir().unwrap();
        crate::hooks::adopt_root(tmp.path());
        let memory = home.path().join(".claude").join("projects").join(crate::hooks::own_key()).join("memory");
        let ff = memory.join(std::ffi::OsStr::from_bytes(b"\xff.md"));
        let fe = memory.join(std::ffi::OsStr::from_bytes(b"\xfe.md"));
        memory_note_t12_old(&ff, "no pointer\n");
        memory_note_t12_old(&fe, "no pointer\n");
        memory_note_t12_old(&memory.join("\u{FFFD}.md"), "no pointer\n");
        vendored_repo(tmp.path());
        run(&[], &payload_with(tmp.path(), "startup", Some("t13-one")));
        let record = tmp.path().join(".bee").join("sessions").join("t13-one.json");
        let stored: Value = serde_json::from_str(&std::fs::read_to_string(&record).unwrap()).unwrap();
        let snap = stored["memory_notes_snapshot"].as_object().unwrap();
        assert_eq!(snap.len(), 3, "{snap:?}");
        assert_eq!(snap.keys().filter(|k| k.starts_with("hex:")).count(), 2, "{snap:?}");
        assert_eq!(memory_note_t12_scan(tmp.path(), "t13-one"), "");
        memory_note_t12_old(&fe, "edited, no pointer\n");
        let out = memory_note_t12_scan(tmp.path(), "t13-one");
        assert_eq!(out.matches("/memory/").count(), 1, "{out}");
        assert!(out.contains(&fe.to_string_lossy().into_owned()), "{out}");
        run(&[], &payload_with(tmp.path(), "startup", Some("t13-two")));
        assert_eq!(memory_note_t12_scan(tmp.path(), "t13-two"), "");
        memory_note_t12_old(&ff, "edited too, no pointer\n");
        let next = memory_note_t12_scan(tmp.path(), "t13-two");
        assert_eq!(next.matches("/memory/").count(), 1, "{next}");
    }

    fn role_of(dir: &Path, id: &str) -> Option<String> {
        read_session_record(dir, id)?.get("role")?.as_str().map(str::to_string)
    }

    #[test]
    fn create_stamps_the_role() {
        let tmp = tempfile::tempdir().unwrap();
        vendored_repo(tmp.path());
        assert!(create_session(tmp.path(), "s1", None, None, "startup", &[], SessionRole::Supervisor, "").unwrap());
        assert_eq!(role_of(tmp.path(), "s1").as_deref(), Some("supervisor"));
    }

    #[test]
    fn heartbeat_overwrites_the_role() {
        let tmp = tempfile::tempdir().unwrap();
        vendored_repo(tmp.path());
        create_session(tmp.path(), "s1", None, None, "startup", &[], SessionRole::Supervisor, "").unwrap();
        heartbeat_session(tmp.path(), "s1", "clear", SessionRole::Leader, "").unwrap();
        assert_eq!(role_of(tmp.path(), "s1").as_deref(), Some("leader"));
        heartbeat_session(tmp.path(), "s1", "clear", SessionRole::Worker, "").unwrap();
        assert_eq!(role_of(tmp.path(), "s1").as_deref(), Some("worker"));
    }


    #[cfg(unix)]
    mod role {
        use super::*;

        const ROLE_HOOK_CHILD: &str = "hooks::session_init::tests::role::role_hook_child_runs_the_session_init_hook";
        const ROLE_ROOT_ENV: &str = "BEE_TEST_ROLE_ROOT";
        const ROLE_SOURCE_ENV: &str = "BEE_TEST_ROLE_SOURCE";
        const HOOK_MARK: &str = "<<hook>>\n";
        const EXPECTED_MARK: &str = "<<expected>>\n";
        const END_MARK: &str = "<<end>>";

        const SUPERVISOR_BOARD: &str = r#"{"role":"supervisor","project_id":"waggledance","requests":[{"corr":"c1","run_id":"r1","project_id":"beehive","summary":"ship the role","status":"running","updated_at":"t"}],"asks":[{"id":"a1","corr":"c1","run_id":"r1","project_id":"beehive","kind":"question","summary":"which branch?","sent_at":"t","answer_with":"waggledance task c1 reply --text <answer>"}]}"#;
        const LEADER_BOARD: &str = r#"{"role":"leader","project_id":null,"requests":[],"asks":[]}"#;

        #[test]
        #[ignore = "child process of the supervisor role SessionStart tests"]
        fn role_hook_child_runs_the_session_init_hook() {
            use std::io::Write;
            let root = PathBuf::from(std::env::var_os(ROLE_ROOT_ENV).expect("the parent names the repo"));
            let source = std::env::var(ROLE_SOURCE_ENV).expect("the parent names the source");
            print!("{HOOK_MARK}");
            std::io::stdout().flush().unwrap();
            assert!(matches!(run(&[], &payload_with(&root, &source, Some("s1"))), Outcome::Done(_)));
            let expected = match resolve_for_session(&control_root_for(&root), None, "startup") {
                RoleResolution { role: SessionRole::Supervisor, board: Some(board), .. } => {
                    build_supervisor_preamble(&onboarding_line(read_onboarding(&root).as_ref()), &board)
                }
                _ => build_session_preamble_within(&root, Some("s1"), None, "claude", PREAMBLE_BUDGET_BYTES),
            };
            print!("\n{EXPECTED_MARK}{expected}\n{END_MARK}\n");
            std::io::stdout().flush().unwrap();
        }

        struct FakeBoardBin(tempfile::TempDir);

        impl FakeBoardBin {
                fn new(board_json: &str) -> Self {
                use std::os::unix::fs::PermissionsExt;
                let dir = tempfile::tempdir().unwrap();
                let exe = dir.path().join("waggledance");
                std::fs::write(&exe, format!("#!/bin/sh\ncat <<'BOARD'\n{board_json}\nBOARD\n")).unwrap();
                std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
                Self(dir)
            }

            fn path_env(&self) -> std::ffi::OsString {
                let mut dirs = vec![self.0.path().to_path_buf()];
                if let Some(p) = std::env::var_os("PATH") {
                    dirs.extend(std::env::split_paths(&p));
                }
                std::env::join_paths(dirs).unwrap()
            }
        }

        struct HookRun {
            hook: String,
            expected: String,
        }

        fn run_hook_child(root: &Path, source: &str, board: &FakeBoardBin) -> HookRun {
            run_hook_child_env(root, source, board, &[])
        }

        fn run_hook_child_env(root: &Path, source: &str, board: &FakeBoardBin, env: &[(&str, &str)]) -> HookRun {
            let mut cmd = std::process::Command::new(std::env::current_exe().expect("test binary path"));
            cmd.args(["--exact", ROLE_HOOK_CHILD, "--ignored", "--test-threads", "1", "--nocapture"])
                .env(ROLE_ROOT_ENV, root)
                .env(ROLE_SOURCE_ENV, source)
                .env("PATH", board.path_env())
                .env_remove("BEE_HERDING_WORKER")
                .env_remove("BEE_HERDING_JOB_ID")
                .env_remove("WAGGLEDANCE_ROLE")
                .env_remove("BEE_LEAD_ROLE")
                .env_remove("PASEO_HOST")
                .env_remove("PASEO_AGENT_ID");
            for (key, value) in env {
                cmd.env(key, value);
            }
            for (key, _) in crate::herding::run::THIN_PEER_CLAUDE_ENV {
                cmd.env_remove(key);
            }
            let out = cmd.output().expect("spawn the test binary");
            let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
            assert!(out.status.success(), "child failed:\n{stdout}\n{}", String::from_utf8_lossy(&out.stderr));
            assert!(stdout.contains("1 passed"), "the child test did not run:\n{stdout}");
            let after_hook = stdout.split_once(HOOK_MARK).expect("hook mark").1;
            let (hook, rest) = after_hook.split_once(&format!("\n{EXPECTED_MARK}")).expect("expected mark");
            let expected = rest.split_once(&format!("\n{END_MARK}")).expect("end mark").0;
            HookRun { hook: hook.to_string(), expected: expected.to_string() }
        }

        #[test]
        fn a_supervisor_session_renders_the_supervisor_preamble_on_clear_and_on_compact() {
            let tmp = tempfile::tempdir().unwrap();
            vendored_repo(tmp.path());
            write_intent(tmp.path(), "default", "port the hook to Rust");
            let board = FakeBoardBin::new(SUPERVISOR_BOARD);
            for source in ["clear", "compact"] {
                let run = run_hook_child(tmp.path(), source, &board);
                assert_eq!(run.hook, run.expected, "source={source}");
                assert!(run.hook.contains("### Supervisor board"), "source={source}: {}", run.hook);
                assert!(run.hook.contains(".bee/playbooks/supervisor.md"), "source={source}");
                assert!(run.hook.contains("- c1 | r1 | beehive | running | ship the role"), "source={source}");
                assert!(
                    run.hook.contains("- [question] c1 | beehive | which branch? — answer: waggledance task c1 reply --text <answer>"),
                    "source={source}"
                );
                assert!(!run.hook.contains("INTENT ANCHOR"), "source={source}: {}", run.hook);
                assert!(!run.hook.contains("compact capsule"), "source={source}: {}", run.hook);
                assert_eq!(role_of(tmp.path(), "s1").as_deref(), Some("supervisor"), "source={source}");
            }
        }

        #[test]
        fn a_leader_session_preamble_is_byte_identical_to_the_leader_renderer() {
            let tmp = tempfile::tempdir().unwrap();
            vendored_repo(tmp.path());
            let board = FakeBoardBin::new(LEADER_BOARD);
            for source in ["startup", "clear"] {
                let run = run_hook_child_env(tmp.path(), source, &board, &[("BEE_LEAD_ROLE", "leader")]);
                assert!(!run.expected.is_empty(), "source={source}");
                assert_eq!(run.hook, run.expected, "source={source}");
                assert!(!run.hook.contains("### Supervisor board"), "source={source}");
                assert_eq!(role_of(tmp.path(), "s1").as_deref(), Some("leader"), "source={source}");
            }
        }

        #[test]
        fn a_heartbeat_flips_the_role_from_leader_to_supervisor_and_back() {
            let tmp = tempfile::tempdir().unwrap();
            vendored_repo(tmp.path());
            let leader = FakeBoardBin::new(LEADER_BOARD);
            let supervisor = FakeBoardBin::new(SUPERVISOR_BOARD);
            let steps = [("startup", &leader, "leader"), ("clear", &supervisor, "supervisor"), ("clear", &leader, "leader")];
            for (source, board, role) in steps {
                let env: &[(&str, &str)] = if role == "leader" { &[("BEE_LEAD_ROLE", "leader")] } else { &[] };
                let run = run_hook_child_env(tmp.path(), source, board, env);
                assert_eq!(role_of(tmp.path(), "s1").as_deref(), Some(role), "source={source}");
                assert_eq!(run.hook.contains("### Supervisor board"), role == "supervisor", "source={source}: {}", run.hook);
            }
        }

        const MIXED_PROJECTS: [&str; 3] = ["beehive", "goglbe-tools", "agent-works"];

        fn mixed_project_board(own: &str) -> String {
            let requests: Vec<Value> = MIXED_PROJECTS
                .iter()
                .map(|p| serde_json::json!({"corr":format!("c-{p}"),"run_id":format!("r-{p}"),"project_id":p,"summary":format!("{p} request"),"status":"running","updated_at":"t"}))
                .collect();
            let asks: Vec<Value> = MIXED_PROJECTS
                .iter()
                .map(|p| serde_json::json!({"id":format!("a-{p}"),"corr":format!("c-{p}"),"run_id":format!("r-{p}"),"project_id":p,"kind":"question","summary":format!("{p} ask"),"sent_at":"t","answer_with":"reply"}))
                .collect();
            serde_json::json!({"role":"supervisor","project_id":own,"requests":requests,"asks":asks}).to_string()
        }

        #[test]
        fn a_beehive_session_whose_board_says_supervisor_gets_the_leader_preamble() {
            let tmp = tempfile::tempdir().unwrap();
            vendored_repo(tmp.path());
            std::fs::write(tmp.path().join(".bee").join("LEADER.md"), "# leader\n").unwrap();
            let board = FakeBoardBin::new(&mixed_project_board("beehive"));
            for source in ["startup", "clear", "compact"] {
                let run = run_hook_child_env(tmp.path(), source, &board, &[("BEE_LEAD_ROLE", "leader")]);
                if source == "compact" {
                    assert!(run.hook.contains("compact capsule"), "source={source}: {}", run.hook);
                    assert!(run.hook.contains(".bee/LEADER.md, read in full"), "source={source}: {}", run.hook);
                } else {
                    assert!(!run.expected.is_empty(), "source={source}");
                    assert_eq!(run.hook, run.expected, "source={source}");
                    assert!(run.hook.contains("Leader doctrine: read .bee/LEADER.md in full now"), "source={source}: {}", run.hook);
                }
                assert!(!run.hook.contains("Supervisor session:"), "source={source}: {}", run.hook);
                assert!(!run.hook.contains(".bee/playbooks/supervisor.md"), "source={source}: {}", run.hook);
                assert!(!run.hook.contains("### Supervisor board"), "source={source}: {}", run.hook);
                for p in MIXED_PROJECTS {
                    assert!(!run.hook.contains(&format!("{p} request")), "source={source} shows {p}: {}", run.hook);
                    assert!(!run.hook.contains(&format!("{p} ask")), "source={source} shows {p}: {}", run.hook);
                }
                assert_eq!(role_of(tmp.path(), "s1").as_deref(), Some("leader"), "source={source}");
            }
        }

        #[test]
        fn a_waggledance_supervisor_hook_keeps_every_project() {
            let tmp = tempfile::tempdir().unwrap();
            vendored_repo(tmp.path());
            std::fs::write(tmp.path().join(".bee").join("LEADER.md"), "# leader\n").unwrap();
            let board = FakeBoardBin::new(&mixed_project_board("waggledance"));
            for source in ["startup", "clear", "compact"] {
                let run = run_hook_child(tmp.path(), source, &board);
                assert_eq!(run.hook, run.expected, "source={source}");
                assert!(run.hook.contains("Supervisor session: read .bee/playbooks/supervisor.md in full now"), "source={source}: {}", run.hook);
                assert!(!run.hook.contains("Leader doctrine:"), "source={source}: {}", run.hook);
                assert!(run.hook.contains("- Project: waggledance"), "source={source}: {}", run.hook);
                assert!(run.hook.contains("### Supervisor board"), "source={source}: {}", run.hook);
                assert_eq!(role_of(tmp.path(), "s1").as_deref(), Some("supervisor"), "source={source}");
                assert!(run.hook.contains("Open requests (3):"), "source={source}: {}", run.hook);
                assert!(run.hook.contains("Asks waiting on the human (3):"), "source={source}: {}", run.hook);
                for p in MIXED_PROJECTS {
                    assert!(run.hook.contains(&format!("{p} request")), "source={source} lacks {p}: {}", run.hook);
                    assert!(run.hook.contains(&format!("{p} ask")), "source={source} lacks {p}: {}", run.hook);
                }
            }
        }

        fn playbook_section<'a>(text: &'a str, heading: &str) -> &'a str {
            let start = text.find(heading).unwrap_or_else(|| panic!("no {heading}"));
            let rest = &text[start + heading.len()..];
            &rest[..rest.find("\n## ").unwrap_or(rest.len())]
        }

        #[test]
        fn the_supervisor_playbook_states_the_waggledance_only_rule_with_waggledance_examples() {
            let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../bee/playbooks/supervisor.md");
            let text = std::fs::read_to_string(&path).unwrap();
            let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
            assert!(flat.contains("The waggledance project reads this file."), "the rule block lacks the waggledance-reads-this-file rule");
            assert!(
                flat.contains("The supervisor of every other project reads `.bee/playbooks/project-supervisor.md`, not this file."),
                "the rule block lacks the project-supervisor pointer"
            );
            assert!(
                flat.contains("A session in another project where the Paseo daemon is down is a leader."),
                "the rule block lacks the Paseo-down leader rule"
            );
            assert!(flat.contains("uses waggledance only to give work to another project"), "the rule block lacks the cross-project line");
            for gone in [
                "This holds for the same project too.",
                "This holds for this project too.",
                "In a project other than waggledance",
                "Only the waggledance supervisor sees every project.",
            ] {
                assert!(!flat.contains(gone), "the playbook still says: {gone}");
            }
            let part1 = playbook_section(&text, "## Part 1");
            assert!(part1.contains("This session is in the waggledance project."), "Part 1 example is not set in waggledance");
        }

        #[test]
        fn the_rendered_supervisor_playbook_matches_the_package_copy() {
            let pkg = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../bee/playbooks/supervisor.md");
            let rendered = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../.bee/playbooks/supervisor.md");
            assert_eq!(std::fs::read_to_string(&rendered).unwrap(), std::fs::read_to_string(&pkg).unwrap());
        }

        #[test]
        fn the_agents_block_puts_the_supervisor_session_in_the_waggledance_project_only() {
            for rel in ["../../../bee/AGENTS.block.md", "../../../../AGENTS.md"] {
                let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(rel)).unwrap();
                let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
                assert!(flat.contains("The waggledance project reads `.bee/playbooks/supervisor.md` in full."), "{rel} lacks the waggledance playbook rule");
                assert!(
                    flat.contains("supervisor, when Paseo is reachable, reads `.bee/playbooks/project-supervisor.md` in full."),
                    "{rel} lacks the project-supervisor playbook rule"
                );
                assert!(flat.contains("Every other session is a leader, and so is a session where Paseo is down"), "{rel} lacks the leader rule");
            }
        }

        #[test]
        fn the_supervisor_playbook_gives_every_steer_command_the_leader_flag() {
            let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../bee/playbooks/supervisor.md");
            let text = std::fs::read_to_string(&path).unwrap();
            let prose: String = text.split("```").step_by(2).collect::<Vec<_>>().join("\n");
            let flat = |span: &str| span.split_whitespace().collect::<Vec<_>>().join(" ");
            let checked: Vec<String> = prose
                .split('`')
                .skip(1)
                .step_by(2)
                .chain(text.split("```").skip(1).step_by(2).flat_map(str::lines).filter(|l| l.starts_with("$ ")))
                .map(flat)
                .filter(|s| s.contains("--follow-up-of") && (s.contains("waggledance dispatch") || s.contains("--steer")))
                .collect();
            assert!(checked.len() >= 4, "checked only {checked:?}");
            for span in &checked {
                assert!(span.contains("--leader"), "steer or follow-up span lacks --leader: {span}");
            }
        }

    }
}
