// bee hook prompt-context — port of hooks/bee-prompt-context.mjs
// (UserPromptSubmit). Injects the 1-3 line phase/mode/next-action/gate
// reminder plus the compaction anchor nudge, deduped via the inject cache,
// and rides the throttled heartbeat + claim/hold lease renewal (D5).
//
// TWO-PHASE SHAPE. The hook runs in two phases:
//   1. plan() — a READ-ONLY preflight that performs every read the
//      pipeline needs, in order, and computes every decision (reminder
//      text/hash, inject decisions, anchor nudge). Inputs it still cannot
//      serve natively (the linked-worktree grant topology, a non-object inject
//      cache, a shape-wrong lane record) return Outcome::Delegate BEFORE any
//      output or write.
//   2. execute() — the side-effect phase in the .mjs's exact order:
//      heartbeat touch + hold renewal (fail-open, crash-logged), then
//      markInjected + stdout. Exit 0 always.
//
// CUTOVER (2026-08-01). Corrupt JSON used to be part of that delegate set,
// because Node's fsutil.mjs readJson warning quoted V8's parse sentence. Node
// is gone, so read_json_pf now prints bee's own line via
// crate::fsutil::warn_corrupt_json and returns readJson's `null` fallback —
// which every caller already treats exactly as "absent": a corrupt state.json
// reads as defaultState(), a corrupt session/claim/cell/intent record reads as
// absent (skipped, one warning per bad file), a corrupt inject cache falls
// through to the legacy location and then to `{}`, and a corrupt lane record
// takes readLane's own second warn and becomes the LANE_CORRUPT refusal, i.e.
// the reminder falls back to readState and the nudge goes silent — the same
// continuation LANE_MISSING already had.
//
// Because plan() and execute() BOTH read the session/claim stores, the two
// pure preflight passes that existed only to spot corruption early (the
// duplicate readSession pair and preflightClaimsDir) are DELETED — keeping
// them would have warned the user twice for one bad file.
//
// plan() still has to be able to delegate having emitted nothing, so warnings
// it discovers are QUEUED and released by execute() (see PLAN_WARNINGS);
// execute-phase reads warn immediately.
//
// Ported lib functions (source file → private fn), each replicated with JS
// semantics (truthiness, `??` vs `||`, template coercion, key order):
//   state.mjs   readState/defaultState        → read_state / StateRecord
//   state.mjs   coerceLegacyPhase             → coerce_legacy_phase
//   state.mjs   resolvePipeline/readLane/
//               laneRecordFrom/lanePath       → resolve_pipeline / read_lane_record
//   state.mjs   resolveRootsCore/resolveContext
//               controlRootFor (ordinary arm) → control_root_for_state
//   state.mjs   readConfig (hooks/product_root slice) → via crate::state::read_config_raw
//   claims.mjs  readSession                   → read_session
//   claims.mjs  heartbeatStale                → heartbeat_stale
//   claims.mjs  heartbeatSession              → heartbeat_session
//   claims.mjs  renewClaimTTL/acquireGate/releaseGate → renew_claim_ttl
//   claims.mjs  heartbeatTouch                → heartbeat_touch
//   lock.mjs    acquireStoreLockOnceSync/withStoreLock(maxAttempts:1)/
//               sanitizeLockName/tryStaleTakeover/isPidAlive/
//               appendContentionTelemetry     → acquire_store_lock_once & friends
//   reservations.mjs findMainRoot/controlRootFor → control_root_for_leases
//   reservations.mjs renewHoldsBySession/leaseTtlSeconds/listPathLeaseRecords
//                                             → renew_holds_by_session
//   lease-store.mjs renewLease(File)/computeExpiresAt/lockNameForFile/
//               canonicalizePath/listAllLeaseFiles → lease helpers
//   inject.mjs  buildPromptReminder/firstOpenGate/visibleGates/gatesLine
//               (reminder slice)/stableHash   → build_prompt_reminder
//   inject.mjs  shouldInject/markInjected/injectCachePath/legacyInjectCachePath
//                                             → should_inject / mark_injected
//   compaction.mjs anchorMissing/claimedCells/sessionOwnedCells/
//               attributedToSession/claimStoreCellIds/claimedCellId
//                                             → anchor_missing & friends
//   cells.mjs   listCells (top-level arm)/readCell/ID_PATTERN
//                                             → list_cells_top / read_cell
//   intent.mjs  readIntent/intentKeyCandidates/activeFeature/
//               sanitizeIntentKey/normalizeAnchor → intent_anchor_present
//
// Deliberate divergences (all documented in the port report):
//   * Delegation triggers double coverage-gap logging never happens: the
//     preflight runs on a hand-parsed payload BEFORE read_hook_context, so
//     a delegated run performs zero native reads-with-side-effects and zero
//     log writes — Node produces the one canonical set of lines.
//   * localeCompare('en') tie-breaks inside claimedCellId are approximated
//     with a case-insensitive-then-byte comparison (only reachable when two
//     claimed cells share an identical claimed_at timestamp).
//   * Read-then-write interleaving: all reads happen in the preflight, all
//     writes after — observable only under concurrent mid-hook mutation.

use crate::fsutil::{read_json, write_json_atomic, ReadJson};
use crate::hooks::adapter::{log_crash, now_iso, read_hook_context};
use crate::hooks::Outcome;
use crate::jsjson;
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

pub(crate) const DEFAULT_HANDOFF_MARK: u64 = 120_000;
const HOOK_NAME: &str = "prompt-context";

// inject.mjs INJECT_INTERVAL_MS
const INJECT_INTERVAL_MS: i64 = 30 * 60 * 1000;
// claims.mjs HEARTBEAT_TOUCH_THROTTLE_SECONDS
const HEARTBEAT_TOUCH_THROTTLE_SECONDS: i64 = 60;
// lock.mjs STALE_MS / HARD_STALE_MS
const LOCK_STALE_MS: f64 = 30_000.0;
const LOCK_HARD_STALE_MS: f64 = 3_600_000.0;
// state.mjs GATE_NAMES
const GATE_NAMES: [&str; 4] = ["context", "shape", "execution", "review"];
// inject.mjs / compaction.mjs / intent.mjs terminal-phase set
const NO_WORK_PHASES: [&str; 2] = ["idle", "compounding-complete"];
// compaction.mjs ANCHOR_NUDGE_KEY / ANCHOR_NUDGE_COMMAND
const SUPERVISOR_PROMPT_LINE: &str = "bee: supervisor session — route work through waggledance; read waggledance board before you report.";
const BEE_SUPERVISOR_PROMPT_LINE: &str = "bee: supervisor session — route work through bee lead dispatch; read bee lead board before you report.";
const ANCHOR_NUDGE_KEY: &str = "anchor-missing-nudge";
const ANCHOR_NUDGE_COMMAND: &str = ".bee/bin/bee intent set --request \"<the user's VERBATIM request>\" --acceptance \"<what done means>\"";

fn supervisor_prompt_line(hub: &str, open_asks: usize) -> String {
    if hub != crate::hooks::session_role::HUB_BEE {
        return SUPERVISOR_PROMPT_LINE.to_string();
    }
    if open_asks == 0 {
        return BEE_SUPERVISOR_PROMPT_LINE.to_string();
    }
    format!("{BEE_SUPERVISOR_PROMPT_LINE} Open asks waiting on the human: {open_asks}.")
}

// CUTOVER: a 21-module `LIB_CLOSURE` preflight used to live here. The .mjs
// pipeline dynamically imported that closure, so a repo missing any one of
// them made Node's `await import` throw with a V8-worded crash log, and this
// port delegated rather than invent the message. The closure is compiled into
// the binary now — it cannot be partially present, so there is nothing left to
// preflight.

/// Preflight signal: this input needs the Node runtime for byte parity.
#[derive(Debug)]
struct NeedsNode;
type Pf<T> = Result<T, NeedsNode>;

pub fn run(argv: &[String], stdin: &str) -> Outcome {
    // Hand-parsed payload FIRST (mirrors adapter normalization) so a
    // delegated run performs no native writes at all — including the
    // adapter's own coverage-gap log lines, which Node will produce once.
    clear_plan_warnings(); // one queue per run (tests reuse the thread)
    let payload = parse_payload(stdin);
    let cwd = payload
        .get("cwd")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    let roots = crate::hooks::adapter::resolve_roots(&cwd);
    let Some(root) = roots.work_root.clone() else {
        // No root: Node logs nothing and exits 0 — byte-identical natively.
        return Outcome::Done(ExitCode::SUCCESS);
    };
    if !crate::hooks::adapter::bee_installed(&root) {
        // Presence gate (bee-prompt-context.mjs:59) — still run the shared
        // adapter so coverage gaps are logged exactly as Node would.
        let _ctx = read_hook_context(HOOK_NAME, argv, stdin);
        return Outcome::Done(ExitCode::SUCCESS);
    }
    if roots.worktree_resolution != "ordinary" {
        // Linked-worktree topology pulls the grants/control-root surface —
        // delegated wholesale for now, with ONE read lifted above the bail.
        //
        // c80debd7 delivery is that read. It is self-contained: it resolves
        // the mailbox's control root itself (the same git walk a worktree
        // session's reservations use), so it needs nothing this bail cannot
        // decide. Left below the bail it made the feature hollow — most bee
        // work runs in a feature worktree, so the sessions a supervisor most
        // needs to reach were exactly the ones that never heard it. Stamp
        // first, print second, for execute()'s own reason: a printed-then-
        // unstamped row would REPEAT a point.
        let lines = worktree_delivery(&root, &payload);
        if !lines.is_empty() {
            use std::io::Write;
            let _ = std::io::stdout().write_all(lines.join("\n").as_bytes());
        }
        return Outcome::Delegate;
    }

    let plan = match plan(&root, &payload) {
        Err(NeedsNode) => return Outcome::Delegate,
        Ok(None) => {
            // Hook disabled: run the adapter for gap-log parity, then exit 0.
            // (Reached before any warn-producing read, but the queue is
            // released here too so no path can swallow a warning.)
            flush_plan_warnings();
            let _ctx = read_hook_context(HOOK_NAME, argv, stdin);
            return Outcome::Done(ExitCode::SUCCESS);
        }
        Ok(Some(p)) => p,
    };

    // Committed to native from here: the adapter read logs coverage gaps
    // exactly once, same as the .mjs's readHookContext.
    let ctx = read_hook_context(HOOK_NAME, argv, stdin);
    Outcome::Done(execute(&root, &ctx, plan))
}

