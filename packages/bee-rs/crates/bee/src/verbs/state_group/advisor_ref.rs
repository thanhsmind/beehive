// `state advisor-ref record` / `state advisor-ref show` — the AO3/AO13
// advisor-consult anchors, staleness check, and the two verbs that record and
// read them.
//
// Provenance: lib/state.mjs `ADVISOR_PLAN_ABSENT_SENTINEL` / `advisorPlanPath`
// / `advisorRefAnchors` / `advisorRefStale` (ported verbatim — the staleness
// rule is AO13 and carries NO TTL, by design: a ref never ages out, it only
// goes stale when one of the four anchors moves), and bee.mjs
// `handleStateAdvisorRefRecord` / `handleStateAdvisorRefShow`.
//
// `record` follows the house mutation skeleton (workers.rs's
// run_scribing_run / run_compounding_run): keys_known -> go -> require_flags
// -> mutation_lane_selector -> resolve_mutation_lock_scope -> list_workflows
// -> acquire_mutation_locks -> resolve_mutation_target -> door check -> mutate
// -> write_through_projection -> finish. The anchors are stamped by the verb
// itself from the SELECTED record's feature (never caller-supplied).
//
// `show` is read-only, so it skips the lock/mutate/write-through steps, but
// it now shares the SAME target resolution (`mutation_lane_selector` +
// `resolve_mutation_target`) record uses — the deleted JS's `show` handler
// only ever honoured an explicit `--lane`, never a session-bound lane or
// `--no-lane`; this port widens it to the standard selector every other read
// in this file already gives a caller, per this cell's own spec.
//
// Wired into `try_native`'s routing table in set_gate.rs (agp-2), alongside
// the Gate 3 precondition itself (`high_risk_advisor_refusal`, set_gate.rs)
// — the registry no longer advertises either verb as `unavailable`.
#![allow(unused_imports)]

use super::*;
use crate::fsutil::{
    append_jsonl, ensure_dir, read_json, warn_corrupt_json, write_json_atomic, ReadJson,
};
use crate::jsjson;
use crate::lock::{self, AcquireOnce, LockGuard};
use crate::textutil::truncate_chars_head;
use crate::verbs::decisions::active_decisions;
use crate::verbs::reservations::{
    date_parse_val, finish, iso_from_ms, jget, js_disp, js_disp_opt,
    js_numberify, js_trim, keys_known, now_iso, now_ms, parse_flags, prelude, truthy,
    Ctx, Err2, Ex, Exotic, FlagV, Flags, Out, Pre, R2,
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
    write_mailbox_handoff, MailboxAdopt,
};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::ffi::OsString;
use std::path::{Path, PathBuf, MAIN_SEPARATOR};
use std::process::ExitCode;
use std::time::Instant;

const EXAMPLE_ADVISOR_REF_RECORD: &str =
    "bee state advisor-ref record --advisor gpt-5.6-sol --digest-file consult.txt --json";

// ─── anchors + staleness (lib/state.mjs, AO3/AO13, Slice 4) ────────────────
// Zero precedent: no gate anywhere checked a precondition before this. The
// advisor_ref field records that a real advisor consult happened for the
// SELECTED (default or lane) record; Gate 3 refuses high-risk execution
// approval when the ref is missing or stale. Staleness is NEVER a TTL — AO13
// bans invented time numbers. Both helpers are pure reads and never throw on
// a missing artifact: a missing plan.md hashes to the absent sentinel, so the
// only failure mode is "stale", never a crash on the gate's hot path.

pub(crate) const ADVISOR_PLAN_ABSENT_SENTINEL: &str = "absent";

/// `path.join(root, 'docs', 'history', String(feature ?? ''), 'plan.md')`.
pub(crate) fn advisor_plan_path(root: &Path, feature: &str) -> PathBuf {
    if !feature.is_empty()
        && let Some((_, worktree_root)) =
            crate::verbs::status_full::find_granted_worktree_for_feature(root, feature)
        {
            return PathBuf::from(&worktree_root)
                .join("docs")
                .join("history")
                .join(feature)
                .join("plan.md");
        }
    root.join("docs").join("history").join(feature).join("plan.md")
}

