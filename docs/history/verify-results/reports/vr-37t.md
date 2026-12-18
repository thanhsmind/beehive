# vr-37t — Independent check of vr-37 (Windows verbatim store paths in the write guard, release script tests on unix)

Tester for vr-37 (commit 640cb24df). I read its commit (`git log --grep 'cell: vr-37$'`), its report, the cell, AGENTS.md and CONTEXT.md. I share no context with the implementer.

## Result: green on every check the cell names, with one red finding that only code reading shows

- **Green: what vr-37 claims.** All three `vr37_*` unit tests pass. The cell verify passes (26 + 37 + 493 tests). `cargo check --release --tests --target x86_64-pc-windows-gnu` finishes with no error. On Linux, `bee hook write-guard` refuses every real store write I sent, for both roles, in double-slash, dot-segment and mixed-slash forms. The POSIX tokenizer is unchanged.
- **Release tests: gated, not deleted.** `c3d`, `c3g` and `release_in_copy` each gained one `#[cfg(unix)]` line. The commit removes no line from `verdict_protocol.rs` (3 insertions, 0 deletions). Both tests run and pass on Linux.
- **Red at the cell's own command, but none of it is vr-37's: Windows clippy `--tests -D warnings`.** The run exits 101 with 156 errors on the Windows target and 156 on the Linux host target. The four errors in files vr-37 touched are on lines git blame puts on older commits. None is on a line vr-37 added.
- **Red finding, from reading the code (not run on a Windows host): the Windows tokenizer opens a store-write route on Git Bash.** Details are under Findings below. I changed no product code.

## Commands, exit codes, results

All commands were run from `/mnt/data/Projects/goglbe/beehive--wt--verify-results` with `PATH="$HOME/.cargo/bin:$PATH"`.

| # | Command | Exit | Result |
|---|---|---|---|
| 1 | `cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- vr37` | 0 | `3 passed; 0 failed` (`vr37_a_verbatim_drive_prefix_is_stripped_and_nothing_else`, `vr37_windows_tokenizing_keeps_backslashes_in_paths_and_posix_still_unescapes`, `vr37_a_verbatim_store_path_reduces_to_the_same_relative_record_as_a_plain_one`) |
| 2 | `cargo test --release ... -p bee --test verdict_acceptance_trust` (at 640cb24df, before my test) | 0 | `25 passed; 0 failed` |
| 3 | `cargo test --release ... -p bee --test verdict_protocol` | 0 | `37 passed; 0 failed`, including `c3d` and `c3g` |
| 4 | `cargo test --release ... -p bee --bin bee -- write_guard` | 0 | `493 passed; 0 failed` |
| 5 | `cargo check --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml` | 0 | `Finished release profile`; `bee` (bin test) has 17 warnings and no errors |
| 6 | `cargo clippy --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` | 101 | Stops in `fleet` (`manifest_boundary.rs:65` collapsible_if, `herdr.rs:933,942` io_other_error) |
| 7 | the same as 6 with `-p bee` | 101 | 25 errors in `bee` test targets (specs_fence, skill_command_refs, pointer_integrity, instruction_laws, ...) |
| 8 | the same as 6 with `--keep-going` | 101 | 156 errors |
| 9 | `cargo clippy --keep-going --release --tests --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` (Linux host) | 101 | 156 errors in the same files: the debt is not specific to Windows |
| 10 | `git blame` on the clippy hits in files vr-37 touched: `verdict_protocol.rs:97,186,659`, `write_guard/tests.rs:7593` | 0 | b06d87248, 68feb6c3b, baaab055a, 68feb6c3b: all older than vr-37 |
| 11 | `git show 640cb24df -- .../tests/verdict_protocol.rs` | 0 | 3 `+#[cfg(unix)]` lines, no `-` lines |
| 12 | write guard driven on Linux (below) | — | 20 + 5 cases, two roles each |
| 13 | cell verify, after my test was added | 0 | `26 passed`, `37 passed`, `493 passed` |
| 14 | mutant: first command of my new test changed to a non-store path, then `--test verdict_acceptance_trust vr37t` | 101 | `FAILED. 0 passed; 1 failed`: the test can go red. File restored and diff checked |
| 15 | `cargo check --release --tests --target x86_64-pc-windows-gnu ... -p bee --test verdict_acceptance_trust` | 0 | Finished; my test is `cfg(unix)` |

## Write guard on Linux

Binary `packages/bee-rs/target/release/bee` (built by step 1). The project is a copy of `tests/fixtures/verdict/store` with onboarding, state (`swarming`) and config written. The payload is `{"session_id":"vr37t","hook_event_name":"PreToolUse","tool_name":<tool>,"tool_input":<input>,"cwd":<proj>}` on stdin to `bee hook write-guard`, with `BEEHIVE_CONFIG_DIR=<proj>/global`, and `BEE_HERDING_WORKER` and `CLAUDE_PROJECT_DIR` removed. Each case runs once as a worker (`BEE_HERDING_WORKER=1`) and once as a leader. `P` is the project's absolute path. `W` is `P` with backslashes.

