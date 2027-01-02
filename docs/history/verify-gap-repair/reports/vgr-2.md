# vgr-2: proof that each new test turns red, and the cost

Checked commit: `a897e58309ecb398f6f7428a83737150137ae6d3` (base `beb91b8c711c907c381384a9507a54a8c901e0ef`), on 2027-01-02.

## Result

- Each of the 11 planned faults turned its own new test red. No fault stayed green.
- The program code is the same as the candidate after the run.
- The map change costs about 0.17 s on a warm build: 1 test before, 82 tests now.
- **Not proven: the affected run.** The worker guard refused `bee test --affected --base main` inside this cell. The Leader must run it before the merge.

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

- Build 1: 72 passed, 10 failed. Build 2: 80 passed, 2 failed. No other test turned red.
- Fault 11 was not in build 1. The script of the tester found its line two times in `run.rs` and stopped before that edit. The one second build that the cell allows ran it.
- Fault 12 is an extra row in the same second build, because fault 3 hid it in build 1.
- After each build, `git checkout -- packages` put the files back. `git diff --stat HEAD -- packages` and `git status --short` were empty. The cell verify then passed on the restored code.

## (b) Cost

Warm build, 16 cores, load below 1. Wall time of the whole command, three runs each.

| Command | Tests | Run 1 | Run 2 | Run 3 |
|---|---|---|---|---|
| Before: `--bin bee -- devtools::comment_baseline` | 1 | 81 ms | 80 ms | 81 ms |
| Now: `--bin bee` | 82 | 250 ms | 262 ms | 253 ms |

- The tests themselves take 0.19 s to 0.20 s of the new time. The rest is the start of cargo.
- After a change of the source, a rebuild and run took 23.5 s and 26.5 s (one run each). The old command compiled the same binary, so it paid for that build too. The old command was not timed after a change.
- The candidate passed 8 of 8 full runs of `--bin bee`, so the wave test showed no flake.

## (c) The change of vgr-1

- No line of program code changed. Each added line is in a `#[cfg(test)]` module, or is the `#[cfg(test)] mod resume_tests;` line. The only removed line is one blank line at the end of `run.rs`.
- The map names the bee binary one time, with no filter.
- The 11 new tests passed in a namespace with no network, with `HOME=/nonexistent` and with no variable of the worker. The resume tests use a transport that panics on each call, so they reach no pane.

## (d) Affected run: unverified

`.bee/bin/bee test --affected --base main` did not start. The worker guard said:

> bee worker-guard denied this shell command: it starts the full suite [...]. The affected tests run once per feature, before the merge, as `bee test --affected --base <ref>`, not inside a cell.

The tester did not run its commands one by one, because that is the same effect by another route. So scope, test count and duration of each affected command are missing.

## Gaps for the Leader

- `execute_continue_paseo` has its own copy of the cancelled check and of the next round (`run.rs`, near lines 4430 and 4491). The new tests call only `execute_continue`, so they do not run that copy. It was not broken here. No test was added.

## Not checked

- The other rows of the table tests were not broken one by one. Examples: `gh pr create`, `claude`, `bee dispatch prepare`, the `mcp__paseo__` tool, a chained command in mode_b, `rm`, `sed -i`, `find -delete`, `git log --output` and the mailbox of another job.
- These cases were also not broken: the depth refusal, an unresolved version, and an old bee hook entry that is doubled.
- clippy and the integration tests. They are part of the affected run.

## Judge record

```json vgr-1
{
  "schema": "judge-verdict/1",
  "verdict": "PASS",
  "checks": [
    {"id": "map-names-the-binary-once", "status": "PASS", "evidence": "commit a897e5830: .bee/config.json test_impact.always holds one --bin bee command with no filter"},
    {"id": "each-path-has-a-test", "status": "PASS", "evidence": "commit a897e5830: 82 passed, 0 failed; each of the 11 planned faults turned its named test red"},
    {"id": "no-program-line-changed", "status": "PASS", "evidence": "git diff -U0 main...a897e5830 -- packages adds lines only in cfg(test) modules and removes one blank line"}
  ],
  "fixability": "automatic",
  "confidence": "high"
}
```
