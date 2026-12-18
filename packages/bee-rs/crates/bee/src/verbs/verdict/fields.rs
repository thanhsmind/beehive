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
pub const EXEC_FIXTURE: &str = "fixture";
pub const EXEC_HUMAN: &str = "human";

pub const REF_TEST: &str = "bee-test-record:";
pub const REF_CI: &str = "ci:";
pub const REF_ARTIFACT: &str = "artifact:";
pub const REF_RERUN: &str = "rerun:";
pub const REF_UAT: &str = "bee-uat:";

pub const R_UNKNOWN_SCHEMA: &str = "unknown_schema_version";
pub const R_DANGLING_EVIDENCE: &str = "dangling_evidence";
pub const R_EVIDENCE_MISSING: &str = "evidence_missing";
pub const R_CRITERIA_CHANGED: &str = "criteria_changed_since_lock";
pub const R_IDENTITY_MISMATCH: &str = "identity_mismatch";
pub const R_SELF_REPORTED: &str = "self_reported";
pub const R_UNTRUSTED: &str = "untrusted_executor";
pub const R_WRONG_REVISION: &str = "wrong_revision";
pub const R_NO_EXPECTED_REVISION: &str = "no_expected_revision";
pub const R_TEST_RED: &str = "test_red";
pub const R_ZERO_TESTS: &str = "zero_tests";
pub const R_CI_FAILED: &str = "ci_failed";
pub const R_CI_CANCELLED: &str = "ci_cancelled";
pub const R_CI_MISSING: &str = "ci_missing";
pub const R_CI_REQUIREMENT_LOWERED: &str = "ci_requirement_lowered";
pub const R_CI_PENDING: &str = "ci_pending";
pub const R_DIGEST_MISMATCH: &str = "artifact_digest_mismatch";
pub const R_RERUN_FAILED: &str = "rerun_failed";
pub const R_STALE_RESULT: &str = "stale_result";
pub const R_OPEN_P1: &str = "open_p1_review";
pub const R_NO_REQUIRED: &str = "no_required_criteria";
pub const R_HUMAN_UNVERIFIED: &str = "human_decision_unverified";

pub const EXIT_CODE: &str = "exit_code";
pub const RAN: &str = "ran";
pub const PASSED: &str = "passed";
pub const FAILED: &str = "failed";
pub const SKIPPED: &str = "skipped";
