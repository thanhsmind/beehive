# vr-22t — independent check of vr-22

Commit checked: 6480b8f8b (`git log --grep 'cell: vr-22$'`). It changes `packages/bee-rs/crates/bee/src/hooks/write_guard/memory_note.rs` and adds the vr-22 report.

## Result: red

vr-22 breaks Linux clippy. `note_stamp` now takes `path: &Path`, but only the `#[cfg(not(unix))]` branch reads it. On unix the parameter is unused, and `-D warnings` makes that an error at `memory_note.rs:96:15`. It is the only Linux clippy error, and the parameter did not exist before vr-22. No product code was changed by this check.

## Checks

| Check | Command | Result |
|---|---|---|
| No assertion weakened or removed | `git show 6480b8f8b --stat`, then read the diff | Pass. No test file is in the commit. The two target tests at `activity.rs:3677` and `:3692` still assert length 24, the old mtime and that the note is named. |
| Every new cfg gate matches a unix-only product path | read the diff | Pass. No cfg gate was added. The change is inside the existing `#[cfg(not(unix))]` branch of `note_stamp`. |
| Each hang fix removes the cause | read the diff | Not applicable. The commit has no hang fix and adds no timeout. |
| Cell verify | `PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo check --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml` | Exit 0. There are 17 warnings in the `bee` bin test target. The check does not deny warnings. |
| Windows clippy | `cargo clippy --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` | Exit 101. There are 129 `error` lines, and 16 targets fail to compile (85 errors in the `bee` bin test target). None of the errors points at a line vr-22 changed. The only memory_note.rs error is the unused `Duration` import at line 5, and parent commit 6480b8f8b^ has the same import. The other errors are spread across about 40 files. Many of them do not depend on the platform (very complex type, redundant closure, digit grouping). This red was there before vr-22 and is a separate finding. |
| Linux clippy (proof part 1) | `PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` | Exit 101. One error: `unused variable: path` at `memory_note.rs:96:15`. vr-22 introduced it. |
| Linux tests (proof part 2) | `cargo test --release --no-fail-fast --manifest-path packages/bee-rs/Cargo.toml` | Not run. The proof chains it with `&&` after clippy, which failed. |
| Linux memory note tests | `cargo test --release -p bee --bin bee --manifest-path packages/bee-rs/Cargo.toml -- memory_note` | Exit 0. 107 passed, 0 failed. |

## Review of the fix itself

The cause in the vr-22 report holds. On Windows the stamp held only the length and the mtime, and both tests rewrite the note to the same length and put the old mtime back. Adding an FNV-1a digest of the note's bytes makes both rewrites change the stamp. A read failure gives digest 0 in both the snapshot and the scan, so it does not produce a false name. Within this feature, no test or reader parses the stamp format. The two Windows tests have not run on a Windows host since the fix.

## Finding for the leader

Linux clippy `-D warnings` is red because of vr-22. To fix it, use `path` on unix too, or give the parameter an underscore name or a cfg that matches the branch. The fix belongs to a product cell, not to this test cell.
