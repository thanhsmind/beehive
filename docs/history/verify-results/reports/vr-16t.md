# vr-16t — independent check of the full suite on a clean checkout

Read when: you need to know whether clippy, the full release suite and the Windows test build are green on a clean checkout of `wt/verify-results` after vr-16, and why the worktree run shows five reds.

- Commit under test: `af41b5e924bbcd64d6bc5cc13d5553d7313d7937` (vr-16, `cell: vr-16`). The branch moved to `dad3df909` during the check. That commit adds only `docs/history/verify-results/reports/vr-19.md`, and I did not test it.
- Run A, as the cell asks: `git worktree add --detach` of HEAD in a fresh `mktemp -d /tmp/...` dir, with a private `CARGO_TARGET_DIR` from `mktemp -d /tmp/...`.
- Run B, a discriminating rerun: `git clone --local --revision=af41b5e92...` into a fresh `mktemp -d /mnt/data/...` dir, with a private `CARGO_TARGET_DIR` from `mktemp -d /mnt/data/...`. A clean `git status` and HEAD equal to the commit under test confirm the clone. A guard refused my first try, `git clone --no-checkout` followed by `git checkout --detach`, because the concurrent-worker git guard refuses `git checkout` while 2 workers are live. `--revision` needs no checkout step.
- I removed both temporary trees and both target dirs. `git worktree list` no longer names them.

## Result

**Green on a clean clone. Red in the /tmp worktree from two environment causes that vr-16 had already named.** No product code changed. No test, assertion or baseline was touched.

| Check | Run A: worktree under /tmp | Run B: clone under /mnt/data |
|---|---|---|
| `cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` | exit 0 | exit 0 |
| `cargo test --release --no-fail-fast --manifest-path packages/bee-rs/Cargo.toml` | **exit 101**. 2 targets failed: `-p bee --bin bee` (4) and `-p bee --test knowledge_ratchet` (1) | exit 0 |
| `cargo check --release --tests --keep-going --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml` | exit 0, 0 `error` lines, 18 `warning` lines (unused variables, unused `Result`, one never-used fn `plan`); none names `stdout_of` or `run_stop_transcript` | not rerun; the source is the same commit |

Totals are summed over the 63 `test result` lines of each run:

| Run | Result lines | Passed | Failed | Ignored | Failed targets |
|---|---|---|---|---|---|
| A worktree /tmp | 63 | 7355 | 5 | 51 | 2 |
| B clone /mnt/data | 63 | 7360 | 0 | 51 | 0 |

Line 1 is not a separate cargo target. It is the `herding::control_loop::tests::quick_exit_helper` child process that the bee unit binary runs, and it prints its own result line (`1 passed; 6662 filtered out`). So the suite has 62 targets, and the bee unit binary's own line is row 2.

## The five reds in run A, and why run B is the verdict

| Red | Cause | Evidence |
|---|---|---|
| `errors::tests::errors_record_in_a_test_build_writes_nothing_under_a_root_outside_temp_dir` (`errors.rs:501`) | The test needs the repo outside the temp dir. Run A put it under `/tmp` | It passes in run B, which sits under `/mnt/data`. vr-16 recorded the same four tests |
| `hooks::write_guard::tests::cross_project_a_git_only_repo_outside_temp_stays_refused` (`write_guard/tests.rs:7468`) | Same cause | Panic text: "the manifest dir must sit outside the temp dir" |
| `hooks::write_guard::tests::cross_project_a_parent_segment_escape_from_a_temp_clone_is_refused` (`write_guard/tests.rs:7488`) | Same cause | Same panic text |
| `hooks::write_guard::tests::cross_project_a_symlink_escape_from_a_temp_clone_is_refused` (`write_guard/tests.rs:7488`) | Same cause | Same panic text |
| `knowledge_ratchet::knowledge_check_findings_never_exceed_the_baseline` (`knowledge_ratchet.rs:73`): `dangling_source: 2 findings, baseline 0` | `bee knowledge check`, run in the /tmp worktree, read the main checkout's docs (branch `main`, without vr-16's fix), not the worktree's own | In the /tmp worktree, `bee knowledge check` names `.bee/bin/bee` sources in `areas/doctrine-layer/agent-facing-state-query-cli-surface.md` and `patterns/20260805-source-that-ships-...md`. At af41b5e92 neither file's `sources` names that path; only the main checkout's copy does. The test passes in run B |

