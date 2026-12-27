use super::acceptance::{self, strings, Ledger};
use super::decide::Verification;
use super::fields::{self as f, Reason};
use super::policy::Refusal;
use super::runner::RUN_DIR;
use super::store;
use serde_json::Value;
use std::path::Path;

fn advice(reason: Reason) -> (&'static str, &'static str) {
    match reason {
        Reason::UnknownSchema => ("The request uses a schema that this program does not know.", "Send a bee-verify-request/1 request."),
        Reason::DanglingEvidence => ("A piece of evidence is gone, changed or was never there.", "Run the journeys again, or cite evidence that exists."),
        Reason::EvidenceMissing => ("No result exists for this build yet.", "Run the journeys with bee verdict run, then bee verdict decide."),
        Reason::CriteriaChanged => ("The request asks for less than the locked criteria.", "Send the request with the locked criteria."),
        Reason::IdentityMismatch => ("The request names another project, goal or task than the plan.", "Send the project, goal and task of the plan."),
        Reason::SelfReported => ("The only proof is the word of the one who did the work.", "Run the journeys with bee verdict run."),
        Reason::Untrusted => ("The proof comes from a source that may not give it.", "Cite a run of the registered runner."),
        Reason::WrongRevision => ("The result belongs to another build.", "Run the journeys on the current build."),
        Reason::NoExpectedRevision => ("The request does not say which build it is about.", "Name the commit of the build."),
        Reason::TestRed => ("A technical test failed.", "Repair the build and submit it again."),
        Reason::ZeroTests => ("A test command ran no case.", "Make the command run its cases, then run it again."),
        Reason::CiFailed => ("A required CI check failed on this build.", "Repair the build and submit it again."),
        Reason::CiCancelled => ("A required CI check was cancelled.", "Start the check again, then run bee verdict decide."),
        Reason::CiMissing => ("A required CI check has no run for this build.", "Start the check, then run bee verdict decide."),
        Reason::CiRequirementLowered => ("The request asks for fewer CI checks than the locked ones.", "Send the request with the locked CI checks."),
        Reason::CiPending => ("A required CI check has not finished.", "Wait for the check, then run bee verdict decide."),
        Reason::DigestMismatch => ("A file changed after it was given as proof.", "Cite the file again with its present digest."),
        Reason::RerunFailed => ("The independent repeat of the check failed.", "Repair the build and submit it again."),
        Reason::StaleResult => ("A newer result replaced this one.", "Run bee verdict decide to read the newest result."),
        Reason::OpenP1 => ("A blocking review finding is still open.", "Resolve the finding, then run bee verdict decide."),
        Reason::NoRequired => ("No required criterion was checked.", "Lock a plan with at least one required criterion."),
        Reason::CaseNotRun => ("A case that the plan names did not run.", "Make the journey report the case, then run bee verdict run."),
        Reason::CaseSkipped => ("A case that the plan names was skipped.", "Remove the cause of the skip, then run bee verdict run."),
        Reason::CaseFailed => ("A user journey showed the wrong result.", "Repair the fault, submit the new build and run the journeys."),
        Reason::RunnerError => ("The journey did not end cleanly or wrote a result that cannot be read.", "Read the journey logs, repair the cause and run bee verdict run."),
        Reason::RunnerTimeout => ("A journey passed its time limit and was stopped.", "Find why it hangs, then run bee verdict run."),
        Reason::WrongCriteriaRevision => ("The result was made for another version of the criteria.", "Run bee verdict run, then bee verdict decide."),
        Reason::WrongEvidenceKind => ("This criterion needs a journey run, and another kind of proof was given.", "Run the journeys with bee verdict run."),
        Reason::Superseded => ("The result is for a build that is no longer the current one.", "Run the journeys on the current build."),
        Reason::NoCandidate => ("No build was submitted.", "Submit the build with bee verdict submit."),
        Reason::Unstable => ("The same case passed once and failed once on the same build.", "Find the cause, then submit a build with a change to its files."),
        Reason::Conflicting => ("One case gave more than one result in one run.", "Make the journey report the case once, lock the plan again and run it."),
        Reason::CriteriaUnconfirmed => ("The criteria changed after the first build and the user has not confirmed the change.", "Ask the user to approve the context gate again."),
        Reason::RecordChanged => ("A stored run record is not what the runner wrote.", "Keep the file for a check, then submit a build with a change to its files."),
        Reason::RecordMissing => ("A run record is not on this machine.", "Run bee verdict run again here."),
        Reason::Revoked => ("The verdict of this build was withdrawn.", "Run bee verdict run again, then bee verdict decide."),
        Reason::NotVerified => ("The build is not verified, so it may not be released.", "The points above say what lacks proof. The build may stay unverified."),
        Reason::UatPending => ("The user has not accepted this build yet.", "Try the build, then the user approves the acceptance gate."),
        Reason::UatDeclined => ("The user declined this build.", "Repair what the user named and submit the new build."),
        Reason::CaseNoEvidence => ("A case passed and kept no evidence that shows the result.", "Make the journey write a non-empty evidence file and name it, then run bee verdict run."),
        Reason::ReadBackMissing => ("A write was not read back from a second view.", "Make the journey name a non-empty read_back file that differs from its evidence, then run bee verdict run."),
        Reason::StateNotReset => ("A case ran after a reset that failed, so its result says nothing.", "Repair the reset, then run bee verdict run."),
        Reason::PolicyChanged => ("The pass was made under an older acceptance policy.", "Run bee verdict run again, then bee verdict decide."),
        Reason::ScopeNotPlanned => ("A changed file is outside the planned paths.", "Add the file and its proof to the scope with bee verdict plan lock, or take the change out."),
        Reason::LimitReached => ("The run passed a size limit of the project and was stopped.", "Make the journey write less or raise acceptance.limits, then run bee verdict run."),
        Reason::NotReclaimed => ("The scratch folder of the run could not be removed.", "Run bee verdict reclaim, repair what keeps the folder, then run bee verdict run."),
        Reason::DutyMissing => ("A duty of the feature map has no proof for this build.", "Run bee verify affected on this build, then bee verdict decide."),
        Reason::DutyFailed => ("A verify run of this build showed the wrong result.", "Repair the fault, submit the new build and run bee verify affected."),
        Reason::MapGap => ("The feature map has an open gap for this change.", "Repair the code, add a missing check or take a weaker map back, then submit the new build and run bee verdict decide. Only the owner can confirm a changed expectation."),
        Reason::CommitUnreadable => ("Git cannot read a part of a commit that this verdict rests on, so bee cannot say what that commit asks.", "The map gaps name the commit and the path. In a partial clone bring the remote in reach, or repair the repository, then run bee verdict decide."),
        Reason::StoreUnreadable => ("A file of the bee store that this verdict rests on is there and cannot be read or parsed, so bee cannot say what it holds.", "The map gaps name each file. A person repairs or removes it, then run bee verdict decide."),
        Reason::TargetUnreadable => ("The base of the default branch is missing, or bee has no base of the target branch, so it cannot say what they asked of this build.", "A person can make a new change on a branch that is not the default branch of the repository, in this checkout or in its own worktree, commit it, then submit that new commit and decide; a second submit of the same build stores nothing. Work on the default branch itself needs a remote-tracking branch of it that lacks the build. When both main and master are there and one is not used, a person records the default branch with git remote set-head origin --auto, or removes or renames the branch that is not used; a rename needs the remote-tracking name gone too. A repository whose default branch is not main or master needs git remote set-head origin --auto. In a shallow clone run git fetch --unshallow. A project that works directly on main with no remote gets this answer; the build may stay unverified."),
        Reason::ScopeUnreadable => ("The files that changed since the plan was locked cannot be read.", "Submit a build that has its own commit after the point where its branch left the base commit of the plan. A plan with no base commit needs a lock with --base <commit>. Only the owner can confirm this change: show them the exact difference and wait; do not fill in --approved-by yourself, a name is a claim and no approval; you may take the change back, or end with unverified and the list of what is missing. After a submit the user approves the context gate again."),
    }
}

