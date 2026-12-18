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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trust {
    Verified,
    StoreOnly,
    Unverified,
    Dangling,
    Unconfigured,
}

pub fn acceptance(
    profile: Profile,
    approval: Option<&Approval>,
    request_id: &str,
    scope: &Scope,
    trust: impl Fn(&str) -> Trust,
) -> (Acceptance, Vec<&'static str>) {
    let mut why: Vec<&'static str> = Vec::new();
    if let Some(a) = approval {
        let human = a.actor == f::EXEC_HUMAN && a.request_id.as_deref().is_none_or(|id| id == request_id);
        match (a.decision, human) {
            (Decision::Declined, true) => return (Acceptance::Declined, why),
            (Decision::Approved, true) => {
                let in_scope = a.scope.as_ref().is_some_and(|s| s.matches(scope));
                let found = a.confirmation_ref.as_deref().filter(|_| in_scope).map(&trust);
                if found == Some(Trust::Verified) {
                    return (Acceptance::Accepted, why);
                }
                if found == Some(Trust::Unconfigured) {
                    why.push(f::R_HUMAN_AUTHORITY_UNCONFIGURED);
                } else {
                    why.push(f::R_HUMAN_UNVERIFIED);
                }
                if found == Some(Trust::Dangling) {
                    why.push(f::R_DANGLING_EVIDENCE);
                }
            }
            _ => {}
        }
    }
    if profile.needs_human_acceptance() {
        (Acceptance::PendingHuman, why)
    } else {
        (Acceptance::NotRequired, Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crit(required: bool) -> Criterion {
        Criterion { id: "a".into(), text: String::new(), required, scope: vec![], evidence_kind: String::new() }
    }

    fn result(required: bool, outcome: Outcome) -> CritResult {
        CritResult::blank(&crit(required), outcome, Some(f::R_EVIDENCE_MISSING))
    }

    fn scope(revision: &str) -> Scope {
        Scope { goal_id: Some("g".into()), task_id: Some("t".into()), revision: Some(revision.into()) }
    }

    fn approval(actor: &str, decision: Decision, scope: Option<Scope>, confirmation: Option<&str>) -> Approval {
        Approval { request_id: None, actor: actor.into(), decision, scope, confirmation_ref: confirmation.map(str::to_string), at: None }
    }

    #[test]
    fn verdict_decide_any_required_fail_rejects_even_beside_a_missing_one() {
        let rs = vec![result(true, Outcome::Fail), result(true, Outcome::Missing)];
        assert_eq!(verification(&rs, &[]), Verification::Rejected);
    }

    #[test]
    fn verdict_decide_an_optional_fail_never_rejects() {
        let rs = vec![result(true, Outcome::Pass), result(false, Outcome::Fail)];
        assert_eq!(verification(&rs, &[]), Verification::Verified);
    }

    #[test]
    fn verdict_decide_verified_needs_every_required_pass_and_at_least_one() {
        assert_eq!(verification(&[], &[]), Verification::Unverified);
        assert_eq!(verification(&[result(false, Outcome::Pass)], &[]), Verification::Unverified);
        assert_eq!(verification(&[result(true, Outcome::Pass), result(true, Outcome::Stale)], &[]), Verification::Unverified);
        assert_eq!(verification(&[result(true, Outcome::NotApplicable)], &[]), Verification::Unverified);
    }

    #[test]
    fn verdict_decide_a_gate_reason_beats_a_clean_pass_and_a_fail() {
        let gate = [f::R_IDENTITY_MISMATCH];
        assert_eq!(verification(&[result(true, Outcome::Pass)], &gate), Verification::Unverified);
        assert_eq!(verification(&[result(true, Outcome::Fail)], &gate), Verification::Unverified);
    }

    #[test]
    fn verdict_decide_reasons_are_sorted_unique_and_never_empty_when_unverified() {
        let rs = vec![result(true, Outcome::Missing), result(true, Outcome::Missing)];
        assert_eq!(reasons(&rs, &[f::R_IDENTITY_MISMATCH], Verification::Unverified), vec![f::R_EVIDENCE_MISSING, f::R_IDENTITY_MISMATCH]);
        assert_eq!(reasons(&[], &[], Verification::Unverified), vec![f::R_NO_REQUIRED]);
        assert!(reasons(&[result(true, Outcome::Pass)], &[], Verification::Verified).is_empty());
    }

    #[test]
    fn verdict_decide_run_state_ranks_failed_over_cancelled_over_running() {
        let mut a = result(true, Outcome::Pass);
        let mut b = result(true, Outcome::Pass);
        assert_eq!(run_state(&[a.clone(), b.clone()]), RunState::Finished);
        a.run_hint = RunState::Running;
        b.run_hint = RunState::Cancelled;
        assert_eq!(run_state(&[a.clone(), b.clone()]), RunState::Cancelled);
        b.run_hint = RunState::Failed;
        assert_eq!(run_state(&[a, b]), RunState::Failed);
    }

    fn accept(profile: Profile, a: Option<&Approval>, scope: &Scope, trust: Trust) -> (Acceptance, Vec<&'static str>) {
        acceptance(profile, a, "r", scope, |_| trust)
    }

    #[test]
    fn verdict_decide_accepted_needs_a_human_confirmation_for_exactly_this_scope() {
        let ok = approval("human", Decision::Approved, Some(scope("abc")), Some("gate:1"));
        assert_eq!(accept(Profile::Code, Some(&ok), &scope("ABC"), Trust::Verified).0, Acceptance::Accepted);
        let other_rev = approval("human", Decision::Approved, Some(scope("def")), Some("gate:1"));
        assert_eq!(accept(Profile::Code, Some(&other_rev), &scope("abc"), Trust::Verified).0, Acceptance::PendingHuman);
        let no_scope = approval("human", Decision::Approved, None, Some("gate:1"));
        assert_eq!(accept(Profile::Code, Some(&no_scope), &scope("abc"), Trust::Verified).0, Acceptance::PendingHuman);
        let no_confirmation = approval("human", Decision::Approved, Some(scope("abc")), None);
        assert_eq!(accept(Profile::Code, Some(&no_confirmation), &scope("abc"), Trust::Verified).0, Acceptance::PendingHuman);
        let mut other_task = scope("abc");
        other_task.task_id = Some("x".into());
        let swapped = approval("human", Decision::Approved, Some(other_task), Some("gate:1"));
        assert_eq!(accept(Profile::Code, Some(&swapped), &scope("abc"), Trust::Verified).0, Acceptance::PendingHuman);
        let auto = approval("gate_bypass", Decision::Approved, Some(scope("abc")), Some("gate:1"));
        assert_eq!(accept(Profile::Docs, Some(&auto), &scope("abc"), Trust::Verified).0, Acceptance::NotRequired);
        assert_eq!(accept(Profile::Code, Some(&auto), &scope("abc"), Trust::Verified).0, Acceptance::PendingHuman);
    }

    #[test]
    fn verdict_decide_a_confirmation_the_store_does_not_vouch_for_stays_pending_with_a_reason() {
        let ok = approval("human", Decision::Approved, Some(scope("abc")), Some("bee-uat:f#1"));
        let (state, why) = accept(Profile::Code, Some(&ok), &scope("abc"), Trust::Unverified);
        assert_eq!((state, why), (Acceptance::PendingHuman, vec![f::R_HUMAN_UNVERIFIED]));
        let (state, why) = accept(Profile::Code, Some(&ok), &scope("abc"), Trust::Dangling);
        assert_eq!((state, why), (Acceptance::PendingHuman, vec![f::R_HUMAN_UNVERIFIED, f::R_DANGLING_EVIDENCE]));
        let (state, why) = accept(Profile::Code, Some(&ok), &scope("abc"), Trust::Verified);
        assert_eq!((state, why), (Acceptance::Accepted, vec![]));
    }

    #[test]
    fn verdict_decide_a_store_only_confirmation_never_accepts_and_an_unconfigured_authority_says_so() {
        let ok = approval("human", Decision::Approved, Some(scope("abc")), Some("bee-uat:f#1"));
        let (state, why) = accept(Profile::Code, Some(&ok), &scope("abc"), Trust::StoreOnly);
        assert_eq!((state, why), (Acceptance::PendingHuman, vec![f::R_HUMAN_UNVERIFIED]));
        let (state, why) = accept(Profile::Code, Some(&ok), &scope("abc"), Trust::Unconfigured);
        assert_eq!((state, why), (Acceptance::PendingHuman, vec![f::R_HUMAN_AUTHORITY_UNCONFIGURED]));
    }

    #[test]
    fn verdict_decide_a_declined_human_stays_declined_and_other_requests_do_not_count() {
        let declined = approval("human", Decision::Declined, Some(scope("abc")), None);
        assert_eq!(accept(Profile::Code, Some(&declined), &scope("abc"), Trust::Unverified).0, Acceptance::Declined);
        let mut elsewhere = approval("human", Decision::Approved, Some(scope("abc")), Some("gate:1"));
        elsewhere.request_id = Some("other".into());
        assert_eq!(accept(Profile::Code, Some(&elsewhere), &scope("abc"), Trust::Verified).0, Acceptance::PendingHuman);
        assert_eq!(accept(Profile::Audit, None, &scope("abc"), Trust::Verified).0, Acceptance::NotRequired);
    }
}
