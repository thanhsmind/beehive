# vgr-2: proof that each new test turns red, and the cost

Checked commit: `b20ad8269a1f519b9b57fb8c38d35d45ef46fefc` (base `beb91b8c711c907c381384a9507a54a8c901e0ef`), on 2027-01-02.

This is the second pass. Faults 1 to 12 were run on `a897e58309ecb398f6f7428a83737150137ae6d3`. They were not run again, because `b20ad8269` changes only `resume_tests.rs` and no program code. Faults 13 and 14 were run on `b20ad8269`.

## Result

- Each of the 13 planned faults turned its own new test red: 11 in the first pass, 2 in the second. No fault stayed green.
- The program code is the same as the candidate after the run.
- The map change costs about 0.17 s on a warm build: 1 test before, 84 tests now.
- The affected run was green on `d3c1fd30f`, as the Leader reported. That commit does not hold the two paseo tests, so the Leader runs it again on the last commit.

## Risks named from the request and the diff

1. A test passes with the fault in place.
2. A test with many rows stops at its first red row, so one fault can hide another row.
3. The wave test depends on the order of threads.
4. A test reads the home folder, the network, a pane or a variable of the worker that runs it.
5. The new map entry makes the check before a merge slow.

## (a) Faults

| # | Fault in the program code | Build | Red test | Evidence |
|---|---|---|---|---|
| 1 | `git push` passes mode_a | 1 | `mode_a_refuses_outward_commands_and_passes_local_ones` | `expected deny: git push` |
| 2 | A redirect passes mode_b | 1 | `mode_b_passes_only_a_plain_command_on_the_allowlist` | `expected deny: .bee/bin/bee status > f` |
| 3 | A redirect into `src/` passes read_only | 1 | `read_only_job_reads_and_writes_only_its_own_mailbox` | `expected deny: echo x > src/a.rs` |
| 4 | The rolling limit is ignored | 1 | `rolling_wave_keeps_at_most_the_limit_live_and_starts_the_rest` | live and started `(3, 3)`, expected `(2, 3)` |
| 5 | `empty_wave` is never set | 1 | `a_wave_that_nobody_answers_is_incomplete_and_empty` | `Null`, expected `true` |
| 6 | The limit check uses `>` in place of `>=` | 1 | `limits_refuse_at_the_limit_and_depth_never_reads_occupancy` | red at `wave.rs:1463` |
| 7 | An older source passes the downgrade guard | 1 | `an_older_or_unresolved_source_never_replaces_the_installed_host` | red at `skills.rs:1145` |
| 8 | The hook merge drops a host entry that calls `.bee/bin/bee status` (O2) | 1 | `a_hook_merge_keeps_host_entries_and_replaces_old_bee_entries_once` | the host entry is gone from `Stop` |
| 9 | The cancelled check of `execute_continue` is skipped | 1 | `a_cancelled_job_is_not_resumed` | red at `resume_tests.rs:67` |
| 10 | The paused round is one too high | 1 | `a_job_paused_by_a_limit_resumes_the_same_round` | red at `resume_tests.rs:74` |
| 11 | The finished round does not go up | 2 | `a_job_with_a_finished_round_moves_to_the_next_one` | red at `resume_tests.rs:80` |
| 12 | An `Edit` of `src/` passes read_only | 2 | `read_only_job_reads_and_writes_only_its_own_mailbox` | red at `worker_guard.rs:721` |
| 13 | The cancelled check of `execute_continue_paseo` is skipped | 3 | `a_cancelled_paseo_job_is_not_resumed` | red at `resume_tests.rs:108` |
| 14 | The finished round does not go up in `execute_continue_paseo` | 3 | `a_paseo_job_with_a_finished_round_moves_to_the_next_one` | red at `resume_tests.rs:114` |

- Build 1: 72 passed, 10 failed. Build 2: 80 passed, 2 failed. Build 3: 82 passed, 2 failed. No other test turned red.
- Fault 11 was not in build 1. The script of the tester found its line two times in `run.rs` and stopped before that edit. The one second build that the cell allows ran it.
- Fault 12 is an extra row in the same second build, because fault 3 hid it in build 1.
- After each build, `git checkout -- packages` put the files back. `git diff --stat HEAD -- packages` and `git status --short` were empty. The `--bin bee` tests then passed on the restored code, 84 of 84 after build 3.

