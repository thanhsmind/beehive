// orient, and the entry point both verbs share
//
// Split out of the single 7k-line verbs/status_full.rs. Code unchanged; only module placement and item visibility moved.
#![allow(unused_imports)]

use super::*;
use crate::jsjson;
use crate::verbs::next_step::Standing;
use crate::registry::check_manifest_drift;
use crate::roots::{resolve_store_root_worktree, LinkedRoots, RootsWt};
use crate::state::{bypass_level, read_config_raw};
use crate::textutil::{char_len, truncate_chars_head};
use crate::verbs::workflow_store::WAITING_ON_KIND_TURN_END;
// Aliased (not `use crate::verbs::cells::*`): `use super::*` above already
// binds the name `cells` to THIS module's own sibling `status_full::cells`
// (verbs/status_full/cells.rs) — a different module entirely. sweep-at-
// every-door's D1/D6 door reuses the crate::verbs::cells sweep functions
// without unifying the two crates' error types (cells::MR<T> = Result<T,
// Fail>; status_full::R<T> = Result<T, Ex> just below) — see
// `bridge_sweep_fail`.
use crate::verbs::cells as sweep_cells;
use crate::verbs::{emit_no_root_error, emit_unsupported_root, record_timing};
use serde_json::{json, Map, Value};
use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;
use crate::version::BEE_VERSION;

// ─── orient (bee.mjs ~1229-1373) ───────────────────────────────────────────

#[derive(Debug, Clone, Default)]
pub(crate) struct NextOpFacts<'a> {
    pub(crate) wayfinding_resume: bool,
    pub(crate) handoff: bool,
    pub(crate) ready_count: usize,
    pub(crate) execution_gate_approved: bool,
    pub(crate) feature: Option<&'a str>,
    pub(crate) granted_worktree_id: Option<&'a str>,
    pub(crate) caller_runtime: Option<&'a str>,
    pub(crate) control_root: Option<&'a Path>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NextOperation {
    pub(crate) command: Option<String>,
    pub(crate) run_from: Option<PathBuf>,
}

pub(crate) fn next_operation(facts: &NextOpFacts<'_>) -> NextOperation {
    if facts.wayfinding_resume {
        return NextOperation {
            command: Some("bee discovery list --json".to_string()),
            run_from: facts.control_root.map(Path::to_path_buf),
        };
    }
    if let Some(id) = facts.granted_worktree_id.filter(|s| !s.is_empty()) {
        return NextOperation {
            command: Some(format!("bee worktree enter --id {id}")),
            run_from: facts.control_root.map(Path::to_path_buf),
        };
    }
    if facts.handoff {
        return NextOperation {
            command: Some("bee state handoff show --json".to_string()),
            run_from: facts.control_root.map(Path::to_path_buf),
        };
    }
    if facts.ready_count > 0 && facts.execution_gate_approved {
        if let (Some(rt), Some(feature)) = (
            facts.caller_runtime.filter(|s| !s.is_empty()),
            facts.feature.filter(|s| !s.is_empty()),
        ) {
            return NextOperation {
                command: Some(format!("bee dispatch wave --runtime {rt} --feature {feature} --json")),
                run_from: facts.control_root.map(Path::to_path_buf),
            };
        }
        return NextOperation {
            command: None,
            run_from: None,
        };
    }
    NextOperation {
        command: None,
        run_from: None,
    }
}

/// bee.mjs orientDecisionLine — first line, 160-CHAR cap with '...' (decision
/// D3: char-based, not the historical UTF-16-unit count).
pub(crate) fn orient_decision_line(decision: Option<&Value>) -> String {
    let s = tpl(decision);
    let first = s.split('\n').next().unwrap_or("");
    let line = js_trim(first);
    if char_len(line) > 160 {
        format!("{}...", truncate_chars_head(line, 157))
    } else {
        line.to_string()
    }
}

fn stored_merge_ready(main_root: &Path, feature: &str) -> Option<Value> {
    let read = |file: PathBuf| {
        std::fs::read_to_string(file).ok().and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
    };
    let bee = main_root.join(".bee");
    let lane = bee.join("lanes").join(format!("{feature}.json"));
    let record = if lane.exists() {
        read(lane)
    } else {
        read(bee.join("state.json")).filter(|s| str_eq(vget(s, "feature"), feature))
    };
    vget(&record?, crate::verbs::workflow_store::merge_ready::KEY).cloned()
}

fn merge_facts(main_root: &Path, worktree_root: &Path, feature: &str, status: &JMap) -> Value {
    let mut facts = crate::verbs::worktree::proof_facts(main_root, Some(worktree_root));
    let stored = stored_merge_ready(main_root, feature);
    let open_gates: Vec<&str> = GATE_NAMES
        .iter()
        .copied()
        .filter(|gate| !opt_truthy(status.get("gates").and_then(|gates| vget(gates, gate))))
        .collect();
    if let Value::Object(m) = &mut facts {
        for key in ["blocked_by", "uat"] {
            if let Some(v) = stored.as_ref().and_then(|s| vget(s, key)) {
                m.insert(key.into(), v.clone());
            }
        }
        m.insert("open_gates".into(), json!(open_gates));
        m.insert("merge_right".into(), json!("owner"));
    }
    facts
}

