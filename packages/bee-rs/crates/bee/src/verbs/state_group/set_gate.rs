// routing, `state set`, `state gate` and `state plan-rev bump`
//
// Split out of the single 6.1k-line verbs/state_group.rs. Code unchanged; only module placement and item visibility moved.
#![allow(unused_imports)]

use super::*;
use super::gate_bookkeeping::{finish_plan, prepare_plan};
use crate::fsutil::{
    append_jsonl, ensure_dir, read_json, warn_corrupt_json, write_json_atomic, ReadJson,
};
use crate::jsjson;
use crate::lock::{self, AcquireOnce, LockGuard};
use crate::verbs::reservations::{
    date_parse_val, finish, iso_from_ms, jget, js_disp, js_disp_opt,
    js_numberify, js_trim, keys_known, now_iso, now_ms, parse_flags, parse_flags_for, prelude,
    truthy, Ctx, Err2, Ex, Exotic, FlagV, Flags, Out, Pre, R2,
};
use crate::verbs::reservations::{list_reservations, paths_overlap, rebuild_reservations_projection};
use crate::verbs::workspace_store as ws;
use crate::verbs::workflow_store::{
    acquire_named_lock, acquire_workflow_lock, adopt_mailbox_handoff, create_workflow,
    find_live_workflow, NewWorkflow,
    gates_patch_from_record, lane_lock_name, lane_path, list_lanes, list_workflows,
    newest_open_handoff_mailbox_record, projection_lock_name, read_lane_display, read_lane_strict,
    rebuild_handoff_projection, rebuild_handoff_projection_reporting, rebuild_lane_projection,
    rebuild_lane_projection_reporting, rebuild_state_projection,
    rebuild_state_projection_reporting, update_workflow, update_workflow_assuming_lock,
    update_workflow_assuming_lock_with, wf_id, workflows_list_sort, write_lane,
    write_mailbox_handoff, MailboxAdopt, GATE_ACTOR_VALUES, GATE_BYPASS_LEVELS,
};
use crate::verbs::decisions::{do_log, LogParams};
use crate::verbs::drivers::{has_capture_deferral_decision, js_join, scribing_debt};
use serde_json::{json, Map, Value};
use std::ffi::OsString;
use std::path::{Path, PathBuf, MAIN_SEPARATOR};
use std::process::ExitCode;
use std::time::Instant;

// ─── routing ───────────────────────────────────────────────────────────────

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    if args.first()?.to_str()? != "state" {
        return None;
    }
    let toks: Vec<&str> = args[1..]
        .iter()
        .map(|a| a.to_str())
        .collect::<Option<Vec<_>>>()?;
    if toks.contains(&"--help") {
        return None; // main()'s group-scoped help path
    }
    // splitCommandTokens: leading command tokens end at the first "--" token.
    let split = toks.iter().position(|t| t.starts_with("--")).unwrap_or(toks.len());
    let (leading, rest) = toks.split_at(split);
    let (verb, consumed): (&str, usize) = match leading {
        ["set", ..] => ("set", 1),
        ["gate", "preview", ..] => ("gate.preview", 2),
        ["gate", ..] => ("gate", 1),
        ["waiting-on", "set", ..] => ("waiting-on.set", 2),
        ["waiting-on", "clear", ..] => ("waiting-on.clear", 2),
        ["plan-rev", "bump", ..] => ("plan-rev.bump", 2),
        ["plan-conflicts", "derive", ..] => ("plan-conflicts.derive", 2),
        ["plan-conflicts", "verdict", ..] => ("plan-conflicts.verdict", 2),
        ["worker", "add", ..] => ("worker.add", 2),
        ["worker", "update", ..] => ("worker.update", 2),
        ["worker", "remove", ..] => ("worker.remove", 2),
        ["worker", "clear", ..] => ("worker.clear", 2),
        ["worker", "prune", ..] => ("worker.prune", 2),
        ["scribing-run", ..] => ("scribing-run", 1),
        ["compounding-run", ..] => ("compounding-run", 1),
        ["lanes", ..] => ("lanes", 1),
        ["session", "list", ..] => ("session.list", 2),
        ["session", "bind", ..] | ["session", "attach", ..] => ("session.bind", 2),
        ["session", "unbind", ..] => ("session.unbind", 2),
        ["session", "release", ..] => ("session.release", 2),
        ["handoff", "write", ..] => ("handoff.write", 2),
        ["handoff", "adopt", ..] => ("handoff.adopt", 2),
        ["handoff", "dismiss", ..] => ("handoff.dismiss", 2),
        ["handoff", "show", ..] => ("handoff.show", 2),
        ["handoff", "send", ..] => ("handoff.send", 2),
        ["handoff", "check", ..] => ("handoff.check", 2),
        ["workflows", "list", ..] => ("workflows.list", 2),
        ["workflows", "close", ..] => ("workflows.close", 2),
        ["rebuild-projections", ..] => ("rebuild-projections", 1),
        ["route", ..] => ("route", 1),
        ["start-feature", ..] => ("start-feature", 1),
        ["advisor-ref", "record", ..] => ("advisor-ref.record", 2),
        ["advisor-ref", "show", ..] => ("advisor-ref.show", 2),
        _ => return None, // compact-*/unknown → Node
    };
    if leading.len() != consumed {
        return None; // "Unexpected argument" — Node's own refusal path
    }
    let (flags, use_json) = if verb == "handoff.check" {
        parse_flags_for(rest, &["run"])?
    } else {
        parse_flags(rest)?
    };
    match verb {
        "set" => run_set(flags, use_json, t0),
        "gate.preview" => run_gate_preview(flags, use_json, t0),
        "gate" => run_gate(flags, use_json, t0),
        "waiting-on.set" => run_waiting_on_set(flags, use_json, t0),
        "waiting-on.clear" => run_waiting_on_clear(flags, use_json, t0),
        "plan-rev.bump" => run_plan_rev_bump(flags, use_json, t0),
        "plan-conflicts.derive" => run_plan_conflicts_derive(flags, use_json, t0),
        "plan-conflicts.verdict" => run_plan_conflicts_verdict(flags, use_json, t0),
        "worker.add" => run_worker_add(flags, use_json, t0),
        "worker.update" => run_worker_update(flags, use_json, t0),
        "worker.remove" => run_worker_remove(flags, use_json, t0),
        "worker.clear" => run_worker_clear(flags, use_json, t0),
        "worker.prune" => run_worker_prune(flags, use_json, t0),
        "scribing-run" => run_scribing_run(flags, use_json, t0),
        "compounding-run" => run_compounding_run(flags, use_json, t0),
        "lanes" => run_lanes(flags, use_json, t0),
        "session.list" => run_session_list(flags, use_json, t0),
        "session.bind" => run_session_bind(flags, use_json, t0),
        "session.unbind" => run_session_unbind(flags, use_json, t0),
        "session.release" => run_session_release(flags, use_json, t0),
        "handoff.write" => run_handoff_write(flags, use_json, t0),
        "handoff.adopt" => run_handoff_adopt(flags, use_json, t0),
        "handoff.dismiss" => run_handoff_dismiss(flags, use_json, t0),
        "handoff.show" => run_handoff_show(flags, use_json, t0),
        "handoff.send" => run_handoff_send(flags, use_json, t0),
        "handoff.check" => run_handoff_check(flags, use_json, t0),
        "workflows.list" => run_workflows_list(flags, use_json, t0),
        "workflows.close" => run_workflows_close(flags, use_json, t0),
        "rebuild-projections" => run_rebuild_projections(flags, use_json, t0),
        "route" => run_route(flags, use_json, t0),
        "start-feature" => run_start_feature(flags, use_json, t0),
        "advisor-ref.record" => run_advisor_ref_record(flags, use_json, t0),
        "advisor-ref.show" => run_advisor_ref_show(flags, use_json, t0),
        _ => None,
    }
}


pub(crate) fn go(cmd: &'static str, use_json: bool, t0: Instant) -> Option<Result<Ctx, ExitCode>> {
    match crate::verbs::drivers::ctx_serving_granted(cmd, use_json, t0)? {
        Ok(c) => Some(Ok(c)),
        Err(code) => Some(Err(code)),
    }
}


