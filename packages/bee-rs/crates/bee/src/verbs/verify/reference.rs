use super::map::{any_match, Body};
use super::plan::{Defer, Gap, GapKind, Hit, Item, Reference, State, Why};
use super::{assemble, config_of, At, Checkout, Knowledge, Report, Stage, Tree};
use serde::Serialize;
use std::collections::BTreeSet;
use std::path::Path;

const OVER_AFFECTED: &str = "over_affected_budget";

#[derive(Debug, Serialize)]
pub(crate) struct Asked {
    pub(crate) declarations: usize,
    pub(crate) elapsed_ms: u64,
}

#[cfg(not(unix))]
pub(super) fn add(_: &Path, _: &mut Report, _: bool) {}

#[cfg(unix)]
pub(super) fn add(root: &Path, report: &mut Report, accepted: bool) {
    use crate::verbs::nav::{impact, Candidate};

    let commit = report.commit.clone().filter(|_| matches!(report.kind, Stage::Affected | Stage::Full));
    let candidate = Candidate { project: root, base: report.base.as_deref(), commit: commit.as_deref(), files: &report.files };
    let Some(found) = impact(&candidate) else { return };
    report.references = Some(Asked { declarations: found.declarations, elapsed_ms: found.elapsed_ms });
    let gap = |behavior: Option<(&str, &str)>, detail: String| {
        Gap::new(GapKind::ReferenceCoverage, behavior.map(|b| b.0), behavior.map(|b| b.1), detail)
    };
    report.map.gaps.extend(found.gaps.iter().map(|(file, detail)| {
        let gap = gap(None, detail.clone());
        match file {
            Some(file) => gap.on(file),
            None => gap,
        }
    }));
    let used: Vec<String> = found.uses.iter().map(|u| u.file.clone()).collect::<BTreeSet<_>>().into_iter().collect();
    let Ok(config) = config_of(root) else { return };
    if used.is_empty() {
        return;
    }
    let checkout = Checkout { root };
    let at = At { tree: commit.map_or(Tree::Worktree, Tree::Commit), base: report.base.as_deref(), drafted: None };
    let knows = if accepted { Knowledge::DecisionsAndApproval } else { Knowledge::Decisions };
    let wider = assemble(&checkout, &at, report.kind, &used, &config, knows);
    let held: BTreeSet<(String, String)> = {
        let items = report.planned.iter().chain(&report.deferred);
        let named = items.filter_map(|item| Some((item.feature.clone()?, item.behavior.clone())));
        named.chain(report.map.gaps.iter().filter_map(|g| Some((g.feature.clone()?, g.behavior.clone()?)))).collect()
    };
    let items: Vec<Item> = wider.planned.planned.into_iter().chain(wider.planned.deferred).collect();
    let mut added: Vec<Item> = Vec::new();
    for (feature, page) in &wider.candidate {
        let Body::Block(block) = &page.body else { continue };
        for behavior in &block.behaviors {
            let key = (feature.clone(), behavior.id.clone());
            if held.contains(&key) || wider.planned.ended.contains(&key) {
                continue;
            }
            let paths = block.paths_of(behavior);
            let Some(first) = found.uses.iter().find(|u| any_match(paths, &u.file)) else { continue };
            let why = Why {
                hit: Hit::Reference,
                file: Some(first.file.clone()),
                packages: Vec::new(),
                reference: Some(Reference {
                    source: first.source.clone(),
                    location: format!("{}:{}", first.file, first.line),
                    coverage: first.coverage.clone(),
                }),
            };
            let before = added.len();
            added.extend(
                items
                    .iter()
                    .filter(|item| item.feature.as_ref() == Some(feature) && item.behavior == behavior.id)
                    .map(|item| Item { why: why.clone(), ..item.clone() }),
            );
            if added.len() == before {
                let detail = format!("the behavior has no check; hit {}", why.text());
                report.map.gaps.push(gap(Some((feature, &behavior.id)), detail));
            }
        }
    }
    place(report, added);
}

#[cfg(unix)]
fn place(report: &mut Report, added: Vec<Item>) {
    let mut runs: BTreeSet<String> = report.planned.iter().map(|item| item.run.clone()).collect();
    let mut spent: u64 = {
        let mut counted = BTreeSet::new();
        report.planned.iter().filter(|item| counted.insert(item.run.as_str())).filter_map(|item| item.cost.secs).sum()
    };
    for mut item in added {
        if report.kind == Stage::Quick
            && item.state == State::Planned
            && !runs.contains(&item.run)
            && spent.saturating_add(item.cost.secs.unwrap_or(0)) > report.policy.quick_secs
        {
            item.state = State::Deferred(Defer::OverBudget);
        }
        if matches!(item.state, State::Deferred(_)) {
            report.deferred.push(item);
            continue;
        }
        if runs.insert(item.run.clone()) {
            spent = spent.saturating_add(item.cost.secs.unwrap_or(0));
        }
        report.planned.push(item);
    }
    report.cost.planned_secs = spent;
    if report.kind == Stage::Affected && spent > report.policy.affected_secs {
        report.reasons.retain(|reason| !reason.starts_with(OVER_AFFECTED));
        report.reasons.push(format!("{OVER_AFFECTED}: the planned checks take {spent}s, the budget is {}s", report.policy.affected_secs));
    }
}
