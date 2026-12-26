use super::map::{Expect, Method, Start};
use super::plan::{Doubt, Evidence, Fault, Gap, Gone, Item, State};
use super::{Conclusion, TestState};
use crate::verbs::test_runner::output_ran_zero_tests;
use crate::verbs::verdict::Reported;
use serde_json::Value;
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum End {
    Exited(i64),
    Signal,
    Timeout,
    Cancelled,
    LimitHit,
    CostExceeded,
    StartError,
}

pub(super) struct Line {
    pub(super) case: String,
    pub(super) outcome: Option<Reported>,
    pub(super) evidence: Vec<Evidence>,
}

pub(super) struct Execution {
    pub(super) end: End,
    pub(super) stdout: Vec<u8>,
    pub(super) stderr: Vec<u8>,
    pub(super) lines: Vec<Line>,
    pub(super) reset_failed: bool,
    pub(super) seen: BTreeSet<Start>,
    pub(super) logs: Vec<Evidence>,
    pub(super) ms: u64,
}

pub(super) fn is_driver(item: &Item) -> bool {
    item.feature.is_none() && item.method == Some(Method::E2e)
}

pub(super) fn lines_of<'a>(item: &'a Item, execution: &'a Execution) -> impl Iterator<Item = &'a Line> {
    execution.lines.iter().filter(move |line| is_driver(item) || line.case == item.behavior)
}

pub(super) fn can_give_pass(method: Option<Method>, expect: &[Expect]) -> bool {
    method == Some(Method::Static) || expect.iter().any(|e| matches!(e, Expect::Json { .. } | Expect::Contains(_) | Expect::SameAs(_)))
}

fn holds(expect: &Expect, execution: &Execution, file: &dyn Fn(&str) -> Option<Vec<u8>>) -> Result<(), State> {
    let has = |bytes: &[u8], text: &str| String::from_utf8_lossy(bytes).contains(text);
    let either = |text: &str| has(&execution.stdout, text) || has(&execution.stderr, text);
    let fault = |held: bool, fault: Fault| if held { Ok(()) } else { Err(State::Failed(fault)) };
    match expect {
        Expect::Exit(_) => Ok(()),
        Expect::Json { pointer, equals } => {
            let parsed: Option<Value> = serde_json::from_slice(&execution.stdout).ok();
            fault(parsed.as_ref().and_then(|v| v.pointer(pointer)) == Some(equals), Fault::Json)
        }
        Expect::Contains(text) => fault(either(text), Fault::Contains),
        Expect::Absent(text) => fault(!either(text), Fault::Absent),
        Expect::SameAs(path) => match file(path) {
            Some(bytes) => fault(bytes == execution.stdout, Fault::SameAs),
            None => Err(State::Unjudged(Doubt::ExpectedFileUnreadable)),
        },
    }
}

pub(super) fn judge(item: &Item, execution: &Execution, file: &dyn Fn(&str) -> Option<Vec<u8>>) -> State {
    let lines: Vec<&Line> = lines_of(item, execution).collect();
    if lines.iter().any(|l| l.outcome == Some(Reported::Fail)) {
        return State::Failed(Fault::ResultLine);
    }
    let code = match execution.end {
        End::Exited(126 | 127) => return State::Missing(Gone::ProgramMissing),
        End::Exited(129..=159) | End::Signal => return State::Missing(Gone::Signal),
        End::Exited(code) => code,
        End::Timeout => return State::Missing(Gone::Timeout),
        End::Cancelled => return State::Missing(Gone::Cancelled),
        End::LimitHit => return State::Missing(Gone::LimitHit),
        End::CostExceeded => return State::Missing(Gone::CostExceeded),
        End::StartError => return State::Missing(Gone::StartError),
    };
    let expect = &item.spec.expect;
    let required = item.feature.is_none() && item.method.is_none();
    let exit_contract = item.method == Some(Method::Static) || (required && expect.iter().any(|e| matches!(e, Expect::Exit(_))));
    let mut exits: Vec<i64> = expect.iter().filter_map(|e| if let Expect::Exit(n) = e { Some(*n) } else { None }).collect();
    if exits.is_empty() {
        exits.push(0);
    }
    if !exits.contains(&code) {
        let stated = !expect.is_empty() || exit_contract || is_driver(item);
        return if stated { State::Failed(Fault::Exit) } else { State::Unjudged(Doubt::NoExpectation) };
    }
    let broken: Vec<State> = expect.iter().filter_map(|e| holds(e, execution, file).err()).collect();
    if let Some(state) = broken.iter().find(|s| matches!(s, State::Failed(_))).or(broken.first()) {
        return state.clone();
    }
    let output = [execution.stdout.as_slice(), execution.stderr.as_slice()].concat();
    if output_ran_zero_tests(&String::from_utf8_lossy(&output)) {
        return State::Unjudged(Doubt::ZeroTests);
    }
    if execution.reset_failed {
        return State::Unjudged(Doubt::ResetFailed);
    }
    if lines.iter().any(|l| l.outcome == Some(Reported::Skip)) {
        return State::Unjudged(Doubt::Skipped);
    }
    let passes = || lines.iter().filter(|l| l.outcome == Some(Reported::Pass));
    if can_give_pass(item.method, expect) || exit_contract || passes().any(|l| !l.evidence.is_empty()) {
        State::Passed
    } else if passes().next().is_some() {
        State::Unjudged(Doubt::NoEvidence)
    } else {
        State::Unjudged(Doubt::NoExpectation)
    }
}

