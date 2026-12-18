# vr-6t — independent check of vr-6 (critical pattern signatures and the release-on-red replay)

Read when: you need to know whether vr-6 meets D8, what was run to check it, and which BEE-03 cases are still open.

Cell under test: vr-6, round 2 (the rework). `git log --grep 'cell: vr-6'` lists dd44b0a82 (round 1), 0c5f6a586 (the rework) and 714040182 (adds the event id to the eval test rows). PRD BEE-03, decision D8, contract 6f66a551.
Tester: vrw-vr-6t. I share no context with the implementer. Date 2026-12-18. Tested revision: HEAD cfd9c9949 on wt/verify-results, built in a clean detached worktree with a private `CARGO_TARGET_DIR`.

This report replaces the round-1 report (5ec6aeb2c). Round 1 checked dd44b0a82. Its Finding 1 (59 slug signatures that all share one template sample) is gone in the rework.

## Result

Red against D8 and contract 6f66a551. The mechanical tests pass.

- `critical_signatures`: 8 passed, 0 failed (exit 0). The rework drops the slug signatures. The 3 signatures left are real printed text, and each sample is verbatim at its source line.
- D8 says each critical pattern carries `signature` and `signature_sample`. Contract 6f66a551 says the same, and so does the first vr-6 truth ("every critical pattern has a compiling signature whose sample matches"). Today only 3 of 60 critical patterns carry a signature. 3 more are `behavioral`, and 54 are listed `unguarded`. No logged decision amends D8 to allow `behavioral` or `unguarded`. The plan sends this gap to vr-17 and vr-18a-c, but vr-6 as capped does not meet it (Finding 1).
- The replay counts one recurrence, but only because its fixture adds an `id` field. The real error-ledger writer never writes that field (Finding 2).
- `knowledge_ratchet` is red on a clean HEAD: `dangling_source: 2 findings, baseline 0` (exit 101). This is the D1 gap, and it was already present before vr-6 (Finding 5).

A red result is a finding. I recorded each one and stopped. I changed no product code and added no test (see "Tests not added").

## Commands

All rows ran in a clean detached worktree of HEAD cfd9c9949 (`git worktree add --detach`, mktemp dir) with `CARGO_TARGET_DIR` set to a private dir. Python ran with `-I`.

| # | Command | Exit | Result |
|---|---|---|---|
| 1 | `python3 -I count.py <worktree>`: parses each `docs/knowledge/patterns/*.md` frontmatter and counts `critical`, `signature`, `signature_sample`, `signature_source`, `signature_kind`, `regression_test` | 0 | table below |
| 2 | `rg -c '^  critical: true' docs/knowledge/patterns \| wc -l` | 0 | 60 files |
| 3 | `rg -l '^  signature: ' docs/knowledge/patterns` | 0 | 6 files: the 3 critical below, plus 3 non-critical slug signatures (20260814 x2, 20260822) |
| 4 | cell verify, part 1: `PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures` | 0 | `test result: ok. 8 passed; 0 failed; 0 ignored` |
| 5 | cell verify, part 2: `PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_ratchet` | 101 | `test result: FAILED. 1 passed; 1 failed`. `knowledge_check_findings_never_exceed_the_baseline` panics at `knowledge_ratchet.rs:73` with `dangling_source: 2 findings, baseline 0` |
| 6 | `bee knowledge check --json` (the release binary from row 4) | 0 | 918 findings, 0 whose message names `signature`. Over the ratchet baseline: `dangling_source` 2 vs 0. `not_canonical` 65 vs 65 |
| 7 | `rg -c '"id":' .bee/logs/errors.jsonl` (bee store, read-only) | 1 | 0 of 926 `bee-error/1` rows carry `id` |
| 8 | `rg -c '"id":' .bee/supervisor/events.jsonl` (bee store, read-only) | 0 | 2232 of 2232 detector events carry `id`, with no duplicate ids |
| 9 | `rg -n 'release_on_red' packages/bee-rs scripts` | 0 | only `tests/critical_signatures.rs`. No writer emits that code |
| 10 | round proof: `PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` | 0 | no warnings |
| 11 | round proof: `PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo test --release --no-fail-fast --manifest-path packages/bee-rs/Cargo.toml` | 101 | 60 targets: 7341 passed, 5 failed, 51 ignored. Failed targets: `-p bee --bin bee` (4) and `-p bee --test knowledge_ratchet` (1, Finding 5) |
| 12 | the 4 `--bin bee` failures, rerun from the non-temp checkout `/mnt/data/.../beehive--wt--verify-results` (HEAD plus this report) with a fresh `CARGO_TARGET_DIR`: `cargo test --release ... -p bee --bin bee -- errors_record_in_a_test_build_writes_nothing_under_a_root_outside_temp_dir cross_project_a_git_only_repo_outside_temp_stays_refused cross_project_a_parent_segment_escape_from_a_temp_clone_is_refused cross_project_a_symlink_escape_from_a_temp_clone_is_refused` | 0 | 4 passed, 0 failed |

