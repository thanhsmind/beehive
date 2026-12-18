# vr-3t — independent check of vr-3 (bee ci check, release and merge gate)

Cell under test: vr-3, commit 399c74202 (`git log --grep 'cell: vr-3'`). PRD BEE-01, decisions D3 and D4.
Tester: vrw-vr-3t, no shared context with the implementer. Date 2026-12-18.

## Result

Green. Every acceptance case of vr-3 holds against the real v2.135.0 CI runs and against fixtures built from them. No product code was changed. No test was added: every acceptance case already has a unit test (table below), and the extra cases this check found are covered by the binary runs recorded here.

## Release sha

The brief names `0af4ed9fe335f...`. That prefix does not resolve in this repo (`git rev-parse 0af4ed9fe335f` → `fatal: ambiguous argument`). The v2.135.0 tag resolves to `0af4ed9fe6af41b361b4846b1146b7ad718e6894` (`git rev-parse v2.135.0^{commit}`), and the CONTEXT.md runs 50205047267 and 50146800571 are on that sha. Every command below uses it.

## Real run list (read-only)

```
gh run list --commit 0af4ed9fe6af41b361b4846b1146b7ad718e6894 --json name,headSha,status,conclusion,databaseId,event > runs-0af4ed9fe.json   # exit 0
```

```json
[{"conclusion":"failure","databaseId":50205047267,"event":"schedule","headSha":"0af4ed9fe6af41b361b4846b1146b7ad718e6894","name":"CI","status":"completed"},
 {"conclusion":"failure","databaseId":50146800571,"event":"schedule","headSha":"0af4ed9fe6af41b361b4846b1146b7ad718e6894","name":"Windows","status":"completed"},
 {"conclusion":"success","databaseId":50067911843,"event":"push","headSha":"0af4ed9fe6af41b361b4846b1146b7ad718e6894","name":"Release binaries","status":"completed"},
 {"conclusion":"failure","databaseId":50067912038,"event":"push","headSha":"0af4ed9fe6af41b361b4846b1146b7ad718e6894","name":"Windows","status":"completed"},
 {"conclusion":"failure","databaseId":50067911745,"event":"push","headSha":"0af4ed9fe6af41b361b4846b1146b7ad718e6894","name":"CI","status":"completed"},
 {"conclusion":"failure","databaseId":50067910521,"event":"push","headSha":"0af4ed9fe6af41b361b4846b1146b7ad718e6894","name":"CI","status":"completed"},
 {"conclusion":"failure","databaseId":50067910641,"event":"push","headSha":"0af4ed9fe6af41b361b4846b1146b7ad718e6894","name":"Windows","status":"completed"}]
```

## Fixtures built from the real list

Each fixture is `runs-0af4ed9fe.json` passed through one `jq` filter:

| Fixture | jq filter |
|---|---|
| all-green | `[.[] \| if (.name=="CI" or .name=="Windows") then .conclusion="success" else . end]` |
| ci-red | `[.[] \| if .name=="Windows" then .conclusion="success" else . end]` |
| ci-cancelled | `[.[] \| if .name=="Windows" then .conclusion="success" elif .databaseId==50205047267 then .conclusion="cancelled" else . end]` |
| windows-missing | `[.[] \| select(.name!="Windows") \| if .name=="CI" then .conclusion="success" else . end]` |
| wrong-sha | `[.[] \| if (.name=="CI" or .name=="Windows") then .conclusion="success" \| .headSha="973ac3eff0000000000000000000000000000000" else . end]` |
| windows-pending | `[.[] \| if .name=="CI" then .conclusion="success" elif .databaseId==50146800571 then .status="in_progress" \| .conclusion="" else . end]` |
| newest-green-older-red | `[.[] \| if .databaseId==50205047267 then .conclusion="success" elif .name=="Windows" then .conclusion="success" else . end]` |

## Built binary on the fixtures

Build: `cargo build --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee`, exit 0. Every run below is `packages/bee-rs/target/release/bee ci check --sha 0af4ed9fe6af41b361b4846b1146b7ad718e6894 ...`. It runs from a directory outside any git checkout, so no bee store is resolved and no timing row is written.

