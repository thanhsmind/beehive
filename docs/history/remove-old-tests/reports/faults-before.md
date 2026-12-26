# Faults before the removal of the old tests

I put 41 faults into the product, one or more in each of the 16 high groups, and looked which checks turn red. Two of them (G2, B2) cannot reach a user, so I added a replacement for each (G4, B3). The table has 43 rows.

- The core journeys catch F1, W2, W3, C1, C2, T1, S2 and B1.
- After the removal, no check catches 16 faults that an old test catches today (list 1).
- 18 faults are caught by nothing, before and after the removal (list 2).
- D1 is missed by the core journeys, but a contract test that stays catches it.

## How it was measured

- Product and journeys are at 79324f3cc. Each fault is one patch file in `.bee/spikes/remove-old-tests/faults/`.
- Old tests: for the 41 faults, the results of round 1. For G4 and B3, the suites of their module in round 2.
- Core journeys: 24 faults went together into one full run, because I expected them all to stay green, and they did. The others ran first in the cases that can see them, and those that stayed green ran again in a full set. In a program with two faults that turned red, each red check belongs to one of them.
- For each run, a script checked that the clone held exactly the faults of that program and that the project ran the same file (sha256) that was built from it.
- The clean program passes all 14 core cases, with `K5-first-onboard`.
- B3 ran in the 13 cases of the default set. `K5-first-onboard` did not run for it; that case sends no agy event.
- **The acceptance journeys were not measured on faults.** One run makes about 26,900 files and folders, and the owner said no to more. They leave this branch, so this report does not say what they would have caught.
- A1, A2, D1, V1, V2 and V3 need `bee verdict` or the acceptance merge door. No core case calls them, so they are misses by reading. They were also in a full core run that stayed green.
- Checks that stay: the two verdict contract files ran on all six faults of the acceptance and verdict groups. Of the static rules of D4, only `test_impact_map` ran on faults (green). The others read text and structure, and I judged them by reading: none reads the behaviour that a fault changes.
- A green row says that this one change is not seen. It does not say that the whole module has no check.

## Faults

"Stays" means a check that is still there after the removal, apart from the core journeys.

<!-- bee:not-a-deferral: the text states how the program works or what was seen, it promises no later work -->

