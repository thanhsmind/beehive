# vr-12t — independent check of vr-12 (bench variants: instruction ablation and complexity routing)

Cell under test: vr-12, commit 412c8536b (`git log --grep 'cell: vr-12$'`). PRD BEE-04 and BEE-10, decision D14.
Tester: vrw-vr-12t. I share no context with the implementer. Date 2026-12-18. Tested revision: HEAD fcec7d75a on wt/verify-results, which contains 412c8536b. No commit after 412c8536b touches `bench_group.rs` or `.bee/bench`.

## Result

vr-12 is green. The cell verify passes 49/49 on a clean copy of HEAD and 51/51 with my two tests. A 5-task dry run with the shipped ablation file plans 20 runs (5 tasks × 4 variants) and exits 0. It writes nothing, creates no bench worktree and changes no instruction file. I found two acceptance cases with no test that could fail and added a test for each. Under a mutant that breaks the behaviour, each new test goes red and all 49 vr-12 tests stay green. I changed no product code.

## Builds and runs

<!-- bee:not-a-deferral: a past-tense account of the tester run, not a promise to act -->
At the start, the shared worktree did not compile: another worker's uncommitted `report_errors::Row` change broke `eval_group.rs:532` and `eval_l0.rs:303` (E0063). So I measured vr-12 on a detached worktree of HEAD at `/tmp/vr12t-clean`, built into the shared `target/`. Later the shared worktree compiled again, and I ran the cell verify there too (row 8).
<!-- /bee:not-a-deferral -->

