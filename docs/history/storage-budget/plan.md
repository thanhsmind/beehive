---
artifact_contract: bee-plan/v2
mode: high-risk
---

# Plan: Storage budget for the test data, the cache and the logs of bee

## Summary

Each project that uses bee gets fixed limits. A test runs in a folder that bee owns, stops at the limit, and gives its space back.

Mode: `high-risk` — 3 risk flags: public-contracts, cross-platform, covered-contract-change.
Why this is the least workflow that protects the work: the feature removes files, so a second person proves what it does not remove.
Playbook: skills/bee-planning/playbooks/feature/feature.md.
architect skipped: the run folder of the verdict runner already gives the shape (owner, lock, meter).
tutorial skipped: docs/handbook/storage-budget.md is the page of the caller.

## Requirements (from CONTEXT.md)

- D1: see CONTEXT.md. Cells: sb-1, sb-2, sb-3, sb-6
- D2: see CONTEXT.md. Cells: sb-1, sb-2, sb-6
- D3: see CONTEXT.md. Cells: sb-1, sb-5, sb-6
- D4: see CONTEXT.md. Cells: sb-1, sb-4, sb-6
- D5: see CONTEXT.md. Cells: sb-1, sb-5, sb-6
- D6: see CONTEXT.md. Cells: sb-1, sb-6
- D7: see CONTEXT.md. Cells: sb-4, sb-6
- D8: see CONTEXT.md. Cells: sb-2, sb-6
- D9: see CONTEXT.md. Cells: sb-1, sb-2, sb-6
- D10: see CONTEXT.md. Cells: sb-3, sb-6
- D11: see CONTEXT.md. Cells: sb-1, sb-2, sb-6
- D12: see CONTEXT.md. Cells: sb-4, sb-5, sb-6

## Load-bearing claims

A `read` row quotes the line at its anchor.

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | A file lock proves life across sandboxes; the code has it. | read | packages/bee-rs/crates/bee/src/verbs/verdict/scratch.rs:268 | file.try_lock()?; |
| 2 | The test runner starts a command with no limit. | read | packages/bee-rs/crates/bee/src/verbs/test_runner.rs:656 | .output(); |
| 3 | The old sweep skips a folder with no feature record. | read | packages/bee-rs/crates/bee/src/verbs/tmp_group.rs:408 | (false, Some("absent_no_before")) |

## Approach

One module holds limits, charge, run and reclaim, and each entry point calls it. Rejected: a longer `bee tmp sweep`, because it works after the damage and knows no owner. A file system quota, because it needs rights that an account does not have. A service, because the function must work without waggledance.

## Waves

sb-1. Then sb-2, sb-3 and sb-5. Then sb-4. Then sb-6 on the committed candidate.

## Role assignments

```json
{
 "schema_version": "1.0",
 "runtime": "claude",
 "roster_sha256": "d4e696dbde7989d6388dacce3fd7057cb3a6935b46024b79698596a46f6f41d3",
 "stages": [
  {
   "stage": "implementation",
   "classification": "required",
   "role": "code",
   "reason": "sb-1 to sb-5"
  },
  {
   "stage": "independent-test",
   "classification": "required",
   "role": "test",
   "reason": "sb-6"
  },
  {
   "stage": "advisor-check",
   "classification": "required",
   "role": "advisor",
   "reason": "One read-only consult on the contract before the build"
  },
  {
   "stage": "no-read",
   "classification": "not-applicable",
   "role": "read",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-docs",
   "classification": "not-applicable",
   "role": "docs",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-deploy",
   "classification": "not-applicable",
   "role": "deploy",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-plan",
   "classification": "not-applicable",
   "role": "plan",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-extraction",
   "classification": "not-applicable",
   "role": "extraction",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-generation",
   "classification": "not-applicable",
   "role": "generation",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-review",
   "classification": "not-applicable",
   "role": "review",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-supervisor",
   "classification": "not-applicable",
   "role": "supervisor",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-lane-1",
   "classification": "not-applicable",
   "role": "lane-1",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-lane-2",
   "classification": "not-applicable",
   "role": "lane-2",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-lane-3",
   "classification": "not-applicable",
   "role": "lane-3",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-facts-gaps",
   "classification": "not-applicable",
   "role": "hat-facts-gaps",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-risks",
   "classification": "not-applicable",
   "role": "hat-risks",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-value",
   "classification": "not-applicable",
   "role": "hat-value",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-alternatives",
   "classification": "not-applicable",
   "role": "hat-alternatives",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-user-impact",
   "classification": "not-applicable",
   "role": "hat-user-impact",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-design",
   "classification": "not-applicable",
   "role": "design",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-writer",
   "classification": "not-applicable",
   "role": "writer",
   "reason": "No job of this feature needs this role."
  }
 ]
}
```

## Cells

- sb-1: managed run, limits, reclaim, status, audit.
- sb-2: shared cache.
- sb-3: logs.
- sb-4: entry points and guard.
- sb-5: core journeys.
- sb-6: independent proof.

## Risk map

| Component | Risk | Lands in | Proof |
|---|---|---|---|
| A removal of a file that bee did not make | HIGH | sb-1 | sb-6 with a link, a foreign file and a live run |
| A limit that hides a test | HIGH | sb-1, sb-4 | sb-6 reads the exit code and the record |
| A project blocked after an upgrade | HIGH | sb-4 | sb-6 with old data above the limit |