## Count: critical patterns by guard kind (row 1)

| Measure | Value |
|---|---|
| Pattern files with frontmatter | 185 |
| Critical | 60 |
| With `signature` (and `signature_sample`, `signature_source`) | 3 |
| Without `signature` | **57** (expected 0 under D8) |
| `signature_kind: behavioral` with `regression_test` | 3 |
| Unguarded (no signature, not behavioral), all listed in `vr-6-review.md` | 54 |
| Unguarded rows in `vr-6-review.md` that share the same reason text | 54 of 54 |

## The guarded patterns, and five random ones

I checked all 6 guarded patterns. I also drew `random.seed(61218)`, `random.sample` over the 60 criticals. That draw picked 1 signature, 1 behavioral and 3 unguarded patterns.

| Pattern | Kind | Evidence | Real? |
|---|---|---|---|
| 20260724-worktree-inherits-stale-cells (random) | signature | sample `startFeature: refused — claimed cell(s) remain: ` is verbatim in the `format!` at `src/verbs/state_group/policy.rs:558` | yes, product text |
| 20260825-a-guard-that-cannot-pass-teaches-agents-to-ack-it | signature | sample `predicted but untouched: bee-reviewing` is verbatim at `src/verbs/cells/tests.rs:10739`, a test assertion. The product prints `predicted but untouched: {}` at `src/verbs/cells/sync_door.rs:112` | yes, a real printed line, quoted from its test |
| 20261218-a-release-tagged-while-required-ci-is-red-on-the-same-sha | signature | sample `required CI is not green on ${HEAD_SHA:0:8} — nothing tagged` is verbatim at `scripts/release.sh:349` | source text, not printed text: the shell variable is unexpanded, and the replay test substitutes `0af4ed9f` |
| 20260821-a-vendored-binary-is-a-second-place-the-feature-must-land (random) | behavioral | `fn vendored_binary_planned_when_host_binary_stale` exists at `src/onboard/tests.rs:3144` and plants a stale host binary | yes |
| 20260724-a-lost-update-race-closes-only-when-both-writers-lock | behavioral | `fn store_lock_serializes_concurrent_state_mutators_with_no_lost_update` at `tests/concurrency.rs:808` | yes |
| 20260724-canonical-source-tests-cannot-see-vendoring-drift | behavioral | `fn canonical_and_vendored_statusline_are_byte_identical` at `tests/statusline_contract.rs:48` | yes |
| 20260818-defaults-merged-into-a-read-erase-the-difference-between-absent-and-refused (random) | unguarded | no sample. `evidence: wired` | no text to check; reason is the shared template |
| 20260825-plausibility-is-not-evidence-and-only-a-second-reader-catches-it (random) | unguarded | no sample | no text to check; reason is the shared template |
| 20260710-never-release-another-agents-reservations-on-a-stall (random) | unguarded | no sample. My bounded `rg` for a `fn` naming stall and reservation found none | no text to check; reason is the shared template |

## Acceptance cases