// ─── state set ─────────────────────────────────────────────────────────────

/// The `compounding-complete` scribing-debt door's outcome (chain-integrity
/// D2 / D1-REVISED, docs/decisions/index.md:1554,1569): entering
/// "compounding-complete" is refused while `scribingDebt(feature) > 0`. Two
/// escapes, both loud, either one sufficient: `--waive-scribing-debt` (the
/// caller logs a decision naming the feature and every waived cell) or an
/// already-logged `capture-deferral` decision naming the feature — the SAME
/// escape `bee close` accepts (drivers::has_capture_deferral_decision, reused
/// verbatim so the two doors can never disagree about what counts as debt).
pub(crate) enum ScribingDoor {
    /// No debt stood, or standing debt was already covered by a logged
    /// `capture-deferral` decision — nothing further to log.
    Clear,
    /// Debt stood and was waived via `--waive-scribing-debt` — the caller
    /// logs a decision naming `ids` AFTER the write succeeds.
    Waived { ids: Vec<Value> },
}

/// Reuses drivers::scribing_debt / has_capture_deferral_decision (the exact
/// counter and reader `bee close`'s own D1 door uses) rather than a second,
/// independently-drifting copy.
pub(crate) fn scribing_debt_close_door(
    root: &Path,
    feature: &str,
    waive: bool,
) -> R2<Result<ScribingDoor, String>> {
    let debt = scribing_debt(root, feature)?;
    if debt.count == 0 {
        return Ok(Ok(ScribingDoor::Clear));
    }
    if waive {
        return Ok(Ok(ScribingDoor::Waived { ids: debt.ids }));
    }
    if has_capture_deferral_decision(root, feature)? {
        return Ok(Ok(ScribingDoor::Clear));
    }
    Ok(Err(format!(
        "set: refusing to enter \"compounding-complete\" for feature \"{feature}\" \u{2014} {} capped behavior_change cell(s) have not been synced to their area spec: {}.\n\"compounding-complete\" asserts that scribing already ran for them. It has not.\nFIX: run bee-capturing to merge the settled behavior, then `bee state scribing-run --feature {feature} ...` to stamp it.\nIf the behavior genuinely belongs in no spec, retry with --waive-scribing-debt \u{2014} it is permitted, but it logs a decision naming every cell you waived; the same escape bee close accepts also works here \u{2014} run bee audit log --kind capture-deferral --feature {feature} --note \"<why>\" first.",
        debt.count,
        js_join(&debt.ids, ", "),
    )))
}

/// scribing-integrity D1 — the second scribing-debt wall: a real --feature
/// swap on the default record while the OUTGOING feature carries unpaid
/// debt is refused the same way a close would be. Reuses
/// drivers::scribing_debt / has_capture_deferral_decision (the exact
/// counter and reader `bee close`'s own D1 door and
/// scribing_debt_close_door above both use) rather than a second,
/// independently-drifting copy. Lanes never reach here: --feature is
/// already refused alongside --lane (and against a session-auto-resolved
/// lane) before this runs.
pub(crate) fn scribing_debt_swap_door(
    root: &Path,
    outgoing_feature: &str,
    waive: bool,
) -> R2<Result<ScribingDoor, String>> {
    let debt = scribing_debt(root, outgoing_feature)?;
    if debt.count == 0 {
        return Ok(Ok(ScribingDoor::Clear));
    }
    if waive {
        return Ok(Ok(ScribingDoor::Waived { ids: debt.ids }));
    }
    if has_capture_deferral_decision(root, outgoing_feature)? {
        return Ok(Ok(ScribingDoor::Clear));
    }
    Ok(Err(format!(
        "set: refusing to swap away from feature \"{outgoing_feature}\" \u{2014} {} capped behavior_change cell(s) have not been synced to their area spec: {}.\nSetting --feature abandons \"{outgoing_feature}\" without ever reaching its close \u{2014} the scribing debt would go silent, with no session left to hit the compounding-complete wall for it.\nFIX: run bee-capturing to merge the settled behavior into its area spec, then `bee state scribing-run --feature {outgoing_feature} ...` to stamp it.\nIf the behavior genuinely belongs in no spec, retry with --waive-scribing-debt \u{2014} it is permitted, but it logs a decision naming every cell you waived; the same escape bee close accepts also works here \u{2014} run bee audit log --kind capture-deferral --feature {outgoing_feature} --note \"<why>\" first.",
        debt.count,
        js_join(&debt.ids, ", "),
    )))
}

/// D4 — the waiver is loud and attributable: logged AFTER the state/lane
/// write succeeds (so a refused mutation never leaves a decision claiming one
/// happened; decisions.jsonl sits outside the state/lane lock's scope).
/// Wording precedent: decision ee519057 in .bee/decisions.jsonl.
fn log_scribing_debt_waiver(root: &Path, feature: &str, ids: &[Value]) -> R2<()> {
    let decision = format!(
        "Closed feature \"{feature}\" with scribing debt WAIVED for {} capped behavior_change cell(s): {}.",
        ids.len(),
        js_join(ids, ", "),
    );
    let rationale = "Explicitly waived via `state set --phase compounding-complete --waive-scribing-debt`. bee refuses this close by default (chain-integrity D2); the waiver is the sanctioned door, and this record is its price.".to_string();
    match do_log(
        root,
        LogParams {
            decision,
            rationale,
            alternatives: None,
            scope: "repo".to_string(),
            source: "agent".to_string(),
            confidence_raw: None,
            tags: Some(vec!["scribing".to_string(), "state".to_string()]),
            relation: Some("none".to_string()),
            trigger: None,
            feature: None,
            rejected: None,
        },
        15,
    )? {
        Out::Emit(..) => Ok(()),
        Out::Thrown(_) => Err(Err2::Ex),
    }
}

/// scribing-integrity D1 — the swap-waiver twin of log_scribing_debt_waiver
/// above: same logged-after-write discipline, same tags, its own decision
/// text naming the ABANDONED feature (there is no "closed feature" here —
/// the record just moved on to a different one).
fn log_scribing_debt_swap_waiver(root: &Path, outgoing_feature: &str, ids: &[Value]) -> R2<()> {
    let decision = format!(
        "Swapped away from feature \"{outgoing_feature}\" with scribing debt WAIVED for {} capped behavior_change cell(s): {}.",
        ids.len(),
        js_join(ids, ", "),
    );
    let rationale = "Explicitly waived via `state set --feature <new> --waive-scribing-debt`. bee refuses a feature swap over unpaid debt by default (scribing-integrity D1); the waiver is the sanctioned door, and this record is its price.".to_string();
    match do_log(
        root,
        LogParams {
            decision,
            rationale,
            alternatives: None,
            scope: "repo".to_string(),
            source: "agent".to_string(),
            confidence_raw: None,
            tags: Some(vec!["scribing".to_string(), "state".to_string()]),
            relation: Some("none".to_string()),
            trigger: None,
            feature: None,
            rejected: None,
        },
        15,
    )? {
        Out::Emit(..) => Ok(()),
        Out::Thrown(_) => Err(Err2::Ex),
    }
}

/// compounding-gate D2 — the freshness-waiver twin of the block above: logged
/// only when `check_phase_transition` actually NEEDED `--waive-compounding`
/// to pass (never on a naturally fresh transition).
fn log_compounding_waiver(root: &Path, feature: &str) -> R2<()> {
    let decision = format!(
        "Closed feature \"{feature}\" with the compounding-run freshness check WAIVED \u{2014} no fresh recorded `state compounding-run` (matching the last scribing run) was found."
    );
    let rationale = "Explicitly waived via `state set --phase compounding-complete --waive-compounding`. bee refuses this close by default (compounding-gate D2); the waiver is the sanctioned door, and this record is its price.".to_string();
    match do_log(
        root,
        LogParams {
            decision,
            rationale,
            alternatives: None,
            scope: "repo".to_string(),
            source: "agent".to_string(),
            confidence_raw: None,
            tags: Some(vec!["scribing".to_string(), "state".to_string()]),
            relation: Some("none".to_string()),
            trigger: None,
            feature: None,
            rejected: None,
        },
        15,
    )? {
        Out::Emit(..) => Ok(()),
        Out::Thrown(_) => Err(Err2::Ex),
    }
}

