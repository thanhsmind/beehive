# path-race-onboard-test — CONTEXT

Class: bugfix. Lane: small. Source: owner request 2026-12-13 ("tiếp tục làm với write guard"), after error-ledger-coverage.

## Problem

The full suite goes red at random on one `hooks::write_guard` test that spawns `git` (`run_git` in `hooks/write_guard/tests.rs`). The panic is `NotFound` at the `git` spawn. Two `bee test` runs on 2026-12-13 failed on two different tests (`git_add_pathspec_exemption`, then `herded_worker_guard_allows_readonly_and_path_scoped_commits`); each passes alone.

## Root cause

`onboard::tests::an_absent_skillstation_cli_is_a_loud_skip_and_the_onboard_still_applies` sets the process-wide `PATH` to an empty directory while the onboard runs. Any test in the same binary that spawns a program by name in that window gets `NotFound`. The pattern concept `docs/knowledge/patterns/20261114-a-fake-cli-test-that-resolves-anything-through-path-races-the-test-that-empties-path.md` records the same race; that fix moved one victim test off `PATH` and left the global mutation in place. This is the second victim, so the fix goes to the mutation itself.

## Read set

| Concept | Why |
|---|---|
| `docs/knowledge/patterns/20261114-a-fake-cli-test-that-resolves-anything-through-path-races-the-test-that-empties-path.md` | the earlier occurrence and the fix chosen then |

## Decisions

- D1: `run_skillstation` in `onboard/apply.rs` resolves the program it spawns through a test-only, thread-local override (compiled only under `cfg(test)`); production still spawns `skillstation` by name. The onboard test sets the override to a program path that does not exist, so the spawn fails with `NotFound` and the reason stays "skillstation is not on PATH". The test no longer touches `PATH`.
- D2: the pattern concept is updated: the global `PATH` mutation is gone, and the rule is that no test replaces the process-wide `PATH` with one that drops the system directories (the `session_role` test prepends a directory and keeps the old `PATH`, so it stays).

## Out of scope

- Other process-wide env mutations in tests (`BEE_HERDING_WORKER`, `BEE_STAGING_MACHINERY`).
- The opencode contract test red.

## Proof

- The onboard test still passes and still asserts the loud skip with a reason that names PATH.
- `rg 'set_var\("PATH"' packages/bee-rs/crates/bee/src/onboard` finds nothing.
- `cargo test --release --bin bee` passes 3 runs in a row.
