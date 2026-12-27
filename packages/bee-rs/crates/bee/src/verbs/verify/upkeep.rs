use super::map::{Body, Page};
use super::plan::{Gap, GapKind, Pages};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;

pub(crate) struct FullRun {
    pub(crate) run_id: String,
    pub(crate) failed: Vec<String>,
}

fn failed(record: &Value) -> Vec<String> {
    let text = |item: &Value, key: &str| item[key].as_str().unwrap_or("?").to_string();
    let mut out: Vec<String> = ["planned", "missing"]
        .iter()
        .filter_map(|list| record[*list].as_array())
        .flatten()
        .filter(|item| item["state"] == "failed")
        .map(|item| format!("{}/{}/{}", text(item, "feature"), text(item, "behavior"), text(item, "check")))
        .collect();
    let conclusion = super::conclusion_of(record).unwrap_or("");
    if out.is_empty() && matches!(conclusion, "rejected" | "local_fail" | "regression") {
        out.push(format!("conclusion {conclusion}"));
    }
    out
}

pub(crate) fn newest_full(store: &Path) -> Option<FullRun> {
    let runs = std::fs::read_dir(store.join(".bee").join("verdict-runs")).ok()?;
    let mut names: Vec<String> = runs.filter_map(|entry| entry.ok()?.file_name().into_string().ok()).collect();
    names.sort_unstable_by(|a, b| b.cmp(a));
    names.into_iter().find_map(|run_id| {
        let raw = std::fs::read(store.join(".bee").join("verdict-runs").join(&run_id).join("record.json")).ok()?;
        let record: Value = crate::verbs::verdict::value(&raw).ok()?;
        (record["schema"] == super::SCHEMA && record["stage"] == "full").then(|| FullRun { failed: failed(&record), run_id })
    })
}

fn plain(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

fn page_gaps(feature: &str, page: &Page) -> Vec<Gap> {
    let Body::Block(block) = &page.body else { return Vec::new() };
    let gap = |kind, behavior: Option<&str>, detail: String| Gap::new(kind, Some(feature), behavior, detail);
    let mut out = Vec::new();
    let entries: Vec<String> = page.entries.iter().map(|e| plain(e)).collect();
    let lines: Vec<String> = block.behaviors.iter().filter_map(|b| b.line.as_deref()).map(plain).collect();
    for behavior in &block.behaviors {
        let missing: Vec<&str> = [
            ("line", behavior.line.is_none()),
            ("criteria", behavior.criteria.is_empty()),
            ("result", behavior.result.is_none()),
            ("risk", behavior.risk.is_none()),
        ]
        .iter()
        .filter_map(|(name, gone)| gone.then_some(*name))
        .collect();
        if !missing.is_empty() {
            out.push(gap(GapKind::NoData, Some(&behavior.id), format!("the behavior has no {}", missing.join(", "))));
        }
        if let Some(line) = behavior.line.as_deref()
            && !entries.iter().any(|e| e.contains(&plain(line)))
        {
            out.push(gap(GapKind::NoData, Some(&behavior.id), format!("line \"{line}\" is no entry point of the page")));
        }
    }
    for (entry, text) in page.entries.iter().zip(&entries) {
        if !lines.iter().any(|line| text.contains(line.as_str())) {
            out.push(gap(GapKind::NoCheck, None, format!("no behavior accounts for the entry point \"{entry}\"")));
        }
    }
    out
}

pub(crate) fn steps(gaps: &[Gap], failed: &[String], due: bool) -> Vec<String> {
    let pages: BTreeSet<&str> = gaps
        .iter()
        .filter_map(|gap| gap.feature.as_deref())
        .chain(failed.iter().filter_map(|what| what.split_once('/').map(|(page, _)| page)))
        .collect();
    let scope = if pages.is_empty() { "<pages>".to_string() } else { pages.into_iter().collect::<Vec<_>>().join(",") };
    let product = "if a check fails because the product is wrong, report that failure apart and leave the expected result".to_string();
    if gaps.is_empty() && failed.is_empty() {
        if !due {
            return Vec::new();
        }
        return vec![
            "run bee verify full, which proves the behaviors again and shows a driver that no longer works".to_string(),
            "if the driver or a page is wrong, correct it below .bee/verify/verify-app/, keep each criterion and expected result, and run bee verify upkeep again".to_string(),
            product,
            "run bee upkeep record --kind verify --outcome <clean|changed|blocked>".to_string(),
        ];
    }
    [
        "correct the driver or the page below .bee/verify/verify-app/, and keep each criterion and expected result".to_string(),
        "run bee verify map --apply, or bee verify map --proposal <file> --apply for a changed behavior, path or check".to_string(),
        "commit the repair, then run bee verify full, which shows it".to_string(),
        product,
        format!("run bee upkeep record --kind verify --outcome <changed|blocked> --scope {scope}"),
    ]
    .into()
}

pub(crate) fn quality(pages: &Pages) -> Vec<Gap> {
    pages.iter().flat_map(|(feature, page)| page_gaps(feature, page)).collect()
}
