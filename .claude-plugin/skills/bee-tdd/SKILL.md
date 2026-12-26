---
name: bee-tdd
description: >-
  Fix a bug red-first: show the reported failure through the cheapest path that exists, then fix. Use when the user asks for TDD, a failing test or a regression test, or the bug has a cheap local test target. Not the default for a new feature, or when the test path is unclear or costly.
metadata:
  version: '0.1'
  ecosystem: bee
---

# TDD Bug Fix

When fixing a bug with a clear, cheap test path, make the broken behavior executable before changing production code. The goal is one check that fails before the fix for the reported reason and passes after it. A command, journey, contract or test that exists already is enough; add a lasting case only for a real gap. When the user or a project rule asks for TDD or a new test, that request holds as written. `bee-principle-red-before-green` is the rule this skill carries out; read it for the why.

Do not force a test when it would be impractical. If the available test would require broad harness setup, brittle mocks, slow end-to-end infrastructure, production-only state, vague reproduction steps, or large unrelated fixture churn, skip adding a new test and use the closest useful verification instead.

In a bee cell the split of labor is the Tester contract in `bee-swarming`: the implementer writes the fix and the test edits it forces, and the one separate tester of the feature proves the result, adds only for a material gap, never edits product code, never breaks it on purpose, and returns a red result as `[BLOCKED]`. This skill is the method for a worker who holds both halves, outside a cell or in a `tiny` lane.

## Workflow

1. **Understand the bug.** Identify the intended behavior, current behavior, affected path, and smallest observable reproduction.
2. **Choose the cheapest executable check.** The red is the reported failure through the cheapest path that exists: a command, request, contract or test for that codepath. An end-to-end run waits for the affected proof before the merge (`.bee/expertise/behavior-acceptance.md`, "Three times to verify"). If no practical path is obvious, do not create one from scratch just to satisfy the workflow.
3. **Add a case only for a real gap.** When no existing path can show the bug, or the user or a project rule asks for TDD, write the smallest focused test that would have caught it. The test should encode intended behavior, not mirror the current implementation (`bee-principle-test-behavior-not-structure`).
4. **Watch the check fail before fixing.** Confirm it fails for the intended reason. If it passes or fails for an unrelated reason, correct the check or reproduction before editing the implementation.
5. **Fix the bug.** Make the smallest production change that satisfies the intended behavior while preserving nearby contracts.
6. **Rerun the same check.** Confirm it now passes.
7. **Run nearby validation.** Run relevant adjacent tests, type checks, lint, or scenario checks when the change has broader risk.

## If a Failing Test Is Impractical

Do not silently skip the regression step. When a command or journey that exists already is the red, name it; no new test is owed. When nothing that exists shows the failure and a failing test is impractical, say why before you fix, then choose the closest executable regression check available. Examples include a targeted script, manual reproduction command, browser automation, snapshot comparison, log assertion, or focused integration check. That check is the red: run it before the fix and again after, as `bee-principle-reproduce-first` says.

Prefer no new test over a bad test. A bad test is one that mostly tests mocks, encodes current implementation details, depends on timing or unrelated global state, needs expensive infrastructure for a small fix, or would be deleted immediately after proving the fix.

## Guardrails

- Do not change tests merely to match a wrong implementation.
- Do not weaken existing assertions unless the expected behavior has genuinely changed and the reason is clear.
- Keep the regression test focused on the bug; avoid broad fixture churn or unrelated coverage expansion.
- Do not add tests when the practical signal is weak; use manual or scripted verification and say why.
- If the bug is flaky, make the test deterministic where possible and document the signal being locked down.
- If the bug exposes a broader class of failures, first land the focused regression path, then consider additional sibling coverage.

## Final Response

Report the evidence, not just the outcome. Write "green" or "passing" only beside output from a run you just made.

- Name the failing-before check and the failure it produced.
- Name the passing-after run of that check and any nearby validation performed.
- If failing-before evidence could not be demonstrated, state why and describe the closest regression check used instead.

## Handoff

Fix and evidence delivered. Invoke bee-hive skill.