fn gate_command(reason: Reason, feature: Option<&str>) -> Option<String> {
    let gate = match reason {
        Reason::UatPending => "uat",
        Reason::CriteriaUnconfirmed => "context",
        _ => return None,
    };
    feature.map(|feature| format!("bee gate --lane {feature} --name {gate} --approved true"))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Build {
    Verified,
    NotVerified,
}

fn sentence(code: &str, feature: Option<&str>, build: Build) -> String {
    let Some(reason) = Reason::parse(code) else { return format!("The reason `{code}` is not known to this program. Next: update bee.") };
    let (what, next) = advice(reason);
    if reason == Reason::UatPending && build == Build::NotVerified {
        return format!("{what} Next: Acceptance comes after the build is verified.");
    }
    match gate_command(reason, feature) {
        Some(command) => format!("{what} Next: {next} Command: `{command}`"),
        None => format!("{what} Next: {next}"),
    }
}

fn short(sha: &str) -> &str {
    sha.get(..12).unwrap_or(sha)
}

fn said(v: &Value) -> &str {
    v.as_str().unwrap_or("not reported")
}

fn duty_name(duty: &Value) -> String {
    format!("{}/{}/{}", duty[f::FEATURE].as_str().unwrap_or("required"), said(&duty[f::BEHAVIOR]), said(&duty[f::CHECK]))
}

fn evidence_lines(root: &Path, case: &Value) -> String {
    let lines: Vec<String> = case[f::EVIDENCE]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| e["path"].as_str())
        .map(|path| if root.join(path).is_file() { format!("`{path}`") } else { format!("`{path}` (not on this machine)") })
        .collect();
    if lines.is_empty() { "none".to_string() } else { lines.join(", ") }
}

