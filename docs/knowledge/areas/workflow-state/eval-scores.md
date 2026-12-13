---
type: bee.area
title: Workflow State — eval scores (bee-score/1 rows and the L0 checks and the L1 scorers with calibration and the L1 step and bee report scores)
description: "Why scores.jsonl holds two layers, which five L0 checks run without a model, why an insufficient_evidence row never counts in a pass rate, how a scorer file is calibrated before it may sample, what one L1 step does, and why bee report scores prints too few runs."
tags: [workflow-state, eval-scores, scores-jsonl, bee-score, l0, l1, scorer, calibration, rubric-sha, insufficient-evidence, too-few-runs]
timestamp: 2026-12-13
bee:
  id: workflow-state-eval-scores
  lifecycle: active
  areas: [workflow-state]
  required_context: [areas/workflow-state/overview.md, areas/workflow-state/eval-upkeep.md]
  decisions: ["factory-p3-scorers D1, D2, D3, D4, D5, D6, D7, D8, D9, D10 (docs/history/factory-p3-scorers/CONTEXT.md)"]
  sources: [docs/history/factory-p3-scorers/CONTEXT.md, docs/history/factory-p3-scorers/plan.md, docs/history/research/warp-self-improving-factory-plan.md]
  authoritative_for: "workflow-state: the score row, the L0 checks, the L1 scorer files and their calibration, the L1 step and bee report scores"
  anchors: [packages/bee-rs/crates/bee/src/scores.rs, packages/bee-rs/crates/bee/src/verbs/scores_group.rs, packages/bee-rs/crates/bee/src/verbs/eval_l0.rs, packages/bee-rs/crates/bee/src/verbs/eval_group.rs, packages/bee-rs/crates/bee/src/verbs/report_scores.rs, packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs, packages/bee-rs/crates/bee/src/errors.rs, .bee/scorers/test-quality.md, .bee/scorers/efficiency.md, skills/bee-eval-upkeep/SKILL.md]
  verified_at: 2026-12-13
---

# Workflow State — eval scores

Read when: you read `bee report scores` and need to know what a number means, a re-run of `bee eval run` or `bee eval backfill` adds no score row, a scorer shows `uncalibrated` or an empty sample, or you want to add or change a scorer.

## Purpose

[eval-upkeep.md](eval-upkeep.md) says when the error ledger is worth a pass. This concept says how bee scores finished work, so that a fix to a skill or a guard can move a number. Scoring has two layers. L0 checks read the stores and use no model; they run on every `bee eval run`. L1 scorers ask a reviewer model, on a sample, and only after the scorer agrees with hand labels. Phase P4 (close the loop) is a separate feature and reads these rows; this concept does not cover it.

## The score row and the ledger link (D1, D2)

- One row type, `bee-score/1`, in the score store `scores.jsonl` under `.bee/`. One module owns the type and the one append writer, and a verb is the only writer. The field list is in `scores.rs`; read the code for a field name.
- Why D1 sits here: an L0 check on a cell needs the ledger rows of that cell, and no writer sets `cell` on an error row. A row with no `job` takes it from `BEE_HERDING_JOB_ID`, and the reader maps a job to its cell, role and feature through `.bee/mailbox/<job>/job.json`. Old rows stay as written.
- Count by `label`, never by `passed`. An `insufficient_evidence` L0 row stores score 0 and passed false, so a count of `passed` would treat it as a failure.

## The five L0 checks (D3, D4)

- Each check is a pure function over parsed store data and gives `pass`, `fail` or `insufficient_evidence`. The checks are `no-flail` (cell), `clean-close` (feature), `proof-recorded` (cell), `no-guard-fight` (session) and `tokens-in-band` (job). The rules are in `eval_l0.rs`.
- Two names differ from the research plan, on purpose. `proof-recorded` replaces `proof-ran`: the stores cannot show a command running, only the proof the cap recorded. `tokens-in-band` replaces `cost-in-band`: most jobs carry no cost, and the only per-role outlier line is on tokens.
- `clean-close` does not fail a feature on a gate the owner set to false: a gate row whose note names a human actor is an owner rejection, counted apart and named in the reason, because the owner saying no is not agent rework (eval-check-key-fixes D3). A false set by `auto` or with no actor still fails. The outcomes report keeps its own reopen count, which includes owner rejections, so the two numbers differ on purpose. Boundary: the actor is read from the trailing ` by <actor>` of the audit note, so a note without it counts as a rework reopen.
- The per-role token line is `report_outcomes::l0_facts`, which calls the same `outliers()` as `bee report outcomes --outliers`. The line is the rounded threshold, so a job a hair above the unrounded line can pass. Never copy the math into a second place.
- Rejected: scoring only the sessions of closed features. Guard rows carry no job and often no feature, so `no-guard-fight` would stay empty. The run scores the sessions of ledger rows inside the window.
- L0 rows are unique per (check, subject). `bee eval run` scores the features closed in its window and appends only the pairs not yet scored; `bee eval backfill --since <ts>` does the same for features closed since `<ts>`. Both are idempotent, and `--dry-run` writes nothing. The run appends only after its report file is created, so a refused same-second run writes no score row.

## The L1 scorer files (D5, D6)

