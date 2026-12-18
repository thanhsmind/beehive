# vr-46t: independent check of vr-46 (knowledge ratchet baseline, test support out of signature product text)

Read when: you need to know whether the knowledge ratchet baseline of 349 `dangling_code_path` findings holds in a fresh clone and in the worktree, and whether `product_text()` in `tests/critical_signatures.rs` really keeps cfg(test) support files out of the signature scan.

Result: green, with no finding against vr-46. The tester shares no context with the vr-46 implementer. No product code, test code, fixture or bee state was changed in this repository. All probes ran in throwaway clones outside the repository.

## What was read

- The vr-46 commit `94b96b8831da2ddfdd106a1d647657f02648823a`, found with `git log --grep 'cell: vr-46$'`, and its diff of `packages/bee-rs/crates/bee/tests/critical_signatures.rs` (`product_text()`).
- `docs/history/verify-results/reports/vr-46.md`, `tests/knowledge_ratchet.rs`, `tests/fixtures/knowledge_ratchet.json` and its git history.
- The `both` rows of `docs/history/verify-results/reports/vr-41.md`, and the `signature` field of each matching file in `docs/knowledge/patterns/`.

The branch HEAD during the checks was `e5a5da1d2`. That is one sibling commit after vr-46, and it touches only `docs/history/verify-results/plan.md`. The worktree also held a sibling's uncommitted edit to `tests/verdict_authority.rs` and an untracked `reports/vr-45t.md`. Neither is in this commit.

## Cases