// ─── c80debd7 turn-boundary delivery ────────────────────────────────────────

/// Stamp each pending row delivered and return the lines whose stamp landed.
///
/// ONE owner for the rule both delivery sites obey — the ordinary path in
/// `execute()` and the linked-worktree path in `run()`. Stamp first, print
/// second: a row whose stamp failed stays pending and is offered again next
/// turn, while a printed-then-unstamped row would REPEAT a point, which the
/// frequency cap exists to forbid. Each stamp is isolated and best-effort — a
/// failure is crash-logged and never takes the turn, or the other rows, down.
fn deliver(root: &Path, pending: &[(String, String)]) -> Vec<String> {
    let mut delivered: Vec<String> = Vec::new();
    for (id, line) in pending {
        match crate::verbs::supervisor::mark_delivered_for_session(root, id) {
            Ok(()) => delivered.push(line.clone()),
            Err(err) => log_crash(Some(root), HOOK_NAME, &err, Some("supervisor-delivery")),
        }
    }
    delivered
}

/// The linked-worktree half: the mailbox read and its stamps, alone, without
/// any of the plan a worktree session's topology makes undecidable. Total —
/// no session id, or nothing addressed to it, delivers nothing and writes
/// nothing at all.
fn worktree_delivery(root: &Path, payload: &Map<String, Value>) -> Vec<String> {
    let sid = payload
        .get("session_id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let Some(sid) = sid else { return Vec::new() };
    deliver(root, &crate::verbs::supervisor::pending_delivery_for_session(root, sid))
}

// ─── plan (read-only preflight + full decision computation) ─────────────────

struct Nudge {
    message: String,
    hash: String,
    inject: bool,
}

struct Plan {
    session_id: Option<String>,
    /// D2/D4 (awaiting-human, ah-2): the feature this reminder resolved
    /// against, if any — the resolved `record.feature`, whichever pipeline
    /// arm produced it. Used only to find that feature's live workflow
    /// record (if one exists) for the waiting-mark clearing pass below;
    /// `None` when no feature is bound, matching D3's session-scoped case.
    feature: Option<String>,
    reminder_text: String,
    reminder_hash: String,
    inject_key: String,
    inject_reminder: bool,
    nudge: Option<Nudge>,
    /// c80debd7: the supervisor's undelivered questions for THIS session,
    /// oldest first, as `(row id, line)`. Read-only here; execute() stamps
    /// each row before it prints the line.
    pending_interventions: Vec<(String, String)>,
    handoff_mark: Option<HandoffMark>,
}

/// Ok(None) = hook disabled (native exit 0). Err = delegate.
fn plan(root: &Path, payload: &Map<String, Value>) -> Pf<Option<Plan>> {
    // hookEnabled(root, HOOK_NAME) — state.mjs readConfig over tracked +
    // overlay; a corrupt config warns natively and reads as absent now.
    let config = crate::state::read_config_raw(root);
    if matches!(config.get("hooks").and_then(|h| h.get(HOOK_NAME)), Some(Value::Bool(false))) {
        return Ok(None);
    }

    // state.mjs controlRootFor(root): resolveContext walks resolveRootsCore
    // and reads config (product_root) at the workspace root — any branch
    // that would warn (bad product_root) delegates.
    let control_root = control_root_for_state(root)?;
    if control_root != root {
        let ctl_config = crate::state::read_config_raw(&control_root);
        if product_root_would_warn(&control_root, &ctl_config) {
            return Err(NeedsNode);
        }
    } else if product_root_would_warn(root, &config) {
        return Err(NeedsNode);
    }

    let session_id = payload
        .get("session_id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    // (No session/claims pre-pass: the reads below and the heartbeat block in
    // execute() are the .mjs's own reads, and each warns for itself. A probe
    // here would double every corrupt-file warning.)

    // resolvePipeline(root, { sessionId }) — the record the reminder AND the
    // nudge read (fresh-session-handoff fsh-6 / codex-loop-p0).
    let pipeline = resolve_pipeline(root, &control_root, session_id.as_deref())?;
    let record = match &pipeline {
        Pipeline::Ok(rec) => (**rec).clone(),
        Pipeline::Refused => read_state(root)?,
    };
    // D2/D4 (ah-2): the resolved record's own feature, if any — carried into
    // the Plan so execute()'s waiting-mark clearing pass can find that
    // feature's live workflow record without a second pipeline resolution.
    let feature = match &record.feature {
        Value::String(s) if !s.trim().is_empty() => Some(s.clone()),
        _ => None,
    };

    // inject.mjs buildPromptReminder — fields + stableHash(sha1(JSON)).
    let triggers_due = crate::verbs::triggers::due_count_for_prompt(&control_root);
    let is_supervisor = session_id.as_deref().is_some_and(|sid| {
        crate::hooks::session_role::read_role_for_session(&control_root, sid)
            == Some(crate::hooks::session_role::SessionRole::Supervisor)
    });
    let (reminder_text, reminder_hash) = if is_supervisor {
        let hub = session_id
            .as_deref()
            .map(|sid| crate::hooks::session_role::read_hub_for_session(&control_root, sid))
            .unwrap_or_default();
        let line = supervisor_prompt_line(&hub, crate::verbs::lead_group::open_ask_count(&control_root));
        let hash = sha1_hex(&line);
        (line, hash)
    } else {
        prompt_reminder(root, &control_root, session_id.as_deref(), triggers_due)?
    };
    let inject_key = match &session_id {
        Some(sid) => format!("prompt:{sid}"),
        None => "prompt".to_string(),
    };
    let cache = read_inject_cache(root)?;
    let now = now_ms();
    let inject_reminder = !reminder_text.trim().is_empty()
        && should_inject(&cache, &inject_key, &reminder_hash, now);

    // compaction.mjs anchorMissing — evaluated read-only here; the .mjs
    // computes it after the heartbeat block, but nothing the heartbeat
    // writes (session heartbeat, claim claimed_at, lease expires_at) is
    // read by the nudge predicate.
    let nudge = match anchor_missing(root, &control_root, &pipeline, session_id.as_deref())? {
        Some((message, hash)) => {
            let inject = should_inject(&cache, ANCHOR_NUDGE_KEY, &hash, now);
            Some(Nudge { message, hash, inject })
        }
        None => None,
    };

    // c80debd7: an intervention is READ at the target session's NEXT turn
    // boundary, never injected mid-turn — and this hook IS that boundary. The
    // read is scoped to the session that sent this prompt, so a row addressed
    // to another session can never surface here. It is total (a missing or
    // corrupt mailbox reads as nothing pending), it runs LAST so no delegate
    // can follow a read that already warned, and the delivery stamp itself is
    // a side effect that belongs to execute().
    //
    // This is the ORDINARY-checkout path. A linked worktree returns Delegate
    // far above and takes the same delivery there, through `worktree_delivery`
    // — the read is lifted above that bail so a worktree session hears the
    // supervisor too.
    let pending_interventions = match &session_id {
        Some(sid) => crate::verbs::supervisor::pending_delivery_for_session(root, sid),
        None => Vec::new(),
    };

    let mark_session = session_id.clone();
    Ok(Some(Plan {
        session_id,
        feature,
        reminder_text,
        reminder_hash,
        inject_key,
        inject_reminder,
        nudge,
        pending_interventions,
        handoff_mark: compute_handoff_mark(&config, payload, &cache, mark_session.as_deref()),
    }))
}

const HANDOFF_MARK_STEP: u64 = 20_000;

struct HandoffMark {
    key: String,
    value: String,
    line: Option<String>,
}

fn mark_line_due(shown: Option<u64>, ctx: u64, threshold: u64) -> bool {
    ctx >= threshold && shown.is_none_or(|last| ctx < last || ctx >= last + HANDOFF_MARK_STEP)
}

fn compute_handoff_mark(
    config: &Map<String, Value>,
    payload: &Map<String, Value>,
    cache: &Map<String, Value>,
    session_id: Option<&str>,
) -> Option<HandoffMark> {
    let threshold = match config.get("handoff_context_tokens") {
        Some(Value::Number(n)) => n.as_u64().unwrap_or(DEFAULT_HANDOFF_MARK),
        _ => DEFAULT_HANDOFF_MARK,
    };
    if threshold == 0 {
        return None;
    }
    let transcript = payload
        .get("transcript_path")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())?;
    let (ctx, _) = crate::devtools::statusline::context_and_turns(transcript)?;
    let key = match session_id {
        Some(sid) => format!("handoff-mark:{sid}"),
        None => "handoff-mark".to_string(),
    };
    let shown = cache
        .get(&key)
        .and_then(|entry| entry.get("hash"))
        .and_then(Value::as_str)
        .and_then(|tokens| tokens.parse::<u64>().ok())
        .filter(|tokens| *tokens > 0);
    if ctx < threshold {
        return shown.map(|_| HandoffMark { key, value: "0".to_string(), line: None });
    }
    if !mark_line_due(shown, ctx, threshold) {
        return None;
    }
    let n_k = ctx / 1000;
    let t_k = threshold / 1000;
    Some(HandoffMark {
        key,
        value: ctx.to_string(),
        line: Some(format!(
            "context {n_k}k tokens (mark {t_k}k): hand off at the next clean stop (a capped cell or a merged worktree), then continue in this session. \
Run `.bee/bin/bee state handoff write --kind pause --next-action \"<next step>\"`; it fills the rest from state. \
Only you can give --next-action, --gotchas, --ruled-out and --standing-orders."
        )),
    })
}

// ─── execute (side effects in .mjs order) ───────────────────────────────────

fn execute(root: &Path, ctx: &crate::hooks::adapter::HookContext, plan: Plan) -> ExitCode {
    execute_to(root, ctx, plan, std::io::stdout())
}

fn execute_to<W: std::io::Write>(
    root: &Path,
    ctx: &crate::hooks::adapter::HookContext,
    plan: Plan,
    mut writer: W,
) -> ExitCode {
    // Committed to native: release the warnings plan() queued. Everything read
    // from here on warns immediately (there is no delegate left to protect).
    flush_plan_warnings();

    // D5 heartbeat + hold renewal — own try/catch in the .mjs: a throw here
    // is crash-logged and never blocks the reminder.
    if let Some(sid) = &plan.session_id {
        let hb_root = ctx.control_root.clone().unwrap_or_else(|| root.to_path_buf());
        if let Err(err) = heartbeat_block(&hb_root, root, sid) {
            log_crash(Some(root), HOOK_NAME, &err, ctx.source);
        }
    }

    // D2 (awaiting-human, ah-2): the RELIABLE clearing layer — the human
    // sending anything at all clears any live waiting_on mark, because this
    // fires on a real human action rather than on the agent remembering.
    // Own try/catch per clear, exactly like heartbeat_block above: a failure
    // here is crash-logged and must NEVER fail the hook or block the
    // reminder that already printed. D4's stale-expiry reap rides EVERY
    // prompt — a Paseo system prompt is not the human, so it takes the reap
    // alone, sweeping a mark left behind by a dead session.
    if prompt_is_human(ctx) {
        clear_and_reap_waiting_on_best_effort(root, ctx, plan.feature.as_deref());
    } else {
        crate::verbs::workflow_store::reap_stale_waiting_on(root, now_ms() as f64);
    }

    let mut parts: Vec<String> = Vec::new();
    if plan.inject_reminder {
        parts.push(plan.reminder_text.clone());
        // markInjected throw → the .mjs's OUTER catch: crash-logged, exit 0,
        // nothing printed.
        if let Err(err) = mark_injected(root, &plan.inject_key, &plan.reminder_hash) {
            log_crash(Some(root), HOOK_NAME, &err, ctx.source);
            return ExitCode::SUCCESS;
        }
    }
    if let Some(mark) = &plan.handoff_mark {
        if let Err(err) = mark_injected(root, &mark.key, &mark.value) {
            log_crash(Some(root), HOOK_NAME, &err, ctx.source);
        }
        parts.extend(mark.line.clone());
    }
    if let Some(nudge) = &plan.nudge
        && nudge.inject {
            // maybeAnchorNudge's own try/catch: a markInjected throw is
            // logged with source "anchor-nudge" and the nudge is dropped.
            match mark_injected(root, ANCHOR_NUDGE_KEY, &nudge.hash) {
                Ok(()) => parts.push(nudge.message.clone()),
                Err(err) => log_crash(Some(root), HOOK_NAME, &err, Some("anchor-nudge")),
            }
        }
    // c80debd7 delivery. Stamp FIRST, print second — the anchor nudge's own
    // order, and for the same reason: a row whose stamp failed stays pending
    // and is offered again next turn, while a printed-then-unstamped row
    // would REPEAT a point, which the frequency cap exists to forbid. Each
    // stamp is isolated and best-effort: a failure is crash-logged and never
    // takes the turn (or the other rows) down with it. Delivered lines ride
    // one appended block, after every existing part — the preamble content
    // above is untouched.
    let delivered = deliver(root, &plan.pending_interventions);
    if !delivered.is_empty() {
        parts.push(delivered.join("\n"));
    }

    if !parts.is_empty() {
        let _ = writer.write_all(parts.join("\n\n").as_bytes());
    }
    ExitCode::SUCCESS
}

// ─── waiting-mark clearing (D2/D4, ah-2) ────────────────────────────────────

/// D2's reliable clearing layer plus D4's stale-expiry reap, both best-effort
/// and both isolated per call — one failing (or the mark not existing at
/// all, which is a no-op everywhere it is checked) never skips or blocks the
/// other, and neither ever surfaces to stdout or changes the hook's exit
/// code. The mark can live in TWO places (D1/D3): the default
/// `.bee/state.json` record is always tried, and the resolved `feature`'s
/// live workflow record (if any) is tried too.
fn clear_and_reap_waiting_on_best_effort(
    root: &Path,
    ctx: &crate::hooks::adapter::HookContext,
    feature: Option<&str>,
) {
    if let Err(e) = crate::verbs::workflow_store::clear_default_state_waiting_on(root) {
        log_crash(Some(root), HOOK_NAME, &waiting_on_err_message(e), ctx.source);
    }
    if let Some(feature) = feature.filter(|f| !f.trim().is_empty())
        && let Ok(workflows) = crate::verbs::workflow_store::list_workflows(root)
        && let Some(wf) = crate::verbs::workflow_store::find_live_workflow(&workflows, feature)
    {
        let id = crate::verbs::workflow_store::wf_id(wf);
        if let Err(e) = crate::verbs::workflow_store::clear_workflow_waiting_on(root, &id) {
            log_crash(Some(root), HOOK_NAME, &waiting_on_err_message(e), ctx.source);
        }
    }
    // D4: the stale-expiry backstop for a mark left by a session that will
    // never send another prompt to clear it itself. `reap_stale_waiting_on`
    // is its own best-effort function (never returns an error to log) —
    // every record it touches is individually locked/re-verified.
    crate::verbs::workflow_store::reap_stale_waiting_on(root, now_ms() as f64);
}

fn prompt_is_human(ctx: &crate::hooks::adapter::HookContext) -> bool {
    match ctx.payload.get("prompt").and_then(Value::as_str) {
        Some(prompt) => !prompt.trim_start().starts_with("<paseo-system>"),
        None => true,
    }
}

fn waiting_on_err_message(e: crate::verbs::reservations::Err2) -> String {
    match e {
        crate::verbs::reservations::Err2::Msg(m) => m,
        crate::verbs::reservations::Err2::Ex => {
            "waiting_on clear: an exotic (unmodelable) record value".to_string()
        }
    }
}

// ─── payload parsing (adapter-normalization twin, read-only) ────────────────

fn parse_payload(raw: &str) -> Map<String, Value> {
    if raw.trim().is_empty() {
        return Map::new();
    }
    match serde_json::from_str::<Value>(raw) {
        Ok(Value::Object(m)) => m,
        _ => Map::new(),
    }
}

// ─── JS value helpers ───────────────────────────────────────────────────────

fn js_truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().map(|f| f != 0.0 && !f.is_nan()).unwrap_or(true),
        Value::String(s) => !s.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

/// `value ?? null` — missing key and JSON null both land on Null.
fn nullish_or_null(v: Option<&Value>) -> Value {
    match v {
        None | Some(Value::Null) => Value::Null,
        Some(other) => other.clone(),
    }
}

/// compaction.mjs `norm` / the hooks' session-id trim: string && trim || null.
fn norm(v: Option<&Value>) -> Option<String> {
    match v {
        Some(Value::String(s)) if !s.trim().is_empty() => Some(s.trim().to_string()),
        _ => None,
    }
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn iso_from_ms(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms)
        .map(|dt| dt.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string())
        .unwrap_or_else(now_iso)
}

/// JS Date.parse for the ISO shapes bee writes (toISOString output plus the
/// date-only form). Anything else is NaN → None.
fn date_parse_ms(s: &str) -> Option<i64> {
    if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(s) {
        return Some(dt.timestamp_millis());
    }
    if let Ok(d) = chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d") {
        return d.and_hms_opt(0, 0, 0).map(|ndt| ndt.and_utc().timestamp_millis());
    }
    None
}

