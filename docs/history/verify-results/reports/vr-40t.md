# vr-40t — independent check of vr-40 (BEE-04, BEE-10)

Read when: you need to know whether the bench-r3 token, pass and guard-deny numbers match the store, and whether `bee bench report` shows unmeasured tokens as not measured.

- Cell under test: vr-40, commit b63339825 (`git log --grep 'cell: vr-40$'`).
- Files vr-40 changed: `packages/bee-rs/crates/bee/src/verbs/bench_group.rs`, `docs/knowledge/areas/workflow-state/bench.md`, `docs/history/verify-results/reports/bench-r3.md`, `docs/history/verify-results/reports/vr-40.md`.
- Tester checkout: worktree `wt/verify-results` at 2b82611fc. Another cell had uncommitted edits in this worktree (`verbs/verdict/*`, `tests/verdict_*`). They do not touch `bench_group.rs`, and the built binary includes them.
- Store read: `/mnt/data/Projects/goglbe/beehive/.bee/bench/runs.jsonl` (162 rows) and `.bee/mailbox/bench-*/job.json` and `activity.json`, read only. No bench run was started and no store file was written. A sha256 over `runs.jsonl`, every bench `job.json` and every `activity.json` was the same before and after the `bee bench report` runs (`fbbceb90…cf18`).

## Result

**Green for what vr-40 claims.** All 17 rows I checked by hand match. All 16 bench-r3 table rows match a recomputation over all 162 rows, in every column. No row with missing usage shows as 0, in bench-r3 or in `bee bench report`. Every time cell in bench-r3 names its source. The cell verify passes.

There is one finding, outside vr-40's diff: the secs column of `bee bench report` counts a round 1 `secs: 0` as a real time (see Findings).

## Cases

| # | Case | Command | Exit | Result |
|---|---|---|---|---|
| 1 | Cell verify | `cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- bench` | 0 | 66 passed, 0 failed, 6640 filtered out |
| 2 | Hand check: tokens of 17 rows against `job.json` `usage` | `python3 -I /tmp/vr40t/rows.py . "<17 picks>"` (cwd store) | 0 | 17/17 agree (see table) |
| 3 | Recompute all 16 bench-r3 table rows over all 162 rows | `python3 -I /tmp/vr40t/sums.py .` (cwd store) | 0 | 16/16 agree in pass, tokens measured, input, output, cache read, cache write, total, guard denies, mean secs and time source counts |
| 4 | Store-wide facts bench-r3 states | inline `python3 -I -` over `runs.jsonl` and `job.json` (cwd store) | 0 | all hold (see below) |
| 5 | `bee bench report --batch <b>` for each of the 5 batches | `target/release/bee bench report --batch <b>` (cwd store) | 0 ×5 | tokens measured 60/60, 30/30, 12/12, 30/30, 30/30; per-variant output and cache read match bench-r3 |
| 6 | `bee bench report` and `--json` over all batches | `target/release/bee bench report`, `… --json` (cwd store) | 0, 0 | `tokens measured in 162 of 162 rows`; JSON keys `batch, rows, variants, tokens_measured, footer`; each row carries `measured` |
| 7 | Store unchanged by the report | sha256 before and after cases 5 and 6 | — | identical |
| 8 | Missing usage is not shown as 0 | fixture `/tmp/vr40t/fx` (own `git init`): one all-0 row with no job record, one row with null counts and source `none`, one row with real tokens; `bee bench report --batch bfx` and `bee bench report` | 0, 0 | `output not measured \| cache_read not measured … tokens measured 0/2`; pooled: mean output 2115 from the one measured row, `tokens measured 1/3` |
| 9 | Build of the binary under test | `cargo build --release --manifest-path packages/bee-rs/Cargo.toml -p bee` | 0 | built |
| 10 | Round proof: clippy and the whole suite | `cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings && cargo test --release --no-fail-fast --manifest-path packages/bee-rs/Cargo.toml` | 0 | clippy clean; 66 test binaries, 7484 passed, 0 failed, 51 ignored; the test build printed 11 rustc warnings (`bee` bin test target), none fatal |

### Case 2: rows checked by hand

Job id prefix `bench-`. "row" = the `tokens` field of `runs.jsonl`, "record" = the `usage` field of `job.json` (source `claude-transcript` for all of them).

