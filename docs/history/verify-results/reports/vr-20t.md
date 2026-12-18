# vr-20t: independent check of vr-20 (Windows test hangs and failures)

Cell under test: vr-20, commit e3159d9fe (`git log --grep 'cell: vr-20$'`). Parent e0a419602.

Verdict: **vr-20's diff passes all three review checks, and the cell verify is green.** Two commands are red. Windows clippy fails on 106 errors that were already in the code. The full Linux test run had 1 flaky failure in a test that vr-20 did not change. Neither error comes from a line that vr-20 changed. Each one is recorded below as a finding. No product code was changed by this cell.

## Diff review

| Check | Method | Result |
|---|---|---|
| No assertion weakened or removed | `git show e3159d9fe -- packages/ \| rg '^[-+].*(cfg\|assert\|#\[test\]\|#\[ignore\])'`, then a read of each hunk | Pass. No `#[test]`, `#[ignore]` or `assert` line was removed. The one `assert` that changed (`lead_group.rs` test, `c1:r2` follow-up) now reads through `request_path(tmp, "c1:r2")` instead of the literal `.bee/lead/requests/c1:r2.json`. On unix, `file_id` is the identity function, so the test reads the same path. The other test edits keep their assertions: `write_guard` cross-project (same `cp_refused`), `write_guard` MEMORY.md (`Path::ends_with` is stricter than `str::ends_with`), `verdict` no-execute (same `!marker.exists()`), and `adapter` (the canonical form the product uses). |
| Each new cfg gate matches a product path that is itself platform-only | the same `rg` | Pass. vr-20 adds no `#[cfg(unix)]` or `#[cfg(windows)]` attribute. It adds one `cfg!(windows)` branch, in `lead_group::file_id` (escapes `%` and `:` in file names). Every writer and reader of those names goes through it: `request_path`, `answered_path`, `mail_dir`, and the prefix in `next_follow_up`. `primary_requests` reads rows by content, not by file name. On unix, paths are byte-for-byte the same as before. |
| Each hang fix removes the cause, not only adds a timeout | read `herding/run.rs` `execute_new` (lines 2885–2900) | Pass. In `execute_new`, the last write to job.json before `wait_for_round` is the pane/kind write (`write_json_atomic`). The test writer used to sleep 50 ms and could write its mark before that write, which then erased it. It now waits for `pane_id` in job.json and only then writes the mark, which removes the race. The 30 s deadline in `wait_for_pane_stamp` panics with a message, so a regression fails fast and does not hang until the 3600 s ceiling. |

Other product changes, read for unix side effects:
- `supply_chain::evaluate` now uses `harness_home()`. On unix that reads HOME, as before.
- `persist::normalized` collects path components. On unix this drops only interior `.` and trailing-slash forms, so it has no effect on the equality the watch list uses.
- `HOME_WATCH` is now joined one path part at a time. On unix the resulting path is the same as before.

## Commands

| # | Command | Exit | Result |
|---|---|---|---|
| 1 | Cell verify: `PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo check --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml` | 0 | `Finished release profile`, warnings only (17 in the bee bin test) |
| 2 | `cargo clippy --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` | 101 | **Red.** 106 `error` lines, 9 build targets fail to compile. The bee bin test alone has 84 errors. The fleet lib test, fleet `manifest_boundary` and the bee tests `installer_invocations`, `verification_contract_parity`, `specs_fence`, `skill_triggers`, `knowledge_in_the_flow_e2e` and `concurrency` fail too. See finding F1. |
| 3 | Proof part 1: `cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` (Linux) | 0 | clean |
| 4 | Proof part 2: `cargo test --release --no-fail-fast --manifest-path packages/bee-rs/Cargo.toml` (Linux) | 101 | **Red.** 63 test targets: 7365 passed, 1 failed, 51 ignored. The bee bin: 6637 passed, 1 failed, 31 ignored. The failure is `hooks::write_guard::tests::echo_of_a_quoted_git_stash_stays_allowed`. See finding F2. |
| 5 | `cargo test --release -p bee --bin bee -- echo_of_a_quoted_git_stash_stays_allowed`, 3 runs | 0 ×3 | 1 passed each time |
| 6 | `cargo test --release -p bee --bin bee -- hooks::write_guard` | 0 | 473 passed, 0 failed |

## Findings

- **F1 (consider): Windows clippy `-D warnings` is red, and vr-20's report misstates where the errors are.** vr-20 says the errors come only from fleet and a handful of `crates/bee/tests/*.rs` files, and that "no clippy error comes from the files this cell touched". In fact the bee bin test has 84 errors across about 40 source files. Two of those files are ones vr-20 touched: `herding/run.rs:10166` (`redundant_closure`) and `:13806` (`type_complexity`), and `verbs/lead_group.rs:636` (`type_complexity`). `git blame` dates all three lines to earlier commits ("bee herding run reads --task-file - from stdin", "Add a claude-session transport to herding run", "Add bee lead dispatch and mail on the Paseo helpers"). None of the 106 errors is on a line vr-20 changed. The Windows workflow does not run clippy, so this blocks nothing today. It does confirm the leader's backlog finding.
- **F2 (consider): a flaky Linux test, not caused by vr-20.** In the full parallel run, `build_git_fixture` → `run_git` in `write_guard/tests.rs:3114` failed with `NotFound` when it spawned `git`. The same test passes alone (3 out of 3 runs), and the whole `hooks::write_guard` module passes (473 out of 473). The likely cause, which is a guess: the `hooks/session_role.rs:743` test replaces PATH for the whole process while other tests run in parallel, so git cannot be found. vr-20 did not touch PATH, `session_role.rs`, or this test.
- **F3 (note): the product mark race is still open.** vr-20 says so itself. If a mark is written between job creation and the pane/kind write in `execute_new`, the in-memory rewrite of job.json overwrites it. The fix is in the tests only, which matches what vr-20 claims.