| Case (vr-6 action, D8, contract 6f66a551) | Test or command | Result |
|---|---|---|
| Every critical pattern has `signature` and `signature_sample` | rows 1-3 | **fail**: 3 of 60 (Finding 1) |
| Each regex compiles and its sample matches | `every_signature_compiles_and_matches_its_own_sample` (row 4) | pass for the 3 |
| Each sample is verbatim at its `signature_source` | `every_sample_is_verbatim_at_its_signature_source` (row 4) + the table above | pass; one sample is unexpanded shell source (Finding 4) |
| No sample matches another pattern's signature; exceptions listed | `no_sample_matches_another_critical_patterns_signature` (`CROSS_MATCH_EXCEPTIONS` empty) | pass, over 3 samples |
| No templated sample | `no_sample_is_a_template_with_only_the_slug_changed` | pass for samples. The 54 unguarded reasons are one repeated text, which this test does not check (Finding 1) |
| Ids and signatures are unique | `signature_ids_and_signatures_are_unique` | pass |
| Behavioral patterns name an existing test | `behavioral_patterns_name_an_existing_regression_test` | pass (3 of 3, confirmed by hand above) |
| Unguarded patterns are listed in the review | `every_critical_pattern_is_a_signature_behavioral_or_listed_unguarded` | pass. The listing is not accurate for at least 2 rows (Finding 3) |
| The 7 older signatures are kept, with a sample added | `git show 973ac3eff:<file>` vs HEAD for each critical file with a signature at baseline | **fail**: all 7 baseline signatures (20260805, 20260806, 20260807, 20260812, 20260813, 20260814-a-phase-record, 20260821-a-faked-seam) are removed, and the 7 patterns are now `unguarded` (Finding 6) |
| A matcher tags ledger rows with the critical pattern id | `report_errors::tag_critical_patterns`, `bee report errors --by pattern` | pass for release-on-red in a fixture only. No test replays the other 2 signatures through the matcher |
| Replay: one release-on-red row plus noise and a duplicate counts exactly one recurrence | `a_duplicated_release_on_red_row_counts_one_recurrence` | pass in the fixture, but the dedup depends on an `id` that real ledger rows lack (Finding 2) |
| A release-on-red critical pattern exists | `20261218-a-release-tagged-while-required-ci-is-red-on-the-same-sha.md` | pass |
| `bee knowledge check` accepts the new keys without a warning | row 6 | pass (0 findings name `signature`; no test pins it) |
| Cell verify green | rows 4-5 | **fail** (Finding 5) |

## Findings