fn sha256_hex(input: &str) -> String {
    let mut h = Sha256::new();
    h.update(input.as_bytes());
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

// SHA-1 (inject.mjs stableHash) — implemented in-file; the workspace only
// ships sha2 and Cargo.toml is out of this cell's write scope.
fn sha1_hex(input: &str) -> String {
    let data = input.as_bytes();
    let ml = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&ml.to_be_bytes());
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 80];
        for (i, word) in chunk.chunks(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
        for (i, wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A827999u32),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                _ => (b ^ c ^ d, 0xCA62C1D6),
            };
            let tmp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(*wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = tmp;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

// ─── preflight-flavored JSON read ───────────────────────────────────────────

// plan() must still be able to return Delegate having emitted NOTHING (a
// shape-wrong lane and a non-object inject cache both delegate AFTER other
// reads have run), so a corrupt-JSON warning discovered during plan() is
// QUEUED and released by execute(), the moment the run is committed to native.
enum PlanWarn {
    /// crate::fsutil::warn_corrupt_json for this file.
    CorruptJson(PathBuf),
    /// A ready-made line (readLane's own deterministic warn).
    Line(String),
}

thread_local! {
    static PLAN_WARNINGS: std::cell::RefCell<Vec<PlanWarn>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

fn queue_plan_warning(w: PlanWarn) {
    PLAN_WARNINGS.with(|q| q.borrow_mut().push(w));
}

fn flush_plan_warnings() {
    let queued = PLAN_WARNINGS.with(|q| q.borrow_mut().drain(..).collect::<Vec<_>>());
    for w in queued {
        match w {
            PlanWarn::CorruptJson(file) => crate::fsutil::warn_corrupt_json(&file),
            PlanWarn::Line(line) => eprint!("{line}"),
        }
    }
}

fn clear_plan_warnings() {
    PLAN_WARNINGS.with(|q| q.borrow_mut().clear());
}

/// fsutil.mjs readJson: Missing → None; Corrupt → queue one warning and take
/// the `null` fallback, which every caller here reads as "absent"; Parsed →
/// value. (Still `Pf` because the callers that delegate for OTHER reasons — a
/// non-object inject cache, a shape-wrong lane — thread their Err through it.)
fn read_json_pf(file: &Path) -> Pf<Option<Value>> {
    match read_json(file) {
        ReadJson::Missing => Ok(None),
        ReadJson::Corrupt => {
            queue_plan_warning(PlanWarn::CorruptJson(file.to_path_buf()));
            Ok(None)
        }
        ReadJson::Parsed(v) => Ok(Some(v)),
    }
}

/// Node path.relative for the shape readLane's warn needs (file under root).
fn path_relative(root: &Path, file: &Path) -> String {
    match crate::path_identity::strip_root_lexical(file, root) {
        Some(rel) => rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join(std::path::MAIN_SEPARATOR_STR),
        None => file.display().to_string(),
    }
}

/// state.mjs readLane's own (deterministic, never V8-worded) skip warn, which
/// Node prints ON TOP of readJson's when a lane record will not parse.
fn queue_corrupt_lane_warning(root: &Path, file: &Path) {
    let rel = path_relative(root, file);
    queue_plan_warning(PlanWarn::Line(format!(
        "readLane: skipping corrupt lane record \"{rel}\" for display \u{2014} mutations through readLaneStrict will refuse loudly. FIX: inspect/restore the file (e.g. \"git checkout -- {rel}\").\n"
    )));
}

// ─── state.mjs: readState / lanes / resolvePipeline ─────────────────────────

/// The slice of a pipeline record (state.json or a lane record) the
/// reminder and the nudge consume.
#[derive(Clone)]
struct StateRecord {
    phase: Value,
    feature: Value,
    mode: Value,
    /// approved_gates after `{ ...defaults, ...(overlay || {}) }` for the
    /// four gate names this hook queries. A truthy non-map overlay spreads
    /// only index/char keys in JS, so the named gates read as the defaults.
    gates: Map<String, Value>,
}

fn default_gates() -> Map<String, Value> {
    let mut m = Map::new();
    for g in GATE_NAMES {
        m.insert(g.to_string(), Value::Bool(false));
    }
    m
}

fn merged_gates(overlay: Option<&Value>) -> Map<String, Value> {
    let mut gates = default_gates();
    if let Some(Value::Object(over)) = overlay {
        for (k, v) in over {
            gates.insert(k.clone(), v.clone());
        }
    }
    gates
}

/// state.mjs coerceLegacyPhase (D13): 'validating' → 'planning'.
fn coerce_legacy_phase(phase: Value) -> Value {
    if phase == Value::String("validating".into()) {
        Value::String("planning".into())
    } else {
        phase
    }
}

/// state.mjs readState — fail-open display read over .bee/state.json.
fn read_state(root: &Path) -> Pf<StateRecord> {
    let parsed = read_json_pf(&root.join(".bee").join("state.json"))?;
    let state = match parsed {
        Some(Value::Object(m)) => m,
        _ => {
            // defaultState()
            return Ok(StateRecord {
                phase: Value::String("idle".into()),
                feature: Value::Null,
                mode: Value::Null,
                gates: default_gates(),
            });
        }
    };
    let pick = |key: &str, default: Value| state.get(key).cloned().unwrap_or(default);
    Ok(StateRecord {
        phase: coerce_legacy_phase(pick("phase", Value::String("idle".into()))),
        feature: pick("feature", Value::Null),
        mode: pick("mode", Value::Null),
        gates: merged_gates(state.get("approved_gates").filter(|v| js_truthy(v))),
    })
}

/// claims.mjs requireId's validity predicate (plain id, no separators/..).
fn is_plain_id(id: &str) -> bool {
    let id = id.trim();
    !id.is_empty() && !id.contains('/') && !id.contains('\\') && !id.contains("..")
}

/// claims.mjs readSession — fail-open. Corrupt record file → delegate.
fn read_session(control_root: &Path, session_id: &str) -> Pf<Option<Map<String, Value>>> {
    let sid = session_id.trim();
    if !is_plain_id(sid) {
        return Ok(None); // sessionPath throws; readSession catches → null
    }
    let file = control_root.join(".bee").join("sessions").join(format!("{sid}.json"));
    let Some(parsed) = read_json_pf(&file)? else { return Ok(None) };
    match parsed {
        Value::Object(m) if m.get("id").and_then(Value::as_str) == Some(sid) => Ok(Some(m)),
        _ => Ok(None),
    }
}

/// state.mjs laneRecordFrom + readLane. Corrupt JSON is native: readJson's
/// warn, then laneRecordFrom(null) → readLane's own warn, then null → the
/// LANE_CORRUPT refusal, which this hook already handles exactly like
/// LANE_MISSING (reminder falls back to readState, nudge silent). A record
/// that PARSES but has the wrong shape still delegates — that arm is about
/// JS-shape exotica, not V8 text.
fn read_lane_record(control_root: &Path, feature: &str) -> Pf<Option<StateRecord>> {
    let file = control_root.join(".bee").join("lanes").join(format!("{feature}.json"));
    if !file.exists() {
        return Ok(None); // LANE_MISSING — typed refusal, no warning
    }
    let parsed = match read_json(&file) {
        ReadJson::Missing => return Err(NeedsNode), // vanished mid-read: unreachable, be safe
        ReadJson::Corrupt => {
            queue_plan_warning(PlanWarn::CorruptJson(file.clone()));
            queue_corrupt_lane_warning(control_root, &file);
            return Ok(None); // LANE_CORRUPT → Pipeline::Refused
        }
        ReadJson::Parsed(v) => v,
    };
    let Value::Object(lane) = parsed else { return Err(NeedsNode) }; // readLane warns
    if lane.get("feature").and_then(Value::as_str) != Some(feature) {
        return Err(NeedsNode); // feature mismatch → readLane warns
    }
    let pick = |key: &str, default: Value| lane.get(key).cloned().unwrap_or(default);
    Ok(Some(StateRecord {
        phase: coerce_legacy_phase(pick("phase", Value::String("idle".into()))),
        feature: pick("feature", Value::String(feature.to_string())),
        mode: pick("mode", Value::Null),
        gates: merged_gates(lane.get("approved_gates").filter(|v| js_truthy(v))),
    }))
}

enum Pipeline {
    Ok(Box<StateRecord>),
    /// LANE_INVALID / LANE_MISSING / LANE_CORRUPT-adjacent typed refusal:
    /// the reminder falls back to readState, the nudge goes silent.
    Refused,
}

/// state.mjs resolvePipeline — session record → bound lane → default state.
fn resolve_pipeline(root: &Path, control_root: &Path, session_id: Option<&str>) -> Pf<Pipeline> {
    let Some(sid) = session_id else {
        return Ok(Pipeline::Ok(Box::new(read_state(root)?)));
    };
    let Some(session) = read_session(control_root, sid)? else {
        return Ok(Pipeline::Ok(Box::new(read_state(root)?)));
    };
    let bound = match session.get("lane") {
        Some(Value::String(s)) if !s.trim().is_empty() => s.trim().to_string(),
        _ => return Ok(Pipeline::Ok(Box::new(read_state(root)?))),
    };
    if !is_plain_id(&bound) {
        return Ok(Pipeline::Refused); // LANE_INVALID
    }
    match read_lane_record(control_root, &bound)? {
        Some(record) => Ok(Pipeline::Ok(Box::new(record))),
        None => Ok(Pipeline::Refused), // LANE_MISSING
    }
}

/// state.mjs resolveRootsCore/resolveContext/controlRootFor — the ordinary
/// arm only; a linked-worktree `.git` FILE marker delegates (grants +
/// possibly-throwing validation live there).
fn control_root_for_state(root: &Path) -> Pf<PathBuf> {
    // Nearest-ancestor onboarding marker (fixture rule): onboarding.json
    // present AND no .git at that level wins outright.
    let mut dir = root.to_path_buf();
    loop {
        if dir.join(".bee").join("onboarding.json").exists() && !dir.join(".git").exists() {
            return Ok(dir);
        }
        match dir.parent() {
            Some(p) => dir = p.to_path_buf(),
            None => break,
        }
    }
    // locateGitRoot walk-up.
    let mut dir = root.to_path_buf();
    let located = loop {
        if dir.join(".git").exists() {
            break Some(dir.clone());
        }
        match dir.parent() {
            Some(p) => dir = p.to_path_buf(),
            None => break None,
        }
    };
    let Some(work_root) = located else {
        // No git root: fall back to any onboarding marker; else controlRoot
        // is null and controlRootFor returns `root` itself.
        let mut dir = root.to_path_buf();
        loop {
            if dir.join(".bee").join("onboarding.json").exists() {
                return Ok(dir);
            }
            match dir.parent() {
                Some(p) => dir = p.to_path_buf(),
                None => return Ok(root.to_path_buf()),
            }
        }
    };
    let marker = work_root.join(".git");
    match std::fs::metadata(&marker) {
        Ok(meta) if meta.is_file() => Err(NeedsNode), // linked worktree arm
        Ok(_) => Ok(work_root),
        Err(_) => Err(NeedsNode), // statSync throw — unreachable-ish, be safe
    }
}

/// state.mjs resolveProductRoot's warning predicate: a configured
/// product_root that is non-string, or names a missing directory, makes
/// every resolveContext call warn to stderr → delegate.
fn product_root_would_warn(base: &Path, config: &Map<String, Value>) -> bool {
    match config.get("product_root") {
        None | Some(Value::Null) => false,
        Some(Value::String(s)) if s.is_empty() => false,
        Some(Value::String(s)) => {
            let p = PathBuf::from(s);
            let resolved = if p.is_absolute() { p } else { base.join(p) };
            !resolved.is_dir()
        }
        Some(_) => true,
    }
}

/// reservations.mjs findMainRoot ?? root — fail-open, never throws; the
/// ordinary arm returns the nearest git root. A linked-worktree marker file
/// is unreachable here (the hook already delegated on that topology).
fn control_root_for_leases(root: &Path) -> PathBuf {
    let mut dir = root.to_path_buf();
    loop {
        let marker = dir.join(".git");
        if marker.exists() {
            return match std::fs::metadata(&marker) {
                Ok(meta) if !meta.is_file() => dir,
                _ => root.to_path_buf(), // file marker/unreadable → fail open to root
            };
        }
        match dir.parent() {
            Some(p) => dir = p.to_path_buf(),
            None => return root.to_path_buf(),
        }
    }
}

// ─── inject.mjs: reminder + inject cache ────────────────────────────────────

/// inject.mjs visibleGates (codex-loop advisor #54).
fn visible_gates(record: &StateRecord) -> Vec<&'static str> {
    if matches!(&record.phase, Value::String(s) if NO_WORK_PHASES.contains(&s.as_str())) {
        return Vec::new();
    }
    if record.phase == Value::String("reviewing".into()) {
        GATE_NAMES.to_vec()
    } else {
        GATE_NAMES.iter().copied().filter(|g| *g != "review").collect()
    }
}

/// inject.mjs firstOpenGate.
fn first_open_gate(record: &StateRecord) -> Option<&'static str> {
    visible_gates(record)
        .into_iter()
        .find(|g| record.gates.get(*g) != Some(&Value::Bool(true)))
}