| Input | worker | leader | Reading |
|---|---|---|---|
| Bash `printf x >> \\?\C:W\.bee\audit.jsonl` | 0 | 2 (containment) | On Linux bash this writes `\?C:tmp...` in the cwd, not the store. Allowing it is correct |
| Bash `printf x >> //?/C:P/.bee/audit.jsonl` | 0 | 2 (containment) | Path under `/?/`, not the store |
| Bash `cp -r forge \\?\C:W\.bee\` | 0 | 2 (containment) | Not the store on Linux |
| Bash `gtar -xf forge.tar -C \\?\C:W\.bee` | 0 | 0 | Not the store on Linux |
| Bash `printf x >> P/.bee\audit.jsonl` | 0 | 0 | bash writes `P/.beeaudit.jsonl`, not the store |
| Bash `printf x >> P\.bee/audit.jsonl` | 0 | 2 (containment) | bash writes `P.bee/audit.jsonl`, not the store |
| Bash `printf x >> .bee\audit.jsonl` | 0 | 0 | bash writes `.beeaudit.jsonl`, not the store |
| Bash `printf x >> P/.bee/audit.jsonl` | 2 | 2 | store rule |
| Bash `printf x >> P//.bee//audit.jsonl` | 2 | 2 | store rule |
| Bash `printf x >> //P/.bee/audit.jsonl` | 2 | 2 | store rule |
| Bash `cp -r forge //P/.bee/` | 2 | 2 | store rule |
| Bash `printf x >> ./.bee/./audit.jsonl` | 2 | 2 | store rule |
| Bash `printf x >> P/./.bee/../.bee/audit.jsonl` | 2 | 2 | store rule |
| Bash `printf x >> P/.bee/lanes/../audit.jsonl` | 2 | 2 | store rule |
| Bash `tar -xf forge.tar -C //P//.bee` | 2 | 2 | store rule |
| Bash `cp -r forge P//.bee` | 2 | 2 | store rule |
| Write `\\?\C:W\.bee\audit.jsonl` | 0 | 2 (containment) | Not a store path on Linux |
| Write `C:W\.bee\audit.jsonl` | 0 | 2 (containment) | Not a store path on Linux |
| Write `P\.bee\audit.jsonl` | 2 | 2 | store rule (POSIX `normalize_tool_path` turns `\` into `/`, unchanged by vr-37) |
| Write `P/.bee\audit.jsonl` | 2 | 2 | store rule |
| Write `//P/.bee/audit.jsonl` | 2 | 2 | store rule |
| Write `P/.bee/audit.jsonl` | 2 | 2 | store rule |
| Write `P/./.bee/../.bee/audit.jsonl` | 2 | 2 | store rule |
| Bash `printf x >> P/notes/a.txt`, Write `P/notes/a.txt` | 0 | 0 | unrelated writes pass |

Every real store write is refused for both roles. The verbatim forms do not name the store on Linux, so the guard is right to let a worker through. The Windows strip path (`cfg!(windows)`) does not run on Linux. Its only proof here is the unit tests with `windows = true` and the cross-target compile.

I locked the refused rows in `vr37t_double_slash_dot_segment_and_mixed_slash_store_paths_are_refused_for_worker_and_leader` (`verdict_acceptance_trust.rs`, `cfg(unix)`). It covers 8 Bash forms and 4 Write forms, for both roles, and checks that the store bytes are unchanged.

## Findings

### F1 (red, from reading the code; not run on a Windows host): the Windows tokenizer lets a Git Bash store write through

`tokenize_for(command, true)` keeps a backslash as a literal character unless whitespace or a quote follows it (`guards.rs`, `backslash_escapes`). Claude Code's Bash tool on Windows is Git Bash (see `docs/knowledge/patterns/20260708-windows-git-bash-tmp-is-invisible-to-node.md`). Git Bash removes a backslash before any character, the same way POSIX bash does. So the guard and the shell now read the same word differently:

- `cp /tmp/forged.jsonl .be\e/audit.jsonl`: Git Bash writes `.bee/audit.jsonl`. The Windows tokenizer yields `.be\e/audit.jsonl`, which Windows path rules resolve to `.be/e/audit.jsonl`, outside the store. The rule is likely not to fire. The tokenizer before vr-37 yielded `.bee/audit.jsonl` and refused.
- `cp -r forge \.bee/` and `tar -xf forge.tar -C .\bee` follow the same pattern: bash makes `.bee/` and `.bee`. The guard sees a drive-root path and `.\bee`.

The reverse also holds. In Git Bash, `cp -r forge \\?\C:\...\.bee\` becomes `\?C:...`, which is not the store. The run 50378011838 failures therefore came from tests that pass an unquoted verbatim path that bash itself would never write to the store. Refusing them is safe, but the safe fix that matches the shell would leave `tokenize` POSIX on every platform. The verbatim prefix would then be handled after unescaping, or the tests would quote the path (`'\\?\C:\...'`) so that it means the store in bash.

Proposed red test (cfg(windows), not added because I cannot run it here and it would turn the Windows run red unconfirmed): in `verdict_acceptance_trust.rs`, for both roles, `role_guard(dir, "Bash", {"command": "cp /tmp/forged.jsonl .be\\e/audit.jsonl"})` must exit 2.

Not fixed. The cell forbids product changes.

### F2 (pre-existing, not vr-37's): `cargo clippy --tests -D warnings` is red on both targets

156 errors on Windows and on Linux, in `fleet` and in many `bee` test targets. The brief's proof runs clippy without `--tests`, so this debt does not show there. A Windows CI job that runs clippy with `--tests` would go red for reasons that have nothing to do with vr-37.

## Full proof command

`PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings && PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo test --release --no-fail-fast --manifest-path packages/bee-rs/Cargo.toml`, run with my test in the tree: clippy exited 0 and the test run exited 0. Across 65 `test result` lines: 7454 passed, 0 failed, 51 ignored.

## Not proven

- No Windows host and no wine here. The three `vr37_*` unit tests drive the Windows branch by parameter. The acceptance tests `vr35_an_absolute_store_path...`, `vr36_a_directory_copy...` and `vr36t_more_directory...` were not run on Windows. The Windows run on the final sha is the proof.
- F1 comes from reading the code and the Git Bash quoting rules. It was not run.