fn environment_line(ledger: &Ledger) -> String {
    let Some(run) = ledger.candidate().and_then(|sha| ledger.latest_run_of(sha)) else { return "- test environment: not read".to_string() };
    let Ok(record) = &run.record else { return format!("- test environment: not read (run {})", run.id) };
    let read = |v: &Value| v.as_str().unwrap_or("not read").to_string();
    let env = &record.environment;
    format!(
        "- test environment: os {}, arch {}, bee version {}, run {}, started {}",
        read(&env["os"]),
        read(&env["arch"]),
        read(&env[f::BEE_VERSION]),
        run.id,
        read(&record.started_at)
    )
}

fn ci_lines(ledger: &Ledger, verdict: &Value) -> Vec<String> {
    let Some(block) = ledger.locked.plan.ci.as_ref().filter(|b| b.required) else { return vec!["- required CI checks: none".to_string()] };
    let rows = verdict[f::CI_CHECKS].as_array();
    block
        .checks
        .iter()
        .map(|name| {
            let Some(row) = rows.into_iter().flatten().find(|r| r["name"] == name.as_str()) else { return format!("- CI check `{name}`: not read") };
            let run = row["run_id"].as_u64().map_or(String::new(), |id| format!(", CI run {id}"));
            format!("- CI check `{name}`: {}{run}", row["verdict"].as_str().unwrap_or("not read"))
        })
        .collect()
}

const NAME_SHOWN: usize = 60;
const REASON_SHOWN: usize = 160;

fn harmless(text: &str, most: usize) -> String {
    let hidden = |c: char| c.is_control() || matches!(c, '\u{061c}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}');
    let flat: String = text.chars().map(|c| if hidden(c) { ' ' } else if c == '`' { '\'' } else { c }).collect();
    let flat = flat.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.is_empty() {
        return "(empty)".to_string();
    }
    match flat.char_indices().nth(most) {
        Some((end, _)) => format!("{}…", &flat[..end]),
        None => flat,
    }
}

fn claim_lines(ledger: &Ledger) -> Vec<String> {
    let rows = store::events(ledger.root, ledger.request_id(), "plan");
    rows.iter()
        .filter_map(|row| {
            let version = row["criteria_revision"].as_u64().filter(|version| *version > 1)?;
            let name = harmless(row["approved_by"].as_str()?, NAME_SHOWN);
            let reason = harmless(row[f::REASON].as_str()?, REASON_SHOWN);
            Some(format!("- criteria version {version} was locked with the name `{name}` and the reason `{reason}`: this is a claim and no approval"))
        })
        .collect()
}