/// bee.mjs orientWorktreeContext — BOTH halves. Inside a GRANTED worktree the
/// packet carries the merge-back state; from the MAIN checkout with a
/// code-touching active feature that already has a granted worktree, it
/// carries "go there". Null everywhere else, so an ordinary orient with no
/// granted worktree is byte-unchanged. Never throws (Thrown -> None like
/// Node's catch).
pub(crate) fn orient_worktree_context(ctx: &mut Ctx, status: &JMap) -> R<Option<JMap>> {
    let attempt = |ctx: &mut Ctx| -> R<Option<JMap>> {
        // grantedWorktreeContext(): the current checkout when it is a GRANTED
        // linked worktree (its own storeRoot === its own worktreeRoot).
        if let Some(linked) = ctx.granted_worktree() {
            let id = linked.id.clone();
            let worktree_root = linked.worktree_root.clone();
            let branch = read_worktree_branch(&linked.main_root, &id);
            let mut m = JMap::new();
            m.insert("location".into(), json!("worktree"));
            m.insert("id".into(), json!(id.clone()));
            m.insert(
                "feature".into(),
                match status.get("feature") {
                    None | Some(Value::Null) => Value::Null,
                    Some(v) => v.clone(),
                },
            );
            m.insert("branch".into(), branch.map(Value::String).unwrap_or(Value::Null));
            m.insert(
                "merge_command".into(),
                json!(format!("bee worktree merge --id {id}")),
            );
            if let Some(feature) = status.get("feature").and_then(Value::as_str)
                && crate::verbs::worktree::resolve_worktree_feature(&worktree_root).feature.as_deref()
                    == Some(feature)
            {
                m.insert("merge_facts".into(), merge_facts(&linked.main_root, &worktree_root, feature, status));
            }
            return Ok(Some(m));
        }
        // `resolution.worktreeResolution !== 'ordinary'` — an UNGRANTED linked
        // worktree stops here (it is neither "go to the worktree" nor "you
        // are in one that owns the feature").
        if ctx.linked.is_some() {
            return Ok(None);
        }
        let feature = match status.get("feature") {
            None | Some(Value::Null) => Value::Null,
            Some(v) => v.clone(),
        };
        let lane = match status.get("route") {
            Some(route) if truthy(route) => vget(route, "lane").cloned(),
            _ => Some(Value::Null),
        };
        let lane_ref = lane.as_ref();
        if !truthy(&feature) {
            return Ok(None);
        }
        let other_live = if str_eq(lane_ref, "tiny") {
            other_live_work_present(ctx)?
        } else {
            true
        };
        if !is_code_touching_lane(lane_ref, other_live) {
            return Ok(None);
        }
        let feature_str = match &feature {
            Value::String(s) => s.clone(),
            other => jsjson::js_to_string(other),
        };
        let root = ctx.root.clone();
        let Some((id, worktree_root)) = find_unmerged_granted_worktree_for_feature(&root, &feature_str)
        else {
            return Ok(None);
        };
        let mut m = JMap::new();
        m.insert("location".into(), json!("main"));
        m.insert("id".into(), json!(id));
        m.insert("feature".into(), feature);
        m.insert("path".into(), json!(worktree_root.clone()));
        m.insert("guidance".into(), json!(format!("bee worktree enter --id {id}")));
        m.insert(
            "merge_facts".into(),
            merge_facts(&root, Path::new(&worktree_root), &feature_str, status),
        );
        Ok(Some(m))
    };
    match attempt(ctx) {
        Ok(v) => Ok(v),
        Err(Ex::Thrown) => Ok(None),
        Err(e) => Err(e),
    }
}

// ─── capture-queue blocker escalation (counter-teeth D2) ───────────────────
//
// docs/history/counter-teeth/CONTEXT.md D2: `bee orient` escalates the
// capture-queue line from an offer into `work.blockers[]` once the queue
// holds this many pending stubs, OR the oldest pending stub is older than
// this many days. Constants for this batch; config keys are future work
// (out of scope per CONTEXT.md's Open questions).
const CAPTURE_QUEUE_BLOCKER_MIN_PENDING: u64 = 10;
const CAPTURE_QUEUE_BLOCKER_MAX_AGE_DAYS: f64 = 7.0;

const PROMOTE_PROPOSALS_SHOWN: usize = 3;

/// The oldest pending stub's `at`, in epoch ms, or NaN when there is none
/// or it can't be resolved. `cq`'s `ids` array is already sorted
/// oldest-first by `capture_queue_summary` (records.rs) — this looks the
/// first id back up in the raw queue purely to read its timestamp; the
/// membership itself (which ids are "pending" — stub rows minus flush
/// rows) is computed exactly once, in `capture_queue_summary`, and is
/// never re-derived here.
fn capture_queue_oldest_pending_at_ms(ctx: &Ctx, cq: &Value) -> f64 {
    let Some(Value::Array(ids)) = vget(cq, "ids") else {
        return f64::NAN;
    };
    let Some(oldest_id) = ids.first() else {
        return f64::NAN;
    };
    let events = read_jsonl(&ctx.root.join(".bee").join("capture-queue.jsonl"));
    events
        .iter()
        .find(|e| str_eq(vget(e, "kind"), "stub") && strict_eq(vget(e, "id"), Some(oldest_id)))
        .map(|e| to_ms(vget(e, "at")))
        .unwrap_or(f64::NAN)
}

/// D2's escalation test over `status.capture_queue` (already the
/// stub-minus-flush pending count/ids from `capture_queue_summary`):
/// \>= CAPTURE_QUEUE_BLOCKER_MIN_PENDING pending stubs, or the oldest
/// pending stub older than CAPTURE_QUEUE_BLOCKER_MAX_AGE_DAYS days.
/// Returns the blocker line, or None when the queue stays an offer.
fn capture_queue_blocker_line(ctx: &Ctx, cq: &Value) -> Option<String> {
    let count = vget(cq, "count").and_then(|v| v.as_u64()).unwrap_or(0);
    if count == 0 {
        return None;
    }
    let over_count = count >= CAPTURE_QUEUE_BLOCKER_MIN_PENDING;
    let oldest_ms = capture_queue_oldest_pending_at_ms(ctx, cq);
    let over_age = !oldest_ms.is_nan()
        && now_ms() - oldest_ms > CAPTURE_QUEUE_BLOCKER_MAX_AGE_DAYS * 24.0 * 60.0 * 60.0 * 1000.0;
    if !over_count && !over_age {
        return None;
    }
    Some(format!(
        "capture queue: {count} pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2)."
    ))
}

