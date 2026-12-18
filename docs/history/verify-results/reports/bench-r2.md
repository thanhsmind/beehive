# Bench round 2: BEE-04 resume re-run and BEE-10 timing

Binary: built from 1105ecf5b (vr-28 clock fix, vr-31 standalone clone) in `.bee/tmp/vr31-target/release/bee`. Run from the store checkout. Rows are appended to `.bee/bench/runs.jsonl` of the store (rows 91-162).

## Commands

1. `bee bench run --tasks resume --setups sonnet --runs 3 --variants .bee/bench/variants/ablation.json` (batch b20261218184312708)
2. `bee bench run --tasks known-bug,feature,investigation,resume,retrieval --setups sonnet --runs 3 --variants .bee/bench/variants/routing.json` (batch b20261218185324717)
3. `bee bench run --tasks known-bug,feature,investigation,resume,retrieval --setups haiku --runs 3 --variants .bee/bench/variants/routing.json` (batch b20261218191508288)

## BEE-04: resume, clean context

Round 1 had 8 contaminated and 2 error rows for resume. Round 2 runs each task in a standalone clone (vr-31).

| Variant | Correct | Contaminated | Mean secs |
|---|---|---|---|
| baseline | 3/3 | 0 | 30 |
| no-preamble-reference | 3/3 | 0 | 30 |
| no-critical-digest | 3/3 | 0 | 37 |
| no-agents-bullets-and-leader-notes | 3/3 | 0 | 53 |

No variant lowers the pass rate on resume. Guard denies: 0 in every row. The sample is small (3 runs per variant). The round 1 result stays: no instruction group is proposed for removal.

## BEE-10: routing, time and quality

| Batch | Setup | Variant | Correct | Mean secs |
|---|---|---|---|---|
| 2 | sonnet | baseline | 14/15 | 25 |
| 2 | sonnet | complexity-routed (small model sonnet) | 15/15 | 22 |
| 3 | haiku | baseline | 13/15 (1 wrong, 1 error) | 27 |
| 3 | haiku | complexity-routed | 9/12 (2 wrong, 1 error) | 33 |
| 3 | sonnet | complexity-routed (large task routed up) | 3/3 | 20 |

Haiku alone passes 13/15 and haiku with routing 12/15. Sonnet passes 14/15 and 15/15. Haiku is not faster per run. The mandatory worker rule stays. Nothing here supports a change to it.

## Not measured

- Tokens: the `tokens` column is 0 for every row of round 1 and round 2 (162 rows). The meter reads the run transcript through the job's `activity.json`, and that path gives no tokens. The token comparison for BEE-10 is not measured. This is a named defect, not a result.
- Round 1 `secs` values stay 0. They were recorded before the vr-28 fix.