fn task_record(record: &Map<String, Value>) -> StateRecord {
    let pick = |key: &str| record.get(key).cloned().unwrap_or(Value::Null);
    StateRecord {
        phase: pick("phase"),
        feature: pick("feature"),
        mode: pick("mode"),
        gates: merged_gates(record.get("approved_gates").filter(|v| js_truthy(v))),
    }
}

fn prompt_reminder(
    root: &Path,
    control_root: &Path,
    session_id: Option<&str>,
    triggers_due: usize,
) -> Pf<(String, String)> {
    let mut lines = match crate::verbs::next_step::session_scope(root, session_id) {
        crate::verbs::next_step::Scope::Task(task) => {
            let handoff = crate::hooks::session_preamble::read_handoff(root);
            let step = crate::verbs::next_step::resolve(root, &task, handoff.as_ref());
            let waits = step.standing == crate::verbs::next_step::Standing::Settled
                && crate::verbs::next_step::handoff_in_scope(&task, handoff.as_ref()).is_some();
            task_lines(&task_record(&task), &step.text, waits, Some(root), Some(control_root))
        }
        crate::verbs::next_step::Scope::NoTask => vec![no_task_line(&read_state(root)?.feature)],
        crate::verbs::next_step::Scope::BrokenBinding(lane) => {
            vec![format!("bee: {}", crate::verbs::next_step::broken_binding_line(&lane))]
        }
    };
    if triggers_due > 0 {
        lines.push(format!("triggers due: {triggers_due} — bee triggers list --due"));
    }
    let text = lines.join("\n");
    let hash = sha1_hex(&text);
    Ok((text, hash))
}

