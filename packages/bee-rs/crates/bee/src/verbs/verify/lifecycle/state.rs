use super::super::judge::can_give_pass;
use super::super::map::{any_match, Behavior, Block, Body, CheckStage};
use super::super::plan::Pages;
use super::super::snapshot::Snapshotter;
use crate::verbs::verdict::{git, History, PAGE_DIR, RUN_DIR};
use serde::Serialize;
use serde_json::Value;
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum State {
    Discovered,
    Mapped,
    Verifiable,
    Verified,
    Stale,
    Deprecated,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct BehaviorState {
    pub(crate) feature: String,
    pub(crate) behavior: String,
    pub(crate) state: State,
    pub(crate) reasons: Vec<String>,
    pub(crate) evidence: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct Baseline {
    pub(crate) commit: Option<String>,
    pub(crate) source: Option<&'static str>,
    pub(crate) limit: Option<String>,
}

fn said(root: &Path, args: &[&str]) -> Option<String> {
    git(root, History::AsShown, args).map(|out| String::from_utf8_lossy(&out).into_owned())
}

fn records(store: &Path) -> Vec<Value> {
    let runs = std::fs::read_dir(store.join(".bee").join(RUN_DIR)).into_iter().flatten().flatten();
    let mut names: Vec<String> = runs.filter_map(|run| run.file_name().into_string().ok()).collect();
    names.sort_unstable_by(|a, b| b.cmp(a));
    names
        .into_iter()
        .filter_map(|run| serde_json::from_slice::<Value>(&std::fs::read(store.join(".bee").join(RUN_DIR).join(run).join("record.json")).ok()?).ok())
        .filter(|r| r["schema"] == super::super::SCHEMA && matches!(r["stage"].as_str(), Some("affected" | "full")))
        .collect()
}

fn passed(record: &Value) -> bool {
    matches!(record["conclusion"].as_str(), Some("local_pass" | "verified"))
}

fn added_in(root: &Path) -> BTreeMap<String, String> {
    let log = said(root, &["log", "--diff-filter=A", "--name-only", "--relative", "--format=commit %H", "--", PAGE_DIR]).unwrap_or_default();
    let mut out = BTreeMap::new();
    let mut commit = "";
    for line in log.lines() {
        if let Some(sha) = line.strip_prefix("commit ") {
            commit = sha;
        } else if let Some(name) = line.strip_prefix(PAGE_DIR).and_then(|l| l.strip_prefix('/')).and_then(|l| l.strip_suffix(".md")) {
            out.entry(name.to_string()).or_insert_with(|| commit.to_string());
        }
    }
    out
}

fn can_pass(behavior: &Behavior) -> bool {
    behavior.checks.iter().any(|check| !check.run.is_empty() && check.cost.is_some() && can_give_pass(Some(check.method), &check.expect))
}

pub(crate) fn deprecated(behavior: &Behavior) -> bool {
    behavior.criteria.iter().any(|c| c.trim_start().starts_with("deprecated:"))
}

struct Judge<'a> {
    files: &'a BTreeSet<String>,
    newest: Option<&'a Value>,
    records: &'a [Value],
    snapshot: &'a dyn Fn() -> Option<String>,
}

impl Judge<'_> {
    fn present(&self, record: &Value) -> bool {
        record["snapshot"].as_str().is_some_and(|was| (self.snapshot)().is_some_and(|now| now == was))
    }

    fn covered(&self, feature: &str, behavior: &Behavior, record: &Value) -> bool {
        let items: Vec<&Value> = record["planned"].as_array().into_iter().flatten().filter(|i| i["feature"] == feature && i["behavior"] == behavior.id.as_str()).collect();
        let wanted: Vec<&str> = behavior.checks.iter().filter(|c| c.stage == CheckStage::Affected).map(|c| c.id.as_str()).collect();
        !wanted.is_empty()
            && wanted.iter().all(|check| items.iter().any(|i| i["check"] == *check && i["state"] == "passed"))
            && items.iter().all(|i| i["state"] == "passed")
            && self.present(record)
    }

    fn state(&self, feature: &str, block: &Block, behavior: &Behavior, changed: Option<&BTreeSet<String>>) -> (State, Vec<String>, Vec<String>) {
        if deprecated(behavior) {
            return (State::Deprecated, Vec::new(), Vec::new());
        }
        let paths = block.paths_of(behavior);
        let mut reasons: Vec<String> = paths
            .iter()
            .filter(|p| !self.files.iter().any(|f| p.matches(f)))
            .map(|p| format!("path {} matches no file", p.text))
            .collect();
        let touched = changed.and_then(|changed| changed.iter().find(|f| any_match(paths, f)));
        if let Some(file) = touched
            && !self.records.iter().any(|r| passed(r) && self.covered(feature, behavior, r))
        {
            reasons.push(format!("{file} changed after the baseline and no passed record covers it"));
        }
        if !reasons.is_empty() {
            return (State::Stale, reasons, Vec::new());
        }
        let missing: Vec<&str> = [("line", behavior.line.is_none()), ("criteria", behavior.criteria.is_empty()), ("paths", paths.is_empty())]
            .into_iter()
            .filter_map(|(name, gone)| gone.then_some(name))
            .collect();
        if !missing.is_empty() {
            return (State::Discovered, vec![format!("no {}", missing.join(", "))], Vec::new());
        }
        if !can_pass(behavior) {
            return (State::Mapped, vec!["no check with a run, an expectation that can pass and a cost".to_string()], Vec::new());
        }
        match self.newest.filter(|r| self.covered(feature, behavior, r)) {
            Some(record) => (State::Verified, Vec::new(), record["run_id"].as_str().map(str::to_string).into_iter().collect()),
            None => (State::Verifiable, vec!["no passed result for the present snapshot".to_string()], Vec::new()),
        }
    }
}

