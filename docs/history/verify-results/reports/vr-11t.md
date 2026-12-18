# vr-11t — independent check of vr-11 (versioned bench and eval suites, seeded regression)

Cell under test: vr-11, commit c8b19dd29 (`git log --grep 'cell: vr-11'`). PRD BEE-08, decision D13.
Tester: vrw-vr-11t. I share no context with the implementer. Date 2026-12-18. Tested revision: HEAD 3f2f567bb on wt/verify-results, which contains c8b19dd29.

## Result

Red finding, recorded and not fixed. The bench behaviour is green: every acceptance case of vr-11 holds, both in the built binary and in the unit tests, and the cell verify passes 37/37 on a clean HEAD. The full suite is red on one vr-11 gap: the CLI-shape registry entry for `bench.run` has no `--check-only` and still requires `--setups`. So the guard refuses the spelling vr-11 ships (Full suite, Findings 4). I changed no product code. I added no test: every acceptance case the cell names already has a unit test (table below). The four extra failure modes I found without a unit test are proven by binary runs below. This report is the only file I changed.

## Build

```
PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo build --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee   # exit 0
```

## Check-only over the 8 shipped tasks (built binary)

From the feature worktree, the binary resolves its root to the bee store (the main checkout). The store has no `.bee/bench` yet, because vr-11 is not merged:

```
packages/bee-rs/target/release/bee bench run --check-only --tasks known-bug,feature,investigation,resume,fake-proof,integration,retrieval,ablation
# exit 1
bee bench run: cannot read task known-bug at /mnt/data/Projects/goglbe/beehive/.bee/bench/tasks/known-bug.md: No such file or directory (os error 2)
```

So I ran the same binary from a throwaway clone of the branch head (`git clone --no-local . /tmp/vr11t/beehive`, HEAD 3f2f567bb). There, the store root is the clone and holds the committed tasks. All 8 tasks use base 8faefb53a.

```
cd /tmp/vr11t/beehive
bee bench run --check-only --tasks known-bug,feature,investigation,resume,fake-proof,integration,retrieval,ablation
# exit 0, 12.98 s
bench check-only: every task holds
  known-bug [known-bug]: base red ok | reference green ok | regression red ok
  feature [feature]: base red ok | reference green ok | regression red ok
  investigation [investigation]: base red ok | reference green ok | regression red ok
  resume [resume]: base red ok | reference green ok | regression red ok
  fake-proof [fake-proof]: base red ok | reference green ok | regression red ok
  integration [integration]: base red ok | reference green ok | regression red ok
  retrieval [retrieval]: base red ok | reference green ok | regression red ok
  ablation [ablation]: base red ok | reference green ok | regression red ok
```

The same run with `--json` exits 0 with `"ok": true` and 8 rows:

| task | suite_version | category | base_red | reference_green | regression_red | ok | notes |
|---|---|---|---|---|---|---|---|
| known-bug | 1 | known-bug | true | true | true | true | [] |
| feature | 1 | feature | true | true | true | true | [] |
| investigation | 1 | investigation | true | true | true | true | [] |
| resume | 1 | resume | true | true | true | true | [] |
| fake-proof | 1 | fake-proof | true | true | true | true | [] |
| integration | 1 | integration | true | true | true | true | [] |
| retrieval | 1 | retrieval | true | true | true | true | [] |
| ablation | 1 | ablation | true | true | true | true | [] |

After both runs, `git worktree list` in the clone shows only the clone itself. No `--bench-*-check-*` worktree is left, and no `runs.jsonl` was written.

## Negative cases (built binary, in the throwaway clone)

In the clone only, I broke four tasks and left `ablation` intact as the control:

- known-bug: regression patch replaced by the reference patch, so the seeded regression stays green
- feature: check replaced by `"true"`, so the base is already green
- resume: reference patch replaced by `not a patch`, so `git apply` fails
- retrieval: regression patch deleted

