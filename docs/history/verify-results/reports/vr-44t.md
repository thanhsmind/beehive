# vr-44t: independent check of vr-44 (bench report time not measured, source named)

Read when: you need to know whether `bee bench report` really leaves a run with no recorded time out of the secs mean, and takes a round 1 time from the right job directory.

Result: green. No finding against vr-44. The tester shares no context with the vr-44 implementer. No product code was changed, no bench run was started and no store file was written.

## What was read

- The vr-44 commit `ae4f479f74f1ed63aaee75f187420dcdaf64923d`, found with `git log --grep 'cell: vr-44$'`, and its diff of `packages/bee-rs/crates/bee/src/verbs/bench_group.rs` (`job_dir_secs`, `row_secs`, `secs_json`, `secs_note` and four new tests).
- `docs/history/verify-results/reports/vr-44.md` and `docs/history/verify-results/reports/bench-r3.md`.

## Cases

| # | Case | Command | Exit | Result |
|---|---|---|---|---|
| 1 | Build the binary | `cargo build --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee` | 0 | built `packages/bee-rs/target/release/bee` |
| 2 | Report on the store, read-only | `cd <store> && <worktree>/packages/bee-rs/target/release/bee bench report` | 0 | 27 lines. Every task/setup and variant line ends with `secs measured n/runs: runs.jsonl a, job-record b` |
| 3 | Store not written | `sha256sum .bee/bench/runs.jsonl` before and after cases 2 and 7 | 0 | `4bf5593c…539ec8` each time, and the mtime did not change |
| 4 | Round 1 times by hand, 9 rows | `jq -r .created_at job.json`, `jq -r '.event,.at' activity.json`, `date -d … +%s.%N`, difference in `awk` | 0 | see the table below: 7 rows give a time, and the 2 `Stop` rows give none |
| 5 | Whole report recomputed separately | `python3 -I /tmp/vr44t-scripts/recompute.py <store>` (reads `runs.jsonl`, and for each `secs` 0 row reads `job.json` and `activity.json` under `.bee/mailbox/bench-<batch>-<task>[-<variant>]-<setup>-<k>`) | 0 | all 10 task/setup lines and all 6 variant lines match the report in mean, min, max, measured count and both source counts |
| 6 | No unrecorded time is averaged as 0 | same script, plus `rg 'secs 0 '` on the report | 0 | 74 rows have `secs` 0. 72 take a job-record time and 2 are not measured. None of the measured values is 0. The lowest min in the report is 8 |
| 7 | Round 1 cells against bench-r3 | `bee bench report --batch b20261218085326107` and `--batch b20261218092027276` | 0 | the means and sources match bench-r3 (table below) |
| 8 | Cell verify | `PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- bench` | 0 | `test result: ok. 70 passed; 0 failed; 0 ignored; 0 measured; 6643 filtered out` |
| 9 | The new report tests by name | `cargo test --release … -p bee --bin bee -- bench_report` | 0 | `16 passed; 0 failed`. This includes the zero-secs, no-recorded-time, end-before-start and variant tests from vr-44 |

### Case 4: round 1 rows checked by hand

Time = `activity.json` `at` minus `job.json` `created_at`, both from the row's own job directory, rounded to the nearest second. Each of these rows has `secs` 0 in `runs.jsonl`.

| Job id | Last event | End minus start | Rounded |
|---|---|---|---|
| bench-b20261218085326107-known-bug-baseline-sonnet-2 | SessionEnd | 22.607 s | 23 |
| bench-b20261218085326107-feature-no-critical-digest-sonnet-1 | SessionEnd | 18.029 s | 18 |
| bench-b20261218085326107-investigation-no-preamble-reference-sonnet-2 | SessionEnd | 11.927 s | 12 |
| bench-b20261218085326107-retrieval-no-agents-bullets-and-leader-notes-sonnet-3 | SessionEnd | 15.998 s | 16 |
| bench-b20261218092027276-feature-baseline-sonnet-2 | SessionEnd | 13.664 s | 14 |
| bench-b20261218092027276-resume-complexity-routed-haiku-sonnet-1 | SessionEnd | 25.623 s | 26 |
| bench-b20261218092027276-retrieval-complexity-routed-haiku-haiku-1 | SessionEnd | 16.872 s | 17 |
| bench-b20261218085326107-resume-no-preamble-reference-sonnet-3 | Stop | 19.304 s | not measured |
| bench-b20261218085326107-resume-no-agents-bullets-and-leader-notes-sonnet-3 | Stop | 26.277 s | not measured |