/// D2's trigger-registry surfacing (`verbs/triggers`): a due predicate
/// trigger or an unresolved manual trigger is a blocker — the whole point
/// of the registry is that a deferred condition cannot sink silently.
/// `None` when nothing is due and nothing awaits confirmation.
fn trigger_queue_line(control: &Path) -> Option<(usize, String)> {
    let (due, awaiting) = crate::verbs::triggers::due_and_manual_counts(control);
    if due == 0 && awaiting == 0 {
        return None;
    }
    Some((due, format!("{due} trigger(s) due, {awaiting} awaiting confirmation")))
}

// ─── sweep door (sweep-at-every-door D1/D6) ────────────────────────────────
//
// `bee cells claim-next` (handlers_select.rs:620) and `bee orient` (below)
// were the sweep's only production callers until `bee recovery scan`
// (`recovery_verb.rs`) became a third (sweep-recovery-door D7/srd-2) —
// `bee status` stays report-only, no other verb gains one.

/// Bridges `sweep_cells::Fail` (`MR<T> = Result<T, Fail>`) into this module's
/// own `Ex` (`R<T> = Result<T, Ex>`, mod.rs:157) rather than unifying the two
/// error types. `Ex` carries no message (mod.rs's error-plumbing note: `Bail`
/// = JS-exotic input, `Thrown` = a caught-or-escaping exception) — both
/// `Fail::Delegate` (JS-exotic claim/session data) and `Fail::Thrown` (an I/O
/// failure inside the sweep's own write) become `Ex::Thrown`, the same
/// "an exception escaped the attempt" outcome `orient_worktree_context`'s
/// fail-open wrapper already uses for everything unexpected.
fn bridge_sweep_fail(_: sweep_cells::Fail) -> Ex {
    Ex::Thrown
}

/// D6 preview: counts, without removing, the claims `sweep_expired_claims`
/// would take — TTL expired AND owning session heartbeat-stale — with no
/// `.adopting` gate ever acquired. Used only on the decline path below, when
/// `bee orient` cannot resolve its own caller session: it reports what it
/// would have swept instead of sweeping with no self-exclusion, which would
/// defeat D6 in exactly the multi-agent case this feature targets.
fn count_expired_claims(control: &Path, now: f64) -> sweep_cells::MR<usize> {
    let dir = sweep_cells::claims_dir(control);
    let Ok(entries) = std::fs::read_dir(&dir) else { return Ok(0) };
    let mut names: Vec<String> = Vec::new();
    for entry in entries.flatten() {
        names.push(entry.file_name().to_string_lossy().into_owned());
    }
    let mut count = 0usize;
    for entry in names {
        let Some(cell) = entry.strip_suffix(".json") else { continue };
        let Some(claim) = sweep_cells::read_claim(control, cell)? else { continue };
        if !sweep_cells::claim_expired(&claim, now)? {
            continue;
        }
        if !sweep_cells::heartbeat_stale(sweep_cells::read_session_of_claim(control, &claim)?.as_ref(), now)? {
            continue;
        }
        count += 1;
    }
    Ok(count)
}

/// `bee orient`'s sweep door (D1) — the second call site added to the
/// existing sweep, `bee cells claim-next`'s (`handlers_select.rs:620`) being
/// first; `bee recovery scan` (`recovery_verb.rs`) is now a third
/// (sweep-recovery-door D7/srd-2). Resolves orient's OWN caller session
/// exactly the way `claim-next`
/// does: `resolve_session_flag_env` first (`orient` takes no `--session-id`
/// flag — `orient.rs`'s six-shape arg match gains none — so the `flag`
/// argument is always `None`, leaving the `BEE_SESSION_ID` /
/// `CLAUDE_CODE_SESSION_ID` env chain), then the durable single-live-session
/// fallback `resolve_session_adopt`. The resolved id is passed to
/// `sweep_expired_claims` as `caller_session`, so orient's own caller's claim
/// is never swept (D6), no matter how stale its TTL or heartbeat read.
///
/// D6: when NEITHER resolves — precisely the multi-agent case
/// `resolve_session_adopt` returns `None` for by construction — this
/// declines to sweep at all rather than sweep anonymously, and returns a
/// blocker line naming the count of claims that qualified, untouched.
///
/// Called from `build_orient` BEFORE it reads cell counts (`build_status`),
/// so a claim this pass frees — and the cell it parks `blocked` — shows up
/// in the SAME orient packet, not a follow-up call. `bee status` never calls
/// this function.
fn sweep_on_orient(ctx: &Ctx) -> R<Option<String>> {
    let control = sweep_cells::control_root(&ctx.root).map_err(bridge_sweep_fail)?;
    let now = now_ms();
    // D3 (dirty-main-conflicts dmc-4): reservations get the same sweep door
    // claims already have, so a dead session's stale lease is the rare,
    // cleared-away case rather than the normal thing a new reserve on the
    // same path has to take over. Expiry-only — unlike the claim sweep below,
    // no caller-session exclusion is needed: an expired lease is expired
    // regardless of who is asking.
    crate::lease_store::sweep_expired_leases(&control, now);
    let caller = sweep_cells::resolve_session_flag_env(None)
        .or_else(|| sweep_cells::resolve_session_adopt(&control).ok().flatten());
    let Some(caller) = caller else {
        let count = count_expired_claims(&control, now).map_err(bridge_sweep_fail)?;
        if count == 0 {
            return Ok(None);
        }
        return Ok(Some(format!(
            "sweep declined: {count} expired claim(s) detected, but bee orient could not resolve its own caller session (BEE_SESSION_ID/CLAUDE_CODE_SESSION_ID unset, and more than one live session exists to adopt) — set BEE_SESSION_ID and run bee recovery scan from an identified session to release them."
        )));
    };
    sweep_cells::sweep_expired_claims(&control, now, Some(caller.as_str())).map_err(bridge_sweep_fail)?;
    Ok(None)
}

