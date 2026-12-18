# vr-23t — independent check of vr-23

Commit checked: 2d4a7e70d (`git log --grep 'cell: vr-23$'`). It changes `packages/bee-rs/crates/bee/src/hooks/write_guard/memory_note.rs` and adds the vr-23 report.

## Result: green on Linux; the Windows clippy red is older than vr-23

vr-23 fixes the Linux clippy red that vr-22 caused. Linux clippy `-D warnings` exits 0, and the full release test suite passes. Windows-target clippy `-D warnings` is still red, but vr-23 did not cause it. The only error in vr-23's file is the unused `Duration` import at line 5, and that line dates from a54863d79, before vr-22 and vr-23. No product code was changed by this check.

## Checks

| Check | Command | Result |
|---|---|---|
| No assertion weakened or removed | `git show 2d4a7e70d --stat`, then read the diff | Pass. No test file is in the commit. The diff moves the two `note_stamp` branches into two functions, and each body is unchanged token for token. |
| Every new cfg gate matches a unix-only product path | read the diff | Pass. vr-23 adds `#[cfg(unix)]` on the `note_stamp` that uses `std::os::unix::fs::MetadataExt` (dev, ino, mtime_nsec, ctime). That API exists only on unix. `#[cfg(not(unix))]` covers every other target, so neither platform loses a function. No test is gated. There is no `allow` attribute. |
| Each hang fix removes the cause | read the diff | Not applicable. The commit has no hang fix and adds no timeout. |
| Cell verify / Linux clippy (proof part 1) | `PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` | Exit 0, with no error or warning. |
| Linux tests (proof part 2) | `PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo test --release --no-fail-fast --manifest-path packages/bee-rs/Cargo.toml` | Exit 0. 63 test results: 7366 passed, 0 failed, 51 ignored. The `bee` bin target alone has 6638 passed and 31 ignored. |
| Windows clippy with tests | `cargo clippy --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` | Exit 101. There are 145 `error` lines, and 16 targets fail to compile (85 errors in the `bee` bin test target). vr-22t saw the same 16 failing targets and the same 85 errors in the bin test target. The only memory_note.rs error is the unused `Duration` import at line 5, which vr-23 did not touch. Every other error is in a file vr-23 did not change. |
| Windows clippy without tests | `cargo clippy --release --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` | Exit 101. Three errors in the `bee` bin: unused import `Duration` (`memory_note.rs:5`), unused variable `pid` (`verbs/drivers/prepare.rs:3728`), and `runner_args` is never used (`herding/run.rs:6057`). vr-23 did not cause any of them. |

## Review of the fix itself

vr-23 fixes the cause, which was a parameter that only one platform read. It does not silence the lint. On unix the parameter is `_path`, on other targets it is `path`, and the call sites are the same. The stamp formats are unchanged, so the snapshot and scan comparisons behave as they did before.

## Finding for the leader

The product build for Windows fails `clippy -D warnings` with 3 errors, even without `--tests`. One of them has the same kind of cause as the one vr-23 fixed: `Duration` in `memory_note.rs:5` is used only inside the `#[cfg(unix)]` block of `status_change_time`. If Windows clippy is meant to be a gate, the fix belongs to a product cell, not to this test cell. The `--tests` run adds about 140 lint errors that do not depend on the platform (very complex type, redundant closure, digit grouping). That is a separate and much larger cleanup.