/// advisorRefAnchors — the verb stamps these itself at record time; the
/// caller never supplies them. `feature` is the SELECTED record's feature (a
/// lane's own feature, not the default record's — checker M1), so the
/// plan.md hashed is THAT feature's plan.
pub(crate) fn advisor_ref_anchors(root: &Path, feature: &Value) -> Map<String, Value> {
    // `newest_decision_id`: the id of the newest ACTIVE decision, null on ANY
    // error (activeDecisions' own try/catch swallowed everything).
    let newest_decision_id = match active_decisions(root, false) {
        Ok(active) => active
            .first()
            .and_then(|e| jget(e, "id"))
            .cloned()
            .unwrap_or(Value::Null),
        Err(_) => Value::Null,
    };
    // `plan_sha256`: sha256 of docs/history/<feature>/plan.md, or the literal
    // absent sentinel when the file is missing OR unreadable for any reason
    // (existsSync + readFileSync's own try/catch, collapsed into one read).
    let feature_str = match feature {
        Value::Null => String::new(),
        v => js_disp(v),
    };
    let plan_sha256 = match std::fs::read(advisor_plan_path(root, &feature_str)) {
        Ok(bytes) => {
            let mut hasher = Sha256::new();
            hasher.update(&bytes);
            format!("{:x}", hasher.finalize())
        }
        Err(_) => ADVISOR_PLAN_ABSENT_SENTINEL.to_string(),
    };
    let mut anchors = Map::new();
    // `feature ?? null` — Null in, Null out; anything else rides through
    // unchanged (never coerced to a string here — only the path build above
    // coerces).
    anchors.insert("feature".into(), feature.clone());
    anchors.insert("newest_decision_id".into(), newest_decision_id);
    anchors.insert("plan_sha256".into(), json!(plan_sha256));
    anchors
}

pub(crate) struct Staleness {
    pub(crate) stale: bool,
    pub(crate) reasons: Vec<String>,
}

/// advisorRefStale — AO13 verbatim: an advisor_ref is stale if ANY of — its
/// feature differs from state.feature; the newest active decision id changed
/// since the consult; sha256(plan.md) changed; or the ref predates the most
/// recent revocation of the execution gate. A malformed/missing ref
/// (non-object, array, or null) reads as missing — stale, never a throw.
/// There is NO TTL anywhere in this function — a ref does not age out.
pub(crate) fn advisor_ref_stale(
    root: &Path,
    raw_ref: Option<&Value>,
    state: &Map<String, Value>,
) -> Staleness {
    let ref_obj = match raw_ref {
        Some(Value::Object(m)) => m,
        _ => {
            return Staleness {
                stale: true,
                reasons: vec!["no advisor_ref recorded".to_string()],
            }
        }
    };
    let mut reasons = Vec::new();
    // `state && state.feature != null ? state.feature : null` — nullish, not
    // falsy: an empty-string feature stays "" here, never coerced to null.
    let feature = match state.get("feature") {
        Some(Value::Null) | None => Value::Null,
        Some(v) => v.clone(),
    };
    let anchors = advisor_ref_anchors(root, &feature);

    let ref_feature = ref_obj.get("feature");
    let anchors_feature = anchors.get("feature");
    if !opt_strict_eq(ref_feature, anchors_feature) {
        reasons.push(format!(
            "feature changed since the consult (ref \"{}\" ≠ current \"{}\")",
            js_disp_opt(ref_feature),
            js_disp_opt(anchors_feature)
        ));
    }

    let ref_ndi = ref_obj.get("newest_decision_id");
    let anchors_ndi = anchors.get("newest_decision_id");
    if !opt_strict_eq(ref_ndi, anchors_ndi) {
        reasons.push(format!(
            "a new decision was logged since the consult (ref \"{}\" ≠ current \"{}\")",
            js_disp_opt(ref_ndi),
            js_disp_opt(anchors_ndi)
        ));
    }

    let ref_plan = ref_obj.get("plan_sha256");
    let anchors_plan = anchors.get("plan_sha256");
    if !opt_strict_eq(ref_plan, anchors_plan) {
        reasons.push("plan.md changed since the consult (sha256 mismatch)".to_string());
    }

    // `state.gate_revoked_at ? state.gate_revoked_at.execution : undefined`,
    // then `if (revokedAt && (!ref.consulted_at || String(ref.consulted_at) <
    // String(revokedAt)))`.
    let revoked_at: Option<&Value> = match state.get("gate_revoked_at") {
        Some(v) if truthy(v) => jget(v, "execution"),
        _ => None,
    };
    if let Some(revoked_at_v) = revoked_at
        && truthy(revoked_at_v) {
            let consulted_at = ref_obj.get("consulted_at");
            let consulted_falsy = !consulted_at.map(truthy).unwrap_or(false);
            let predates = consulted_falsy || js_disp_opt(consulted_at) < js_disp(revoked_at_v);
            if predates {
                // `ref.consulted_at ?? 'never'` — nullish, not falsy: an
                // empty-string consulted_at would display as "", not "never".
                let consulted_disp = match consulted_at {
                    None | Some(Value::Null) => "never".to_string(),
                    Some(v) => js_disp(v),
                };
                reasons.push(format!(
                    "the consult predates the most recent execution-gate revocation (consulted {consulted_disp}, revoked {})",
                    js_disp(revoked_at_v)
                ));
            }
        }

    Staleness { stale: !reasons.is_empty(), reasons }
}