fn no_task_line(default_feature: &Value) -> String {
    let named = match default_feature {
        Value::String(s) if !s.trim().is_empty() => s.trim(),
        _ => "none",
    };
    format!("bee: no task is bound to this session (default record: {named}) — `bee route` for new work.")
}

fn task_lines(
    record: &StateRecord,
    next_text: &str,
    handoff_waits: bool,
    root: Option<&Path>,
    control_root: Option<&Path>,
) -> Vec<String> {
    let mode = nullish_or_null(Some(&record.mode));
    let gate = first_open_gate(record);

    let feature_str = match &record.feature {
        Value::String(s) if !s.trim().is_empty() => Some(s.trim()),
        _ => None,
    };
    let execution_gate_approved = matches!(record.gates.get("execution"), Some(Value::Bool(true)));
    let is_main = root.is_none() || root == control_root;
    let granted_worktree_id = if is_main {
        feature_str
            .and_then(|f| {
                control_root.and_then(|cr| crate::verbs::status_full::find_unmerged_granted_worktree_for_feature(cr, f))
            })
            .map(|(id, _)| id)
    } else {
        None
    };
    let ready_count = if execution_gate_approved {
        feature_str
            .and_then(|f| control_root.and_then(|cr| crate::verbs::cells::ready_cells(cr, Some(f)).ok()))
            .map(|cells| cells.len())
            .unwrap_or(0)
    } else {
        0
    };
    let caller = crate::session_identity::locate_caller();
    let caller_runtime = caller.as_ref().map(|c| c.runtime.as_str());

    let facts = crate::verbs::status_full::NextOpFacts {
        wayfinding_resume: false,
        handoff: false,
        ready_count,
        execution_gate_approved,
        feature: feature_str,
        granted_worktree_id: granted_worktree_id.as_deref(),
        caller_runtime,
        control_root,
    };
    let next_op = crate::verbs::status_full::next_operation(&facts);

    let mut lines = vec![format!(
        "bee: phase={}{}",
        jsjson::js_to_string(&record.phase),
        if js_truthy(&mode) {
            format!(" mode={}", jsjson::js_to_string(&mode))
        } else {
            String::new()
        }
    )];
    if !next_text.is_empty() {
        lines.push(format!("next: {next_text}"));
    }
    if handoff_waits {
        lines.push("handoff: present it and WAIT — bee state handoff show".to_string());
    }
    if let Some(cmd) = &next_op.command {
        let run_from = next_op
            .run_from
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        lines.push(format!("run: {cmd} (from {run_from})"));
    }
    if let Some(g) = gate {
        lines.push(format!("gate pending: {g}"));
    }
    lines
}

fn inject_cache_path(root: &Path) -> PathBuf {
    root.join(".bee").join("cache").join("inject-cache.json")
}

fn legacy_inject_cache_path(root: &Path) -> PathBuf {
    root.join(".bee").join(".inject-cache.json")
}

/// inject.mjs's cache read chain:
/// `readJson(new, null) || readJson(legacy, {}) || {}` — a corrupt cache warns
/// and reads as absent, so the chain falls through to the legacy location and
/// then to `{}` (every key re-injects once, which is the intended fail-open).
/// A non-object cache value still delegates: strict-mode property assignment
/// on it would THROW in markInjected, which is JS exotica, not V8 text.
fn read_inject_cache(root: &Path) -> Pf<Map<String, Value>> {
    let primary = read_json_pf(&inject_cache_path(root))?;
    let value = match primary {
        Some(v) if js_truthy(&v) => v,
        _ => match read_json_pf(&legacy_inject_cache_path(root))? {
            Some(v) if js_truthy(&v) => v,
            _ => Value::Object(Map::new()),
        },
    };
    match value {
        Value::Object(m) => Ok(m),
        _ => Err(NeedsNode),
    }
}

/// inject.mjs shouldInject: hash changed, or >30 min since last injection.
fn should_inject(cache: &Map<String, Value>, key: &str, hash: &str, now: i64) -> bool {
    let Some(entry) = cache.get(key).filter(|v| js_truthy(v)) else {
        return true;
    };
    if entry.get("hash").and_then(Value::as_str) != Some(hash) {
        return true;
    }
    let Some(last) = entry.get("at").and_then(Value::as_str).and_then(date_parse_ms) else {
        return true;
    };
    now - last > INJECT_INTERVAL_MS
}

/// inject.mjs markInjected — re-reads the chain, sets the key, writes the
/// new location atomically, prunes the legacy file. Any write error maps to
/// the .mjs's throw (caller crash-logs).
fn mark_injected(root: &Path, key: &str, hash: &str) -> Result<(), String> {
    // Re-read the same chain shouldInject uses — the .mjs reads afresh in both
    // functions, so this readJson pair warns for itself just as Node's did.
    let read_or_warn = |file: PathBuf| -> Option<Value> {
        let read = read_json(&file);
        if matches!(read, ReadJson::Corrupt) {
            crate::fsutil::warn_corrupt_json(&file);
        }
        match read {
            ReadJson::Parsed(v) if js_truthy(&v) => Some(v),
            _ => None,
        }
    };
    let primary = read_or_warn(inject_cache_path(root));
    let value = primary
        .or_else(|| read_or_warn(legacy_inject_cache_path(root)))
        .unwrap_or_else(|| Value::Object(Map::new()));
    let mut cache = match value {
        Value::Object(m) => m,
        _ => return Err("TypeError: cannot set property on non-object inject cache".to_string()),
    };
    let mut entry = Map::new();
    entry.insert("hash".into(), Value::String(hash.to_string()));
    entry.insert("at".into(), Value::String(now_iso()));
    cache.insert(key.to_string(), Value::Object(entry));
    write_json_atomic(&inject_cache_path(root), &Value::Object(cache))
        .map_err(|e| format!("Error: {e}"))?;
    let _ = std::fs::remove_file(legacy_inject_cache_path(root));
    Ok(())
}

// ─── compaction.mjs: anchorMissing + cell/claim attribution ─────────────────

/// cells.mjs listCells (top-level arm, includeArchived:false): every parsed
/// non-null object/array under .bee/cells/*.json. Corrupt → delegate.
fn list_cells_top(root: &Path) -> Pf<Vec<Value>> {
    let dir = root.join(".bee").join("cells");
    let Ok(entries) = std::fs::read_dir(&dir) else { return Ok(Vec::new()) };
    let mut cells = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.ends_with(".json") {
            continue;
        }
        if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            continue;
        }
        if let Some(cell) = read_json_pf(&entry.path())?
            && js_truthy(&cell) && (cell.is_object() || cell.is_array()) {
                cells.push(cell);
            }
    }
    // listCells sorts by String(id).localeCompare(.., 'en', {numeric:true});
    // the order is unobservable downstream (see module header) — a natural
    // case-insensitive sort keeps map insertion deterministic.
    cells.sort_by(|a, b| {
        natural_cmp(
            &jsjson::js_to_string(a.get("id").unwrap_or(&Value::Null)),
            &jsjson::js_to_string(b.get("id").unwrap_or(&Value::Null)),
        )
    });
    Ok(cells)
}

/// Approximation of localeCompare('en', {numeric: true}) for cell ids.
fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let (la, lb) = (a.to_lowercase(), b.to_lowercase());
    let mut ia = la.chars().peekable();
    let mut ib = lb.chars().peekable();
    loop {
        match (ia.peek().copied(), ib.peek().copied()) {
            (None, None) => return a.cmp(b),
            (None, Some(_)) => return std::cmp::Ordering::Less,
            (Some(_), None) => return std::cmp::Ordering::Greater,
            (Some(ca), Some(cb)) => {
                if ca.is_ascii_digit() && cb.is_ascii_digit() {
                    let mut na = String::new();
                    while let Some(c) = ia.peek().copied() {
                        if c.is_ascii_digit() {
                            na.push(c);
                            ia.next();
                        } else {
                            break;
                        }
                    }
                    let mut nb = String::new();
                    while let Some(c) = ib.peek().copied() {
                        if c.is_ascii_digit() {
                            nb.push(c);
                            ib.next();
                        } else {
                            break;
                        }
                    }
                    let va: u128 = na.parse().unwrap_or(u128::MAX);
                    let vb: u128 = nb.parse().unwrap_or(u128::MAX);
                    match va.cmp(&vb) {
                        std::cmp::Ordering::Equal => {}
                        other => return other,
                    }
                } else {
                    match ca.cmp(&cb) {
                        std::cmp::Ordering::Equal => {
                            ia.next();
                            ib.next();
                        }
                        other => return other,
                    }
                }
            }
        }
    }
}

/// claims.mjs readClaim — a corrupt claim warns and reads as "no claim". An
/// invalid id (requireId would throw) reads as None here; callers that need
/// the throw handle it themselves.
fn read_claim(control_root: &Path, cell_id: &str) -> Pf<Option<Value>> {
    if !is_plain_id(cell_id) {
        return Ok(None);
    }
    let file = control_root.join(".bee").join("claims").join(format!("{cell_id}.json"));
    match read_json_pf(&file)? {
        Some(v) if js_truthy(&v) && (v.is_object() || v.is_array()) => Ok(Some(v)),
        _ => Ok(None),
    }
}