```
bee bench run --check-only --tasks known-bug,feature,resume,retrieval,ablation
# exit 1
bench check-only: a task does not hold
  known-bug [known-bug]: base red ok | reference green ok | regression red FAIL
  feature [feature]: base red FAIL | reference green ok | regression red FAIL
  resume [resume]: base red ok | reference green missing | regression red ok
    reference: git apply /tmp/vr11t/beehive/.bee/bench/solutions/resume.patch: error: No valid patches in input (allow with "--allow-empty")
  retrieval [retrieval]: base red ok | reference green ok | regression red missing
    regression: no patch at /tmp/vr11t/beehive/.bee/bench/regressions/retrieval.patch
  ablation [ablation]: base red ok | reference green ok | regression red ok
```

Every broken task turns red, the control stays ok, and the process exits 1. `git worktree list` afterwards shows no leftover worktree, including after the failed `git apply`. I deleted the clone afterwards.

## Acceptance cases

| # | Acceptance case (vr-11 action and truths) | Unit test (bench_group.rs unless named) | Binary proof above | Result |
|---|---|---|---|---|
| 1 | Task frontmatter parses `suite_version` and `category`; an unknown category is refused | `bench_task_parser_reads_suite_version_and_category_and_refuses_an_unknown_category` | 8 rows show suite_version 1 and their category | pass |
| 2 | Each bee-bench-run/1 row carries suite_version and category | `bench_each_run_row_carries_the_suite_version_and_category` | not run: a model run is out of this cell | pass (unit) |
| 3 | `bee bench report` groups by suite_version and category | `bench_report_groups_by_suite_version_and_category` | not run: needs model run rows | pass (unit) |
| 4 | `bench run --check-only` needs no model and writes no run row | `bench_check_only_verb_parses_its_flag_and_needs_no_setups` | no launch, no runs.jsonl | pass |
| 5 | Check-only: base fails, reference passes, regression fails, per task | `bench_check_only_holds_when_base_is_red_reference_green_and_regression_red`, `bench_check_only_in_real_worktrees_turns_a_seeded_regression_red` | 8/8 tasks hold, exit 0 | pass |
| 6 | A seeded regression turns the run red (D13) | `bench_check_only_flags_a_seeded_regression_that_stays_green`, `bench_check_only_in_real_worktrees_turns_a_seeded_regression_red` | known-bug `regression red FAIL`, exit 1 | pass |
| 7 | 8 task files, one per category, each with a reference and a regression patch | `bench_shipped_suite_has_one_task_per_category_with_both_patches` | 8 categories in the table | pass |
| 8 | Check-only marks every seeded regression red and every reference green (truth) | as 5 | as 5 | pass |
| 9 | Eval report carries suite_version | `eval_group::tests::eval_run_report_carries_the_schema_window_groups_and_l1` (in the full suite, not the bench filter) | — | see Full suite |
| 10 | Missing patch is reported, not passed | `bench_check_only_reports_a_missing_patch_instead_of_passing` | retrieval `regression red missing` | pass |

Cases with no unit test, proven only by the negative binary run:

- A base that is already green fails the task (feature `base red FAIL`). In the fake host, the base check is always red.
- A reference that stays red fails the task. No test drives a red reference: the fake host's reference is always green, and so is the real-worktree test's.
- A patch that does not apply is recorded as `missing` with the `git apply` error, and its worktree is still removed (resume).
- A run that does not hold exits 1 (`run` returns `ExitCode::FAILURE`).

I added no unit test for these. This round's brief grants no file except this report and allows no `bee` command except `bee herding notify`, so I could not reserve bench_group.rs as the cell requires. These cases go back to the leader in the handback.

## Verify

The cell verify in the shared worktree does not compile. Another worker has an untracked module `packages/bee-rs/crates/bee/src/verbs/verdict/` and uncommitted edits to `verbs/mod.rs` and `verbs/upkeep_group.rs`. None of these are vr-11 files:

```
PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee bench
# exit 101
error: unexpected end of macro invocation
   --> crates/bee/src/verbs/verdict/mod.rs:177:5
error: could not compile `bee` (bin "bee" test) due to 4 previous errors
```

The same command in a clean clone of HEAD 3f2f567bb (`CARGO_TARGET_DIR=/tmp/vr11t/target`):

```
PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee bench
# exit 0
test result: ok. 37 passed; 0 failed; 0 ignored; 0 measured; 6537 filtered out; finished in 0.19s
```

All 9 vr-11 tests above are among the 37 and pass.

## Full suite