// ─── state advisor-ref record ───────────────────────────────────────────────
// hive law 12: the Gate 3 precondition needs a state field AND a CLI verb.
// The verb stamps the staleness anchors ITSELF — the caller supplies only the
// advisor identity and a digest for audit; anchors are never caller-supplied.

pub(crate) fn run_advisor_ref_record(flags: Flags, use_json: bool, t0: Instant) -> Option<ExitCode> {
    if !keys_known(&flags, &["advisor", "digest-file", "lane", "no-lane"]) {
        return None;
    }
    if !bool_flag_ok(&flags, "no-lane") {
        return None;
    }
    // pi-stage-dispatch D6: served from a granted worktree against main's store.
    let ctx = match crate::verbs::drivers::ctx_serving_granted("state advisor-ref record", use_json, t0)? {
        Ok(c) => c,
        Err(code) => return Some(code),
    };
    let out = record_body(&ctx.root, &flags);
    finish(&ctx, out)
}

/// The root-explicit body of `run_advisor_ref_record`, split out from the
/// `go()`-wrapped entry point above so it can be exercised directly against a
/// scratch root — `go()` resolves its root from `std::env::current_dir()`,
/// process-global state a parallel test suite cannot safely mutate.
fn record_body(root: &Path, flags: &Flags) -> R2<Out> {
    let values = match require_flags(
        flags,
        &[("advisor", None), ("digest-file", None)],
        EXAMPLE_ADVISOR_REF_RECORD,
    ) {
        Ok(v) => v,
        Err(Err2::Msg(m)) => return Ok(Out::Thrown(m)),
        Err(Err2::Ex) => return Err(Err2::Ex),
    };
    let (advisor, digest_file) = (values[0].clone(), values[1].clone());
    let (lane_feature, no_lane) = match mutation_lane_selector(flags, "advisor-ref record") {
        Ok(v) => v,
        Err(Err2::Msg(m)) => return Ok(Out::Thrown(m)),
        Err(Err2::Ex) => return Err(Err2::Ex),
    };
    let scope = resolve_mutation_lock_scope(root, lane_feature.as_deref(), no_lane)?;
    let workflows = list_workflows(root)?;
    let locks = acquire_mutation_locks(root, &scope, &workflows)?;
    let mut target =
        resolve_mutation_target(root, lane_feature.as_deref(), "advisor-ref record", no_lane)?;
    let lane_note = target.lane_note();

    // door: refuse — zero writes — when there is no active feature to
    // anchor the consult to.
    let feature = target.record().get("feature").cloned().unwrap_or(Value::Null);
    let phase = target.record().get("phase").cloned().unwrap_or(Value::Null);
    let idle_or_done = matches!(&phase, Value::String(p) if p == "idle" || p == "compounding-complete");
    if !truthy(&feature) || idle_or_done {
        let phase_disp = match &phase {
            Value::Null => "idle".to_string(),
            v => js_disp(v),
        };
        let feature_disp = match &feature {
            Value::Null => "none".to_string(),
            v => js_disp(v),
        };
        return Ok(Out::Thrown(format!(
            "advisor-ref record: refused — no active feature to anchor the consult to (phase \"{phase_disp}\", feature \"{feature_disp}\"). FIX: start a feature and reach an in-flight phase before recording an advisor consult."
        )));
    }

    // door: refuse — zero writes — when the digest file cannot be read.
    let digest_head = match std::fs::read(&digest_file) {
        Ok(bytes) => {
            let text = String::from_utf8_lossy(&bytes).into_owned();
            truncate_chars_head(&text, 500)
        }
        Err(e) => {
            return Ok(Out::Thrown(format!(
                "advisor-ref record: could not read --digest-file \"{digest_file}\" ({}). FIX: pass the path to the captured advisor consult digest.",
                io_read_reason(Path::new(&digest_file), &e)
            )));
        }
    };

    // Anchors bound to the SELECTED record's feature (M1), stamped here.
    let anchors = advisor_ref_anchors(root, &feature);
    let anchors_feature = anchors.get("feature").cloned().unwrap_or(Value::Null);
    {
        let rec = target.record_mut();
        let mut adv = Map::new();
        adv.insert("consulted_at".into(), json!(now_iso()));
        adv.insert("feature".into(), anchors.get("feature").cloned().unwrap_or(Value::Null));
        adv.insert(
            "newest_decision_id".into(),
            anchors.get("newest_decision_id").cloned().unwrap_or(Value::Null),
        );
        adv.insert(
            "plan_sha256".into(),
            anchors.get("plan_sha256").cloned().unwrap_or(Value::Null),
        );
        adv.insert("advisor".into(), json!(advisor));
        adv.insert("digest_head".into(), json!(digest_head));
        rec.insert("advisor_ref".into(), Value::Object(adv));
    }
    let record = target.record().clone();
    write_through_projection(root, &target, &record, &[])?;
    drop(locks);

    let advisor_ref = record.get("advisor_ref").cloned().unwrap_or(Value::Null);
    let text = format!(
        "Recorded advisor_ref (advisor \"{advisor}\", feature \"{}\").{lane_note}",
        js_disp(&anchors_feature)
    );
    Ok(Out::Emit(advisor_ref, text, 0))
}

