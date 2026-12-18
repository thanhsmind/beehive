# vr-41t — independent check of vr-41

Read when: you need to know whether the vr-41 table of the 52 audited critical patterns, its 7 "both" rows and its named regression tests stand up to an independent re-run.

Checked commit: `2b82611fc` (`git log --grep 'cell: vr-41$'`). The tester shares no context with the vr-41 implementer.

## Verdict

Confirmed. The status recount, the 16 sampled rows, the 7 rows vr-41 changed, the release-on-red replay, the cell verify and the full suite are all green. No test was weakened and no added test asserts behavior the product lacks. The two notes below are not reds and are recorded for the owner.

## Cases

| # | case | command | exit | result |
|---|---|---|---|---|
| 1 | find the vr-41 commit | `git log --grep 'cell: vr-41$' --format='%H %s'` | 0 | one commit, `2b82611fcc1b217c1c902fb13d0ed5bb0bef7e65` |
| 2 | recount the status column with a script | `python3 -I /tmp/vr41t/recount.py docs/history/verify-results/reports/vr-41.md` (counts column 4 of each `\| 2026` row) | 0 | 52 rows, 52 unique stems; both 7, signature only 1, test only 23, neither 21. This matches the count line in vr-41.md |
| 3 | no test weakened | `git diff 2b82611fc^ 2b82611fc \| grep -c '^-[^-]'` | 0 | 0 removed lines in the whole commit. The only test file it touches is `critical_signatures.rs`, +88 lines: two helpers, `pair_status`, and the two tests `the_vr_41_table_matches_the_frontmatter` and `every_named_regression_test_exists` |
| 4 | the 7 named tests existed before vr-41 | `git show 2b82611fc^:<file> \| rg -c "fn <test>\("` for each test | 0 | each returns 1. vr-41 only added a `regression_test` key to 7 pattern frontmatters and wrote no new product-facing test |
| 5 | each "both" signature is printed in packages/bee-rs | `rg -F -c "<signature text>" packages/bee-rs` | 0 | 6 of 7 are in product source: `hooks/model_guard.rs`, `verbs/state_group/store.rs`, `verbs/cells/obligation.rs`, `verbs/state_group/policy.rs`, `verbs/cells/sync_door.rs`, `verbs/state_group/plan_claims.rs`. The 7th, `expected a native verdict, got Delegate`, appears only in `hooks/write_guard/tests.rs:80,5704` (see note 1) |
| 6 | the "signature only" signature is printed in packages/bee-rs | `rg -F -c "a published tag is the one thing a release can never take back" packages/bee-rs` | 1 | not in packages/bee-rs. It is in `scripts/release.sh:297,351`, which matches its `signature_source` (see note 2) |
| 7 | 8 sampled unit tests in the bee binary | `cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- marker_allows_anchored_only compounding_is_never_settable_directly regen_obligation_fires_refuses_and_can_be_acked a_bare_skill_name_prediction_is_named_as_a_format_error sfg4_a_malformed_owner_heartbeat_never_stops_the_guard a_merged_approval_refuses_over_a_still_guessed_claim_and_writes_nothing two_long_run_ids_sharing_a_prefix_never_collapse_onto_one_name replay_with_matching_digest_returns_stored_receipt_and_spawns_nothing` | 0 | 8 passed, 0 failed |
| 8 | `start_feature_refuses_over_a_claimed_cell_with_zero_mutations` | `cargo test --release ... -p bee --test workflow_verbs -- <name> --exact` | 0 | 1 passed |
| 9 | `the_write_guard_treats_both_terminal_phases_as_closed_for_source_edits` | `... --test critical_regressions -- <name> --exact` | 0 | 1 passed |
| 10 | `a_write_guard_deny_reaches_the_host_as_exit_two_on_stderr` | `... --test hook_contracts -- <name> --exact` | 0 | 1 passed |
| 11 | `store_lock_serializes_concurrent_state_mutators_with_no_lost_update` | `... --test concurrency -- <name> --exact` | 0 | 1 passed |
| 12 | `canonical_and_vendored_statusline_are_byte_identical` | `... --test statusline_contract -- <name> --exact` | 0 | 1 passed |
| 13 | `terminal_phase_membership_copies_agree_and_are_the_known_four` | `... --test critical_regressions_2 -- <name> --exact` | 0 | 1 passed |
| 14 | `every_ci_lane_runs_the_suite_with_no_fail_fast` | `... --test critical_regressions_3 -- <name> --exact` | 0 | 1 passed |
| 15 | release-on-red replay | `... --test critical_signatures -- a_duplicated_release_on_red_row_counts_one_recurrence --exact` | 0 | 1 passed |
| 16 | release-on-red, the other side | `... --test critical_signatures -- two_distinct_release_on_red_events_count_two_and_a_near_miss_stays_untagged --exact` | 0 | 1 passed |
| 17 | cell verify | `PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures` | 0 | 22 passed, 0 failed, including `the_vr_41_table_matches_the_frontmatter` and `every_named_regression_test_exists` |
| 18 | clippy | `cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` | 0 | clean |
| 19 | full suite | `cargo test --release --no-fail-fast --manifest-path packages/bee-rs/Cargo.toml` | 0 | 66 targets, 7484 passed, 0 failed, 51 ignored |