1. **D8 is not met: 57 of 60 critical patterns have no signature.** The rework replaces the round-1 slugs with 3 real signatures, 3 behavioral guards and 54 `unguarded` rows. That makes the review more honest. But D8 and contract 6f66a551 both require a signature on every critical pattern, and no logged decision adds the `behavioral` or `unguarded` kinds. All 54 unguarded rows share one reason ("a design or process lesson with no text printed on recurrence and no cargo test that guards it"). That is template text, which vr-17's prohibition names. The plan's vr-17 and vr-18a-c are meant to close this gap. Until one of them lands, or D8 is amended with a recorded decision, BEE-03 is not accepted.
2. **The replay proves dedup only for a field that real ledger rows do not have.** The rework keys dedup on `(source, id)`. A row with no `id` is never merged. `ErrorEvent` (`src/errors.rs:43`) has no `id` field, and 0 of 926 real `errors.jsonl` rows carry one (row 7). The replay fixture writes `"id": "evt-release-1"` into `errors.jsonl`, so it passes. A real release-on-red row logged twice would count twice. Only detector events carry ids (row 8). In addition, nothing writes a `release_on_red` row today (row 9): `release.sh` prints its refusal to stderr and never to the ledger. So the recurrence counted in D8 can only come from a fixture. The round-1 tester's worry (the dedup key included `ts`) is fixed for detector events, and in exchange real ledger rows are never deduped.
3. **The unguarded list misses guards that the patterns name themselves.** Two critical patterns listed `unguarded` have `evidence: exercised`, and their `evidence_ref` names existing tests: `20260829-a-guard-that-fails-open-on-data-it-merely-read` names the `sfg3_*`–`sfg6_*` cases in `src/hooks/write_guard/tests.rs` (18 such `fn`s exist), with a failure text `expected a native verdict, got Delegate`. `20260807-fix-the-fan-out-not-the-cell-of-it-that-was-reported` names `bare_id_label_on_a_cell_dispatch_is_rewritten_to_carry_the_title` (exists, `src/hooks/model_guard.rs:3317`). The review says it ran a keyword search, not a per-pattern audit. Reading `evidence_ref` was the cheaper check, and it shows the 54 is an upper bound. Another 23 unguarded criticals are `evidence: wired`. I did not check those one by one.
4. **The release-on-red sample is source text, and `bee knowledge report` can never count a regex signature.** The sample keeps the unexpanded `${HEAD_SHA:0:8}`, so it is what the script contains, not what it prints. The regex `\S+` happens to match both. Round-1 Finding 4 still stands and is wider now: `knowledge/report.rs:154` `measure_recurrence` matches a signature as a literal substring (`decision_text(entry).contains(signature)`). All 3 critical signatures now contain regex syntax (`\(s\)`, `\S+`), so each will report 0 recurrences forever in `bee knowledge report`. Only `bee report errors --by pattern` applies them as a regex. One owner should make both readers agree.
5. **`knowledge_ratchet` is red on a clean HEAD, and vr-6 did not cause it.** `dangling_source` 2 vs baseline 0. Both sources name the gitignored `.bee/bin/bee`: `areas/doctrine-layer/agent-facing-state-query-cli-surface.md` and `patterns/20260805-source-that-ships-without-reinstalling-the-binary-the-hooks-call-is-inert.md`. This is the D1 case, and round 1 showed it already existed at dd44b0a82^. vr-6's handoff says "knowledge_ratchet 66 vs 65 not_canonical remains red". On a clean HEAD, `not_canonical` is 65, equal to its baseline (row 6). The 66 most likely came from a dirty shared tree. vr-16 owns the D1 fix.
6. **The 7 signatures that existed at baseline 973ac3eff were deleted, not kept.** The vr-6 action says "Keep the 7 existing signatures; add a sample to them." Those 7 were slug tokens, and `bee knowledge report` matches a slug literally against decision and capture-queue text. Deleting them gets rid of fake regexes, but those 7 patterns can no longer be counted by any reader. One of them, 20260807, has a named test (Finding 3). I found no logged decision for the deletion.

## Tests not added

This round declared only this report as writable. Reserving a test file needs a bee command that the brief forbids. So I added no test function. These tests are still missing, and each would be red today unless noted:
- a release-on-red row written twice to `errors.jsonl` the way `ErrorEvent` serializes it (no `id`) counts one recurrence (red: Finding 2);
- `bee report errors --by pattern` tags a ledger row whose detail is the printed `startFeature: refused — claimed cell(s) remain: vr-1. FIX: …` line, and the `predicted but untouched: …` line, with their pattern ids (expected green; untested);
- `bee knowledge report` counts a recurrence for a regex signature (red: Finding 4);
- an unguarded pattern whose `evidence_ref` names an existing `fn` fails the review check (red: Finding 3);
- `bee knowledge check --json` on the real bundle has no finding that names `signature`, `signature_kind`, `signature_source` or `regression_test` (expected green; untested).

## Round proof

clippy with `-D warnings` exits 0 (row 10). The full suite with `--no-fail-fast` exits 101 (row 11), with 5 failures:
- `knowledge_ratchet::knowledge_check_findings_never_exceed_the_baseline`: the D1 red (Finding 5), not caused by vr-6.
- 4 `--bin bee` tests that need `CARGO_MANIFEST_DIR` to sit outside the system temp dir: `errors::tests::errors_record_in_a_test_build_writes_nothing_under_a_root_outside_temp_dir` and 3 `hooks::write_guard::tests::cross_project_*` tests. My clean worktree lived under `/tmp`, so these failed there. They panic with "the manifest dir must sit outside the temp dir" or the matching `errors.jsonl` assertion. Rebuilt from the non-temp checkout, all 4 pass (row 12). A clean-checkout recipe that uses `mktemp -d` (vr-16 and vr-16t) will hit the same 4 failures unless the checkout is placed outside `$TMPDIR`.