fn markdown(ledger: &Ledger, verdict: &Value) -> String {
    let plan = &ledger.locked.plan;
    let feature = plan.feature.as_deref();
    let request_id = ledger.request_id();
    let candidate = ledger.candidate();
    let build = candidate.map_or("no submitted build".to_string(), |sha| format!("build {}", short(sha)));
    let release = &verdict[f::RELEASE];
    let verified = if verdict[f::VERIFICATION] == Verification::Verified.as_str() { Build::Verified } else { Build::NotVerified };
    let mut out = vec![
        format!("# Acceptance report for {request_id}"),
        String::new(),
        "## Done".to_string(),
        String::new(),
        format!("- Decision for {build}: **{}**", said(&verdict[f::VERIFICATION])),
        format!("- User acceptance: {}", said(&verdict[f::ACCEPTANCE][f::STATE])),
        format!("- Release: {}", said(&release[f::STATE])),
        String::new(),
        "## Proof".to_string(),
        String::new(),
    ];
    for c in verdict[f::CRITERIA].as_array().into_iter().flatten() {
        let text = c[f::TEXT].as_str().map_or(String::new(), |t| format!(": {t}"));
        out.push(format!("- {} ({}){text}", said(&c[f::CRITERION_ID]), said(&c[f::OUTCOME])));
        for case in c[f::CASES].as_array().into_iter().flatten() {
            out.push(format!("  - case {} ({})", said(&case[f::CASE]), said(&case[f::OUTCOME])));
            out.push(format!("    - expected: {}", said(&case["expected"])));
            out.push(format!("    - actual: {}", said(&case["actual"])));
            out.push(format!("    - repeat it: {}", said(&case["reproduce"])));
            out.push(format!("    - evidence: {}", evidence_lines(ledger.root, case)));
            if let Some(path) = case[f::READ_BACK]["path"].as_str() {
                out.push(format!("    - read back: `{path}`"));
            }
        }
        if let Some(evidence_ref) = c[f::EVIDENCE_REF].as_str() {
            out.push(format!("  - proof reference: `{evidence_ref}`"));
        }
    }
    for entry in verdict[f::ENTRY_POINTS].as_array().into_iter().flatten() {
        let why = entry[f::REASON].as_str().map_or(String::new(), |r| format!(": {r}"));
        let page = if entry["mapped"] == true { "" } else { ", no feature page" };
        out.push(format!("- entry point {}@{} ({}{page}){why}", said(&entry["feature"]), said(&entry[f::ENTRY_POINT]), said(&entry[f::STATE])));
    }
    for duty in verdict[f::DUTIES].as_array().into_iter().flatten() {
        out.push(format!("- duty {} ({})", duty_name(duty), said(&duty[f::STATE])));
    }
    for file in strings(&verdict[f::HARNESS_REPLACED]) {
        out.push(format!("- harness file that ran in place of the file of the build: `{file}`"));
    }
    for run in &ledger.runs {
        match candidate {
            Some(current) if run.revision == current => out.push(format!("- Run {} ran build {}.", run.id, short(current))),
            Some(current) => out.push(format!("- Run {} proves build {}. It does not count for the current build {}.", run.id, short(&run.revision), short(current))),
            None => out.push(format!("- Run {} ran build {}.", run.id, short(&run.revision))),
        }
    }
    for row in verdict[f::REFUSED_RESULTS].as_array().into_iter().flatten() {
        out.push(format!("- A result for build {} was refused. It does not count for the current build.", short(said(&row[f::REVISION]))));
    }

    out.extend([String::new(), "## Left".to_string(), String::new()]);
    let mut listed = Vec::new();
    let mut left = 0;
    for file in strings(&verdict[f::UNPLANNED_FILES]) {
        out.push(format!("- unplanned file: `{file}`"));
        left += 1;
    }
    for duty in verdict[f::DUTIES].as_array().into_iter().flatten() {
        if let Some(reason) = duty[f::REASON].as_str() {
            out.push(format!("- duty {}: {reason}", duty_name(duty)));
            left += 1;
        }
    }
    for gap in verdict[f::MAP_GAPS].as_array().into_iter().flatten() {
        let at: Vec<&str> = [f::FEATURE, f::BEHAVIOR, f::FILE].into_iter().filter_map(|key| gap[key].as_str()).collect();
        out.push(format!("- map gap {} {}: {}", said(&gap[f::KIND]), at.join("/"), said(&gap[f::DETAIL])));
        left += 1;
    }
    for c in verdict[f::CRITERIA].as_array().into_iter().flatten().filter(|c| c[f::REQUIRED] == true && c[f::OUTCOME] != "pass") {
        let mut codes = strings(&c[f::REASONS]);
        if codes.is_empty() {
            codes.extend(c[f::REASON].as_str().map(str::to_string));
        }
        for code in codes {
            out.push(format!("- {}: {}", said(&c[f::CRITERION_ID]), sentence(&code, feature, verified)));
            listed.push(code);
            left += 1;
        }
    }
    let overall = strings(&verdict[f::REASONS]).into_iter().filter(|code| !listed.contains(code));
    for code in overall.chain(strings(&release[f::REASONS])) {
        out.push(format!("- {}", sentence(&code, feature, verified)));
        left += 1;
    }
    if left == 0 {
        out.push("- Nothing is left.".to_string());
    } else if verdict[f::VERIFICATION] == Verification::Unverified.as_str() {
        out.push(format!("- For the agent: {}.", crate::verbs::verify::OPEN_END));
    }

    out.extend([
        String::new(),
        "## Where".to_string(),
        String::new(),
        format!("- project {}, task {}, request {request_id}", plan.project, plan.task_id),
        format!("- criteria version {}", ledger.locked.revision),
    ]);
    out.extend(claim_lines(ledger));
    out.push(environment_line(ledger));
    out.extend(ci_lines(ledger, verdict));
    out.extend([
        format!("- verdicts: `.bee/{}`", f::VERDICT_FILE),
        format!("- events: `.bee/{}`", store::EVENT_FILE),
        format!("- run records: `.bee/{RUN_DIR}/`"),
    ]);
    out.join("\n")
}

pub(super) fn render(root: &Path, request_id: &str) -> Result<String, Refusal> {
    let ledger = Ledger::open(root, request_id)?.ok_or_else(|| Refusal::new("no_plan", format!("no locked plan for request {request_id}; lock one with bee verdict plan lock")))?;
    let verdict = acceptance::shown(&ledger);
    Ok(markdown(&ledger, &verdict))
}