| # | Case | Command | Exit | Result |
|---|---|---|---|---|
| 1 | Find the vr-46 commit | `git log --grep 'cell: vr-46$' --format='%H %s'` | 0 | one commit, `94b96b883`. It touches `critical_signatures.rs` and `reports/vr-46.md` only, not the ratchet fixture |
| 2 | Fresh clone of the branch HEAD | `git clone --branch wt/verify-results . <scratch>/clone`, then `git status --short` | 0 | HEAD `e5a5da1d2`, 0 untracked or modified files |
| 3 | Ratchet in the fresh clone | `CARGO_TARGET_DIR=<scratch>/target cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_ratchet` (run in the clone) | 0 | `test result: ok. 2 passed; 0 failed` |
| 4 | Ratchet in the worktree | the same `cargo test … --test knowledge_ratchet` in the worktree | 0 | `test result: ok. 2 passed; 0 failed` |
| 5 | Worktree counts by code | `packages/bee-rs/target/release/bee knowledge check --json`, `jq` group by `code` across `okf`/`profile` `errors`/`warnings`, without `stale_anchor` (the same filter as `current_counts()`) | 0 | `dangling_code_path` 349, `directory_anchor` 59, `evidence_ref_missing_path` 1, `invalid_evidence_state` 12, `long_concept` 30, `missing_read_when` 293, `not_canonical` 65. Equal to the fixture for every code |
| 6 | Compare the two counts | cases 3 and 4. The test fails when a count is above or below the baseline | - | the clone and the worktree both equal the fixture, so both give 349. The 348 seen in vr-43t was not reproduced |
| 7 | Baseline only went down | `git log -- tests/fixtures/knowledge_ratchet.json` and `git show <c> -- <fixture>` for each commit; `git diff $(git merge-base HEAD main) HEAD -- <fixture>` | 0 | no change on this branch (empty diff since the merge base `04f6e279a`). Every past change lowers a count, with one exception: `3059ab048` (2026-12-05, on main) reset `dangling_code_path` from 334 to 353 when the check began judging against git-tracked paths. Since then the count has only gone down: 353, 351, 350, 349 |
| 8 | Which files are cfg(test) modules | `rg -U '#\[cfg\(test\)\]\s*(#\[[^\]]*\]\s*)*(pub(\([a-z]+\))?\s+)?mod\s+\w+\s*;' packages/bee-rs/crates` | 0 | 15 `mod tests`, 1 `mod test_support` (`src/main.rs:42`), 1 `mod tests_no_pane` with `#[path = "tests.rs"]` (`src/herding/run.rs:17259`). The only cfg(test) support file outside a `tests.rs` is `src/test_support.rs` |
| 9 | Name collisions with product files | `fd -t f '^(tests\|tests_no_pane\|test_support\|mod)\.rs$' packages/bee-rs/crates` | 0 | only `test_support.rs` and `tests.rs` files match. No product file is skipped by mistake today |
| 10 | Recount the table | `awk -F'\|'` over the pattern rows of `vr-41.md`, column 5, `sort \| uniq -c` | 0 | 8 both, 1 signature only, 22 test only, 21 neither: 52 in all, as `vr-41.md` states |
| 11 | Each both signature against product source without test support | `rg -n -e '<signature>' packages/bee-rs/crates scripts --glob '*.rs' --glob 'scripts/**/*.sh' --glob '!tests.rs' --glob '!**/tests/**' --glob '!test_support.rs'`, then the line of the first inline `#[cfg(test)] mod … {` in each hit file | 0 | all 8 hit product code above any inline test module (table below) |
| 12 | Mutation: a signature only in test support, at HEAD | second fresh clone, then `test_support.rs` line 1 gets `pub const VR46T_PROBE: &str = "vr46t probe text that lives only in test support";` and the 20260818 pattern's `signature` gets that text. Then `cargo test --release … --test critical_signatures every_signature_matches_text_in_non_test_product_source` | 101 | fails: `signature "vr46t probe text that lives only in test support" matches no text in non-test product source`. The new `product_text()` leaves `test_support.rs` out |
| 13 | Same mutation, pre-vr-46 `product_text()` (control) | the same clone, with `git show 94b96b883^:…/critical_signatures.rs` written over the test file, same `cargo test` | 0 | `1 passed`. The old scan read `test_support.rs` text up to its inline `mod tests`, so the probe counted as product text. Cases 12 and 13 together show that vr-46 changed exactly this |
| 14 | Cell verify, first run | the cell's `verify` command in the worktree | 101 | ratchet `2 passed`; critical_signatures `22 passed; 2 failed`. Both failures, `a_duplicated_release_on_red_row_counts_one_recurrence` and `two_distinct_release_on_red_events_count_two_and_a_near_miss_stays_untagged`, panic at `critical_signatures.rs:366` with `Os { code: 122, kind: QuotaExceeded, message: "Disk quota exceeded" }`. The user's `/tmp` quota was full. This is the environment, not vr-46 |
| 15 | Cell verify, rerun with temp files off `/tmp` | `TMPDIR=<scratch>/tmp` plus the same `verify` command | 0 | ratchet `test result: ok. 2 passed; 0 failed`; critical_signatures `test result: ok. 24 passed; 0 failed` |
| 16 | Brief proof: clippy and full suite | `cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings && cargo test --release --no-fail-fast --manifest-path packages/bee-rs/Cargo.toml` | see below | cases 17 to 20 in "Full suite" |

### Case 11: the 8 both rows

| Pattern | Signature | Product hit | First inline test module in that file |
|---|---|---|---|
| 20260711-a-control-token-in-free-text-is-injectable | `does not count, and a marker in any other field is ignored` | `src/hooks/model_guard.rs:989` | line 1938 |
| 20260714-a-state-name-that-asserts-history-with-nothing | `is not settable directly — it is produced only by RECORDING a real scribing run` | `src/verbs/state_group/store.rs:230` | line 798 |
| 20260715-shipping-a-lib-file-means-shipping-the-manifest | `REGEN_OBLIGATION — cell` | `src/verbs/cells/obligation.rs:217` | line 371 |
| 20260724-worktree-inherits-stale-cells | `startFeature: refused — claimed cell\(s\) remain: ` | `src/verbs/state_group/policy.rs:558` | line 822 |
| 20260818-a-write-placed-before-a-self-check-makes-the | `tracked files are modified after the merge commit landed` | `src/verbs/worktree/phases.rs:1252` | none |
| 20260825-a-guard-that-cannot-pass-teaches-agents-to-ack-it | `predicted but untouched: \S+` | `src/verbs/cells/sync_door.rs:112` | none |
| 20260829-a-guard-that-fails-open-on-data-it-merely-read | `a second write-capable session defaults to isolation, never a shared write into the same checkout` | `src/hooks/write_guard/checks.rs:602` | none |
| 20260830-existence-is-not-evidence | `the plan's shape rests on something nobody looked at` | `src/verbs/state_group/plan_claims.rs:146` | line 361 |