// ─── state advisor-ref show ─────────────────────────────────────────────────

pub(crate) fn run_advisor_ref_show(flags: Flags, use_json: bool, t0: Instant) -> Option<ExitCode> {
    if !keys_known(&flags, &["lane", "no-lane"]) {
        return None;
    }
    if !bool_flag_ok(&flags, "no-lane") {
        return None;
    }
    let ctx = match crate::verbs::drivers::ctx_serving_granted("state advisor-ref show", use_json, t0)? {
        Ok(c) => c,
        Err(code) => return Some(code),
    };
    let out = show_body(&ctx.root, &flags);
    finish(&ctx, out)
}

/// The root-explicit body of `run_advisor_ref_show` — see `record_body`'s doc
/// for why this is split out from the `go()`-wrapped entry point.
pub(crate) fn show_body(root: &Path, flags: &Flags) -> R2<Out> {
    let (lane_feature, no_lane) = match mutation_lane_selector(flags, "advisor-ref show") {
        Ok(v) => v,
        Err(Err2::Msg(m)) => return Ok(Out::Thrown(m)),
        Err(Err2::Ex) => return Err(Err2::Ex),
    };
    let target =
        resolve_mutation_target(root, lane_feature.as_deref(), "advisor-ref show", no_lane)?;
    let lane_note = target.lane_note();
    let state = target.record();
    let raw = state.get("advisor_ref");
    // `raw && typeof raw === 'object' && !Array.isArray(raw) ? raw : null`
    let ref_obj = match raw {
        Some(Value::Object(m)) => Some(m),
        _ => None,
    };
    let Some(ref_obj) = ref_obj else {
        return Ok(Out::Emit(Value::Null, format!("No advisor_ref recorded.{lane_note}"), 0));
    };
    let staleness = advisor_ref_stale(root, raw, state);
    let advisor_disp = js_disp_opt(ref_obj.get("advisor"));
    let feature_disp = js_disp_opt(ref_obj.get("feature"));
    let consulted_disp = js_disp_opt(ref_obj.get("consulted_at"));
    let reasons_note = if staleness.reasons.is_empty() {
        String::new()
    } else {
        format!(" ({})", staleness.reasons.join("; "))
    };
    let text = format!(
        "advisor=\"{advisor_disp}\" feature=\"{feature_disp}\" consulted_at={consulted_disp} stale={}{reasons_note}{lane_note}",
        staleness.stale
    );
    let result = json!({
        "advisor_ref": Value::Object(ref_obj.clone()),
        "stale": staleness.stale,
        "reasons": staleness.reasons.clone(),
    });
    Ok(Out::Emit(result, text, 0))
}

// ─── tests ───────────────────────────────────────────────────────────────
