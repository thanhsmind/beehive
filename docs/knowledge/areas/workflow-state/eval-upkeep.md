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
  anchors: [packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs, packages/bee-rs/crates/bee/src/verbs/eval_group.rs, packages/bee-rs/crates/bee/src/verbs/eval_l0.rs, packages/bee-rs/crates/bee/src/verbs/eval_proposals.rs, packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs, packages/bee-rs/crates/bee/src/verbs/report_scores.rs, skills/bee-eval-upkeep/SKILL.md]
  verified_at: 2026-12-13
---

# Workflow State — eval upkeep

Read when: `bee upkeep due` shows an `eval` item and you need to know why it is due or what `l1` means, or `bee eval run` made a report you want to read.

## Purpose

The error ledger ([error-ledger.md](error-ledger.md), [error-ledger-reader.md](error-ledger-reader.md)) counts failures, and nobody reads it on a schedule. The `eval` kind is the fifth kind of `bee upkeep due`: it says when the ledger has grown enough to be worth a pass, and the skill `bee-eval-upkeep` is the pass. Phase P1 of the factory plan makes the candidate list without a model. Phase P3 added the L0 checks and the L1 scorers on the same run ([eval-scores.md](eval-scores.md)); the L1 bound below is the one they obey.

## The kind and its reasons

`eval` is modelled on `curator`: a config block with an `enabled` flag that is off by default, a cadence, and thresholds. The item is present only when the flag is `true`. Defaults and fallbacks are in `docs/config-reference.md` under `eval.*`; this concept does not repeat them.

- Reason `new_errors` — the error events with a timestamp after the last `eval-upkeep` audit row reach the threshold. The events are the same merged set `bee report errors` reads, so a hook crash or a stalled job counts.
- Reason `unscored_closed_features` — the usage files of features closed after that row reach the threshold.
- With no `eval-upkeep` row, every event and every closed feature counts.
- Inside the cadence window after the last row, the reasons move to `info` as `cadence_not_elapsed` and the item is not due, as for `curator`.

The last run of a kind is the newest audit row of its audit kind, so the `eval-upkeep` row that `bee eval run` appends is the mark that clears the signal. Without it the next scheduler tick dispatches the pass again.

## The L1 bound

The `eval` item JSON carries `l1: {min_hours, last_at, allowed, next_at}`. `allowed` is true when there is no `eval-l1` audit row or the newest is `min_hours` or more old. The floor on `min_hours` is 24: the reader treats a lower value as 24, and `bee config set` refuses a lower value, or one that is not a whole number, so a model-scored step cannot be put on a tight loop by a config typo.

The bound is a separate audit kind and not a flag on an `eval-upkeep` row because an audit row holds a note and no typed fields; a typed home keeps the bound a query and not a string match. Rejected: one `eval-upkeep` row carrying `l1: true`. `bee eval run` writes no `eval-l1` row. Only the L1 step of the skill does, after it sends a reviewer, so `allowed` stays true until a step has run.

## bee eval run and the report

`bee eval run [--json] [--dry-run]` reads the error events after the last `eval-upkeep` row (all of them when there is none) and groups them by fingerprint. Each group carries count, code, surface, source, first and last seen, and the features it touched. A group is marked `new` when no earlier report in the eval directory lists its fingerprint, and `filed` when a backlog item's title or condition of satisfaction contains it.

A candidate is a group in the window with a count at least `eval.candidate_min_count` that is not filed. That is why the skill puts the fingerprint in the title or the condition of satisfaction of the PBI it files: it is the only link the next run has between a failure and the item that owns it. The report also lists the features closed since the last row and the P0b exit numbers of the window: the share of `cli-refusal` rows whose code is not `unclassified`, and the share that carry a feature. A share over zero rows is `null`, never zero.

Without `--dry-run` the verb writes one report, `bee-eval-report/1`, to a file named by the UTC stamp (`YYYYMMDDTHHMMSSZ`, so three runs in one day do not collide), and appends one `eval-upkeep` row whose note starts with `candidates` or `clean`, then the counts and the report path. A second run in the same second refuses and overwrites nothing. With `--dry-run` it writes nothing. It works when `eval.enabled` is `false`: the flag gates the schedule, not the verb, so the owner can measure on demand.

The field layout of the report is in `eval_group.rs`; read the code, not this concept, for a field name.

## Scoring

`bee eval run` also scores the closed features of its window and reports the `l1` block. The score row, the five L0 checks, the scorer files, calibration, the L1 step and `bee report scores` are in [eval-scores.md](eval-scores.md). Read that concept when a re-run adds no score row, the `l1` sample is empty, or `bee report scores` prints `too few runs`.

## The skill

`bee-eval-upkeep` is started by a scheduler or the owner and runs the verb, runs the L1 step when it is allowed, names a surface owner for each candidate from the code that emits the failure, files one proposed PBI per candidate, and sends waggledance mail only when a candidate exists. It edits no source, skill, scorer or doctrine file, approves no gate, and writes bee state only through the CLI. The calibration procedure is in the skill. Whether the waggledance tick dispatches every due kind, `eval` included, is waggledance code and was not known when this was written: check `waggledance upkeep daily --dry-run` before relying on the schedule.

## Proposal records

Read when: you record or read a proposal with `bee eval proposal add`, `bee eval proposal merged` or `bee eval proposal list`, or you need to know where a baseline rate came from.

A repeated failure gets one append-only record in the proposals file under the eval store before the owner picks it at Gate A, and a baseline before anyone says a fix moved a number. The key is a ledger fingerprint, or `check:<id>` for an L0 check. No event stores a state: the state of a key is the last event that names it (a draft is `drafted`, a no_change `retired`, a merged `merged`, a verdict `moved` or `not_moved`), because a stored field would have to be kept in step with the events and would drift. The verbs write the text a caller gives them and call no model.

`add` refuses an empty reason, a key with an open draft (a no_change too, so one key never holds two live proposals) and a key merged without a verdict; `merged` refuses a key that is not `drafted`. A refusal writes nothing. `merged` stores the rate over the 7 days before the commit time read from git, not the clock of the call, so a late record still measures the window before the fix: error events per 1000 rows of the timings log for a fingerprint, failed rows per scored row for a check key (an `insufficient_evidence` row is not scored). With no exposure in the window the baseline is 0; that default is a guess, not a measured fact. Decisions: factory-p4-close-loop D1 and D2 (`docs/history/factory-p4-close-loop/CONTEXT.md`).

Read when: `bee eval run` lists `proposals_due` or `verdicts`, or `bee upkeep due` gives `clusters_at_threshold` or `after_merge_checks_due`.

`proposals_due` is one pure fold shared by the run and by `bee upkeep due`, so the item and the report cannot disagree: a key is due when its window count reaches `eval.candidate_min_count` and it has no record or a `no_change` that has recurred, or when its state is `not_moved`. A `no_change` counts only events after the retire time, so a retired key stays quiet until it recurs. `drafted`, `merged` and `moved` keys are never due. A filed fingerprint is due without a record because the PBI that holds it is not a proposal. The verdict pass measures from the time `merged` was recorded and gates on timing rows for every key kind, a check key too, so one knob (`eval.after_merge_min_runs`) governs both; the rate itself is per key kind. A dry run reports the verdict and writes no event. The upkeep reason `after_merge_checks_due` counts merged keys that already have the runs, which the next run turns into a verdict. Decisions: factory-p4-close-loop D3 to D6.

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