pub(super) struct Proof<'a> {
    pub(super) stage: super::Stage,
    pub(super) planned: &'a mut [Item],
    pub(super) tests: Option<&'a TestState>,
    pub(super) gaps: &'a [Gap],
    pub(super) reclaimed: bool,
}

pub(super) struct Judged {
    pub(super) conclusion: Conclusion,
    pub(super) missing: Vec<Item>,
    pub(super) reasons: Vec<String>,
}

pub(super) fn conclude(proof: Proof) -> Judged {
    let mut reasons = Vec::new();
    let mut missing = Vec::new();
    let (mut failed, mut unproven) = (false, false);
    for item in proof.planned.iter_mut() {
        if item.state == State::Planned {
            item.state = State::Missing(Gone::NotRun);
        }
        match &item.state {
            State::Passed => {}
            State::Failed(why) => {
                failed = true;
                reasons.push(format!("failed: {} ({})", item.name(), why.word()));
            }
            State::Unjudged(why) => {
                unproven = true;
                missing.push(item.clone());
                reasons.push(format!("unjudged: {} ({})", item.name(), why.word()));
            }
            State::Planned | State::Missing(_) | State::Deferred(_) => {
                unproven = true;
                missing.push(item.clone());
                let why = item.state.words().1.unwrap_or("not_run");
                reasons.push(format!("missing: {} ({why})", item.name()));
            }
        }
    }
    match proof.tests {
        None | Some(TestState::NotNeeded | TestState::Green) => {}
        Some(TestState::Red) => {
            failed = true;
            reasons.push("failed: tests (tests_red)".to_string());
        }
        Some(TestState::Missing(why)) => {
            unproven = true;
            reasons.push(format!("missing: tests ({})", why.word()));
        }
    }
    if !proof.reclaimed {
        unproven = true;
        reasons.push("not_reclaimed".to_string());
    }
    let open: Vec<&Gap> = proof.gaps.iter().filter(|g| g.open).collect();
    let conclusion = match proof.stage {
        super::Stage::Quick => {
            if proof.planned.is_empty() {
                reasons.push("no check was selected".to_string());
            }
            if failed {
                Conclusion::LocalFail
            } else if unproven || proof.planned.is_empty() {
                Conclusion::LocalIncomplete
            } else {
                Conclusion::LocalPass
            }
        }
        super::Stage::Affected | super::Stage::Full => {
            reasons.extend(open.iter().map(|g| format!("open gap: {} {}", g.kind.word(), g.file.as_deref().or(g.behavior.as_deref()).or(g.feature.as_deref()).unwrap_or(""))));
            if failed {
                Conclusion::Rejected
            } else if unproven || !open.is_empty() {
                Conclusion::Unverified
            } else {
                if proof.planned.is_empty() && !matches!(proof.tests, Some(TestState::Green)) {
                    reasons.push("nothing_to_verify".to_string());
                }
                Conclusion::Verified
            }
        }
    };
    Judged { conclusion, missing, reasons }
}
