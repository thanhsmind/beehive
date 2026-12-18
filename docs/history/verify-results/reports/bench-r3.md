# Bench round 3: BEE-04 and BEE-10 with measured tokens

Source: the 162 rows of `.bee/bench/runs.jsonl` of the store and the job records `.bee/mailbox/bench-<batch>-<task>-<variant>-<setup>-<k>/job.json` (field `usage`). No bench run was started for this report and no row was edited. Every number below is a mean over the rows named in its measured count; a row with no recorded value is left out and named in the last section.

## How each column is read

- Tokens: a row whose `tokens` are all 0 (every row of round 2) takes `usage` from its job record (`input`, `output`, `cache_read`, `cache_write`, `total_tokens`; source `claude-transcript` inside the record, shown by `bee bench report` as `job-record`). A row with non-zero tokens (every row of round 1) keeps the counts already in `runs.jsonl`; their total is the sum of the four counts. For 88 of those 90 rows the job record agrees with the row. For the two round 1 resume rows listed below the job record is lower (for example output 1832 against 2070); the row value is used there. Round 1 reached `runs.jsonl` before the field `tokens.source` existed, so those rows carry no source.
- Time: the `secs` of the row when it is above 0. A round 1 row has `secs` 0 (recorded before the vr-28 fix); its time is `activity.json` `at` of the `SessionEnd` event minus `job.json` `created_at`, taken from the job's own directory (`job.json` and `activity.json`). It includes the job's start-up before the agent works, so it overstates the run. A round 1 row whose last event is `Stop` (job idle, not ended) has no end timestamp and is not measured.
- Guard denies: the sum of `guard_denies` in the rows, as recorded.
- Pass: rows with outcome `correct` over rows in the cell. Contaminated, error and wrong rows count as not correct.

## BEE-04: ablation (one variant drops one instruction group)

### Rounds 1 and 2

| Round | Variant | Setup | Pass | Tokens measured | Input | Output | Cache read | Cache write | Total | Guard denies | Mean secs (rows) | Time source |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| R1 ablation | baseline | sonnet | 14/15 | 15/15 | 11 | 1845 | 88006 | 12756 | 102617 | 1 | 17 (15) | 3 runs.jsonl secs, 12 job record |
| R1 ablation | no-preamble-reference | sonnet | 12/15 | 15/15 | 10 | 1906 | 84577 | 13268 | 99762 | 0 | 15 (14) | 3 runs.jsonl secs, 11 job record, 1 not measured |
| R1 ablation | no-critical-digest | sonnet | 14/15 | 15/15 | 11 | 1903 | 89489 | 13189 | 104592 | 0 | 17 (15) | 2 runs.jsonl secs, 13 job record |
| R1 ablation | no-agents-bullets-and-leader-notes | sonnet | 13/15 | 15/15 | 10 | 1870 | 82843 | 11897 | 96621 | 1 | 17 (14) | 1 runs.jsonl secs, 13 job record, 1 not measured |
| R2 ablation (resume) | baseline | sonnet | 3/3 | 3/3 | 17 | 2750 | 160711 | 17949 | 181428 | 0 | 30 (3) | 3 runs.jsonl secs |
| R2 ablation (resume) | no-preamble-reference | sonnet | 3/3 | 3/3 | 15 | 2375 | 126680 | 15436 | 144506 | 0 | 30 (3) | 3 runs.jsonl secs |
| R2 ablation (resume) | no-critical-digest | sonnet | 3/3 | 3/3 | 16 | 3009 | 155459 | 21004 | 179488 | 0 | 37 (3) | 3 runs.jsonl secs |
| R2 ablation (resume) | no-agents-bullets-and-leader-notes | sonnet | 3/3 | 3/3 | 15 | 2415 | 127031 | 14402 | 143863 | 0 | 53 (3) | 3 runs.jsonl secs |

Round 1 ran 5 tasks with 3 runs per variant (15 rows per cell). Round 2 re-ran only `resume`, 3 runs per variant, in standalone clones. Round 1 and round 2 cells are not the same task set and are not pooled.