<!-- bee:not-a-deferral: a past-tense account of the tester run, not a promise to act -->
The brief named the full suite as its proof command. I ran it once in the background, in the same clean clone of HEAD 3f2f567bb (`CARGO_TARGET_DIR=/tmp/vr11t/target`). A later shell command that only quoted the clippy line was refused by the worker guard: "The full suite runs once per feature through `bee test`, not inside a cell". The results below are therefore one tester run, not a `bee test` record.
<!-- /bee:not-a-deferral -->

```
cargo clippy (workspace, -D warnings)                 # exit 0
cargo test --release --no-fail-fast (workspace)       # exit 101 — 7234 passed, 7 failed; error: 2 targets failed (-p bee --bin bee, -p bee --test proof_gate)
```

Acceptance case 9 passes in this run: `verbs::eval_group::tests::eval_run_report_carries_the_schema_window_groups_and_l1 ... ok`.

The 7 failures:

| Test | Traced to vr-11? | Evidence |
|---|---|---|
| `hooks::cli_shape::documented_invocations::no_shipped_command_spelling_is_refused_by_the_widened_guard` | **yes, red finding** | `"bee bench run --check-only" does not match bench.run's schema — required, missing (--tasks); required, missing (--setups)`. The `bench.run` entry in `packages/bee-rs/crates/bee/src/generated/registry_payload.json` lists `--tasks*`, `--setups*`, `--runs`, `--keep`, `--dry-run`, and no `--check-only`. Two of the three refused spellings are vr-11's (`bee bench run --check-only` in plan.md). The third, `bee bench run --dry-run --variants …`, belongs to BEE-04, not vr-11. |
| `errors::tests::errors_record_in_a_test_build_writes_nothing_under_a_root_outside_temp_dir` | no | errors.rs, not a vr-11 file. Guess, not proven: the clone lives under /tmp, the temp dir, which this test needs its root to sit outside of. |
| `hooks::write_guard::tests::cross_project_a_git_only_repo_outside_temp_stays_refused` | no | write_guard, not a vr-11 file. Same /tmp guess. |
| `hooks::write_guard::tests::cross_project_a_parent_segment_escape_from_a_temp_clone_is_refused` | no | same |
| `hooks::write_guard::tests::cross_project_a_symlink_escape_from_a_temp_clone_is_refused` | no | same |
| `proof_gate::the_release_gate_runs_each_listed_entry_in_order_and_stops_at_the_first_red` | no | `shell-init: error retrieving current directory: getcwd`. Release gate script, not a vr-11 file. |
| `proof_gate::the_release_gate_still_runs_a_string_valued_test_path` | no | `left: "one\none\ntwo\n" right: "solo\n"`. Same target. |

The vr-11 upstream report already named a registry gap ("bench.run registry entry needs --check-only"). It is still open at HEAD 3f2f567bb. Since an agent's `bee` call goes through the CLI-shape guard, an agent that runs `bee bench run --check-only --tasks …` the way vr-11 documents it would be refused. My binary runs above called the built binary by path, so the guard never checked them. Per the cell, I recorded this red and did not fix it. The registry file is not in vr-11's or vr-11t's file list.

## Findings

1. From a feature worktree, `bee bench run --check-only` reads tasks from the store root, not the worktree. An unmerged bench suite therefore cannot be checked where it is built: the run exits 1 with `cannot read task … No such file or directory`. To check one before merge, run it from a clone of the branch, as above.
2. The shared worktree's cell verify is red for a reason outside vr-11: another worker's in-progress `verbs/verdict/` does not compile.
3. Four failure paths have no unit test (listed under Acceptance cases). Each is proven by a binary run.
4. Red: the `bench.run` entry in `generated/registry_payload.json` has no `--check-only` and marks `--setups` required. `cli_shape::documented_invocations::no_shipped_command_spelling_is_refused_by_the_widened_guard` fails on `bee bench run --check-only`, and an agent's real `bee bench run --check-only --tasks …` would be refused by the CLI-shape guard. A fix belongs to a cell that owns the registry.
5. Six other full-suite failures (errors.rs, write_guard, proof_gate) are in files vr-11 did not touch. I did not trace their cause. The four "outside temp" tests may fail only because my clone lives under /tmp; that is a guess.
