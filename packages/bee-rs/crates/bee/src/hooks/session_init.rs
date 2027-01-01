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
use crate::hooks::write_guard::waggledance_binary_for_root;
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
    let fact_notes = match &supervisor_board {
        Some(_) => String::new(),
        None => fact_notes(
            std::env::var_os("BEE_LEAD_CORR").is_some_and(|corr| !corr.is_empty()),
            waggledance_binary_for_root(&root).is_some(),
        ),
    };
    let handoff_lines = if supervisor_board.is_some() {
        Vec::new()
    } else {
        off_reason
            .map(str::to_string)
            .into_iter()
            .chain(handoff_check_lines(&root, session_id.as_deref()))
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
            belt.as_ref().map_or(0, |line| line.len() + 2)
                + if fact_notes.is_empty() { 0 } else { fact_notes.len() + 2 },
        ),
    };
    let output = match belt {
        Some(line) => format!("{line}\n\n{output}"),
        None => output,
    };
    let output = if fact_notes.is_empty() {
        output
    } else {
        format!("{output}\n\n{fact_notes}")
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

const SUPERVISED_LEADER_NOTE: &str = "- A supervisor session of this project may have opened you. The env var `BEE_LEAD_CORR` is then set. Never wait for the owner in this chat. Ask the owner with `.bee/bin/bee lead mail --kind question --text <text>`. Report the result, or the blocker, with `--kind result`. A message that starts with `[bee steer]` is a note from the supervisor, not a job. Open in the main checkout, then take your own feature worktree before you write.";

const HOLD_HANDED_OUT_WORK_NOTE: &str = "- A turn that ends while work the leader handed out still runs — a dispatched worker, a background job, a waggledance run — marks that wait before it ends when the `waggledance` CLI is on PATH: `waggledance hold --why \"<what it waits for>\"`. When that work reports, mail the result (`waggledance mail send`) or run `waggledance hold --release`.";

fn fact_notes(supervised: bool, waggledance_on_path: bool) -> String {
    [(supervised, SUPERVISED_LEADER_NOTE), (waggledance_on_path, HOLD_HANDED_OUT_WORK_NOTE)]
        .into_iter()
        .filter_map(|(holds, note)| holds.then_some(note))
        .collect::<Vec<_>>()
        .join("\n")
}

fn handoff_check_lines(root: &Path, session_id: Option<&str>) -> Vec<String> {
    if crate::hooks::herding_worker_marker_set() {
        return Vec::new();
    }
    unmet_handoff_lines(root, session_id)
}

fn unmet_handoff_lines(root: &Path, session_id: Option<&str>) -> Vec<String> {
    let main_root = control_root_for(root);
    let unmet: Vec<_> = crate::verbs::handoff_ledger::check_all(&main_root)
        .into_iter()
        .filter(|r| matches!(r.outcome, crate::verbs::handoff_ledger::CheckOutcome::Unmet { .. }))
        .collect();
    if unmet.is_empty() {
        return Vec::new();
    }
    let task = crate::verbs::next_step::task_scope(root, session_id);
    let feature = task.as_ref().and_then(|record| record.get("feature")).and_then(Value::as_str);
    let (own, others): (Vec<_>, Vec<_>) =
        unmet.iter().partition(|r| feature == Some(r.feature.as_str()));
    let mut lines: Vec<String> =
        own.into_iter().map(crate::verbs::handoff_ledger::format_report_line).collect();
    if !others.is_empty() {
        let other = if lines.is_empty() { "" } else { "other " };
        lines.push(format!(
            "[handoff_check] {} {other}unmet handoff(s); rows in .bee/handoffs/",
            others.len()
        ));
    }
    lines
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

    #[test]
    fn only_the_rows_of_the_task_print_in_full_and_the_rest_fold() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let git = |args: &[&str]| {
            let mut all = vec!["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"];
            all.extend_from_slice(args);
            assert_eq!(crate::verbs::worktree::run_git(root, &all).status, Some(0), "git {args:?}");
        };
        git(&["init", "-q", "-b", "main"]);
        git(&["commit", "-q", "--allow-empty", "-m", "one"]);
        std::fs::create_dir_all(root.join(".bee")).unwrap();
        std::fs::write(root.join(".bee/onboarding.json"), "{}").unwrap();
        assert!(unmet_handoff_lines(root, Some("s1")).is_empty());
        for (id, feature) in [("r1", "a"), ("r2", "b"), ("r3", "b")] {
            let row = crate::verbs::handoff_ledger::HandoffLedgerRow {
                request_id: id.into(),
                run_id: id.into(),
                project_id: "p".into(),
                session_id: "s".into(),
                feature: feature.into(),
                sent_at: id.into(),
                task_file: String::new(),
                task_text: String::new(),
                expects: vec![crate::verbs::handoff_ledger::Expectation::BranchMerged { branch: "wt/x".into() }],
                follow_ups: Vec::new(),
                status: crate::verbs::handoff_ledger::LedgerStatus::Open,
            };
            crate::verbs::handoff_ledger::write_row(root, &row).unwrap();
        }
        let none = unmet_handoff_lines(root, Some("s1"));
        assert_eq!(none, vec!["[handoff_check] 3 unmet handoff(s); rows in .bee/handoffs/".to_string()]);
        std::fs::write(root.join(".bee/state.json"), r#"{"feature":"a","phase":"swarming"}"#).unwrap();
        let task = unmet_handoff_lines(root, Some("s1"));
        assert_eq!(task.len(), 2, "{task:?}");
        assert!(task[0].contains("r1 run r1: unmet: wt/x"), "{task:?}");
        assert_eq!(task[1], "[handoff_check] 2 other unmet handoff(s); rows in .bee/handoffs/");
    }
}