| # | Command | Where | Exit | Tests |
|---|---|---|---|---|
| 1 | `PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee bench` (cell verify) | shared worktree, start of round | 101 | did not compile (E0063 in another cell's work) |
| 2 | same cell verify | clean worktree of HEAD fcec7d75a | 0 | 49 passed, 0 failed |
| 3 | same cell verify with my two tests | clean worktree + my test file | 0 | 51 passed, 0 failed |
| 4 | `cargo build --release ... -p bee --bin bee` | clean worktree + my test file | 0 | — |
| 5 | `bee bench run --tasks known-bug,feature,investigation,ablation,fake-proof --setups opus --dry-run --variants .bee/bench/variants/ablation.json` (text and `--json`), binary from row 4 | standalone `git archive fcec7d75a` copy (see Findings 1) | 0 | 20 planned |
| 6 | same tasks, `--variants .bee/bench/variants/routing.json` | same copy | 0 | 10 planned |
| 7 | cell verify under two mutants (below) | clean worktree, mutated | 101 | 49 passed, 2 failed (exactly my two) |
| 8 | cell verify | shared worktree, end of round, with my tests | 0 | 51 passed, 0 failed |
| 9 | proof: `cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` | clean worktree + my test file | 0 | — |
| 10 | proof: `cargo test --release --no-fail-fast --manifest-path packages/bee-rs/Cargo.toml` | clean worktree + my test file | 101 | 7302 passed, 5 failed (see Full proof) |
| 11 | `cargo test --release ... -p bee --bin bee -- errors_record_in_a_test_build_writes_nothing_under_a_root_outside_temp_dir cross_project_a_ bench` | shared worktree (outside the temp dir) | 0 | 62 passed, 0 failed |

## Dry run: 5 fixed tasks × the shipped ablation variants

The tasks are known-bug, feature, investigation, ablation and fake-proof, with setup opus. All five tasks have base `8faefb53a`.

| Task | Planned variants (each `opus #1`) |
|---|---|
| known-bug | baseline, no-preamble-reference, no-critical-digest, no-agents-bullets-and-leader-notes |
| feature | same 4 |
| investigation | same 4 |
| ablation | same 4 |
| fake-proof | same 4 |

- The run planned 20 runs (`--json` count by variant: 5 each). Each worktree name is `beehive--bench-<task>-<variant>-<setup>-<k>`, which is unique per run. The caps printed are the owner caps: run_output 100000, run_cache_read 8500000, run_secs 2700, idle_secs 900, batch_output 1500000, batch_cache_read 125000000, max_capped 3.
- Routing dry run (row 6): ablation and fake-proof (`complexity: simple`) plan `[complexity-routed] sonnet`. The other three plan `[complexity-routed] opus`. Every baseline plans opus.
- No instruction file changed. I took sha256 of `AGENTS.md`, `CLAUDE.md`, `.bee/LEADER.md`, `.bee/config.json` and `docs/knowledge/index.md` before and after the runs. The hashes matched in both the dry-run copy and this worktree (`sha256sum -c`: all OK). `git status --short` on those paths was unchanged in this worktree. No `*--bench-*` directory exists after the runs, and no `.bee/bench/runs.jsonl` was written.
- The shipped drop groups do match the instruction files at the tasks' base `8faefb53a` (`git show 8faefb53a:<file>`). `agents-bullets:Write no code comments` matches exactly one bullet (line 32), and `agents-bullets:rg` matches exactly one bullet (line 41). `.bee/LEADER.md` has one `## Care for the session` heading, and `docs/knowledge/index.md` has `## Critical patterns`. So a real run would not end each drop variant in a "matched nothing" error row.

## Acceptance cases

| Case (vr-12 must_haves and action) | Test | Result |
|---|---|---|
| Variants apply only inside run worktrees; the store is never touched | `bench_variant_drops_apply_only_inside_a_bench_run_worktree` (vr-12) + `bench_variant_drops_refuse_a_bench_named_worktree_nested_inside_the_store` (new) | pass |
| A drop that matches nothing is an error | `bench_variant_drop_that_matches_nothing_is_an_error_not_a_silent_baseline` (vr-12) | pass |
| A variant that fails to apply leaves an error row, launches no model and removes its worktree | `bench_variant_that_fails_to_apply_records_an_error_row_removes_the_worktree_and_launches_nothing` (new) | pass |
| The report shows pass, tokens, wall time and guard denies per variant | `bench_variant_report_shows_pass_tokens_wall_time_and_guard_denies_per_variant`, `bench_variant_report_has_no_variant_block_when_no_run_carries_one` (vr-12) | pass |
| Complexity routing sends a simple task to the small model, with no duplicate runs | `bench_variant_routing_sends_a_simple_task_to_the_small_model_and_dedupes` (vr-12) + dry run row 6 | pass |
| The owner caps and the stop after 3 capped runs still hold across variants | `bench_variant_stop_after_max_capped_still_holds_across_variants` (vr-12) + dry-run caps | pass |
| Shipped variant files: a baseline plus 3 drop groups; baseline vs complexity-routed | `bench_variants_shipped_files_parse_with_a_baseline_and_three_drop_groups` (vr-12) | pass |
| Dry run plans every variant and launches nothing | `bench_variants_flag_dry_run_plans_every_variant_and_launches_nothing` (vr-12) + rows 5 and 6 | pass |
| No model run in this cell | dry run only; no launch in any test (Fake host) | pass |

### Why the two new tests

- **Nested bench-named worktree.** The vr-12 test checked a nested path, `root/nested`. But that name has no `--bench-`, so the name check alone refuses it. Deleting `!worktree.starts_with(root)` from `apply_drops` left every vr-12 test green. The new test uses a nested path named `repo--bench-…`, so only the starts-with check can refuse it. The test also proves the file was not edited.
- **Variant apply failure inside a run.** The `Fake` host's `apply_variant` always returned `Ok`, so the error branch in `run_one` was never run. That branch is the one that keeps a broken drop from launching as a silent baseline. Deleting the `remove_worktree` call there left every vr-12 test green. I added a `variant_fails` switch to the test `Fake` (test module only) and a test. It asserts outcome `error`, the variant name, a note that contains the cause, 0 guard denies, no launch, and that the worktree was removed.

Mutants (row 7) were both applied at once: drop `!worktree.starts_with(root) &&`, and drop the `remove_worktree` block in the variant error path. Result: 49 passed, 2 failed, and the 2 were exactly the new tests. I restored the file afterwards.

## Full proof (rows 9 to 11)

Clippy `-D warnings` exits 0. The full `cargo test --release --no-fail-fast` exits 101: 7302 passed, 5 failed in 2 targets.

- `-p bee --test knowledge_ratchet`: `knowledge_check_findings_never_exceed_the_baseline`, `dangling_source: 2 findings, baseline 0`. This is the baseline CI red that CONTEXT.md names (D1, `knowledge_ratchet.rs:73`). vr-12 reported the same red. It is not caused by vr-12.
- `-p bee --bin bee`: `errors_record_in_a_test_build_writes_nothing_under_a_root_outside_temp_dir`, `cross_project_a_git_only_repo_outside_temp_stays_refused`, `cross_project_a_parent_segment_escape_from_a_temp_clone_is_refused`, `cross_project_a_symlink_escape_from_a_temp_clone_is_refused`. Each one asserts that "the manifest dir must sit outside the temp dir", and my clean worktree was under `/tmp`. Run from the shared worktree, outside the temp dir, all four pass (row 11). So this is my test location, not a defect.

## Findings

1. **`bee bench run` cannot see a feature branch's tasks and variants.** From this worktree, or from any linked worktree of it, `bee bench run` resolves to the store root `/mnt/data/Projects/goglbe/beehive`. It reads `.bee/bench/tasks/*.md` and the `--variants` path there, and the store has no `.bee/bench` until this branch merges. The error was `cannot read task known-bug at /mnt/data/Projects/goglbe/beehive/.bee/bench/tasks/known-bug.md`. So I ran the dry run in a standalone `git archive` copy of HEAD with a fresh `git init`. The leader's BEE-04/BEE-10 bench run needs this branch merged first, or must run from a non-linked copy. This is not a vr-12 defect, because bench tasks are store data by design. But `docs/knowledge/areas/workflow-state/bench.md` does not say this. I did not edit it, because it is outside this cell's files.
2. **`agents-bullets:<text>` is a substring match on a bullet's first line, and it drops every bullet that matches.** `rg` is a short needle. At base `8faefb53a` it matches exactly one bullet. A future AGENTS.md bullet whose first line holds `rg` (for example "merge", "large") would be dropped silently along with it. This is a guess at a future risk, not a current defect.

## Departures

- The brief forbids running any `bee` command except `bee herding notify`, yet the cell action names `bee bench run --dry-run`. I ran that dry run with the binary built from HEAD (row 4), not `.bee/bin/bee`. It is read-only: it wrote nothing, and the hashes above prove it.
- The cell asks me to reserve the test file before adding tests. The brief forbids the reserve command, so I sent the leader a `bee herding notify --kind question` before editing. I touched only the test module of `bench_group.rs`, which held no reservation and no other uncommitted edit.
- The dry-run command in the cell differs from the one in plan.md (`--tasks known-bug --setups sonnet`). I followed the cell's "5 fixed tasks" and used opus, so that routing to sonnet stays visible.