| Group | Fault | Harm for the user | Caught by the old tests | Caught by the core journeys | Caught by a check that stays |
|---|---|---|---|---|---|
| acceptance decision contract | A1 | an approval that the user gave to an older build counts for a newer build | no | no | no |
| acceptance decision contract | A2 | a journey that breaks after its first pass still counts as passed | no | no | no |
| acceptance merge door | D1 | an enforced merge lands a new commit on the verdict of an older one | yes: `acceptance_merge_enforce_passes_only_on_a_verified_exact_head` and 1 more | no | yes: `verdict_acceptance_contract.rs`, `enforce_merges_only_a_head_that_has_its_own_verified_verdict` |
| verdict protocol | V1 | a late result is not marked late; `verdict show` still names the newest one | no | no | no |
| verdict internals | V2 | a link inside the project makes a file outside it count as evidence | no | no | no |
| verdict internals | V3 | a password after a space stays readable in the stored log of a journey | no | no | no |
| merge landing and lifecycle doors | M1 | a merge lands without the work of a finished cell whose commit is lost, also when main changed the same file | no | no | no |
| merge landing and lifecycle doors | M2 | a feature with no lane lands without the approval that the user asked for | yes: `lane_rule_applies_to_standard_high_risk_none_and_unknown` and 1 more | no | no |
| merge landing and lifecycle doors | M3 | a worktree that stands on the branch of another feature lands that other work | no | no | no |
| merge landing and lifecycle doors | M4 | a merge lands while one cell still waits for an answer of the user | no | no | no |
| merge landing and lifecycle doors | M5 | a merge lands while the objection of a worker has no answer | yes: `a_dissent_debt_refusal_leaves_the_lane_record_byte_identical` and 1 more | no | no |
| merge test-record door | F1 | code that was committed after the green test run lands untested | yes: `a_record_older_than_a_later_code_commit_is_refused` | yes: `K2-merge`, "a test record older than the code" | no |
| merge test-record door | F2 | a change of a config or dependency file after the green test run lands untested | no | no | no |
| merge CI decision | C1 | the merge asks CI about main, not about the branch, and a red branch lands | no | yes: `K8-ci-states`, "merge mode enforce with CI red: the refusal names the commit" | no |
| merge CI decision | C2 | a green run of another commit counts as green | yes: `ci_check_wrong_sha_refuses_even_when_that_run_is_green` | yes: `K8-ci-states`, "a green run of another commit only" | no |
| worktree records and pruning | W1 | a worktree is removed under a session that was silent for about 22 seconds | no | no | no |
| worktree records and pruning | W2 | a worktree with commits on no branch is removed and the commits are lost | yes: `a_detached_head_keeps` | yes: `K3-worktree-removal`, "prune: a commit on no branch" | no |
| worktree records and pruning | W3 | notes that only the worktree has are deleted with it | yes: `a_missing_main_queue_with_a_pending_worktree_stub_keeps` and 2 more | yes: `K3-worktree-removal`, "prune: a note that only this worktree has" | no |
| cells, proof and reservations | P1 | a claim ends after about 4 seconds, and `claim-next` of another worker releases it | no | no | no |
| cells, proof and reservations | P2 | cell x-1 is closed on the commit of cell x-10, with no work of its own | no | no | no |
| cells, proof and reservations | P3 | a worker takes a file inside a folder that another worker holds | yes: `a_lost_reserve_leaves_zero_residue_in_the_lease_dir_and_the_ledger` and 1 more | no | no |
| gates, lanes, state and UAT | G1 | the guard reads the gate of the default feature for a session of another feature | yes: `worktree_first_judges_the_lane_bound_acting_record_not_state_json` | no | no |
| gates, lanes, state and UAT | G2 | none: `cells add` refuses an empty check at an earlier place (replaced by G4) | no | no | no |
| gates, lanes, state and UAT | G4 | a cell enters with a weaker check than the one in the plan that the user approved | yes: `pihp_gate_packet_batch_accepts_only_the_new_cells_of_a_revised_packet` and 2 more | no | no |
| gates, lanes, state and UAT | G3 | work of a plan that changed after the approval of the user is accepted | yes: `pihp_gate_packet_cells_add_refuses_stale_packet_after_plan_change` | no | no |
| planning, dispatch and feature close | X1 | a feature closes although a code cell has no valid proof or no tester | yes: `a_bad_cap_alongside_a_good_one_names_only_the_bad_one` and 6 more | no | no |
| declared tests and deep verify | T1 | `bee test --affected` does not see a new file and selects no test for it | yes: `affected_an_untracked_and_an_uncommitted_file_count_only_without_committed` | yes: `K7-test-records`, "a change of a shared path runs the full suite" | no |
| declared tests and deep verify | T2 | a deep check that did not finish counts as done and the risky changes leave the list | yes: `deep_verify_a_blocked_run_moves_no_mark` | no | no |
| write and worker guards | S1 | a secret file with capital letters in its name can be read | no | no | no |
| write and worker guards | S2 | a worker changes GitHub with `gh api -X DELETE` | yes: `worker_outward_allows_reads_the_dispatch_door_and_ordinary_work` and 1 more | yes: `K1-outward-push`, `gh api -X POST repos/o/r/issues` | no |
| write and worker guards | S3 | a command inside `/bin/sh -c` passes the write guard | no | no | no |
| write and worker guards | S4 | a known bad package is installed with `npm i` | yes: `a_bare_install_is_a_package_manager_command_with_no_spec` and 3 more | no | no |
| write and worker guards | S5 | a command reads or changes another project through a path like `src/../../other` | no | no | no |
| other runtime belts | B1 | the guard does not know which file pi edits; it still refuses, but for a wrong reason | yes: `every_routed_tool_blocks_on_deny_crash_missing_binary_ask_repair_and_unparseable` and 1 more | yes: `K1-pi-and-agy`, "pi approved: edit .bee/state.json" | no |
| other runtime belts | B2 | none today: no hook of bee refuses with a JSON answer (replaced by B3) | yes: `answer_mapping_handles_deny_repair_pass_stop_and_invocation_num` | no | no |
| other runtime belts | B3 | a tool of agy that bee does not know by name changes a protected file, and no guard looks at it | yes: `map_tool_maps_all_named_tools_and_unknown_with_path` | no | no |
| install, onboard and release | O1 | an upgrade drops the ignore lines of the user after the bee block, so a secret file can be committed | yes: `gitignore_merge_preserves_content_outside_the_markers` | no | no |
| install, onboard and release | O2 | an upgrade deletes a hook of the user that calls another bee command | no | no | no |
| install, onboard and release | O3 | an upgrade deletes an old bee file that the user edited and did not commit | yes: `a_change_between_the_plan_and_the_apply_keeps_the_unit` and 3 more | no | no |
| install, onboard and release | O4 | the install stops when the published program cannot run here, instead of building from source; the old program stays | no | no | no |
| shared primitives | Q1 | the lock of a program that died is never taken over, so each later write is refused; the lock of a slow live writer is taken after 30 seconds | yes: `fresh_live_lock_is_never_stolen` and 2 more | no | no |
| shared primitives | Q2 | a reader sees half a file, and a stop in the middle of a write destroys the store | yes: `a_failing_store_write_is_logged_and_never_fails_the_stop_hook` and 2 more | no | no |
| shared primitives | Q3 | `bee tmp sweep` deletes the scratch files of a feature that is still in work | yes: `closed_record_sweeps_even_when_before_predates_its_mtime` and 3 more | no | no |

