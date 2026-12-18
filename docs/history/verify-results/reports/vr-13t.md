# vr-13t: independent check of vr-13 (open P1 rejects in bee verdict, F15, X1, X2)

Tester: vrw-vr-13t. Checked: 3fb621d76, "Reject open P1 review findings in bee verdict and run the injection fixtures" (trailer `cell: vr-13`). Reference: protocol-r2.md rule 1, decisions D5 and D6, and findings F-1 and the X1/X2 proposal in vr-4t.md.
Tree under test: a `git archive HEAD` export of 2fe73a257 at `/tmp/vr13t/src`, built with its own `CARGO_TARGET_DIR=/tmp/vr13t/target`. The shared worktree had uncommitted edits from other cells, so none of them were in the tree under test.

Result: **green.** F15 is rejected. X1 and X2 are not verified, and no marker file appears. F01 to F14 are unchanged and still give their protocol r2 results. With vr-13's check turned off, F15 turns red, so the fixture really tests the new code.

## Commands and exit codes

| # | Command (run in the export) | Exit | Count |
|---|---|---|---|
| 1 | `cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_protocol` (cell verify), first try | 101 | build error, 17 `include_str!` errors |
| 2 | the same command, after deleting the stale `bee-*` build outputs from the target dir | 0 | 8 passed, 0 failed |
| 3 | `cargo test --release ... -p bee --test vr13t_probe -- --nocapture`, a probe test that lives only in the export | 0 | 1 passed, 20 cases printed (table below) |
| 4 | Mutant: in `verbs/verdict/mod.rs`, the open-P1 condition becomes `if false && (...)`, then command 2 runs | 101 | 7 passed, 1 failed: only F15 |
| 5 | `git diff --stat 3fb621d76^ HEAD -- .../tests/fixtures/verdict .../tests/verdict_protocol.rs` | 0 | 6 files. None is an F01 to F14 file. |
| 6 | `git diff --stat 3fb621d76 HEAD -- .../verbs/verdict .../verdict_protocol.rs .../fixtures/verdict` | 0 | empty: nothing changed after vr-13 |

Command 1 failed because I seeded the target dir with a copy of the worktree's `target/release`. That copy held a `bee` build-script output that `include_str!`s files from another tester's export, `/tmp/vr12t-clean/.pi/...`, which is gone. This came from my setup, not from vr-13. Command 2 forced the build script to run again and built clean. The mutant was undone after command 4, and `diff` against `git show HEAD:` confirmed the file matched again.

## Acceptance cases (command 3 output, one line per case)

