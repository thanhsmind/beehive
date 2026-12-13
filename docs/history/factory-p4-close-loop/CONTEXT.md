# factory-p4-close-loop — Context

## Feature Boundary

This is phase P4 of the factory plan (`docs/history/research/warp-self-improving-factory-plan.md` § "P4 (r1: P3) — Close the loop", PBI `p-c59488e3`). A repeated failure becomes one drafted proposal (or a NO_CHANGE with a reason), the owner keeps Gate A (pick) and Gate B (diff), and after the fix merges bee reports `moved`, `not moved` or `too few runs`. The owner agreed that drafting runs unattended (plan r4, owner decision 2). P5 (benchmarks) is a separate feature.

## What exists today

- `bee eval run` groups the error events of its window by fingerprint and lists a candidate when a fingerprint has at least `eval.candidate_min_count` (default 10) events and no PBI title or condition of satisfaction holds it (`verbs/eval_group.rs`, factory-p1-eval-upkeep D6). The `bee-eval-upkeep` skill files one proposed PBI per candidate. The first scheduled run on 2026-12-13 filed 15 PBIs (`.bee/eval/20261213T054550Z.json`).
- `bee eval run` scores five L0 checks into `.bee/scores.jsonl` (factory-p3-scorers D3, D4).
- `bee upkeep due` computes the `eval` reasons `new_errors` and `unscored_closed_features` (`verbs/upkeep_group.rs`, factory-p1-eval-upkeep D3).
- `skills/bee-evolving/SKILL.md` runs Gate A over `bee feedback rank`, hands the fix to `bee-writing-skills`, and keeps Gate B and a manual push. It says it never auto-runs.
- `.bee/logs/timings.jsonl` holds one row per bee verb run; it is the exposure count for a failure rate.

## Locked Decisions

- D1: One proposal record, `bee-proposal/1`, in `.bee/eval/proposals.jsonl`, append-only events keyed by `key` (a ledger fingerprint, or `check:<id>` for an L0 check). Event kinds: `draft` (problem, change, evidence run ids, optional `branch`, optional `pbi`), `no_change` (reason, evidence), `merged` (commit, baseline), `verdict` (`moved`, `not_moved`, `too_few_runs` with the numbers). The fold of the events gives one state per key: `drafted`, `retired`, `merged`, `moved`, `not_moved`.
- D2: Verbs: `bee eval proposal add --key <k> --outcome draft|no_change --reason <text> [--change <text>] [--evidence <ids>] [--pbi <id>] [--branch <name>]`, `bee eval proposal merged --key <k> --commit <sha>`, `bee eval proposal list [--json]`. `add` refuses a key with an open draft or a merged record without a verdict; `merged` refuses a key with no draft.
- D3: Candidates. The P1 threshold `eval.candidate_min_count` is the plan's `failed_run_threshold`; there is one knob, not two. An L0 check whose failed rows in the window reach the same threshold is also a candidate, keyed `check:<id>`. A key with state `retired` is not a candidate until its window count after the `no_change` event reaches the threshold again (it recurs). A key with state `not_moved` is a candidate again, with the verdict numbers as evidence.
- D4: `bee eval run` reports `proposals_due`: the candidates and the filed fingerprints (a PBI holds them) that have no proposal record or whose state is `not_moved`. The `bee-evolving` drafting entry reads this list.
- D5: Baseline and verdict. `merged` stores the key's rate before the merge: events per 1000 timing rows over the 7 days before the commit time. `bee eval run` computes the rate after the merge once at least `eval.after_merge_min_runs` timing rows (default 500) exist after it. It appends a `verdict` event: `moved` when the after rate is at most `eval.moved_ratio` (default 0.5) times the baseline, `not_moved` otherwise. Until the exposure exists the report shows `too_few_runs` and writes no event. For a `check:<id>` key the rate is failed rows per scored row of that check. `--dry-run` writes nothing.
- D6: `bee upkeep due` gains two `eval` reasons: `clusters_at_threshold` when `proposals_due` has at least `eval.thresholds.clusters_at_threshold` keys (default 1), and `after_merge_checks_due` when at least `eval.thresholds.after_merge_checks_due` merged keys (default 1) have the exposure for a verdict and none yet.
- D7: `skills/bee-evolving/SKILL.md` gains a drafting entry for `proposals_due`. It may run unattended from the eval upkeep run (plan r4). For each key it drafts one proposal (problem, proposed change, evidence run ids, the owner surface) and records it with `bee eval proposal add`, or records `no_change` with a reason. It writes no source; a draft diff, when made, lives on a branch named in the record. Gate A (the owner picks a drafted proposal) and Gate B (the owner reviews the diff) stay manual and unchanged; after the fix merges, the leader runs `bee eval proposal merged`. The skill description changes from "never auto-runs" to name the one unattended entry.
- D8: `skills/bee-eval-upkeep/SKILL.md` gains the check step: read `proposals_due` and the verdicts from `bee eval run`, start the `bee-evolving` drafting entry for `proposals_due`, and mail waggledance when a `not_moved` verdict appears. A knowledge concept `docs/knowledge/areas/workflow-state/eval-proposals.md` states D1-D6.

### Agent's Discretion

Module and helper names, the text layout of the verbs, and test helper names.

## Read set

### Knowledge

| Concept | Why it matters |
|---------|----------------|
| `docs/knowledge/areas/workflow-state/eval-upkeep.md` | The eval kind, eval run and candidates. |
| `docs/knowledge/areas/workflow-state/eval-scores.md` | The score rows a `check:` key counts. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/verbs/eval_group.rs` | Eval run, candidates, report. |
| `packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs` | Eval reasons and config. |
| `packages/bee-rs/crates/bee/src/scores.rs` | Score rows. |
| `skills/bee-evolving/SKILL.md` | Gate A and Gate B. |

## Outstanding Questions

None.

## Deferred Ideas — trigger `free-text-feedback-clusters-land-factory__101d1bac`

- Free-text feedback clusters as candidates: phase P2 (`p-80c98fec`), trigger `free-text-feedback-clusters-land-factory__101d1bac`.
