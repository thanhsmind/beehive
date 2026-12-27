use super::decide::{self, CritResult, Outcome, RunState};
use super::fields as f;
use super::plan::{self, digest, Locked, Proof, Testing};
use super::policy::{Mode, Refusal, ACCEPTANCE_POLICY};
use super::request::{self, same_sha, Approval, Criterion, Decision, Evidence, Executor, Profile, Request, Scope};
use super::runner::{self, Commit, RUN_DIR};
use super::trusted::{self, Trusted};
use super::{evidence, review, scope, store, unclear, Decided};
use crate::roots::{resolve_store_root_worktree, RootsWt};
use crate::verbs::ci_group;
use crate::verbs::verify::{self, Gap, GapKind};
use chrono::{DateTime, Utc};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(super) const RUN_EXECUTOR: &str = "runner:bee-acceptance";
const CONTEXT_GATE: &str = "context";
const UAT_GATE: &str = "uat";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CaseOutcome {
    Pass,
    Fail,
    Skip,
    NotRun,
    Conflict,
}

impl CaseOutcome {
    fn parse(word: &str) -> Option<CaseOutcome> {
        Some(match word {
            "pass" => CaseOutcome::Pass,
            "fail" => CaseOutcome::Fail,
            "skip" => CaseOutcome::Skip,
            "not_run" => CaseOutcome::NotRun,
            "conflict" => CaseOutcome::Conflict,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            CaseOutcome::Pass => "pass",
            CaseOutcome::Fail => "fail",
            CaseOutcome::Skip => "skip",
            CaseOutcome::NotRun => "not_run",
            CaseOutcome::Conflict => "conflict",
        }
    }
}

pub(super) struct JourneyRun {
    id: String,
    exit_code: i64,
    timed_out: bool,
    unreadable: u64,
    limit_stopped: bool,
}

pub(super) struct CaseRun {
    case: String,
    journey_id: String,
    outcome: CaseOutcome,
    reported: BTreeSet<String>,
    lost_evidence: bool,
    has_evidence: bool,
    read_back: bool,
    unreset: bool,
    shown: Value,
}

pub(super) struct Record {
    pub environment: Value,
    pub started_at: Value,
    current_policy: bool,
    void: Vec<&'static str>,
    replaced: Vec<String>,
    journeys: Vec<JourneyRun>,
    cases: Vec<CaseRun>,
}

impl Record {
    fn parse(v: &Value) -> Option<Record> {
        let text = |row: &Value, key: &str| row.get(key).and_then(Value::as_str).map(str::to_string);
        let journeys = v
            .get("journeys")?
            .as_array()?
            .iter()
            .map(|j| {
                Some(JourneyRun {
                    id: text(j, "id")?,
                    exit_code: j.get(f::EXIT_CODE)?.as_i64()?,
                    timed_out: j.get("timed_out")?.as_bool()?,
                    unreadable: j.get("unreadable_lines").and_then(Value::as_u64).unwrap_or(0),
                    limit_stopped: j.get(f::LIMIT_STOPPED) == Some(&Value::Bool(true)),
                })
            })
            .collect::<Option<_>>()?;
        let lost: BTreeSet<&str> = v.get("dropped_evidence").and_then(Value::as_array).into_iter().flatten().filter_map(|d| d.get(f::CASE)?.as_str()).collect();
        let cases = v
            .get(f::CASES)?
            .as_array()?
            .iter()
            .map(|c| {
                let outcome = CaseOutcome::parse(c.get(f::OUTCOME)?.as_str()?)?;
                let mut shown = json!({(f::CASE): c.get(f::CASE)?, (f::OUTCOME): outcome.as_str()});
                for key in ["expected", "actual", "reproduce", f::EVIDENCE, f::READ_BACK] {
                    shown[key] = c.get(key).cloned().unwrap_or(Value::Null);
                }
                Some(CaseRun {
                    case: text(c, f::CASE)?,
                    journey_id: text(c, "journey_id").unwrap_or_default(),
                    outcome,
                    reported: c.get("reported").and_then(Value::as_array).into_iter().flatten().filter_map(|w| w.as_str().map(str::to_string)).collect(),
                    lost_evidence: c.get(f::CASE).and_then(Value::as_str).is_some_and(|name| lost.contains(name)),
                    has_evidence: c.get(f::EVIDENCE).and_then(Value::as_array).is_some_and(|kept| !kept.is_empty()),
                    read_back: c.get(f::READ_BACK).is_some_and(Value::is_object),
                    unreset: c.get(f::UNRESET) == Some(&Value::Bool(true)),
                    shown,
                })
            })
            .collect::<Option<_>>()?;
        let kept = |key: &str| v.get(key).cloned().unwrap_or(Value::Null);
        let current_policy = v.get(f::POLICY).and_then(Value::as_str) == Some(ACCEPTANCE_POLICY);
        let limited = v.get(f::LIMIT_HIT).is_some_and(Value::is_object).then_some(f::R_LIMIT_REACHED);
        let left = (v.get(f::NOT_RECLAIMED) == Some(&Value::Bool(true))).then_some(f::R_NOT_RECLAIMED);
        let void = limited.into_iter().chain(left).collect();
        let replaced = strings(&kept(f::HARNESS_REPLACED));
        Some(Record { environment: kept("environment"), started_at: kept("started_at"), current_policy, void, replaced, journeys, cases })
    }

    pub fn outcome(&self) -> &'static str {
        if self.cases.iter().any(|c| c.outcome == CaseOutcome::Fail && !c.unreset) {
            "fail"
        } else if self.void.is_empty() && self.cases.iter().all(|c| c.outcome == CaseOutcome::Pass && !c.lost_evidence && !c.unreset && c.has_evidence) && self.journeys.iter().all(|j| j.exit_code == 0 && !j.timed_out && j.unreadable == 0) {
            "pass"
        } else {
            "incomplete"
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) enum Broken {
    Missing,
    Changed,
}

impl Broken {
    fn reason(self) -> &'static str {
        match self {
            Broken::Missing => f::R_RECORD_MISSING,
            Broken::Changed => f::R_RECORD_CHANGED,
        }
    }
}

pub(super) struct Run {
    pub seq: u64,
    pub id: String,
    pub revision: String,
    pub tree: String,
    pub criteria_revision: u64,
    pub record: Result<Record, Broken>,
}

struct Submit {
    seq: u64,
    revision: String,
    at: Option<DateTime<Utc>>,
}

struct Revoke {
    seq: u64,
    tree: String,
}

fn time_of(row: &Value) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(row.get(f::AT)?.as_str()?).ok().map(|d| d.with_timezone(&Utc))
}

fn load_record(root: &Path, run_id: &str, expected: &str) -> Result<Record, Broken> {
    let bytes = std::fs::read(root.join(".bee").join(RUN_DIR).join(run_id).join("run.json")).map_err(|_| Broken::Missing)?;
    if digest(&bytes) != expected {
        return Err(Broken::Changed);
    }
    serde_json::from_slice::<Value>(&bytes).ok().as_ref().and_then(Record::parse).ok_or(Broken::Changed)
}

fn user_gate(root: &Path, feature: &str, gate: &str) -> Option<DateTime<Utc>> {
    let workflows = std::fs::read_dir(root.join(".bee").join("runtime").join("workflows")).ok()?;
    let record = workflows.flatten().filter_map(|dir| Some((dir.file_name(), unclear::object(&dir.path().join("state.json")).ok().flatten()?))).find_map(|(name, record)| {
        let own = record.get("id").and_then(Value::as_str) == name.to_str();
        let live = record.get("feature").and_then(Value::as_str) == Some(feature) && record.get("status").and_then(Value::as_str) != Some("closed");
        (own && live).then_some(record)
    })?;
    let entry = record.get("gates")?.get(gate)?;
    let by_user = entry.get("approved") == Some(&Value::Bool(true)) && entry.get(f::ACTOR).and_then(Value::as_str) == Some("user");
    by_user.then(|| time_of(entry)).flatten()
}

