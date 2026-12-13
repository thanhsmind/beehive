---
type: bee.area
title: Workflow State — eval proposals (bee-proposal/1 events and proposals_due and the baseline and after-merge verdict and the drafting entry and the check step)
description: "Why a repeated failure gets one append-only proposal record per key, how proposals_due is folded, why a retired key stays quiet until it recurs, where the baseline rate comes from, when a verdict is moved, not_moved or too_few_runs, and which step drafts without a human and which two gates stay manual."
tags: [workflow-state, eval-proposals, proposals-due, bee-proposal, proposal-add, proposal-merged, baseline, verdict, moved, not-moved, too-few-runs, drafting-entry]
timestamp: 2026-12-13
bee:
  id: workflow-state-eval-proposals
  lifecycle: active
  areas: [workflow-state]
  required_context: [areas/workflow-state/overview.md, areas/workflow-state/eval-upkeep.md]
  decisions: ["eval-check-key-fixes D1, D2 (docs/history/eval-check-key-fixes/CONTEXT.md)", "factory-p4-close-loop D1, D2, D3, D4, D5, D6, D7, D8 (docs/history/factory-p4-close-loop/CONTEXT.md)"]
  sources: [docs/history/factory-p4-close-loop/CONTEXT.md, docs/history/factory-p4-close-loop/plan.md, docs/history/research/warp-self-improving-factory-plan.md]
  authoritative_for: "workflow-state: the proposal record and its fold, proposals_due, the baseline and the after-merge verdict, the drafting entry of bee-evolving and the check step of bee-eval-upkeep"
  anchors: [packages/bee-rs/crates/bee/src/verbs/eval_proposals.rs, packages/bee-rs/crates/bee/src/verbs/eval_group.rs, packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs, skills/bee-evolving/SKILL.md, skills/bee-eval-upkeep/SKILL.md]
  verified_at: 2026-12-13
---

# Workflow State — eval proposals

Read when: you record or read a proposal with `bee eval proposal add`, `bee eval proposal merged` or `bee eval proposal list`, `bee eval run` lists `proposals_due` or `verdicts`, `bee upkeep due` gives `clusters_at_threshold` or `after_merge_checks_due`, or you need to know where a baseline rate came from.

## Purpose

[eval-upkeep.md](eval-upkeep.md) finds the failures that repeat and files a PBI for each. This concept covers what comes after: one drafted proposal (or a reason to change nothing) per repeated failure, the owner's two gates, and a number after the fix merges that says whether it moved. Phase P4 of the factory plan. P5 (benchmarks) is a separate feature.

## Proposal records

A repeated failure gets one append-only record in the proposals file under the eval store before the owner picks it at Gate A, and a baseline before anyone says a fix moved a number. The key is a ledger fingerprint, or `check:<id>` for an L0 check ([eval-scores.md](eval-scores.md)). No event stores a state: the state of a key is the last event that names it (a draft is `drafted`, a no_change `retired`, a merged `merged`, a verdict `moved` or `not_moved`), because a stored field would have to be kept in step with the events and would drift. The verbs write the text a caller gives them and call no model.

`add` refuses an empty reason, a key with an open draft (a no_change too, so one key never holds two live proposals) and a key merged without a verdict; `merged` refuses a key that is not `drafted`. A refusal writes nothing. The draft record has no owner field: the drafting entry puts the owner surface at the head of the change text.

## Due keys

`proposals_due` is one pure fold shared by `bee eval run` and by `bee upkeep due`, so the item and the report cannot disagree. A key is due when its window count reaches `eval.candidate_min_count` and it has no record or a `no_change` that has recurred, or when its state is `not_moved`. A `no_change` counts only events after the retire time, so a retired key stays quiet until it recurs. `drafted`, `merged` and `moved` keys are never due. A filed fingerprint is due without a record because the PBI that holds it is not a proposal. The threshold is the P1 knob, not a second one: two knobs for one idea would let the candidate list and the due list disagree.

## Baseline and verdict

`merged` stores the rate over the 7 days before the commit time read from git, not the clock of the call, so a late record still measures the window before the fix: error events per 1000 rows of the timings log for a fingerprint, failed rows per scored row for a check key (an `insufficient_evidence` row is not scored). With no exposure in the window the baseline is 0; that default is a guess, not a measured fact.

The verdict pass measures from the time `merged` was recorded and gates on timing rows for every key kind, a check key too, so one knob (`eval.after_merge_min_runs`) governs both; the rate itself is per key kind. Under that many rows the report shows `too_few_runs` and writes no event. At or over it, the verdict is `moved` when the after rate is at most `eval.moved_ratio` times the baseline and `not_moved` otherwise. A dry run reports the verdict and writes no event. A check key also needs `eval.thresholds.min_scored_after_merge` scored rows of its own check after the merge (default 20): a check with timing rows and no scored rows used to read as rate 0.0 and so as `moved`, which is exposure-free and proves nothing (eval-check-key-fixes D1). Calibration score rows count toward neither the window events nor the check rate (D2), because a calibration run's deliberate failures are not the live failure rate; they stay in `.bee/scores.jsonl` for `scores calibration status`. Fingerprint keys keep the timing-only gate. The upkeep reason `after_merge_checks_due` counts merged keys that already have the runs, which the next run turns into a verdict.

## The drafting entry and the check step

`bee-evolving` step 7 is the one entry of that skill that may run unattended, and the owner agreed to it (plan r4, owner decision 2). It drafts the record and stops. Gate A (the owner picks a drafted proposal) and Gate B (the owner reviews the diff) stay manual and unchanged, so a draft is an agenda item and never a decision; a draft diff lives on a branch named in the record and the entry never edits the working branch. The leader, not the entry, records `merged` after the fix lands, because only the leader knows the merge happened.

`bee-eval-upkeep` step 5 is the check: it reads `proposals_due` and `verdicts` from the run, starts the drafting entry once for the due keys, and mails waggledance when a `not_moved` verdict appears. Rejected: a drafting step that also records `merged` when it sees the commit; it would let an unattended run act on a Gate B approval it never saw.

## Decisions

- factory-p4-close-loop D1 — one record `bee-proposal/1`, append-only events per key, state folded from the last event.
- factory-p4-close-loop D2 — the verbs `bee eval proposal add`, `merged` and `list` and what each refuses.
- factory-p4-close-loop D3 — candidates share the one `eval.candidate_min_count` threshold; a check key counts too; a retired key waits for recurrence; a `not_moved` key is a candidate again.
- factory-p4-close-loop D4 — `bee eval run` reports `proposals_due`.
- factory-p4-close-loop D5 — the baseline at `merged` and the verdict once `eval.after_merge_min_runs` rows exist.
- factory-p4-close-loop D6 — the upkeep reasons `clusters_at_threshold` and `after_merge_checks_due`.
- factory-p4-close-loop D7 — the drafting entry of `bee-evolving`; Gate A and Gate B unchanged.
- factory-p4-close-loop D8 — the check step of `bee-eval-upkeep` and this concept.
