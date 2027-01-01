---
name: bee-tdd
description: >-
  Fix a bug red-first: show the reported failure through the cheapest path that exists, then fix. Use when the user asks for TDD, a failing test or a regression test, or the bug has a cheap local test target. Not the default for a new feature, or when the test path is unclear or costly.
metadata:
  version: '0.1'
  ecosystem: bee
---

# TDD Bug Fix

For a bug with a clear, cheap test path, make the broken behavior executable before you change production code: one check that fails before the fix for the reported reason and passes after it. A command, journey, contract or test that exists already is enough; add a lasting case for a real gap, or a test that protects a behavior worth keeping, most of all a unit test of pure logic in memory. No change must add one. When the user or a project rule asks for TDD or a new test, that request holds as written. `bee-principle-red-before-green` is the rule this skill carries out; read it for the why.

In a bee cell the split of labor is the Tester contract in `bee-swarming`: the implementer writes the fix and the test edits it forces, and on `standard`, `high-risk` and hard-gate work the one separate tester of the feature proves the result, adds only for a material gap, never edits product code, and returns a red result as `[BLOCKED]`. This skill is the method for a worker who holds both halves, outside a cell or in a `tiny` or `small` lane.

## Workflow

1. **Understand the bug.** Identify the intended behavior, current behavior, affected path, and smallest observable reproduction.
2. **Choose the cheapest executable check.** The red is the reported failure through the cheapest path that exists: a command, request, contract or test for that codepath. An end-to-end run waits for the affected proof before the merge (`.bee/expertise/behavior-acceptance.md`, "Three times to verify"). If no practical path is obvious, do not create one from scratch just to satisfy the workflow.
3. **Add a case for a real gap.** When no existing path can show the bug, when the user or a project rule asks for TDD, or when a test would protect a behavior worth keeping, write the smallest focused test that would have caught it. The test encodes intended behavior, not the current implementation (`bee-principle-test-behavior-not-structure`).
4. **Watch the check fail before fixing.** It must fail for the intended reason. If it passes or fails for an unrelated reason, correct the check or reproduction before you edit the implementation.
5. **Fix the bug** with the smallest production change that gives the intended behavior and keeps nearby contracts.
6. **Rerun the same check** and confirm that it passes. Then run the existing checks that the change affects.

## If a Failing Test Is Impractical

Do not force a test, and do not silently skip the regression step. Add no new test when the practical signal is weak, or when the test would need broad harness setup, brittle mocks, slow end-to-end or other expensive infrastructure for a small fix, production-only state, vague reproduction steps or large unrelated fixture churn. Prefer no new test over a bad test: one that mostly tests mocks, encodes current implementation details, depends on timing or unrelated global state, or would be deleted right after it proves the fix.

When a command or journey that exists already is the red, name it; no new test is owed. When nothing that exists shows the failure, say why before you fix, then use the closest executable regression check available, a script or a manual reproduction included. That check is the red: run it before the fix and again after, as `bee-principle-reproduce-first` says.

## Guardrails

- Do not change tests merely to match a wrong implementation.
- Do not weaken existing assertions unless the expected behavior has genuinely changed and the reason is clear.
- Keep the regression test focused on the bug; avoid broad fixture churn or unrelated coverage expansion.
- If the bug is flaky, make the test deterministic where possible and document the signal being locked down.

## Final Response

Report the evidence, not just the outcome. Write "green" or "passing" only beside output from a run you just made.

- Name the failing-before check and the failure it produced.
- Name the passing-after run of that check and any nearby validation performed.
- If failing-before evidence could not be demonstrated, state why and describe the closest regression check used instead.

## Handoff

Fix and evidence delivered. Invoke bee-hive skill.
