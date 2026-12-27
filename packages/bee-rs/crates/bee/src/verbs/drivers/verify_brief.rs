use crate::verbs::verify::{draft_for, map_action, plan_for, plan_over, preview, Draft, Gap, GapKind, Item, MapState, Preview, Report, Request, Risk, Stage};
use crate::verbs::nav;
use crate::verbs::test_impact::is_code_path;
use serde_json::Value;
use std::path::Path;

const MAX_ITEMS: usize = 12;
const TESTER_DRIVES: &str = "As the tester, drive the changed entry points of the project now";
const CHEAP_PROOF: &str = "Show the changed behavior with one cheap real command in this checkout. A script that installs, clones, or starts a stack or a worker, also a `control-* drive` of the verify skill, waits for the tester before the merge";
const INTERPRETERS: [&str; 6] = ["bash", "sh", "env", "node", "python", "python3"];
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
    let own = cell.get("verify").and_then(Value::as_str).filter(|verify| !tester && is_control_drive(verify)).map(drive_proof);
    let own = own.as_deref();
    let checks = match planned {
        Ok(report) => block_text(&report, tester, unmapped, drafted.is_some(), own),
        Err(refusal) => unplanned(&format!("none could be made ({})", one_line(&refusal.message)), "this gap", tester, own),
    };
    match &drafted {
        Some((preview, draft)) => {
            let code = files_of(cell).iter().any(|file| is_code_path(file));
            format!("{}\n{checks}", behaviors_text(tree, code, draft, preview))
        }
        None => checks,
    }
}

fn behaviors_text(tree: &Path, code: bool, draft: &Draft, preview: &Preview) -> String {
    let mut lines = vec!["Prove these behaviors:".to_string()];
    let mut offered = false;
    for wanted in &draft.proposal.behaviors {
        let id = wanted.id.to_string();
        let mapped = preview.behavior(&id);
        let entry = mapped.and_then(|b| b.line.clone()).or_else(|| wanted.line.clone());
        let risk = mapped.and_then(|b| b.risk).or(wanted.risk).map(|risk| match risk {
            Risk::Low => "low",
            Risk::Medium => "medium",
            Risk::High => "high",
        });
        lines.push(format!("- {}/{id} — entry: {}; risk: {}", draft.page, entry.as_deref().map_or_else(|| "unknown".to_string(), one_line), risk.unwrap_or("unknown")));
        let criteria = mapped.map_or(&wanted.criteria, |b| &b.criteria);
        lines.extend(criteria.iter().map(|c| format!("  - criterion: {}", one_line(c))));
        let entries = mapped.map_or(&wanted.entry_points, |b| &b.entry_points);
        let points: Vec<String> = entries.iter().map(|entry| one_line(&entry.label())).collect();
        if !points.is_empty() {
            lines.push(format!("  - entry points: {}", points.join(", ")));
            if code {
                let asked: Vec<(&str, Option<&str>)> = entries.iter().map(|entry| (entry.file.as_str(), entry.symbol.as_deref())).collect();
                lines.extend(offers(tree, &asked, &mut offered));
            }
        }
        let unknown = preview.unknown(wanted);
        if !unknown.is_empty() {
            lines.push(format!("  - unknown: {}", unknown.join(", ")));
        }
    }
    lines.join("\n")
}

fn offers(tree: &Path, entries: &[(&str, Option<&str>)], offered: &mut bool) -> Vec<String> {
    let mut lines = nav::offers(tree, entries);
    if *offered {
        for line in &mut lines {
            *line = line.replacen(nav::OFFER, "", 1);
        }
    }
    *offered |= !lines.is_empty();
    lines
}

fn is_control_drive(verify: &str) -> bool {
    let mut words = verify.split_whitespace().skip_while(|word| word.contains('=') || INTERPRETERS.contains(word));
    let script = words.next().and_then(|path| path.rsplit('/').next());
    script.is_some_and(|name| name.starts_with("control-")) && words.next() == Some("drive")
}

fn drive_proof(verify: &str) -> String {
    format!("The verify command of this cell is its approved proof: run `{}` here. Every other script that installs, clones, or starts a stack or a worker, also every other `control-* drive` of the verify skill, waits for the tester before the merge", one_line(verify.trim()))
}

fn unplanned(cause: &str, gap: &str, tester: bool, own: Option<&str>) -> String {
    let proof = if tester {
        format!("{TESTER_DRIVES} and")
    } else {
        format!("{};", own.unwrap_or(CHEAP_PROOF))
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

fn block_text(report: &Report, tester: bool, unmapped: bool, drafted: bool, own: Option<&str>) -> String {
    let mut entries: Vec<(&str, String)> = report.planned.iter().map(|item| (RUN_TITLE, run_line(item))).collect();
    entries.extend(report.deferred.iter().filter_map(left_line).map(|line| (LEFT_TITLE, line)));
    let no_data = unmapped
        && entries.is_empty()
        && !report.map.gaps.iter().any(|g| g.kind == GapKind::PageInvalid);
    if no_data && !drafted && matches!(report.map.state, MapState::Missing) {
        return unplanned("the project has no feature map data", "the gap `map_missing`", tester, own);
    }
    let (later, first): (Vec<&Gap>, Vec<&Gap>) = report.map.gaps.iter().partition(|g| advice(g));
    entries.extend(first.into_iter().chain(later).map(|gap| (GAP_TITLE, gap_line(gap))));
    let mut lines = vec![format!("Verification plan, stage {}, for the files of this cell:", report.stage)];
    if let Some(proof) = own {
        lines.push(format!("{proof}."));
    } else if no_data {
        lines.push(format!("{}.", if tester { TESTER_DRIVES } else { CHEAP_PROOF }));
    }
    if !no_data && entries.is_empty() {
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