pub(crate) fn run_set(flags: Flags, use_json: bool, t0: Instant) -> Option<ExitCode> {
    if !keys_known(
        &flags,
        &[
            "phase", "mode", "feature", "next-action", "summary", "owner", "lane", "no-lane",
            "waive-scribing-debt", "waive-compounding",
        ],
    ) {
        return None;
    }
    for b in ["no-lane", "waive-scribing-debt", "waive-compounding"] {
        if !bool_flag_ok(&flags, b) {
            return None;
        }
    }
    let ctx = match go("state set", use_json, t0)? {
        Ok(c) => c,
        Err(code) => return Some(code),
    };
    let out = run_set_body(&ctx.root, &flags);
    finish(&ctx, out)
}

/// The mutation body, root-parameterized so it can be exercised directly in
/// tests without a process CWD (`run_set` above is the only caller in
/// production; `prelude`'s CWD-resolved root is threaded through as `root`).
pub(crate) fn run_set_body(root: &Path, flags: &Flags) -> R2<Out> {
    (|| -> R2<Out> {
        let phase_flag = flag_string(flags, "phase");
        if let Some(p) = &phase_flag
            && !is_known_phase(p) {
                return Ok(Out::Thrown(format!(
                    "set: invalid phase \"{p}\" \u{2014} not in the known-phase enum (isKnownPhase, not the bare PHASES array \u{2014} the terminal alias \"compounding-complete\" must pass). FIX: use one of {KNOWN_PHASES_JOINED}."
                )));
            }
        if ["phase", "mode", "feature", "next-action", "summary"]
            .iter()
            .all(|n| flags.get(n).is_none())
        {
            return Ok(Out::Thrown(
                "set: at least one of --phase, --mode, --feature, --next-action, --summary is required."
                    .to_string(),
            ));
        }
        let (lane_feature, no_lane) = match mutation_lane_selector(flags, "set") {
            Ok(v) => v,
            Err(Err2::Msg(m)) => return Ok(Out::Thrown(m)),
            Err(Err2::Ex) => return Err(Err2::Ex),
        };
        if lane_feature.is_some() && flags.get("feature").is_some() {
            return Ok(Out::Thrown(
                "set: --feature cannot be combined with --lane \u{2014} a lane's feature is its identity (the lane record's filename), not a mutable field. FIX: omit --feature, or start a new lane instead.".to_string(),
            ));
        }
        let waive = matches!(flags.get("waive-compounding"), Some(FlagV::Present));
        let waive_scribing_debt =
            matches!(flags.get("waive-scribing-debt"), Some(FlagV::Present));

        // withMutationLock's own pre-lock reads: the fail-open scope peek, then
        // the workflow listing that picks the lock names.
        let scope = resolve_mutation_lock_scope(root, lane_feature.as_deref(), no_lane)?;
        let workflows = list_workflows(root)?;

        let locks = acquire_mutation_locks(root, &scope, &workflows)?;
        let mut target =
            resolve_mutation_target(root, lane_feature.as_deref(), "set", no_lane)?;
        // i54-closeout-7 (D7): a session-AUTO-resolved lane refuses --feature too
        // (the flag-level guard above only ever sees an EXPLICIT --lane).
        if flags.get("feature").is_some()
            && let Some(lane) = target.lane() {
                return Ok(Out::Thrown(format!(
                    "set: --feature cannot target lane \"{lane}\" (auto-resolved from this session's lane binding) \u{2014} a lane's feature is its identity (the lane record's filename), not a mutable field. FIX: omit --feature, or pass --no-lane to address the default record."
                )));
            }
        let mut waived_scribing: Option<Vec<Value>> = None;
        let mut waived_compounding_feature: Option<String> = None;
        let mut waived_swap: Option<(String, Vec<Value>)> = None;
        if let Some(p) = &phase_flag {
            let record = target.record();
            let t = check_phase_transition(record.get("phase"), p, record, waive)?;
            if !t.ok {
                return Ok(Out::Thrown(t.reason));
            }
            let record_feature = match record.get("feature") {
                Some(v) if truthy(v) => Some(js_disp(v)),
                _ => None,
            };
            if t.waived_compounding {
                waived_compounding_feature = record_feature.clone();
            }
            if p == "compounding-complete" {
                // chain-integrity D2 / D1-REVISED — the scribing-debt wall,
                // native now: same counter, same two escapes bee close's own
                // D1 door accepts (scribing_debt_close_door, above).
                if let Some(feature) = &record_feature {
                    match scribing_debt_close_door(root, feature, waive_scribing_debt)? {
                        Ok(ScribingDoor::Clear) => {}
                        Ok(ScribingDoor::Waived { ids }) => {
                            waived_scribing = Some(ids);
                        }
                        Err(msg) => return Ok(Out::Thrown(msg)),
                    }
                }
            }
        }
        // scribing-integrity D1 — the second scribing-debt wall: a real
        // --feature swap on the default record while the CURRENT feature
        // carries unpaid debt has the same effect as closing it silently
        // (the abandoned feature's cells never get their sync, and no
        // session is left to hit the compounding-complete wall for it).
        // Lanes never reach here: --feature is already refused alongside
        // --lane (and against a session-auto-resolved lane) above.
        if target.lane().is_none()
            && let Some(f) = flag_string(flags, "feature") {
                let current = target.record().get("feature");
                if current.map(truthy).unwrap_or(false)
                    && !opt_strict_eq(current, Some(&Value::String(f.clone())))
                {
                    let outgoing = js_disp(current.unwrap());
                    match scribing_debt_swap_door(root, &outgoing, waive_scribing_debt)? {
                        Ok(ScribingDoor::Clear) => {}
                        Ok(ScribingDoor::Waived { ids }) => {
                            waived_swap = Some((outgoing, ids));
                        }
                        Err(msg) => return Ok(Out::Thrown(msg)),
                    }
                }
            }
        let selected = target.selected_record();
        let lane_note = target.lane_note();
        let phase_known =
            matches!(target.record().get("phase"), Some(Value::String(s)) if is_known_phase(s));
        if !phase_known {
            // `${state.phase ?? ''}` — nullish coalescing.
            let disp = match target.record().get("phase") {
                None | Some(Value::Null) => String::new(),
                Some(v) => js_disp(v),
            };
            return Ok(Out::Thrown(format!(
                "set: refused \u{2014} selected {selected} has missing or invalid pre-mutation phase \"{disp}\". Ownership cannot be derived from a corrupt routing record, so nothing was written. FIX: restore a valid phase before retrying."
            )));
        }
        let phase_str = js_disp(target.record().get("phase").unwrap());
        let owner = match flags.get("owner") {
            Some(FlagV::S(s)) if !s.is_empty() => s.clone(),
            _ => {
                return Ok(Out::Thrown(format!(
                    "set: missing --owner \u{2014} selected {selected}'s pre-mutation phase is \"{phase_str}\". FIX: retry with --owner {phase_str}."
                )));
            }
        };
        if owner != phase_str {
            return Ok(Out::Thrown(format!(
                "set: owner mismatch \u{2014} selected {selected}'s pre-mutation phase is \"{phase_str}\", not \"{owner}\". FIX: retry with --owner {phase_str}."
            )));
        }
        // ssh-1: capture a REAL --feature swap on the default record BEFORE
        // the mutation below overwrites the pre-mutation feature. Same
        // "current truthy AND different" definition the scribing-debt swap
        // door above already uses on this file's own precedent — a lane
        // target never reaches here (refused earlier), and a same-value
        // --feature is not a swap.
        let feature_swap: Option<String> = if target.lane().is_none() {
            flag_string(flags, "feature").filter(|f| match target.record().get("feature") {
                Some(v) if truthy(v) => js_disp(v) != *f,
                _ => false,
            })
        } else {
            None
        };
        let mut changed: Vec<String> = Vec::new();
        {
            let state = target.record_mut();
            if let Some(p) = &phase_flag {
                state.insert("phase".into(), json!(p));
                changed.push(format!("phase={p}"));
            }
            if let Some(m) = flag_string(flags, "mode") {
                state.insert("mode".into(), json!(m));
                changed.push(format!("mode={m}"));
            }
            if let Some(f) = flag_string(flags, "feature") {
                state.insert("feature".into(), json!(f));
                changed.push(format!("feature={f}"));
            }
            if let Some(n) = flag_string(flags, "next-action") {
                state.insert("next_action".into(), json!(n));
                changed.push("next_action".to_string());
            }
            if let Some(s) = flag_string(flags, "summary") {
                state.insert("summary".into(), json!(s));
                changed.push("summary".to_string());
            }
        }
        let record = target.record().clone();
        write_through_projection(root, &target, &record, &[])?;
        drop(locks);
        // ssh-1: ledger.rs's write_through_projection deliberately drops a
        // --feature swap to the direct C1 write (see the comment at its
        // `routable` computation) — the incoming feature's workflow record
        // is never touched by that write, and the OUTGOING feature's live
        // record is left live, orphaned. Reap it here, OUTSIDE the mutation
        // locks just dropped, reusing the exact policy `start-feature` runs
        // (feature.rs's ensure_workflow_record_for_feature then
        // close_workflows_for_feature) — never a second implementation. A
        // same-feature set takes `feature_swap == None` and this block never
        // runs, so that path stays byte-identical.
        if let Some(new_feature) = &feature_swap {
            let phase_for_new = record.get("phase").filter(|v| truthy(v)).map(js_disp);
            let mode_for_new = record.get("mode").filter(|v| !v.is_null()).map(js_disp);
            ensure_workflow_record_for_feature(
                root,
                new_feature,
                phase_for_new.as_deref().unwrap_or("idle"),
                mode_for_new.as_deref(),
                record.get("summary"),
                record.get("next_action"),
                None,
            )?;
            close_workflows_for_feature(root, Some(new_feature))?;
        }
        // D4 — the waiver is loud and attributable: logged AFTER the write
        // succeeds so a refused mutation never leaves a decision claiming one
        // happened (decisions.jsonl sits outside the state/lane lock).
        let mut waiver_note = String::new();
        if let Some(ids) = &waived_scribing {
            // record_feature was required truthy to reach ScribingDoor at
            // all, so the record's (possibly just-mutated) feature is safe
            // here too — read it back off the record we are about to emit.
            if let Some(feature) = record.get("feature").filter(|v| truthy(v)).map(js_disp) {
                log_scribing_debt_waiver(root, &feature, ids)?;
                waiver_note.push_str(&format!(
                    " \u{2014} SCRIBING DEBT WAIVED for {} cell(s): {} (decision logged)",
                    ids.len(),
                    js_join(ids, ", "),
                ));
            }
        }
        if let Some(feature) = &waived_compounding_feature {
            log_compounding_waiver(root, feature)?;
            waiver_note.push_str(&format!(
                " \u{2014} COMPOUNDING-RUN FRESHNESS WAIVED for feature \"{feature}\" (decision logged)"
            ));
        }
        if let Some((outgoing_feature, ids)) = &waived_swap {
            log_scribing_debt_swap_waiver(root, outgoing_feature, ids)?;
            waiver_note.push_str(&format!(
                " \u{2014} SCRIBING DEBT WAIVED for {} cell(s): {} (decision logged)",
                ids.len(),
                js_join(ids, ", "),
            ));
        }
        Ok(Out::Emit(
            Value::Object(record),
            format!("Updated state: {}.{lane_note}{waiver_note}", changed.join(" ")),
            0,
        ))
    })()
}

