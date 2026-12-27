use super::config::{Budget, Stage};
use super::map::Risk;
use super::plan::{Evidence, Fault, Item};
use crate::verbs::verdict::{digest, RUN_DIR};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};

const POLICY: &str = "bee-verify-policy/1";
const RECORD: &str = "record.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Ran {
    Quick,
    Wider,
}

impl Ran {
    pub(super) fn of(stage: Stage) -> Ran {
        match stage {
            Stage::Quick => Ran::Quick,
            Stage::Affected | Stage::Full => Ran::Wider,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct Stored {
    pub(super) path: String,
    pub(super) sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct Passed {
    pub(super) key: String,
    pub(super) ran: Ran,
    pub(super) run_id: String,
    pub(super) evidence: Vec<Stored>,
}

impl Passed {
    pub(super) fn new(key: String, stage: Stage, run_id: &str, evidence: &[Evidence]) -> Passed {
        let evidence = evidence.iter().map(|e| Stored { path: e.path.clone(), sha256: e.sha256.clone() }).collect();
        Passed { key, ran: Ran::of(stage), run_id: run_id.to_string(), evidence }
    }

    pub(super) fn items(&self) -> Vec<Evidence> {
        self.evidence.iter().map(|e| Evidence { path: e.path.clone(), sha256: e.sha256.clone() }).collect()
    }
}

pub(super) fn key(snapshot: &str, budget: &Budget, identity: &str) -> String {
    digest(format!("{POLICY}\0{}\0{}\0{}\0{snapshot}\0{identity}", crate::version::BEE_VERSION, budget.quick_secs, budget.affected_secs).as_bytes())
}

pub(super) fn identity(item: &Item) -> String {
    let spec = &item.spec;
    format!(
        "{:?}\0{}\0{}\0{:?}\0{}\0{:?}\0{:?}\0{:?}\0{:?}\0{:?}",
        item.feature, item.behavior, item.check, item.method, item.run, spec.expect, spec.timeout_secs, spec.ready, item.cost.secs, item.cost.starts
    )
}

pub(super) fn plain_check(check: &str) -> &str {
    check.split_once('@').map_or(check, |(plain, _)| plain)
}

pub(crate) fn duty_identity(item: &Item) -> String {
    let mut plain = item.clone();
    plain.check = plain_check(&item.check).to_string();
    digest(identity(&plain).as_bytes())
}

pub(super) fn run_dir(store: &Path, run_id: &str) -> PathBuf {
    store.join(".bee").join(RUN_DIR).join(run_id)
}

fn intact(store: &Path, passed: &Passed) -> bool {
    !passed.evidence.is_empty() && passed.evidence.iter().all(|e| std::fs::read(store.join(&e.path)).is_ok_and(|bytes| digest(&bytes) == e.sha256))
}

pub(super) struct Past(Vec<Passed>);

impl Past {
    pub(super) fn none() -> Past {
        Past(Vec::new())
    }

    pub(super) fn read(store: &Path) -> Past {
        let runs = std::fs::read_dir(store.join(".bee").join(RUN_DIR)).into_iter().flatten().flatten();
        let mut names: Vec<String> = runs.filter_map(|entry| entry.file_name().into_string().ok()).collect();
        names.sort_unstable_by(|a, b| b.cmp(a));
        let found = names.iter().filter_map(|name| {
            let raw = std::fs::read(run_dir(store, name).join(RECORD)).ok()?;
            let mut record: Value = crate::verbs::verdict::value(&raw).ok()?;
            (record["schema"] == super::SCHEMA).then(|| serde_json::from_value::<Vec<Passed>>(record["proofs"].take()).ok())?
        });
        Past(found.flatten().collect())
    }

    pub(super) fn find(&self, store: &Path, key: &str, item: &Item, stage: Stage) -> Option<&Passed> {
        let wider_only = item.spec.risk == Some(Risk::High) && Ran::of(stage) == Ran::Wider;
        self.0.iter().find(|p| p.key == key && !(wider_only && p.ran == Ran::Quick) && intact(store, p))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Outcome {
    Passed,
    Failed,
}

pub(crate) fn self_approved(record: &Value) -> bool {
    let accepted = |why: &str| why.starts_with("map_change_accepted:");
    !record["map_approval"].is_null() || record["reasons"].as_array().into_iter().flatten().filter_map(Value::as_str).any(accepted)
}

pub(crate) fn conclusion_of(record: &Value) -> Option<&str> {
    match record["conclusion"].as_str() {
        Some("local_pass" | "verified") if self_approved(record) => Some("unverified"),
        stored => stored,
    }
}

pub(crate) struct Seen {
    pub(crate) feature: Option<String>,
    pub(crate) behavior: String,
    pub(crate) check: String,
    pub(crate) outcome: Outcome,
    pub(crate) identity: Option<String>,
    pub(crate) base: Option<String>,
}

fn kept(store: &Path, evidence: &Value) -> bool {
    let stored = serde_json::from_value::<Vec<Stored>>(evidence.clone()).unwrap_or_default();
    !stored.is_empty() && stored.iter().all(|e| std::fs::read(store.join(&e.path)).is_ok_and(|bytes| digest(&bytes) == e.sha256))
}

fn seen(store: &Path, item: &Value, reclaimed: bool, base: &Value) -> Option<Seen> {
    let outcome = match item["state"].as_str()? {
        "failed" if item["reason"] != Fault::CaseFailed.word() => Outcome::Failed,
        "passed" if reclaimed && kept(store, &item["evidence"]) => Outcome::Passed,
        _ => return None,
    };
    Some(Seen { feature: item["feature"].as_str().map(str::to_string), behavior: item["behavior"].as_str()?.to_string(), check: item["check"].as_str()?.to_string(), outcome, identity: item["identity"].as_str().map(str::to_string), base: base.as_str().map(str::to_string) })
}

fn wider_records(store: &Path, commit: &str) -> Vec<Value> {
    let runs = std::fs::read_dir(store.join(".bee").join(RUN_DIR)).into_iter().flatten().flatten();
    let records = runs.filter_map(|run| crate::verbs::verdict::value(&std::fs::read(run.path().join(RECORD)).ok()?).ok());
    records.filter(|r| r["schema"] == super::SCHEMA && (r["stage"] == Stage::Affected.word() || r["stage"] == Stage::Full.word()) && r["commit"] == commit).collect()
}

pub(crate) fn commit_outcomes(store: &Path, commit: &str) -> Vec<Seen> {
    let mut out = Vec::new();
    for record in wider_records(store, commit) {
        let reclaimed = record["stage"] == Stage::Affected.word() && record["resources"]["not_reclaimed"] != true;
        out.extend(record["planned"].as_array().into_iter().flatten().filter_map(|item| seen(store, item, reclaimed, &record["base"])));
        if record["tests"]["state"] == "red" {
            out.push(Seen { feature: None, behavior: "tests".to_string(), check: "tests".to_string(), outcome: Outcome::Failed, identity: None, base: None });
        }
    }
    out
}

pub(super) fn write(store: &Path, run_id: &str, report: &super::Report, proofs: &[Passed]) -> Result<(), String> {
    let mut value = serde_json::to_value(report).map_err(|e| e.to_string())?;
    for (row, item) in value["planned"].as_array_mut().into_iter().flatten().zip(&report.planned) {
        row["identity"] = Value::String(duty_identity(item));
    }
    value["proofs"] = serde_json::to_value(proofs).map_err(|e| e.to_string())?;
    let content = format!("{}\n", crate::jsjson::stringify_pretty(&value));
    crate::fsutil::write_text_atomic(&run_dir(store, run_id).join(RECORD), &content).map_err(|e| format!("cannot write {RECORD}: {e}"))
}
