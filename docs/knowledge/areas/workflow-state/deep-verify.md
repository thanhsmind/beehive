---
type: bee.area
title: "Workflow State — deep verify range and the two marks (bee deep-verify, upkeep kind deep, risk_first, check refused)"
description: "Why bee deep-verify keeps a schedule mark and a risk mark, why a hole moves no mark, what a malformed row in .bee/deep-verify.jsonl does, and why the kind deep is outside the default bee upkeep due list."
tags: [workflow-state, deep-verify, upkeep-due, risk-paths, release-gate]
timestamp: 2026-12-24
bee:
  id: workflow-state-deep-verify
  lifecycle: active
  areas: [workflow-state]
  required_context: [areas/workflow-state/overview.md]
  decisions: ["c34b9bb9, 10fdb241, f725d98c (docs/history/deep-verify-stage/CONTEXT.md)"]
  sources: [docs/history/deep-verify-stage/CONTEXT.md, docs/history/deep-verify-stage/plan.md]
  authoritative_for: "workflow-state: the deep verify store, its two marks, the release check and the deep upkeep kind"
  anchors: [packages/bee-rs/crates/bee/src/verbs/deep_verify.rs, packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs]
  verified_at: 2026-12-23
  verified_commit: c92ff178640c4a2023fe20f6519f70f469af12c6
---

# Workflow State — deep verify marks

Read when: `bee deep-verify check` warned or refused, `range` shows paths under `risk_first` that do not go away, or `bee upkeep due --kind deep` stays due after a run.

## Verbs

`bee deep-verify start`, `bee deep-verify range`, `bee deep-verify record`, `bee deep-verify void` and `bee deep-verify check`. All of them use the store of the main checkout, so a bot in a fresh worktree and the release see one history. Flags are in `--help`.

## Why two marks

One mark cannot say both "what did the schedule reach" and "which risky code has no deep run": a serious fault must hand the risky code to the next run without repeating the whole schedule range. A run whose `from` is after a mark leaves commits nobody looked at, so it moves that mark not at all.

The risk mark starts at the newest release tag and the schedule mark at HEAD, so the risk mark starts behind. An `all` run from the schedule mark leaves a hole for the risk mark. Only a run from `bee deep-verify range --risk` (or one that starts at or before the risk mark) moves it. Until then `unverified_risk` stays due.

## Damage and escape

A row that does not parse counts for nothing and makes `check` fail under `before_release`, because it could be the serious run or the void that holds a mark back. It has no id to void. `start --again` is the audited way out: rows that were damaged before a standing `--again` row no longer count. A plain `start` refuses on a damaged store with no baseline, since a fresh baseline at HEAD would skip commits.

`start --again` keeps the old risk mark when the new history still holds it, so a needless `--again` cannot hide risky code of an earlier release.

## Outside the default upkeep list

The general upkeep loop hands each due item to a project leader, and the owner sets a schedule of their own for this pass. So the item shows only with `--kind deep`.
