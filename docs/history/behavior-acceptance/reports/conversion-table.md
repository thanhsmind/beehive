# Conversion table: present tests of packages/bee-rs

**Update 2026-12-25 (remove-old-tests D1, D2).** The old unit tests and ordinary integration tests are removed. The text below is not changed. The check command below now fails on the working tree; add `--rev 3e19b15da`, the commit before the removal. For the cover that each group has now, read `docs/history/remove-old-tests/delivery.md`.

<!-- bee:not-a-deferral: the text states how the program works or what was seen, it promises no later work -->
Counted on commit `508a72df0`, before the code of this feature. The two acceptance rows came later, with the code of this feature; the counts below do not have them. This table decides nothing and removes nothing. It is the input for the owner's decision on CI and old tests.
<!-- /bee:not-a-deferral -->

Check it with:

```
python3 .bee/spikes/behavior-acceptance/inventory.py --check docs/history/behavior-acceptance/reports/conversion-table.md
```

The check reads the working tree. It fails when a file under a `tests/` folder, or a source file with tests, has no row or two rows, when a glob matches nothing, or when a removal has no named replacement.

## How to read it

- Path globs are relative to `packages/bee-rs/crates/`.
- `journey`: the behavior moves to a user journey through the CLI or a hook. `contract`: it moves to a contract test through a stable public interface. It must meet all three conditions of PRD 3.2: a serious consequence, many rules or states, a stable interface. `keep`: a static, safety, build or black-box check that stays as it is. `not clear yet`: nobody has judged it.
- `replacement evidence` is `none` when no journey or contract test has run for the group. **Every row is `none` today, so every group stays and no removal is proposed.**
- A target of `contract` on internal tests does not rename them into contract tests (PRD 3.2). It says where the proof has to go. The old tests stay until that proof exists.
- `owner` is a proposal. No source names a person for any group.

## Table