## (b) Cost

Warm build on `b20ad8269`, 16 cores, load average 3.6 just after a build. Wall time of the whole command, three runs each. With 82 tests, the first pass measured 250 ms to 262 ms.

| Command | Tests | Run 1 | Run 2 | Run 3 |
|---|---|---|---|---|
| Before: `--bin bee -- devtools::comment_baseline` | 1 | 82 ms | 83 ms | 81 ms |
| Now: `--bin bee` | 84 | 257 ms | 253 ms | 251 ms |

- The tests themselves take 0.19 s to 0.20 s of the new time. The rest is the start of cargo.
- After a change of the source, a rebuild and run took 23.5 s and 26.5 s in the first pass and 23.7 s in the second (one run each). The old command compiled the same binary, so it paid for that build too. The old command was not timed after a change.
- `a897e5830` passed 8 of 8 full runs of `--bin bee`, and `b20ad8269` passed 4 of 4, so the wave test showed no flake.

## (c) The change of vgr-1

- No line of program code changed. Each added line is in a `#[cfg(test)]` module, or is the `#[cfg(test)] mod resume_tests;` line. The only removed line is one blank line at the end of `run.rs`.
- The map names the bee binary one time, with no filter.
- The first 11 new tests passed in a namespace with no network, with `HOME=/nonexistent` and with no variable of the worker. The two paseo tests were not run that way.
- The first three resume tests use a transport that panics on each call, so they reach no pane. The two paseo tests use a fake client that answers only `--version` and `inspect` and panics on each other call, so they start no paseo.
- `b20ad8269` moved the setup of `resume` into `dry_resume`. The first three resume tests kept their strength: the files, the flags, the panicking transport, the inputs and the assertions are the same. This was checked by reading the diff; faults 9 to 11 were not repeated.

## (d) Affected run: green on `d3c1fd30f`, still to run on the last commit

The Leader ran `bee test --affected` on `d3c1fd30f` and reported these values. The tester did not see the output.

| Item | Value |
|---|---|
| Scope | full, because `.bee/config.json` changed |
| clippy | 16.5 s |
| All tests | 81.8 s |
| Total | 98.6 s |
| Result | green |

The worker guard refuses this command inside a cell, so the tester did not run it. The Leader runs it again on the last commit.

## Closed gap

- The first pass found that no test ran the copy of the cancelled check and of the next round in `execute_continue_paseo`. `b20ad8269` added one test for each, and faults 13 and 14 prove both.

## Not checked

- The other rows of the table tests were not broken one by one. Examples: `gh pr create`, `claude`, `bee dispatch prepare`, the `mcp__paseo__` tool, a chained command in mode_b, `rm`, `sed -i`, `find -delete`, `git log --output` and the mailbox of another job.
- These cases were also not broken: the depth refusal, an unresolved version, and an old bee hook entry that is doubled.
- clippy and the integration tests on `b20ad8269`. They are part of the affected run.
- The other refusals of `execute_continue_paseo`: an old paseo version, an agent that is not idle, a missing agent id and a job with no earlier result.

## Judge record

```json vgr-1
{
  "schema": "judge-verdict/1",
  "verdict": "PASS",
  "checks": [
    {"id": "map-names-the-binary-once", "status": "PASS", "evidence": "commit b20ad8269: .bee/config.json test_impact.always holds one --bin bee command with no filter"},
    {"id": "each-path-has-a-test", "status": "PASS", "evidence": "commit b20ad8269: 84 passed, 0 failed; faults 1-11 on a897e5830 and faults 13-14 on b20ad8269 each turned the named test red"},
    {"id": "no-program-line-changed", "status": "PASS", "evidence": "commit b20ad8269: it changes only resume_tests.rs after a897e5830, and a897e5830 adds lines only in cfg(test) modules and removes one blank line"}
  ],
  "fixability": "automatic",
  "confidence": "high"
}
```
