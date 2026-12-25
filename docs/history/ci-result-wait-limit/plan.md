---
artifact_contract: bee-plan/v2
mode: small
---

# Plan: ci-result-wait-limit

## Summary

A release test gets a wait limit that a change of the clock second cannot end at once.

Mode: `small` — 0 risk flags: none
Playbook: skills/bee-planning/playbooks/bugfix/bug-fix.md
Why this is the least workflow that protects the work: one test file changes, and a second worker checks it.

## Requirements (from CONTEXT.md)

- p-dd22e101: the test passes in each run.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | Each test has a limit of one second | read | packages/bee-rs/crates/bee/tests/ci_result.rs:202 | `.env("CI_RESULT_WAIT_SECS", "1")` |
| 2 | The script compares whole seconds | read | scripts/ci-result.sh:177 | `if [ "$(date +%s)" -ge "$deadline" ]; then` |

## Cells — current slice (preview)

```json
[
 {
  "feature": "ci-result-wait-limit",
  "lane": "small",
  "decisions": [
   "25602b0b-7a34-4910-9e83-2c515b9d2569"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test ci_result",
  "files": [
   "packages/bee-rs/crates/bee/tests/ci_result.rs"
  ],
  "read_first": [
   "packages/bee-rs/crates/bee/tests/ci_result.rs",
   "scripts/ci-result.sh",
   "docs/history/ci-result-wait-limit/CONTEXT.md"
  ],
  "regen_obligation_ack": "wave-barrier",
  "id": "crw-1",
  "title": "Give the waiting release test a limit that cannot expire at once",
  "role": "code",
  "deps": [],
  "skills": [
   "bee-principle-prove-it-works"
  ],
  "action": "The test a_release_that_is_not_there_yet_is_waited_for fails now and then. World::output sets CI_RESULT_WAIT_SECS=1, and note_release in scripts/ci-result.sh compares whole seconds, so the limit can expire after some milliseconds when the clock changes second. Give a run a limit that a test can set. Use 60 seconds as the limit for each test that finds the release, and keep 1 second only for a_release_that_never_comes_ends_the_wait_and_keeps_the_bug. Do not change scripts/ci-result.sh. Prove it: run the test binary many times with the cell verify, and show that a fake `date` that jumps one second at the second call makes the old limit fail and the new limit pass. Write no code comments. Never call the real gh and never push.",
  "must_haves": {
   "truths": [
    "A clock that changes second at once does not end the wait of a test that finds the release",
    "The test of a release that never comes still ends after about one second"
   ],
   "why": "An unrelated change gets a red full suite now and then.",
   "prohibitions": [
    "No change to scripts/ci-result.sh",
    "No code comment",
    "No assertion weakened"
   ],
   "out_of_scope": []
  },
  "behavior_change": false
 },
 {
  "feature": "ci-result-wait-limit",
  "lane": "small",
  "decisions": [
   "25602b0b-7a34-4910-9e83-2c515b9d2569"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test ci_result",
  "files": [
   "packages/bee-rs/crates/bee/tests/ci_result.rs"
  ],
  "read_first": [
   "packages/bee-rs/crates/bee/tests/ci_result.rs",
   "scripts/ci-result.sh",
   "docs/history/ci-result-wait-limit/CONTEXT.md"
  ],
  "regen_obligation_ack": "wave-barrier",
  "id": "crw-2",
  "title": "Check the wait limit fix independently",
  "role": "test",
  "deps": [
   "crw-1"
  ],
  "action": "You did not write the fix. Read CONTEXT.md, then the diff of crw-1. Check that a clock that changes second right after the start does not end the wait, that the test of a release that never comes still ends fast, and that no assertion got weaker. Run the cell verify 20 times. Add a test only when a case is missing. Report a gap as [BLOCKED]. Change no product code. Write no code comments. Never call the real gh and never push.",
  "must_haves": {
   "truths": [
    "20 runs in a row of the ci_result tests pass",
    "No assertion of the file got weaker"
   ],
   "why": "The writer does not certify the fix.",
   "prohibitions": [
    "No product code change",
    "No code comment"
   ],
   "out_of_scope": []
  },
  "behavior_change": false
 }
]
```