| group | path globs | behavior it protects | risk | target | replacement evidence | owner |
|---|---|---|---|---|---|---|
| acceptance decision contract | `bee/tests/verdict_acceptance_contract.rs` `bee/tests/fixtures/verdict-acceptance/**` | evidence of one build gives the right decision in combinations that E01 to E06 do not reach | high | contract | none | Verifier |
| acceptance merge door | `bee/src/verbs/worktree/acceptance_door.rs` | observe never stops a merge, enforce lands only a verified exact head | high | journey | none | Verifier |
| verdict protocol | `bee/tests/verdict_protocol.rs` `bee/tests/fixtures/verdict/**` | `bee-verify-request/1` gives the agreed `bee-verdict/1` (fixtures F01 to F15, shared with waggledance) | high | contract | none | Verifier |
| verdict internals | `bee/src/verbs/verdict/**` | decision table, evidence resolution, path confinement, criteria lock, late and duplicate results | high | contract | none | Verifier |
| merge landing and lifecycle doors | `bee/src/verbs/worktree/tests.rs` `bee/src/verbs/worktree/cap_landing.rs` `bee/src/verbs/workflow_store/merge_ready.rs` `bee/src/integration_queue.rs` `bee/src/verbs/staging/**` | a merge is refused for unlanded work, debt, missing UAT or a dirty tree, and lands and cleans up without losing files | high | journey | none | leader |
| merge test-record door | `bee/tests/merge_full_suite.rs` | a code feature merges only with a fresh green test record that covers its change | high | journey | none | leader |
| merge CI decision | `bee/src/verbs/worktree/ci_door.rs` `bee/src/verbs/ci_group.rs` | red, cancelled, missing or wrong-sha CI is never a pass, and the door obeys off, observe and enforce | high | contract | none | Verifier |
| worktree records and pruning | `bee/src/verbs/worktree/paseo_ws.rs` `bee/src/verbs/worktree/prune.rs` `bee/src/verbs/worktree/registry.rs` `bee/src/verbs/workspace_store.rs` `bee/src/nested_checkout.rs` | worktree and workspace records match the disk, and a live or dirty worktree is never pruned | high | not clear yet | none | leader |
| CI failure reporting | `bee/tests/ci_result.rs` | a red scheduled run files one bug with the failed tests, through a fake `gh` | medium | keep | none | leader |
| cells, proof and reservations | `bee/src/verbs/cells/**` `bee/src/verbs/reservations/**` `bee/src/lease_store.rs` `bee/tests/proof_gate.rs` `bee/tests/cells_archive_sweep.rs` | one claimant for each cell and file, and no cap without proof at its floor | high | journey | none | leader |
| gates, lanes, state and UAT | `bee/src/verbs/state_group/**` `bee/src/verbs/workflow_store/record.rs` `bee/src/verbs/workflow_store/tests.rs` `bee/src/state.rs` `bee/src/uat.rs` `bee/src/verbs/handoff_ledger.rs` `bee/src/verbs/protocol.rs` `bee/tests/workflow_verbs.rs` `bee/tests/gate_preview.rs` `bee/tests/route_lane_targeting.rs` `bee/tests/revision_deadlock_visibility.rs` `bee/tests/session_release.rs` `bee/tests/handoff_self_drive.rs` | no source edit before approval, approvals keep their actor, and a lane never reads another lane's state | high | journey | none | leader |
| planning, dispatch and feature close | `bee/src/verbs/drivers/**` `bee/src/situations.rs` `bee/src/verbs/brief.rs` `bee/src/verbs/feature_group.rs` `bee/src/verbs/plan_group.rs` `bee/src/verbs/intent_group.rs` `bee/src/verbs/discovery.rs` `bee/src/verbs/fix_at.rs` `bee/src/verbs/work.rs` `bee/tests/discovery_verbs.rs` `bee/tests/work_verbs.rs` `bee/tests/worker_skills_block.rs` | a dispatched worker gets the right brief, and close refuses unfinished work | high | journey | none | leader |
| declared tests and deep verify | `bee/src/verbs/test_runner.rs` `bee/src/verbs/test_impact.rs` `bee/src/verbs/deep_verify.rs` `bee/tests/test_impact_map.rs` `bee/tests/deep_verify_stage.rs` `bee/tests/full_suite_verify.rs` `bee/tests/own_profile.rs` | `bee test` selects and records what it ran, and a change cannot narrow its own proof | high | journey | none | leader |
| herding workers | `bee/src/herding.rs` `bee/src/herding/**` | pane and agent transport, job mailbox, waves and worker results | medium | not clear yet | none | leader |
| fleet backends | `fleet/**` | herdr and tmux backends, wave choreography and the manifest boundary | medium | not clear yet | none | leader |
| write and worker guards | `bee/src/hooks/write_guard/**` `bee/src/hooks/worker_guard.rs` `bee/src/hooks/model_guard.rs` `bee/src/hooks/cli_shape.rs` `bee/src/hooks/stage_tools.rs` `bee/src/hooks/supply_chain/**` `bee/src/comments.rs` `bee/tests/worker_guard_paseo_mcp.rs` `bee/tests/audit_doors.rs` | a forbidden write, read, command or model is denied, and an allowed one passes | high | contract | none | Verifier |
| session hooks and injected context | `bee/src/hooks/activity.rs` `bee/src/hooks/adapter.rs` `bee/src/hooks/chain_nudge.rs` `bee/src/hooks/compaction.rs` `bee/src/hooks/mod.rs` `bee/src/hooks/prompt_context.rs` `bee/src/hooks/session_init.rs` `bee/src/hooks/session_role.rs` `bee/src/hooks/state_sync.rs` `bee/src/hooks/session_close/**` `bee/src/hooks/session_preamble/**` `bee/tests/hook_contracts.rs` `bee/tests/statusline_contract.rs` | each hook event gives the right context, role and closing refusal | medium | not clear yet | none | leader |
| other runtime belts | `bee/src/hooks/agy_belt.rs` `bee/tests/agy_belt_contracts.rs` `bee/tests/belt_parity_contracts.rs` `bee/tests/pi_plugin_contracts.rs` `bee/tests/pi_paseo_heartbeat_contracts.rs` `bee/tests/pi_worker_guard_contracts.rs` `bee/tests/paseo_live_contract.rs` | the pi, agy and Paseo adapters enforce the same rules as the Claude hooks | high | not clear yet | none | leader |
| install, onboard and release | `bee/src/onboard/**` `bee/src/devtools/**` `bee/src/doctor.rs` `bee/src/doctor/**` `bee/src/version.rs` `bee/tests/installer_contracts.rs` `bee/tests/installer_invocations.rs` `bee/tests/publish_assets.rs` | install and upgrade keep the user's files, and a release ships a matching binary, hooks and skills | high | journey | none | leader |
| knowledge base | `bee/src/verbs/knowledge/**` `bee/src/verbs/capture.rs` `bee/tests/knowledge_first_nudge.rs` `bee/tests/knowledge_in_the_flow_e2e.rs` `bee/tests/knowledge_outcomes.rs` `bee/tests/knowledge_ratchet.rs` `bee/tests/fixtures/knowledge_ratchet.json` `bee/tests/pointer_integrity.rs` `bee/tests/specs_fence.rs` | knowledge entries stay findable, anchored and under the findings baseline | medium | not clear yet | none | leader |
| decisions, backlog, mailbox and reviews | `bee/src/verbs/decisions/**` `bee/src/verbs/backlog.rs` `bee/src/verbs/mailbox.rs` `bee/src/verbs/mailbox_digest.rs` `bee/src/verbs/reviews.rs` `bee/src/verbs/deferred_queue.rs` `bee/src/verbs/feedback.rs` | records are appended, redacted and read back | medium | not clear yet | none | leader |
| reports, scores and evals | `bee/src/verbs/report*.rs` `bee/src/scores.rs` `bee/src/verbs/scores_group.rs` `bee/src/verbs/eval_*.rs` `bee/src/verbs/bench_group.rs` `bee/src/verbs/timings.rs` `bee/src/verbs/blind/**` `bee/src/verbs/detector.rs` | the figures an owner reads are computed from real records | medium | not clear yet | none | leader |
| status, leader and upkeep | `bee/src/verbs/status_full/**` `bee/src/verbs/lead_group.rs` `bee/src/verbs/supervisor.rs` `bee/src/verbs/upkeep_group.rs` `bee/src/verbs/triggers/**` `bee/tests/nightly_drive.rs` | status, leader and due-work views show the true state | medium | not clear yet | none | leader |
| instruction and doctrine laws | `bee/tests/agent_text_unhobbled.rs` `bee/tests/agents_block_render_parity.rs` `bee/tests/instruction_laws.rs` `bee/tests/class_playbook_parity.rs` `bee/tests/principle_index_parity.rs` `bee/tests/rule_index_parity.rs` `bee/tests/route_class_parity.rs` `bee/tests/skill_command_refs.rs` `bee/tests/skill_triggers.rs` `bee/tests/verb_doctrine_home*` `bee/tests/verification_contract_parity.rs` `bee/tests/critical_*.rs` `bee/tests/fixtures/preamble_probes.json` `bee/tests/fixtures/skill-triggers.json` `bee/tests/fixtures/skill_command_refs_allow.txt` `bee/src/principles.rs` `bee/src/verbs/principle_group.rs` | the shipped rules, skills and command spellings agree with each other and with the binary | medium | keep | none | leader |
| CLI surface and config | `bee/src/registry.rs` `bee/src/router.rs` `bee/src/catalog.rs` `bee/src/errors.rs` `bee/src/verbs/help.rs` `bee/src/verbs/config.rs` `bee/src/config_layers.rs` `bee/src/verbs/models_group.rs` `bee/src/verbs/team_profiles.rs` `bee/src/verbs/policy.rs` `bee/src/verbs/skillstation_group.rs` `bee/src/verbs/design_group.rs` `bee/tests/front_door.rs` `bee/tests/registry_contracts.rs` `bee/tests/registry_dispatch.rs` `bee/tests/config_verbs.rs` `bee/tests/team_profiles.rs` `bee/tests/audit_log.rs` | each verb parses, refuses with a named code, and reads config in the declared order | medium | journey | none | leader |
| shared primitives | `bee/src/fsutil.rs` `bee/src/lock.rs` `bee/src/jsjson.rs` `bee/src/textutil.rs` `bee/src/shell.rs` `bee/src/path_identity.rs` `bee/src/roots.rs` `bee/src/link_invalid.rs` `bee/src/session_identity.rs` `bee/src/test_support.rs` `bee/src/verbs/tmp_group.rs` `bee/tests/concurrency.rs` `bee/tests/output_spill.rs` | no lost or torn write under parallel use, and one identity for a path on each system | high | not clear yet | none | leader |

