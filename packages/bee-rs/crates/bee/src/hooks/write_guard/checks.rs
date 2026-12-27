// write-record resolution, checkWrite and checkGitBashCommand
//
// Split out of the single 5.9k-line hooks/write_guard.rs. Code unchanged; only module placement and item visibility moved.
#![allow(unused_imports)]

use super::*;
use crate::hooks::adapter::{append_hook_log, now_iso, read_hook_context, HookContext};
use crate::hooks::Outcome;
use crate::jsjson;
use crate::state::hook_enabled;
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

// ─── write-record resolution (provenance: guards.mjs resolveWriteRecord /
// resolveWriteTopology; state.mjs resolvePipeline/readLane) ────────────────

pub(crate) struct Topo {
    pub(crate) ctx: JsCtx,
    pub(crate) control_root: String,
}

/// provenance: guards.mjs resolveWriteTopology.
pub(crate) fn resolve_write_topology(root: &str, control_root_override: Option<&str>) -> R<Topo> {
    let ctx = match resolve_context(root)? {
        CtxOutcome::Ok(c) => c,
        CtxOutcome::Threw => JsCtx::default(),
    };
    let over = control_root_override
        .map(js_trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());
    let control_root = over
        .or_else(|| ctx.control_root.clone())
        .unwrap_or_else(|| root.to_string());
    Ok(Topo { ctx, control_root })
}

pub(crate) enum RecordResolution {
    Ok {
        record: Map<String, Value>,
        /// `"default"` (the control-root state.json), `"lane"` (the session's
        /// DECLARED lane) or `"claim"` (sfg-1: the lane derived from this
        /// session's own live claim).
        source: &'static str,
        /// sfg-1 (D2): this session HAS a record of its own and that record
        /// carries no non-empty `lane`. Only such a session can be told to
        /// bind itself — a sessionless call has nothing to bind, and
        /// `bee state session bind` itself refuses a session with no record.
        session_unbound: bool,
    },
    Fail { reason: String },
}

/// laneRecordFrom merged over defaultLaneRecord — the ONE copy of that merge.
/// Both arms below call it: the DECLARED-lane arm and sfg-1's claim-derived
/// arm, so a lane record resolved either way is byte-identical.
pub(crate) fn lane_record_from(feature: &str, record: &Map<String, Value>) -> Map<String, Value> {
    let mut merged = Map::new();
    merged.insert("schema_version".into(), Value::String("1.0".into()));
    merged.insert("feature".into(), Value::String(feature.to_string()));
    merged.insert("mode".into(), Value::Null);
    merged.insert("phase".into(), Value::String("idle".into()));
    let mut gates = Map::new();
    for g in ["context", "shape", "execution", "review"] {
        gates.insert(g.into(), Value::Bool(false));
    }
    merged.insert("approved_gates".into(), Value::Object(gates.clone()));
    merged.insert("summary".into(), Value::String(String::new()));
    merged.insert("next_action".into(), Value::String(String::new()));
    merged.insert("created_at".into(), Value::Null);
    for (k, v) in record {
        merged.insert(k.clone(), v.clone());
    }
    let mut merged_gates = gates;
    if let Some(Value::Object(over)) = record.get("approved_gates") {
        for (k, v) in over {
            merged_gates.insert(k.clone(), v.clone());
        }
    }
    merged.insert("approved_gates".into(), Value::Object(merged_gates));
    if merged.get("phase") == Some(&Value::String("validating".into())) {
        merged.insert("phase".into(), Value::String("planning".into()));
    }
    merged
}

/// sfg-1 / slp-followup-gaps D1. The acting record for an UNBOUND session,
/// derived from its own live claims: exactly ONE distinct claimed feature
/// whose `.bee/lanes/<feature>.json` exists and parses with a matching
/// `feature` key. Every other shape — no claim, two or more features, a
/// missing, corrupt or mismatched lane record — returns `None`, and the
/// caller falls back to the default record exactly as it did before.
///
/// Deliberately silent, and deliberately never `Fail`: the loud typed lane
/// refusals belong to a session that DECLARED a lane and got it wrong. A
/// session whose lane was merely inferred is owed no refusal at all, so this
/// path can never be MORE restrictive than today either.
///
/// sfg-3: infallible by signature, like the claim readers it calls. An error
/// escaping here would leave `resolve_write_record` undecidable, and an
/// undecidable write guard fails OPEN on every path — the store data this
/// arm reads must never be able to switch the guard off.
fn claim_derived_lane_record(control_root: &str, session_id: &str) -> Option<Map<String, Value>> {
    let features = session_claimed_features(control_root, session_id);
    let feature = match features.as_slice() {
        [only] => only.clone(),
        _ => return None, // no claim at all, or two features = ambiguous
    };
    // Same lane-name validity requireLaneFeature enforces on the bound path —
    // here it simply disqualifies the derivation instead of refusing.
    if !plain_id_ok(&feature) {
        return None;
    }
    let file = Path::new(control_root)
        .join(".bee")
        .join("lanes")
        .join(format!("{}.json", feature));
    match read_json_g(&file).unwrap_or(None) {
        Some(Value::Object(m)) if m.get("feature") == Some(&Value::String(feature.clone())) => {
            Some(lane_record_from(&feature, &m))
        }
        _ => None, // missing, corrupt, or naming a different feature
    }
}

