---
type: bee.area
title: Workflow State — eval upkeep (the eval kind of bee upkeep due; the L1 bound; bee eval run and its bee-eval-report/1)
description: "Why bee upkeep due has an eval kind, which reasons make it due, why the L1 bound is its own eval-l1 audit kind, and what bee eval run reads, groups, writes and records when it makes a candidate list from the error ledger without a model."
tags: [workflow-state, eval-upkeep, upkeep-due, eval-run, eval-l1, candidate, bee-eval-report]
timestamp: 2026-12-13
bee:
  id: workflow-state-eval-upkeep
  lifecycle: active
  areas: [workflow-state]
  required_context: [areas/workflow-state/overview.md]
  decisions: ["factory-p1-eval-upkeep D1, D2, D3, D4, D5, D6, D7, D8, D9 (docs/history/factory-p1-eval-upkeep/CONTEXT.md)"]
  sources: [docs/history/factory-p1-eval-upkeep/CONTEXT.md, docs/history/factory-p1-eval-upkeep/plan.md, docs/history/research/warp-self-improving-factory-plan.md]
  authoritative_for: "workflow-state: the eval upkeep kind, its reasons, the L1 bound, the eval-l1 audit kind, bee eval run and the eval report"
  anchors: [packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs, packages/bee-rs/crates/bee/src/verbs/eval_group.rs, packages/bee-rs/crates/bee/src/verbs/eval_l0.rs, packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs, packages/bee-rs/crates/bee/src/verbs/report_scores.rs, skills/bee-eval-upkeep/SKILL.md]
  verified_at: 2026-12-13
---

# Workflow State — eval upkeep

Read when: `bee upkeep due` shows an `eval` item and you need to know why it is due or what `l1` means, `bee eval run` made a report you want to read, or you are adding the L0 or L1 scorers and need to know what the eval kind already holds.

## Purpose

The error ledger ([error-ledger.md](error-ledger.md), [error-ledger-reader.md](error-ledger-reader.md)) counts failures, and nobody reads it on a schedule. The `eval` kind is the fifth kind of `bee upkeep due`: it says when the ledger has grown enough to be worth a pass, and the skill `bee-eval-upkeep` is the pass. Phase P1 of the factory plan uses no model. The checks and scorers that would need one are later phases (trigger `factory-p3-scorers-lands-the-l0-checks-t__101d1bac`), and the report and the L1 bound are built now so those phases add a writer and no reader.

## The kind and its reasons

`eval` is modelled on `curator`: a config block with an `enabled` flag that is off by default, a cadence, and thresholds. The item is present only when the flag is `true`. Defaults and fallbacks are in `docs/config-reference.md` under `eval.*`; this concept does not repeat them.

- Reason `new_errors` — the error events with a timestamp after the last `eval-upkeep` audit row reach the threshold. The events are the same merged set `bee report errors` reads, so a hook crash or a stalled job counts.
- Reason `unscored_closed_features` — the usage files of features closed after that row reach the threshold.
- With no `eval-upkeep` row, every event and every closed feature counts.
- Inside the cadence window after the last row, the reasons move to `info` as `cadence_not_elapsed` and the item is not due, as for `curator`.

The last run of a kind is the newest audit row of its audit kind, so the `eval-upkeep` row that `bee eval run` appends is the mark that clears the signal. Without it the next scheduler tick dispatches the pass again.

## The L1 bound

The `eval` item JSON carries `l1: {min_hours, last_at, allowed, next_at}`. `allowed` is true when there is no `eval-l1` audit row or the newest is `min_hours` or more old. The floor on `min_hours` is 24: the reader treats a lower value as 24, and `bee config set` refuses a lower value, or one that is not a whole number, so a model-scored step cannot be put on a tight loop by a config typo.

The bound is a separate audit kind and not a flag on an `eval-upkeep` row because an audit row holds a note and no typed fields; a typed home keeps the bound a query and not a string match. Rejected: one `eval-upkeep` row carrying `l1: true`. The P1 code writes no `eval-l1` row. Only the L1 scorer of a later phase does (trigger `factory-p3-scorers-lands-the-l0-checks-t__101d1bac`), so `allowed` is always true until then.

## bee eval run and the report

`bee eval run [--json] [--dry-run]` reads the error events after the last `eval-upkeep` row (all of them when there is none) and groups them by fingerprint. Each group carries count, code, surface, source, first and last seen, and the features it touched. A group is marked `new` when no earlier report in the eval directory lists its fingerprint, and `filed` when a backlog item's title or condition of satisfaction contains it.