## Verdict group in detail

Counts are `#[test]` functions at `508a72df0`. A "same subject" pair was matched by test name only. The assertions were not compared, so neither side is proposed for removal.

| file | tests | what it checks | same subject in the protocol file |
|---|---|---|---|
| `tests/verdict_protocol.rs` | 10 | F01 to F15 through the binary, F08 duplicate, F09 late result, no shell text is run, self-report stays unverified, exit codes, identity fields | this is the public side |
| `src/verbs/verdict/mod.rs` | 10 | verb parsing, check and show through internal calls | duplicate event and F08, late result and F09, self-reported executor and X2, no field executed and X1 |
| `src/verbs/verdict/decide.rs` | 8 | the decision table: required fail beats missing, gate reasons, run state rank, human acceptance scope | not compared |
| `src/verbs/verdict/evidence.rs` | 9 | path escape refusal, sha and exit code of a test record, stale record, CI block, artifact digest, rerun in a detached worktree | not compared |
| `src/verbs/verdict/request.rs` | 4 | typed parse, unknown major version, bad profile or time | unknown major is also in the exit code test |
| `src/verbs/verdict/store.rs` | 3 | lock revisions, gate names, duplicates and late results | criteria lock history |
| `src/verbs/verdict/review.rs` | 2 | an open P1 review finding links to the request | none seen |