## Sampled rows (16 of 52)

| pattern | status in table | signature in bee-rs | named test | test result |
|---|---|---|---|---|
| 20260711-a-control-token-in-free-text-is-injectable | both | yes, `hooks/model_guard.rs` | `marker_allows_anchored_only` | pass |
| 20260714-a-state-name-that-asserts-history-with-nothing | both | yes, `verbs/state_group/store.rs` | `compounding_is_never_settable_directly` | pass |
| 20260715-shipping-a-lib-file-means-shipping-the-manifest | both | yes, `verbs/cells/obligation.rs` | `regen_obligation_fires_refuses_and_can_be_acked` | pass |
| 20260724-worktree-inherits-stale-cells | both | yes, `verbs/state_group/policy.rs` | `start_feature_refuses_over_a_claimed_cell_with_zero_mutations` | pass |
| 20260825-a-guard-that-cannot-pass-teaches-agents-to-ack-it | both | yes, `verbs/cells/sync_door.rs` | `a_bare_skill_name_prediction_is_named_as_a_format_error` | pass |
| 20260829-a-guard-that-fails-open-on-data-it-merely-read | both | test file only, `hooks/write_guard/tests.rs` | `sfg4_a_malformed_owner_heartbeat_never_stops_the_guard` | pass |
| 20260830-existence-is-not-evidence | both | yes, `verbs/state_group/plan_claims.rs:146` | `a_merged_approval_refuses_over_a_still_guessed_claim_and_writes_nothing` | pass |
| 20260721-local-green-is-worthless-if-suites-inherit-harness | signature only | no, `scripts/release.sh` | none | n/a |
| 20260713-a-guard-that-tests-one-state-is-a | test only | n/a | `the_write_guard_treats_both_terminal_phases_as_closed_for_source_edits` | pass |
| 20260714-a-fail-open-host-swallows-fail-closed-throws | test only | n/a | `a_write_guard_deny_reaches_the_host_as_exit_two_on_stderr` | pass |
| 20260724-a-lost-update-race-closes-only-when-both-writers-lock | test only | n/a | `store_lock_serializes_concurrent_state_mutators_with_no_lost_update` | pass |
| 20260724-canonical-source-tests-cannot-see-vendoring-drift | test only | n/a | `canonical_and_vendored_statusline_are_byte_identical` | pass |
| 20260728-one-membership-hand-copied-six-times-has-no-owner-and-no-alarm | test only | n/a | `terminal_phase_membership_copies_agree_and_are_the_known_four` | pass |
| 20260825-cargo-test-stops-at-the-first-failing-target | test only | n/a | `every_ci_lane_runs_the_suite_with_no_fail_fast` | pass |
| 20260826-a-truncated-identifier-is-not-an-identifier | test only | n/a | `two_long_run_ids_sharing_a_prefix_never_collapse_onto_one_name` | pass |
| 20260920-an-exit-code-several-paths-produce-cannot-prove-a-side-effect-did-not-happen | test only | n/a | `replay_with_matching_digest_returns_stored_receipt_and_spawns_nothing` | pass |

All 7 rows that vr-41 changed are in the sample.

## Does each "both" test exercise its signature's path

- `compounding_is_never_settable_directly`, `regen_obligation_fires_refuses_and_can_be_acked`, `start_feature_refuses_over_a_claimed_cell_with_zero_mutations` and `a_bare_skill_name_prediction_is_named_as_a_format_error` assert the signature text itself.
- `a_merged_approval_refuses_over_a_still_guessed_claim_and_writes_nothing` asserts `row 1 is still labeled \`guessed\``, which is the first half of the same format string at `plan_claims.rs:146` that ends in the signature.
- `marker_allows_anchored_only` asserts only exit codes (0 or 2) for anchored and embedded markers. It does not assert the deny text that holds the signature (`model_guard.rs:989`). It still proves the behavior the pattern names.
- `sfg4_a_malformed_owner_heartbeat_never_stops_the_guard` asserts exit 2 and `bee write-policy` in stderr. Its helper `expect_done` panics with the signature text when the guard delegates, so a regression fails with exactly that text.

## Notes (not reds)

1. The 20260829 signature `expected a native verdict, got Delegate` is a panic message in a test helper (`hooks/write_guard/tests.rs:80`). The product never prints it. It matches what a failing regression test prints, which is the text an agent would see, so the signature works for recurrence matching in test output. It does not match anything a user sees at runtime. vr-41 did not add this signature. It only added `regression_test`.
2. The 20260721 signature is printed by `scripts/release.sh`, not by packages/bee-rs. The brief's check ("printed somewhere in packages/bee-rs") fails for this row as worded. The row is "signature only" and vr-41 did not change it. vr-41.md already says that no cargo test runs the script.

## Skipped

- A mutation check of `the_vr_41_table_matches_the_frontmatter` (edit one row and expect red) was not run. vr-41.md is outside this cell's files. The independent recount script in case 2 covers the same count.

## Environment

The worktree held uncommitted changes from a sibling cell during this check (`verbs/verdict/*`, `tests/verdict_*`, two verdict fixtures, `verdict-protocol.md`, `vr-40t.md`). Cases 18 and 19 ran over those changes. This cell commits only this report.