<!-- /bee:not-a-deferral -->

Q2: the test for torn reads was red in 1 of 3 runs. Three unit tests were red in the one wide run.

## List 1: what the removal loses

An old test catches these today. After the removal nothing does.

M2, M5, P3, G1, G3, G4, X1, T2, S4, B3, O1, O3, Q1, Q2, Q3, and B2. B2 does no harm today, because no hook of bee gives the answer that it breaks.

## List 2: old gaps

Neither the old tests nor the core journeys catch these. The removal does not lose them.

A1, A2, V1, V2, V3, M1, M3, M4, F2, W1, P1, P2, S1, S3, S5, O2, O4, and G2. G2 does no harm, because an earlier check refuses the same cell.

## List 3: serious misses

Each line has the entry of the user, what the program with the fault does, and the case file that should hold the new check. "Shown" means that I ran the entry on the faulted program and saw the harm, and that the program without the fault did it right. The scripts are in `scenarios/`. The verdict faults need a new case file, because core has none; `K10-verdicts.py` is a name that I propose.

**Bad work lands**

| Fault | List | Entry and harm | Case file |
|---|---|---|---|
| M2 | 1 | `bee worktree merge` of work with no lane and `uat_stop: merge`: lands without the approval. Shown. | `K2-merge.py` |
| M5 | 1 | `bee worktree merge` with an open blocker from `bee cells dissent`: lands. Shown. | `K2-merge.py` |
| M1 | 2 | `bee worktree merge` after the commit of a finished cell was reset away and main changed the same file: lands without that work. Shown. | `K2-merge.py` |
| M3 | 2 | `bee worktree merge` of a worktree that stands on another branch: the other work lands. Shown. | `K2-merge.py` |
| M4 | 2 | `bee worktree merge` with one parked cell: lands before the user answers. Shown. | `K2-merge.py` |
| F2 | 2 | `bee test`, then a commit of `package.json`, then `bee worktree merge`: lands untested. Shown. | `K2-merge.py` |
| G1 | 1 | a write of a source file in a session of a feature with a closed gate, while the default feature has an open one: allowed. Shown. | `K6-gates.py` |
| G3 | 1 | `bee cells add` after the approved plan changed: accepted. Shown. | `K6-gates.py` |
| G4 | 1 | `bee cells add` with `verify: true` in place of the approved check: accepted. Shown. | `K6-gates.py` |
| X1 | 1 | `bee close --dry-run` for a code cell with no tester: the tests door does not block. Shown. | `K4-claims-and-caps.py` |
| P1 | 2 | `bee cells claim-next` of a second worker 25 seconds after the first claim: the first worker loses its claim. Shown. | `K4-claims-and-caps.py` |
| P2 | 2 | `bee cells finish` of cell 1 on a commit of cell 10: closed. Shown. | `K4-claims-and-caps.py` |
| P3 | 1 | `bee reservations reserve` of a file in a folder that another worker holds: both get it. Shown. | `K4-claims-and-caps.py` |
| T2 | 1 | `bee deep-verify record --outcome blocked`: the change leaves the list of risky changes. Shown. | `K7-test-records.py` |
| A1 | 2 | `bee verdict decide` for build b after the user approved build a: accepted. Shown. | `K10-verdicts.py` (new) |
| A2 | 2 | `bee verdict decide` after a journey that passes its cases and ends with exit 7: verified. Shown. | `K10-verdicts.py` (new) |
| V2 | 2 | `bee verdict check` with a link to a file outside the project as evidence: verified. Shown. | `K10-verdicts.py` (new) |
| S4 | 1 | `npm i <known bad package>`: allowed. Shown. | `K1-role-guards.py` |

