use crate::verbs::verify::{draft_for, map_action, plan_for, plan_over, preview, Body, Draft, Gap, GapKind, Item, MapState, Preview, Report, Request, Risk, Stage};
use serde_json::Value;
use std::path::Path;

const MAX_ITEMS: usize = 12;
const RUN_TITLE: &str = "Run these checks:";
const LEFT_TITLE: &str = "Left for the verifier:";
const GAP_TITLE: &str = "Gaps of the feature map (name them in your report):";

fn files_of(cell: &Value) -> Vec<String> {
    cell.get("files").and_then(Value::as_array).map(|list| list.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default()
}

pub(crate) fn map_action_of(tree: &Path, cell: &Value) -> Option<Value> {
    map_action(tree, cell, &files_of(cell))
}

pub(crate) fn verify_block(tree: &Path, cell: &Value, tester: bool) -> String {
    let stage = if tester { Stage::Affected } else { Stage::Quick };
    let files = files_of(cell);
    let drafted = draft_for(tree, cell, &files).ok().flatten().map(|draft| (preview(tree, &draft), draft));
    let request = Request { stage, base: None, files: Some(files) };
    let without = plan_for(tree, &request);
    let unmapped = matches!(&without, Ok(report) if matches!(report.map.state, MapState::Missing));
    let planned = match &drafted {
        Some((preview, _)) => plan_over(tree, &request, &preview.pages),
        None => without,
    };
    let checks = match planned {
        Ok(report) => block_text(&report, tester, unmapped),
        Err(refusal) => unplanned(&format!("none could be made ({})", one_line(&refusal.message)), "this gap", tester),
    };
    match &drafted {
        Some((preview, draft)) => format!("{}\n{checks}", behaviors_text(draft, preview)),
        None => checks,
    }
}

fn behaviors_text(draft: &Draft, preview: &Preview) -> String {
    let block = preview.page.as_ref().and_then(|page| match &page.body {
        Body::Block(block) => Some(block),
        Body::NoData | Body::Invalid(_) => None,
    });
    let mut lines = vec!["Prove these behaviors:".to_string()];
    for wanted in &draft.proposal.behaviors {
        let id = wanted.id.to_string();
        let mapped = block.and_then(|block| block.behaviors.iter().find(|b| b.id == id));
        let entry = mapped.and_then(|b| b.line.clone()).or_else(|| wanted.line.clone());
        let risk = mapped.and_then(|b| b.risk).or(wanted.risk).map(|risk| match risk {
            Risk::Low => "low",
            Risk::Medium => "medium",
            Risk::High => "high",
        });
        lines.push(format!("- {}/{id} — entry: {}; risk: {}", draft.page, entry.as_deref().map_or_else(|| "unknown".to_string(), one_line), risk.unwrap_or("unknown")));
        let criteria = mapped.map_or(&wanted.criteria, |b| &b.criteria);
        lines.extend(criteria.iter().map(|c| format!("  - criterion: {}", one_line(c))));
        let unknown: Vec<&str> = [
            ("line", entry.is_none()),
            ("result", mapped.and_then(|b| b.result.as_ref()).is_none() && wanted.result.is_none()),
            ("risk", risk.is_none()),
            ("check", mapped.is_none_or(|b| b.checks.is_empty())),
        ]
        .into_iter()
        .filter_map(|(name, missing)| missing.then_some(name))
        .collect();
        if !unknown.is_empty() {
            lines.push(format!("  - unknown: {}", unknown.join(", ")));
        }
    }
    lines.join("\n")
}

fn unplanned(cause: &str, gap: &str, tester: bool) -> String {
    let proof = if tester {
        "As the tester, drive the changed entry points of the project now and"
    } else {
        "Show the changed behavior with one cheap real command in this checkout. A script that installs, clones, or starts a stack or a worker, also a `control-* drive` of the verify skill, waits for the tester before the merge;"
    };
    format!("Verification plan: {cause}. {proof} name {gap} in your report.")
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

fn block_text(report: &Report, tester: bool, unmapped: bool) -> String {
    let mut entries: Vec<(&str, String)> = report.planned.iter().map(|item| (RUN_TITLE, run_line(item))).collect();
    entries.extend(report.deferred.iter().filter_map(left_line).map(|line| (LEFT_TITLE, line)));
    let no_data = unmapped
        && entries.is_empty()
        && !report.map.gaps.iter().any(|g| g.kind == GapKind::PageInvalid);
    if no_data && matches!(report.map.state, MapState::Missing) {
        return unplanned("the project has no feature map data", "the gap `map_missing`", tester);
    }
    let (later, first): (Vec<&Gap>, Vec<&Gap>) = report.map.gaps.iter().partition(|g| advice(g));
    entries.extend(first.into_iter().chain(later).map(|gap| (GAP_TITLE, gap_line(gap))));
    let mut lines = vec![format!("Verification plan, stage {}, for the files of this cell:", report.stage)];
    if entries.is_empty() {
        lines.push("No check of the feature map covers these files.".to_string());
    }
    if no_data {
        lines.insert(0, unplanned("the project has no feature map data", "the gap `map_missing`", tester));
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
