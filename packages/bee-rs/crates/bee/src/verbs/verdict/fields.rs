pub const REQUEST_SCHEMA_PREFIX: &str = "bee-verify-request/";
pub const REQUEST_MAJOR: &str = "1";
pub const VERDICT_SCHEMA: &str = "bee-verdict/1";
pub const LOCK_SCHEMA: &str = "bee-verdict-lock/1";

pub const LOCK_FILE: &str = "verdict-criteria.jsonl";
pub const VERDICT_FILE: &str = "verdicts.jsonl";

pub const SCHEMA: &str = "schema";
pub const REQUEST_ID: &str = "request_id";
pub const EVENT_ID: &str = "event_id";
pub const PROJECT: &str = "project";
pub const GOAL_ID: &str = "goal_id";
pub const TASK_ID: &str = "task_id";
pub const PROFILE: &str = "profile";
pub const EXPECTED_REVISION: &str = "expected_revision";
pub const CRITERIA: &str = "criteria";
pub const EVIDENCE: &str = "evidence";
pub const ACCEPTANCE: &str = "acceptance";
pub const CI: &str = "ci";
pub const CHECKS: &str = "checks";
pub const CONFIRMATION_REF: &str = "confirmation_ref";
pub const ISSUED_AT: &str = "issued_at";

pub const CRITERION_ID: &str = "criterion_id";
pub const TEXT: &str = "text";
pub const REQUIRED: &str = "required";
pub const SCOPE: &str = "scope";
pub const EVIDENCE_KIND: &str = "evidence_kind";

pub const EVIDENCE_REF: &str = "evidence_ref";
pub const EXECUTOR: &str = "executor";
pub const RUNS_FILE: &str = "runs_file";

pub const ACTOR: &str = "actor";
pub const DECISION: &str = "decision";
pub const REVISION: &str = "revision";
pub const AT: &str = "at";
pub const BY: &str = "by";
pub const STATE: &str = "state";

pub const KIND: &str = "kind";
pub const SHA: &str = "sha";
pub const MATCHES_EXPECTED: &str = "matches_expected";
pub const RUN_STATE: &str = "run_state";
pub const VERIFICATION: &str = "verification";
pub const OUTCOME: &str = "outcome";
pub const OBSERVED_AT: &str = "observed_at";
pub const TESTS: &str = "tests";
pub const REASON: &str = "reason";
pub const REMAINING: &str = "remaining";
pub const REASONS: &str = "reasons";
pub const REPORT: &str = "report";
pub const GENERATED_AT: &str = "generated_at";
pub const BEE_VERSION: &str = "bee_version";
pub const LOCK_REVISION: &str = "lock_revision";
pub const DUPLICATE: &str = "duplicate";
pub const STALE: &str = "stale";
pub const LOCKED_AT: &str = "locked_at";
pub const UNCHANGED: &str = "unchanged";
pub const SEQ: &str = "seq";
pub const VERDICT: &str = "verdict";
pub const ERROR: &str = "error";

pub const EXEC_BEE_TEST: &str = "bee-test";
pub const EXEC_CI: &str = "ci:github";
pub const EXEC_RERUN: &str = "rerun:isolated-worktree";
pub const EXEC_REVIEWER: &str = "reviewer";
pub const EXEC_SELF: &str = "self-reported";
pub const EXEC_HUMAN: &str = "human";

pub const REF_TEST: &str = "bee-test-record:";
pub const REF_CI: &str = "ci:";
pub const REF_ARTIFACT: &str = "artifact:";
pub const REF_RERUN: &str = "rerun:";

macro_rules! reason_codes {
    ($($name:ident => $variant:ident $code:literal,)+) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Reason {
            $($variant,)+
        }

        impl Reason {
            pub fn parse(code: &str) -> Option<Reason> {
                match code {
                    $($code => Some(Reason::$variant),)+
                    _ => None,
                }
            }
        }

        $(pub const $name: &str = $code;)+
    };
}

