# vr-9t — independent check of vr-9 (BEE-09, D11)

Read when: you need to know whether `bee report errors --by origin` and the `bee backlog fix-at close` replay are proven, and what the independent check found.

- Cell under test: vr-9, commit 07f0bd5fd (`git log --grep 'cell: vr-9$'`).
- Files vr-9 changed: `packages/bee-rs/crates/bee/src/verbs/report_errors.rs`, `packages/bee-rs/crates/bee/src/verbs/backlog.rs`, `docs/knowledge/areas/workflow-state/error-ledger-reader.md`.
- Tester checkout: worktree `wt/verify-results` at 581e58c7c. Other cells had uncommitted edits in this worktree (knowledge verbs, session_preamble, reservations flags). They do not touch the two files under test.

## Result

**Red.** The cell verify passes. But the real-store read shows a counting defect: `--by origin` drops distinct detector and hook-crash events. Per the cell rule, a red result is a finding. I recorded it and stopped. I did not fix product code and did not add tests.

## Verify (the cell's own command)

| Command | Exit | Tests |
|---|---|---|
| `cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee report_errors` | 0 | 18 passed, 0 failed, 6639 filtered out |
| `cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee fix_at` | 0 | 80 passed, 0 failed, 6577 filtered out |

## Real-store read (copy, read only)

I copied the files the reader opens from `/mnt/data/Projects/goglbe/beehive` to `/tmp/vr9t/store`:

- `.bee/logs/{errors,hooks,timings}.jsonl`
- `.bee/supervisor/events.jsonl`
- each `.bee/mailbox/*/job.json`
- `docs/knowledge`

Then I ran `git init` in the copy. Nothing was written to the real store. `bee report errors` has no `--root` flag (exit 1, `unknown flag --root`), so I ran each command with its working directory set to the copy.

`bee report errors --by origin --json` exits 0 and reports 2290 events in 5 groups:

| Origin | Count | Recovered | Top source / code / surface |
|---|---|---|---|
| framework | 1279 | 0 | hook-crash / hook_crash / activity |
| agent | 494 | 212 | stop-block / claims / Stop |
| guard_denied | 398 | 0 | guard-deny / worker_guard / worker-guard |
| environment | 99 | 0 | tool-failure / tool_exit_code / Bash |
| requirement | 20 | 15 | cli-refusal / missing_gate_preview_for_feature / state gate |

Other figures from the same output:

- Unclassified: 102 of 2290 (4.5%).
- cli-refusal rows with a feature: 241 of 404.
- No group carries a pattern id. `--by pattern` puts all 2290 rows in `(none)`.

`bee report errors --by source --json --limit 50` on the same copy (exit 0) reports **4890** events:

| Source | Count |
|---|---|
| detector | 2232 |
| hook-crash | 1647 |
| cli-refusal | 404 |
| guard-deny | 398 |
| stop-block | 96 |
| tool-failure | 59 |
| job-stall | 40 |
| worker-status | 14 |

## Acceptance cases

| # | Case (D11 / vr-9 action) | Proof | Result |
|---|---|---|---|
| 1 | Each source maps to its origin: agent (cli-refusal, worker-status, stop-block), framework (hook-crash, detector, bee-raised tool-failure), environment (external tool-failure, job-stall), requirement (missing/required/no_spec code) | `report_errors_by_origin_maps_each_source_to_its_origin`; real store: agent 494 = 384 cli-refusal + 96 stop-block + 14 worker-status; requirement 20 + 384 = 404 cli-refusal; environment 99 = 59 tool-failure + 40 job-stall | pass |
| 2 | A correct guard deny never counts as a crash; hook_crash stays framework | `report_errors_by_origin_keeps_guard_denials_out_of_the_crash_counts`; real store: guard_denied 398 = source guard-deny 398 | pass |
| 3 | Origin counts cover every row | real store: origin total 2290 against source total 4890; framework 1279 against hook-crash 1647 + detector 2232 = 3879 | **fail, 2600 rows dropped** |
| 4 | A row that matches a critical pattern signature shows the pattern id | `report_errors_by_origin_shows_the_matched_pattern_ids` sets `pattern` by hand. The `run` path that tags rows for origin is not exercised. The real store has no matching row. | pass (unit only), end-to-end not proven |
| 5 | fix-at close replays the recorded guard_cmd and records the exit code | `backlog_fix_at_close_replays_the_recorded_guard_cmd_and_records_the_exit_code` | pass |
| 6 | Close refused when the recorded replay is red now, and nothing is written | `backlog_fix_at_close_refuses_when_the_recorded_replay_is_red_now` | pass |
| 7 | Replay is the recorded command, never caller free text | `backlog_fix_at_close_refuses_a_caller_command_that_is_not_the_recorded_replay` | pass |
| 8 | Close refused with no recorded or supplied replay | `backlog_fix_at_close_refuses_when_no_replay_is_recorded_or_supplied` | pass |

## Finding F1 (red): `--by origin` collapses distinct events

`run` sends `GroupBy::Origin` through `tag_critical_patterns`. That function came from vr-6, in dd44b0a82. It drops rows whose (ts, source, code, surface, detail) key repeats. Detector rows and hook rows carry no `detail`. So distinct events that share a timestamp and signal collapse into one row, even when their ids, jobs and excerpts differ.

On the store copy, `.bee/supervisor/events.jsonl` has 2232 events with 2232 distinct ids. Only 338 distinct (ts, signal) pairs remain, so `--by origin` undercounts framework by 2600 rows.

Minimal repro: a fresh `git init` directory whose `.bee/supervisor/events.jsonl` holds three `boundary-approach` events. The events share one `ts` and have distinct `id`, `job_id` and `excerpt`.

| Command | Exit | Total |
|---|---|---|
| `bee report errors --by source --json` | 0 | 3 (detector 3) |
| `bee report errors --by fingerprint --json` | 0 | 3 |
| `bee report errors --by origin --json` | 0 | **1** (framework 1) |
| `bee report errors --by pattern --json` | 0 | **1** |

The same collapse affects `--by pattern`, which is vr-6 scope. vr-9 inherited it by opting origin into the tagging pass.

## Other findings (not red)

- F2: the `--by` help line still reads "Group by fingerprint (default), feature, role or source". It names neither `origin` nor `pattern`, so a reader of `bee report errors --help` cannot discover the new grouping.
- F3: a first close, with no recorded guard_cmd yet, still accepts a caller `--guard-cmd`, runs it and records it. The vr-9 action text says "never free text from the caller". D11 only requires that close refuse until the replay passes, and a first close has nothing recorded to replay. So this reads as the intended split, but it is an interpretation, not a proven decision.
- F4: a caller `--guard-cmd` equal to the recorded one is accepted. No test covers this case.

## Tests added

None. The cell rule stops on a red result. A test for case 3 would be red until product code changes. This round's brief also allowed no bee command except `herding notify`, so I could not reserve the test files.

## Proof command (brief round proof)

| Command | Exit | Tests |
|---|---|---|
| `cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` | 0 | n/a |
| `cargo test --release --no-fail-fast --manifest-path packages/bee-rs/Cargo.toml` | 101 | 7338 passed, 1 failed |

The one failure is `knowledge_check_findings_never_exceed_the_baseline` at `crates/bee/tests/knowledge_ratchet.rs:73`. It reports `not_canonical: 66 findings, baseline 65`.

The failure is not caused by this report. With this file moved out of the tree, `cargo test --release -p bee --test knowledge_ratchet` fails the same way (66 against 65). The worktree held other cells' uncommitted knowledge edits at the time. I did not check whether committed HEAD alone fails.
