# vr-28t — independent check of vr-28 (bench run clock and run-worktree scrub)

PRD BEE-04 and BEE-10, decision D14. Upstream: vr-28, commit 3cba55a3f (`git log --grep 'cell: vr-28$'`).

Verdict: **the clock fix is green. The scrub works when the paths exist, but at the shipped base it removes nothing (Finding 1).** The cell verify passes. The check-only run over all 8 tasks holds, and both dry plans plan the full grid and write nothing. I changed no product code. I added no test: this cell lists no test file, and the unit tests that vr-28 added already cover every case the cell names (table below). No real model run.

## Tree under test

- The cell verify ran in the shared worktree at HEAD c1123c6a5, which contains 3cba55a3f. `bench_group.rs` has no change between 3cba55a3f and HEAD (`git diff --stat 3cba55a3f HEAD -- …/bench_group.rs` is empty). Other workers had uncommitted edits in the worktree, all in verdict and preamble files. None of them touch the bench code.
- Binary runs used a non-linked copy (vr-12t finding 1): `git clone -q --no-local . /tmp/vr28t/beehive` at c1123c6a5. In the clone, `git rev-parse --git-common-dir` gives `.git`, so the clone is its own store. The binary was built there with `cargo build --release … -p bee --bin bee` (exit 0, 2m00s) and copied to `/tmp/vr28t/bee`.

## Cases

| # | Command | Where | Exit | Result |
|---|---|---|---|---|
| 1 | `PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- bench` (cell verify) | shared worktree | 0 | `56 passed; 0 failed; 0 ignored; 6619 filtered out`. The 5 vr-28 tests pass (rows 5-8) |
| 2 | `/tmp/vr28t/bee bench run --check-only --tasks known-bug,feature,investigation,resume,fake-proof,integration,retrieval,ablation` | clone | 0 | `bench check-only: every task holds`. On all 8 tasks: base red ok, reference green ok, regression red ok. `[bee] bench run 12937ms`. Afterwards `git worktree list` shows only the clone, and `git status --short` is empty |
| 3 | `/tmp/vr28t/bee bench run --tasks <same 8> --setups opus --dry-run --json --variants .bee/bench/variants/routing.json` | clone | 0 | `dry_run` true. 16 planned: baseline 8, complexity-routed 8. Worktrees are named `beehive--bench-<task>-<variant>-opus-1`. Caps are the owner caps: run_output 100000, run_cache_read 8500000, run_secs 2700, idle_secs 900, batch_output 1500000, batch_cache_read 125000000, max_capped 3 |
| 4 | same, `--variants .bee/bench/variants/ablation.json` | clone | 0 | `dry_run` true. 32 planned: baseline, no-preamble-reference, no-critical-digest and no-agents-bullets-and-leader-notes, 8 each. Same caps. Neither dry run wrote `.bee/bench/runs.jsonl` or a worktree |
| 5 | fake host, positive secs: `bench_row_secs_is_the_real_elapsed_time_from_the_run_start` | row 1 | 0 | ok: clock 100, step 5, 3 polls gives `secs` 15 |
| 6 | fake host whose `start()` resets the clock: `bench_row_secs_is_positive_and_never_negative_when_start_resets_the_clock` | row 1 | 0 | ok: `secs` 8. Under the old order (start taken before `start()`), the elapsed time is 8 − 500 < 0. Before vr-28 that rounded to a non-positive value, and with vr-28's clamp alone it would be 0, so the test needs both parts of the fix |
| 7 | `bench_run_secs_cap_fires_on_the_run_clock_not_the_host_clock` | row 1 | 0 | ok: the run_secs cap fires at 12 s on the run clock. A run that finishes at once under a host clock of 1000 is not capped |
| 8 | `bench_run_worktree_holds_no_forbidden_path_or_run_store_when_the_agent_starts` and `bench_scrub_refuses_the_store_checkout_and_paths_that_climb_out` | row 1 | 0 | ok. The seeded solution, regression and `runs.jsonl` are gone when the agent starts, and an unrelated file stays. The scrub refuses the store root and skips `../outside.txt`, `/etc/hostname` and the empty path. The scrub uses the real filesystem, so only `add_worktree` and `start` are faked |
| 9 | `git worktree add --detach /tmp/vr28t/beehive--bench-resume-probe-opus-1 8faefb53a`, then `ls …/.bee/bench` | clone | 2 (`ls`) | `No such file or directory`. The run worktree at the shipped base has no `.bee/bench` at all. The probe worktree was removed afterwards |
| 10 | `git ls-tree -r --name-only 8faefb53a -- .bee/bench` | clone | 0 | empty. The commit that adds `.bee/bench/solutions` (c8b19dd29) is not an ancestor of 8faefb53a |
| 11 | read-only count over the store's `.bee/bench/runs.jsonl` (`python3 -I`, grouped by task, outcome and base) | store, read only | 0 | 90 rows, all with base `8faefb53a`. 8 rows have outcome `contaminated`, all for resume. 74 rows have `secs` 0 |

## Findings

1. **At the shipped base the scrub removes nothing, so it cannot be what stops the 8 contaminated resume rows (consider).** vr-28's report and the new section in `docs/knowledge/areas/workflow-state/bench.md` give this cause: "the worktree is a checkout of `base`, so `.bee/bench/solutions` and `.bee/bench/regressions` were visible to the agent". Rows 9-11 show that this does not hold. All 8 tasks and all 90 stored rows use base 8faefb53a, and that commit has no `.bee/bench` tree. So `scrub_forbidden` finds nothing to delete in any run so far, and would find nothing in the next one. The transcript still named those paths, so the agent reached them by another route. A likely route, not proven here: the run worktree is a *linked* worktree of the store (vr-12t finding 1). A `bee` command in it resolves to the store root, and the store root holds `.bee/bench/solutions` and `.bee/bench/regressions` (tracked on main now). The sibling path `../beehive/.bee/bench` is also readable from the worktree. The scrub is still correct defence for a future base that tracks `.bee/bench`, and the transcript check still catches a run that names the paths. But the next BEE-04 resume batch can read `contaminated` again. Closing the route would need the run to start from a non-linked copy, or the store's `.bee/bench` to be out of the agent's reach. That is product work for a new cell. I did not do it here.
2. **The knowledge concept states the false cause as fact.** The section "Run clock and a clean run worktree" in `bench.md` says the forbidden paths "were visible to the agent" because the worktree is a checkout of `base`. That concept is not in this cell's files, so I did not edit it. Whoever fixes Finding 1 should correct it.
3. **A side effect if a future base tracks the forbidden paths (consider, guess).** `scrub_forbidden` deletes them from a git worktree where they are tracked. If the agent then commits with `git add -A`, the run commit carries those deletions. The checks of the 8 shipped tasks do not read `.bee/bench`, so no score changes today. This is only a guess about future tasks and is not tested.

## Not run

- The brief's full proof (`cargo clippy … -D warnings && cargo test --release --no-fail-fast …`, about 7300 tests) was not run in this round, because of the round's time limit. The scoped proof is the cell verify (row 1). By the cell's `verify_owner`, the full suite runs once per feature, before merge.
- No mutation run. Row 6 shows why the reset-clock test fails under the old order.
- No real model run, as the cell requires.
