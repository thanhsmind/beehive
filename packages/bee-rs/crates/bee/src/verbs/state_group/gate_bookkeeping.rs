use super::*;
use crate::verbs::reservations::{Flags, Out, R2};
use crate::verbs::cells::{add_cell_batch, resolve_cell_file, Fail};
use serde_json::{json, Map, Value};
use std::path::Path;

pub(super) struct PlanRun {
    feature: String,
    ran: Vec<&'static str>,
    preview_failure: Option<String>,
}

pub(super) fn prepare_plan(
    root: &Path,
    flags: &Flags,
    scope: &Scope,
    lane_feature: Option<&str>,
) -> R2<Result<Option<PlanRun>, String>> {
    let Some(record) = peek_target_record(root, scope, lane_feature)? else { return Ok(Ok(None)) };
    let feature = if scope.lane {
        scope.feature.clone()
    } else {
        record.get("feature").and_then(Value::as_str).map(str::to_string)
    };
    let Some(feature) = feature.filter(|f| !f.is_empty()) else { return Ok(Ok(None)) };
    let Ok(plan) = std::fs::read(advisor_plan_path(root, &feature)) else { return Ok(Ok(None)) };
    if !plan_has_packet(&String::from_utf8_lossy(&plan)) {
        return Ok(Ok(None));
    }
    let mut run = PlanRun { feature, ran: Vec::new(), preview_failure: None };
    if !preview_is_current(&record, &run.feature, &plan) {
        match run_gate_preview_body(root, flags, false)? {
            Out::Thrown(why) if plan_checks_exempt(root, &record, &run.feature) => run.preview_failure = Some(why),
            Out::Thrown(why) => return Ok(Err(why)),
            _ => run.ran.push("preview"),
        }
    }
    if scope.lane && conflict_review_outdated(root, &run.feature)? {
        if let Out::Thrown(why) = derive_conflicts_body(root, flags)? {
            return Ok(Err(why));
        }
        run.ran.push("plan-conflicts derive");
    }
    Ok(Ok(Some(run)))
}

fn stored_for_feature(root: &Path, cell: &Value, feature: &str) -> bool {
    cell.get("id")
        .and_then(Value::as_str)
        .and_then(|id| resolve_cell_file(root, id))
        .and_then(|file| std::fs::read(file).ok())
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .is_some_and(|held| held.get("feature").and_then(Value::as_str) == Some(feature))
}

fn add_packet_cells(root: &Path, feature: &str) -> Result<usize, String> {
    let missing: Vec<Value> = get_approved_preview_packet(root, feature)
        .and_then(|packet| packet.get("cells").and_then(Value::as_array).cloned())
        .unwrap_or_default()
        .into_iter()
        .filter(|cell| !stored_for_feature(root, cell, feature))
        .collect();
    if missing.is_empty() {
        return Ok(0);
    }
    match add_cell_batch(root, &missing) {
        Ok(added) => Ok(added.len()),
        Err(Fail::Thrown(why)) => Err(why),
        Err(Fail::Delegate) => Err("addCells: this build cannot add these cells.".to_string()),
    }
}

pub(super) fn finish_plan(
    root: &Path,
    mut plan: PlanRun,
    mut record: Map<String, Value>,
    text: String,
    lane_note: &str,
    already_approved: bool,
) -> R2<Out> {
    let mut added = 0;
    if plan.preview_failure.is_none() {
        added = match add_packet_cells(root, &plan.feature) {
            Ok(added) => added,
            Err(why) => {
                let feature = &plan.feature;
                return Ok(Out::Thrown(format!(
                    "gate: the gates \"shape\" and \"execution\" are approved and stay approved{lane_note}, but the cells of the approved packet were not added \u{2014} {why}\nFIX: add them with `bee cells add --file <cells.json>`. When the fix changes docs/history/{feature}/plan.md, run `bee gate --merge --approved true --actor auto --reason \"<why>\"` again instead."
                )));
            }
        };
        if added > 0 {
            plan.ran.push("cells add");
        }
    }
    let ran = if plan.ran.is_empty() { "nothing".to_string() } else { plan.ran.join(", ") };
    let mut text = format!("{text}\nRan: {ran}. Cells added: {added}.");
    if let Some(why) = &plan.preview_failure {
        text.push_str(&format!("\nNo cell was added, because the preview failed: {why}"));
    } else if already_approved && plan.ran.is_empty() {
        text.push_str(" The gates were already approved and no cell was missing.");
    }
    record.insert("ran".into(), json!(plan.ran));
    record.insert("cells_added".into(), json!(added));
    if let Some(why) = plan.preview_failure {
        record.insert("cells_skipped".into(), json!(why));
    }
    Ok(Out::Emit(Value::Object(record), text, 0))
}