// ─── state gate ────────────────────────────────────────────────────────────

pub(crate) fn run_gate(flags: Flags, use_json: bool, t0: Instant) -> Option<ExitCode> {
    if flags.get("preview").is_some() {
        return run_gate_preview(flags, use_json, t0);
    }
    if !keys_known(
        &flags,
        &["name", "merge", "approved", "lane", "no-lane", "owner", "actor", "bypass-level", "reason", "preview"],
    ) {
        return None;
    }
    for b in ["merge", "no-lane", "preview"] {
        if !bool_flag_ok(&flags, b) {
            return None;
        }
    }
    let ctx = match go("state gate", use_json, t0)? {
        Ok(c) => c,
        Err(code) => return Some(code),
    };
    let out = run_gate_body(&ctx.root, &flags);
    finish(&ctx, out)
}

fn scope_stop_refusal(root: &Path, record: &Map<String, Value>, lane: Option<&str>, name: &str) -> Option<String> {
    let pending = scope_pending(root, record).and_then(|pending| {
        Ok(pending && (name != "review" || execution_by_auto(root, record)?))
    });
    match pending {
        Ok(false) => None,
        Ok(true) => Some(format!("gate: {}", scope_pending_text(record, lane))),
        Err(why) => Some(format!(
            "gate: {GATE_SCOPE_PENDING} \u{2014} bee cannot say who answered the scope: {why}. Nothing was written."
        )),
    }
}

/// requireFreshAdvisorForHighRisk (advisorRefStale, lib/state.mjs, Gate 3
/// advisor precondition — AO3/AO13): high-risk execution never opens without
/// a non-stale advisor_ref. `record` is the SELECTED record (M1 — a lane
/// approval checks the lane's own advisor_ref against the lane's own
/// plan.md, never the default record's); `lane` is `Some(feature)` only when
/// the target IS a lane, so the FIX line's `--lane` tail matches the target
/// exactly. `None` means the record's mode is not high-risk, or the ref is
/// fresh — either way the approval proceeds. `advisor_ref_stale` never
/// throws (a missing plan.md or decisions store reads as an anchor mismatch,
/// never a crash), so this is fail-closed by construction: any read trouble
/// computing staleness reads as stale, never as fresh.
fn high_risk_advisor_refusal(
    root: &Path,
    record: &Map<String, Value>,
    lane: Option<&str>,
) -> Option<String> {
    if !matches!(record.get("mode"), Some(Value::String(s)) if s == "high-risk") {
        return None;
    }
    let staleness = advisor_ref_stale(root, record.get("advisor_ref"), record);
    if !staleness.stale {
        return None;
    }
    let lane_tail = match lane {
        Some(l) => format!(" --lane {l}"),
        None => String::new(),
    };
    Some(format!(
        "gate: execution approval refused for high-risk work \u{2014} the advisor consult is missing or stale (AO3/AO13). \
         Reason(s): {}. \
         FIX: if the hats already answered for this scope, finish the plan and record their synthesis, with no new run: \
         bee state advisor-ref record --advisor \"<identity>\" --digest-file <path>{lane_tail}. \
         If no seat answered, run the five hats one time (bee-hive, \"Hat wave\"), then record. bee cannot see which of the two is true. No gate was changed. A non-stale advisor_ref must exist first.",
        staleness.reasons.join("; "),
    ))
}

// ─── D5's plan-time conflict precondition (knowledge-one-home, koh-9) ───────
//
// The twin of `high_risk_advisor_refusal` above, in the same place and with
// the same fail-closed shape: a merged (or `--name execution`) APPROVAL never
// opens while the plan-time conflict check is missing, stale, or unfinished.
// D5 verbatim: "gate --merge refuses while any candidate lacks a verdict —
// same precondition shape as the high-risk advisor_ref guard".
//
// WHERE THE FIELD IS READ FROM. `conflict_review` lives on the LIVE WORKFLOW
// RECORD beside `plan_rev` (koh-8), and the lane projection never copies it
// down, so this check reads the workflow record directly — never the lane
// record the gate itself mutates. That also puts the review and the
// `plan_rev` it is compared against in ONE read, so the two can never be
// taken from two different revisions of the same lane.
//
// WHY IT IS LANE-ONLY. `conflict_review` is as lane-scoped as `plan_rev`:
// `state plan-conflicts derive` refuses the default (non-lane) record
// outright, so a default-record gate has no review it could ever have
// recorded. The default record's behaviour is therefore unchanged, exactly
// like the advisor precondition's `--no-lane` arm.

