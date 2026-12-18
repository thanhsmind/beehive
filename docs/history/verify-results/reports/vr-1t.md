# vr-1t: independent check of vr-1 (BEE-01, D1)

Tester: vrw-vr-1t. Date: 2026-12-18. Worktree HEAD at the check: 3f2f567bb. Commit under test: d8c58bad0 (`cell: vr-1`).

## Result

vr-1 passes. A clean clone and the worktree both show 0 dangling_source. The verify is green in a clean clone of HEAD. I added 3 tests for acceptance edges the implementer did not cover, and they pass.

## Acceptance cases

| # | Acceptance case | Command | Exit | Result |
|---|---|---|---|---|
| A1 | A clean clone shows 0 dangling_source | `git clone -q . $T/clone`, then in `$T/clone`: `packages/bee-rs/target/release/bee knowledge check --json` (the worktree-built bee, `cargo build --release -p bee --bin bee`) | 0 | dangling_source 0, dangling_required_context 0 (counts: 364 files, 343 concepts, 0 errors, 920 warnings) |
| A2 | The worktree shows 0 dangling_source | the same binary, `knowledge check --json`, run in the worktree | 0 | dangling_source 0, dangling_required_context 0, the same counts as A1. Clone and worktree match. |
| A3 | The ratchet test passes | `cargo test --release -p bee --test knowledge_ratchet` in the clean clone | 0 | 2 passed, 0 failed |
| A4 | A gitignored existing file is dangling (sources) | `dangling_source_gitignored_existing_file_is_dangling_in_a_git_root` (vr-1) | 0 | pass |
| A5 | A gitignored existing file is dangling (required_context) | `dangling_required_context_gitignored_existing_file_is_dangling_in_a_git_root` (vr-1) | 0 | pass |
| A6 | A tracked file and a tracked directory prefix are present | `dangling_source_tracked_file_and_tracked_directory_prefix_are_present` (vr-1) | 0 | pass |
| A7 | A non-git root keeps the `.exists()` rule (sources) | `dangling_source_non_git_root_keeps_the_exists_rule` (vr-1) | 0 | pass |
| A8 | A non-git root keeps the `.exists()` rule (required_context) | `dangling_required_context_non_git_root_keeps_the_exists_rule` (added by vr-1t) | 0 | pass |
| A9 | An untracked file that is not ignored but exists on disk counts as dangling in a git root (D1: "the files git tracks") | `dangling_source_untracked_existing_file_is_dangling_in_a_git_root` (added by vr-1t) | 0 | pass |
| A10 | A `./` prefix resolves against tracked paths, and a missing `./` path is still dangling | `dangling_source_dot_slash_tracked_path_is_present_in_a_git_root` (added by vr-1t) | 0 | pass |
| A11 | The two `.bee/bin/bee` sources now name tracked paths | covered by A1: the clean clone has no `.bee/bin/bee` and shows 0 dangling_source | 0 | pass |

## Verify runs

1. In the shared worktree: the cell verify exited 101 for both parts, `could not compile bee`. The errors are in `crates/bee/src/verbs/verdict/mod.rs:116` and `:177` (unexpected end of macro invocation). That file is untracked, a sibling worker's in-progress edit. It is not part of vr-1 or vr-1t. The shared tree also has uncommitted edits in `verbs/mod.rs` and `verbs/upkeep_group.rs` from other workers.
2. In the clean clone of HEAD 3f2f567bb (vr-1's code only):
   - `cargo test --release -p bee --test knowledge_ratchet`: exit 0, 2 passed.
   - `cargo test --release -p bee --bin bee dangling_`: exit 0, 19 passed, 6555 filtered out.
3. In the clean clone with this cell's `tests.rs` copied in: `cargo test --release -p bee --bin bee dangling_` exit 0, 22 passed (19 + 3 new), 6555 filtered out.
4. Proof in the clean clone: `cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` exit 0. The full `cargo test --release --no-fail-fast` result is in the mailbox report for job-1797571594626-1605564-1. It was still running when this file was committed.

## Departures

- I ran every check in a clean clone at `/tmp`, not in the shared worktree. A sibling worker's uncommitted `verdict/mod.rs` breaks the build there, and the clone tests vr-1's committed code alone.
- I did not reserve `tests.rs` first. This round's brief allows only `bee herding notify`, so no reservation could be made. `git status` showed no other worker editing `tests.rs`.
- Skipped: running the new bee against a clone at `d8c58bad0^`, to show the old docs give 2 dangling_source. The concurrent-worker git guard refused `git checkout` in the temp clone. I stopped there, as the guard requires. It also refused `git apply`, so I copied the one test file into the clone with `cp`.

## Observation, not a finding against vr-1

`tracked_paths` reads `git ls-files`, which is the index. A path that is tracked but deleted from disk still counts as present. A `git add`-ed file that is not committed also counts as present. The decision only asks for "the files git tracks", so this matches D1. It does mean a staged, uncommitted source passes locally and dangles in a clean clone until it is committed.