reason_codes! {
    R_UNKNOWN_SCHEMA => UnknownSchema "unknown_schema_version",
    R_DANGLING_EVIDENCE => DanglingEvidence "dangling_evidence",
    R_EVIDENCE_MISSING => EvidenceMissing "evidence_missing",
    R_CRITERIA_CHANGED => CriteriaChanged "criteria_changed_since_lock",
    R_IDENTITY_MISMATCH => IdentityMismatch "identity_mismatch",
    R_SELF_REPORTED => SelfReported "self_reported",
    R_UNTRUSTED => Untrusted "untrusted_executor",
    R_WRONG_REVISION => WrongRevision "wrong_revision",
    R_NO_EXPECTED_REVISION => NoExpectedRevision "no_expected_revision",
    R_TEST_RED => TestRed "test_red",
    R_ZERO_TESTS => ZeroTests "zero_tests",
    R_CI_FAILED => CiFailed "ci_failed",
    R_CI_CANCELLED => CiCancelled "ci_cancelled",
    R_CI_MISSING => CiMissing "ci_missing",
    R_CI_REQUIREMENT_LOWERED => CiRequirementLowered "ci_requirement_lowered",
    R_CI_PENDING => CiPending "ci_pending",
    R_DIGEST_MISMATCH => DigestMismatch "artifact_digest_mismatch",
    R_RERUN_FAILED => RerunFailed "rerun_failed",
    R_STALE_RESULT => StaleResult "stale_result",
    R_OPEN_P1 => OpenP1 "open_p1_review",
    R_NO_REQUIRED => NoRequired "no_required_criteria",
    R_CASE_NOT_RUN => CaseNotRun "case_not_run",
    R_CASE_SKIPPED => CaseSkipped "case_skipped",
    R_CASE_FAILED => CaseFailed "case_failed",
    R_RUNNER_ERROR => RunnerError "runner_error",
    R_RUNNER_TIMEOUT => RunnerTimeout "runner_timeout",
    R_WRONG_CRITERIA_REVISION => WrongCriteriaRevision "wrong_criteria_revision",
    R_WRONG_EVIDENCE_KIND => WrongEvidenceKind "wrong_evidence_kind",
    R_SUPERSEDED => Superseded "superseded_candidate",
    R_NO_CANDIDATE => NoCandidate "no_candidate",
    R_UNSTABLE => Unstable "unstable_result",
    R_CONFLICTING => Conflicting "conflicting_results",
    R_CRITERIA_UNCONFIRMED => CriteriaUnconfirmed "criteria_change_unconfirmed",
    R_RECORD_CHANGED => RecordChanged "run_record_changed",
    R_RECORD_MISSING => RecordMissing "run_record_missing",
    R_REVOKED => Revoked "revoked",
    R_NOT_VERIFIED => NotVerified "not_verified",
    R_UAT_PENDING => UatPending "uat_pending",
    R_UAT_DECLINED => UatDeclined "uat_declined",
    R_CASE_NO_EVIDENCE => CaseNoEvidence "case_no_evidence",
    R_READ_BACK_MISSING => ReadBackMissing "read_back_missing",
    R_STATE_NOT_RESET => StateNotReset "state_not_reset",
    R_POLICY_CHANGED => PolicyChanged "policy_changed",
    R_SCOPE_NOT_PLANNED => ScopeNotPlanned "scope_not_planned",
    R_SCOPE_UNREADABLE => ScopeUnreadable "scope_unreadable",
    R_LIMIT_REACHED => LimitReached "limit_reached",
    R_NOT_RECLAIMED => NotReclaimed "not_reclaimed",
    R_DUTY_MISSING => DutyMissing "duty_missing",
    R_DUTY_FAILED => DutyFailed "duty_failed",
    R_MAP_GAP => MapGap "map_gap",
    R_TARGET_UNREADABLE => TargetUnreadable "target_unreadable",
    R_COMMIT_UNREADABLE => CommitUnreadable "commit_unreadable",
    R_STORE_UNREADABLE => StoreUnreadable "store_unreadable",
}

pub const REF_RUN: &str = "acceptance-run:";
pub const CRITERIA_REVISION: &str = "criteria_revision";
pub const CURRENT_CANDIDATE: &str = "current_candidate";
pub const RELEASE: &str = "release";
pub const HISTORY: &str = "history";
pub const REFUSED_RESULTS: &str = "refused_results";
pub const CASES: &str = "cases";
pub const CASE: &str = "case";
pub const CI_CHECKS: &str = "ci_checks";
pub const RUN_ID: &str = "run_id";

pub const EXIT_CODE: &str = "exit_code";
pub const RAN: &str = "ran";
pub const PASSED: &str = "passed";
pub const FAILED: &str = "failed";
pub const SKIPPED: &str = "skipped";

pub const POLICY: &str = "policy";
pub const READ_BACK: &str = "read_back";
pub const ENTRY_POINTS: &str = "entry_points";
pub const ENTRY_POINT: &str = "entry_point";
pub const UNPLANNED_FILES: &str = "unplanned_files";
pub const HARNESS_REPLACED: &str = "harness_replaced";
pub const UNRESET: &str = "state_not_reset";
pub const RESET_FAILURES: &str = "reset_failures";
pub const LIMIT_HIT: &str = "limit_hit";
pub const LIMIT_STOPPED: &str = "limit_stopped";
pub const NOT_RECLAIMED: &str = "not_reclaimed";
pub const NEXT: &str = "next";
pub const DUTIES: &str = "duties";
pub const MAP_GAPS: &str = "map_gaps";
pub const MAP_APPROVAL: &str = "map_approval";
pub const TARGET_BRANCH: &str = "target_branch";
pub const TARGET_COMMIT: &str = "target_commit";
pub const TRUSTED_BASE: &str = "trusted_base";
pub const DEFAULT_BASES: &str = "default_bases";
pub const FEATURE: &str = "feature";
pub const BEHAVIOR: &str = "behavior";
pub const CHECK: &str = "check";
pub const DETAIL: &str = "detail";
pub const FILE: &str = "file";