/// cells.mjs readCell — active file first, then the archive fallback.
/// ID_PATTERN: /^[A-Za-z0-9][A-Za-z0-9._-]*$/.
fn read_cell(root: &Path, id: &str) -> Pf<Option<Value>> {
    let mut chars = id.chars();
    let head_ok = chars.next().map(|c| c.is_ascii_alphanumeric()).unwrap_or(false);
    let rest_ok = id.chars().skip(1).all(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
    if !head_ok || !rest_ok {
        return Ok(None);
    }
    let cells_dir = root.join(".bee").join("cells");
    if let Some(v) = read_json_pf(&cells_dir.join(format!("{id}.json")))?
        && !v.is_null() {
            return Ok(Some(v));
        }
    let archive = cells_dir.join("archive");
    let Ok(entries) = std::fs::read_dir(&archive) else { return Ok(None) };
    for entry in entries.flatten() {
        if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            continue;
        }
        if let Some(v) = read_json_pf(&entry.path().join(format!("{id}.json")))?
            && !v.is_null() {
                return Ok(Some(v));
            }
    }
    Ok(None)
}

fn claim_session_of(claim: &Value) -> Option<String> {
    norm(claim.get("session"))
}

/// compaction.mjs attributedToSession.
fn attributed_to_session(
    root: &Path,
    control_root: &Path,
    cell: &Value,
    session: Option<&str>,
) -> Pf<bool> {
    let _ = root;
    let trace_session = norm(cell.get("trace").and_then(|t| t.get("claim_session")));
    let cell_id = cell.get("id").and_then(Value::as_str).unwrap_or("");
    if let Some(s) = session {
        if trace_session.as_deref() == Some(s) {
            return Ok(true);
        }
        let claim = read_claim(control_root, cell_id)?;
        return Ok(claim
            .as_ref()
            .and_then(claim_session_of)
            .as_deref()
            == Some(s));
    }
    if trace_session.is_some() {
        return Ok(false);
    }
    if cell.get("status").and_then(Value::as_str) != Some("claimed") {
        return Ok(false);
    }
    let claim = read_claim(control_root, cell_id)?;
    Ok(match claim {
        None => true,
        Some(c) => claim_session_of(&c).is_none(),
    })
}

/// compaction.mjs claimStoreCellIds.
fn claim_store_cell_ids(control_root: &Path, session: &str) -> Pf<Vec<String>> {
    let dir = control_root.join(".bee").join("claims");
    let Ok(entries) = std::fs::read_dir(&dir) else { return Ok(Vec::new()) };
    let mut ids = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(id) = name.strip_suffix(".json") else { continue };
        if let Some(claim) = read_claim(control_root, id)?
            && claim_session_of(&claim).as_deref() == Some(session) {
                ids.push(id.to_string());
            }
    }
    Ok(ids)
}

/// compaction.mjs sessionOwnedCells + claimedCells (status == 'claimed').
fn claimed_cells(root: &Path, control_root: &Path, session: Option<&str>) -> Pf<Vec<Value>> {
    let mut owned: Vec<(String, Value)> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for cell in list_cells_top(root)? {
        let Some(id) = cell.get("id").and_then(Value::as_str).map(str::to_string) else {
            continue;
        };
        if attributed_to_session(root, control_root, &cell, session)?
            && seen.insert(id.clone()) {
                owned.push((id, cell));
            }
    }
    if let Some(s) = session {
        for id in claim_store_cell_ids(control_root, s)? {
            if seen.contains(&id) {
                continue;
            }
            let cell = read_cell(root, &id)?.unwrap_or_else(|| {
                let mut m = Map::new();
                m.insert("id".into(), Value::String(id.clone()));
                m.insert("status".into(), Value::Null);
                m.insert("missing".into(), Value::Bool(true));
                Value::Object(m)
            });
            seen.insert(id.clone());
            owned.push((id, cell));
        }
    }
    Ok(owned
        .into_iter()
        .map(|(_, c)| c)
        .filter(|c| js_truthy(c) && c.get("status").and_then(Value::as_str) == Some("claimed"))
        .collect())
}

/// compaction.mjs claimedCellId — most recently claimed first, id tiebreak.
fn claimed_cell_id(cells: &[Value]) -> Option<String> {
    if cells.is_empty() {
        return None;
    }
    // String(x ?? '') — undefined/null render as '', everything else via
    // JS String() coercion.
    fn claimed_at_str(cell: &Value) -> String {
        match cell.get("trace").and_then(|t| t.get("claimed_at")) {
            None | Some(Value::Null) => String::new(),
            Some(v) => jsjson::js_to_string(v),
        }
    }
    let mut sorted: Vec<&Value> = cells.iter().collect();
    sorted.sort_by(|a, b| {
        let left = claimed_at_str(b);
        let right = claimed_at_str(a);
        if left != right {
            left.cmp(&right)
        } else {
            let ida = jsjson::js_to_string(a.get("id").unwrap_or(&Value::Null));
            let idb = jsjson::js_to_string(b.get("id").unwrap_or(&Value::Null));
            // localeCompare tiebreak — approximated case-insensitively.
            let (la, lb) = (ida.to_lowercase(), idb.to_lowercase());
            if la != lb { la.cmp(&lb) } else { ida.cmp(&idb) }
        }
    });
    sorted
        .first()
        .and_then(|c| c.get("id"))
        .map(jsjson::js_to_string)
}

// ─── intent.mjs: anchor presence ────────────────────────────────────────────

/// intent.mjs sanitizeIntentKey.
fn sanitize_intent_key(key: &str) -> String {
    let raw = key.trim();
    if raw.is_empty() {
        return "default".to_string();
    }
    // /[^A-Za-z0-9._-]+/g → '-'
    let mut safe = String::new();
    let mut in_bad = false;
    for c in raw.chars() {
        if c.is_ascii_alphanumeric() || "._-".contains(c) {
            safe.push(c);
            in_bad = false;
        } else if !in_bad {
            safe.push('-');
            in_bad = true;
        }
    }
    // ^[-.]+ stripped
    let safe = safe.trim_start_matches(['-', '.']).to_string();
    // -+$ stripped
    let safe = safe.trim_end_matches('-').to_string();
    let safe: String = safe.chars().take(120).collect();
    if safe.is_empty() { "default".to_string() } else { safe }
}

/// intent.mjs readIntent — presence only (normalizeAnchor's one hard
/// requirement: a non-array object whose `request` is a non-blank string).
fn intent_anchor_present(
    root: &Path,
    state: &StateRecord,
    session_id: Option<&str>,
) -> Pf<bool> {
    // intentKeyCandidates: active feature (phase-gated) → session → default.
    let mut candidates: Vec<String> = Vec::new();
    let no_work = matches!(&state.phase, Value::String(s) if NO_WORK_PHASES.contains(&s.as_str()));
    let feature = if no_work { None } else { norm(Some(&state.feature)) };
    if let Some(f) = feature {
        candidates.push(sanitize_intent_key(&f));
    }
    if let Some(sid) = session_id
        && !sid.trim().is_empty() {
            candidates.push(sanitize_intent_key(sid));
        }
    candidates.push("default".to_string());
    let mut uniq: Vec<String> = Vec::new();
    for c in candidates {
        if !uniq.contains(&c) {
            uniq.push(c);
        }
    }
    for key in uniq {
        let file = root.join(".bee").join("intent").join(format!("{key}.json"));
        if let Some(Value::Object(raw)) = read_json_pf(&file)?
            && matches!(raw.get("request"), Some(Value::String(s)) if !s.trim().is_empty()) {
                return Ok(true);
            }
    }
    Ok(false)
}

/// compaction.mjs anchorMissing → Some((message, dedup hash)) | None.
fn anchor_missing(
    root: &Path,
    control_root: &Path,
    pipeline: &Pipeline,
    session_id: Option<&str>,
) -> Pf<Option<(String, String)>> {
    let session = session_id.map(str::trim).filter(|s| !s.is_empty());
    let Pipeline::Ok(record) = pipeline else { return Ok(None) };
    let phase = nullish_or_null(Some(&record.phase));
    if !js_truthy(&phase) {
        return Ok(None);
    }
    if matches!(&phase, Value::String(s) if NO_WORK_PHASES.contains(&s.as_str())) {
        return Ok(None);
    }
    let cells = claimed_cells(root, control_root, session)?;
    let execution_approved = record.gates.get("execution") == Some(&Value::Bool(true));
    if cells.is_empty() && !execution_approved {
        return Ok(None);
    }
    // readIntent uses readState(root) for the active feature, NOT the lane
    // record (intent.mjs activeFeature).
    let state = read_state(root)?;
    if intent_anchor_present(root, &state, session)? {
        return Ok(None);
    }
    let cell = if cells.is_empty() { None } else { claimed_cell_id(&cells) };
    let feature = nullish_or_null(Some(&record.feature));
    let feature_truthy = js_truthy(&feature);
    let hash = format!(
        "{}:{}:{}",
        session.unwrap_or(""),
        if feature.is_null() { String::new() } else { jsjson::js_to_string(&feature) },
        cell.clone().unwrap_or_default(),
    );
    let mut message = String::from("bee: work is active and NO INTENT ANCHOR is stored");
    if feature_truthy {
        message.push_str(&format!(" (feature={}", jsjson::js_to_string(&feature)));
        if let Some(c) = &cell
            && !c.is_empty() {
                message.push_str(&format!(" cell={c}"));
            }
        message.push(')');
    }
    message.push_str(". ");
    message.push_str(
        "The objective lives only in this conversation — the first thing a compaction compresses. \
Write it down VERBATIM now: ",
    );
    message.push_str(ANCHOR_NUDGE_COMMAND);
    Ok(Some((message, hash)))
}

// ─── lock.mjs: store locks (once-sync + maxAttempts:1 flavors) ──────────────

/// lock.mjs sanitizeLockName: unsafe chars → '_', plus sha256(name)[0..8].
fn sanitize_lock_name(name: &str) -> String {
    let sanitized: String = name
        .chars()
        .map(|c| {
            if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || (c as u32) < 0x20 {
                '_'
            } else {
                c
            }
        })
        .collect();
    format!("{sanitized}-{}", &sha256_hex(name)[..8])
}

fn lock_file_path(root: &Path, name: &str) -> PathBuf {
    root.join(".bee").join("locks").join(format!("{}.lock", sanitize_lock_name(name)))
}