A candidate is a group in the window with a count at least `eval.candidate_min_count` that is not filed. That is why the skill puts the fingerprint in the title or the condition of satisfaction of the PBI it files: it is the only link the next run has between a failure and the item that owns it. The report also lists the features closed since the last row and the P0b exit numbers of the window: the share of `cli-refusal` rows whose code is not `unclassified`, and the share that carry a feature. A share over zero rows is `null`, never zero.

Without `--dry-run` the verb writes one report, `bee-eval-report/1`, to a file named by the UTC stamp (`YYYYMMDDTHHMMSSZ`, so three runs in one day do not collide), and appends one `eval-upkeep` row whose note starts with `candidates` or `clean`, then the counts and the report path. A second run in the same second refuses and overwrites nothing. With `--dry-run` it writes nothing. It works when `eval.enabled` is `false`: the flag gates the schedule, not the verb, so the owner can measure on demand.

The field layout of the report is in `eval_group.rs`; read the code, not this concept, for a field name.

## L0 scoring inside the run (factory-p3-scorers D3, D4, D8)

Read when: a re-run of `bee eval run` or `bee eval backfill` adds no score row, a check has no row for a subject, or the `l1` block shows an empty sample.

- `eval_l0.rs` holds one pure function per check and the (check, subject) dedupe. The run reads the score store before it appends, and it appends only after the report file is created, so a refused same-second run writes no score row.
- The per-role token line is `report_outcomes::l0_facts`, which calls the same `outliers()` as `bee report outcomes --outliers`. The line is the rounded threshold, so a job a hair above the unrounded line can pass. Never copy the math into a second place.
- Rejected: scoring the sessions of closed features only. Guard rows carry no job and often no feature, so that rule would leave `no-guard-fight` empty; the run scores the sessions of ledger rows inside the window.
- An `insufficient_evidence` L0 row stores score 0 and passed false. Count by `label`, never by `passed`, or insufficient rows enter a pass rate.
- The `l1` sample is empty when the bound is closed or the scorer is not calibrated; a scorer file that does not parse shows status `invalid` with its error.

## Reading the scores (factory-p3-scorers D9)

Read when: `bee report scores` prints `too few runs`, an agreement share looks wrong, or a calibration row seems missing from a pass rate.

- A pass rate needs 10 counted runs (passed plus failed), in the total and again in each window; below that the report prints `too few runs`, never a percentage. The 4 windows are consecutive spans of `--window`, newest first, ending now.
- Calibration rows (`calibration: true`) are left out of every count and of agreement: they grade hand-picked cells, so they would skew a pass rate and make agreement circular. This is the reader's choice, not a locked decision; revisit it if calibration runs should show.
- Agreement compares one row per cell (the newest) with known rework. A cell absent from the cell store is skipped, because its label is unknown. Known bad reads `trace.reopened_for_rework` truthy or any `NEEDS_REVISION` in `trace.semantic_judge`, in live and archived cells; `reopened_at` is not counted, as D9 names only the first.
- Agreement is shown only for a check whose rows are all cell-scope.

## The skill

`bee-eval-upkeep` is started by a scheduler or the owner and runs the verb, names a surface owner for each candidate from the code that emits the failure, files one proposed PBI per candidate, and sends waggledance mail only when a candidate exists. It edits no source, skill or doctrine file, approves no gate, and writes bee state only through the CLI. Whether the waggledance tick dispatches every due kind, `eval` included, is waggledance code and was not known when this was written: check `waggledance upkeep daily --dry-run` before relying on the schedule.

## Decisions

- factory-p1-eval-upkeep D1 — a fifth kind `eval`, skill `bee-eval-upkeep`, audit kind `eval-upkeep`.
- factory-p1-eval-upkeep D2 — the `eval` config block, off by default.
- factory-p1-eval-upkeep D3 — the two reasons and the cadence rule.
- factory-p1-eval-upkeep D4 — the L1 bound and the `eval-l1` audit kind.
- factory-p1-eval-upkeep D5 — `bee config set` refuses an `l1_min_hours` below the floor.
- factory-p1-eval-upkeep D6 — `bee eval run` groups, marks and lists candidates without a model.
- factory-p1-eval-upkeep D7 — one report and one audit row per live run.
- factory-p1-eval-upkeep D8 — the skill and its boundaries.
- factory-p1-eval-upkeep D9 — the docs this concept and the config reference carry.