| Case | Flags | Output | Exit |
|---|---|---|---|
| real v2.135.0 runs | `--runs-file runs-0af4ed9fe.json` | fail: CI red run 50205047267, Windows red run 50146800571 | 1 |
| real, JSON | `--runs-file runs-0af4ed9fe.json --json` | `bee-ci-check/1`, both rows `"verdict": "red"`, `"verdict": "fail"` | 1 |
| real, env seam | `BEE_CI_RUNS_FILE=runs-0af4ed9fe.json`, no flag | fail, CI red, Windows red | 1 |
| green | `--runs-file all-green.json` | pass, both green | 0 |
| red | `--runs-file ci-red.json` | fail, CI red, Windows green | 1 |
| cancelled | `--runs-file ci-cancelled.json` | fail, CI cancelled | 1 |
| missing | `--runs-file windows-missing.json` | fail, Windows missing | 1 |
| wrong sha | `--runs-file wrong-sha.json` | fail, both wrong_sha | 1 |
| pending | `--runs-file windows-pending.json` | pending, Windows pending | 3 |
| duplicates, newest wins | `--runs-file newest-green-older-red.json` | pass; the newest run ids 50205047267 and 50146800571 win over the older red push runs | 0 |
| required override | `--required "Release binaries" --runs-file runs-0af4ed9fe.json` | pass, one row: Release binaries green run 50067911843 | 0 |
| empty override | `--required " , "` | `--required needs at least one workflow name` | 2 |
| no sha | `--runs-file runs-0af4ed9fe.json --json` | `{"schema":"bee-ci-check/1","error":"--sha <commit sha> is required"}` | 2 |

## release.sh: no tag before a pass

Read of `scripts/release.sh` at 399c74202:

- `set -euo pipefail` (line 44). `fail()` exits 1 (line 56).
- Step 4 (lines 331-358): `git push origin main`, then a `while :` loop. The loop has one `break`, and it runs only when `bee ci check --sha "$HEAD_SHA" --json` exits 0. Exit 1 with a `red|cancelled|wrong_sha` row calls `fail`. At the deadline (`BEE_RELEASE_CI_WAIT_SECS`, default 2700 s) it calls `fail`. Any other result sleeps and polls again.
- Step 5 (`git tag`, `git push origin "$TAG"`) comes after the loop. The resume path (version already committed at HEAD, lines 133-137) also passes through step 4, so a re-run never skips the wait.

Dynamic check: the step-4 and step-5 block was cut out with `sed -n '/^CI_WAIT_SECS=/,/^log "push     \$TAG"/p' scripts/release.sh` and sourced into a harness. In the harness, `git` is a stub that only logs, `BEE_BIN` is the built binary with a fixed `--runs-file`, and the variables are `BEE_RELEASE_CI_WAIT_SECS=2 BEE_RELEASE_CI_POLL_SECS=1`.

| BEE_BIN reads | release.sh outcome | git tag called | Exit |
|---|---|---|---|
| real v2.135.0 runs | FAIL "required CI is not green ... nothing tagged" | no | 1 |
| ci-red | same immediate FAIL | no | 1 |
| ci-cancelled | same immediate FAIL | no | 1 |
| wrong-sha | same immediate FAIL | no | 1 |
| windows-missing | waits, then FAIL "did not go green ... within 2s" | no | 1 |
| windows-pending | waits (check exit 3), then FAIL at the deadline | no | 1 |
| installed `.bee/bin/bee` 2.134.0 (no `ci check` verb) | waits (check exit 1, `unknown_command`), then FAIL at the deadline | no | 1 |
| all-green | "required workflows are green", then `git tag v2.135.0 0af4ed9f...`, `git push origin v2.135.0` | yes | 0 |

Only a pass reaches `git tag`.

## Acceptance cases and their unit tests

Verify: `PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee ci_check`. Exit 0: `test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 6557 filtered out`.

| Acceptance case (vr-3) | Unit test | Binary or harness evidence above |
|---|---|---|
| green on exact sha → exit 0 | `ci_check_green_when_every_required_workflow_succeeded_on_the_sha` | green, 0 |
| red (failure, timed_out, action_required, startup_failure) refuses | `ci_check_red_refuses_for_every_failing_conclusion` | real runs, 1 |
| cancelled refuses | `ci_check_cancelled_refuses` | cancelled, 1 |
| missing refuses | `ci_check_missing_workflow_refuses`, `ci_check_no_runs_at_all_is_a_fail_never_a_pass` | missing, 1 |
| wrong sha refuses | `ci_check_wrong_sha_refuses_even_when_that_run_is_green`, `ci_check_an_older_green_on_another_sha_never_rescues_the_newest_run_on_this_sha` | wrong sha, 1 |
| pending is not a pass | `ci_check_pending_is_not_a_pass_and_exits_apart_from_fail`, `ci_check_a_failure_outranks_a_pending_sibling` | pending, 3 |
| duplicate runs: newest per workflow wins | `ci_check_duplicate_runs_the_newest_per_workflow_wins` | newest-green-older-red, 0 |
| required override | `ci_check_required_override_replaces_the_default_list`, `ci_check_config_defaults_and_overrides`, `ci_check_an_empty_required_list_never_passes` | override, 0; empty override, 2 |
| `bee-ci-check/1` JSON shape | `ci_check_json_carries_the_schema_and_the_row_fields`, `ci_check_parses_the_gh_run_list_shape` | real JSON, 1 |
| `--runs-file` replaces the gh read | `ci_check_runs_file_replaces_the_gh_read` | every fixture row |
| release.sh tags only after ci check pass | `ci_check_release_sh_checks_ci_before_it_tags_and_pushes_the_tag`, `ci_check_release_sh_refuses_to_tag_on_a_red_or_unfinished_wait` | harness table |
| merge observe never refuses | `ci_check_merge_observe_records_and_never_refuses` | not run end to end (see Skipped) |
| merge enforce refuses anything but pass, names FIX | `ci_check_merge_enforce_passes_only_on_pass`, `ci_check_merge_enforce_refuses_when_the_verdict_cannot_be_read` | not run end to end |
| merge off by default | `ci_check_merge_off_never_looks_and_never_refuses`, `ci_check_merge_door_off_by_default_without_config` | not run end to end |