pub(crate) fn states(root: &Path, store: &Path, pages: &Pages, files: &BTreeSet<String>, base: Option<&str>) -> (Baseline, Vec<BehaviorState>) {
    let records = records(store);
    let now = OnceCell::new();
    let snapshot = || now.get_or_init(|| Snapshotter::default().take(root).ok()).clone();
    let judge = Judge { files, newest: records.first(), records: &records, snapshot: &snapshot };
    let mut baseline = Baseline::default();
    let shallow = said(root, &["rev-parse", "--is-shallow-repository"]);
    let ancestor = |commit: &str| git(root, History::AsShown, &["merge-base", "--is-ancestor", commit, "HEAD"]).is_some();
    let mut since: BTreeMap<String, String> = BTreeMap::new();
    match shallow.as_deref().map(str::trim) {
        None => baseline.limit = Some("there is no git here, so no behavior is called unchanged".to_string()),
        Some("true") => baseline.limit = Some("the clone is shallow, so no behavior is called unchanged".to_string()),
        Some(_) => {
            let given = base.and_then(|rev| said(root, &["rev-parse", "--verify", "-q", &format!("{rev}^{{commit}}")])).map(|s| s.trim().to_string());
            let recorded = || records.iter().filter(|r| passed(r)).filter_map(|r| r["commit"].as_str()).find(|c| ancestor(c)).map(str::to_string);
            if let Some(commit) = given {
                baseline = Baseline { commit: Some(commit), source: Some("base"), limit: None };
            } else if let Some(commit) = recorded() {
                baseline = Baseline { commit: Some(commit), source: Some("record"), limit: None };
            } else {
                since = added_in(root);
                baseline.source = Some("page");
                if pages.keys().any(|name| !since.contains_key(name)) {
                    baseline.limit = Some("a page is not committed, so its behaviors are not called unchanged".to_string());
                }
            }
        }
    }
    let mut diffs: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut out = Vec::new();
    for (feature, page) in pages {
        let Body::Block(block) = &page.body else { continue };
        let from = baseline.commit.clone().or_else(|| since.get(feature).cloned());
        let changed = from.map(|from| {
            diffs
                .entry(from.clone())
                .or_insert_with(|| {
                    let diff = said(root, &["diff", "--name-only", "--no-renames", "--relative", &from, "--"]).unwrap_or_default();
                    diff.lines().map(str::to_string).collect()
                })
                .clone()
        });
        for behavior in &block.behaviors {
            let (state, reasons, evidence) = judge.state(feature, block, behavior, changed.as_ref());
            out.push(BehaviorState { feature: feature.clone(), behavior: behavior.id.clone(), state, reasons, evidence });
        }
    }
    (baseline, out)
}