fn env_session_id() -> Option<String> {
    crate::session_identity::env_session_id()
}

fn read_holder(lock_path: &Path) -> Option<Value> {
    let text = std::fs::read_to_string(lock_path).ok()?;
    serde_json::from_str::<Value>(&text).ok()
}

/// lock.mjs isPidAlive — null-signal probe.
fn is_pid_alive(pid: &Value) -> bool {
    let n = match pid {
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::String(s) => s.trim().parse::<f64>().unwrap_or(f64::NAN),
        _ => f64::NAN,
    };
    if !n.is_finite() || n.fract() != 0.0 || n <= 0.0 {
        return false;
    }
    let pid = n as u32;
    pid_alive_os(pid)
}

#[cfg(windows)]
fn pid_alive_os(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ACCESS_DENIED};
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if !handle.is_null() {
            CloseHandle(handle);
            true
        } else {
            GetLastError() == ERROR_ACCESS_DENIED
        }
    }
}

#[cfg(unix)]
fn pid_alive_os(pid: u32) -> bool {
    let ok = unsafe { libc::kill(pid as i32, 0) } == 0;
    ok || std::io::Error::last_os_error().raw_os_error() != Some(libc::ESRCH)
}

fn random_token(bytes: usize) -> String {
    // No rand crate in-tree: hash pid + monotonic + wall clock + a counter.
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seed = format!(
        "{}-{}-{}-{:?}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed),
        nanos,
        std::time::Instant::now(),
    );
    sha256_hex(&seed)[..bytes * 2].to_string()
}

fn try_acquire(lock_path: &Path, body: &Value) -> Result<bool, String> {
    let content = format!("{}\n", jsjson::stringify(body));
    match std::fs::OpenOptions::new().write(true).create_new(true).open(lock_path) {
        Ok(mut f) => {
            use std::io::Write;
            f.write_all(content.as_bytes()).map_err(|e| format!("Error: {e}"))?;
            Ok(true)
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
        Err(e) => Err(format!("Error: {e}")),
    }
}

fn same_holder_identity(a: Option<&Value>, b: Option<&Value>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) if js_truthy(a) && js_truthy(b) => {
            a.get("pid") == b.get("pid") && a.get("token") == b.get("token") && a.get("ts") == b.get("ts")
        }
        _ => false,
    }
}

/// lock.mjs tryStaleTakeover (sync flavor): mtime + pid-liveness rule, then
/// the rename-verify-settle dance.
fn try_stale_takeover(lock_path: &Path, now_ms: i64) -> bool {
    let Ok(meta) = std::fs::metadata(lock_path) else { return false };
    let mtime_ms = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as f64)
        .unwrap_or(f64::MAX);
    let age = now_ms as f64 - mtime_ms;
    if age <= LOCK_STALE_MS {
        return false;
    }
    let holder_before = read_holder(lock_path);
    if age <= LOCK_HARD_STALE_MS {
        let pid = holder_before
            .as_ref()
            .filter(|h| h.is_object())
            .and_then(|h| h.get("pid"))
            .cloned()
            .unwrap_or(Value::Null);
        if is_pid_alive(&pid) {
            return false;
        }
    }
    // performTakeoverClaim
    if !same_holder_identity(read_holder(lock_path).as_ref(), holder_before.as_ref()) {
        return false;
    }
    let stale_path = PathBuf::from(format!(
        "{}.stale-{}-{}-{}",
        lock_path.display(),
        std::process::id(),
        now_ms,
        random_token(4),
    ));
    if std::fs::rename(lock_path, &stale_path).is_err() {
        return false; // ENOENT: another racer consumed it — normal loss
    }
    let holder_after = read_holder(&stale_path);
    // settleTakeover
    if same_holder_identity(holder_after.as_ref(), holder_before.as_ref()) {
        let _ = std::fs::remove_file(&stale_path);
        return true;
    }
    if std::fs::metadata(lock_path).is_err()
        && std::fs::rename(&stale_path, lock_path).is_ok() {
            return false;
        }
    let _ = std::fs::remove_file(&stale_path);
    false
}

fn append_contention_telemetry(root: &Path, record: &Value) {
    let logs = root.join(".bee").join("logs");
    if std::fs::create_dir_all(&logs).is_err() {
        return;
    }
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(logs.join("contention.jsonl"))
    {
        let _ = f.write_all(format!("{}\n", jsjson::stringify(record)).as_bytes());
    }
}

fn contention_record(
    name: &str,
    session: &Option<String>,
    wait_start_ms: i64,
    holder_session: Option<Value>,
    result: &str,
) -> Value {
    let mut m = Map::new();
    m.insert("ts".into(), Value::String(now_iso()));
    m.insert("lock_name".into(), Value::String(name.to_string()));
    m.insert(
        "lock_wait_ms".into(),
        Value::Number(serde_json::Number::from((now_ms() - wait_start_ms).max(0))),
    );
    m.insert("holder_session".into(), holder_session.unwrap_or(Value::Null));
    m.insert(
        "caller_session".into(),
        session.clone().map_or(Value::Null, Value::String),
    );
    m.insert("workflow_id".into(), Value::Null);
    m.insert("workspace_id".into(), Value::Null);
    m.insert("resource".into(), Value::Null);
    m.insert("result".into(), Value::String(result.to_string()));
    Value::Object(m)
}

struct LockGuard {
    path: PathBuf,
    token: String,
    released: bool,
}

impl LockGuard {
    /// lock.mjs release(): only removes a lock this acquisition created.
    fn release(&mut self) {
        if self.released {
            return;
        }
        self.released = true;
        if let Some(holder) = read_holder(&self.path) {
            let pid_match = holder.get("pid").and_then(Value::as_u64)
                == Some(std::process::id() as u64);
            if holder.get("token").and_then(Value::as_str) == Some(self.token.as_str()) && pid_match
            {
                let _ = std::fs::remove_file(&self.path);
            }
        }
    }
}

/// lock.mjs acquireStoreLockOnceSync / withStoreLock({maxAttempts:1}) —
/// both perform exactly one acquire attempt plus one post-takeover retry;
/// they differ only in how the caller surfaces failure.
fn acquire_store_lock_once(root: &Path, name: &str) -> Result<Option<LockGuard>, String> {
    std::fs::create_dir_all(root.join(".bee").join("locks")).map_err(|e| format!("Error: {e}"))?;
    let lock_path = lock_file_path(root, name);
    let token = random_token(8);
    let session = env_session_id();
    let now = now_ms();
    let wait_start = now;
    let mut body = Map::new();
    body.insert(
        "pid".into(),
        Value::Number(serde_json::Number::from(std::process::id())),
    );
    body.insert("session".into(), session.clone().map_or(Value::Null, Value::String));
    body.insert("ts".into(), Value::String(iso_from_ms(now)));
    body.insert("token".into(), Value::String(token.clone()));

    let mut acquired = try_acquire(&lock_path, &Value::Object(body.clone()))?;
    let mut contended_holder_session: Option<Value> = None;
    if !acquired {
        if let Some(contending) = read_holder(&lock_path)
            && contending.is_object()
                && let Some(s) = contending.get("session").filter(|v| js_truthy(v)) {
                    contended_holder_session = Some(s.clone());
                }
        if try_stale_takeover(&lock_path, now) {
            body.insert("ts".into(), Value::String(now_iso()));
            acquired = try_acquire(&lock_path, &Value::Object(body))?;
        }
    }
    if !acquired {
        let holder = read_holder(&lock_path);
        let holder_session = holder
            .as_ref()
            .and_then(|h| h.get("session"))
            .filter(|v| js_truthy(v))
            .cloned()
            .or(contended_holder_session);
        append_contention_telemetry(
            root,
            &contention_record(name, &session, wait_start, holder_session, "busy"),
        );
        return Ok(None);
    }
    append_contention_telemetry(
        root,
        &contention_record(name, &session, wait_start, contended_holder_session, "acquired"),
    );
    Ok(Some(LockGuard { path: lock_path, token, released: false }))
}

// ─── claims.mjs: heartbeat + claim renewal ──────────────────────────────────

fn sessions_dir(root: &Path) -> PathBuf {
    root.join(".bee").join("sessions")
}

fn claims_dir(root: &Path) -> PathBuf {
    root.join(".bee").join("claims")
}

/// claims.mjs heartbeatStale over the touch throttle window.
fn heartbeat_stale(session: Option<&Map<String, Value>>, now: i64, stale_seconds: i64) -> bool {
    let Some(session) = session else { return true };
    let Some(beat) = session
        .get("last_heartbeat")
        .and_then(Value::as_str)
        .and_then(date_parse_ms)
    else {
        return true;
    };
    beat + stale_seconds * 1000 <= now
}

/// Session read for the execute phase (claims.mjs heartbeatTouch's own
/// readSession — a SECOND readJson in the .mjs, so it warns for itself).
fn read_session_lenient(control_root: &Path, sid: &str) -> Option<Map<String, Value>> {
    if !is_plain_id(sid) {
        return None;
    }
    let file = sessions_dir(control_root).join(format!("{}.json", sid.trim()));
    let read = read_json(&file);
    if matches!(read, ReadJson::Corrupt) {
        crate::fsutil::warn_corrupt_json(&file);
    }
    match read {
        ReadJson::Parsed(Value::Object(m))
            if m.get("id").and_then(Value::as_str) == Some(sid.trim()) =>
        {
            Some(m)
        }
        _ => None, // corrupt / shape-wrong / id-mismatch all read as "no session"
    }
}