// ─── wayfinding resume (D5, wayfinding-flow) ───────────────────────────────
//
// `bee orient` is the hard, deterministic resume path CONTEXT.md's D5 asks
// for: once the whole pipeline is idle AND an open discovery map still has
// frontier tickets, `next.skill` must read `bee-wayfinding` — never model
// judgment. Both halves below read fields `build_orient` already has in
// hand from `build_status` (D4's `open_maps`, the global cell counts, the
// handoff flag, the phase) — no second scan, no new field.

fn parked_count(status: &JMap) -> i64 {
    status.get("cells").and_then(|c| vget(c, "parked")).and_then(Value::as_i64).unwrap_or(0)
}

pub(super) fn parked_cells_blocker_line(status: &JMap) -> Option<String> {
    let parked = parked_count(status);
    (parked > 0).then(|| {
        format!(
            "{parked} parked cell(s) awaiting a human answer — answer each with: {}",
            sweep_cells::answer_remedy("<cell>")
        )
    })
}

/// True once the pipeline is idle enough to safely hand `next` over to
/// wayfinding: no pending handoff, no open or claimed cell anywhere (the
/// SAME global counts `work.cells` already reports), and the phase itself
/// reads as one of the terminal lane phases (`TERMINAL_LANE_PHASES`, mod.rs
/// — idle / compounding-complete, the same resting set a lane's own record
/// is judged against elsewhere in this module). Standalone and named so the
/// idle/active split is unit-testable without assembling a full packet.
fn pipeline_idle_for_wayfinding(status: &JMap) -> bool {
    if opt_truthy(status.get("handoff")) {
        return false;
    }
    let cells = status.get("cells");
    let open = cells.and_then(|c| vget(c, "open")).and_then(|v| v.as_i64()).unwrap_or(0);
    let claimed = cells.and_then(|c| vget(c, "claimed")).and_then(|v| v.as_i64()).unwrap_or(0);
    if open != 0 || claimed != 0 || parked_count(status) != 0 {
        return false;
    }
    status
        .get("phase")
        .and_then(|v| v.as_str())
        .map(|p| TERMINAL_LANE_PHASES.contains(&p))
        .unwrap_or(false)
}

/// The first open discovery map (already alphabetical — `scan_discovery`'s
/// own order) carrying a nonzero frontier, read back from
/// `status["open_maps"]["efforts"]` (D4's ONE scan; never re-scanned here).
/// `None` when there is no open map, or every open map's frontier is zero.
fn first_frontier_effort(status: &JMap) -> Option<(String, i64)> {
    let efforts = vget(status.get("open_maps")?, "efforts")?.as_array()?;
    efforts.iter().find_map(|e| {
        let frontier = vget(e, "frontier").and_then(|v| v.as_i64()).unwrap_or(0);
        if frontier <= 0 {
            return None;
        }
        let name = vget(e, "name").and_then(|v| v.as_str())?.to_string();
        Some((name, frontier))
    })
}