/// The lane's live `conflict_review` beside the lane's CURRENT `plan_rev`.
/// `None` means the precondition does not apply at all: the target is not a
/// lane, or the lane names no live workflow record — with no workflow record
/// there is no `plan_rev` to compare against and no record `state
/// plan-conflicts derive` could have written to, the same C1 shape
/// `write_through_projection` and the durable gate stamp already take. The
/// inner `Option<Value>` keeps ABSENT distinct from any recorded value: a
/// missing (or null) field is "never derived", never an empty review.
fn lane_conflict_review(
    root: &Path,
    lane: Option<&str>,
) -> Result<Option<(Option<Value>, Value)>, Err2> {
    let Some(lane) = lane else { return Ok(None) };
    let workflows = list_workflows(root)?;
    let Some(wf) = find_live_workflow(&workflows, lane) else { return Ok(None) };
    // `unwrap_or(json!(0))` is the SAME default `state plan-conflicts derive`
    // stamps into the review, so an un-bumped lane compares equal instead of
    // reading as stale.
    let plan_rev = wf.get("plan_rev").cloned().unwrap_or(json!(0));
    let review = wf.get("conflict_review").cloned().filter(|v| !v.is_null());
    Ok(Some((review, plan_rev)))
}

pub(super) fn conflict_review_outdated(root: &Path, lane: &str) -> Result<bool, Err2> {
    Ok(lane_conflict_review(root, Some(lane))?.is_some_and(|(review, plan_rev)| {
        review.is_none_or(|review| js_disp_opt(review.get("plan_rev")) != js_disp(&plan_rev))
    }))
}

fn verdict_commands(review: &Value, missing: &[String], lane: &str) -> String {
    let candidates = review.get("candidates").and_then(Value::as_array);
    missing
        .iter()
        .map(|id| {
            let title = candidates
                .and_then(|items| items.iter().find(|c| c.get("id").and_then(Value::as_str) == Some(id)))
                .and_then(|c| c.get("title"))
                .and_then(Value::as_str)
                .unwrap_or("");
            format!(
                "\n  {id} \u{2014} {title}\n    bee state plan-conflicts verdict --id {id} --verdict <compatible|conflicts|retires-prior> --lane {lane}"
            )
        })
        .collect()
}

/// Every candidate id whose verdict is still unrecorded, in derived order. A
/// non-object candidate, or one with no `id`, still counts as unverdicted —
/// a shape this code did not write is never read as "resolved".
fn unverdicted_candidate_ids(review: &Value) -> Vec<String> {
    let Some(Value::Array(items)) = review.get("candidates") else {
        // A review with no candidates ARRAY at all is not a derived review.
        return vec!["<no candidates list on the recorded review>".to_string()];
    };
    let mut out: Vec<String> = Vec::new();
    for c in items {
        match c.get("verdict") {
            Some(Value::String(v)) if CONFLICT_VERDICTS.contains(&v.as_str()) => continue,
            _ => {}
        }
        let id = js_disp_opt(c.get("id"));
        out.push(if id.is_empty() { "<candidate with no id>".to_string() } else { id });
    }
    out
}

/// D5's `conflicts` verdicts, in derived order — the candidates the approval
/// output names so the user approves with eyes open. A recorded `conflicts`
/// verdict NEVER refuses (D5 verbatim: it is a contradiction taken on
/// deliberately); it is surfaced, not blocked.
fn acknowledged_conflict_ids(review: &Value) -> Vec<String> {
    let Some(Value::Array(items)) = review.get("candidates") else { return Vec::new() };
    items
        .iter()
        .filter(|c| matches!(c.get("verdict"), Some(Value::String(v)) if v == "conflicts"))
        .map(|c| js_disp_opt(c.get("id")))
        .filter(|id| !id.is_empty())
        .collect()
}

/// The refusal text for a lane whose plan-time conflict check does not stand
/// behind this approval, or `None` when the approval may proceed. Three
/// causes, all of them fail-closed: no review recorded at all, a review
/// derived against a different `plan_rev`, or any candidate still without a
/// verdict. Errors are NOT swallowed into an allow — a workflow store that
/// cannot be read propagates as `Err2`, never as a silent pass.
fn conflict_review_refusal(root: &Path, lane: Option<&str>) -> Result<Option<String>, Err2> {
    let Some((review, plan_rev)) = lane_conflict_review(root, lane)? else { return Ok(None) };
    let lane = lane.unwrap_or_default();
    let fix = format!(
        "FIX: derive the candidates (bee state plan-conflicts derive --lane {lane}), \
         then record one verdict for each (bee state plan-conflicts verdict --id <candidate> \
         --verdict compatible|conflicts|retires-prior --lane {lane})."
    );
    let Some(review) = review else {
        return Ok(Some(format!(
            "gate: approval refused for lane \"{lane}\" \u{2014} the plan-time conflict check has never run against this plan (D5): the record carries no conflict_review at all. {fix}"
        )));
    };
    let derived_rev = review.get("plan_rev").cloned().unwrap_or(Value::Null);
    if js_disp(&derived_rev) != js_disp(&plan_rev) {
        return Ok(Some(format!(
            "gate: approval refused for lane \"{lane}\" \u{2014} the conflict review was derived against plan_rev {} but the lane is now at plan_rev {} (D5). A plan-rev bump invalidates the review by itself — there is no separate reset to run, only a fresh derive. {fix}",
            js_disp(&derived_rev),
            js_disp(&plan_rev),
        )));
    }
    let missing = unverdicted_candidate_ids(&review);
    if !missing.is_empty() {
        return Ok(Some(format!(
            "gate: approval refused for lane \"{lane}\" \u{2014} {} conflict candidate(s) still carry no verdict (D5): {}. {fix}{}",
            missing.len(),
            missing.join(", "),
            verdict_commands(&review, &missing, lane),
        )));
    }
    Ok(None)
}

/// The `conflicts` verdicts standing behind an approval that just passed
/// `conflict_review_refusal`. Empty for a non-lane target, a lane with no
/// live workflow record, and every lane whose candidates are all
/// `compatible` / `retires-prior`.
fn acknowledged_conflicts(root: &Path, lane: Option<&str>) -> Result<Vec<String>, Err2> {
    let Some((Some(review), _)) = lane_conflict_review(root, lane)? else { return Ok(Vec::new()) };
    Ok(acknowledged_conflict_ids(&review))
}

// ─── D1/D2's load-bearing claims precondition (existence-is-not-evidence) ───
//
// The third precondition beside the two above, and the ONLY one that does not
// ride `exec_component`. It has its own guard — `approved && (merge || name ==
// "shape")` — because plan.md FREEZES at shape approval
// (`skills/bee-planning/references/plan-artifact.md`: "the only permitted
// post-approval write is the approval stamp"). A refusal fired on a plain
// `--name execution` would name a remedy the author is forbidden to take, so
// the door stands where the plan is still editable: at shape, and at the
// merged approval that contains it. The rules themselves live in
// `plan_claims.rs`; this is only the target-selection wrapper.

/// The claims-table refusal for the record this approval targets, or `None` to
/// proceed. Feature selection copies the advisor precondition's M1 rule: a
/// LANE approval reads that lane's own plan.md, a default-record approval
/// reads the record's own `feature`, and a record naming no feature has no
/// plan to check.
fn plan_claims_refusal(
    root: &Path,
    record: &Map<String, Value>,
    lane: Option<&str>,
) -> Option<String> {
    let feature = match lane {
        Some(l) => l.to_string(),
        None => record.get("feature").filter(|v| truthy(v)).map(js_disp)?,
    };
    claims_refusal(root, &feature)
}

fn owner_first_gate_refusal(root: &Path, record: &Map<String, Value>, lane: Option<&str>) -> Option<String> {
    let feature = match lane {
        Some(l) => l.to_string(),
        None => record.get("feature").filter(|v| truthy(v)).map(js_disp)?,
    };
    let mut cells: Vec<Value> = match record.get("gate_preview").and_then(|p| p.get("cells")) {
        Some(Value::Array(packet)) => packet.clone(),
        _ => Vec::new(),
    };
    cells.extend(crate::verbs::cells::list_cells(root, Some(&feature), None).unwrap_or_default());
    let files: Vec<String> = cells
        .iter()
        .filter_map(|c| c.get("files").and_then(Value::as_array))
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();
    let hit = crate::verbs::cells::owner_first_hit(root, &files)?;
    Some(format!(
        "gate: GATE_OWNER_FIRST \u{2014} feature \"{feature}\" touches \"{}\", which matches the owner-first rigor-floor row \"{}\" (source: {}). An owner-first gate is never auto-approved, at any gate_bypass level (path-rigor-floor D3). STOP: do not retry; do not pass --actor user. Run `bee state waiting-on set --kind gate --subject \"{feature} owner-first gate\"`, show the gate to the human, and end the turn. No gate was changed.",
        hit.path, hit.glob, hit.source
    ))
}