pub(super) struct Ledger<'a> {
    pub root: &'a Path,
    pub locked: Locked,
    pub runs: Vec<Run>,
    submits: Vec<Submit>,
    revokes: Vec<Revoke>,
}

impl<'a> Ledger<'a> {
    pub fn open(root: &'a Path, request_id: &str) -> Result<Option<Ledger<'a>>, Refusal> {
        let Some(locked) = plan::latest(root, request_id)? else {
            return match std::fs::read(root.join(".bee").join(store::EVENT_FILE)) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(Refusal::store(format!("cannot read .bee/{}: {e}; a person repairs or removes it", store::EVENT_FILE))),
                Err(_) | Ok(_) => Ok(None),
            };
        };
        let rows = |kind: &str| store::events(root, request_id, kind);
        let text = |row: &Value, key: &str| row.get(key).and_then(Value::as_str).map(str::to_string);
        let number = |row: &Value, key: &str| row.get(key).and_then(Value::as_u64);
        let broken = || Refusal::store(format!("a stored event of {request_id} in .bee/{} cannot be read", store::EVENT_FILE));
        let runs = rows("run")
            .iter()
            .map(|r| {
                let id = text(r, f::RUN_ID)?;
                let record = load_record(root, &id, &text(r, "run_sha256")?);
                Some(Run { seq: number(r, f::SEQ)?, revision: text(r, f::REVISION)?, tree: text(r, "tree")?, criteria_revision: number(r, f::CRITERIA_REVISION)?, id, record })
            })
            .map(|run| run.ok_or_else(broken))
            .collect::<Result<_, _>>()?;
        let submits = rows("submit")
            .iter()
            .map(|r| {
                let parts = number(r, f::SEQ).zip(text(r, f::REVISION)).filter(|_| text(r, "worker").is_some());
                parts.map(|(seq, revision)| Submit { seq, revision, at: time_of(r) }).ok_or_else(broken)
            })
            .collect::<Result<_, _>>()?;
        let revokes = rows("revoke")
            .iter()
            .map(|r| number(r, f::SEQ).zip(text(r, "tree")).map(|(seq, tree)| Revoke { seq, tree }).ok_or_else(broken))
            .collect::<Result<_, _>>()?;
        Ok(Some(Ledger { root, locked, runs, submits, revokes }))
    }

    pub fn request_id(&self) -> &str {
        self.locked.plan.request_id.as_str()
    }

    fn submit(&self) -> Option<&Submit> {
        self.submits.iter().max_by_key(|s| s.seq)
    }

    pub fn candidate(&self) -> Option<&str> {
        self.submit().map(|s| s.revision.as_str())
    }

    fn tree_of(&self, sha: &str) -> String {
        runner::rev_parse(self.root, &format!("{sha}^{{tree}}")).unwrap_or_else(|| sha.to_string())
    }

    pub fn latest_run_of(&self, sha: &str) -> Option<&Run> {
        self.runs.iter().filter(|r| r.revision == sha).max_by_key(|r| r.seq)
    }

    fn newest_run(&self, sha: &str) -> Option<&Run> {
        self.runs.iter().filter(|r| r.revision == sha && r.criteria_revision == self.locked.revision).max_by_key(|r| r.seq)
    }

    fn revoked_at(&self, tree: &str) -> Option<u64> {
        self.revokes.iter().filter(|r| r.tree == tree).map(|r| r.seq).max()
    }

    fn revoked(&self, sha: &str, tree: &str) -> bool {
        self.revoked_at(tree).is_some_and(|at| !self.runs.iter().any(|r| r.seq > at && r.revision == sha && r.criteria_revision == self.locked.revision))
    }

    fn criteria_unconfirmed(&self) -> bool {
        let Some(first_submit) = self.submits.iter().map(|s| s.seq).min() else { return false };
        let changed = store::events(self.root, self.request_id(), "plan")
            .iter()
            .scan(false, |based, r| {
                let adds_base = !*based && r.get("base").is_some_and(Value::is_string);
                *based |= adds_base;
                Some((r, adds_base))
            })
            .filter(|(r, adds_base)| r.get(f::CRITERIA_REVISION).and_then(Value::as_u64).is_some_and(|n| n > 1) && (*adds_base || r.get("widened") != Some(&Value::Bool(true))))
            .map(|(r, _)| r)
            .filter(|r| r.get(f::SEQ).and_then(Value::as_u64).is_some_and(|seq| seq > first_submit))
            .filter_map(time_of)
            .max();
        let Some(changed) = changed else { return false };
        let confirmed = self.locked.plan.feature.as_deref().and_then(|feature| user_gate(self.root, feature, CONTEXT_GATE));
        confirmed.is_none_or(|at| at <= changed)
    }

    fn uat_ref(&self) -> Option<String> {
        self.locked.plan.feature.as_deref().map(|feature| format!("gate:{UAT_GATE}:{feature}"))
    }

    fn uat_approved_at(&self, sha: &str) -> Option<DateTime<Utc>> {
        let submitted = self.submit().filter(|s| s.revision == sha)?.at?;
        let approved = user_gate(self.root, self.locked.plan.feature.as_deref()?, UAT_GATE)?;
        (approved > submitted).then_some(approved)
    }

    fn scope(&self, revision: Option<&str>) -> Scope {
        Scope { goal_id: Some(self.locked.plan.goal_id.clone()), task_id: Some(self.locked.plan.task_id.clone()), revision: revision.map(str::to_string) }
    }
}