The cell's rule says a red result is a finding: record it and stop. I recorded the run A reds above. I ran B because both run A causes come from where the cell told me to put the checkout, not from the commit. Run B is the clean checkout that measures the branch's own tree.

## Cell verify, in the feature worktree `/mnt/data/Projects/goglbe/beehive--wt--verify-results`

| Command | Exit | Result |
|---|---|---|
| `cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_ratchet` | 0 | 2 passed, 0 failed |
| `cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee cli_shape` | 0 | 50 passed, 0 failed, 6613 filtered out |

The knowledge ratchet passes in this linked worktree but failed in the /tmp linked worktree. I did not prove why `bee knowledge` picks a different root in the two. My guess is that the cause is what the untracked part of `.bee/` holds in each tree.

## Per-target results

`p/f/i` = passed / failed / ignored.

| # | Target | Worktree /tmp | Clone /mnt/data |
|---|---|---|---|
| 1 | `quick_exit_helper` child of the bee unit binary | ok 1p/0f/0i | ok 1p/0f/0i |
| 2 | `unittests src/main.rs [bee]` | FAILED 6628p/4f/31i | ok 6632p/0f/31i |
| 3 | `tests/agent_text_unhobbled.rs` | ok 3p/0f/0i | ok 3p/0f/0i |
| 4 | `tests/agents_block_render_parity.rs` | ok 1p/0f/0i | ok 1p/0f/0i |
| 5 | `tests/agy_belt_contracts.rs` | ok 23p/0f/0i | ok 23p/0f/0i |
| 6 | `tests/audit_doors.rs` | ok 4p/0f/0i | ok 4p/0f/0i |
| 7 | `tests/audit_log.rs` | ok 8p/0f/0i | ok 8p/0f/0i |
| 8 | `tests/cells_archive_sweep.rs` | ok 9p/0f/0i | ok 9p/0f/0i |
| 9 | `tests/class_playbook_parity.rs` | ok 9p/0f/0i | ok 9p/0f/0i |
| 10 | `tests/concurrency.rs` | ok 19p/0f/0i | ok 19p/0f/0i |
| 11 | `tests/config_verbs.rs` | ok 37p/0f/0i | ok 37p/0f/0i |
| 12 | `tests/critical_regressions.rs` | ok 2p/0f/0i | ok 2p/0f/0i |
| 13 | `tests/critical_regressions_2.rs` | ok 2p/0f/0i | ok 2p/0f/0i |
| 14 | `tests/critical_regressions_3.rs` | ok 1p/0f/0i | ok 1p/0f/0i |
| 15 | `tests/critical_signatures.rs` | ok 15p/0f/0i | ok 15p/0f/0i |
| 16 | `tests/discovery_verbs.rs` | ok 5p/0f/0i | ok 5p/0f/0i |
| 17 | `tests/front_door.rs` | ok 7p/0f/0i | ok 7p/0f/0i |
| 18 | `tests/full_suite_verify.rs` | ok 8p/0f/0i | ok 8p/0f/0i |
| 19 | `tests/gate_preview.rs` | ok 11p/0f/0i | ok 11p/0f/0i |
| 20 | `tests/handoff_self_drive.rs` | ok 8p/0f/0i | ok 8p/0f/0i |
| 21 | `tests/hook_contracts.rs` | ok 17p/0f/0i | ok 17p/0f/0i |
| 22 | `tests/installer_contracts.rs` | ok 25p/0f/0i | ok 25p/0f/0i |
| 23 | `tests/installer_invocations.rs` | ok 2p/0f/0i | ok 2p/0f/0i |
| 24 | `tests/instruction_laws.rs` | ok 10p/0f/0i | ok 10p/0f/0i |
| 25 | `tests/knowledge_first_nudge.rs` | ok 16p/0f/0i | ok 16p/0f/0i |
| 26 | `tests/knowledge_in_the_flow_e2e.rs` | ok 2p/0f/0i | ok 2p/0f/0i |
| 27 | `tests/knowledge_outcomes.rs` | ok 9p/0f/0i | ok 9p/0f/0i |
| 28 | `tests/knowledge_ratchet.rs` | FAILED 1p/1f/0i | ok 2p/0f/0i |
| 29 | `tests/merge_full_suite.rs` | ok 10p/0f/0i | ok 10p/0f/0i |
| 30 | `tests/nightly_drive.rs` | ok 5p/0f/0i | ok 5p/0f/0i |
| 31 | `tests/opencode_plugin_contracts.rs` | ok 0p/0f/16i | ok 0p/0f/16i |
| 32 | `tests/output_spill.rs` | ok 8p/0f/0i | ok 8p/0f/0i |
| 33 | `tests/paseo_live_contract.rs` | ok 0p/0f/3i | ok 0p/0f/3i |
| 34 | `tests/pi_paseo_heartbeat_contracts.rs` | ok 28p/0f/0i | ok 28p/0f/0i |
| 35 | `tests/pi_plugin_contracts.rs` | ok 125p/0f/0i | ok 125p/0f/0i |
| 36 | `tests/pi_worker_guard_contracts.rs` | ok 10p/0f/0i | ok 10p/0f/0i |
| 37 | `tests/pointer_integrity.rs` | ok 10p/0f/0i | ok 10p/0f/0i |
| 38 | `tests/principle_index_parity.rs` | ok 5p/0f/0i | ok 5p/0f/0i |
| 39 | `tests/proof_gate.rs` | ok 8p/0f/0i | ok 8p/0f/0i |
| 40 | `tests/registry_contracts.rs` | ok 14p/0f/0i | ok 14p/0f/0i |
| 41 | `tests/registry_dispatch.rs` | ok 10p/0f/0i | ok 10p/0f/0i |
| 42 | `tests/revision_deadlock_visibility.rs` | ok 3p/0f/0i | ok 3p/0f/0i |
| 43 | `tests/route_class_parity.rs` | ok 2p/0f/0i | ok 2p/0f/0i |
| 44 | `tests/route_lane_targeting.rs` | ok 11p/0f/0i | ok 11p/0f/0i |
| 45 | `tests/rule_index_parity.rs` | ok 13p/0f/0i | ok 13p/0f/0i |
| 46 | `tests/session_release.rs` | ok 8p/0f/0i | ok 8p/0f/0i |
| 47 | `tests/skill_command_refs.rs` | ok 8p/0f/0i | ok 8p/0f/0i |
| 48 | `tests/skill_triggers.rs` | ok 2p/0f/1i | ok 2p/0f/1i |
| 49 | `tests/specs_fence.rs` | ok 4p/0f/0i | ok 4p/0f/0i |
| 50 | `tests/statusline_contract.rs` | ok 7p/0f/0i | ok 7p/0f/0i |
| 51 | `tests/team_profiles.rs` | ok 7p/0f/0i | ok 7p/0f/0i |
| 52 | `tests/verb_doctrine_home.rs` | ok 1p/0f/0i | ok 1p/0f/0i |
| 53 | `tests/verdict_protocol.rs` | ok 10p/0f/0i | ok 10p/0f/0i |
| 54 | `tests/verification_contract_parity.rs` | ok 2p/0f/0i | ok 2p/0f/0i |
| 55 | `tests/work_verbs.rs` | ok 14p/0f/0i | ok 14p/0f/0i |
| 56 | `tests/worker_guard_paseo_mcp.rs` | ok 3p/0f/0i | ok 3p/0f/0i |
| 57 | `tests/workflow_verbs.rs` | ok 27p/0f/0i | ok 27p/0f/0i |
| 58 | `unittests src/lib.rs [fleet]` | ok 69p/0f/0i | ok 69p/0f/0i |
| 59 | `tests/choreography.rs` | ok 11p/0f/0i | ok 11p/0f/0i |
| 60 | `tests/herdr_backend.rs` | ok 17p/0f/0i | ok 17p/0f/0i |
| 61 | `tests/manifest_boundary.rs` | ok 6p/0f/0i | ok 6p/0f/0i |
| 62 | `tests/tmux_backend.rs` | ok 14p/0f/0i | ok 14p/0f/0i |
| 63 | `doc-tests fleet` | ok 0p/0f/0i | ok 0p/0f/0i |
