use super::{route_belongs_to_feature, HARD_GATE_ROUTE_FLAGS};
use crate::verbs::cells::proof::lane_owes_tester;
use serde_json::{Map, Value};
use std::path::Path;

pub(crate) const GATE_SCOPE_PENDING: &str = "GATE_SCOPE_PENDING";

fn record_feature(record: &Map<String, Value>) -> Option<&str> {
    record.get("feature").and_then(Value::as_str).filter(|f| !f.is_empty())
}

pub(crate) fn owes_scope_stop(record: &Map<String, Value>) -> bool {
    let route = record.get("route").and_then(Value::as_object).filter(|route| {
        !route.contains_key("feature")
            || route_belongs_to_feature(route, record.get("feature").unwrap_or(&Value::Null))
    });
    let lanes: Vec<&str> = [record.get("mode"), route.and_then(|r| r.get("lane"))]
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|lane| !lane.is_empty())
        .collect();
    let hard_flag = route
        .and_then(|r| r.get("flags"))
        .and_then(Value::as_array)
        .is_some_and(|flags| flags.iter().filter_map(Value::as_str).any(|f| HARD_GATE_ROUTE_FLAGS.contains(&f)));
    lanes.is_empty() || lanes.iter().any(|lane| lane_owes_tester(lane)) || hard_flag
}

fn workflow_gate_by(workflow: &Map<String, Value>, name: &str, actor: &str) -> bool {
    let Some(gate) = workflow.get("gates").and_then(|g| g.get(name)) else { return false };
    let approved = gate.get("approved") == Some(&Value::Bool(true))
        || gate.get("state").and_then(Value::as_str) == Some("approved");
    approved && gate.get("actor").and_then(Value::as_str) == Some(actor)
}

fn workflow_of(root: &Path, record: &Map<String, Value>) -> Result<Option<Map<String, Value>>, String> {
    match record_feature(record) {
        Some(feature) => crate::uat::live_workflow(root, feature),
        None => Ok(None),
    }
}

pub(crate) fn scope_pending(root: &Path, record: &Map<String, Value>) -> Result<bool, String> {
    if !owes_scope_stop(record) {
        return Ok(false);
    }
    Ok(match workflow_of(root, record)? {
        Some(workflow) => !workflow_gate_by(&workflow, "context", "user"),
        None => record.get("approved_gates").and_then(|g| g.get("context")) != Some(&Value::Bool(true)),
    })
}

pub(crate) fn execution_by_auto(root: &Path, record: &Map<String, Value>) -> Result<bool, String> {
    Ok(workflow_of(root, record)?.is_some_and(|workflow| workflow_gate_by(&workflow, "execution", "auto")))
}

pub(crate) fn scope_pending_text(record: &Map<String, Value>, lane: Option<&str>) -> String {
    let tail = lane.map(|l| format!(" --lane {l}")).unwrap_or_default();
    let feature = record_feature(record).unwrap_or("(none)");
    format!(
        "{GATE_SCOPE_PENDING} \u{2014} feature \"{feature}\" is standard or high-risk work, or carries a hard-gate flag, and the owner answers one time on its scope before any auto-approval, at every gate_bypass level. FIX: send the scope summary (what is done, what is not done), then `bee gate --name context --approved true --reason \"<the answer of the owner>\"{tail}`, then `bee gate --merge --approved true --actor auto --reason \"<why>\"{tail}`."
    )
}