/// The mutation body, root-parameterized so it can be exercised directly in
/// tests without a process CWD (`run_gate` above is the only caller in
/// production; `prelude`'s CWD-resolved root is threaded through as `root`).
pub(crate) fn run_gate_body(root: &Path, flags: &Flags) -> R2<Out> {
    if flags.get("owner").is_some() {
        return Ok(Out::Thrown(
            "gate: --owner is not accepted \u{2014} routing ownership protects generic `state set` fields only. FIX: omit --owner and use the dedicated gate command.".to_string(),
        ));
    }
    let merge = matches!(flags.get("merge"), Some(FlagV::Present));
    if merge && flags.get("name").is_some() {
        return Ok(Out::Thrown(
            "gate: --merge cannot be combined with --name \u{2014} --merge always addresses BOTH shape and execution in one call. FIX: pass --merge alone, or drop --merge and use --name to approve a single gate.".to_string(),
        ));
    }
    let spec: Vec<(&str, Option<&[&str]>)> = if merge {
        vec![("approved", Some(&["true", "false"][..]))]
    } else {
        vec![
            ("name", Some(&GATE_NAMES[..])),
            ("approved", Some(&["true", "false"][..])),
        ]
    };
    let values = match require_flags(flags, &spec, EXAMPLE_GATE) {
        Ok(v) => v,
        Err(Err2::Msg(m)) => return Ok(Out::Thrown(m)),
        Err(Err2::Ex) => return Err(Err2::Ex),
    };
    let (name, approved_raw) = if merge {
        (String::new(), values[0].clone())
    } else {
        (values[0].clone(), values[1].clone())
    };
    let approved = approved_raw == "true";
    // D2/D3: the caller-provided trace — who moved the gate, under what
    // bypass level, and why. Validated and refused BEFORE any lock or
    // mutation, so an invalid or under-specified call writes nothing.
    let actor = flag_value(flags, "actor").unwrap_or_else(|| "user".to_string());
    if !GATE_ACTOR_VALUES.contains(&actor.as_str()) {
        return Ok(Out::Thrown(format!(
            "gate: --actor \"{actor}\" is not recognized \u{2014} must be one of {}.",
            GATE_ACTOR_VALUES.join("/")
        )));
    }
    // uat-gate-before-merge D1: the uat gate is never bypass-approved — an
    // auto-actor call naming it is refused outright, before any lock or
    // write, regardless of --bypass-level/--reason.
    if actor == "auto" && name == "uat" {
        return Ok(Out::Thrown(
            "gate: --name uat cannot be approved by --actor auto \u{2014} the uat gate is never bypass-approved (uat-gate-before-merge D1). FIX: get the user's approval and record it with --actor user (the default).".to_string(),
        ));
    }
    let bypass_level = flag_value(flags, "bypass-level").filter(|s| !s.is_empty());
    if let Some(bl) = &bypass_level
        && !GATE_BYPASS_LEVELS.contains(&bl.as_str()) {
            return Ok(Out::Thrown(format!(
                "gate: --bypass-level \"{bl}\" is not recognized \u{2014} must be one of {}.",
                GATE_BYPASS_LEVELS.join("/")
            )));
        }
    let reason = flag_value(flags, "reason").filter(|s| !s.is_empty());
    if actor == "auto" && reason.is_none() {
        // An auto call that cannot say why it did not stop is refused outright,
        // so an auto-approved run is never LESS traceable than a stopped one.
        return Ok(Out::Thrown(
            "gate: --actor auto requires --reason \u{2014} an auto-approval must record the reason it did not stop (D2). FIX: pass --reason \"<text>\".".to_string(),
        ));
    }
    if actor == "auto" && approved && name == "context" {
        return Ok(Out::Thrown(format!(
            "gate: {GATE_SCOPE_PENDING} \u{2014} --actor auto never sets \"context\" to true: only the owner answers the scope, and tiny and small work needs no context gate. FIX: send the scope summary (what is done, what is not done), then `bee gate --name context --approved true --reason \"<the answer of the owner>\"`."
        )));
    }
    let (lane_feature, no_lane) = match mutation_lane_selector(flags, "gate") {
        Ok(v) => v,
        Err(Err2::Msg(m)) => return Ok(Out::Thrown(m)),
        Err(Err2::Ex) => return Err(Err2::Ex),
    };
    let exec_component = merge || name == "execution";
    let owner_first_door = actor == "auto" && approved && (exec_component || name == "shape");

    let scope = resolve_mutation_lock_scope(root, lane_feature.as_deref(), no_lane)?;
    let workflows = list_workflows(root)?;
    let scope_door = actor == "auto" && approved && (exec_component || name == "shape" || name == "review");
    let scope_peek_refusal = || -> R2<Option<String>> {
        if !scope_door {
            return Ok(None);
        }
        let Some(peek) = peek_target_record(root, &scope, lane_feature.as_deref())? else { return Ok(None) };
        let lane = scope.feature.as_deref().filter(|_| scope.lane);
        Ok(scope_stop_refusal(root, &peek, lane, &name))
    };
    let mut plan = None;
    if merge && approved {
        if let Some(msg) = scope_peek_refusal()? {
            return Ok(Out::Thrown(msg));
        }
        plan = match prepare_plan(root, flags, &scope, lane_feature.as_deref())? {
            Ok(plan) => plan,
            Err(msg) => return Ok(Out::Thrown(msg)),
        };
    }
    if owner_first_door {
        let peek = peek_target_record(root, &scope, lane_feature.as_deref())?.unwrap_or_default();
        let lane = scope.feature.as_deref().filter(|_| scope.lane);
        if let Some(msg) = owner_first_gate_refusal(root, &peek, lane) {
            return Ok(Out::Thrown(msg));
        }
    }
    if let Some(msg) = scope_peek_refusal()? {
        return Ok(Out::Thrown(msg));
    }
    // Gate 3 advisor precondition (AO3/AO13) — decided off a silent peek,
    // before any lock.
    if exec_component && approved {
        if let Some(peek) = peek_target_record(root, &scope, lane_feature.as_deref())? {
            let lane = match &scope.feature {
                Some(f) if scope.lane => Some(f.as_str()),
                _ => None,
            };
            if let Some(msg) = high_risk_advisor_refusal(root, &peek, lane) {
                return Ok(Out::Thrown(msg));
            }
        }
        // D5's plan-time conflict precondition, decided off the same silent
        // pre-lock read.
        // It reads the workflow record itself, so it needs no peeked lane
        // record — a lane with no lane file at all still gets checked.
        let lane = match &scope.feature {
            Some(f) if scope.lane => Some(f.as_str()),
            _ => None,
        };
        if let Some(msg) = conflict_review_refusal(root, lane)? {
            return Ok(Out::Thrown(msg));
        }
    }
    // D1/D2's claims precondition, on its own guard and LAST of the three, off
    // the same pre-lock peek. Last on purpose: the two preconditions above
    // keep their exact refusal messages for the calls that already hit them,
    // and this door only speaks for a plan that got past them. One call site
    // is enough here — unlike a record field, plan.md is not mutated under the
    // lock this verb takes, so there is no peek/lock race to re-check.
    if approved && (merge || name == "shape")
        && let Some(peek) = peek_target_record(root, &scope, lane_feature.as_deref())? {
            let lane = match &scope.feature {
                Some(f) if scope.lane => Some(f.as_str()),
                _ => None,
            };
            if let Some(msg) = plan_claims_refusal(root, &peek, lane) {
                return Ok(Out::Thrown(msg));
            }
            if let Some(msg) = read_set_refusal(root, &peek, lane) {
                return Ok(Out::Thrown(msg));
            }
            if let Some(msg) = gate_preview_refusal(root, &peek, lane) {
                return Ok(Out::Thrown(msg));
            }
        }
    let locks = acquire_mutation_locks(root, &scope, &workflows)?;
    let mut target = resolve_mutation_target(root, lane_feature.as_deref(), "gate", no_lane)?;
    if owner_first_door
        && let Some(msg) = owner_first_gate_refusal(root, target.record(), target.lane()) {
            return Ok(Out::Thrown(msg));
        }
    if scope_door
        && let Some(msg) = scope_stop_refusal(root, target.record(), target.lane(), &name) {
            return Ok(Out::Thrown(msg));
        }
    if approved && (merge || name == "shape")
        && let Some(msg) = gate_preview_refusal(root, target.record(), target.lane()) {
            return Ok(Out::Thrown(msg));
        }
    // D5 (koh-9): the `conflicts` verdicts standing behind this approval,
    // read INSIDE the lock right after the precondition that validated
    // them — surfaced on the output, never a refusal.
    let mut conflicts_acknowledged: Vec<String> = Vec::new();
    if exec_component && approved {
        // race: the peek missed the high-risk mode, or the ref went stale
        // between the peek and the lock — recompute against the locked read.
        if let Some(msg) = high_risk_advisor_refusal(root, target.record(), target.lane()) {
            return Ok(Out::Thrown(msg));
        }
        // Same race, D5's side: a `plan-rev bump` or a fresh `derive` may
        // have landed between the peek and the lock.
        if let Some(msg) = conflict_review_refusal(root, target.lane())? {
            return Ok(Out::Thrown(msg));
        }
        conflicts_acknowledged = acknowledged_conflicts(root, target.lane())?;
    }
    let lane_note = target.lane_note();
    // multisession-native-9 D7 / validation-diet D15 — the plan-rev stamp is
    // LANE-ONLY and reads the live workflow's CURRENT plan_rev.
    let mut stamps: Vec<(String, Value)> = Vec::new();
    if exec_component
        && let Some(lane) = target.lane() {
            let live = list_workflows(root)?;
            if let Some(wf) = find_live_workflow(&live, lane) {
                let rev = if approved {
                    wf.get("plan_rev").cloned().unwrap_or(Value::Null)
                } else {
                    Value::Null
                };
                if merge {
                    stamps.push(("shape".to_string(), rev.clone()));
                }
                stamps.push(("execution".to_string(), rev));
            }
        }
    let user_answers_scope = merge && approved && actor == "user";
    let already_approved = ["shape", "execution"].iter().all(|gate| {
        target.record().get("approved_gates").and_then(|g| g.get(gate)) == Some(&Value::Bool(true))
    });
    {
        let state = target.record_mut();
        // Revocation tracking (AO13) — execution component only.
        if exec_component && !approved {
            let mut revoked = match state.get("gate_revoked_at") {
                Some(Value::Object(m)) => m.clone(),
                None | Some(Value::Null) | Some(Value::Bool(_)) | Some(Value::Number(_)) => {
                    Map::new()
                }
                Some(_) => return Err(Err2::Ex), // string/array spread exotica
            };
            revoked.insert("execution".into(), json!(now_iso()));
            state.insert("gate_revoked_at".into(), Value::Object(revoked));
        }
        let mut gates = match state.get("approved_gates") {
            Some(Value::Object(m)) => m.clone(),
            _ => Map::new(), // both strict readers always merge an object
        };
        if merge {
            gates.insert("shape".into(), json!(approved));
            gates.insert("execution".into(), json!(approved));
            if user_answers_scope {
                gates.insert("context".into(), json!(true));
            }
        } else {
            gates.insert(name.clone(), json!(approved));
        }
        state.insert("approved_gates".into(), Value::Object(gates));
        if approved && (merge || name == "shape")
            && let Some(prev) = state.get("gate_preview").cloned() {
                state.insert("approved_cell_packet".into(), prev);
            }
    }
    let record = target.record().clone();
    write_through_projection(root, &target, &record, &stamps)?;
    // D2/D3: stamp the caller's trace — actor, timestamp, reason, bypass
    // level — onto exactly the gate entry/entries this call touched, on the
    // LIVE WORKFLOW RECORD only. `approved_gates` (legacy state/lane files)
    // never carried actor/reason, so there is nothing to mirror there. The
    // routed feature is computed the SAME way `write_through_projection`
    // computes it (a lane's own name, or the record's own `feature` field —
    // NOT `scope.feature`, which `resolve_mutation_lock_scope` deliberately
    // leaves `None` for a `--no-lane` default-record call): a gate mutation
    // never changes `feature`, so `target.record()`'s value here is the same
    // one that write above just routed by. No live workflow (C1: a repo
    // with zero workflow records) means nothing to stamp — the run behaves
    // exactly as before for that case.
    let routed_feature = match target.lane() {
        Some(l) => Some(l.to_string()),
        None => target.record().get("feature").filter(|v| truthy(v)).map(js_disp),
    };
    // R4 (uat-approval-reaches-the-door): a LANE target with no live
    // workflow is exactly the half-write this cell surfaces — the
    // `approved_gates.<name>` boolean above already landed on the lane
    // record (write_through_projection's own C1 fallback), but there is no
    // live workflow record to also carry the richer stamp onto. The
    // default-record (`--no-lane`) case is NOT this defect: its write lands
    // in `.bee/state.json`, which the merge/close doors already read as
    // their unchanged source-3 fallback, so nothing there is stranded.
    let mut durable_stamp_unreachable = false;
    if let Some(wf) = routed_feature.as_deref().and_then(|f| find_live_workflow(&workflows, f)) {
        let touched: Vec<&str> = if user_answers_scope {
            vec!["context", "shape", "execution"]
        } else if merge {
            vec!["shape", "execution"]
        } else {
            vec![name.as_str()]
        };
        let at = now_iso();
        let reason_value = reason.clone().map_or(Value::Null, Value::String);
        let bypass_value = bypass_level.clone().map_or(Value::Null, Value::String);
        update_workflow_assuming_lock_with(root, &wf_id(wf), |_current| {
            let mut gates = Map::new();
            for gate_name in &touched {
                let mut entry = Map::new();
                entry.insert("actor".into(), json!(actor));
                entry.insert("at".into(), json!(at));
                entry.insert("reason".into(), reason_value.clone());
                entry.insert("bypass_level".into(), bypass_value.clone());
                gates.insert((*gate_name).to_string(), Value::Object(entry));
            }
            let mut patch = Map::new();
            patch.insert("gates".into(), Value::Object(gates));
            Ok(patch)
        })?;
    } else if target.lane().is_some() {
        durable_stamp_unreachable = true;
    }
    {
        let touched_gates: Vec<&str> =
            if merge { vec!["shape", "execution"] } else { vec![name.as_str()] };
        for gate_name in touched_gates {
            let note = format!("gate {gate_name} set to {approved} by {actor}");
            crate::audit::append(
                root,
                "gate",
                routed_feature.as_deref().unwrap_or_default(),
                None,
                &note,
                "bee gate",
                bypass_level.as_deref(),
            )
            .map_err(|e| {
                Err2::Msg(format!(
                    "gate: the gate was set but its audit row could not be written ({e}). FIX: run `bee audit log --kind gate --feature <f> --note \"{note}\"`."
                ))
            })?;
        }
    }
    if actor == "auto" {
        let gate_names = if merge { "shape, execution".to_string() } else { name.clone() };
        let note = format!(
            "gate {gate_names} set to {approved} by auto: {}",
            reason.as_deref().unwrap_or_default()
        );
        crate::audit::append(
            root,
            "gate-bypass",
            routed_feature.as_deref().unwrap_or_default(),
            None,
            &note,
            "bee gate",
            bypass_level.as_deref(),
        )
        .map_err(|e| {
            Err2::Msg(format!(
                "gate: the gate was set but its audit row could not be written ({e}). FIX: run `bee audit log --kind gate-bypass --feature <f> --note \"{note}\"`."
            ))
        })?;
    }
    drop(locks);
    // merge-ready-fact D2: `bee gate --name uat` is the one verb that flips
    // the stored `merge_ready.uat` between "pending" and "approved". It
    // writes onto the SAME record the approval above just landed on —
    // `routed_feature`, `write_through_projection`'s own routing, never
    // `scope.feature` — so the fact and the gate can never disagree about
    // whose uat this was.
    //
    // Placed after `drop(locks)` deliberately: `set_uat` goes through the
    // ledger mutation seam and takes the very locks held just above, so
    // calling it any earlier would find them busy and fail-open into
    // silence. It is still strictly after the `approved_gates` write, which
    // is all the ordering the fact needs.
    //
    // FAIL-OPEN and result-neutral: it never CREATES the fact (a feature
    // that is not merge-ready has no `uat` to flip), never throws, and its
    // answer is dropped — this verb's text, JSON, and exit code are
    // byte-identical either way. D3: the uat gate itself never READS the
    // fact; this is a write-only projection.
    if !merge && name == "uat"
        && let Some(feature) = routed_feature.as_deref() {
            let _ = crate::verbs::workflow_store::merge_ready::set_uat(root, feature, approved);
        }
    let text = if merge {
        format!("Gates \"shape\" and \"execution\" set to {approved}.{lane_note}")
    } else {
        format!("Gate \"{name}\" set to {approved}.{lane_note}")
    };
    // R4: the success line above stays byte-identical — this is a SECOND
    // line, added beside it, never a replacement, and never a refusal (the
    // lane write is real; the command still exits 0). It names, in the
    // operator's own terms, exactly what the silent skip used to hide: the
    // approval landed on the lane record because the feature's workflow
    // record is closed or does not exist, so the durable (workflow-record)
    // copy could not be updated. The same fact rides the JSON result as a
    // typed field (`gate_durable_stamp_skipped`) for a non-interactive
    // caller, present only when true.
    let (text, record) = if durable_stamp_unreachable {
        let uat_tail = if name == "uat" {
            " The uat door reads the lane record as a second source, so the approval still reaches it."
        } else {
            ""
        };
        let text = format!(
            "{text}\nNote: the feature's workflow record is closed or does not exist, so the durable stamp could not be written there \u{2014} the approval is recorded on the lane record instead.{uat_tail}"
        );
        let mut record = record;
        record.insert("gate_durable_stamp_skipped".into(), Value::Bool(true));
        (text, record)
    } else {
        (text, record)
    };
    // D5 (koh-9): a recorded `conflicts` verdict never refuses — it is a
    // contradiction the plan takes on deliberately. The approval therefore
    // NAMES it, on a second line beside the byte-identical success line and
    // as a typed `conflicts_acknowledged` field on the JSON result (present
    // only when non-empty), so the user approves with eyes open instead of
    // discovering the contradiction later.
    let (text, record) = if conflicts_acknowledged.is_empty() {
        (text, record)
    } else {
        let text = format!(
            "{text}\nNote: approved over {} recorded \"conflicts\" verdict(s) \u{2014} {}. D5 lets a conflict through with eyes open: the contradiction is recorded, not resolved.",
            conflicts_acknowledged.len(),
            conflicts_acknowledged.join(", "),
        );
        let mut record = record;
        record.insert("conflicts_acknowledged".into(), json!(conflicts_acknowledged));
        (text, record)
    };
    let Some(plan) = plan else {
        return Ok(Out::Emit(Value::Object(record), text, 0));
    };
    finish_plan(root, plan, record, text, &lane_note, already_approved)
}