| Job id | Row tokens (in/out/cr/cw) | Record usage (in/out/cr/cw) | Value bench-r3 uses | Agrees |
|---|---|---|---|---|
| b…085326107-known-bug-baseline-sonnet-1 | 14/2115/117957/11339 | 14/2115/117957/11339 | row | yes |
| b…085326107-feature-no-preamble-reference-sonnet-2 | 8/1553/60611/11618 | same | row | yes |
| b…085326107-investigation-no-critical-digest-sonnet-3 | 12/1851/101498/13408 | same | row | yes |
| b…085326107-resume-no-agents-bullets-and-leader-notes-sonnet-3 | 12/2511/100569/13418 | 10/2216/79264/12552 | row | yes, one of the two named in vr-40 |
| b…085326107-resume-no-preamble-reference-sonnet-3 | 12/2070/97516/12765 | 10/1832/76907/11856 | row | yes, one of the two named in vr-40 |
| b…092027276-retrieval-complexity-routed-haiku-haiku-1 | 10/3040/71870/20598 | same | row | yes |
| b…092027276-known-bug-complexity-routed-haiku-sonnet-2 | 10/2033/79366/11473 | same | row | yes |
| b…092027276-investigation-baseline-sonnet-3 | 8/1449/59051/11445 | same | row | yes |
| b…184312708-resume-baseline-sonnet-1 | 0/0/0/0 | 18/2792/177120/19789 | record | yes |
| b…184312708-resume-no-agents-bullets-and-leader-notes-sonnet-1 | 0/0/0/0 | 14/2404/124957/11127 | record | yes |
| b…184312708-resume-no-critical-digest-sonnet-2 | 0/0/0/0 | 18/3409/177975/20213 | record | yes |
| b…184312708-resume-no-preamble-reference-sonnet-3 | 0/0/0/0 | 16/2717/140957/15509 | record | yes |
| b…185324717-feature-complexity-routed-sonnet-1 | 0/0/0/0 | 6/1125/38236/9452 | record | yes |
| b…185324717-retrieval-baseline-sonnet-2 | 0/0/0/0 | 8/1037/51139/9009 | record | yes |
| b…191508288-known-bug-complexity-routed-haiku-3 | 0/0/0/0 | 12/4588/99367/11831 | record | yes |
| b…191508288-retrieval-complexity-routed-sonnet-1 | 0/0/0/0 | 6/934/38285/8007 | record | yes |
| b…191508288-resume-baseline-haiku-2 | 0/0/0/0 | 18/5096/233835/30509 | record | yes |

This covers all 5 batches, both rounds and all 7 variants (baseline, the 3 ablations, complexity-routed-haiku, complexity-routed), on both setups. Pass outcome and guard denies for these rows were read from the same `runs.jsonl` line and go into case 3.

### Case 3: recompute

The script groups by batch, variant and setup. It takes the row tokens when any count is above 0, and the record usage otherwise. It counts outcome `correct` over rows, sums `guard_denies`, and takes time from `secs` when above 0. Otherwise it uses `activity.json` `at` minus `job.json` `created_at` when the last event is `SessionEnd`, and leaves the row unmeasured when it is not. Rounded to whole numbers, all 16 rows equal bench-r3. One value sits at .50: R2 batch 3 complexity-routed haiku cache read is 187500.50 and bench-r3 prints 187500, which is round-half-even. That is a rounding convention, not an error.

### Case 4: store-wide facts

- 90 round 1 rows have non-zero tokens and 72 round 2 rows are all 0. No row carries `tokens.source`.
- All 162 job records have complete usage. `total_tokens` equals the sum of the four counts in every record.
- Every record has `cost_usd` null, `cost_basis` `subscription` and source `claude-transcript`.
- Exactly 2 rows differ from their record: the two round 1 resume `error` rows above. The last activity event of both is `Stop`, so both have no end time. This matches the 2 unmeasured time rows bench-r3 names.
- Time sources: 16 round 1 and 72 round 2 rows come from `secs`, 72 round 1 rows from the job directory, and 2 are not measured. That makes 160 of 162, as bench-r3 says.
- The non-correct R1 ablation rows are 5 `contaminated` and 2 `error`, with no `wrong`. This bears out bench-r3's "the lower counts come from contaminated and error rows".
- The prose percentages hold: 1906/1845 = +3.3%, 144506/181428 = -20.4%, 143863/181428 = -20.7%, 153050/90208 = +69.7%.

## Findings

- **`bee bench report` counts `secs: 0` as a measured time.** Round 1 rows were written with `secs` 0 before the vr-28 fix, which means no time was recorded. The report puts these zeros into the secs mean and min. For batch b20261218085326107, baseline shows `secs 3 (0-28)` where bench-r3, using job directory times, has 17. The secs column also names no source. This is the same flaw vr-40 fixed for tokens, now in time. The behaviour predates vr-40: its diff touches no secs logic, and bench-r3 works around it by hand. It does not make any vr-40 claim false. It needs its own cell, which is out of scope here.
- Rounding to whole numbers is round-half-even (187500.50 becomes 187500). Not a defect.

## What was not done

- No product code, test or assertion was changed. No bench run was started. No store file was written.
- The runner path (`run_one` writing null with source `none`) was not exercised live, because that would need a new bench run. It is covered by the unit tests in case 1: `bench_run_with_no_job_record_and_no_transcript_usage_writes_null_tokens_with_source_none`, `bench_error_row_before_the_launch_has_null_tokens_not_zero` and `bench_run_takes_tokens_from_the_job_record_and_records_its_source`.
