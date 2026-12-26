use super::{evidence_bases, live_proof_path, proof_path_is_url, LIVE_PROOF_FIX};
use crate::verbs::test_impact::is_code_path;
use crate::verbs::verify::{plan_for, GapKind, Item, MapState, Request, Stage, SCHEMA};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const RECORD: &str = "record.json";
const RECORD_LIMIT: u64 = 8 * 1024 * 1024;
const PASSING: [&str; 2] = ["local_pass", "verified"];

fn record_at(path: &Path) -> Option<Value> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > RECORD_LIMIT {
        return None;
    }
    let value: Value = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    (value.get("schema").and_then(Value::as_str) == Some(SCHEMA)).then_some(value)
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

fn newest_quick(store: &Path, code: &[&str], since: Option<SystemTime>) -> Value {
    let runs = std::fs::read_dir(store.join(".bee").join("verdict-runs")).into_iter().flatten().flatten();
    runs.filter_map(|run| {
        let path = run.path().join(RECORD);
        let at = modified(&path)?;
        if since.is_some_and(|since| at < since) {
            return None;
        }
        let record = record_at(&path)?;
        if record.get("stage").and_then(Value::as_str) != Some("quick") {
            return None;
        }
        let files = record.get("files").and_then(Value::as_array)?;
        if !code.iter().all(|file| files.iter().any(|f| f.as_str() == Some(file))) {
            return None;
        }
        Some((at, json!({"run_id": record.get("run_id"), "conclusion": record.get("conclusion")})))
    })
    .max_by_key(|(at, _)| *at)
    .map_or(Value::Null, |(_, quick)| quick)
}

pub(crate) fn cap_verify(store: &Path, tree: &Path, cell: &Map<String, Value>, files_changed: &[Value]) -> Option<Value> {
    let files: Vec<String> = files_changed
        .iter()
        .filter_map(Value::as_str)
        .map(|f| f.trim().trim_start_matches("./").to_string())
        .filter(|f| !f.is_empty())
        .collect();
    let code: Vec<&str> = files.iter().map(String::as_str).filter(|f| is_code_path(f)).collect();
    if code.is_empty() {
        return None;
    }
    let claimed = cell
        .get("trace")
        .and_then(|t| t.get("claimed_at"))
        .and_then(Value::as_str)
        .and_then(|at| chrono::DateTime::parse_from_rfc3339(at).ok())
        .map(SystemTime::from);
    let edited = code.iter().filter_map(|f| modified(&tree.join(f))).max();
    let quick = newest_quick(store, &code, claimed.max(edited));
    let request = Request { stage: Stage::Affected, base: None, files: Some(files.clone()) };
    let (duties, gap) = match plan_for(tree, &request) {
        Ok(report) if matches!(report.map.state, MapState::Missing) => {
            let named = report.map.gaps.iter().find(|g| g.kind != GapKind::NoData).or_else(|| report.map.gaps.first());
            let gap = named.map_or_else(
                || GapKind::MapMissing.word().to_string(),
                |g| format!("{}: {}", g.kind.word(), g.detail),
            );
            (Vec::new(), Some(gap))
        }
        Ok(report) => {
            let quickly = Request { stage: Stage::Quick, base: None, files: Some(files.clone()) };
            let deferred = plan_for(tree, &quickly).map(|plan| plan.deferred).unwrap_or_default();
            let reason = |duty: &Item| {
                let same = deferred.iter().find(|d| d.feature == duty.feature && d.behavior == duty.behavior && d.check == duty.check);
                same.and_then(|d| d.state.words().1).unwrap_or("not_run")
            };
            let duties = report
                .planned
                .iter()
                .map(|item| json!({"feature": item.feature, "behavior": item.behavior, "check": item.check, "reason": reason(item)}))
                .collect();
            (duties, None)
        }
        Err(refusal) => (Vec::new(), Some(format!("{}: {}", refusal.kind, refusal.message))),
    };
    let mut verify = json!({"acceptance": "unverified", "duties": duties, "quick": quick});
    if let Some(gap) = gap {
        verify["gap"] = Value::String(gap);
    }
    Some(verify)
}

pub(crate) fn cap_verify_line(verify: &Value) -> String {
    let open = verify.get("duties").and_then(Value::as_array).map_or(0, Vec::len);
    let gap = verify
        .get("gap")
        .and_then(Value::as_str)
        .map_or_else(String::new, |gap| format!(" (gap {})", gap.replace(['\r', '\n'], " ")));
    format!("verify: local result, acceptance unverified, {open} open duty(ies){gap} — bee verify affected --base <ref>")
}

pub(crate) fn named_records(reason: &str) -> impl Iterator<Item = &str> {
    reason
        .split_whitespace()
        .map(|token| {
            let wraps = |c: char| matches!(c, '`' | '"' | '\'' | '(' | ')' | ',' | ';');
            token.trim_start_matches(wraps).trim_end_matches(|c: char| wraps(c) || c == '.')
        })
        .filter(|token| token.ends_with(RECORD) && !proof_path_is_url(token))
}

pub(crate) fn is_run_record(path: &str) -> bool {
    path.trim_start_matches("./").starts_with(".bee/verdict-runs/") && path.ends_with("/record.json")
}

pub(crate) fn false_record_refusal(root: &Path, id: &str, feature: Option<&str>, reason: &str) -> Option<String> {
    let labelled = live_proof_path(reason).filter(|path| !proof_path_is_url(path));
    let bases: [PathBuf; 2] = evidence_bases(root, feature);
    labelled.into_iter().chain(named_records(reason)).find_map(|path| {
        let found = bases.iter().map(|base| base.join(path)).find(|full| full.exists());
        let exists = found.is_some();
        let record = found.and_then(|found| record_at(&if found.is_dir() { found.join(RECORD) } else { found }));
        let Some(record) = record else {
            let why = if exists { format!("is not a {SCHEMA} record") } else { "does not exist".to_string() };
            return (labelled != Some(path) && is_run_record(path)).then(|| {
                format!("capCell: cell \"{id}\" refused — the green:live evidence \"{path}\" {why}. {LIVE_PROOF_FIX}")
            });
        };
        let conclusion = record.get("conclusion").and_then(Value::as_str).unwrap_or("none");
        (!PASSING.contains(&conclusion)).then(|| {
            format!(
                "capCell: cell \"{id}\" refused — the green:live evidence \"{path}\" is a {SCHEMA} record with the conclusion {conclusion}, so it does not show green. FIX: make the run pass and name its record, or state the proof result it really supports."
            )
        })
    })
}