PRD 3.2 for this group: a wrong accept ships a broken build, the states are many, and `bee-verify-request/1` to `bee-verdict/1` is stable. All three hold, so the target is `contract`.

**These tests did not catch four known gaps.** `reports/baseline-probe.md` shows H1 to H4 on the installed binary: an artifact with no build passes, a replayed old build hides a newer one, criteria are locked again with no reason, and a command that ran zero cases passes. A green verdict group is not proof that the verdict is right.

The journeys of this feature are written by another cell. None had run when this table was made, so the replacement evidence stays `none`.

## Merge group in detail

PRD 3.2 for the CI decision: merging on red CI is serious, the run lists have many states, and `bee ci check` is a stable command. All three hold. The same test holds for the write and worker guards in the main table: a wrong allow is serious, the rules are many, and hook input to allow or deny is a stable interface. The merge doors themselves are what a user sees, so they go to journeys.

| part | tests | runs the binary | what it protects | note |
|---|---|---|---|---|
| `src/verbs/worktree/tests.rs` | 238 | no | the merge doors and the worktree lifecycle, in temporary git repositories | largest single risk here |
| `tests/merge_full_suite.rs` | 21 | yes | the test-record door | already close to a journey |
| `src/verbs/worktree/cap_landing.rs` | 14 | no | a capped commit and its paths are on the branch | pure rules, many cases |
| `src/verbs/workflow_store/merge_ready.rs` | 8 | no | the merge-ready fact in the lane record | internal record |
| `src/verbs/ci_group.rs` | 20 | no | the CI verdict rules | contract candidate |
| `src/verbs/worktree/ci_door.rs` | 5 | no | off, observe, enforce | small table, fails condition 2 alone, grouped with the CI rules |