/// provenance: guards.mjs resolveWriteRecord + state.mjs resolvePipeline.
pub(crate) fn resolve_write_record(
    control_root: &str,
    state: &Map<String, Value>,
    session_id: Option<&str>,
    emit: &mut Emit,
) -> R<RecordResolution> {
    let sid = match session_id.map(js_trim).filter(|s| !s.is_empty()) {
        Some(s) => s,
        None => {
            return Ok(RecordResolution::Ok {
                record: state.clone(),
                source: "default",
                session_unbound: false, // there is no session to bind
            });
        }
    };
    // resolvePipeline(controlRoot, { sessionId }). sfg-4: infallible now —
    // this `?` used to hand a broken `.git` file or an unreadable
    // `product_root` straight to `emit_undecidable`, which switched the whole
    // guard off. See `control_root_for_state` for why the root in hand is the
    // safe answer.
    let control2 = control_root_for_state(control_root);
    let defaults = |session_unbound: bool| -> R<RecordResolution> {
        Ok(RecordResolution::Ok {
            record: read_state(Path::new(control_root))?,
            source: "default",
            session_unbound,
        })
    };
    let session = match read_session(&control2, sid)? {
        Some(s) => s,
        // No record of its own: `bee state session bind` refuses such a
        // session, so naming the binding as a remedy would be a dead end.
        None => return defaults(false),
    };
    let bound = match session.get("lane") {
        Some(Value::String(s)) if !js_trim(s).is_empty() => js_trim(s).to_string(),
        _ => {
            // sfg-1 (D1): before the default record answers, ask this
            // session's OWN live claims which feature it is working under.
            // A claim is a fact the store already holds, written by
            // `bee cells claim` under this same session id — never a guess.
            // Anything short of exactly one usable feature is no opinion, and
            // the default record answers byte-identically to before.
            if let Some(record) = claim_derived_lane_record(&control2, sid) {
                return Ok(RecordResolution::Ok {
                    record,
                    source: "claim",
                    session_unbound: true,
                });
            }
            return defaults(true);
        }
    };
    let session_id_disp = js_disp_opt(session.get("id"));
    // lanePath validity (state.mjs requireLaneFeature).
    if bound.contains('/') || bound.contains('\\') || bound.contains("..") {
        return Ok(RecordResolution::Fail {
            reason: format!(
                "bee lane guard: session \"{}\" is bound to lane \"{}\", which is not a valid lane name (lane feature must be a plain id (no path separators).) — never guessed back to the default pipeline. FIX: rebind or unbind the session (claims bindSessionLane/unbindSessionLane).",
                session_id_disp, bound
            ),
        });
    }
    let file = Path::new(&control2).join(".bee").join("lanes").join(format!("{}.json", bound));
    let file_s = file.to_string_lossy().into_owned();
    let rel_file = np_relative(&control2, &file_s)?;
    if !file.exists() {
        return Ok(RecordResolution::Fail {
            reason: format!(
                "bee lane guard: session \"{}\" is bound to lane \"{}\" but {} does not exist — resolution never guesses back to the default pipeline. FIX: start the lane (startFeature with lane mode) or unbind the session.",
                session_id_disp, bound, rel_file
            ),
        });
    }
    // readLane(control2, bound).
    // readJson warns and yields null on corruption; laneRecordFrom(null) then
    // takes the corrupt-shape arm below — LANE_CORRUPT, same deny, same code.
    let parsed = read_json_g(&file)?;
    let lane_record = parsed.and_then(|v| match v {
        Value::Object(m) if m.get("feature") == Some(&Value::String(bound.clone())) => Some(m),
        _ => None,
    });
    let record = match lane_record {
        None => {
            // readLane's corrupt-shape console.warn line, then LANE_CORRUPT.
            emit.stderr.push_str(&format!(
                "readLane: skipping corrupt lane record \"{}\" for display — mutations through readLaneStrict will refuse loudly. FIX: inspect/restore the file (e.g. \"git checkout -- {}\").\n",
                rel_file, rel_file
            ));
            return Ok(RecordResolution::Fail {
                reason: format!(
                    "bee lane guard: session \"{}\" is bound to lane \"{}\" but its record is corrupt — display never guesses and mutations must refuse. FIX: inspect/restore {}, then retry.",
                    session_id_disp, bound, rel_file
                ),
            });
        }
        Some(m) => m,
    };
    // laneRecordFrom merge over defaultLaneRecord — the shared helper above,
    // the same one sfg-1's claim-derived arm calls.
    Ok(RecordResolution::Ok {
        record: lane_record_from(&bound, &record),
        source: "lane",
        session_unbound: false,
    })
}

// ─── plan.md freeze (hook-teeth D1) ────────────────────────────────────────
// docs/history/<feature>/plan.md denies Edit/Write/MultiEdit once that
// feature's shape gate is approved. The feature is resolved from the path
// segment itself — never from the calling session's own bound feature — so
// a write to one feature's plan.md is judged solely on that feature's gate
// state.

/// Parses "docs/history/<feature>/plan.md" and returns the feature id, or
/// None when the path is not exactly that shape (a nested path, a different
/// filename, or a bare docs/history/ target). CONTEXT.md and every other
/// docs/history file never match, so they never reach the deny below.
pub(crate) fn plan_freeze_feature(normalized: &str) -> Option<String> {
    let rest = normalized.strip_prefix("docs/history/")?;
    let feature = rest.strip_suffix("/plan.md")?;
    if feature.is_empty() || feature.contains('/') {
        return None;
    }
    Some(feature.to_string())
}

/// Lane-aware gate read for the plan-freeze check: `.bee/lanes/<feature>.json`
/// wins when it parses to an object, mirroring resolve_write_record's lane
/// precedence over the default pipeline. Otherwise the control root's own
/// `.bee/state.json` answers (D8, #101), and the `state` handed in answers
/// only when that file is unusable or names another feature. A mismatched
/// feature is "no opinion", never a guess, so the caller allows.
pub(crate) fn plan_freeze_shape_approved(
    control_root: &str,
    state: &Map<String, Value>,
    feature: &str,
) -> R<bool> {
    let lane_file = Path::new(control_root)
        .join(".bee")
        .join("lanes")
        .join(format!("{}.json", feature));
    if let Some(Value::Object(lane)) = read_json_g(&lane_file)? {
        let shape = lane
            .get("approved_gates")
            .and_then(|g| g.as_object())
            .and_then(|g| g.get("shape"))
            .map(|v| v == &Value::Bool(true))
            .unwrap_or(false);
        return Ok(shape);
    }
    let control_state = read_json_g(&Path::new(control_root).join(".bee").join("state.json"))?;
    let effective = match &control_state {
        Some(Value::Object(m)) if m.get("feature") == Some(&Value::String(feature.to_string())) => m,
        _ => state,
    };
    let state_feature = match effective.get("feature") {
        Some(Value::String(s)) => Some(s.as_str()),
        _ => None,
    };
    if state_feature != Some(feature) {
        return Ok(false);
    }
    let shape = effective
        .get("approved_gates")
        .and_then(|g| g.as_object())
        .and_then(|g| g.get("shape"))
        .map(|v| v == &Value::Bool(true))
        .unwrap_or(false);
    Ok(shape)
}

/// provenance: guards.mjs resolveHoldTopology.
pub(crate) fn resolve_hold_topology<'a>(ctx: &'a JsCtx, control_root: &'a str) -> Option<(String, String)> {
    ctx.workspace_root.as_ref()?;
    match &ctx.worktree_id {
        None => Some((control_root.to_string(), "main".to_string())),
        Some(wt) => match &ctx.workspace_id {
            Some(ws) if ws == wt => Some((control_root.to_string(), ws.clone())),
            _ => None,
        },
    }
}

/// provenance: guards.mjs resolveWritePolicyMode.
pub(crate) fn resolve_write_policy_mode(config: &Map<String, Value>) -> &'static str {
    let configured = match config.get("guards") {
        Some(Value::Object(g)) => match g.get("write_policy") {
            Some(Value::String(s)) => js_trim(s).to_string(),
            _ => String::new(),
        },
        _ => String::new(),
    };
    match configured.as_str() {
        "observe" => "observe",
        "shared-disjoint" => "shared-disjoint",
        _ => "isolated",
    }
}

