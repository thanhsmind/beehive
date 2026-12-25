---
type: bee.area
title: "Workflow State — the deep verify stage: affected tests before a release, the two marks, the test_impact map"
description: "Why deep checks are a separate scheduled stage, why the test_impact map lives in the config, why bee deep-verify keeps a schedule mark and a risk mark, why a hole moves no mark, what a malformed row in .bee/deep-verify.jsonl does, and why the kind deep is outside the default bee upkeep due list."
tags: [workflow-state, deep-verify, upkeep-due, risk-paths, release-gate]
timestamp: 2026-12-24
bee:
  id: workflow-state-deep-verify
  lifecycle: active
  areas: [workflow-state]
  required_context: [areas/workflow-state/overview.md]
  decisions: [deep-verify-stage D1-D7 (docs/history/deep-verify-stage/CONTEXT.md)]
  sources: [docs/history/deep-verify-stage/CONTEXT.md, docs/history/deep-verify-stage/plan.md]
  authoritative_for: "workflow-state: the deep verify store, its two marks, the release check and the deep upkeep kind"
  anchors: [packages/bee-rs/crates/bee/src/verbs/deep_verify.rs, packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs]
  verified_at: 2026-12-23
  verified_commit: c92ff178640c4a2023fe20f6519f70f469af12c6
---

# Workflow State — the deep verify stage

Read when: `bee deep-verify check` warned or refused, `range` shows paths under `risk_first` that do not go away, or `bee upkeep due --kind deep` stays due after a run.

## Why a separate stage

A release was slow because each one paid for heavy checks that look from many angles. The owner split them (deep-verify-stage D1, D5): before a merge and a release, local tests cover the affected code, and one light tester serves one feature. The attack on the contracts is a separate pass that a scheduled bot runs. It blocks no release by default (D6), and it never starts by itself after a release. A fault it finds goes before new work, and a serious one goes to the owner at once (D7). With `before_release`, a run with ordinary faults only holds no release.

A `blocked` run moves no mark, also when it reports a serious fault. So with `before_release` such a row can fail to hold a release. This is a known gap (backlog p-5c62af91).

## Why the map lives in the config

The map from paths to test commands is the config key `test_impact`, written by the project. Rejected: a dependency graph from the compiler, because other projects use other languages. Rejected: a generated impact registry, which bee had and retired with the Node runtime. The map changes what counts as proof, so `.bee/config.json` is a shared path in code: a change of the map runs the full suite. The merge door reads the map of the main checkout, so a branch cannot narrow its own proof. For a code file, a hole in the map costs run time and never a false green (D2). A document is not a code file: one that no rule names selects nothing, so the map must name each document that a test reads.

## Verbs

`bee deep-verify start`, `bee deep-verify range`, `bee deep-verify record`, `bee deep-verify void` and `bee deep-verify check`. All of them use the store of the main checkout, so a bot in a fresh worktree and the release see one history. Flags are in `--help`.

## Why two marks

One mark cannot say both "what did the schedule reach" and "which risky code has no deep run": a serious fault must hand the risky code to the next run without repeating the whole schedule range. A run whose `from` is after a mark leaves commits nobody looked at, so it moves that mark not at all.

The risk mark starts at the newest release tag and the schedule mark at HEAD, so the risk mark starts behind. An `all` run from the schedule mark leaves a hole for the risk mark. Only a run from `bee deep-verify range --risk` (or one that starts at or before the risk mark) moves it. Until then `unverified_risk` stays due.

## A wrong value is never a clean answer

A `risk_paths` written as one string once read as no globs, so `check` said that nothing waited, also under `before_release`. A value of the wrong form now counts as an answer that cannot be trusted. An absent or empty list is a real choice and stays clean.

A finished `all` run delays the deep upkeep item only when its range can hold a commit: `from` is an ancestor of `to` and differs from it. Else a swapped or empty range quiets the schedule with nothing checked. `record` refuses a swapped range. An equal one is still accepted and counts for no cadence.

## Damage and escape

A row that does not parse counts for nothing and makes `check` fail under `before_release`, because it could be the serious run or the void that holds a mark back. It has no id to void. `start --again` is the audited way out: rows that were damaged before a standing `--again` row no longer count. A plain `start` refuses on a damaged store with no baseline, since a fresh baseline at HEAD would skip commits.

`start --again` writes a new schedule mark at HEAD. It keeps the old risk mark only when that mark is at or before the newest `v*` tag (HEAD when there is no tag). Else the risk mark takes the tag. So a needless `--again` does not move the risk mark past a release, and cannot hide risky code of an earlier release.

## Outside the default upkeep list

The general upkeep loop hands each due item to a project leader, and the owner sets a schedule of their own for this pass. So the item shows only with `--kind deep`.
