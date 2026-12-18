# vr-24t — independent check of vr-24

Checked commit: cb946096e4cb86c5f584b3365deeb150647d49ab (`git log --grep 'cell: vr-24$'`), on a clean tree at that commit.

Result: **red**. One new Windows clippy error comes from vr-24 (finding F1). Every other check is green.

## Checks

| # | Check | Command | Exit | Result |
|---|---|---|---|---|
| 1 | No assertion weakened or removed | `git show cb946096e -- packages/` | 0 | Pass. The diff adds and removes no `assert`. The only test body change is in `no_waggledance_on_path_resolves_leader`: it now sets `fake.search` to an empty dir instead of setting the process PATH to that dir. It still asserts `(SessionRole::Leader, None)`. |
| 2 | No test changes the process PATH | `rg -n 'set_var\("PATH"' packages/bee-rs` | 1 | Pass. No matches. `FakeBoard` still reads PATH to build its own `search` value, but it never writes PATH. |
| 3 | The flake fix removes the cause, not only adds a timeout | `git show cb946096e` (diff read) | 0 | Pass. The diff adds no timeout or `Duration`. The cause was `set_var("PATH")` in the session role tests, and the diff removes it. The PATH lookup moved into `waggledance_binary_in` and `waggledance_binary_for_root_in`. The production wrappers pass `PATH` to them, and the fake board passes its own dirs. |
| 4 | Every new cfg gate matches a unix-only product path | diff read, then check 6 | — | **Fail, F1.** The only new gate is `#[cfg(test)]` on the `waggledance_binary_for_root_in` re-export (`write_guard/mod.rs:156-157`). Its only consumer is `FakeBoard::fetch`, which is `#[cfg(unix)]`. So on a Windows test build the import is unused. |
| 5 | Cell verify | `PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- hooks::` | 0 | Green. 1328 passed, 0 failed, 2 ignored. I ran it twice more: 1328 passed, 0 failed both times. |
| 6 | Windows clippy with tests | `cargo clippy --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` | 101 | **Red.** Cargo stopped early with 46 `error` lines. I ran it again with `--keep-going` (exit 101): 157 `error` lines, 20 targets fail, and the `bee` bin test target has 86 errors. vr-23t recorded 85 errors in that target. The extra error is F1. Every other error is in a file vr-24 did not change, and vr-20t through vr-23t already recorded them. |
| 7 | Proof, Linux clippy | `PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` | 0 | Green. |
| 8 | Proof, full suite | `PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo test --release --no-fail-fast --manifest-path packages/bee-rs/Cargo.toml` | 0 | Green. 7366 passed, 0 failed, across 63 test result lines. |

## Findings

- **F1 (caused by vr-24).** `error: unused import: self::cross_project::waggledance_binary_for_root_in` at `packages/bee-rs/crates/bee/src/hooks/write_guard/mod.rs:157`. This happens on `x86_64-pc-windows-gnu` with `--tests -D warnings`. The re-export is gated `#[cfg(test)]`, but the only code that uses it is `#[cfg(unix)]`. A gate that matches its consumer would be `#[cfg(all(test, unix))]`. vr-24's own proof used `cargo check` without `--tests`, so it did not see this. I did not change any product code.
- **F2 (not caused by vr-24, already recorded).** The other 85 Windows clippy errors in the `bee` bin test target, and the errors in the 19 other targets, are in files vr-24 did not touch.