- A scorer is a file `.bee/scorers/<id>.md`. Its frontmatter holds the scope (cell roles), the labels, the passing score, the sampling rate and `self_improvement`; the body is the rubric. `scores.rs` parses it. Two ship: `test-quality` (scope `test`, sampling 0.5) and `efficiency` (scope `code`, `test`, `docs`, sampling 0.2).
- Every scorer has the label `insufficient_evidence` at the passing score. A reviewer that cannot see the evidence says so and the cell does not count as a failure. The parser refuses a file without that label.
- Every rubric asks for a reason of 1 to 3 sentences that names the dominant waste, a rough count and the fixable cause.
- `test-quality` asks, per new test, which production change makes it fail and whether another test catches it. `efficiency` grades against a competent engineer with the same tools and counts a mistake that a skill or a check should have prevented.
- `rubric_sha` is the first 12 hex of sha256 over the file bytes, and every L1 row carries it. A rubric edit changes it.
- The model comes from the dispatch payload and is passed to `bee scores record --model`. It is never read from the scorer file. `bee scores record` refuses an unknown scorer, an unknown label and an empty reason, takes `score` from the label and sets `passed` from the passing score. `--from-text <path>` records every fenced `json score` block of a reply in one call, and a bad block means nothing is written.
- `self_improvement` is false on both. Turning it on is the owner's call after the owner agrees the failures are real.

## Calibration (D7)

- A scorer may sample only when it is `calibrated`. Hand labels live in `.bee/scorers/<id>/calibration.jsonl`, written by `bee scores calibration add`. `bee scores calibration status` compares the newest `calibration: true` row per labeled cell, for the current `rubric_sha`, with the labels.
- The thresholds were set before the first run: 20 labeled cells with a current row, at least 16 agreeing, and at most 2 cells labeled passing scored failing. Otherwise the scorer is `uncalibrated` and the output gives the numbers.
- A rubric edit changes `rubric_sha`, so old rows stop counting and the scorer is `uncalibrated` again. This is the reason the skill never edits a rubric inside the pass.
- The status prints how many labels have `by: owner`. The plan has the leader label the cells and the owner check about 5; the count lets a reader see whether the owner did.
- Evidence for a label is the judge and rework record of the cell: a `NEEDS_REVISION` in `trace.semantic_judge`, or `trace.reopened_for_rework`, marks a cell known bad.

## The L1 step (D8, D10)

- `bee eval run` reports `l1: {allowed, scorers: [{id, rubric_sha, status, sample}]}`. `sample` lists cells of the window's closed features whose role is in the scorer scope, picked when the first 8 hex of sha256(cell id, scorer id) read as a fraction fall below `sampling_rate`. The pick is a pure function of the ids, so a re-run gives the same sample.
- `sample` is empty when the L1 bound is closed or the scorer is not calibrated. A scorer file that does not parse shows status `invalid` with its error.
- The skill `bee-eval-upkeep` sends one reviewer per scorer per step, records the reply with `bee scores record --from-text`, then writes one `eval-l1` audit row. A calibration run is an L1 step and obeys the same bound of one step in 24 hours. The skill writes the row even when a reply was refused; this is the skill's choice and not a locked decision, made so that a bad reply cannot start a second model step inside the same 24 hours.
- The reviewer is dispatched with `--kind reviewer --role review`. The plan named `--role scorer`, which is refused today (`role_not_configured`); role models are governed config that only the owner edits. `review` runs on a different tier than the code workers, which keeps a scorer from grading its own tier kindly.

## Reading the scores (D9)

- `bee report scores [--window 7d]` prints per check and scorer the layer, runs, passed, failed, insufficient and the pass rate, and the pass rate of each of the last 4 windows.
- A pass rate needs 10 counted runs (passed plus failed), in the total and again in each window. Below that it prints `too few runs`, never a percentage. The 4 windows are consecutive spans of `--window`, newest first, ending now.
- Calibration rows (`calibration: true`) are left out of every count and of agreement: they grade hand-picked cells, so they would skew a pass rate and make agreement circular. This is the reader's choice, not a locked decision; revisit it if calibration runs should show.
- Agreement compares one row per cell (the newest) with known rework. A cell is known bad when it has a `NEEDS_REVISION` judge entry or `trace.reopened_for_rework`, in live and archived cells. `reopened_at` is not counted, as D9 names only the first. A cell absent from the cell store is skipped, because its label is unknown. Agreement counts known-bad cells scored failing and other cells scored passing, and is shown only for a check whose rows are all cell-scope.

## Not yet decided

- Shipping scorer files to host projects through onboarding. A scorer file is a beehive file today.
- A `scorer` role in team config. Until the owner adds one, the reviewer role stands in.
- Whether the waggledance tick dispatches the eval skill on its schedule is waggledance code and was not checked here.

## Decisions

- factory-p3-scorers D1 — an error row takes its `job` from `BEE_HERDING_JOB_ID`, and the reader maps job to cell, role and feature.
- factory-p3-scorers D2 — one score row `bee-score/1` in the score store, one module, a verb as the only writer.
- factory-p3-scorers D3 — five L0 checks, each pure, each `pass`, `fail` or `insufficient_evidence`.
- factory-p3-scorers D4 — L0 rows are unique per (check, subject); `bee eval run` and `bee eval backfill` are idempotent.
- factory-p3-scorers D5 — a scorer is a file with labels, a rubric and an `insufficient_evidence` label at the passing score; two ship.
- factory-p3-scorers D6 — `bee scores record` appends L1 rows and takes the score from the label.
- factory-p3-scorers D7 — calibration: 20 labeled cells, 16 agreeing, at most 2 false fails, reset by a rubric edit.
- factory-p3-scorers D8 — one L1 step per scorer through a reviewer dispatch, bounded to once in 24 hours.
- factory-p3-scorers D9 — `bee report scores` with `too few runs` under 10 runs and agreement with known rework.
- factory-p3-scorers D10 — the skill gains the score step and the calibration procedure, and this concept states D1 to D9.
