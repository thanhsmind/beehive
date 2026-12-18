# vr-21t — independent check of vr-21 (68feb6c3b)

Verdict: **vr-21's diff passes the three review checks, and the cell verify is green.** Two commands are red. Windows clippy fails, and 2 of its errors are on lines that vr-21 added. The full Linux test run had 1 flaky failure in a test that vr-21 did not change. Each one is recorded below as a finding. This cell changed no product code.

The tester shares no context with the implementer. The commit was found with `git log --grep 'cell: vr-21$'`, and it is the only match: `68feb6c3b4ffc6f3c3ff83ba3c4fc0c5e32ac049`.

## Review checks

| # | Check | Command | Result |
| --- | --- | --- | --- |
| R1 | No assertion was weakened or removed | `git show 68feb6c3b -- packages/` and a grep of the diff for `assert`, `cfg`, `timeout`, `Duration` and `#[ignore]` | **Pass.** No `assert` line was removed and no `#[ignore]` was added. Two assertions changed, and both are equivalent on unix: `"/rule"` became `{MAIN_SEPARATOR}rule` (`activity.rs:3342`), and `"/memory/"` became `{sep}memory{sep}` (`session_init.rs:1353`). `json_paths_raw` undoes the JSON `\\` doubling on Windows only. It makes the negative `!out.contains(path)` checks real on Windows, where before they passed trivially, so this is stronger, not weaker. Every other change is to a test input or a helper. |
| R2 | Every new cfg gate matches a product path that is itself unix-only | the same diff grep | **Pass, nothing to check.** vr-21 adds no `#[cfg(...)]` attribute. It adds two runtime `cfg!(windows)` branches, in the test helpers `json_paths_raw` (`activity.rs`) and `cp_outside_base` (`write_guard/tests.rs`), and one in `bash_program` (`nightly_drive.rs`). Each branch returns the old value on unix, so no test is gated out on any platform. |
| R3 | Each hang fix removes the cause, not just adds a timeout | the same diff grep | **Pass, nothing to check.** vr-21 fixes no hangs; those were vr-20. The diff adds no timeout, `Duration` or retry. |
| R4 | No product code changed | `git show --stat 68feb6c3b`, plus the `mod tests` line numbers in `activity.rs` (1304) and `session_init.rs` (718) | **Pass.** Every hunk in `activity.rs` (2642 and later) and `session_init.rs` (1350) is inside `mod tests`. `write_guard/tests.rs` and `crates/bee/tests/*.rs` are test files. |

Note on R1, which is not a failure: two Windows fixes change a test **input** and keep the assertion. `memory_note_guard_judges_the_note_and_holds_no_shell_parser` (`write_guard/tests.rs:8837`) and the Bash half of `cross_project_a_parent_segment_escape_from_a_temp_clone_is_refused` now send forward-slash paths to the shell reader. On unix the input is the same bytes as before. On Windows, a Bash command that holds a native backslash path is no longer exercised. vr-21 marks that cause as (inferred). See finding F3.

## Commands

| # | Command | Exit | Result |
| --- | --- | --- | --- |
| 1 | Cell verify: `PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo check --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml` | 0 | **Green.** `Finished release profile`. 17 warnings in the bee bin test, none in a file vr-21 touched. |
| 2 | `cargo clippy --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` | 101 | **Red.** Without `--keep-going`, cargo stopped after 7 failing targets. The run was repeated with `--keep-going` (exit 101) to see every target: 136 `error:` lines, 20 targets fail to compile, and the bee bin test has 85 errors. See findings F1 and F2. |
| 3 | `cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` (Linux, the round's proof) | 0 | **Green.** |
| 4 | `cargo test --release --no-fail-fast --manifest-path packages/bee-rs/Cargo.toml` (Linux) | 101 | **Red, one flake.** 7365 passed, 1 failed, 51 ignored across all targets. The failure is `hooks::write_guard::tests::git_merge_allows_a_leader_plus_a_supervisor_session`. See finding F4. |
| 5 | `cargo test --release -p bee --bin bee git_merge_allows_a_leader_plus_a_supervisor_session`, three times | 0, 0, 0 | 1 passed each time. |

## Findings

- **F1 (consider): two new Windows clippy errors are on lines vr-21 added.**
  - `write_guard/tests.rs:7487`: `collapsible_if` in `cp_outside_base`. The nested `if drive(..) != drive(..) { if let Some(profile) = .. }` should collapse into a let-chain.
  - `tests/verdict_protocol.rs:186`: `needless_borrow` on `&serde_json::to_string(..).unwrap().trim_matches('"')`.

  Linux clippy cannot see either one. The first is inside `if cfg!(windows)`. The second is in an integration test, and the Linux proof runs clippy without `--tests`. vr-21's report said Windows clippy was out of scope, so it was never run on these lines.
- **F2 (consider): Windows clippy `-D warnings` is still red on code from before vr-21.** Other than F1, every error is on code that predates vr-21. Four of them are on lines vr-21 edited, but the offending call was already there: `disallowed_methods` on `Path::strip_prefix` in `skill_command_refs.rs:212`, `specs_fence.rs:156` and `critical_regressions_2.rs:56`, where vr-21 only changed what comes after `strip_prefix`. The others are elsewhere in those files, such as `collapsible_if` in `verdict_protocol.rs:97` and `skill_command_refs.rs:143`, and `activity.rs:866`, which is outside `mod tests`. vr-20t counted 106 errors without `--keep-going`. Its count and this run's 136 are not comparable: `--keep-going` compiles targets that the earlier run never reached, such as `gate_preview` with 18 errors. The bee bin test went from 84 to 85, and that one extra is F1's `write_guard/tests.rs:7487`. The Windows workflow does not run clippy, so this blocks nothing today.
- **F3 (consider): a narrower Windows input in two shell-reader tests.** See the note under R1. The assertions are the same, but on Windows the product's handling of a backslash path in a Bash command is no longer covered by these tests. It may delegate rather than judge natively; that is a guess from vr-21's inferred cause. If that delegation is a real Windows gap in the memory-note guard, these tests now hide it instead of showing it.
- **F4 (consider): the flaky Linux test from vr-20t F2 recurs.** The panic is at `write_guard/tests.rs:3114`: `run_git` → `NotFound` when spawning `git` during the parallel run. Run alone, the test passes 3 of 3 times. vr-21 did not touch it. This is the same signature as vr-20t F2, whose guessed cause is a test that replaces PATH for the whole process.

## Scope

No product code changed. The only file written is this report. No bee state was edited.