fn write_json_retry(file: &Path, value: &Value) -> Result<(), String> {
    // claims.mjs withTransientFsRetry: bounded retry over Windows-transient
    // errors, then the original error propagates (as a hook-level "throw").
    let mut last: Option<String> = None;
    for attempt in 0..15 {
        match write_json_atomic(file, value) {
            Ok(()) => return Ok(()),
            Err(e) => {
                let transient = matches!(
                    e.kind(),
                    std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::WouldBlock
                );
                last = Some(format!("Error: {e}"));
                if !transient || attempt + 1 >= 15 {
                    return Err(last.unwrap());
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }
    }
    Err(last.unwrap_or_else(|| "Error: write failed".into()))
}

/// claims.mjs heartbeatSession (lockAttempts: 1) — typed failures
/// (LOCK_BUSY / SESSION_MISSING) are silent no-ops for the touch path; only
/// real I/O errors propagate as Err.
fn heartbeat_session(root: &Path, sid: &str, now: i64) -> Result<(), String> {
    let Some(mut guard) = acquire_store_lock_once(root, "sessions")? else {
        return Ok(()); // LOCK_BUSY — typed fail, never a throw
    };
    let result = (|| -> Result<(), String> {
        let Some(mut session) = read_session_lenient(root, sid) else {
            return Ok(()); // SESSION_MISSING — typed fail
        };
        session.insert("last_heartbeat".into(), Value::String(iso_from_ms(now)));
        // D8: a session that renews its heartbeat is no longer dead
        // (crash-swept) or closed (clean SessionEnd) — clear the mark and
        // stamp the revival (most recent only). ser-3: UserPromptSubmit is
        // the ONE heartbeat path that also revives an explicit
        // `state session release` (`released: true`) — the user speaking
        // again is the re-engage signal, unlike the PostToolUse heartbeat
        // (state_sync.rs), which deliberately leaves a released mark alone.
        let status = session.get("status").and_then(Value::as_str);
        if status == Some("dead") || status == Some("closed") {
            session.remove("status");
            session.remove("dead_at");
            session.remove("closed_at");
            session.remove("released");
            session.insert("revived_at".into(), Value::String(iso_from_ms(now)));
        }
        write_json_retry(
            &sessions_dir(root).join(format!("{}.json", sid.trim())),
            &Value::Object(session),
        )
    })();
    guard.release();
    result
}

/// claims.mjs acquireGate — single non-retrying 'wx' attempt.
fn acquire_gate(root: &Path, cell: &str, now: i64) -> Result<bool, String> {
    let gate = claims_dir(root).join(format!("{cell}.adopting"));
    let mut body = Map::new();
    body.insert(
        "pid".into(),
        Value::Number(serde_json::Number::from(std::process::id())),
    );
    body.insert("at".into(), Value::String(iso_from_ms(now)));
    match std::fs::OpenOptions::new().write(true).create_new(true).open(&gate) {
        Ok(mut f) => {
            use std::io::Write;
            f.write_all(format!("{}\n", jsjson::stringify(&Value::Object(body))).as_bytes())
                .map_err(|e| format!("Error: {e}"))?;
            Ok(true)
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
        Err(e) => Err(format!("Error: {e}")),
    }
}

fn release_gate(root: &Path, cell: &str) {
    let _ = std::fs::remove_file(claims_dir(root).join(format!("{cell}.adopting")));
}

/// claims.mjs readClaim as renewClaimTTL calls it (its own readJson, so it
/// warns for itself). A corrupt claim reads as "no claim" → never renewed.
fn read_claim_lenient(root: &Path, cell: &str) -> Option<Value> {
    let file = claims_dir(root).join(format!("{cell}.json"));
    let read = read_json(&file);
    if matches!(read, ReadJson::Corrupt) {
        crate::fsutil::warn_corrupt_json(&file);
    }
    match read {
        ReadJson::Parsed(v) if js_truthy(&v) && (v.is_object() || v.is_array()) => Some(v),
        _ => None,
    }
}

/// claims.mjs renewClaimTTL — same-session-only claimed_at refresh under
/// the per-claim gate. An id requireId would refuse mirrors the Node throw.
fn renew_claim_ttl(root: &Path, sid: &str, now: i64) -> Result<(), String> {
    if !is_plain_id(sid) {
        return Err("Error: session id must be a plain id (no path separators).".to_string());
    }
    let Ok(entries) = std::fs::read_dir(claims_dir(root)) else { return Ok(()) };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(cell) = name.strip_suffix(".json") else { continue };
        if !is_plain_id(cell) {
            // readClaim → claimPath → requireId throws, unwrapped here.
            return Err("Error: cell id must be a plain id (no path separators).".to_string());
        }
        let preview = read_claim_lenient(root, cell);
        if preview.as_ref().and_then(claim_session_of).as_deref() != Some(sid) {
            continue;
        }
        if !acquire_gate(root, cell, now)? {
            continue; // skipped — never waited on
        }
        let result = (|| -> Result<(), String> {
            if let Some(claim) = read_claim_lenient(root, cell)
                && claim_session_of(&claim).as_deref() == Some(sid)
                    && let Value::Object(mut m) = claim {
                        m.insert("claimed_at".into(), Value::String(iso_from_ms(now)));
                        write_json_retry(
                            &claims_dir(root).join(format!("{cell}.json")),
                            &Value::Object(m),
                        )?;
                    }
            Ok(())
        })();
        release_gate(root, cell);
        result?;
    }
    Ok(())
}

/// claims.mjs heartbeatTouch — Ok(touched). Err mirrors a JS throw.
fn heartbeat_touch(hb_root: &Path, sid: &str, now: i64) -> Result<bool, String> {
    let session = sid.trim();
    if session.is_empty() {
        return Ok(false);
    }
    let record = read_session_lenient(hb_root, session);
    if !heartbeat_stale(record.as_ref(), now, HEARTBEAT_TOUCH_THROTTLE_SECONDS) {
        return Ok(false); // throttled
    }
    heartbeat_session(hb_root, session, now)?;
    renew_claim_ttl(hb_root, session, now)?;
    Ok(true)
}

// ─── reservations.mjs / lease-store.mjs: hold renewal ───────────────────────

/// lease-store.mjs canonicalizePath.
fn canonicalize_lease_path(value: &str) -> String {
    let s = value.replace('\\', "/");
    // /^\.\/+/ — a leading "." followed by one-or-more "/" stripped once.
    let s = match s.strip_prefix("./") {
        Some(rest) => rest.trim_start_matches('/'),
        None => s.as_str(),
    };
    s.trim_end_matches('/').to_string()
}

/// lease-store.mjs computeExpiresAt.
fn compute_expires_at(ttl: f64, now: i64) -> Value {
    if ttl.is_finite() && ttl > 0.0 {
        Value::String(iso_from_ms(now + (ttl * 1000.0) as i64))
    } else {
        Value::Null
    }
}

/// reservations.mjs leaseTtlSeconds — NaN propagates (JS Math.max(0, NaN)).
fn lease_ttl_seconds(record: &Value) -> f64 {
    match record.get("expires_at") {
        None | Some(Value::Null) => 0.0,
        Some(expires) => {
            let exp = expires.as_str().and_then(date_parse_ms).map(|v| v as f64);
            let acq = record
                .get("acquired_at")
                .and_then(Value::as_str)
                .and_then(date_parse_ms)
                .map(|v| v as f64);
            match (exp, acq) {
                (Some(e), Some(a)) => (((e - a) / 1000.0).round()).max(0.0),
                _ => f64::NAN,
            }
        }
    }
}

/// reservations.mjs renewHoldsBySession over lease-store.mjs renewLease —
/// per-file {maxAttempts: 1} store locks; LockBusy/LEASE_CORRUPT propagate
/// as Err (the .mjs throws), LEASE_MISSING is skipped.
fn renew_holds_by_session(root: &Path, sid: &str, now: i64) -> Result<(), String> {
    let session = sid.trim();
    if session.is_empty() {
        return Ok(());
    }
    let ctl = control_root_for_leases(root);
    let leases_root = ctl.join(".bee").join("runtime").join("leases");
    let mut records: Vec<Value> = Vec::new();
    for sub in ["cells", "paths"] {
        let dir = leases_root.join(sub);
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            if !entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.ends_with(".json") {
                continue;
            }
            // readLeaseSafe: corrupt → silently treated as "no info".
            if let Ok(text) = std::fs::read_to_string(entry.path())
                && let Ok(v) = serde_json::from_str::<Value>(&text) {
                    records.push(v);
                }
        }
    }
    for record in records {
        let is_path_lease = record
            .get("resource")
            .and_then(Value::as_str)
            .map(|r| r.starts_with("path:"))
            .unwrap_or(false);
        if !is_path_lease {
            continue;
        }
        if record.get("session_id").and_then(Value::as_str) != Some(session) {
            continue;
        }
        let ttl = lease_ttl_seconds(&record);
        // renewLease resolves the CANONICAL file from the resource id, not
        // the listed filename (lease-store.mjs resolveResourceFile).
        let id = record.get("resource").and_then(Value::as_str).unwrap()["path:".len()..].to_string();
        let canonical = canonicalize_lease_path(&id);
        let resource_key = format!("path:{canonical}");
        let file = leases_root.join("paths").join(format!("{}.json", sha256_hex(&resource_key)));
        let lock_name = format!("lease:{}", sha256_hex(&file.display().to_string()));
        let Some(mut guard) = acquire_store_lock_once(&ctl, &lock_name)? else {
            // withStoreLock exhausted its single attempt → LockBusyError.
            return Err(format!("lock \"{lock_name}\" busy"));
        };
        let result = (|| -> Result<(), String> {
            let text = match std::fs::read_to_string(&file) {
                Ok(t) => t,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()), // LEASE_MISSING → skip
                Err(e) => {
                    return Err(format!(
                        "LeaseStoreError: renewLease: could not read/parse lease record at \"{}\" ({e}).",
                        file.display()
                    ))
                }
            };
            let current = serde_json::from_str::<Value>(&text).map_err(|e| {
                format!(
                    "LeaseStoreError: renewLease: could not read/parse lease record at \"{}\" ({e}).",
                    file.display()
                )
            })?;
            let mut next = match current {
                Value::Object(m) => m,
                other => {
                    // {...primitive} yields an object; expires_at is set fresh.
                    let mut m = Map::new();
                    if let Value::Array(items) = other {
                        for (i, v) in items.into_iter().enumerate() {
                            m.insert(i.to_string(), v);
                        }
                    }
                    m
                }
            };
            next.insert("expires_at".into(), compute_expires_at(ttl, now));
            write_json_retry(&file, &Value::Object(next))
        })();
        guard.release();
        result?;
    }
    Ok(())
}

/// The hook's D5 block: throttled heartbeat + hold renewal composed at the
/// call site exactly as bee-prompt-context.mjs:84-95 does.
fn heartbeat_block(hb_root: &Path, root: &Path, sid: &str) -> Result<(), String> {
    let touched = heartbeat_touch(hb_root, sid, now_ms())?;
    if touched {
        renew_holds_by_session(root, sid, now_ms())?;
    }
    Ok(())
}

// ─── tests ──────────────────────────────────────────────────────────────────
