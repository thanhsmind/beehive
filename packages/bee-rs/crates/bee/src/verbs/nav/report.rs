use super::model::{Answer, Reason};
use super::paths::Root;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom};

const READ_LIMIT: u64 = 8 * 1024 * 1024;

fn percentile(sorted: &[u64], share: usize) -> Option<u64> {
    sorted.get((sorted.len() * share).div_ceil(100).checked_sub(1)?).copied()
}

fn log_text(root: &Root) -> Option<String> {
    let mut path = root.path().to_path_buf();
    for part in [".bee", "logs", "nav.jsonl"] {
        path.push(part);
        if std::fs::symlink_metadata(&path).ok()?.is_symlink() {
            return None;
        }
    }
    let mut file = std::fs::File::open(path).ok()?;
    let length = file.metadata().ok()?.len();
    file.seek(SeekFrom::Start(length.saturating_sub(READ_LIMIT))).ok()?;
    let mut bytes = Vec::new();
    file.take(READ_LIMIT).read_to_end(&mut bytes).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

pub(crate) fn answer(root: &Root, since: Option<&str>) -> Result<Answer, Reason> {
    let since = since.and_then(|text| chrono::DateTime::parse_from_rfc3339(text).ok());
    let mut statuses: BTreeMap<String, u64> = BTreeMap::new();
    let mut operations: BTreeMap<String, u64> = BTreeMap::new();
    let mut missing: BTreeMap<String, u64> = BTreeMap::new();
    let mut times = Vec::new();
    let (mut rows, mut fallback, mut highest) = (0u64, 0u64, 0u64);
    for line in log_text(root).unwrap_or_default().lines() {
        let Ok(row) = serde_json::from_str::<Value>(line) else { continue };
        let at = row["ts"].as_str().and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok());
        if since.is_some_and(|since| at.is_none_or(|at| at < since)) {
            continue;
        }
        let (Some(op), Some(status)) = (row["op"].as_str(), row["status"].as_str()) else { continue };
        highest = highest.max(row["rss_mb"].as_u64().unwrap_or(0));
        if !matches!(op, "overview" | "definition" | "references" | "annotate") {
            continue;
        }
        rows += 1;
        *statuses.entry(status.to_string()).or_default() += 1;
        *operations.entry(op.to_string()).or_default() += 1;
        if status != "ok" || row["coverage"] != "complete" {
            fallback += 1;
        }
        if status == "unsupported" && let Some(reason) = row["reason"].as_str().filter(|r| *r != "shadow") {
            *missing.entry(reason.to_string()).or_default() += 1;
        }
        times.push(row["elapsed_ms"].as_u64().unwrap_or(0));
    }
    times.sort_unstable();
    let share = (rows > 0).then(|| (fallback as f64 / rows as f64 * 1000.0).round() / 1000.0);
    Ok(Answer::complete(json!({
        "queries": rows,
        "status": statuses,
        "operations": operations,
        "fallback_share": share,
        "p50_ms": percentile(&times, 50),
        "p95_ms": percentile(&times, 95),
        "highest_rss_mb": highest,
        "missing": missing,
    })))
}