pub(crate) enum Ownership {
    Open,
    Corrupt,
    Blocked { owner: String },
}

/// provenance: guards.mjs checkWorkspaceOwnership.
pub(crate) fn check_workspace_ownership(control_root: &str, ctx: &JsCtx, session_id: &str) -> R<Ownership> {
    let workspace_id = ctx.workspace_id.clone().unwrap_or_else(|| "main".to_string());
    let workspace = match read_workspace(control_root, &workspace_id) {
        WorkspaceRead::Missing => return Ok(Ownership::Open),
        WorkspaceRead::Corrupt => return Ok(Ownership::Corrupt),
        WorkspaceRead::Ok(w) => w,
    };
    let owner = match workspace.get("write_owner_session") {
        Some(v) if truthy(v) => v.clone(),
        _ => return Ok(Ownership::Open),
    };
    if owner == Value::String(session_id.to_string()) {
        return Ok(Ownership::Open);
    }
    let owner_str = match &owner {
        Value::String(s) => s.clone(),
        _ => {
            // readSession(controlRoot, non-string) → sessionPath requireId
            // throws → caught → null → not live → never blocks.
            return Ok(Ownership::Open);
        }
    };
    let owner_session = read_session(control_root, &owner_str)?;
    let live = match owner_session {
        Some(s) if matches!(s.get("status"), Some(Value::String(st)) if st == "closed" || st == "dead") => {
            false // a closed/dead owner session never holds the path live.
        }
        // sfg-4: infallible now. A `last_heartbeat` this reader cannot parse
        // is no evidence the owner went away, so the owner reads LIVE and
        // this guard REFUSES the write — it never falls open.
        Some(s) => !heartbeat_stale(control_root, &s, now_ms()),
        None => false,
    };
    if !live {
        return Ok(Ownership::Open);
    }
    Ok(Ownership::Blocked { owner: owner_str })
}

// ─── checkWrite (provenance: guards.mjs checkWrite, step for step) ─────────

pub(crate) enum WV {
    Allow,
    AllowWarn(String),
    Deny(String),
}