The two `Stop` rows are the two not-measured rows that bench-r3 names. The report also leaves them out: `resume sonnet` shows `secs measured 34/36`, and `no-preamble-reference` and `no-agents-bullets-and-leader-notes` show `17/18` each. The separate script in case 5 reaches the same two job ids, with the reason `event=Stop`.

### Case 5: report lines and the separate recomputation

| Line | Report: secs and source counts | Recomputed |
|---|---|---|
| feature sonnet | 16 (8-20), 24/24, runs.jsonl 9, job-record 15 | same |
| investigation sonnet | 22 (8-128), 24/24, 8, 16 | same |
| known-bug sonnet | 21 (8-29), 24/24, 10, 14 | same |
| resume sonnet | 29 (8-100), 34/36, 24, 10 | same |
| retrieval sonnet | 16 (10-20), 24/24, 9, 15 | same |
| retrieval haiku | 17 (9-20), 6/6, 4, 2 | same |
| the four other haiku lines | 30, 25, 23, 47; runs.jsonl 6, job-record 0 each | same |
| baseline | 22 (8-60), 63/63, 38, 25 | same |
| complexity-routed | 26 (20-80), 30/30, 30, 0 | same |
| complexity-routed-haiku | 23 (8-128), 15/15, 5, 10 | same |
| no-agents-bullets-and-leader-notes | 24 (8-100), 17/18, 4, 13 | same |
| no-critical-digest | 20 (8-40), 18/18, 5, 13 | same |
| no-preamble-reference | 18 (8-30), 17/18, 6, 11 | same |

The job-record counts sum to 72 over the task/setup lines and to 72 over the variant lines. The measured counts sum to 160 of 162. Both match bench-r3. Before vr-44 the code was `unwrap_or(0)` over every row. On today's store that old rule gives `feature sonnet` a mean of 6 with min 0 (15 zeros counted), where the report now prints 16 (8-20).

### Case 7: round 1 cells against bench-r3

| Batch | Variant | Report | bench-r3 |
|---|---|---|---|
| …085326107 (ablation) | baseline | 17, 15/15, runs.jsonl 3, job-record 12 | 17 (15), 3 runs.jsonl, 12 job record |
| | no-preamble-reference | 15, 14/15, 3, 11 | 15 (14), 3, 11, 1 not measured |
| | no-critical-digest | 17, 15/15, 2, 13 | 17 (15), 2, 13 |
| | no-agents-bullets-and-leader-notes | 17, 14/15, 1, 13 | 17 (14), 1, 13, 1 not measured |
| …092027276 (routing) | baseline | 17, 15/15, 2, 13 | 17 (15), 2, 13 |
| | complexity-routed-haiku | 23, 15/15, 5, 10 | split by setup: sonnet 26 (12) 4/8 and haiku 14 (3) 1/2. Pooled, that is 5 and 10 |

## Notes

- The report's time source name for a row value is `runs.jsonl`, and bench-r3 writes "runs.jsonl secs". Both name the same source, so this is not a finding.
- The job-record time includes the job's start-up, as bench-r3 states. vr-44 neither claims nor fixes anything about that.
- Another session was editing this worktree during the check (`packages/bee-rs/crates/bee/src/verbs/verdict/authority.rs`, `packages/bee-rs/crates/bee/tests/verdict_authority.rs`, `docs/history/verify-results/reports/vr-43t.md`, and the directory `packages/bee-rs/target-vr43t/`). One `-- bench_report` run exited 101 while those files were being rebuilt. The rerun exited 0, and so did the final cell verify (case 8). The binary's total test count grew from 6710 (70 run, 6640 filtered) to 6713 (70 run, 6643 filtered) because those edits added tests. The bench tests were 70 in both runs. This commit holds only this report.