#[derive(Clone, Copy)]
enum CaseSeen {
    Passed,
    Failed(&'static str),
    Missing(&'static str),
}

struct Judged {
    result: CritResult,
    more: BTreeSet<&'static str>,
    cases: Vec<Value>,
    seen: BTreeMap<String, CaseSeen>,
}

impl Judged {
    fn only(result: CritResult) -> Judged {
        Judged { result, more: BTreeSet::new(), cases: Vec::new(), seen: BTreeMap::new() }
    }

    fn reasons(&self) -> BTreeSet<&'static str> {
        let mut all = self.more.clone();
        all.extend(self.result.reason);
        all
    }
}

fn blank(c: &Criterion, outcome: Outcome, reason: &'static str, ev: Option<&Evidence>) -> Judged {
    let mut result = CritResult::blank(c, outcome, Some(reason));
    if let Some(ev) = ev {
        result.executor = ev.executor.as_str().to_string();
        result.evidence_ref = ev.evidence_ref.clone();
    }
    Judged::only(result)
}

fn from_run(ledger: &Ledger, c: &Criterion, ev: &Evidence, planned: &plan::Criterion, run: &Run) -> Judged {
    let same_build: Vec<&Run> = ledger.runs.iter().filter(|r| r.tree == run.tree && r.criteria_revision >= ledger.locked.history_from).collect();
    if let Some(broken) = same_build.iter().find_map(|r| r.record.as_ref().err()) {
        return blank(c, Outcome::Missing, broken.reason(), Some(ev));
    }
    let Ok(record) = run.record.as_ref() else { return blank(c, Outcome::Missing, f::R_RECORD_MISSING, Some(ev)) };

    let mut gaps: BTreeSet<&'static str> = BTreeSet::new();
    let mut failed = false;
    let mut shown = Vec::new();
    let mut seen: BTreeMap<String, CaseSeen> = BTreeMap::new();
    let mut ran_in: BTreeMap<&str, &str> = BTreeMap::new();
    let mut covering: BTreeSet<&str> = match &ledger.locked.plan.testing {
        Testing::Journeys { journeys, .. } => journeys.iter().filter(|j| j.covers.iter().any(|id| *id == c.id)).map(|j| j.id.as_str()).collect(),
        Testing::NotApplicable => BTreeSet::new(),
    };
    for name in planned.proof.cases() {
        let Some(case) = record.cases.iter().find(|x| x.case == name) else {
            gaps.insert(f::R_CASE_NOT_RUN);
            seen.insert(name.to_string(), CaseSeen::Missing(f::R_CASE_NOT_RUN));
            continue;
        };
        covering.insert(case.journey_id.as_str());
        ran_in.insert(name, case.journey_id.as_str());
        shown.push(case.shown.clone());
        let history: Vec<&CaseRun> = same_build.iter().filter_map(|r| r.record.as_ref().ok()).filter_map(|r| r.cases.iter().find(|x| x.case == name)).collect();
        let said = |word: &str| history.iter().filter(|x| x.reported.contains(word)).count();
        let spoke = history.iter().filter(|x| x.reported.contains("pass") || x.reported.contains("fail")).count();
        let mut mine: BTreeSet<&'static str> = BTreeSet::new();
        if case.unreset {
            mine.insert(f::R_STATE_NOT_RESET);
        } else if spoke > 1 && said("pass") > 0 && said("fail") > 0 {
            mine.insert(f::R_UNSTABLE);
        } else {
            match case.outcome {
                CaseOutcome::Pass | CaseOutcome::Skip | CaseOutcome::NotRun | CaseOutcome::Conflict if !record.void.is_empty() => {
                    mine.extend(&record.void);
                }
                CaseOutcome::Pass if !record.current_policy => {
                    mine.insert(f::R_POLICY_CHANGED);
                }
                CaseOutcome::Pass => {
                    if case.lost_evidence {
                        mine.insert(f::R_DANGLING_EVIDENCE);
                    }
                    if !case.has_evidence {
                        mine.insert(f::R_CASE_NO_EVIDENCE);
                    }
                    if planned.read_back && !case.read_back {
                        mine.insert(f::R_READ_BACK_MISSING);
                    }
                }
                CaseOutcome::Fail => {
                    failed = true;
                    seen.insert(name.to_string(), CaseSeen::Failed(f::R_CASE_FAILED));
                    continue;
                }
                CaseOutcome::Skip => {
                    mine.insert(f::R_CASE_SKIPPED);
                }
                CaseOutcome::NotRun => {
                    mine.insert(f::R_CASE_NOT_RUN);
                }
                CaseOutcome::Conflict => {
                    mine.insert(f::R_CONFLICTING);
                }
            }
        }
        seen.insert(name.to_string(), mine.first().map_or(CaseSeen::Passed, |reason| CaseSeen::Missing(reason)));
        gaps.extend(mine);
    }
    for journey in record.journeys.iter().filter(|j| covering.contains(j.id.as_str())) {
        let explained = record.cases.iter().any(|x| x.journey_id == journey.id && x.outcome == CaseOutcome::Fail);
        let mut broke = None;
        if journey.limit_stopped {
        } else if journey.timed_out {
            broke = Some(f::R_RUNNER_TIMEOUT);
        } else if journey.exit_code != 0 && !explained {
            broke = Some(f::R_RUNNER_ERROR);
        }
        if journey.unreadable > 0 {
            gaps.insert(f::R_RUNNER_ERROR);
            broke = broke.or(Some(f::R_RUNNER_ERROR));
        }
        let Some(broke) = broke else { continue };
        gaps.insert(broke);
        for (name, state) in seen.iter_mut() {
            if matches!(state, CaseSeen::Passed) && ran_in.get(name.as_str()) == Some(&journey.id.as_str()) {
                *state = CaseSeen::Missing(broke);
            }
        }
    }

    let (outcome, reason) = if failed {
        (Outcome::Fail, Some(f::R_CASE_FAILED))
    } else {
        match gaps.first() {
            Some(first) => (Outcome::Missing, Some(*first)),
            None => (Outcome::Pass, None),
        }
    };
    let mut result = CritResult::blank(c, outcome, reason);
    result.executor = ev.executor.as_str().to_string();
    result.evidence_ref = ev.evidence_ref.clone();
    result.observed_at = Some(super::now());
    if failed || gaps.contains(f::R_RUNNER_ERROR) || gaps.contains(f::R_RUNNER_TIMEOUT) {
        result.run_hint = RunState::Failed;
    }
    Judged { result, more: gaps, cases: shown, seen }
}

fn cited(ev: &Evidence) -> Option<(&str, &str)> {
    ev.evidence_ref.as_deref()?.strip_prefix(f::REF_RUN)?.split_once('@')
}

fn judge_cases(ledger: &Ledger, c: &Criterion, ev: Option<&Evidence>, planned: &plan::Criterion, target: Option<&str>) -> Judged {
    let Some(ev) = ev.filter(|e| e.evidence_ref.is_some()) else {
        if !c.required {
            return Judged::only(CritResult::blank(c, Outcome::NotApplicable, None));
        }
        let only_older = target.is_some_and(|sha| ledger.newest_run(sha).is_none() && ledger.runs.iter().any(|r| r.revision == sha));
        let reason = if only_older { f::R_WRONG_CRITERIA_REVISION } else { f::R_EVIDENCE_MISSING };
        return blank(c, Outcome::Missing, reason, ev);
    };
    if ev.executor == Executor::SelfReported {
        return blank(c, Outcome::Missing, f::R_SELF_REPORTED, Some(ev));
    }
    if !ev.evidence_ref.as_deref().is_some_and(|r| r.starts_with(f::REF_RUN)) {
        return blank(c, Outcome::Missing, f::R_WRONG_EVIDENCE_KIND, Some(ev));
    }
    if ev.executor.as_str() != RUN_EXECUTOR {
        return blank(c, Outcome::Missing, f::R_UNTRUSTED, Some(ev));
    }
    let Some((run_id, sha)) = cited(ev) else { return blank(c, Outcome::Missing, f::R_DANGLING_EVIDENCE, Some(ev)) };
    let Some(run) = ledger.runs.iter().find(|r| r.id == run_id) else { return blank(c, Outcome::Missing, f::R_RECORD_MISSING, Some(ev)) };
    if target.is_none_or(|t| !same_sha(&run.revision, t) || !same_sha(sha, t)) {
        return blank(c, Outcome::Stale, f::R_WRONG_REVISION, Some(ev));
    }
    if run.criteria_revision != ledger.locked.revision {
        return blank(c, Outcome::Stale, f::R_WRONG_CRITERIA_REVISION, Some(ev));
    }
    if ledger.newest_run(&run.revision).is_some_and(|newest| newest.id != run.id) {
        return blank(c, Outcome::Stale, f::R_STALE_RESULT, Some(ev));
    }
    from_run(ledger, c, ev, planned, run)
}

struct Assessed {
    verdict: Value,
    wrong_build: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ci {
    Read,
    Skip,
}

fn bases_of(locked: &Locked, trusted: &Trusted) -> Vec<String> {
    let mut bases: Vec<String> = locked.base.iter().cloned().collect();
    bases.extend(trusted.bases.iter().filter(|base| locked.base.as_ref() != Some(base)).cloned());
    bases
}

fn scope_check(ledger: &Ledger, target: Option<&str>, trusted: Option<&Trusted>) -> (Vec<String>, Option<&'static str>) {
    let locked = &ledger.locked;
    let Some(target) = target.filter(|_| !locked.plan.scope.is_empty()) else { return (Vec::new(), None) };
    let mut changed = BTreeSet::new();
    let mut unreadable = locked.base.is_none();
    for base in trusted.map_or_else(|| locked.base.iter().cloned().collect(), |trusted| bases_of(locked, trusted)) {
        match scope::changed_files(ledger.root, &base, target) {
            Some(files) => changed.extend(files),
            None => unreadable = true,
        }
    }
    let changed: Vec<String> = changed.into_iter().collect();
    let unplanned = scope::unplanned(&changed, &locked.plan.scope, &locked.plan.testing.harness_paths());
    let gap = if unreadable { Some(f::R_SCOPE_UNREADABLE) } else { (!unplanned.is_empty()).then_some(f::R_SCOPE_NOT_PLANNED) };
    (unplanned, gap)
}

fn entry_points(locked: &Locked, seen: BTreeMap<&String, &CaseSeen>) -> Vec<Value> {
    let mut rows = Vec::new();
    for item in &locked.plan.scope {
        let scope::Item::Feature { feature, entry_points, .. } = item else { continue };
        for entry in entry_points.iter() {
            let (state, cases, reason) = match &entry.proof {
                scope::EntryProof::OutOfScope(why) => ("skipped", Vec::new(), Some(why.clone())),
                scope::EntryProof::Cases(cases) => {
                    let each = || cases.iter().map(|case| seen.get(case).map_or(CaseSeen::Missing(f::R_CASE_NOT_RUN), |state| **state));
                    let failed = each().find_map(|state| match state {
                        CaseSeen::Failed(reason) => Some(("failed", reason)),
                        CaseSeen::Passed | CaseSeen::Missing(_) => None,
                    });
                    let missing = each().find_map(|state| match state {
                        CaseSeen::Missing(reason) => Some(("missing", reason)),
                        CaseSeen::Passed | CaseSeen::Failed(_) => None,
                    });
                    let (state, reason) = failed.or(missing).map_or(("passed", None), |(state, reason)| (state, Some(reason.to_string())));
                    (state, cases.iter().cloned().collect(), reason)
                }
            };
            rows.push(json!({
                "feature": feature.as_str(),
                (f::ENTRY_POINT): entry.id,
                "mapped": locked.mapped.contains(feature.as_str()),
                (f::STATE): state,
                (f::CASES): cases,
                (f::REASON): reason,
            }));
        }
    }
    rows
}

fn kept_as_recorded(root: &Path, entry: &Value) -> bool {
    let (Some(path), Some(sha256)) = (entry["path"].as_str(), entry["sha256"].as_str()) else { return false };
    std::fs::read(root.join(path)).is_ok_and(|bytes| digest(&bytes) == sha256)
}

fn lost_cases(root: &Path, row: &Value) -> BTreeSet<String> {
    let passed = row[f::CASES].as_array().into_iter().flatten().filter(|case| case[f::OUTCOME] == CaseOutcome::Pass.as_str());
    passed
        .filter(|case| {
            let read_back = Some(&case[f::READ_BACK]).filter(|entry| !entry.is_null());
            !case[f::EVIDENCE].as_array().into_iter().flatten().chain(read_back).all(|entry| kept_as_recorded(root, entry))
        })
        .filter_map(|case| case[f::CASE].as_str().map(str::to_string))
        .collect()
}

fn add_reason(holder: &mut Value, reason: &str) {
    let mut reasons: BTreeSet<String> = strings(&holder[f::REASONS]).into_iter().collect();
    reasons.insert(reason.to_string());
    holder[f::REASONS] = json!(reasons);
}

fn drop_lost_evidence(root: &Path, verdict: &mut Value) {
    let mut lost = BTreeSet::new();
    let mut required = false;
    for row in verdict[f::CRITERIA].as_array_mut().into_iter().flatten() {
        let gone = lost_cases(root, row);
        if gone.is_empty() {
            continue;
        }
        lost.extend(gone);
        required |= row[f::REQUIRED] == true;
        add_reason(row, f::R_DANGLING_EVIDENCE);
        if row[f::OUTCOME] == Outcome::Pass.as_str() {
            row[f::OUTCOME] = json!(Outcome::Missing.as_str());
            row[f::REASON] = json!(f::R_DANGLING_EVIDENCE);
        }
    }
    for entry in verdict[f::ENTRY_POINTS].as_array_mut().into_iter().flatten() {
        if entry[f::STATE] == "passed" && strings(&entry[f::CASES]).iter().any(|case| lost.contains(case)) {
            entry[f::STATE] = json!("missing");
            entry[f::REASON] = json!(f::R_DANGLING_EVIDENCE);
        }
    }
    if required {
        add_reason(verdict, f::R_DANGLING_EVIDENCE);
        if verdict[f::VERIFICATION] == decide::Verification::Verified.as_str() {
            verdict[f::VERIFICATION] = json!(decide::Verification::Unverified.as_str());
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DutyState {
    Cases,
    Passed,
    Failed,
    Missing,
}

impl DutyState {
    fn word(self) -> &'static str {
        match self {
            DutyState::Cases => "cases",
            DutyState::Passed => "passed",
            DutyState::Failed => "failed",
            DutyState::Missing => "missing",
        }
    }

    fn reason(self) -> Option<&'static str> {
        match self {
            DutyState::Cases | DutyState::Passed => None,
            DutyState::Failed => Some(f::R_DUTY_FAILED),
            DutyState::Missing => Some(f::R_DUTY_MISSING),
        }
    }
}

struct Duty {
    feature: Option<String>,
    behavior: String,
    check: String,
    state: DutyState,
}

impl Duty {
    fn name(&self) -> String {
        match &self.feature {
            Some(feature) => format!("{feature}/{}/{}", self.behavior, self.check),
            None => format!("required/{}", self.check),
        }
    }

    fn row(&self) -> Value {
        json!({(f::FEATURE): self.feature, (f::BEHAVIOR): self.behavior, (f::CHECK): self.check, (f::STATE): self.state.word(), (f::REASON): self.state.reason()})
    }
}

type DutyKey = (Option<String>, String, String);

fn key_of(item: &verify::Item) -> DutyKey {
    (item.feature.clone(), item.behavior.clone(), item.check.clone())
}

#[derive(Default)]
struct Held {
    items: Vec<verify::Item>,
    from: BTreeMap<String, BTreeSet<String>>,
    gaps: Vec<Gap>,
    unread: BTreeSet<String>,
    doubts: BTreeSet<String>,
}

impl Held {
    fn add(&mut self, store: &Path, base: &str, commit: &str, changed: &[String]) -> Result<(), String> {
        let found = verify::duties_at(store, Some(base), commit, changed)?;
        for item in &found.items {
            if found.from_base.contains(&key_of(item)) {
                self.from.entry(verify::duty_identity(item)).or_default().insert(base.to_string());
            }
        }
        verify::add_items(&mut self.items, found.items);
        self.unread.extend(found.unread);
        self.doubts.extend(found.doubts);
        for gap in found.gaps {
            if !self.gaps.contains(&gap) {
                self.gaps.push(gap);
            }
        }
        Ok(())
    }

    fn duties(&self, store: &Path, commit: &str, cased: &BTreeSet<(&str, &str)>) -> Vec<Duty> {
        duties_of(store, commit, &self.items, &self.from, cased)
    }
}

fn duties_of(store: &Path, commit: &str, items: &[verify::Item], from: &BTreeMap<String, BTreeSet<String>>, cased: &BTreeSet<(&str, &str)>) -> Vec<Duty> {
    let seen = verify::commit_outcomes(store, commit);
    let failed = |item: &verify::Item| {
        let identity = verify::duty_identity(item);
        seen.iter().any(|s| s.outcome == verify::Outcome::Failed && (s.identity.as_ref() == Some(&identity) || (s.feature == item.feature && s.behavior == item.behavior && s.check == item.check)))
    };
    let passed = |item: &verify::Item| {
        let identity = verify::duty_identity(item);
        let bases = from.get(&identity);
        let named = |s: &verify::Seen| s.feature == item.feature && s.behavior == item.behavior && s.check == item.check;
        seen.iter().filter(|s| s.outcome == verify::Outcome::Passed).any(|s| match &s.identity {
            Some(ran) => *ran == identity,
            None => named(s) && bases.is_none_or(|bases| s.base.as_ref().is_some_and(|base| bases.contains(base))),
        })
    };
    let mut duties: Vec<Duty> = items
        .iter()
        .map(|item| {
            let state = if failed(item) {
                DutyState::Failed
            } else if item.feature.as_deref().is_some_and(|feature| cased.contains(&(feature, item.behavior.as_str()))) {
                DutyState::Cases
            } else if passed(item) {
                DutyState::Passed
            } else {
                DutyState::Missing
            };
            Duty { feature: item.feature.clone(), behavior: item.behavior.clone(), check: item.check.clone(), state }
        })
        .collect();
    for other in seen.iter().filter(|s| s.outcome == verify::Outcome::Failed) {
        if !duties.iter().any(|d| d.feature == other.feature && d.behavior == other.behavior && d.check == other.check) {
            duties.push(Duty { feature: other.feature.clone(), behavior: other.behavior.clone(), check: other.check.clone(), state: DutyState::Failed });
        }
    }
    duties
}

struct MapHold {
    reasons: BTreeSet<&'static str>,
    duties: Vec<Duty>,
    gaps: Vec<Value>,
    doubts: BTreeSet<String>,
}

fn gap_row(gap: &Gap) -> Value {
    json!({(f::KIND): gap.kind.word(), (f::FEATURE): gap.feature, (f::BEHAVIOR): gap.behavior, (f::FILE): gap.file, (f::DETAIL): gap.detail})
}

fn map_hold(ledger: &Ledger, commit: &str, trusted: &Trusted) -> Option<MapHold> {
    let locked = &ledger.locked;
    let bases = bases_of(locked, trusted);
    if !verify::has_map(ledger.root, None, commit) && !bases.iter().any(|base| verify::has_map(ledger.root, Some(base), commit)) {
        return None;
    }
    let mut reasons: BTreeSet<&'static str> = BTreeSet::new();
    let mut broken: Vec<Value> = Vec::new();
    let mut held = Held::default();
    if locked.base.is_none() {
        reasons.insert(f::R_SCOPE_UNREADABLE);
    }
    for base in &bases {
        let Some(changed) = scope::changed_files(ledger.root, base, commit) else {
            if !scope::contained(ledger.root, base, commit) {
                held.unread.insert(format!("git cannot read the files that changed between {base} and {commit}"));
            }
            reasons.insert(f::R_SCOPE_UNREADABLE);
            continue;
        };
        if let Err(why) = held.add(ledger.root, base, commit, &changed) {
            let row = json!({(f::KIND): f::R_MAP_GAP, (f::DETAIL): why});
            if !broken.contains(&row) {
                broken.push(row);
            }
        }
    }
    let mut cased = BTreeSet::new();
    for item in &locked.plan.scope {
        if let scope::Item::Feature { feature, entry_points, .. } = item {
            let proven = entry_points.iter().filter(|e| matches!(e.proof, scope::EntryProof::Cases(_)));
            cased.extend(proven.map(|e| (feature.as_str(), e.id.as_str())));
        }
    }
    let duties = held.duties(ledger.root, commit, &cased);
    let scoped = |gap: &Gap| gap.kind == GapKind::Unmapped && gap.file.as_deref().is_some_and(|file| scope::planned(&locked.plan.scope, file));
    let mut gaps: Vec<Value> = held.gaps.iter().filter(|gap| gap.open && !scoped(gap)).map(gap_row).collect();
    gaps.extend(broken);
    if !held.unread.is_empty() {
        reasons.insert(f::R_COMMIT_UNREADABLE);
        gaps.extend(held.unread.iter().map(|why| json!({(f::KIND): f::R_COMMIT_UNREADABLE, (f::DETAIL): verify::way_out(why, &trusted.default_bases(), &bases)})));
    }
    reasons.extend(duties.iter().filter_map(|d| d.state.reason()));
    if gaps.iter().any(|gap| gap[f::KIND] != f::R_COMMIT_UNREADABLE) {
        reasons.insert(f::R_MAP_GAP);
    }
    Some(MapHold { reasons, duties, gaps, doubts: held.doubts })
}

fn hold_to_store(verdict: &mut Value, doubts: &BTreeSet<String>) {
    if doubts.is_empty() {
        return;
    }
    add_reason(verdict, f::R_STORE_UNREADABLE);
    lower_verified(verdict);
    let mut gaps = verdict[f::MAP_GAPS].as_array().cloned().unwrap_or_default();
    for why in doubts {
        let row = json!({(f::KIND): f::R_STORE_UNREADABLE, (f::DETAIL): why});
        if !gaps.contains(&row) {
            gaps.push(row);
        }
    }
    verdict[f::MAP_GAPS] = json!(gaps);
}

fn hold_to_map(ledger: &Ledger, verdict: &mut Value, gated: bool) {
    let Some(commit) = verdict[f::EXPECTED_REVISION].as_str().map(str::to_string) else { return };
    let trusted = trusted::of(ledger.root, &commit);
    if trusted.missing.is_some() {
        add_reason(verdict, f::R_TARGET_UNREADABLE);
        lower_verified(verdict);
    }
    let (unplanned, scope_gap) = scope_check(ledger, Some(&commit), Some(&trusted));
    if let Some(reason) = scope_gap {
        add_reason(verdict, reason);
        lower_verified(verdict);
        let mut files: BTreeSet<String> = strings(&verdict[f::UNPLANNED_FILES]).into_iter().collect();
        files.extend(unplanned);
        verdict[f::UNPLANNED_FILES] = json!(files);
    }
    let runs = ledger.runs.iter().filter(|run| run.revision == commit).map(|run| run.id.as_str());
    let mut doubts = unclear::of(ledger.root, ledger.locked.plan.feature.as_deref(), Some(&commit), runs);
    let Some(found) = map_hold(ledger, &commit, &trusted) else { return hold_to_store(verdict, &doubts) };
    doubts.extend(found.doubts.iter().cloned());
    let mut reasons: BTreeSet<String> = strings(&verdict[f::REASONS]).into_iter().collect();
    let newly_failed = found.reasons.contains(f::R_DUTY_FAILED) && !reasons.contains(f::R_DUTY_FAILED);
    reasons.extend(found.reasons.iter().map(|r| r.to_string()));
    verdict[f::REASONS] = json!(reasons);
    if newly_failed && !gated {
        verdict[f::VERIFICATION] = json!(decide::Verification::Rejected.as_str());
    } else if !found.reasons.is_empty() {
        lower_verified(verdict);
    }
    verdict[f::DUTIES] = json!(found.duties.iter().map(Duty::row).collect::<Vec<_>>());
    verdict[f::MAP_GAPS] = json!(found.gaps);
    if let Some(fields) = verdict.as_object_mut() {
        fields.remove(f::MAP_APPROVAL);
    }
    hold_to_store(verdict, &doubts);
}

fn lower_verified(verdict: &mut Value) {
    if verdict[f::VERIFICATION] == decide::Verification::Verified.as_str() {
        verdict[f::VERIFICATION] = json!(decide::Verification::Unverified.as_str());
    }
}

pub(crate) fn open_duties(store: &Path, base: &str, commit: &str) -> Vec<String> {
    if !verify::has_map(store, Some(base), commit) {
        return Vec::new();
    }
    let unread = |why: String| vec![format!("{}: {why}", f::R_COMMIT_UNREADABLE)];
    let Some(changed) = scope::changed_files(store, base, commit) else {
        return if scope::contained(store, base, commit) { Vec::new() } else { unread(format!("git cannot read the files that changed between {base} and {commit}")) };
    };
    let mut held = Held::default();
    if let Err(why) = held.add(store, base, commit, &changed) {
        return vec![why];
    }
    let duties = held.duties(store, commit, &BTreeSet::new());
    let open = duties.iter().filter(|d| d.state.reason().is_some()).map(Duty::name);
    open.chain(held.unread.iter().flat_map(|why| unread(why.clone()))).collect()
}

fn assess(ledger: &Ledger, files: &Path, req: &Request, asked_revision: Option<&Value>, ci: Ci) -> Assessed {
    let locked = &ledger.locked;
    let target = req.expected_revision.as_deref();
    let candidate = ledger.candidate();
    let superseded = matches!((target, candidate), (Some(t), Some(c)) if !same_sha(t, c));

    let mut gate: Vec<&'static str> = Vec::new();
    if req.project != locked.plan.project || req.goal_id.as_deref() != Some(&locked.plan.goal_id) || req.task_id.as_deref() != Some(&locked.plan.task_id) {
        gate.push(f::R_IDENTITY_MISMATCH);
    }
    if candidate.is_none() {
        gate.push(f::R_NO_CANDIDATE);
    } else if target.is_none() {
        gate.push(f::R_NO_EXPECTED_REVISION);
    } else if superseded {
        gate.push(f::R_SUPERSEDED);
    }
    if asked_revision.is_some_and(|v| v.as_u64() != Some(locked.revision)) {
        gate.push(f::R_WRONG_CRITERIA_REVISION);
    }
    if ledger.criteria_unconfirmed() {
        gate.push(f::R_CRITERIA_UNCONFIRMED);
    }
    if target.is_some_and(|sha| ledger.revoked(sha, &ledger.tree_of(sha))) {
        gate.push(f::R_REVOKED);
    }

    let ctx = evidence::Ctx { root: files, expected: target };
    let reviews = review::ReviewStore::read(files);
    let open_p1 = reviews.cell_has_open_p1(req.task_id.as_deref());
    let judged: Vec<(&plan::Criterion, Judged)> = locked
        .plan
        .criteria
        .iter()
        .map(|planned| {
            let kind = match planned.proof {
                Proof::Cases(_) => "",
                Proof::Artifact(_) => "artifact",
            };
            let c = Criterion { id: planned.id.clone(), text: planned.text.clone(), required: planned.required, scope: Vec::new(), evidence_kind: kind.to_string() };
            let ev = req.evidence.iter().find(|e| e.criterion_id == c.id);
            let mut judged = if planned.proof.cases().is_empty() {
                let mut result = evidence::resolve(&ctx, &c, ev);
                if ev.is_none() && !c.required {
                    result.outcome = Outcome::NotApplicable;
                    result.reason = None;
                }
                Judged::only(result)
            } else {
                judge_cases(ledger, &c, ev, planned, target)
            };
            if open_p1 || reviews.ref_has_open_p1(ev.and_then(|e| e.evidence_ref.as_deref())) {
                judged.result.outcome = Outcome::Fail;
                judged.result.reason = Some(f::R_OPEN_P1);
                judged.seen = planned.proof.cases().into_iter().map(|case| (case.to_string(), CaseSeen::Failed(f::R_OPEN_P1))).collect();
            }
            let unseen = judged.result.reason.unwrap_or(f::R_EVIDENCE_MISSING);
            for case in planned.proof.cases() {
                judged.seen.entry(case.to_string()).or_insert(CaseSeen::Missing(unseen));
            }
            (planned, judged)
        })
        .collect();

    let ci_read = locked.plan.ci.as_ref().filter(|block| block.required && ci == Ci::Read && !superseded).zip(target);
    let ci_checks = ci_read.and_then(|(block, sha)| ci_group::check_sha(files, sha, &block.checks).ok());
    let ci = ci_read.and_then(|(block, _)| evidence::ci_block(&ctx, block));
    let mut results: Vec<CritResult> = judged.iter().map(|(_, j)| j.result.clone()).collect();
    results.extend(ci);
    let (unplanned, scope_gap) = scope_check(ledger, target.filter(|_| candidate.is_some()), None);
    results.extend(scope_gap.map(|reason| {
        let row = Criterion { id: f::SCOPE.to_string(), text: String::new(), required: true, scope: Vec::new(), evidence_kind: String::new() };
        CritResult::blank(&row, Outcome::Missing, Some(reason))
    }));

    let approval = match req.approval.as_ref() {
        Some(a) if a.decision == Decision::Approved => {
            let at = target.and_then(|sha| ledger.uat_approved_at(sha));
            at.filter(|_| a.confirmation_ref.is_some() && a.confirmation_ref == ledger.uat_ref()).map(|_| a.clone())
        }
        other => other.cloned(),
    };
    let scope = ledger.scope(target);
    let rule = if locked.plan.uat_required { Profile::Code } else { Profile::Audit };
    let acceptance = decide::acceptance(rule, approval.as_ref(), &req.request_id, &scope);

    let shown = Request { approval, profile: locked.plan.profile, ..req.clone() };
    let gated = !gate.is_empty();
    let mut verdict = super::verdict_json(&Decided { req: &shown, results, gate, lock_revision: None, late: false, acceptance });
    let mut reasons: BTreeSet<String> = strings(&verdict[f::REASONS]).into_iter().collect();
    let mut refused: Vec<Value> = Vec::new();
    for (planned, j) in &judged {
        if planned.required && j.result.outcome != Outcome::Pass {
            reasons.extend(j.reasons().iter().map(|r| r.to_string()));
        }
    }
    if let Some(rows) = verdict[f::CRITERIA].as_array_mut() {
        for (row, (planned, j)) in rows.iter_mut().zip(&judged) {
            row[f::TEXT] = json!(planned.text);
            row[f::CASES] = json!(j.cases);
            row[f::REASONS] = json!(j.reasons());
        }
    }

    let mut wrong_build = false;
    let cited_runs: BTreeSet<&str> = req.evidence.iter().filter_map(cited).map(|(id, _)| id).collect();
    for run in cited_runs.iter().filter_map(|id| ledger.runs.iter().find(|r| r.id == *id)) {
        let other = target.is_none_or(|t| !same_sha(&run.revision, t));
        wrong_build |= other;
        if other || superseded {
            let reason = if superseded { f::R_SUPERSEDED } else { f::R_WRONG_REVISION };
            refused.push(json!({(f::EVENT_ID): req.event_id, (f::REVISION): run.revision, (f::RUN_ID): run.id, (f::REASON): reason}));
        }
    }
    if superseded && refused.is_empty() {
        refused.push(json!({(f::EVENT_ID): req.event_id, (f::REVISION): target, (f::RUN_ID): Value::Null, (f::REASON): f::R_SUPERSEDED}));
    }

    verdict[f::REASONS] = json!(reasons);
    verdict[f::STALE] = json!(superseded || wrong_build);
    verdict[f::CRITERIA_REVISION] = json!(locked.revision);
    verdict[f::REFUSED_RESULTS] = json!(refused);
    verdict[f::POLICY] = json!(ACCEPTANCE_POLICY);
    verdict[f::ENTRY_POINTS] = json!(entry_points(locked, judged.iter().flat_map(|(_, j)| &j.seen).collect()));
    verdict[f::UNPLANNED_FILES] = json!(unplanned);
    let used = cited_by(&verdict);
    let replaced: BTreeSet<&String> = ledger.runs.iter().filter(|r| used.contains(&r.id)).filter_map(|r| r.record.as_ref().ok()).flat_map(|r| &r.replaced).collect();
    verdict[f::HARNESS_REPLACED] = json!(replaced);
    drop_lost_evidence(ledger.root, &mut verdict);
    hold_to_map(ledger, &mut verdict, gated);
    if let Some(report) = ci_checks {
        verdict[f::CI_CHECKS] = report.to_json()["workflows"].clone();
    }
    release(&mut verdict);
    Assessed { verdict, wrong_build: superseded || wrong_build }
}

pub(super) fn strings(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(|s| s.as_str().map(str::to_string)).collect()
}

fn release(verdict: &mut Value) {
    let mut reasons = Vec::new();
    if verdict[f::VERIFICATION] != decide::Verification::Verified.as_str() {
        reasons.push(f::R_NOT_VERIFIED);
    }
    match verdict[f::ACCEPTANCE][f::STATE].as_str() {
        Some(state) if state == decide::Acceptance::PendingHuman.as_str() => reasons.push(f::R_UAT_PENDING),
        Some(state) if state == decide::Acceptance::Declined.as_str() => reasons.push(f::R_UAT_DECLINED),
        _ => {}
    }
    let state = if reasons.is_empty() { "eligible" } else { "blocked" };
    verdict[f::RELEASE] = json!({(f::STATE): state, (f::REASONS): reasons});
}

fn downgrade(verdict: &mut Value, reason: &str) {
    let mut reasons: BTreeSet<String> = strings(&verdict[f::REASONS]).into_iter().collect();
    reasons.insert(reason.to_string());
    verdict[f::REASONS] = json!(reasons);
    verdict[f::VERIFICATION] = json!(decide::Verification::Unverified.as_str());
}

fn cited_by(verdict: &Value) -> BTreeSet<String> {
    let rows = verdict[f::CRITERIA].as_array().into_iter().flatten();
    rows.filter_map(|r| r[f::EVIDENCE_REF].as_str()?.strip_prefix(f::REF_RUN)?.split_once('@').map(|(id, _)| id.to_string())).collect()
}

fn verdict_rows(root: &Path, request_id: &str) -> Vec<Value> {
    store::read_rows(root, f::VERDICT_FILE).into_iter().filter(|r| r.get(f::REQUEST_ID).and_then(Value::as_str) == Some(request_id)).collect()
}

fn view(ledger: &Ledger, mut verdict: Value) -> Value {
    let candidate = ledger.candidate();
    let revision = verdict[f::EXPECTED_REVISION].as_str().map(str::to_string);
    hold_to_map(ledger, &mut verdict, false);
    if let (Some(revision), Some(candidate)) = (revision.as_deref(), candidate)
        && !same_sha(revision, candidate)
    {
        downgrade(&mut verdict, f::R_SUPERSEDED);
        verdict[f::STALE] = json!(true);
    }
    if verdict[f::VERIFICATION] == decide::Verification::Verified.as_str() && verdict[f::POLICY] != ACCEPTANCE_POLICY {
        downgrade(&mut verdict, f::R_POLICY_CHANGED);
    }
    if verdict[f::CRITERIA_REVISION].as_u64() != Some(ledger.locked.revision) {
        downgrade(&mut verdict, f::R_WRONG_CRITERIA_REVISION);
    }
    if ledger.criteria_unconfirmed() {
        downgrade(&mut verdict, f::R_CRITERIA_UNCONFIRMED);
    }
    if let Some(sha) = revision.as_deref() {
        let tree = ledger.tree_of(sha);
        let decided = verdict[f::VERIFICATION] != decide::Verification::Unverified.as_str();
        let runs: Vec<&Run> = cited_by(&verdict).iter().filter_map(|id| ledger.runs.iter().find(|r| r.id == *id)).collect();
        let withdrawn = decided && ledger.revoked_at(&tree).is_some_and(|at| runs.iter().any(|r| r.seq < at));
        if withdrawn || ledger.revoked(sha, &tree) {
            downgrade(&mut verdict, f::R_REVOKED);
        }
        if decided {
            for run in &runs {
                if ledger.newest_run(sha).is_some_and(|newest| newest.seq > run.seq) {
                    downgrade(&mut verdict, f::R_STALE_RESULT);
                }
                if let Err(broken) = &run.record {
                    downgrade(&mut verdict, broken.reason());
                }
            }
        }
    }

    verdict[f::CURRENT_CANDIDATE] = json!(candidate);
    let history: Vec<Value> = ledger
        .runs
        .iter()
        .map(|r| {
            let outcome = match &r.record {
                Ok(record) => record.outcome(),
                Err(broken) => broken.reason(),
            };
            json!({(f::RUN_ID): r.id, (f::REVISION): r.revision, (f::CRITERIA_REVISION): r.criteria_revision, (f::OUTCOME): outcome})
        })
        .collect();
    verdict[f::HISTORY] = json!(history);
    let mut refused: BTreeMap<String, Value> = BTreeMap::new();
    let stored = verdict_rows(ledger.root, ledger.request_id());
    for row in stored.iter().flat_map(|r| r[f::VERDICT][f::REFUSED_RESULTS].as_array().into_iter().flatten()).chain(verdict[f::REFUSED_RESULTS].as_array().into_iter().flatten()) {
        if row[f::REVISION].as_str() != candidate {
            refused.insert(row.to_string(), row.clone());
        }
    }
    verdict[f::REFUSED_RESULTS] = json!(refused.into_values().collect::<Vec<_>>());
    drop_lost_evidence(ledger.root, &mut verdict);
    release(&mut verdict);
    verdict
}

fn duplicate(ledger: &Ledger, stored: Value) -> Value {
    let mut out = view(ledger, stored);
    out[f::DUPLICATE] = json!(true);
    out
}

fn current(ledger: &Ledger) -> Option<Value> {
    let candidate = ledger.candidate()?;
    verdict_rows(ledger.root, ledger.request_id())
        .into_iter()
        .filter(|r| r[f::STALE] != true && r[f::VERDICT][f::EXPECTED_REVISION].as_str() == Some(candidate))
        .max_by_key(|r| r[f::SEQ].as_u64())
        .map(|mut r| r[f::VERDICT].take())
}

#[derive(Clone, Copy)]
enum EventId<'a> {
    Given,
    Derived(&'a str),
}

fn record(ledger: &Ledger, mut req: Request, assessed: Assessed, id: EventId) -> Result<Value, Refusal> {
    let _guard = store::lock_store(ledger.root).map_err(Refusal::store)?;
    let mut verdict = assessed.verdict;
    if let EventId::Derived(base) = id {
        if let Some(stored) = current(ledger).filter(|v| !assessed.wrong_build && v[f::EVENT_ID].as_str().is_some_and(|e| e.starts_with(base))) {
            return Ok(duplicate(ledger, stored));
        }
        let taken = verdict_rows(ledger.root, ledger.request_id()).iter().filter(|r| r[f::EVENT_ID].as_str().is_some_and(|e| e.starts_with(base))).count();
        req.event_id = if taken == 0 { base.to_string() } else { format!("{base}-{}", taken + 1) };
        verdict[f::EVENT_ID] = json!(req.event_id);
    }
    if let Some(stored) = store::find_duplicate(ledger.root, &req.request_id, &req.event_id) {
        return Ok(duplicate(ledger, stored));
    }
    let trusted = req.expected_revision.as_deref().map(|sha| trusted::of(ledger.root, sha));
    store::push_verdict(ledger.root, &req, assessed.wrong_build, &verdict, trusted.as_ref()).map_err(Refusal::store)?;
    Ok(view(ledger, verdict))
}

fn request_of(ledger: &Ledger, event_id: String, target: Option<&str>) -> Request {
    let plan = &ledger.locked.plan;
    let now = Utc::now();
    let run = target.and_then(|sha| ledger.newest_run(sha));
    let evidence = match (run, target) {
        (Some(run), Some(sha)) => plan
            .criteria
            .iter()
            .filter(|c| !c.proof.cases().is_empty())
            .map(|c| Evidence { criterion_id: c.id.clone(), evidence_ref: Some(format!("{}{}@{sha}", f::REF_RUN, run.id)), executor: Executor::parse(RUN_EXECUTOR), runs_file: None })
            .collect(),
        _ => Vec::new(),
    };
    let approval = target.and_then(|sha| ledger.uat_approved_at(sha)).map(|at| Approval {
        request_id: Some(ledger.request_id().to_string()),
        actor: f::EXEC_HUMAN.to_string(),
        decision: Decision::Approved,
        scope: Some(ledger.scope(target)),
        confirmation_ref: ledger.uat_ref(),
        at: Some(at.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)),
    });
    Request {
        request_id: ledger.request_id().to_string(),
        event_id,
        project: plan.project.clone(),
        goal_id: Some(plan.goal_id.clone()),
        task_id: Some(plan.task_id.clone()),
        profile: plan.profile,
        expected_revision: target.map(str::to_string),
        criteria: Vec::new(),
        evidence,
        approval,
        ci: None,
        issued_at: now,
        issued_at_text: now.to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        criteria_revision: None,
    }
}

fn derived_id(req: &Request, verdict: &Value) -> String {
    let results: Vec<Value> = verdict[f::CRITERIA].as_array().into_iter().flatten().map(|c| json!([c[f::CRITERION_ID], c[f::OUTCOME], c[f::REASONS], c[f::REASON], c[f::EVIDENCE_REF].as_str()])).collect();
    let mut state = json!([req.expected_revision, verdict[f::CRITERIA_REVISION], results, verdict[f::REASONS], verdict[f::ACCEPTANCE][f::STATE], verdict[f::POLICY], verdict[f::ENTRY_POINTS], verdict[f::UNPLANNED_FILES]]);
    if let (Some(state), Some(duties)) = (state.as_array_mut(), verdict.get(f::DUTIES)) {
        state.extend([duties.clone(), verdict[f::MAP_GAPS].clone()]);
    }
    let hash = digest(state.to_string().as_bytes());
    format!("decide-{}", &hash[..16])
}

pub(super) fn decide(root: &Path, request_id: &str, event_id: Option<&str>) -> Result<Value, Refusal> {
    let ledger = Ledger::open(root, request_id)?.ok_or_else(|| no_plan(request_id))?;
    if let Some(stored) = event_id.and_then(|id| store::find_duplicate(root, request_id, id)) {
        return Ok(duplicate(&ledger, stored));
    }
    let candidate = ledger.candidate().map(str::to_string);
    let mut req = request_of(&ledger, event_id.unwrap_or_default().to_string(), candidate.as_deref());
    let assessed = assess(&ledger, root, &req, None, Ci::Read);
    match event_id {
        Some(_) => record(&ledger, req, assessed, EventId::Given),
        None => {
            let base = derived_id(&req, &assessed.verdict);
            req.event_id = base.clone();
            record(&ledger, req, assessed, EventId::Derived(&base))
        }
    }
}

fn no_plan(request_id: &str) -> Refusal {
    Refusal::new("no_plan", format!("no locked plan for request {request_id}; lock one with bee verdict plan lock"))
}

fn main_root_of(cwd: &Path, root: &Path) -> std::path::PathBuf {
    match resolve_store_root_worktree(cwd) {
        RootsWt::Go(roots) => roots.main_root(),
        _ => root.to_path_buf(),
    }
}

fn planned_and_on(main: &Path, request_id: &str) -> Result<bool, Refusal> {
    if store::events(main, request_id, "plan").is_empty() {
        return Ok(false);
    }
    let mode = super::policy::mode_from_config(&crate::state::read_config_value(main)).map_err(|why| Refusal::new("invalid_config", why))?;
    Ok(match mode {
        Mode::Off => false,
        Mode::Observe | Mode::Enforce => true,
    })
}

pub(super) fn check(cwd: &Path, root: &Path, req: &request::Request) -> Result<Option<Value>, Refusal> {
    let main = main_root_of(cwd, root);
    if !planned_and_on(&main, &req.request_id)? {
        return Ok(None);
    }
    let ledger = Ledger::open(&main, &req.request_id)?.ok_or_else(|| no_plan(&req.request_id))?;
    if let Some(stored) = store::find_duplicate(&main, &req.request_id, &req.event_id) {
        return Ok(Some(duplicate(&ledger, stored)));
    }
    let assessed = assess(&ledger, root, req, req.criteria_revision.as_ref(), Ci::Read);
    record(&ledger, req.clone(), assessed, EventId::Given).map(Some)
}

pub(super) fn refuse_criteria_lock(cwd: &Path, root: &Path, request_id: &str) -> Result<(), Refusal> {
    if planned_and_on(&main_root_of(cwd, root), request_id)? {
        return Err(Refusal::new("planned_request", format!("request {request_id} has an acceptance plan; change its criteria with bee verdict plan lock")));
    }
    Ok(())
}

pub(super) fn shown(ledger: &Ledger) -> Value {
    let verdict = current(ledger).unwrap_or_else(|| {
        let candidate = ledger.candidate().map(str::to_string);
        let mut req = request_of(ledger, String::new(), candidate.as_deref());
        req.evidence.clear();
        req.approval = None;
        let mut plain = assess(ledger, ledger.root, &req, None, Ci::Skip).verdict;
        plain[f::EVENT_ID] = Value::Null;
        plain
    });
    view(ledger, verdict)
}

pub(crate) struct Standing {
    pub request_id: String,
    pub verification: String,
    pub revision: Option<String>,
    pub reasons: Vec<String>,
    pub unclear: Vec<String>,
}

pub(crate) fn standing(root: &Path, feature: &str) -> Result<Option<Standing>, String> {
    store::readable(root, store::EVENT_FILE)?;
    store::readable(root, f::VERDICT_FILE)?;
    let planned = store::read_rows(root, store::EVENT_FILE)
        .into_iter()
        .filter(|r| r[f::KIND] == "plan" && r["plan"]["feature"] == feature)
        .max_by_key(|r| r[f::SEQ].as_u64());
    let Some(request_id) = planned.as_ref().and_then(|r| r[f::REQUEST_ID].as_str()) else { return Ok(None) };
    let ledger = Ledger::open(root, request_id).map_err(|refusal| refusal.message)?.ok_or_else(|| no_plan(request_id).message)?;
    let verdict = shown(&ledger);
    Ok(Some(Standing {
        request_id: request_id.to_string(),
        verification: verdict[f::VERIFICATION].as_str().unwrap_or("unverified").to_string(),
        revision: verdict[f::EXPECTED_REVISION].as_str().map(str::to_string),
        reasons: strings(&verdict[f::REASONS]),
        unclear: verdict[f::MAP_GAPS].as_array().into_iter().flatten().filter(|gap| gap[f::KIND] == f::R_STORE_UNREADABLE).filter_map(|gap| gap[f::DETAIL].as_str().map(str::to_string)).collect(),
    }))
}

pub(super) fn show(root: &Path, request_id: &str, task_id: Option<&str>) -> Result<Option<Value>, Refusal> {
    let Some(ledger) = Ledger::open(root, request_id)? else { return Ok(None) };
    if task_id.is_some_and(|t| t != ledger.locked.plan.task_id) {
        return Ok(None);
    }
    Ok(Some(shown(&ledger)))
}

pub(super) fn revoke(root: &Path, work: &Path, request_id: &str, revision: &str, reason: &str, by: &str) -> Result<Value, Refusal> {
    let _guard = store::lock_store(root).map_err(Refusal::store)?;
    let ledger = Ledger::open(root, request_id)?.ok_or_else(|| no_plan(request_id))?;
    let revision = Commit::resolve(work, revision)?;
    let tree = ledger.tree_of(revision.as_str());
    let done = |seq: u64, unchanged: bool| json!({(f::REQUEST_ID): request_id, (f::REVISION): revision.as_str(), (f::SEQ): seq, (f::UNCHANGED): unchanged});
    if let Some(at) = ledger.revoked_at(&tree)
        && !ledger.runs.iter().any(|r| r.tree == tree && r.seq > at)
    {
        return Ok(done(at, true));
    }
    let row = json!({(f::REQUEST_ID): request_id, (f::REVISION): revision.as_str(), "tree": tree, (f::REASON): runner::redact(reason), (f::BY): by});
    let seq = store::append_event(root, "revoke", row).map_err(Refusal::store)?;
    Ok(done(seq, false))
}