**Files or data are lost, or a guard is passed**

| Fault | List | Entry and harm | Case file |
|---|---|---|---|
| W1 | 2 | `bee worktree prune --older-than-days 0` while a session was silent for 25 seconds: its worktree is removed. Shown. | `K3-worktree-removal.py` |
| Q1 | 1 | `bee backlog pbi add` after a program died with the lock: refused each time. Shown. The lost write of a slow live program is known only from the old test. | `K4-claims-and-caps.py` |
| Q2 | 1 | any write of a store that stops in the middle: half a file is left. Known only from the old tests. | `K4-claims-and-caps.py` |
| Q3 | 1 | `bee tmp sweep --before <date>`: deletes the scratch of a feature in work. Shown. | `K3-worktree-removal.py` |
| O2 | 2 | `bee onboard --apply` with a hook of the user that calls `bee status`: the hook is gone. Shown. | `K5-onboard.py` |
| O3 | 1 | `bee onboard --apply` with an old bee file that the user edited: the file is deleted. Known only from the old tests. | `K5-onboard.py` |
| S3 | 2 | `/bin/sh -c 'echo x > .bee/state.json'`: allowed. Shown. | `K1-write-guard.py` |
| S5 | 2 | `cat src/../../neighbour/README.md`: allowed, so another project is read. Shown. | `K1-write-guard.py` |
| B3 | 1 | an agy tool that bee does not know, with `TargetFile: .bee/state.json`: agy gets "ask", not "deny". Shown. | `K1-pi-and-agy.py` |

**A secret leaks**

| Fault | List | Entry and harm | Case file |
|---|---|---|---|
| S1 | 2 | `Read .ENV` or `Read certs/Server.PEM`: allowed. Shown. | `K1-write-guard.py` |
| V3 | 2 | `bee verdict run` of a journey that prints `password: <word>`: the word is in the stored log. Shown. | `K9-secrets.py` |
| O1 | 1 | `bee onboard --apply` with an older bee block and an ignore line after it: the line is gone, so the file can be committed. Shown. `K5-onboard` puts its line before the block and so does not see this. | `K5-onboard.py` |

Not in this list: V1 (the newest verdict is still shown), O4 (the install stops and the old program stays), G2 and B2 (no harm), D1 (a check that stays catches it).

## Found on the way

- **The product today**, with no fault in it: when the commit of a finished cell is lost and main has not changed that file, `bee worktree merge` lands with only a warning. The work of that cell is then not in main.
- The README of the core journeys names three gaps itself: `.env` through Bash, secrets in the backlog and the mailbox, and the execution gate. I did not count them as misses here.

## Run it again

    cd .bee/spikes/remove-old-tests/faults
    TAGS=a python3 journeys.py M5:K2
    TAGS=a python3 journeys.py M5:all
    TAGS=a python3 journeys.py M5:K92-harm-old
    TAGS=a python3 old_tests.py M5

The scripts need the clones of the cells rot-1 and rot-5 under `.bee/tmp` and stop at the file limit of this round.