Themes inside `src/verbs/worktree/tests.rs`, with one example name each:

| theme | example test | move to |
|---|---|---|
| UAT stop modes | `uat_stop_close_unapproved_standard_lane_merges_and_sets_the_uat_wait` | journey |
| debt doors: dissent, leader check, advisor nudge, parked cell, proof | `an_unanswered_dissent_refuses_the_merge_naming_every_cell` | journey |
| dirty tree and bookkeeping commit | `dirt_outside_bee_still_refuses_and_names_the_offending_path` | journey |
| cleanup and pruning, data loss risk | `cleanup_refuses_while_a_live_session_holds_the_worktree` | journey for the refusals, not clear yet for the pruning rules |
| new worktree bootstrap, symlink refusals | `bootstrap_refuses_a_symlinked_main_store_cells_dir_before_any_prune` | not clear yet |
| byte and shape parity with the retired Node tool | `grants_file_bytes_match_node` | not clear yet. The Node runtime is gone, but the file formats may still have readers. Find out before any change |

## What would change a row

- A row may name replacement evidence only after a journey or contract run shows a failure on a broken build and a pass on the fixed one.
- PRD P0-04: replay the known serious faults of a group on the broken build before its old tests stop blocking.
- `not clear yet` groups stay in the present CI until someone judges them.

## Size of each group at `508a72df0`

Source: `python3 .bee/spikes/behavior-acceptance/inventory.py --rev 508a72df0 --sizes docs/history/behavior-acceptance/reports/conversion-table.md`. The counts are static, see `current-state.md` for what they leave out.

| group | files | tests | start the binary | in-process internal | other |
|---|---|---|---|---|---|
| verdict protocol | 44 | 10 | 9 | 0 | 1 |
| verdict internals | 6 | 36 | 0 | 36 | 0 |
| merge landing and lifecycle doors | 5 | 290 | 0 | 290 | 0 |
| merge test-record door | 1 | 21 | 21 | 0 | 0 |
| merge CI decision | 2 | 25 | 0 | 25 | 0 |
| worktree records and pruning | 5 | 58 | 0 | 58 | 0 |
| CI failure reporting | 1 | 29 | 0 | 0 | 29 |
| cells, proof and reservations | 14 | 665 | 20 | 636 | 9 |
| gates, lanes, state and UAT | 23 | 525 | 68 | 457 | 0 |
| planning, dispatch and feature close | 19 | 772 | 32 | 740 | 0 |
| declared tests and deep verify | 7 | 93 | 29 | 54 | 10 |
| herding workers | 19 | 900 | 0 | 900 | 0 |
| fleet backends | 11 | 117 | 0 | 117 | 0 |
| write and worker guards | 14 | 713 | 7 | 706 | 0 |
| session hooks and injected context | 18 | 663 | 17 | 639 | 7 |
| other runtime belts | 7 | 198 | 140 | 3 | 55 |
| install, onboard and release | 30 | 694 | 24 | 639 | 31 |
| knowledge base | 18 | 277 | 29 | 233 | 15 |
| decisions, backlog, mailbox and reviews | 8 | 383 | 0 | 383 | 0 |
| reports, scores and evals | 15 | 372 | 17 | 355 | 0 |
| status, leader and upkeep | 8 | 325 | 47 | 274 | 4 |
| instruction and doctrine laws | 21 | 93 | 9 | 21 | 63 |
| CLI surface and config | 18 | 325 | 68 | 239 | 18 |
| shared primitives | 13 | 131 | 24 | 103 | 4 |