/// bee.mjs buildOrient.
pub(crate) fn build_orient(ctx: &mut Ctx) -> R<JMap> {
    // D1 (sweep-at-every-door): orient's own sweep door, before anything
    // below reads cell counts — see `sweep_on_orient`'s header.
    let sweep_blocker = sweep_on_orient(ctx)?;
    let session_id = crate::session_identity::env_session_id();
    let pipeline = crate::hooks::session_preamble::resolve_pipeline(&ctx.root, session_id.as_deref());
    let mut lane_binding_blocker: Option<String> = None;
    let (status, step, handoff_blocks) = if !pipeline.ok {
        let control_root = crate::hooks::session_preamble::control_root_for(&ctx.root);
        let bound_lane = session_id.as_deref().and_then(|sid| {
            crate::hooks::session_preamble::read_session(&control_root, sid)
        }).and_then(|s| s.get("lane").cloned()).and_then(|v| match v {
            Value::String(s) => Some(s),
            _ => None,
        }).unwrap_or_default();
        lane_binding_blocker = Some(format!(
            "broken lane binding: session is bound to lane \"{bound_lane}\", which is invalid, missing, or corrupt"
        ));
        build_status_with_step(ctx, false, JMap::new())?
    } else if pipeline.source == "lane" {
        build_status_with_step(ctx, false, pipeline.record)?
    } else {
        let state = read_state_full(ctx)?;
        build_status_with_step(ctx, false, state)?
    };
    let feature = match status.get("feature") {
        None | Some(Value::Null) => Value::Null,
        Some(v) => v.clone(),
    };
    let context_md: Value = if truthy(&feature) {
        let Value::String(feature_str) = &feature else {
            return Err(Ex::Bail);
        };
        if ctx
            .root
            .join("docs")
            .join("history")
            .join(feature_str)
            .join("CONTEXT.md")
            .exists()
        {
            json!(format!("docs/history/{feature_str}/CONTEXT.md"))
        } else {
            Value::Null
        }
    } else {
        Value::Null
    };
    let (ready_count, ready_ids): (usize, Vec<Value>) = if !pipeline.ok {
        (0, Vec::new())
    } else {
        let feature_arg = if truthy(&feature) { Some(feature.clone()) } else { None };
        let cells = ready_cells(ctx, feature_arg.as_ref())?;
        let count = cells.len();
        let ids = cells.iter().take(5).map(|c| vget(c, "id").cloned().unwrap_or(Value::Null)).collect();
        (count, ids)
    };
    let wayfinding_idle = pipeline_idle_for_wayfinding(&status);
    let wayfinding_frontier = first_frontier_effort(&status);
    let mut blockers: Vec<Value> = Vec::new();
    let mut upkeep: Vec<Value> = Vec::new();
    if let Some(line) = sweep_blocker {
        blockers.push(json!(line));
    }
    if let Some(line) = lane_binding_blocker {
        blockers.push(json!(line));
    }
    if handoff_blocks {
        blockers.push(json!("pending handoff — surface it to the user and wait"));
    }
    // D1 (awaiting-human): a live wait is a BLOCKER here — the whole point
    // of `bee orient` is that a reader routing work can tell the run is
    // stopped on a person rather than running. Named after the handoff
    // blocker just above (a handoff is also a wait on the human, just a
    // different shape of one) and before the report-only lines below.
    // auto-wait-mark D4: a `turn-end` mark is excluded — it is the Stop
    // hook's every-turn mark (D1), not a real block, so it must not read as
    // one here. `gate` and `question` still push a blocker line unchanged;
    // display surfaces (`where.waiting_on` below) keep showing all three
    // kinds regardless.
    if opt_truthy(status.get("waiting_on")) {
        let w = status.get("waiting_on").unwrap();
        if vget(w, "kind").and_then(Value::as_str) != Some(WAITING_ON_KIND_TURN_END) {
            blockers.push(json!(format!(
                "awaiting human — {}: {}",
                tpl(vget(w, "kind")),
                tpl(vget(w, "subject")),
            )));
        }
    }
    if let Some(line) = parked_cells_blocker_line(&status) {
        blockers.push(json!(line));
    }
    let sd = status.get("scribing_debt");
    if opt_truthy(sd) && vget(sd.unwrap(), "count").and_then(|v| v.as_f64()).unwrap_or(0.0) > 0.0 {
        blockers.push(json!(format!(
            "scribing debt: {} behavior_change cell(s) uncaptured",
            tpl(vget(sd.unwrap(), "count"))
        )));
    }
    if let Some(cq) = status.get("capture_queue")
        && let Some(line) = capture_queue_blocker_line(ctx, cq) {
            upkeep.push(json!(line));
        }
    // D2 (knowledge-distill-trigger C2): same control-root resolution
    // sweep_on_orient already performed above — a deferred condition's
    // registry entry surfaces here the moment it is due or awaiting a
    // human's confirmation.
    if let Ok(control) = sweep_cells::control_root(&ctx.root)
        && let Some((due, line)) = trigger_queue_line(&control) {
            if due > 0 { &mut blockers } else { &mut upkeep }.push(json!(line));
        }
    // kf-2 (D3): report-only, same voice as scribing debt / capture queue
    // just above — never gates a phase or changes an exit code.
    let proposals = unapplied_promote_proposals(&ctx.root);
    if !proposals.is_empty() {
        let shown = &proposals[..proposals.len().min(PROMOTE_PROPOSALS_SHOWN)];
        let mut named = shown
            .iter()
            .map(|p| format!("{} ({}, {})", p.feature, p.counts, p.path))
            .collect::<Vec<_>>()
            .join("; ");
        let hidden = proposals.len() - shown.len();
        if hidden > 0 {
            named.push_str(&format!("; +{hidden} more"));
        }
        upkeep.push(json!(format!(
            "promote proposal unapplied: {} feature(s) — {named} — after you apply or decide to skip the proposals: {}",
            proposals.len(),
            shown
                .iter()
                .map(|p| p.clear_command.clone())
                .collect::<Vec<_>>()
                .join("; ")
        )));
    }
    if let Some(debt) = crate::verbs::fix_at::debt(&ctx.root, chrono::Utc::now()).filter(|d| d.open() > 0) {
        upkeep.push(json!(format!(
            "fix-at debt: {} — run `bee backlog fix-at next`, then `bee backlog fix-at promote`",
            debt.describe()
        )));
    }
    // D4 (D4a): a granted worktree `bee worktree merge` never reached and
    // nobody pruned — same report-only voice as the promote proposal just
    // above, reading the ONE scan (`reclaimable_worktree_ids`) the session
    // preamble reads too. No git call, no size walk (D4a): `bee orient`
    // never pays that cost.
    let reclaimable = reclaimable_worktree_ids(&ctx.root);
    if reclaimable.len() > RECLAIMABLE_WORKTREES_SHOWN_FLOOR {
        upkeep.push(json!(format!(
            "{} worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run` to see what it would remove.",
            reclaimable.len()
        )));
    }
    // D5: mid-feature, an open discovery map with frontier tickets stays a
    // report-only line — `next` is untouched (the idle-only override sits
    // below) so a live feature's routing is never interrupted.
    if !wayfinding_idle
        && let Some((name, frontier)) = &wayfinding_frontier {
            blockers.push(json!(format!("open discovery map {name} — {frontier} frontier")));
        }
    if let Some(Value::Array(warnings)) = status.get("staleness_warnings") {
        for warning in warnings {
            if let Value::String(w) = warning
                && w.contains("reservation(s) expired") {
                    blockers.push(warning.clone());
                }
        }
    }
    let worktree = if !pipeline.ok {
        None
    } else {
        orient_worktree_context(ctx, &status)?
    };

    let mut packet = JMap::new();
    {
        let mut where_ = JMap::new();
        where_.insert("phase".into(), status.get("phase").cloned().unwrap_or(Value::Null));
        where_.insert("feature".into(), feature.clone());
        where_.insert(
            "mode".into(),
            match status.get("mode") {
                None | Some(Value::Null) => Value::Null,
                Some(v) => v.clone(),
            },
        );
        where_.insert("gates".into(), status.get("gates").cloned().unwrap_or(Value::Null));
        where_.insert(
            "gate_bypass_level".into(),
            status.get("gate_bypass_level").cloned().unwrap_or(Value::Null),
        );
        where_.insert("waiting_on".into(), status.get("waiting_on").cloned().unwrap_or(Value::Null));
        packet.insert("where".into(), Value::Object(where_));
    }
    {
        let mut decisions = JMap::new();
        decisions.insert("context_md".into(), context_md);
        decisions.insert("active_count".into(), json!(active_decisions(ctx, None).len()));
        let recent: Vec<Value> = match status.get("recent_decisions") {
            Some(Value::Array(rows)) => rows
                .iter()
                .map(|d| json!(orient_decision_line(vget(d, "decision"))))
                .collect(),
            _ => Vec::new(),
        };
        decisions.insert("recent".into(), Value::Array(recent));
        packet.insert("decisions".into(), Value::Object(decisions));
    }
    {
        let cells = status.get("cells").cloned().unwrap_or(Value::Null);
        let mut work = JMap::new();
        let mut counts = JMap::new();
        counts.insert("open".into(), vget(&cells, "open").cloned().unwrap_or(Value::Null));
        counts.insert("claimed".into(), vget(&cells, "claimed").cloned().unwrap_or(Value::Null));
        counts.insert("capped".into(), vget(&cells, "capped").cloned().unwrap_or(Value::Null));
        counts.insert("parked".into(), vget(&cells, "parked").cloned().unwrap_or(Value::Null));
        work.insert("cells".into(), Value::Object(counts));
        work.insert("ready".into(), Value::Array(ready_ids.clone()));
        work.insert("blockers".into(), Value::Array(blockers));
        work.insert("upkeep".into(), Value::Array(upkeep));
        packet.insert("work".into(), Value::Object(work));
    }
    if let Some(worktree) = &worktree {
        packet.insert("worktree".into(), Value::Object(worktree.clone()));
    }
    {
        let control_root = crate::hooks::session_preamble::control_root_for(&ctx.root);
        let session_bound = (pipeline.ok && pipeline.source == "lane")
            || crate::verbs::state_group::session_binding(session_id.as_deref(), &control_root)
                .ok()
                .and_then(|(_, bound)| bound)
                .is_some_and(|feature| {
                    crate::hooks::session_preamble::read_lane(&control_root, Some(&json!(feature)))
                        .is_some()
                });
        let owned = crate::principles::route_is_session_owned(
            session_bound,
            crate::hooks::session_preamble::list_lanes(&control_root).len(),
        );
        let route = status.get("route").filter(|route| owned && truthy(route));
        let class = route.and_then(|route| vget(route, "class")).and_then(Value::as_str);
        let hints = route.map(crate::principles::Hints::from_route).unwrap_or_default();
        let principles = crate::principles::principle_lines(&ctx.root, class, &hints);
        if !principles.is_empty() {
            packet.insert("principles".into(), json!(principles));
        }
    }
    {
        let wayfinding_resume = if wayfinding_idle { wayfinding_frontier.as_ref() } else { None };
        let mut next = JMap::new();
        if let Some((name, frontier)) = wayfinding_resume {
            next.insert(
                "action".into(),
                json!(format!(
                    "resume discovery map \"{name}\" ({frontier} frontier ticket(s)) — switch to bee-wayfinding."
                )),
            );
            next.insert("skill".into(), json!("bee-wayfinding"));
            next.insert("standing".into(), json!(Standing::Current.name()));
            next.insert("source".into(), json!("discovery"));
            next.insert("check".into(), Value::Null);
        } else {
            next.insert(
                "action".into(),
                status.get("recommended_next").cloned().unwrap_or(Value::Null),
            );
            let skill = status
                .get("phase")
                .and_then(|v| v.as_str())
                .and_then(|p| {
                    ORIENT_PHASE_SKILL
                        .iter()
                        .find(|(phase, _)| *phase == p)
                        .map(|(_, s)| *s)
                })
                .unwrap_or("bee-hive");
            next.insert("skill".into(), json!(skill));
            next.insert("standing".into(), json!(step.standing.name()));
            next.insert("source".into(), json!(step.source));
            next.insert("check".into(), json!(step.check));
        }

        let control_root = crate::hooks::session_preamble::control_root_for(&ctx.root);
        let granted_id = match &worktree {
            Some(w) if str_eq(w.get("location"), "main") => {
                w.get("id").and_then(Value::as_str)
            }
            _ => None,
        };
        let caller = crate::session_identity::locate_caller();
        let caller_runtime = caller.as_ref().map(|c| c.runtime.as_str());
        let execution_gate_approved = status
            .get("gates")
            .and_then(|g| vget(g, "execution"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let feature_str = feature.as_str();

        let facts = NextOpFacts {
            wayfinding_resume: wayfinding_resume.is_some(),
            handoff: handoff_blocks,
            ready_count,
            execution_gate_approved,
            feature: feature_str,
            granted_worktree_id: granted_id,
            caller_runtime,
            control_root: Some(&control_root),
        };

        let next_op = if pipeline.ok {
            next_operation(&facts)
        } else {
            NextOperation {
                command: None,
                run_from: None,
            }
        };

        next.insert(
            "command".into(),
            next_op.command.map(Value::String).unwrap_or(Value::Null),
        );
        next.insert(
            "run_from".into(),
            next_op
                .run_from
                .and_then(|p| p.to_str().map(|s| Value::String(s.to_string())))
                .unwrap_or(Value::Null),
        );
        packet.insert("next".into(), Value::Object(next));
    }
    Ok(packet)
}

/// bee.mjs renderOrientText — at most six lines plus the conditional
/// blockers/worktree lines.
pub(crate) fn class_packet(root: &Path, class: &str) -> JMap {
    let mut packet = JMap::new();
    packet.insert("class".into(), json!(class));
    packet.insert("playbook".into(), json!(playbook_ref(root, &format!("{class}.md"))));
    let situations: Vec<Value> = crate::situations::class_situations(root, class)
        .into_iter()
        .map(|s| {
            let path = playbook_ref(root, &format!("{class}/{}.md", s.name));
            json!({"name": s.name, "path": path, "triggers": s.triggers, "deliverable": s.deliverable})
        })
        .collect();
    packet.insert("situations".into(), Value::Array(situations));
    packet.insert("principles".into(), json!(crate::principles::principle_lines(root, Some(class), &crate::principles::Hints::default())));
    packet
}

const PLANNING_SKILL_ROOTS: [&str; 3] = ["skills", ".claude/skills", ".agents/skills"];

pub(crate) fn skill_file_ref(root: &Path, skill: &str, file: &str, skill_roots: &[&str]) -> Option<String> {
    skill_roots
        .iter()
        .map(|skills| format!("{skills}/{skill}/{file}"))
        .find(|rel| root.join(rel).is_file())
}

fn playbook_ref(root: &Path, rel: &str) -> String {
    let file = format!("playbooks/{rel}");
    skill_file_ref(root, "bee-planning", &file, &PLANNING_SKILL_ROOTS).unwrap_or_else(|| {
        format!("skill bee-planning: {file} — load bee-planning with skill_get and open this file under its local.path")
    })
}

pub(crate) fn render_class_text(packet: &JMap) -> String {
    let mut lines = vec![format!("playbook: {}", tpl(packet.get("playbook")))];
    let mut has_situations = false;
    if let Some(Value::Array(situations)) = packet.get("situations") {
        has_situations = !situations.is_empty();
        for s in situations {
            lines.push(format!("situation: {} — {}", tpl(vget(s, "path")), tpl(vget(s, "triggers"))));
        }
    }
    if let Some(Value::Array(principles)) = packet.get("principles") {
        lines.extend(principles.iter().filter_map(Value::as_str).map(str::to_string));
    }
    lines.push(
        if has_situations {
            "next: pick the situation whose trigger phrases match the task, open that file, and make the todo list from its numbered steps"
        } else {
            "next: open the playbook file and make the todo list from its numbered steps"
        }
        .to_string(),
    );
    lines.join("\n")
}

pub(crate) fn render_orient_text(packet: &JMap) -> String {
    let where_ = packet.get("where").cloned().unwrap_or(Value::Null);
    let gates = GATE_NAMES
        .iter()
        .map(|g| {
            if opt_truthy(vget(&where_, "gates").and_then(|gs| vget(gs, g))) {
                "true"
            } else {
                "false"
            }
        })
        .collect::<Vec<_>>()
        .join("/");
    let worktree = packet.get("worktree");
    let worktree_line: Option<String> = worktree.map(|w| {
        if str_eq(vget(w, "location"), "main") {
            format!(
                "worktree: feature \"{}\" lives in worktree {} — {}",
                tpl(vget(w, "feature")),
                tpl(vget(w, "id")),
                tpl(vget(w, "guidance"))
            )
        } else {
            let branch = if opt_truthy(vget(w, "branch")) {
                format!(" (branch {})", tpl(vget(w, "branch")))
            } else {
                String::new()
            };
            format!(
                "worktree: {}{branch} — merge back from main with {}",
                tpl(vget(w, "id")),
                tpl(vget(w, "merge_command"))
            )
        }
    });
    let decisions = packet.get("decisions").cloned().unwrap_or(Value::Null);
    let work = packet.get("work").cloned().unwrap_or(Value::Null);
    let next = packet.get("next").cloned().unwrap_or(Value::Null);
    let mut lines: Vec<String> = Vec::new();
    lines.push(format!(
        "where: phase={} feature={} mode={} gates={gates} bypass={}",
        tpl(vget(&where_, "phase")),
        if nullish(vget(&where_, "feature")) { "none".to_string() } else { tpl(vget(&where_, "feature")) },
        if nullish(vget(&where_, "mode")) { "none".to_string() } else { tpl(vget(&where_, "mode")) },
        tpl(vget(&where_, "gate_bypass_level"))
    ));
    let context_part = if opt_truthy(vget(&decisions, "context_md")) {
        format!(" | context: {}", tpl(vget(&decisions, "context_md")))
    } else {
        String::new()
    };
    lines.push(format!(
        "decisions: {} active{context_part}",
        tpl(vget(&decisions, "active_count"))
    ));
    let cells = vget(&work, "cells").cloned().unwrap_or(Value::Null);
    let ready_part = match vget(&work, "ready") {
        Some(Value::Array(ready)) if !ready.is_empty() => {
            format!(" | ready: {}", js_join(ready, ", "))
        }
        _ => String::new(),
    };
    lines.push(format!(
        "work: open={} claimed={} capped={}{ready_part}",
        tpl(vget(&cells, "open")),
        tpl(vget(&cells, "claimed")),
        tpl(vget(&cells, "capped"))
    ));
    if let Some(Value::Array(blockers)) = vget(&work, "blockers")
        && !blockers.is_empty() {
            lines.push(format!("blockers: {}", js_join(blockers, "; ")));
        }
    if let Some(Value::Array(upkeep)) = vget(&work, "upkeep")
        && !upkeep.is_empty() {
            lines.push(format!("upkeep: {} old debt line(s), not blockers — bee upkeep due", upkeep.len()));
        }
    if let Some(line) = worktree_line {
        lines.push(line);
    }
    if let Some(facts) = worktree.and_then(|w| vget(w, "merge_facts")) {
        let dirty = if opt_truthy(vget(facts, "dirty")) { ", uncommitted changes" } else { "" };
        lines.push(format!(
            "merge proof: {}{dirty} — the merge is the {}'s",
            tpl(vget(facts, "state")),
            tpl(vget(facts, "merge_right"))
        ));
    }
    // Present only when the route selected something — the packet omits the
    // key otherwise, so there is no empty-block branch to write here.
    if let Some(Value::Array(principles)) = packet.get("principles") {
        lines.extend(principles.iter().filter_map(Value::as_str).map(str::to_string));
    }
    lines.push(format!("skill: {}", tpl(vget(&next, "skill"))));
    lines.push(format!("next: {}", tpl(vget(&next, "action"))));
    if !nullish(vget(&next, "command")) {
        lines.push(format!(
            "run: {} (from {})",
            tpl(vget(&next, "command")),
            tpl(vget(&next, "run_from"))
        ));
    }
    lines.join("\n")
}

// ─── entry point ───────────────────────────────────────────────────────────

#[derive(Clone, Copy)]
pub(crate) enum Verb {
    Status,
    Orient,
}

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    let strs: Vec<&str> = args.iter().map(|a| a.to_str()).collect::<Option<Vec<_>>>()?;
    // ROUTING RULE: exactly these six shapes; any --brief presence was
    // already served upstream by status_brief; everything else -> None.
    let (verb, lanes_full, use_json) = match strs.as_slice() {
        ["status"] => (Verb::Status, false, false),
        ["status", "--json"] => (Verb::Status, false, true),
        ["status", "--lanes-full"] => (Verb::Status, true, false),
        ["status", "--lanes-full", "--json"] => (Verb::Status, true, true),
        ["orient"] => (Verb::Orient, false, false),
        ["orient", "--json"] => (Verb::Orient, false, true),
        ["orient", "--class", class] => return run_class(class, false, t0),
        ["orient", "--class", class, "--json"] | ["orient", "--json", "--class", class] => {
            return run_class(class, true, t0)
        }
        _ => return None,
    };
    run(verb, lanes_full, use_json, t0)
}

fn run_class(class: &str, use_json: bool, t0: Instant) -> Option<ExitCode> {
    let cwd = std::env::current_dir().ok()?;
    let roots = match resolve_store_root_worktree(&cwd) {
        RootsWt::Go(r) => r,
        RootsWt::Unsupported(why) => {
            return Some(emit_unsupported_root(&cwd, "orient", use_json, t0, &why))
        }
        RootsWt::None => return Some(emit_no_root_error(&cwd, "orient", use_json, t0)),
    };
    if !crate::verbs::state_group::ROUTE_CLASS_VALUES.contains(&class) {
        eprintln!(
            "bee orient: unknown class \"{class}\" — valid classes: {}",
            crate::verbs::state_group::ROUTE_CLASS_VALUES.join(", ")
        );
        return Some(ExitCode::from(1));
    }
    let packet = class_packet(&roots.root, class);
    if use_json {
        println!("{}", jsjson::stringify_pretty(&Value::Object(packet)));
    } else {
        println!("{}", render_class_text(&packet));
    }
    Some(ExitCode::SUCCESS)
}

pub(crate) fn run(verb: Verb, lanes_full: bool, use_json: bool, t0: Instant) -> Option<ExitCode> {
    let cwd = std::env::current_dir().ok()?;
    let cmd = match verb {
        Verb::Status => "status",
        Verb::Orient => "orient",
    };
    // WORKTREE-NATIVE (see roots.rs's header): status/orient serve linked
    // worktrees themselves. A BROKEN link still delegates.
    let roots = match resolve_store_root_worktree(&cwd) {
        RootsWt::Go(r) => r,
        RootsWt::Unsupported(why) => {
            return Some(emit_unsupported_root(&cwd, cmd, use_json, t0, &why))
        }
        RootsWt::None => return Some(emit_no_root_error(&cwd, cmd, use_json, t0)),
    };
    let root = roots.root;
    // Drift check first (its cache write is the one permitted pre-bail side
    // effect — Node performs it before routing too).
    let drift = check_manifest_drift(&root);
    let mut ctx = Ctx { root, cwd, linked: roots.linked, stderr: RefCell::new(Vec::new()) };
    let (payload, text) = match verb {
        Verb::Status => {
            let status = build_status(&mut ctx, lanes_full).ok()?;
            let text = render_status_text(&status);
            (Value::Object(status), text)
        }
        Verb::Orient => {
            let packet = build_orient(&mut ctx).ok()?;
            let text = render_orient_text(&packet);
            (Value::Object(packet), text)
        }
    };
    // Emission order (per stream): handler warnings, then the drift line on
    // stderr; the payload on stdout; the timing line last.
    for line in ctx.stderr.borrow().iter() {
        eprintln!("{line}");
    }
    if drift.manifest_changed {
        eprintln!("manifest_changed: true — {}", drift.hint);
    }
    if use_json {
        println!("{}", jsjson::stringify_pretty(&payload));
    } else {
        println!("{text}");
    }
    record_timing(&ctx.root, cmd, t0, true);
    Some(ExitCode::SUCCESS)
}
