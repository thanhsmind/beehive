# vr-57t — independent check of vr-57

Read when: you need the independent evidence that the vr-57 release CI wait test reads the real `scripts/release.sh`, goes red when the signature leaves the CI wait fail line, and never reports green-with-exit-1 as a red verdict.

Checked commit `86a76d9ac` (`git log --grep 'cell: vr-57$'`). Nothing in the repo was fixed. Every mutation ran in a scratch copy made with `git archive HEAD | tar -x -C /var/tmp/vr57t-scratch`, built into `CARGO_TARGET_DIR=/var/tmp/vr57t-target`. Every cargo command ran with `TMPDIR=/var/tmp TMP=/var/tmp TEMP=/var/tmp` and `$HOME/.cargo/bin` on PATH.

## Cases

| # | case | command | exit | result |
|---|---|---|---|---|
| 1 | the test reads the real script | read `release_ci_wait_harness` in the diff | — | it calls `read(root, "scripts/release.sh")` and cuts from the line starting `CI_WAIT_SECS=` to the first bare `done` line. The cut is behind the script's own `log()` and `fail()` lines. The test file holds no copy of the loop. |
| 2 | no git push, gh or authorize_release | `git show 86a76d9ac -- packages/bee-rs/crates/bee/tests/proof_gate.rs \| rg '^\+.*(git\|"gh"\|\bgh\b\|authorize\|push)'` | 1 | 0 hits in the added lines |
| 3 | the cut holds no git push, gh or authorize_release | `sed -n 338,360p scripts/release.sh \| rg -c '\bgit\b\|\bgh\b\|authorize_release\|push'` | 1 | 0 hits. `authorize_release` (lines 120, 139, 193, 331) and `git push origin main` (335) all sit before line 338. The tag push comes after the loop's `done`. |
| 4 | scratch baseline | `cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test proof_gate release_ci_wait` in the scratch copy | 0 | 1 passed |
| 5 | signature removed from the CI wait fail line (scratch) | `sed -i '351s/; a published tag is the one thing a release can never take back//' scripts/release.sh`, then the case 4 command | 101 | 1 failed: `verdict red must print the signature`, and stderr shows `release  FAIL: required CI is not green on 01234567 — nothing tagged. Fix CI on main, ...`. The signature still appears once in the file (line 297, the test-gate fail line), and the test still goes red. So it checks the CI wait cut, not the whole file. |
| 6 | restored (scratch) | `cp` of the saved original, `cmp` with the worktree's `scripts/release.sh` (exit 0), then the case 4 command | 0 | 1 passed |
| 7 | stub prints verdict green and exits 1 (scratch) | added a scratch-only test to the scratch `proof_gate.rs` that calls `run_release_ci_wait("green", 1)`, then `cargo test ... --test proof_gate scratch_green -- --nocapture` | 0 | 1 passed in 3.03s. Three `waiting on 01234567 (check exit 1)` lines print, then `FAIL: required CI did not go green on 01234567 within 3s`. The signature is absent and `CI-WAIT-PASSED` is absent. The loop did not take the red branch: it waited out the deadline. |
| 8 | table and frontmatter agree | parse `bee03-table.json` and read the pattern frontmatter | — | row `20260721-local-green-is-worthless-if-suites-inherit-harness`: status done, `regression_test` matches the frontmatter `regression_test` exactly, `signature` matches the frontmatter `signature` and `signature_sample`, and `product_source` `scripts/release.sh:349` matches `signature_source`. Both replays are true and `reason` and `evidence_path` are null. |
| 9 | table counts | `python3 -I` with `collections.Counter` over the rows' `status` | 0 | 52 rows: done 10, needs_owner_decision 16, not_reproducible 26 |
| 10 | vr-57 cell verify | `cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test proof_gate --test critical_signatures` | 0 | critical_signatures 39 passed, 0 failed; proof_gate 9 passed, 0 failed |
| 11 | clippy on the bee crate tests | `cargo clippy --manifest-path packages/bee-rs/Cargo.toml -p bee --tests --keep-going -- -D warnings` | 101 | 153 `error:` lines and 18 targets that do not compile, rustc and clippy 1.98.0. None is in `proof_gate.rs`. The errors sit in files vr-57 did not touch, for example `gate_preview.rs` 18, `pointer_integrity.rs` 5 and `critical_signatures.rs` 3. The lints are `collapsible_if`, the disallowed `Path::strip_prefix`, `manual_strip`, `type_complexity` and `contains()` over `iter().any()`. |
| 12 | clippy on the vr-57 target alone | `touch` on `proof_gate.rs`, then `cargo clippy --manifest-path packages/bee-rs/Cargo.toml -p bee --test proof_gate -- -D warnings` | 0 | clean |

## Findings

- vr-57 holds on every case the cell names: it reads the real script, goes red without the signature, comes back green on restore, never takes the red branch on green with exit 1, and its counts and frontmatter agree.
- Clippy `-D warnings` over all bee crate tests is red at `86a76d9ac`, with 153 errors outside vr-57's file. This is not vr-57's regression, and it is a finding for the feature's full-suite run, which runs `cargo clippy ... -- -D warnings`. That proof command lints lib and bins without `--tests`, so it may not see the test-target errors. Not checked here.
- `product_source` and `signature_source` say `scripts/release.sh:349`. In the current script, line 349 is the `if [ "$CI_RC" -eq 1 ] && ... grep -Eq` red-verdict check, and the signature's `fail` line is 351. The anchor names the branch, not the text, and no test compares the line number. vr-57 kept the anchor as it found it.

## Not run

- The brief's full proof command (`cargo clippy ... -- -D warnings && cargo test --release --no-fail-fast ...`). The worker guard refused it: "it starts the full suite ... The full suite runs once per feature through `bee test`, not inside a cell". Case 10, the cell verify the guard names, ran in its place.