// ─── state plan-rev bump ───────────────────────────────────────────────────

pub(crate) fn run_plan_rev_bump(flags: Flags, use_json: bool, t0: Instant) -> Option<ExitCode> {
    if !keys_known(&flags, &["lane", "no-lane"]) {
        return None;
    }
    if !bool_flag_ok(&flags, "no-lane") {
        return None;
    }
    let ctx = match go("state plan-rev bump", use_json, t0)? {
        Ok(c) => c,
        Err(code) => return Some(code),
    };
    let out = (|| -> R2<Out> {
        let (lane_feature, no_lane) = match mutation_lane_selector(&flags, "plan-rev bump") {
            Ok(v) => v,
            Err(Err2::Msg(m)) => return Ok(Out::Thrown(m)),
            Err(Err2::Ex) => return Err(Err2::Ex),
        };
        // Read-only PEEK outside both locks (splr-1's canonical order:
        // workflow:<id> FIRST, then the projection lock — never the reverse).
        let scope = resolve_mutation_lock_scope(&ctx.root, lane_feature.as_deref(), no_lane)?;
        let workflows = list_workflows(&ctx.root)?;
        let peeked_id = scope
            .feature
            .as_deref()
            .and_then(|f| find_live_workflow(&workflows, f))
            .map(wf_id);
        let _workflow_guard = match &peeked_id {
            Some(id) => Some(acquire_workflow_lock(&ctx.root, id)?),
            None => None,
        };
        let _projection_guard = acquire_named_lock(
            &ctx.root,
            &projection_lock_name(scope.lane, scope.feature.as_deref()),
        )?;
        let target =
            resolve_mutation_target(&ctx.root, lane_feature.as_deref(), "plan-rev bump", no_lane)?;
        let Some(lane) = target.lane() else {
            return Ok(Out::Thrown(
                "plan-rev bump: refused \u{2014} resolution landed on the default (non-lane) record. plan_rev bumping is scoped to lanes only, by design (nothing else ever reads or bumps the default pipeline's plan_rev, so stamping it would be meaningless). FIX: target a lane explicitly with --lane <feature>, or attach the calling session to one first (\"state session attach --session-id <id> --lane <feature>\").".to_string(),
            ));
        };
        let live = list_workflows(&ctx.root)?;
        let Some(wf) = find_live_workflow(&live, lane) else {
            return Ok(Out::Thrown(format!(
                "plan-rev bump: no live workflow record found for lane \"{lane}\" \u{2014} nothing to bump. FIX: start the lane first (\"state start-feature --feature {lane} --as-lane\")."
            )));
        };
        let id = wf_id(wf);
        // The peek picked which workflow lock is held right now; a different
        // resolution means that lock protects the wrong record.
        if peeked_id.as_deref() != Some(id.as_str()) {
            return Ok(Out::Thrown(format!(
                "plan-rev bump: the target lane's workflow changed while this call was starting (expected \"{}\", resolved \"{id}\"), so the workflow lock this call holds does not protect it. Nothing was written. FIX: re-run the bump.",
                peeked_id.as_deref().unwrap_or("none")
            )));
        }
        let updated = update_workflow_assuming_lock_with(&ctx.root, &id, |current| {
            // `(current.plan_rev || 0) + 1` — a non-numeric plan_rev would take
            // JS's own coercion path (string concat), which this port delegates.
            let base = match current.get("plan_rev") {
                Some(Value::Number(n)) => n.as_f64().ok_or(Err2::Ex)?,
                None | Some(Value::Null) | Some(Value::Bool(false)) => 0.0,
                Some(Value::String(s)) if s.is_empty() => 0.0,
                Some(_) => return Err(Err2::Ex),
            };
            let mut patch = Map::new();
            patch.insert(
                "plan_rev".into(),
                Value::Number(serde_json::Number::from_f64(base + 1.0).ok_or(Err2::Ex)?),
            );
            Ok(patch)
        })?;
        let rebuilt = rebuild_lane_projection(&ctx.root, lane)?;
        let plan_rev = updated.get("plan_rev").cloned().unwrap_or(Value::Null);
        let mut result = Map::new();
        result.insert("feature".into(), json!(lane));
        result.insert("plan_rev".into(), plan_rev.clone());
        result.insert(
            "lane".into(),
            rebuilt.map(Value::Object).unwrap_or(Value::Null),
        );
        let text = format!(
            "Bumped plan_rev to {} for lane \"{lane}\" (workflow); lane projection rebuilt.",
            js_disp(&plan_rev)
        );
        Ok(Out::Emit(Value::Object(result), text, 0))
    })();
    finish(&ctx, out)
}

// ─── tests: the compounding-complete door (tpp-1) ──────────────────────────
//
// The Node delegate markers this cell replaces (`return Err(Err2::Ex)` at
// what used to be set_gate.rs:179/213) never had a native test — there was
// nothing native to test. These are red-first for the native door: written
// against `scribing_debt_close_door` and `run_set_body` before either
// existed, confirmed red (compile failure — the names did not exist — then a
// failing assertion once stubbed), now green against the real
// implementation above.