No acceptance case lacks a unit test, so this cell adds none.

## Findings (none red; product code untouched)

<!-- bee:not-a-deferral: a tester finding that describes current behavior, not a promise to act -->
1. Observe mode refuses when the audit write fails. In `verbs/worktree/ci_door.rs` `check()`, `Decision::Record` maps an `audit::append` error to `Err`, and `run_merge_with_caller` turns that `Err` into a failed merge. "Merge observe mode never refuses" holds for the verdict, but not when the audit write fails. Severity: low.
2. Enforce mode lets the merge through when the head cannot be read. `check()` returns `Ok(())` when the worktree path does not resolve or `git rev-parse HEAD` fails, even in `enforce`. The merge probably fails later for the same cause, but the CI door itself does not refuse. Severity: low.
3. release.sh fails slowly on a missing workflow and on an old bee. A `missing` row is not in the fail-fast pattern `red|cancelled|wrong_sha`, so the release waits the full 45 minutes before it fails. The same happens when `.bee/bin/bee` predates the verb: the installed 2.134.0 exits 1 with `unknown_command`. Both still end with nothing tagged. Waiting on `missing` may be intended, since a workflow can start late.
4. The brief's sha prefix `0af4ed9fe335f` is wrong. The release sha is `0af4ed9fe6af41b...` (see Release sha).
<!-- /bee:not-a-deferral -->

## Skipped

- A live `bee ci check` without `--runs-file`. From inside the worktree it resolves the bee store and writes a timing row, which this cell may not do. From outside a git checkout, `gh` cannot find the repo (exit 2, `failed to determine base repo`). The same `gh run list` command was run directly instead; its output is the real list above.
- An end-to-end `bee worktree merge` with `ci.merge_mode` set to observe or enforce. That needs a config edit and a real merge, which are bee state changes. The unit tests of `decide()` and the code read of `check()` stand in for it.
- Added test functions. The brief asks for a reservation before editing the implementer's test files, but this round may run no bee command except `bee herding notify`. No acceptance case was uncovered, so no edit was needed.

## Full proof command

`cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings && cargo test --release --no-fail-fast --manifest-path packages/bee-rs/Cargo.toml`

- In the shared worktree: clippy exit 101. The errors are 2 `json!` "unexpected end of macro invocation" at `verbs/verdict/mod.rs:116` and `:175`. That directory is another cell's uncommitted work, not vr-3.
- In a clean detached checkout of HEAD 3f2f567bb at `/tmp/vr3t/wt`, with a separate target dir: clippy exit 0. The test run exited 101: the bin suite has 6538 passed, 5 failed, 31 ignored; the other suites have 56 `ok` results; `tests/knowledge_ratchet.rs` has 1 failed.
  - 4 fail because the checkout sits under the temp dir, which these tests assume a real repo is outside of: `errors_record_in_a_test_build_writes_nothing_under_a_root_outside_temp_dir`, `cross_project_a_git_only_repo_outside_temp_stays_refused`, `cross_project_a_parent_segment_escape_from_a_temp_clone_is_refused`, `cross_project_a_symlink_escape_from_a_temp_clone_is_refused`. This is a guess from the test names and the location; they were not rerun outside `/tmp`.
  - `no_shipped_command_spelling_is_refused_by_the_widened_guard`: the guard refuses 3 spellings, including in `docs/history/verify-results/plan.md`.
  - `knowledge_check_findings_never_exceed_the_baseline`: `dangling_source: 2 findings, baseline 0` in this clean checkout. This is the BEE-01 symptom that vr-1 owns. Placing the checkout under `/tmp` may cause it; that is not proven.
  - No `ci_check` test failed.