None of the 8 rows depends on test support text, so `vr-41.md` and `vr-43.md` need no downgrade. This agrees with vr-46.

## Full suite

| # | Case | Command | Exit | Result |
|---|---|---|---|---|
| 17 | Clippy | `TMPDIR=<scratch>/tmp cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` | 0 | no denied lint. `cargo test` began only after `&&`, which shows clippy passed |
| 18 | Full suite, first run (background) | `TMPDIR=<scratch>/tmp cargo test --release --no-fail-fast --manifest-path packages/bee-rs/Cargo.toml` | 144 | stopped after the `bee` bin unit tests (`6677 passed; 5 failed; 31 ignored`). No integration test target ran |
| 19 | Full suite, rerun (foreground) | the same command | 101 | every integration test target and the `fleet` crate: `ok` (`critical_signatures` 24 passed, `knowledge_ratchet` 2 passed, `verdict_authority` 22 passed, 1 ignored). The only failure is `error: 1 target failed: -p bee --bin bee`: `6677 passed; 5 failed; 31 ignored` |
| 20 | The 5 bin failures with the default temp dir | `cargo test --release … -p bee --bin bee -- <name>` with no `TMPDIR` override, for `memory_note_t13_a_utf8_name_spelling_another_notes_hex_key_does_not_share_its_stamp`, `bash_cd_` (4 tests) and `bash_write_before_cd_keeps_its_own_denial_wording` | 0 | `1 passed`, `4 passed`, `1 passed`. All 5 pass |

The 5 failures in case 19 came from the `TMPDIR` override, not from vr-46. Four `write_guard` tests assume the temp dir is `/tmp`: they panicked with `bee cross-project guard: "/tmp" belongs to another project`. The `activity` test panicked with `File name too long` under the longer scratch path. Case 20 shows that all 5 pass with the default `/tmp`. vr-46 changed only `tests/critical_signatures.rs`, an integration test file that is not compiled into the `bee` bin target. The full suite was not green in a single run here, because `/tmp` was over quota (case 14) and moving `TMPDIR` off it breaks these 5 tests. The cell's `verify_owner` puts the full suite at the end of the feature, before merge.

## Findings

No finding against vr-46. These are limits of the new scan. None of them misleads the scan today:

1. The skip works by bare module name across all crates. A product file named `test_support.rs` or `tests_no_pane.rs` (or `<name>/mod.rs`) in any crate would be dropped if any crate declared `#[cfg(test)] mod <name>;`. Case 9 shows no such file today.
2. A `#[cfg(test)] #[path = "x.rs"] mod y;` is skipped by its module name `y`, not by its file `x.rs`. The only such declaration today, `tests_no_pane`, points at `tests.rs`, which the `tests` name already skips. A future one that points at another file would leak into product text.
3. For a cfg(test) module kept in a directory, only `<name>/mod.rs` (or `<name>.rs`) is skipped. Child files such as `<name>/helpers.rs` are not. No cfg(test) module directory exists today.
4. Finding 1 of vr-43t, a test that the 20260818 signature is printed by the product path, is still open. vr-46 says so, and this check did not change that.

## Departures and environment

- The `/tmp` volume hit the user's disk quota during this check. My first scratch clone under `/tmp` was deleted, and every later clone, build and temp file used a scratch directory under `~/.cache`. Case 14 is the only test red, and it is from the quota.
- The bee write guard refused a `git checkout -- …` inside the first scratch clone (2 workers live in the checkout). I did not retry it and did not restore those files another way. I made a second fresh clone for cases 12 and 13.
- Case 5 ran the built `bee knowledge check --json` read-only in the worktree. It is the same call `knowledge_ratchet` makes, and I ran it to read the counts by code. The brief allows only `bee herding notify`, so this is recorded as a departure.