## Role assignments

```json
{
 "schema_version": "1.0",
 "runtime": "claude",
 "roster_sha256": "d4e696dbde7989d6388dacce3fd7057cb3a6935b46024b79698596a46f6f41d3",
 "stages": [
  {
   "stage": "deployment",
   "classification": "not-applicable",
   "role": "deploy",
   "reason": "This small test fix does not need this stage."
  },
  {
   "stage": "planning",
   "classification": "not-applicable",
   "role": "plan",
   "reason": "This small test fix does not need this stage."
  },
  {
   "stage": "implementation",
   "classification": "required",
   "role": "code",
   "reason": "crw-1 changes the test."
  },
  {
   "stage": "test-and-live-proof",
   "classification": "required",
   "role": "test",
   "reason": "crw-2 checks the fix with no shared context."
  },
  {
   "stage": "documentation-and-capture",
   "classification": "not-applicable",
   "role": "docs",
   "reason": "This small test fix does not need this stage."
  },
  {
   "stage": "read-only-gather",
   "classification": "not-applicable",
   "role": "read",
   "reason": "This small test fix does not need this stage."
  },
  {
   "stage": "fact-extraction",
   "classification": "not-applicable",
   "role": "extraction",
   "reason": "This small test fix does not need this stage."
  },
  {
   "stage": "generation-fallback",
   "classification": "not-applicable",
   "role": "generation",
   "reason": "This small test fix does not need this stage."
  },
  {
   "stage": "independent-review",
   "classification": "not-applicable",
   "role": "review",
   "reason": "This small test fix does not need this stage."
  },
  {
   "stage": "generic-advisor",
   "classification": "not-applicable",
   "role": "advisor",
   "reason": "This small test fix does not need this stage."
  },
  {
   "stage": "supervision",
   "classification": "not-applicable",
   "role": "supervisor",
   "reason": "This small test fix does not need this stage."
  },
  {
   "stage": "blind-lane-1",
   "classification": "not-applicable",
   "role": "lane-1",
   "reason": "This small test fix does not need this stage."
  },
  {
   "stage": "blind-lane-2",
   "classification": "not-applicable",
   "role": "lane-2",
   "reason": "This small test fix does not need this stage."
  },
  {
   "stage": "blind-lane-3",
   "classification": "not-applicable",
   "role": "lane-3",
   "reason": "This small test fix does not need this stage."
  },
  {
   "stage": "design-ui",
   "classification": "not-applicable",
   "role": "design",
   "reason": "This small test fix does not need this stage."
  },
  {
   "stage": "hat-facts-gaps",
   "classification": "not-applicable",
   "role": "hat-facts-gaps",
   "reason": "This small test fix does not need this stage."
  },
  {
   "stage": "hat-risks",
   "classification": "not-applicable",
   "role": "hat-risks",
   "reason": "This small test fix does not need this stage."
  },
  {
   "stage": "hat-value",
   "classification": "not-applicable",
   "role": "hat-value",
   "reason": "This small test fix does not need this stage."
  },
  {
   "stage": "hat-alternatives",
   "classification": "not-applicable",
   "role": "hat-alternatives",
   "reason": "This small test fix does not need this stage."
  },
  {
   "stage": "hat-user-impact",
   "classification": "not-applicable",
   "role": "hat-user-impact",
   "reason": "This small test fix does not need this stage."
  },
  {
   "stage": "writing",
   "classification": "not-applicable",
   "role": "writer",
   "reason": "This small test fix does not need this stage."
  }
 ]
}
```

## Proof

- The ci_result tests pass 20 times in a row.
- `bee test --affected --base main` in the worktree is green.