What the measured tokens show: in round 1 no variant costs more output tokens than the baseline by more than 4 percent (baseline 1845, the three variants 1870 to 1906); the pass counts differ by at most 2 of 15 and the lower counts come from contaminated and error rows, not from wrong answers. In round 2 (resume only) every variant passes 3/3. The no-preamble-reference and no-agents-bullets-and-leader-notes variants use about 20 percent less total tokens than the baseline in round 2 (144506 and 143863 against 181428), on 3 runs each. Three runs per cell do not separate a 20 percent gap from run-to-run noise, so this is a direction to re-measure and not a result.

## BEE-10: routing

### Rounds 1 and 2

| Round | Variant | Setup | Pass | Tokens measured | Input | Output | Cache read | Cache write | Total | Guard denies | Mean secs (rows) | Time source |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| R1 routing | baseline | sonnet | 13/15 | 15/15 | 10 | 1866 | 86611 | 13254 | 101742 | 0 | 17 (15) | 2 runs.jsonl secs, 13 job record |
| R1 routing | complexity-routed-haiku | sonnet | 10/12 | 12/12 | 12 | 2132 | 98961 | 13444 | 114548 | 1 | 26 (12) | 4 runs.jsonl secs, 8 job record |
| R1 routing | complexity-routed-haiku | haiku | 3/3 | 3/3 | 12 | 3169 | 100707 | 15355 | 119243 | 0 | 14 (3) | 1 runs.jsonl secs, 2 job record |
| R2 routing, batch 2 | baseline | sonnet | 14/15 | 15/15 | 10 | 1610 | 77004 | 11583 | 90208 | 0 | 25 (15) | 15 runs.jsonl secs |
| R2 routing, batch 2 | complexity-routed | sonnet | 15/15 | 15/15 | 9 | 1429 | 68232 | 11094 | 80764 | 0 | 22 (15) | 15 runs.jsonl secs |
| R2 routing, batch 3 | baseline | haiku | 13/15 | 15/15 | 14 | 3674 | 134127 | 15234 | 153050 | 0 | 27 (15) | 15 runs.jsonl secs |
| R2 routing, batch 3 | complexity-routed | haiku | 9/12 | 12/12 | 16 | 4814 | 187500 | 19575 | 211906 | 0 | 33 (12) | 12 runs.jsonl secs |
| R2 routing, batch 3 | complexity-routed | sonnet | 3/3 | 3/3 | 7 | 1059 | 49465 | 8463 | 58994 | 0 | 20 (3) | 3 runs.jsonl secs |

In round 1 the routing variant `complexity-routed-haiku` sent 3 of 15 runs to haiku and 12 to sonnet; the table keeps those two setups apart.

What the measured tokens show: haiku alone (round 2 batch 3 baseline) uses more total tokens per run than sonnet alone (153050 against 90208, 70 percent more) because it needs more input and cache read. Routed haiku uses more still (211906) with 9/12 correct. Sonnet routed passes 15/15 with total 80764 against 90208 for the sonnet baseline at 14/15. The measured cost does not support routing work to haiku. It is a token count, not a bill: `cost_usd` is null in every record (`cost_basis` subscription), so no price is derived.

## Not measured

- Tokens: measured for all 162 of 162 rows. No row is left out of a token mean.
- Time: 160 of 162 rows have a time (72 round 2 rows and 16 round 1 rows from `runs.jsonl` `secs`, the other 72 round 1 rows from the job directory's start and end timestamps). 2 rows are not measured: `bench-b20261218085326107-resume-no-preamble-reference-sonnet-3` and `bench-b20261218085326107-resume-no-agents-bullets-and-leader-notes-sonnet-3`. Both are error rows whose job ended on a `Stop` event with no `SessionEnd`, so the job directory holds a start and no end.
- Sandbox re-run: not needed to fill any token cell. The two time cells belong to error rows of a 15-row cell that already has 13 or 14 measured times, so a re-run would not change a mean in a way the decision depends on. A sandbox re-run is needed only for what this report does not cover: exact run time for round 1 (the job record time includes start-up) and a larger sample than 3 runs per cell for the round 2 token differences named above.
