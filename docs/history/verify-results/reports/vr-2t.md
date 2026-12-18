# vr-2t: independent check of vr-2 (BEE-01, D2)

Tester: vrw-vr-2t. Date: 2026-12-18. Worktree HEAD at the check: 479eaf5a1 to b06d87248. Commit under test: 964086833 (`cell: vr-2`, the only commit with that trailer). The brief also names f8d00ceb4 for vr-2, but that commit carries `cell: vr-7` and touches no vr-2 file.

## Result

**Red: a finding.** The D2 check passes. The Windows cross check exits 0 for every test target, and no test was deleted. The Windows clippy run with `-D warnings` exits 101. Eight of its errors happen only on Windows, and vr-2's own change causes three of them. As the cell says, I recorded the finding and stopped. I changed no product or test code and added no tests.

## Acceptance cases

| # | Acceptance case | Command | Exit | Result |
|---|---|---|---|---|
| A1 | cargo check of every test target for x86_64-pc-windows-gnu exits 0 (D2, the cell verify) | `cargo check --release --tests --keep-going --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml` | 0 | pass: 0 errors, 19 warnings in `bee` (bin test) |
| A2 | No unix-only test is deleted | `git diff 964086833~1 964086833 \| rg -c '^-\s*(#\[test\]\|fn \|async fn )'` | 1 (no match) | pass: 0 removed test or fn lines. The diff adds 7 lines and removes 2, and the 2 removed lines are both `#[cfg(unix)]` on helpers |
| A3 | The symlink test stays and still runs on Linux | `cargo test --release -p bee --bin bee hooks::activity` | 0 | pass: 128 passed, 0 failed. It includes `memory_note_msp_1t_a_symlinked_memory_dir_of_another_project_is_not_scanned ... ok` |
| A4 | Windows clippy with -D warnings passes ("fix what the Windows cfg exposes") | `cargo clippy --release --tests --keep-going --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` | 101 | **fail**: 152 error lines across 18 targets, `bee` (bin test) has 87 |
| A5 | Linux tests of the edited modules stay green | `cargo test --release -p bee --bin bee hooks::session_close` | 0 | pass: 199 passed, 0 failed |
| A6 | Same | `cargo test --release -p bee --bin bee verbs::feature_group` | 0 | pass: 27 passed, 0 failed. It includes the test that calls `seed_session_at` |
| A7 | Same | `cargo test --release -p bee --test hook_contracts` | 0 | pass: 17 passed |
| A8 | Same | `cargo test --release -p bee --test opencode_plugin_contracts` | 0 | 0 passed, 16 ignored (`#[ignore = "opencode support parked: decision 8c2fe638"]`; baseline 973ac3eff had 17 ignore attributes, so this predates vr-2) |
| A9 | Same | `cargo test --release -p bee --test pi_plugin_contracts` | 0 | pass: 125 passed |

Each command ran with `PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"` and `--manifest-path packages/bee-rs/Cargo.toml`.

## Finding: A4, Windows clippy is red

To tell Windows-only errors from lint debt both platforms share, I ran the same clippy on Linux: `cargo clippy --release --tests --keep-going --manifest-path packages/bee-rs/Cargo.toml -- -D warnings`. It exits 101 with 149 error lines across 18 targets. Most errors are lint debt in test code on both platforms, such as `assert_eq!` with a literal bool or a collapsible `if`. I compared the error locations (`--> file:line` plus the message) of the two runs. These errors happen only on Windows:

| Location | Error | Cause |
|---|---|---|
| `crates/bee/src/hooks/session_close/tests.rs:2872` | function `stdout_of` is never used | **vr-2**: removed `#[cfg(unix)]` from `stdout_of` |
| `crates/bee/src/hooks/session_close/tests.rs:2900` | function `run_stop_transcript` is never used | **vr-2**: its only callers are `#[cfg(unix)]` tests |
| `crates/bee/src/hooks/session_close/tests.rs:3003` | function `run_stop_transcript_as_role` is never used | **vr-2**: same as above |
| `crates/bee/src/doctor/tests.rs:670` | function `mock_herdr_env` is never used | not in vr-2's diff |
| `crates/bee/src/doctor/tests.rs:678` | function `mock_tmux_env` is never used | not in vr-2's diff |
| `crates/bee/src/hooks/write_guard/memory_note.rs:5` | unused import `Duration` | not in vr-2's diff |
| `crates/bee/src/session_identity.rs:34` | unused variable `prefix` | not in vr-2's diff |
| `crates/bee/src/verbs/drivers/prepare.rs:3728` | unused variable `pid` | not in vr-2's diff |

Mechanism for the three vr-2 rows: at baseline, the ungated helper `run_stop_transcript` called the `#[cfg(unix)]` helper `stdout_of`, which gave E0425 on Windows. vr-2 removed the gate from `stdout_of`. That fixed the compile, but now `stdout_of` and both `run_stop_transcript` helpers have no caller on Windows, because every test that calls them is `#[cfg(unix)]`. A fix that removes these three warnings would put `#[cfg(unix)]` on all three helpers. vr-2's `seed_session_at` change in `feature_group.rs` gives no Windows warning, because an ungated test calls it.

The 5 rows not in vr-2's diff are other places where Windows cfg leaves code unused. vr-2's action asked for them to be fixed ("fix what the Windows cfg exposes"), and they remain. Even with all 8 fixed, `-D warnings` on `--tests` stays red on both platforms because of the shared test-code lint debt.

## Verify and proof runs

1. Cell verify (A1): exit 0. The shared worktree held uncommitted edits from sibling cells (`verbs/verdict/`, `verbs/mod.rs`, `tests/verdict_protocol.rs`). They compiled for Windows with no error.
2. Brief proof, part 1: `cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` (Linux, not test targets): exit 0.
3. Brief proof, part 2: `cargo test --release --no-fail-fast --manifest-path packages/bee-rs/Cargo.toml`: exit 101. Across 59 suites: 7292 passed, 1 failed, 51 ignored. The failure is `hooks::cli_shape::documented_invocations::no_shipped_command_spelling_is_refused_by_the_widened_guard` (`cli_shape.rs:1455`). The shipped spelling `bee bench run --check-only` lacks the `--tasks`/`--setups` that the bench.run schema requires. The spelling comes from commit c8b19dd29 (bench and eval versioning), not from vr-2.

## Departures

- I added no tests. The cell says a red result is a finding: record it and stop. The acceptance cases are compile and lint properties of the Windows target, and `cargo test` on Linux cannot check them.
- I ran the checks in the shared worktree, not in a clean clone. The Windows check was green with the sibling edits present, so they did not hide a vr-2 error.
