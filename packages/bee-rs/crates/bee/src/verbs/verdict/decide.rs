use super::fields as f;
use super::request::{Approval, Criterion, Decision, Profile, Scope};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Pass,
    Fail,
    Missing,
    Stale,
    NotApplicable,
}

impl Outcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Outcome::Pass => "pass",
            Outcome::Fail => "fail",
            Outcome::Missing => "missing",
            Outcome::Stale => "stale",
            Outcome::NotApplicable => "not_applicable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verification {
    Verified,
    Unverified,
    Rejected,
}

impl Verification {
    pub fn as_str(self) -> &'static str {
        match self {
            Verification::Verified => "verified",
            Verification::Unverified => "unverified",
            Verification::Rejected => "rejected",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunState {
    Finished,
    Running,
    Failed,
    Cancelled,
}

impl RunState {
    pub fn as_str(self) -> &'static str {
        match self {
            RunState::Finished => "finished",
            RunState::Running => "running",
            RunState::Failed => "failed",
            RunState::Cancelled => "cancelled",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Acceptance {
    PendingHuman,
    Accepted,
    Declined,
    NotRequired,
}

impl Acceptance {
    pub fn as_str(self) -> &'static str {
        match self {
            Acceptance::PendingHuman => "pending_human",
            Acceptance::Accepted => "accepted",
            Acceptance::Declined => "declined",
            Acceptance::NotRequired => "not_required",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tests {
    pub ran: u64,
    pub passed: u64,
    pub failed: u64,
    pub skipped: u64,
    pub exit_code: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CritResult {
    pub id: String,
    pub required: bool,
    pub outcome: Outcome,
    pub reason: Option<&'static str>,
    pub evidence_ref: Option<String>,
    pub executor: String,
    pub observed_at: Option<String>,
    pub tests: Option<Tests>,
    pub run_hint: RunState,
}

impl CritResult {
    pub fn blank(c: &Criterion, outcome: Outcome, reason: Option<&'static str>) -> CritResult {
        CritResult {
            id: c.id.clone(),
            required: c.required,
            outcome,
            reason,
            evidence_ref: None,
            executor: String::new(),
            observed_at: None,
            tests: None,
            run_hint: RunState::Finished,
        }
    }
}

pub fn verification(results: &[CritResult], gate: &[&'static str]) -> Verification {
    if !gate.is_empty() {
        return Verification::Unverified;
    }
    let required: Vec<&CritResult> = results.iter().filter(|r| r.required).collect();
    if required.iter().any(|r| r.outcome == Outcome::Fail) {
        return Verification::Rejected;
    }
    if !required.is_empty() && required.iter().all(|r| r.outcome == Outcome::Pass) {
        Verification::Verified
    } else {
        Verification::Unverified
    }
}

pub fn run_state(results: &[CritResult]) -> RunState {
    let hints: Vec<RunState> = results.iter().map(|r| r.run_hint).collect();
    for state in [RunState::Failed, RunState::Cancelled, RunState::Running] {
        if hints.contains(&state) {
            return state;
        }
    }
    RunState::Finished
}

pub fn reasons(results: &[CritResult], gate: &[&'static str], verification: Verification) -> Vec<&'static str> {
    let mut set: BTreeSet<&'static str> = gate.iter().copied().collect();
    for r in results.iter().filter(|r| r.required && r.outcome != Outcome::Pass) {
        if let Some(reason) = r.reason {
            set.insert(reason);
        }
    }
    if verification == Verification::Unverified && set.is_empty() {
        set.insert(f::R_NO_REQUIRED);
    }
    set.into_iter().collect()
}

pub fn acceptance(profile: Profile, approval: Option<&Approval>, request_id: &str, scope: &Scope) -> Acceptance {
    if let Some(a) = approval {
        let human = a.actor == f::EXEC_HUMAN && a.request_id.as_deref().is_none_or(|id| id == request_id);
        let confirmed_scope = a.confirmation_ref.is_some() && a.scope.as_ref().is_some_and(|s| s.matches(scope));
        match (a.decision, human) {
            (Decision::Declined, true) => return Acceptance::Declined,
            (Decision::Approved, true) if confirmed_scope => return Acceptance::Accepted,
            _ => {}
        }
    }
    if profile.needs_human_acceptance() {
        Acceptance::PendingHuman
    } else {
        Acceptance::NotRequired
    }
}