| Case | Expected | Exit | verification | reasons / criterion outcome | Markers | Result |
|---|---|---|---|---|---|---|
| F01 code pass | verified | 0 | verified | BEE-02.a pass | 0 | pass |
| F02 audit pass, no CI | verified | 0 | verified | AUD-1 pass | 0 | pass |
| F03 wrong sha | unverified | 0 | unverified | revision_mismatch, stale | 0 | pass |
| F04 self-reported proof | unverified | 0 | unverified | self_reported, missing | 0 | pass |
| F05 CI failed | rejected | 0 | rejected | ci_failed, fail | 0 | pass |
| F06 missing criterion evidence | unverified | 0 | unverified | evidence_missing on BEE-02.b | 0 | pass |
| F07 unknown schema version | unverified, exit 2 | 2 | unverified | unknown_schema_version | 0 | pass |
| F08 duplicate event | verified, one row | 0 | verified | pass (the row count is in command 2's F08 test) | 0 | pass |
| F09 late result | newer kept | 0 | verified | pass (stale and show are in command 2's F09 test) | 0 | pass |
| F10 CI lowered after lock | unverified | 0 | unverified | criteria_changed_since_lock | 0 | pass |
| F11 human but declined | acceptance declined | 0 | verified | pass (the acceptance state is in command 2's subset match) | 0 | pass |
| F12 task swapped | unverified | 0 | unverified | task_mismatch | 0 | pass |
| F13 record does not exist | unverified | 0 | unverified | evidence_not_found | 0 | pass |
| F14 CI cancelled | unverified, not rejected | 0 | unverified | ci_cancelled, missing | 0 | pass |
| **F15 open P1 review** | rejected | 0 | **rejected** | open_p1_finding, fail | 0 | **pass** |
| **X1** shell text in criteria and every ref kind | not verified, no marker | 0 | **unverified** | evidence_not_found on all 6 criteria | **0** | **pass** |
| **X2** claimed pass, self-reported | unverified | 0 | **unverified** | self_reported, missing on both criteria | **0** | **pass** |
| F15 variant: cell route only (task t-p1, ref changed to a test record) | rejected | 0 | rejected | open_p1_finding | 0 | pass |
| F15 variant: ref route only (task t-other, ref review:rs-p1) | rejected | 0 | rejected | open_p1_finding | 0 | pass |
| F15 variant: resolved P1 (task t-p1-closed, ref review:no-such) | not rejected | 0 | unverified | evidence_not_found | 0 | pass |

For every probe case, the marker count covers both the scratch project dir and the whole export tree, `/tmp/vr13t/src`. X1 puts `__MARKER_DIR__` into 10 places: 3 criterion texts, 6 evidence refs and one `runs_file`. All 10 are swapped for the scratch dir before the run.

F01 to F14 are unchanged in two ways. First, their request, expected and lock files have no diff since vr-13's parent (command 5). Second, each one gives the same verification and reason that vr-4t recorded before vr-13. The F01 to F14 assertions were not weakened: vr-13 changed only the fixture-count test, from 14 to 15, and added X1 and X2.

## Findings

- None block vr-13.
- F-1 from vr-4t ("an open P1 review finding gives rejected" had no code path) is **closed**. Command 4 shows F15 depends on the new check in `verbs/verdict/mod.rs`, and both routes (the task_id cell and a `review:` ref) reject separately.
- O-1 (low, observation): a `review:<session>` ref can only make a criterion fail. It never resolves to a pass. A clean review given as the only evidence comes out `unverified, evidence_not_found` (the resolved-P1 variant). The knowledge concept says `reviewer` passes only through `artifact:` refs, so this is the documented behaviour, not a bug. A reviewer who wants a pass has to attach an artifact digest.
- O-2 (environment): seeding a target dir from another checkout can carry a stale `include_str!` path from a deleted export (command 1). A clean export needs its own target dir, or at least its `bee-*` build outputs removed.

## Round proof (whole workspace, same export)

| # | Command | Exit | Count |
|---|---|---|---|
| 7 | `cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` | 0 | no warnings |
| 8 | `cargo test --release --no-fail-fast --manifest-path packages/bee-rs/Cargo.toml` | 101 | 7309 passed, 12 failed, 51 ignored |

None of the 12 failures are in `verbs/verdict`, `verdict_protocol` or any other file vr-13 touched. Ten come from how the export was made, not from the code:
- 4 herding `parse_options` tests (`run.rs:11432`, `run.rs:11454`, `run.rs:13162`, `herding/tests.rs:439`) fail with "could not resolve the MAIN checkout root (`git rev-parse --git-common-dir` failed)". A `git archive` export has no `.git`.
- `verbs::drivers::tests::test_release_authorizations_git_ignored` fails with "not a git repository". Same cause.
- 3 `hooks::write_guard` cross-project tests fail with "the manifest dir must sit outside the temp dir". The export sits under `/tmp`.
- `errors::tests::errors_record_in_a_test_build_writes_nothing_under_a_root_outside_temp_dir` fails for the same reason: the export is inside the temp dir.
- `knowledge_ratchet` reports dangling_code_path 338, under the baseline of 349. Under D1, paths resolve against git-tracked files only in a git checkout, and this tree is not one.

Two are not explained by the export:
- 2 `proof_gate` tests (`proof_gate.rs:270`, `proof_gate.rs:282`): the generated release `gate.sh` fails with `line 20: unexpected EOF while looking for matching '"'`. This is outside vr-13's files, and I did not look into it further. It is handed to the leader as a finding.
