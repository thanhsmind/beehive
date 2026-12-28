use super::store::{read_state_strict, session_binding};
use crate::verbs::cells::list_cells;
use crate::verbs::workflow_store::read_lane_strict;
use crate::verbs::worktree::run_git;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

const FILLABLE: [(&str, &str); 6] = [
    ("feature", "feature"),
    ("phase", "phase"),
    ("mode", "mode"),
    ("tree", "tree"),
    ("verified", "verified"),
    ("key_files", "key-files"),
];
const AGENT_ONLY: [(&str, &str); 4] = [
    ("next_action", "next-action"),
    ("gotchas", "gotchas"),
    ("ruled_out", "ruled-out"),
    ("standing_orders", "standing-orders"),
];
const PROVEN_CELLS: usize = 5;
const PROOF_CHARS: usize = 200;

fn text_of(value: Option<&Value>) -> Option<&str> {
    value.and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())
}

fn proof_line(cell: &Value) -> String {
    let id = text_of(cell.get("id")).unwrap_or("?");
    let trace = cell.get("trace");
    let proof = text_of(trace.and_then(|t| t.get("verification_evidence")))
        .or_else(|| text_of(trace.and_then(|t| t.get("verify_command"))))
        .unwrap_or("no proof recorded");
    let line: String = proof.lines().next().unwrap_or_default().chars().take(PROOF_CHARS).collect();
    format!("{id}: {}", line.replace(';', ","))
}

fn verified_of(root: &Path, feature: &str) -> String {
    let mut capped = list_cells(root, Some(feature), Some("capped")).unwrap_or_default();
    capped.sort_by(|a, b| {
        let at = |cell: &Value| cell.pointer("/trace/capped_at").and_then(Value::as_str).unwrap_or("").to_string();
        at(a).cmp(&at(b))
    });
    let skip = capped.len().saturating_sub(PROVEN_CELLS);
    capped.iter().skip(skip).map(proof_line).collect::<Vec<_>>().join("; ")
}

fn key_files_of(root: &Path, checkout: &Path, feature: &str, cell: Option<&str>) -> String {
    let mut files: Vec<String> = Vec::new();
    for name in ["CONTEXT.md", "plan.md"] {
        let relative = format!("docs/history/{feature}/{name}");
        if checkout.join(&relative).is_file() || root.join(&relative).is_file() {
            files.push(relative);
        }
    }
    let cells = match cell {
        Some(id) => list_cells(root, Some(feature), None)
            .unwrap_or_default()
            .into_iter()
            .filter(|c| text_of(c.get("id")) == Some(id))
            .collect(),
        None => list_cells(root, Some(feature), Some("claimed")).unwrap_or_default(),
    };
    for file in cells
        .iter()
        .filter_map(|c| c.get("files").and_then(Value::as_array))
        .flatten()
        .filter_map(Value::as_str)
    {
        if !files.iter().any(|known| known == file) {
            files.push(file.to_string());
        }
    }
    files.join(",")
}

fn tree_of(checkout: &Path) -> Option<String> {
    let git = |args: &[&str]| {
        let out = run_git(checkout, args);
        out.stdout.filter(|_| out.status == Some(0))
    };
    let branch = git(&["rev-parse", "--abbrev-ref", "HEAD"])?;
    let sha = git(&["rev-parse", "--short", "HEAD"])?;
    let changed = git(&["status", "--porcelain"])?.lines().count();
    Some(format!("branch {}, {}, {changed} changed file(s)", branch.trim(), sha.trim()))
}

fn record_of(root: &Path, feature: Option<&str>) -> Option<Map<String, Value>> {
    let state = read_state_strict(root).ok();
    let Some(feature) = feature else { return state };
    if let Ok(Some(lane)) = read_lane_strict(root, feature) {
        return Some(lane);
    }
    state.filter(|record| text_of(record.get("feature")) == Some(feature))
}

pub(super) fn fill_omitted(
    root: &Path,
    input: &mut Map<String, Value>,
    lane: Option<&str>,
    session_flag: Option<&str>,
) -> Vec<&'static str> {
    let checkout = std::env::current_dir().unwrap_or_else(|_| PathBuf::from(root));
    let bound = session_binding(session_flag, root).ok().and_then(|(_, bound)| bound);
    let chosen = text_of(input.get("feature")).or(lane).map(str::to_string).or(bound);
    let record = record_of(root, chosen.as_deref());
    let feature = chosen.or_else(|| {
        record.as_ref().and_then(|r| text_of(r.get("feature"))).map(str::to_string)
    });
    let feature = feature.filter(|f| !f.contains('/') && !f.contains('\\') && !f.contains(".."));
    let cell = text_of(input.get("cell").or_else(|| input.get("next_cell"))).map(str::to_string);

    let mut filled = Vec::new();
    for (key, flag) in FILLABLE {
        if input.contains_key(key) {
            continue;
        }
        let value = match key {
            "feature" => feature.clone(),
            "phase" | "mode" => record.as_ref().and_then(|r| text_of(r.get(key))).map(str::to_string),
            "tree" => tree_of(&checkout),
            "verified" => feature.as_deref().map(|f| verified_of(root, f)),
            _ => feature.as_deref().map(|f| key_files_of(root, &checkout, f, cell.as_deref())),
        };
        if let Some(value) = value.filter(|v| !v.is_empty()) {
            input.insert(key.into(), json!(value));
            filled.push(flag);
        }
    }
    filled
}

pub(super) fn still_empty(input: &Map<String, Value>) -> Vec<&'static str> {
    AGENT_ONLY
        .iter()
        .filter(|(key, _)| text_of(input.get(*key)).is_none())
        .map(|(_, flag)| *flag)
        .collect()
}

pub(super) fn answer_note(input: &Map<String, Value>, filled: &[&str]) -> String {
    let list = |names: &[&str]| if names.is_empty() { "nothing".to_string() } else { names.join(", ") };
    format!("Filled from state: {}. Still empty: {}.", list(filled), list(&still_empty(input)))
}

pub(super) fn answer_record(
    mut record: Map<String, Value>,
    input: &Map<String, Value>,
    filled: &[&str],
) -> Map<String, Value> {
    record.insert("filled".into(), json!(filled));
    record.insert("still_empty".into(), json!(still_empty(input)));
    record
}
