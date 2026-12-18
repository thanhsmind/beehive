# vr-30t — independent check of vr-30

Read when: you need to know whether the vr-30 reconciliation of the 52 audited critical patterns against the current ones holds up under a second reader.

Checked commit: `35c579375` (`git log --grep 'cell: vr-30$'`), report `docs/history/verify-results/reports/vr-30.md`.

## Verdict

Confirmed. The counts, both tables, the 18 exceptions and the release-on-red replay all match what I measured myself. vr-30 added no new guards. That makes the brief's "6 newly guarded patterns" a sample of the 36 audited patterns that are guarded today, all guarded by earlier cells. I added two tests for cases vr-30's tests did not cover.

## Case 1 — recount the guard kinds

I did not use the test's own line parser. I parsed each pattern's frontmatter with PyYAML (`python3 -I` script outside the repo), read `bee.critical`, and took `signature_kind` (when absent: `signature` if a signature exists, else `unguarded`). The baseline came from `git archive 973ac3eff docs/knowledge/patterns`.

| command | exit | result |
|---|---|---|
| recount on the worktree | 0 | 60 critical: 10 signature, 27 behavioral, 5 doctrine, 18 unguarded |
| recount on `973ac3eff` | 0 | 59 critical: 7 signature, 52 unguarded |
| compare with the vr-30.md tables | 0 | 52 audited, all still critical; now 8 signature, 23 behavioral, 5 doctrine, 16 unguarded. First table equals the audited set. 60 rows, 0 kind mismatches. 8 added: 7 had a signature at the baseline, 1 is new (release-on-red). |
| compare with the vr-30.md Exceptions table | 0 | 18 rows, the same set as the frontmatter's unguarded patterns, every reason equal to `unguarded_reason`, shortest reason 22 words |

Every number in vr-30.md and in its commit message matches.

## Case 2 — a sample of 6 guarded patterns

Pool: the 36 audited patterns (unguarded at `973ac3eff`) that carry a guard now. I drew 6 with `random.Random(3030).sample(sorted(pool), 6)`.

| pattern | kind | guard | check | result |
|---|---|---|---|---|
| 20260715-shipping-a-lib-file-means-shipping-the-manifest | signature | `REGEN_OBLIGATION — cell` at `src/verbs/cells/obligation.rs:217` | the real refusal prints `{verb}: REGEN_OBLIGATION — cell "{id}" touches …`; `src/verbs/cells/tests.rs:1114` asserts the printed `addCell: REGEN_OBLIGATION — cell "r-1" …` | the signature matches real text |
| 20260806-arm-a-refusal-only-after-its-own-remedy-is-proven-to-work | behavioral | `the_lane_guard_holds_git_and_writes_but_never_the_unbind_that_escapes_it` | under a broken lane binding it asserts that `bee state session unbind` (the remedy) is allowed while `git commit` and Edit are denied with exit 2 | fits the failure; 1 passed |
| 20260818-a-write-placed-before-a-self-check-makes-the | behavioral | `a_green_merge_of_a_tracked_lane_file_emits_no_mutated_tracked_files_warning` | a merge with a tracked lane file must carry no `warning` key, which is the self-accusing warning | fits the failure; 1 passed |
| 20260713-a-guard-that-tests-one-state-is-a | behavioral | `the_write_guard_treats_both_terminal_phases_as_closed_for_source_edits` (`tests/critical_regressions.rs:55`) | loops over both terminal phases `idle` and `compounding-complete`, and a sibling test proves `swarming` is not blanket-denied | fits the failure (read only, not run, see Skipped) |
| 20260819-a-test-that-derives-its-fixture-from-the-constant-under-test-only-proves-the-code-agrees-with-itself | behavioral | `doc_deferral_door_dry_run_detail_caps_the_sample_and_still_names_the_exact_count` | the fixture uses literals (`0..27`, expects `27`, `and 7 more`, `20` samples) and none is derived from the cap constant | fits the failure; 1 passed |
| 20260920-an-exit-code-several-paths-produce-cannot-prove-a-side-effect-did-not-happen | behavioral | `replay_with_matching_digest_returns_stored_receipt_and_spawns_nothing` | asserts the side effects (inbox marker written, no `job.json`) as well as the exit code | fits the failure; 1 passed |

Command for the four bin tests: `/tmp/vr30t/target/release/deps/bee-4d4bf87a647f39a2 <name>`. Each exited 0 with `1 passed; 0 failed`, so each named test really ran.

## Case 3 — the release-on-red replay

`a_duplicated_release_on_red_row_counts_one_recurrence` ran in the cell verify below and passed. It writes the same `release_on_red` row twice (same id) among three noise rows, and asserts exactly one release-on-red group with count 1. Dedup is by row id: `deduped_ledger_rows` in `src/verbs/report_errors.rs` uses `seen_ids`. Tagging is `matching_pattern`, which matches the signature against the row detail.

## Tests added (cases not covered)

- `the_vr_30_exceptions_are_exactly_the_unguarded_patterns_with_their_reasons`: vr-30's tests check the kinds in its first two tables, but nothing checked its Exceptions table. This test fails when that table names an exception twice, misses or adds a pattern, or carries a reason that differs from the frontmatter.
- `two_distinct_release_on_red_events_count_two_and_a_near_miss_stays_untagged`: the replay covered only a duplicate. This test adds a second release-on-red event with another id and sha, which must count (2 total with the duplicate collapsed). It also adds a near-miss detail, `required CI is green on … — tagged …`, which must stay untagged.

Both are in `packages/bee-rs/crates/bee/tests/critical_signatures.rs` and pass.

## Cell verify

The shared `packages/bee-rs/target` held a stale build-script output whose `include_str!` paths point at `/tmp/vr28t/beehive/.pi/extensions/bee-guard/*.ts`, a directory that no longer exists. That came from another worker's build. With the shared target, part 2 failed to compile with 17 `couldn't read` errors (exit 101); part 1 had passed: 20 passed, exit 0. I reran both halves with `CARGO_TARGET_DIR=/tmp/vr30t/target`. I did not change the shared target.

| command | exit | result |
|---|---|---|
| `CARGO_TARGET_DIR=/tmp/vr30t/target cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures` | 0 | 20 passed, 0 failed (18 from before + 2 added) |
| `CARGO_TARGET_DIR=/tmp/vr30t/target cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- report_errors errors` | 0 | 88 passed, 0 failed |

The worktree also held other workers' uncommitted product edits (verdict, preamble, report_context). They were compiled into these runs, and none is mine.

## Skipped

- Red-before-green for the Exceptions test: proving it red needs a temporary edit to vr-30.md, which is outside this cell's files. The restore step (`git checkout`) is also refused while 5 workers are live. Its assertions are exact set and string equalities.
- I did not run `the_write_guard_treats_both_terminal_phases_as_closed_for_source_edits`: it lives in the separate `critical_regressions` target, which I did not build in the private target dir. Its fit was checked by reading.
- I did not run mutation runs against product code for the sampled behavioral tests, because this cell must change no product code.
