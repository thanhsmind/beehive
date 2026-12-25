use crate::verbs::verify::{plan_for, Gap, GapKind, Item, MapState, Report, Request, Stage};
use serde_json::Value;
use std::path::Path;

const MAX_ITEMS: usize = 12;
const RUN_TITLE: &str = "Run these checks:";
const LEFT_TITLE: &str = "Left for the verifier:";
const GAP_TITLE: &str = "Gaps of the feature map (name them in your report):";

pub(crate) fn verify_block(tree: &Path, cell: &Value, tester: bool) -> String {
    let stage = if tester { Stage::Affected } else { Stage::Quick };
    let files = cell
        .get("files")
        .and_then(Value::as_array)
        .map(|list| list.iter().filter_map(Value::as_str).map(str::to_string).collect())
        .unwrap_or_default();
    match plan_for(tree, &Request { stage, base: None, files: Some(files) }) {
        Ok(report) => block_text(&report),
        Err(refusal) => format!(
            "Verification plan: none could be made ({}), so pick one cheap real command that shows the changed behavior and name this gap in your report.",
            one_line(&refusal.message)
        ),
    }
}

fn one_line(text: &str) -> String {
    text.replace(['\r', '\n'], " ")
}

fn run_line(item: &Item) -> String {
    let observe = item.observe.as_deref().map_or_else(String::new, |o| format!(" — observe: {}", one_line(o)));
    format!("- {}: `{}`{observe}", item.name(), one_line(&item.run))
}

fn left_line(item: &Item) -> Option<String> {
    let value = serde_json::to_value(item).ok()?;
    let reason = value.get("reason").and_then(Value::as_str)?;
    (reason != "e2e_not_needed").then(|| format!("- {}: {reason}", item.name()))
}

fn advice(gap: &Gap) -> bool {
    !gap.open
}

fn gap_line(gap: &Gap) -> String {
    let at: Vec<&str> = [&gap.feature, &gap.behavior, &gap.file].into_iter().filter_map(|p| p.as_deref()).collect();
    let at = if at.is_empty() { String::new() } else { format!(" {}", at.join("/")) };
    format!("- {}{at}: {}", gap.kind.word(), one_line(&gap.detail))
}

fn block_text(report: &Report) -> String {
    let mut entries: Vec<(&str, String)> = report.planned.iter().map(|item| (RUN_TITLE, run_line(item))).collect();
    entries.extend(report.deferred.iter().filter_map(left_line).map(|line| (LEFT_TITLE, line)));
    let no_data = matches!(report.map.state, MapState::Missing)
        && entries.is_empty()
        && !report.map.gaps.iter().any(|g| g.kind == GapKind::PageInvalid);
    if no_data {
        return "Verification plan: the project has no feature map data, so pick one cheap real command that shows the changed behavior and name the gap `map_missing` in your report.".to_string();
    }
    let (later, first): (Vec<&Gap>, Vec<&Gap>) = report.map.gaps.iter().partition(|g| advice(g));
    entries.extend(first.into_iter().chain(later).map(|gap| (GAP_TITLE, gap_line(gap))));
    let mut lines = vec![format!("Verification plan, stage {}, for the files of this cell:", report.stage)];
    if entries.is_empty() {
        lines.push("No check of the feature map covers these files.".to_string());
    }
    let mut title = "";
    for (section, line) in entries.iter().take(MAX_ITEMS) {
        if *section != title {
            title = section;
            lines.push(title.to_string());
        }
        lines.push(line.clone());
    }
    if entries.len() > MAX_ITEMS {
        lines.push(format!(
            "And {} more: `bee verify impact --stage {} --files {}`",
            entries.len() - MAX_ITEMS,
            report.stage,
            report.files.join(",")
        ));
    }
    lines.join("\n")
}