pub(crate) fn check_write(
    root: &str,
    state: &Map<String, Value>,
    rel_path: &str,
    agent_name: Option<&str>,
    session_id: Option<&str>,
    control_root_override: Option<&str>,
    emit: &mut Emit,
) -> R<WV> {
    let normalized = normalize_rel(rel_path);

    if let Some(verb) = direct_edit_verb(&normalized) {
        let fix = if verb == OLD_VERDICT_DATA {
            format!("this file is {verb}; leave it as it is.")
        } else {
            format!("use {verb} instead of editing this file directly.")
        };
        return Ok(WV::Deny(format!(
            "bee direct-edit guard: \"{normalized}\" is CLI-owned — direct edits are blocked in every phase. \
Hand-edited state files reintroduce schema drift (the exact class the CLI validates away). \
FIX: {fix}"
        )));
    }

    if let Some(ext) = docs_history_code_deny(&normalized) {
        return Ok(WV::Deny(format!(
            "bee docs-history guard: \"{}\" writes a \"{}\" code file into docs/history/, which is \
the tech-agnostic KNOWLEDGE layer (.md only — CONTEXT.md, plan.md, reports, walkthrough). Code never lives there. \
FIX: put a persistent verify/helper script in the project's own scripts (committed with the product) and point \
the cell's verify command at it; put a disposable proof in .bee/spikes/<feature>/. Never docs/history.",
            normalized, ext
        )));
    }

    if let Some(kind) = scratch_shape_deny(&normalized) {
        return Ok(WV::Deny(format!(
            "bee scratch-shape guard: \"{}\" looks like {} landing in a tracked directory. \
Every ephemeral file bee writes for its own working purposes belongs in .bee/tmp/<feature-or-session>/ \
(feasibility code in .bee/spikes/<feature>/), never a tracked path (docs/specs/doctrine-layer.md). \
FIX: write it to .bee/tmp/ instead (or .bee/spikes/ for a feasibility proof), and let `bee tmp sweep` clear it later.",
            normalized, kind
        )));
    }

    let topo = resolve_write_topology(root, control_root_override)?;
    let ctx = &topo.ctx;
    let control_root = topo.control_root.clone();

    // D1 (hook-teeth): plan.md freezes mechanically once its own feature's
    // shape gate is approved — resolved from the path segment, never from
    // the calling session's bound feature, and phase-independent like the
    // other path-scoped denies above.
    if let Some(feature) = plan_freeze_feature(&normalized)
        && plan_freeze_shape_approved(&control_root, state, &feature)? {
            return Ok(WV::Deny(format!(
                "bee plan-freeze guard: \"{}\" is {}'s plan.md and its shape gate is approved — \
plan.md freezes once shape is locked and no longer accepts direct edits. \
FIX: stamp a revision (`bee state plan-rev bump --lane {}`) instead of editing in place, or \
unapprove the shape gate first to redraft the plan.",
                normalized, feature, feature
            )));
        }

    let (record, source, session_unbound) =
        match resolve_write_record(&control_root, state, session_id, emit)? {
            RecordResolution::Fail { reason } => return Ok(WV::Deny(reason)),
            RecordResolution::Ok { record, source, session_unbound } => {
                (record, source, session_unbound)
            }
        };
    // sfg-1 (D2): the binding remedy is named only when the DEFAULT record
    // answered AND this session has a record carrying no lane. A lane-bound
    // session, a claim-derived one, and a sessionless call each already have
    // their own correct answer and are never told to bind.
    let bind_remedy = source == "default" && session_unbound;

    // Cross-session hold deny (fsh-7 D3) — sessionId-gated.
    if let Some(sid) = session_id.map(js_trim).filter(|s| !s.is_empty()) {
        if reservation_store_corrupt(root) {
            let res_rel = np_relative(
                root,
                &Path::new(root).join(".bee").join("reservations.json").to_string_lossy(),
            )?;
            return Ok(WV::Deny(format!(
                "bee hold guard: the reservation store ({}) is present but \
unreadable/corrupt — failing closed for a session-aware write rather than silently treating it as empty. \
FIX: inspect/restore the reservation store, then retry.",
                res_rel
            )));
        }
        // sfg-5: infallible now. These lease readers used to `?` a
        // `date_parse_ms` error out of `check_write` to `emit_undecidable`, so
        // ONE lease file carrying an unreadable `expires_at` switched the whole
        // guard off. An unreadable expiry is NOT expired — the lease still
        // conflicts, and this deny still fires.
        let hold_conflicts = find_session_conflicts(root, sid, std::slice::from_ref(&normalized));
        if !hold_conflicts.is_empty() {
            let acting_workspace = ctx.workspace_id.clone().unwrap_or_else(|| "main".to_string());
            let mut same_workspace: Vec<&Resv> = Vec::new();
            for holder in &hold_conflicts {
                let holder_session = holder.session.clone().unwrap_or(Value::Null);
                if session_workspace_id(&control_root, &holder_session)? == acting_workspace {
                    same_workspace.push(holder);
                }
            }
            if let Some(holder) = same_workspace.first() {
                return Ok(WV::Deny(format!(
                    "bee cross-session hold: \"{}\" is held by session \"{}\" (agent {}, cell {}), {}. \
Wait for the hold to expire or coordinate with that session — a cross-session hold is a hard block (D3).",
                    normalized,
                    js_disp_opt(holder.session.as_ref()),
                    js_disp_opt(holder.agent.as_ref()),
                    js_disp_opt(holder.cell.as_ref()),
                    hold_expiry(holder)
                )));
            }
        }
    }

    // Cross-worktree foreign-hold consultation (xwh-4 / msn-14 D4).
    if let Some((main_root, holder_id)) = resolve_hold_topology(ctx, &control_root) {
        if holds_store_corrupt(&main_root) {
            return Ok(WV::Deny(
                "bee cross-worktree hold guard: the shared holds ledger (.bee/runtime/cross-worktree-holds.json \
in the main checkout) is present but unreadable/corrupt — failing closed rather than silently \
treating it as empty. FIX: inspect/restore the ledger in the main checkout, then retry."
                    .to_string(),
            ));
        }
        // sfg-5: infallible now, same class as the lease readers above — an
        // unreadable `mirrored_at` is not evidence the hold lapsed.
        let foreign = find_foreign_holds(&main_root, &holder_id, std::slice::from_ref(&normalized));
        if let Some(hold) = foreign.first() {
            let feature_disp = match hold.get("feature") {
                Some(v) if truthy(v) => js_disp(v),
                _ => "unknown".to_string(),
            };
            let cell_clause = match hold.get("cell") {
                Some(v) if truthy(v) => format!(", cell {}", js_disp(v)),
                _ => String::new(),
            };
            if is_exclusive_path(Path::new(root), &normalized)? {
                return Ok(WV::Deny(format!(
                    "bee cross-worktree hold: \"{}\" is held by checkout \"{}\" (feature {}{}), {}. \
Wait for the hold to expire or coordinate with that checkout — a cross-worktree hold is a hard block.",
                    normalized,
                    js_disp_opt(hold.get("holder")),
                    feature_disp,
                    cell_clause,
                    foreign_hold_expiry(hold)
                )));
            }
            return Ok(WV::AllowWarn(format!(
                "bee cross-worktree hold: \"{}\" is also held by checkout \"{}\" (feature {}{}), {} — \
advisory only (different workspace, not an exclusive resource). \
Coordinate with that checkout if possible; otherwise \"bee worktree merge\" will surface any real conflict \
between the two checkouts at merge time.",
                normalized,
                js_disp_opt(hold.get("holder")),
                feature_disp,
                cell_clause,
                foreign_hold_expiry(hold)
            )));
        }
    }

    // phase = record?.phase || 'idle'
    let phase = match record.get("phase") {
        Some(v) if truthy(v) => v.clone(),
        _ => Value::String("idle".into()),
    };

    let research_route = record
        .get("route")
        .and_then(|r| r.get("class"))
        .and_then(Value::as_str)
        == Some("research");
    if research_route && !normalized.starts_with("docs/") && !normalized.starts_with(".bee/") {
        return Ok(WV::Deny(format!(
            "bee research-class guard: the bound lane's route class is \"research\" and research is read-only — \
writing \"{}\" is refused. Only docs/ and .bee/ accept writes. \
FIX: re-route with `bee state route --set --class <c> --lane <lane>` to a writing class (feature, bugfix, refactor, ...) before editing source; read the class first with `bee orient --class <c>`.",
            normalized
        )));
    }

    // Workspace-ownership deny (msn-21, class (c)).
    if let Some(sid) = session_id.map(js_trim).filter(|s| !s.is_empty()) {
        // sfg-1/sfg-3: `"claim"` is grouped with `"default"` because neither
        // source says anything about who OWNS this checkout — only a
        // DECLARED lane carries that, so a claim-derived session stays
        // subject to this guard exactly as an unbound one always was.
        //
        // What the claim arm DID change is the phase this guard reads:
        // `phase` above comes from the ACTING record, so a claim-derived
        // session is judged on its claimed lane's phase, never on
        // `.bee/state.json`'s. That is the honest reading — the claimed lane
        // IS the phase this session works in — and it moves the trigger set
        // BOTH ways: an unbound session whose claimed lane is `swarming`
        // now skips this deny where an `idle` default record used to reach
        // it, and one whose claimed lane is not `swarming` now reaches it
        // where a `swarming` default record used to skip it. Both
        // directions are pinned by
        // `sfg3_the_ownership_guard_reads_the_claim_derived_phase_not_the_default_one`.
        if matches!(source, "default" | "claim") && phase != Value::String("swarming".into()) {
            let config = read_config(Path::new(&control_root))?;
            if resolve_write_policy_mode(&config) == "isolated" {
                match check_workspace_ownership(&control_root, ctx, sid)? {
                    Ownership::Open => {}
                    Ownership::Corrupt => {
                        let ws_id = ctx.workspace_id.clone().unwrap_or_else(|| "main".to_string());
                        let ws_file = Path::new(&control_root)
                            .join(".bee")
                            .join("runtime")
                            .join("workspaces")
                            .join(format!("{}.json", ws_id));
                        let ws_rel = np_relative(&control_root, &ws_file.to_string_lossy())?;
                        return Ok(WV::Deny(format!(
                            "bee workspace-ownership guard: the workspace record for \"{}\" ({}) is present but \
unreadable/corrupt — failing closed for a session-aware write rather than silently treating it as \
unowned. FIX: inspect/restore the workspace record, then retry.",
                            ws_id, ws_rel
                        )));
                    }
                    Ownership::Blocked { owner } => {
                        let ws_id = ctx.workspace_id.clone().unwrap_or_else(|| "main".to_string());
                        return Ok(WV::Deny(format!(
                            "bee write-policy: workspace \"{}\" is write-owned by session \"{}\" \
— a second write-capable session defaults to isolation, never a shared write into the same checkout. \
FIX: coordinate with that session, wait for its heartbeat to go stale, or start your own feature with \
`bee state start-feature --isolate` (or set guards.auto_isolate to true in .bee/config.json) to work \
in a fresh worktree instead.",
                            ws_id, owner
                        )));
                    }
                }
            }
        }
    }

    if is_terminal_phase(&phase) {
        let config = read_config(Path::new(&control_root))?;
        let idle_gate_on = !matches!(
            config.get("guards"),
            Some(g) if truthy(g) && g.get("idle_gate") == Some(&Value::Bool(false))
        );
        if idle_gate_on && !under_allowed_prefix_intake(&normalized) {
            return Ok(WV::Deny(intake_refusal(
                &phase,
                &format!("writing \"{}\"", normalized),
                "",
                bind_remedy,
            )));
        }
        return Ok(WV::Allow);
    }

    if is_gated_phase(&phase) {
        let execution_approved = record
            .get("approved_gates")
            .and_then(|g| g.get("execution"))
            == Some(&Value::Bool(true));
        if !execution_approved && !under_allowed_prefix_gated(&normalized) {
            return Ok(WV::Deny(format!(
                "bee gate: phase is \"{}\" and gate \"execution\" is not approved — \
writing \"{}\" is blocked. Allowed now: {}. \
Get execution approval (bee-hive) before touching source files.",
                js_disp(&phase),
                normalized,
                GATE_ALLOWED_PREFIXES_GATED.join(", ")
            )));
        }
        return Ok(WV::Allow);
    }

    if phase == Value::String("swarming".into()) {
        let env_agent = std::env::var("BEE_AGENT_NAME").ok().filter(|s| !s.is_empty());
        let agent = agent_name
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .or(env_agent);
        if let Some(agent) = agent {
            let conflicts = find_conflicts(root, &agent, std::slice::from_ref(&normalized));
            if !conflicts.is_empty() {
                let hard: Vec<&Resv> =
                    conflicts.iter().filter(|c| is_hard_conflict(c, &normalized)).collect();
                if !hard.is_empty() {
                    let held = hard
                        .iter()
                        .map(|c| {
                            format!(
                                "{} holds \"{}\" (cell {})",
                                js_disp_opt(c.agent.as_ref()),
                                c.path,
                                js_disp_opt(c.cell.as_ref())
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("; ");
                    return Ok(WV::Deny(format!(
                        "bee reservation conflict: \"{}\" is reserved by another agent — {}. \
Reserve the path first or return [BLOCKED] to the orchestrator.",
                        normalized, held
                    )));
                }
                let warned = conflicts
                    .iter()
                    .map(|c| {
                        format!(
                            "{}'s declared intent \"{}\" (cell {}) covers \"{}\"",
                            js_disp_opt(c.agent.as_ref()),
                            c.path,
                            js_disp_opt(c.cell.as_ref()),
                            normalized
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("; ");
                return Ok(WV::AllowWarn(format!(
                    "bee reservation intent: {} — advisory only (kind: intent), not a hard block.",
                    warned
                )));
            }
        }
        return Ok(WV::Allow);
    }

    if !is_known_phase(&phase) {
        return Ok(WV::Deny(format!(
            "bee phase guard: phase \"{}\" is not a recognized phase — writing \"{}\" is refused rather \
than silently allowed through an unhandled state. FIX: restore a valid phase (bee state set), or if this \
is a legitimate new phase, add explicit dispatch for it in checkWrite.",
            js_disp(&phase),
            normalized
        )));
    }

    Ok(WV::Allow)
}

// ─── checkGitBashCommand (provenance: guards.mjs, full port) ───────────────

pub(crate) fn check_git_bash_command(
    root: &str,
    state: &Map<String, Value>,
    command: &str,
    cwd: &str,
    session_id: Option<&str>,
    control_root_override: Option<&str>,
    worktree_resolution: &str,
    emit: &mut Emit,
) -> R<Option<WV>> {
    let fenced = fence_heredocs(command);
    let deep = tokenize_deep(&fenced);
    let invocations = find_git_invocations(&deep.tokens);
    if let Some(verdict) = outward_arm(
        root,
        cwd,
        control_root_override,
        worktree_resolution,
        session_id,
        &deep,
        &invocations,
        emit,
    )? {
        return Ok(Some(verdict));
    }
    if deep.truncated {
        // A wrapper nested past the depth bound could hide a git verb this
        // scan cannot see — fail open (delegate) rather than silently allow.
        return Err(Nd);
    }
    if invocations.is_empty() {
        // This guard judges git invocations and nothing else. Resolving the
        // acting record first made a lane-resolution failure deny EVERY Bash
        // command — including the `bee state session unbind` those very
        // refusals name as the FIX, which left a session bound to a missing
        // lane unable to run its own escape hatch. The token scan comes
        // first, so a command with no git in it is simply not this guard's
        // business. Nothing is weakened: file writes still resolve the same
        // record through check_write, and every git invocation below still
        // denies on a resolution failure.
        return Ok(None);
    }

    let topo = resolve_write_topology(root, control_root_override)?;
    let (record, source, session_unbound) =
        match resolve_write_record(&topo.control_root, state, session_id, emit)? {
            RecordResolution::Fail { reason } => return Ok(Some(WV::Deny(reason))),
            RecordResolution::Ok { record, source, session_unbound } => {
                (record, source, session_unbound)
            }
        };
    // sfg-1 (D2), same condition as check_write's.
    let bind_remedy = source == "default" && session_unbound;
    let phase = match record.get("phase") {
        Some(v) if truthy(v) => v.clone(),
        _ => Value::String("idle".into()),
    };

    // S2: classify EVERY git invocation in the token list, not just the
    // first — the first REFUSING invocation wins, so an allowed leading
    // command (`git status &&`) can no longer shadow a denied one that
    // follows it (`&& git stash`).
    for invocation in invocations {
        if let Some(wv) = evaluate_git_invocation(
            root,
            &topo,
            &phase,
            cwd,
            command,
            &invocation,
            bind_remedy,
        )? {
            return Ok(Some(wv));
        }
    }
    Ok(None)
}

/// The per-invocation classification body of checkGitBashCommand, run once
/// per git invocation `check_git_bash_command` finds in the token list.
/// `Ok(None)` means this ONE invocation does not deny — the caller moves on
/// to the next invocation, if any.
fn evaluate_git_invocation(
    root: &str,
    topo: &Topo,
    phase: &Value,
    cwd: &str,
    command: &str,
    invocation: &GitInvocation,
    bind_remedy: bool,
) -> R<Option<WV>> {
    let subcommand = invocation.subcommand.as_deref();
    let rest = &invocation.rest;
    // gc-2: concurrent-worker whole-tree denial — phase-independent.
    if let Some(classified) = classify_concurrent_tree_verb(subcommand, rest) {
        match resolve_live_worker_count(root, &topo.control_root, &topo.ctx, classified.verb == "merge")? {
            WorkerCount::Unresolved(reason) => {
                return Ok(Some(WV::Deny(concurrent_tree_refusal(
                    &classified.verb,
                    classified.why,
                    &format!(
                        "the live-worker count could not be resolved ({}), which is treated as more than one worker",
                        reason
                    ),
                    // gc-2: names the actual file so a solo session can fix it directly,
                    // instead of only handing it the heavy temp-index workaround — mirrors
                    // the hold-guard corrupt-store remedy (checks.rs ~356-360), which
                    // covers unreadable as well as unparseable.
                    "FIX: inspect/restore the reservation store (.bee/reservations.json), then retry. \
A genuinely path-scoped `git commit -- <your paths>` is allowed too.",
                ))));
            }
            WorkerCount::Resolved(live) => {
                if live.count > 1 {
                    return Ok(Some(WV::Deny(concurrent_tree_refusal(
                        &classified.verb,
                        classified.why,
                        &live.clause(),
                        CONCURRENT_TREE_TEMP_INDEX_REMEDY,
                    ))));
                }
            }
        }
    }

    // staging-lane D0 (teeth #2): a direct `git commit` (including
    // `--amend`) with cwd inside the REGISTERED staging worktree is refused
    // unless BEE_STAGING_MACHINERY=1 — the env marker `bee staging add` /
    // `bee staging rebuild` set around their OWN merge commits
    // (verbs/staging/mod.rs). Staging is a disposable mixing ground
    // (D0/D0a); its branch has exactly two sanctioned writers, never a
    // hand-run commit. Phase-independent, like gc-2 above — a direct commit
    // on staging is wrong in every phase, not just the terminal one.
    if let Some(reason) = staging_worktree_commit_denial(cwd, subcommand)? {
        return Ok(Some(WV::Deny(reason)));
    }

    if !is_terminal_phase(phase) {
        return Ok(None);
    }

    let config = crate::config_layers::read_merged(
            Path::new(&topo.control_root),
            crate::config_layers::CorruptPolicy::Strict,
        );
    let idle_gate_on = !matches!(
        config.get("guards"),
        Some(g) if truthy(g) && g.get("idle_gate") == Some(&Value::Bool(false))
    );
    if !idle_gate_on {
        return Ok(None);
    }

    const READONLY: [&str; 13] = [
        "status", "log", "diff", "show", "rev-parse", "ls-files", "check-ignore", "merge-base",
        "rev-list", "describe", "blame", "cat-file", "fetch",
    ];
    if let Some(sub) = subcommand {
        if READONLY.contains(&sub) {
            return Ok(None); // { allow: true } — no denial
        }
        if idle_gate_safe_form(sub, rest) {
            return Ok(None); // { allow: true } — safe (non-mutating) spelling of this verb
        }
    }

    if subcommand == Some("push") {
        if invocation.globals.is_empty() && push_main_bookkeeping(rest) {
            return Ok(None);
        }
        return Ok(Some(WV::Deny(intake_refusal(
            phase,
            "`git push`",
            "git push is outward-facing and is never exempted from this gate, regardless of what it would push. ",
            bind_remedy,
        ))));
    }

    const MUTATING: [&str; 15] = [
        "commit", "add", "rm", "mv", "checkout", "restore", "tag", "merge", "reset", "stash",
        "clean", "apply", "cherry-pick", "revert", "rebase",
    ];
    const PATH_RESOLVABLE: [&str; 6] = ["commit", "add", "rm", "mv", "checkout", "restore"];
    if let Some(sub) = subcommand
        && MUTATING.contains(&sub) {
            let resolved = if PATH_RESOLVABLE.contains(&sub) {
                resolve_git_mutation_paths(cwd, sub, rest)
            } else {
                None
            };
            let paths = match resolved {
                None => {
                    return Ok(Some(WV::Deny(intake_refusal(
                        phase,
                        &format!(
                            "running `git {}` (its changed paths could not be proved bookkeeping-only)",
                            sub
                        ),
                        "",
                        bind_remedy,
                    ))));
                }
                Some(p) => p,
            };
            let offending = paths
                .iter()
                .map(|p| normalize_rel(p))
                .find(|p| !under_allowed_prefix_intake(p) && !skill_projection_path(p));
            if let Some(off) = offending {
                return Ok(Some(WV::Deny(intake_refusal(
                    phase,
                    &format!("running `git {}` — it would change \"{}\"", sub, off),
                    "",
                    bind_remedy,
                ))));
            }
            return Ok(None); // { allow: true, kind: 'git-bookkeeping' }
        }

    let named = match subcommand {
        Some(s) => s.to_string(),
        None => js_trim(command).to_string(),
    };
    Ok(Some(WV::Deny(intake_refusal(
        phase,
        &format!("running `git {}`", named),
        "This git subcommand is not recognized as read-only or as a modeled bookkeeping-eligible mutation, so it is refused rather than assumed safe. ",
        bind_remedy,
    ))))
}

/// staging-lane D0 teeth #2. `Ok(None)` on every "not applicable" path (not
/// a commit, the machinery env is set, no staging record yet, cwd resolves
/// outside staging) — fail OPEN, because an unreadable/absent staging
/// record must never block an ordinary commit that has nothing to do with
/// staging. Resolves `cwd` FRESH through `resolve_context` rather than
/// reusing the caller's `Topo` — `Topo.ctx.workspace_root` comes from
/// `resolve_write_topology`'s `root` (bee's own store-root resolution,
/// which substitutes the MAIN root for an ungranted linked worktree, and
/// the staging worktree is never granted), so it would silently miss every
/// staging commit; `cwd` is the git invocation's REAL location and always
/// resolves to the worktree it actually runs in, grant or no grant. Path
/// comparison goes through `path_identity::canonical_paths_equal` (the same
/// windows-path-identity wpi-1 fix `resolve_worktree_by_id` already uses),
/// never a byte compare.
fn staging_worktree_commit_denial(cwd: &str, subcommand: Option<&str>) -> R<Option<String>> {
    if subcommand != Some("commit") {
        return Ok(None);
    }
    if std::env::var("BEE_STAGING_MACHINERY").as_deref() == Ok("1") {
        return Ok(None);
    }
    let ctx = match resolve_context(cwd)? {
        CtxOutcome::Ok(c) => c,
        CtxOutcome::Threw => return Ok(None),
    };
    let (Some(workspace_root), Some(control_root)) = (ctx.workspace_root, ctx.control_root) else {
        return Ok(None);
    };
    let record = match crate::verbs::staging::read_staging_record(Path::new(&control_root)) {
        Ok(Some(r)) => r,
        _ => return Ok(None),
    };
    if !crate::path_identity::canonical_paths_equal(Path::new(&workspace_root), &record.worktree_root) {
        return Ok(None);
    }
    Ok(Some(format!(
        "bee staging-worktree commit guard: `git commit` is refused inside the staging worktree ({}) — \
staging-lane D0/D0a: staging is a disposable mixing ground, and its branch has exactly two sanctioned \
writers (\"bee staging add\", \"bee staging rebuild\"), never a hand-run commit. FIX: fix on the feature \
branch, then \"bee staging add --feature <slug>\" to re-merge it into staging.",
        record.worktree_root.display()
    )))
}

const OUTWARD_AGENTS: [&str; 4] = ["claude", "codex", "pi", "opencode"];

const GH_READ_ONLY_LIST: &str = "pr view|list|status|checks|diff, run list|view|watch|download, \
issue view|list, release view|list|download, repo view, workflow list|view, search <any>, \
cache list, label list, status, auth status, api with an explicit GET, and api graphql with no mutation";

fn outward_arm(
    root: &str,
    cwd: &str,
    control_root_override: Option<&str>,
    worktree_resolution: &str,
    session_id: Option<&str>,
    deep: &DeepTokens,
    invocations: &[GitInvocation],
    emit: &mut Emit,
) -> R<Option<WV>> {
    if worktree_resolution != "linked-valid" {
        return Ok(None);
    }
    let mut config: Option<Map<String, Value>> = None;
    if deep.truncated {
        let words: Vec<String> = deep
            .tokens
            .iter()
            .flat_map(|t| t.split_whitespace().map(str::to_string))
            .collect();
        let pushed = find_git_invocations(&words)
            .iter()
            .any(|i| i.subcommand.as_deref() == Some("push"));
        let launched = words
            .iter()
            .map(|t| command_basename(t))
            .find(|b| b == "gh" || OUTWARD_AGENTS.contains(&b.as_str()));
        let (form, blocked) = match (pushed, launched) {
            (true, _) => (OutwardForm::Push, "`git push`".to_string()),
            (false, Some(head)) if head == "gh" => (OutwardForm::Gh, "`gh`".to_string()),
            (false, Some(head)) => (OutwardForm::Launch, format!("`{head}`")),
            (false, None) => {
                push_gap(
                    emit,
                    Path::new(root),
                    "worker-outward-opaque-wrapper",
                    "a wrapper nested past the depth bound hid its payload from the worker-outward scan".to_string(),
                );
                return Ok(None);
            }
        };
        if !outward_guard_on(&mut config, root, control_root_override)? {
            return Ok(None);
        }
        if matches!(form, OutwardForm::Launch)
            && leader_holds_worktree_grant(root, control_root_override, session_id)?
        {
            return Ok(None);
        }
        return Ok(Some(WV::Deny(outward_refusal(form, &blocked, cwd))));
    }

    if invocations.iter().any(|i| i.subcommand.as_deref() == Some("push")) {
        if !outward_guard_on(&mut config, root, control_root_override)? {
            return Ok(None);
        }
        return Ok(Some(WV::Deny(outward_refusal(OutwardForm::Push, "`git push`", cwd))));
    }

    for segment in deep.tokens.split(|t| is_separator(t)) {
        let Some((head_index, head)) = outward_segment_head(segment) else {
            continue;
        };
        let rest = &segment[head_index + 1..];
        if head == "gh" {
            let (sub, args) = gh_sub_and_args(rest);
            if gh_read_only_form(sub, args) {
                continue;
            }
            if !outward_guard_on(&mut config, root, control_root_override)? {
                return Ok(None);
            }
            let verb = args.iter().find(|t| !t.starts_with('-'));
            let blocked = match verb {
                Some(v) => format!("`gh {sub} {v}`"),
                None => format!("`gh {sub}`"),
            };
            return Ok(Some(WV::Deny(outward_refusal(OutwardForm::Gh, &blocked, cwd))));
        }
        if OUTWARD_AGENTS.contains(&head.as_str()) {
            if codex_read_only_exec(&head, rest) {
                continue;
            }
            if !outward_guard_on(&mut config, root, control_root_override)? {
                return Ok(None);
            }
            let configured = config
                .as_ref()
                .is_some_and(|c| configured_cli_command(c, &segment[head_index..]));
            if configured || leader_holds_worktree_grant(root, control_root_override, session_id)? {
                continue;
            }
            return Ok(Some(WV::Deny(outward_refusal(
                OutwardForm::Launch,
                &format!("`{head}`"),
                cwd,
            ))));
        }
    }
    Ok(None)
}

fn leader_holds_worktree_grant(
    root: &str,
    control_root_override: Option<&str>,
    session_id: Option<&str>,
) -> R<bool> {
    let Some(sid) = session_id.map(js_trim).filter(|s| !s.is_empty()) else {
        return Ok(false);
    };
    let topo = resolve_write_topology(root, control_root_override)?;
    let (Some(workspace_root), Some(workspace_id), Some(worktree_id)) = (
        topo.ctx.workspace_root.as_deref(),
        topo.ctx.workspace_id.as_deref(),
        topo.ctx.worktree_id.as_deref(),
    ) else {
        return Ok(false);
    };
    if workspace_id != worktree_id {
        return Ok(false);
    }
    Ok(session_claimed_features(&topo.control_root, sid).is_empty()
        && session_claimed_features(workspace_root, sid).is_empty())
}

fn outward_guard_on(
    slot: &mut Option<Map<String, Value>>,
    root: &str,
    control_root_override: Option<&str>,
) -> R<bool> {
    if slot.is_none() {
        let topo = resolve_write_topology(root, control_root_override)?;
        let config = crate::config_layers::read_merged(
            Path::new(&topo.control_root),
            crate::config_layers::CorruptPolicy::Strict,
        );
        if matches!(
            config.get("guards"),
            Some(g) if truthy(g) && g.get("worker_outward") == Some(&Value::Bool(false))
        ) {
            return Ok(false);
        }
        *slot = Some(config);
    }
    Ok(true)
}

fn outward_refusal(form: OutwardForm, blocked: &str, cwd: &str) -> String {
    let id = derive_current_worktree(cwd).ok().flatten().map(|(_, id)| id);
    let named = id.as_deref().unwrap_or("<worktree-id>");
    let head = match form {
        OutwardForm::Push => format!(
            "bee worker-outward guard denied this shell command: {blocked} is outward-facing and is \
never exempted inside a linked worktree, regardless of what it would push."
        ),
        OutwardForm::Gh => format!(
            "bee worker-outward guard denied this shell command: {blocked} writes to GitHub or moves \
the checkout, and a linked worktree never does either. Reads still run here: {GH_READ_ONLY_LIST}."
        ),
        OutwardForm::Launch => format!(
            "bee worker-outward guard denied this shell command: {blocked} starts another agent, and \
a worker inside the linked worktree \"{named}\" runs exactly the one cell it was handed — starting \
helpers is the leader's."
        ),
    };
    format!("{head} {}", outward_fix_line(form, id.as_deref()))
}

pub(crate) fn command_basename(token: &str) -> String {
    token.replace('\\', "/").rsplit('/').next().unwrap_or("").to_string()
}

pub(crate) fn outward_segment_head(segment: &[String]) -> Option<(usize, String)> {
    let mut i = 0usize;
    while i < segment.len() {
        let token = segment[i].as_str();
        if token == "timeout" {
            let numeric = segment.get(i + 1).is_some_and(|n| {
                !n.is_empty() && n.chars().all(|c| c.is_ascii_digit() || c == '.')
            });
            i += if numeric { 2 } else { 1 };
            continue;
        }
        let skipped = matches!(
            token,
            "env" | "npx" | "bunx" | "sudo" | "nohup" | "command" | "exec" | "(" | "{" | "!"
        ) || token.starts_with('-')
            || is_env_assignment(token);
        if skipped {
            i += 1;
            continue;
        }
        return Some((i, command_basename(token)));
    }
    None
}

fn is_env_assignment(token: &str) -> bool {
    let Some(eq) = token.find('=') else {
        return false;
    };
    let name = &token[..eq];
    let mut chars = name.chars();
    let head = chars.next();
    head.is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

pub(crate) fn codex_read_only_exec(head: &str, rest: &[String]) -> bool {
    head == "codex"
        && rest.first().map(String::as_str) == Some("exec")
        && rest
            .windows(2)
            .any(|w| (w[0] == "--sandbox" || w[0] == "-s") && w[1] == "read-only")
}

fn configured_cli_command(config: &Map<String, Value>, segment: &[String]) -> bool {
    let line = segment.join(" ");
    ["team", "models"]
        .iter()
        .filter_map(|key| config.get(*key).and_then(Value::as_object))
        .flat_map(|slots| slots.values())
        .filter_map(Value::as_object)
        .flat_map(|runtime| runtime.values())
        .any(|slot| {
            slot.get("kind").and_then(Value::as_str) == Some("cli")
                && slot
                    .get("command")
                    .and_then(Value::as_str)
                    .is_some_and(|c| !c.is_empty() && line.starts_with(c))
        })
}

pub(crate) fn gh_sub_and_args(rest: &[String]) -> (&str, &[String]) {
    let mut i = 0usize;
    while i < rest.len() {
        let token = rest[i].as_str();
        if matches!(token, "-R" | "--repo" | "--hostname") {
            i += 2;
            continue;
        }
        if token.starts_with('-') {
            i += 1;
            continue;
        }
        return (token, &rest[i + 1..]);
    }
    ("", &rest[rest.len()..])
}

pub(crate) fn gh_read_only_form(sub: &str, rest: &[String]) -> bool {
    let verb = rest.iter().find(|t| !t.starts_with('-')).map(String::as_str);
    match sub {
        "pr" => matches!(verb, Some("view" | "list" | "status" | "checks" | "diff")),
        "run" => matches!(verb, Some("list" | "view" | "watch" | "download")),
        "issue" => matches!(verb, Some("view" | "list")),
        "release" => matches!(verb, Some("view" | "list" | "download")),
        "repo" => verb == Some("view"),
        "workflow" => matches!(verb, Some("list" | "view")),
        "cache" => verb == Some("list"),
        "label" => verb == Some("list"),
        "auth" => verb == Some("status"),
        "search" | "status" => true,
        "api" => gh_api_read_only_form(verb, rest),
        _ => false,
    }
}

fn gh_api_read_only_form(target: Option<&str>, rest: &[String]) -> bool {
    if rest.iter().any(|t| t == "--input" || t.starts_with("--input=")) {
        return false;
    }
    if target == Some("graphql") {
        return !rest.iter().any(|t| t.contains("mutation"));
    }
    match gh_api_method(rest) {
        Some(method) => method.eq_ignore_ascii_case("get"),
        None => !rest.iter().any(|t| {
            matches!(t.as_str(), "-f" | "-F" | "--field" | "--raw-field")
                || t.starts_with("--field=")
                || t.starts_with("--raw-field=")
        }),
    }
}

fn gh_api_method(rest: &[String]) -> Option<&str> {
    for (i, token) in rest.iter().enumerate() {
        if token == "-X" || token == "--method" {
            return rest.get(i + 1).map(String::as_str);
        }
        if let Some(glued) = token.strip_prefix("-X")
            && !glued.is_empty() {
                return Some(glued);
            }
        if let Some(joined) = token.strip_prefix("--method=") {
            return Some(joined);
        }
    }
    None
}

/// Idle-gate safe-form table: per-verb predicates that admit a read-only
/// SPELLING of a verb that also has mutating spellings — checked only at the
/// terminal-phase idle gate, before the `push`/`MUTATING`/unrecognized-deny
/// arms below. A verb absent here (or a spelling the predicate rejects)
/// falls through unchanged.
fn idle_gate_safe_form(sub: &str, rest: &[String]) -> bool {
    match sub {
        // `--list` allows, as today. Otherwise: no positional (non-flag)
        // token, and no flags-only mutator — `-u`/`--set-upstream` (catches
        // the `--set-upstream-to=x` `=`-spelling and attached `-uorigin/main`),
        // `--unset-upstream`, `--edit-description`.
        "branch" => {
            rest.iter().any(|t| t == "--list")
                || (!rest.iter().any(|t| !t.starts_with('-'))
                    && !rest.iter().any(|t| {
                        t.starts_with("-u")
                            || t.starts_with("--set-upstream")
                            || t.starts_with("--unset-upstream")
                            || t.starts_with("--edit-description")
                    }))
        }
        // Today's behavior, kept: `tag` shared the replaced flag-gated arm.
        "tag" => rest.iter().any(|t| t == "--list"),
        // No positional token — bare and `-v`/`--verbose` both pass this
        // way; every mutating `remote` form carries a positional subcommand.
        "remote" => !rest.iter().any(|t| !t.starts_with('-')),
        // FIRST token, not first-positional: `git stash -- list` routes to
        // `stash push` with pathspec `list` (verified against git 2.43.0).
        "stash" => matches!(rest.first().map(String::as_str), Some("list") | Some("show")),
        "worktree" => rest.first().map(String::as_str) == Some("list"),
        // No positional, or first positional is `show`. `expire`/`delete`
        // are positionals and fall through to the unrecognized-deny arm.
        "reflog" => match rest.iter().find(|t| !t.starts_with('-')) {
            None => true,
            Some(w) => w == "show",
        },
        // Denied only for git-level pager spawn — arbitrary command the
        // tokenizer never sees.
        "grep" => !rest
            .iter()
            .any(|t| t.starts_with("-O") || t.starts_with("--open-files-in-pager")),
        _ => false,
    }
}
