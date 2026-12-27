# Verification of bee nav: matrix N01 to N11, language cases L01 to L11, and numbers

**State of the branch on 47f8042f1: accepted for the merge that the owner ordered. The release stays `unverified`.** N01 to N09, N11 and L01 to L11 passed on de0e79348, and that evidence holds for 47f8042f1. N10 is `not_run` in the matrix; its live run is a pass by record only. The full test suite is green in CI on 47f8042f1. `bee verify affected` did not run on it. v3.4, commit 7cb99efae, is `unverified` too.

**The newest round is the final check before the merge, on 47f8042f1.** The trust rounds below keep their results. The open release rows are in the final check.

**The runner of v3.4 is handed over, and nothing of it ran for this page.** Its repair and evidence lie in the v3.4 worktree, `.bee/tmp/afm/share-program.md` and `share-program-2.patch`, from run-22b4b9f2c9595a6f. Compare its four hashes before a use of `run-matrix`, and use it only when the storage limit allows it. H61 has its own copy; a wrong hash or a stop in the middle is `not_run`. Its 13 of 13 is a simulation only. `live.py` and `live4.py` still make one copy for each session.

| Round | Commit | Program, SHA-256 | Result |
|---|---|---|---|
| merge | 47f8042f1, the branch before the merge | not built or hashed in this round; CI built it | accepted for the merge; the release is `unverified` |
| trust 8 | 05b1fcbb8, the repair of the seventh trust round | `e53a8485…bdd1` | snav-26 accepted; snav-18, 20, 21, 22, 23, 24 and 25 stay accepted from round 6; the branch is `unverified` |
| trust 7 | f93a0c8cb, the repair of the sixth trust round | `4eeb6231…9ee3` | snav-26 rejected for one name form; snav-18, 20, 21, 22, 23, 24 and 25 stay accepted from round 6; the branch is `unverified` |
| trust 6 | 7a2d28cd3, the repair of the fifth trust round | `e66b0a8f…045b` | snav-18, 20, 21, 22, 23, 24 and 25 accepted, snav-26 rejected; the branch is `unverified` |
| trust 5 | 6de5e17e5, the repair of the fourth trust round | `1d6dade8…77d9` | snav-18, 20, 21, 22, 23 and 24 accepted, snav-25 rejected; the branch is `unverified` |
| trust 4 | 52c912a6e, the repair of the third trust round | `36eac351…6929` | snav-18, 20, 21, 22 and 23 accepted, snav-24 rejected; the branch is `unverified` |
| trust 3 | fab91142f, one reader for each part of a commit | `cbe9c3ef…3c51` | snav-21 and snav-22 accepted, snav-18, snav-20 and snav-23 rejected; the branch is `unverified` |
| trust 2 | f1be3f969, the repair of the trusted base | `48a90a86…92ef` | snav-20 and snav-21 accepted, snav-18 and snav-22 rejected; the branch is `unverified` |
| trust | 3889b2ab1, the trusted base, the named records, the texts and the decisions | `24cbf272…c3cb` | 3 changes accepted, snav-18 and snav-20 rejected; the branch is `unverified` |
| rests | fc5ee346a, no stored conclusion rests on a self-given name | `db0f9419…5493` | the change is accepted; the branch is `unverified` |
| rights | 184ae5967, a self-given name approves nothing | `249eb8b9…aef4` | the change is accepted; the branch is `unverified` |
| guard | ac7633c0c, the storage guard and two faults of `bee nav` | `d6f67281…89de` | the change is accepted; the branch is `unverified` |
| repair | 7a60ff1a1, the command and the permission for a worker | `5c2614c6…bbb8` | accepted |
| closing | 5168f621d, the four repairs | no product code changed; not hashed again | accepted: `bee nav` and the four repairs only |
| final | 2820bfa76, all four branches merged | `e44a80b9…0482` | rejected, 4 red tests in the merged tree; no fault in `bee nav` |
| 3 | 5f2823459 (code of 9b9e3f6ac) | `a22f4311…b8de` | rejected, faults 10 to 12 |
| 2 | e22f45be4 | `abacd8af…e8dd` | rejected, faults 7 to 9 |
| 1 | e7770d5f6 | `fd6ef1a2…eeb1` | rejected, faults 1 to 6 |

All rounds: Linux, the real SWELSP, built with `bash scripts/own-profile.sh cargo build --release --manifest-path packages/bee-rs/Cargo.toml`. Rounds 1 to 3 are of 2026-12-26, the later rounds are of 2026-12-27. The writer of this page did not write the product code. Each part names the commit that its numbers come from.

## Final check before the merge, commit 47f8042f1

**47f8042f196cdc727abac876f063682c5e6d4ab2 is accepted for the merge.** No point of this check failed. This is a result of the tester, not an approval of the owner, and it is not a release verdict. The writer of this round wrote none of the code.

| Point | Result | Evidence |
|---|---|---|
| 1. Product code, de0e79348..47f8042f1 | pass, by reading | No loss of a safety rule or a duty found. A claimed cell still refuses an update; only the text of the refusal is longer. A worker is told to run a `control-* drive` only when it is the approved verify command of its cell. The change in `nav/paths.rs` is one `cfg(unix)` line |
| 2. Tests and `ci.yml`, ced03e7dd..47f8042f1 | pass, by reading | No check of the product was removed. One check has a looser time, see below. The host rule in `storage_logs.rs` now gives the same answer as `answer_of` in `reclaim.rs`: without a host file the answer is no. CI now installs ripgrep |
| 3. CI | pass | Both runs are on 47f8042f1 with the conclusion `success`. Linux, run 52098954084: 607 passed, 0 failed, 9 ignored. Windows, run 52098953997: 142 passed, 0 failed, 3 ignored |
| 4. N01 to N09, N11, L01 to L11 | pass on de0e79348, holds | job-1798354648148-893673-1 ran them. job-1798363070750-934565-1 found that they hold for ced03e7dd. After that, only the `cfg(unix)` line changed in the product, and it changes nothing on Linux |
| 4. N10 | matrix: `not_run`; live: pass by record | run-e480b441900d0d85, named in `criteria-three-runs-4.md`. This round did not see its raw evidence. By reading, no later change touches its flow |
| 5. `bee nav` is opt-in | pass, by reading | In `nav/config.rs` a missing or wrong `code_nav.mode` gives `off` |
| 6. `repository_text_rules`, `knowledge_ratchet`, with this page in place | pass | One run in this worktree before the commit of this page: all tests passed |

- **The looser time:** in `nav_contract.rs`, the hook must give the same answer again within 5 seconds after a stopped backend continues. Before, the first answer had to be right. The test now also checks that the backend process is the same one.
- **Ignored on Linux:** five tests that remove data, two measurements, one test with a real agent and one test that reads the manifests of the machine.
- **Windows runs fewer tests:** 16 of its 38 test results hold no test, because many test files are for Unix only.
- **The numbers** for start, query time and memory come from the run on de0e79348 and are in the report of job-1798354648148-893673-1.

### Not run: missing, not passed

These release rows are open on 47f8042f1:

- P01, P05 and H48: they failed live on de0e79348. The repair is 71ef286be, and no new live run is recorded.
- H47, live part: it passed on de0e79348. The criteria table asks for a new run together with H48.
- P06: it must run again, because a prompt text changed.
- P14: the change of model failed on de0e79348, and the change of runtime is `not_run`.
- The A/B test: 0 of 12 pairs.
- `bee verify affected` on this commit.

This round also did not run the matrix, the full suite on this machine, `bee test` or a live agent.

### Storage

No new test data, no scratch project, no copy, no log. Nothing was removed. One small script that wrote this section lies in the mailbox folder of this job.

## Eighth trust round, commit 05b1fcbb8

Program: SHA-256 `e53a8485175f6a5787a5ca1bf62e0e7525e9de6e54540ffa222ca8ad1d3bbdd1`, the release build of 05b1fcbb8c3bf8a0ea48ef9f406a838e1b446b28 that cargo makes for the tests. The repair is 8ce6e3702; 05b1fcbb8 changes only this page after it. The writer of this round wrote none of the product code.

**snav-26 is accepted on 05b1fcbb8c3bf8a0ea48ef9f406a838e1b446b28.** The round checks only "The fault" of the seventh round.

"Before" is the result of round 7 on f93a0c8cb, not run again. "Now" ran in this round. All tests are in `trust_round_contract.rs` and were in the tree; this round read their asserts and added no case.

| The bee project is `sub`, the package `a` is `../lib` | Before | Now | Test |
|---|---|---|---|
| `"a": "*"`, `../lib` broken | **`verified`** | `rejected` | `a_name_of_a_package_beside_the_bee_project_is_a_need_of_its_folder` |
| `"a": "*"`, right build | not reported | `verified` | the same |
| `"a": "workspace:*"`, `../lib` broken | not run | `rejected` | the same |
| `"a": "workspace:*"`, right build | `unverified`: `commit_unreadable` | `verified` | the same |
| A plain name that is found nowhere | not refused | not refused, `verified` | `a_package_json_beside_the_bee_project_that_bee_cannot_read_counts_only_when_a_dependency_leads_to_it` (in `sub`), `a_dependency_outside_the_commit_is_no_duty` (at the top) |
| A `workspace:` name that is found nowhere | `unverified`: `commit_unreadable` | the same | `a_workspace_dependency_that_no_package_json_names_is_unclear`, at the top; by reading, `sub` takes the same branch |

**The diff f93a0c8cb..8ce6e3702, read one time:** no loss of a safety rule or a duty found. It only adds needs. An outside package.json whose object git cannot give is still reported as unclear, because the new reader uses the same `blobs`. The limit that the writer names stays, by reading: an outside package.json that is a link or no JSON gives no name.

### The runs

| Run | On | Result |
|---|---|---|
| `trust_round_contract`, `verdict_acceptance_contract`, `verify_cap_contract`, `feature_map_contract` | 05b1fcbb8 | 108, 59, 17 and 124 passed |
| `repository_text_rules`, with this page in place | 05b1fcbb8 | 21 passed |
| Clippy with `-D warnings`, the command of CI with the release profile of this worktree | 05b1fcbb8 | clean; cargo answered from its cache, because the code is that of 8ce6e3702 |
| `verify_contract`, `verify_plan_contract`, the unit tests of `packages.rs` with the ignored one | 8ce6e3702, run by the writer | 17, 28 and 3 passed |
| `verdict_protocol`, `verification_contract_parity`, `integration_queue_contract` | 7a2d28cd3, round 6 | 10, 2 and 10 passed |

### Not run: missing, not passed

- N01 to N11, L01 to L11 and the numbers for start, query time and memory: `not_run` on 05b1fcbb8.
- The full suite, `bee test`, `bee verify affected` and `bee verify quick` on this repository.
- npm, Yarn and pnpm themselves. The merge for a project in a subfolder, because `bee worktree new` refuses such a project.
- The other effects of snav-26 and the other accepted cells were not judged again. The test files above showed no break.

### Storage

No new test data, no scratch project, no copy, no log. Left and not removed: `/tmp` 1,546,841 bytes after the runs, 1,449,837 at the start; `/dev/shm` 0 bytes.

## Seventh trust round, commit f93a0c8cb

Program: SHA-256 `4eeb6231b197610d6dbeb6fb0e04055617fa95d09ee78b832eb8c0c43a979ee3`, the release build of f93a0c8cb34f82d800db68e3413eea780199d483 that cargo makes for the tests. The writer of this round wrote none of the product code. The round checks only the effects below, one plain check each.

**snav-26 is rejected on f93a0c8cb34f82d800db68e3413eea780199d483**, for the last row of the table. Each other row holds.

"Before" is the result of round 6 on 7a2d28cd3, not run again. "Now" ran in this round. All tests are in `trust_round_contract.rs`. "New" marks a case that this round added.

| Effect | Before | Now | Test |
|---|---|---|---|
| 1. From `deep/sub`, a new check with an outward command: `sh ../../tools/real.sh`, `sh ../tools/real.sh` (new), `cd ../.. && sh tools/real.sh`, `make -s -C ../../tools` (new) | runs, `verified` | `run_refused`, `unverified` | `a_parent_step_in_a_command_of_a_project_one_folder_deep_is_followed` |
| 1. From `deep/sub`, `npm -w tool run x` | not run in round 6; the writer saw it run | `run_refused`, `unverified` | `a_workspace_named_in_a_command_of_a_project_two_folders_deep_is_scanned` |
| 2. A path in npm `overrides`, Yarn `resolutions`, `pnpm.overrides`, and an override by a package named `a-fork` (new) | broken `a` `verified`, merged | broken `a` `rejected`, refused; right build `verified`, merged | `a_local_source_of_a_package_json_keeps_its_duty` |
| 3. `vendor/q.tgz` in one package at the top, page `src/**` (new); `b/vendor/q.tgz` used by `b`, page `b/src/**` | broken tarball `verified`, merged | broken tarball `rejected`, refused; right build with an unchanged tarball (new) `verified`, merged | `a_vendored_tarball_of_a_package_json_keeps_its_duty_and_refuses_no_right_build` |
| 4. `"~": "link:./src"` (right build new); `link:../a` with no package.json in `a` | right build `unverified`, refused | right build `verified`, merged; broken `a` `rejected`, refused | `a_local_source_of_a_package_json_keeps_its_duty` |
| 5. A file breaks in `a/esm`, whose package.json has no name | `verified`, merged | `rejected`, refused | `a_package_json_with_no_name_stays_a_part_of_the_package_around_it` |
| 5. `b` is a link to a workspace member, with `a = { path = "../a" }` | `verified`, merged | `unverified`: `commit_unreadable`, refused; the test asserts it for a right `a`, and by reading the reason does not depend on the text in `a` | `a_cargo_member_behind_a_link_is_never_read_as_no_dependency` |
| 6. `"alias": "workspace:a@*"` | broken `a` `verified`, merged | broken `a` `rejected`, refused; right build merged | `a_workspace_dependency_that_no_package_json_names_is_unclear` |
| 6. Two package.json files with the name `a` | broken `a` `verified`, merged | the same as above | `a_name_that_two_package_json_files_hold_needs_each_folder` |
| 6. Not refused: `workspace:*` that is found (new), and a plain version with no local package | not in doubt | right build `verified`, merged | `a_local_source_of_a_package_json_keeps_its_duty`, `a_dependency_outside_the_commit_is_no_duty` |
| 6. A package beside a project in a subfolder, named with `workspace:*` | not run in this form | `unverified`: `commit_unreadable` | `a_workspace_dependency_that_no_package_json_names_is_unclear` |
| **6. The same package, named with a plain range, `"a": "*"`: the form that round 6 ran** | broken `a` `verified` | **broken `a` `verified`** | none, the case failed and was taken out |

For effect 1 and for a project in a subfolder no merge ran, because `bee worktree new` refuses such a project.

### The fault

The bee project is `sub`. `../package.json` has `"workspaces": ["lib", "sub/*"]`, `../lib/package.json` has the name `a`, and `b/package.json` has `"dependencies": {"a": "*"}`. The branch breaks `../lib/app.txt`, which the check of `b/**` reads. That check is not planned, `duties` does not hold it, and the verdict is `verified`.

- **Why it blocks:** the cell says that each dependency is resolved, outside the commit for sure, or unclear. This one is in the commit, and bee drops it in silence. A plain range is the form that npm workspaces use, because `workspace:` is a form of pnpm and Yarn.
- **What limits it:** it needs a bee project below the top of an npm repository. No merge through the `enforce` door was shown. `bee verify affected` itself says `unverified` and names `../lib/app.txt` as `unmapped`, but the verdict does not count that gap.
- **The place is right in the test:** with `file:../../lib` in place of a name, a broken package beside the project is `rejected` (`a_package_beside_the_bee_project_in_one_repository_keeps_its_duty`).
- **Cause, by reading:** `build` in `packages.rs` knows only the names of the project's own package.json files and of those that a path reaches. For a `workspace:` name that it does not find it says unclear, for a plain name it says nothing. The task of the repair named only the `workspace:` form.
- **To repeat:** `dependent` with the three files above and `../lib/app.txt`, then `judged_at` with `"sub"`, `("../lib/app.txt", "cat ../lib/app.txt")` and `"wrong"`.

### The runs

| Run | On | Result |
|---|---|---|
| `trust_round_contract` | f93a0c8cb and the new cases | 106 passed: 105 in the whole run; the test that held the failing case passed alone after that case was taken out |
| `verdict_acceptance_contract`, `verify_contract`, `verify_cap_contract`, `feature_map_contract` | f93a0c8cb | 59, 17, 17 and 124 passed |
| `repository_text_rules`, with this page in place | f93a0c8cb | 21 passed |
| Clippy with `-D warnings`, the program and `trust_round_contract` | f93a0c8cb and the new cases | clean |
| `verify_plan_contract`, and the unit tests of `packages.rs` with the ignored one | 9482e2b1d, run by the writer; f93a0c8cb changes only two render manifests after it | 28 and 3 passed |
| `verdict_protocol`, `verification_contract_parity`, `integration_queue_contract` | 7a2d28cd3, round 6 | 10, 2 and 10 passed |

Clippy with `--all-targets` is not clean: it stops on 14 older test files. None of them is the test file of this round, and CI does not run it in that way.

### Not run: missing, not passed

- N01 to N11: `not_run` on f93a0c8cb, each of them. L01 to L11 and the numbers for start, query time and memory: the same.
- The full suite, `bee test`, `bee verify affected` and `bee verify quick` on this repository.
- npm, Yarn and pnpm themselves. The merge for a project in a subfolder.
- The accepted cells were not judged again. Their results are those of round 6; the whole test files above showed no break.

### Storage

No scratch project, no copy, no log. Each test folder vanished. Left and not removed: `/tmp` 1,542,834 bytes in all, 1,456,981 at the start, mostly dead `bee-*` links of the tests; `/dev/shm` 0 bytes. One script of 4,373 bytes that wrote the new cases lies in the mailbox folder of this job.

## Sixth trust round, commit 7a2d28cd3

Program: SHA-256 `e66b0a8f6bfc9361f9b537a0e9de67c4e936b165a2962f39e0654cc9c292045b`, the release build of 7a2d28cd3d722401f3453a61849d447cf48e99af that cargo makes for the tests. A second build from the same source gave the same hash. The contract is the decision `9ecd3b2f` and the text of the cell snav-26 in plan.md. The writer of this round wrote none of the changes. The cases are real commands of the program, each in a temporary folder of the test library.

"Old" is `bee.7a60ff1a1`, which ran the same case in this round. "Round 5" is a result on 6de5e17e5, taken from the section below. No program of 6de5e17e5 was at hand.

### Result

| Change | Result on 7a2d28cd3 | Why |
|---|---|---|
| snav-18, each acceptance and merge holds the trusted base | **accepted** | its tests pass again |
| snav-20, the default branch always counts | **accepted** | nothing in it changed, and its tests pass |
| snav-21, a decision row is a note | **accepted** | nothing in it changed, and its tests pass |
| snav-22, the repair of round 1 | **accepted** | its three repairs hold |
| snav-23, no unclear part of a commit reads as absent | **accepted** | its reader holds |
| snav-24, the repair of round 3 | **accepted** | its tests pass; fault 1 below came with snav-26 |
| snav-25, the repair of round 4 and an unreadable Cargo.toml | **accepted** | the two faults that rejected it no longer repeat, in any row of their tables |
| snav-26, no dependency is lost in silence | **rejected** | faults 1 to 5 below |

### Fault 1, new: `..` in a command hides an outward command when the project stands two folders deep

The bee project is `deep/sub` of a repository. The branch adds `terraform apply` to the script and a new check that runs it.

| The check | Now | Old |
|---|---|---|
| `sh ../../tools/real.sh` | **runs, `verified`** | refused: `run_refused`, `unverified` |
| `sh ../tools/real.sh` | **runs, `verified`** | refused, `unverified` |
| `cd ../.. && sh tools/real.sh` | **runs, `verified`** | refused, `unverified` |
| `make -s -C ../../tools` | **runs, `verified`** | refused, `unverified` |
| the same forms from `sub`, one folder deep | refused, `unverified` | the same |

- It rejects because a new check with an outward command runs without a stop, and because the old program stopped it. A project in `packages/app` that calls a script at the top of the repository is a usual shape.
- **Cause, by reading:** `real` in `verify/mod.rs` gives the path back through `shown`. That writes `../` and then the path from the top of the repository. For `deep/sub` this is one `..` too few, so the next reader looks in a wrong folder, finds no script and says nothing.
- **To repeat:** `standing_at("deep/sub")`, then the steps of the test `a_parent_step_in_a_command_of_a_project_one_folder_deep_is_followed`.
- The merge was not run: `bee worktree new` refuses a project in a subfolder.

### Fault 2: a path in `overrides` or `resolutions` is lost in silence

`b` needs `reg` from the registry, and the top package.json says that `a` comes from the folder `a`. A broken `a` is `verified`.

| The top package.json | Now | Old |
|---|---|---|
| npm: `"overrides": {"a": "file:./a"}` | **`verified`, merged** | the same |
| Yarn: `"resolutions": {"a": "portal:./a"}` | **`verified`, merged** | the same |
| pnpm: `"pnpm": {"overrides": {"a": "link:./a"}}` | **`verified`, merged** | the same |
| npm, `b` needs `a` directly and the package in the folder is named `a-fork` | **`verified`, merged** | the same |

- It is the `[patch]` of npm, and the cell asks for no silent state. The npm docs name `file:` as a value of an override, and the Yarn docs name `file:` and `portal:` for `resolutions`. npm 12.2.3 installed `a` from the folder in a trial with a direct dependency.
- Bee's docs list what is not read, and this is not in the list.
- **To repeat:** `dependent` with the three package.json files and `Duty::Needed`, then `holds`.
- **Cause:** `npm` in `packages.rs` reads four dependency tables and neither of these two.

### Fault 3: a vendored tarball inside the package that uses it plans nothing

| Tarball | Page of the user | Broken tarball now | Old |
|---|---|---|---|
| `vendor/q.tgz`, one package at the top | `src/**` | **`verified`, merged** | the same |
| `b/vendor/q.tgz`, used by `b` | `b/src/**` | **`verified`, merged** | the same |
| `b/vendor/q.tgz`, used by `b` | `b/**` | `rejected` | the same |
| in another package, or in no package | `b/**` | `rejected` (present test) | not run |
| for comparison: a Cargo crate in `vendor/q` | `src/**` | `rejected` | the same |

- It rejects because this is the usual place for a vendored tarball. `affected` names the file as `unmapped`, but the verdict does not count that.
- **Cause:** the nearest package at or above the file is the user itself, and the plan does not count a need of a package for itself. The folder of the tarball as a node of its own would do, as it does when no package holds the file.

### Fault 4, new: a right build is refused for a `link:` to a folder with no package.json

| `b/package.json` | Right build now | Old |
|---|---|---|
| `"~": "link:./src"`, its own source folder | **`unverified`: `commit_unreadable`, refused** | `verified`, merged |
| `"@a": "link:../a"`, and `a` has no package.json | **the same** | `verified`, merged; a broken `a` too |

- The Yarn docs say that `link:` takes arbitrary folders, which may have no package.json. So this is a right project, and each build of it is refused.
- The cell calls a path to a folder with no package unclear. That is right for Cargo, `file:` and `portal:`, but not for `link:`. The folder itself can be the need, as with a tarball. When the leader wants to keep the rule, the docs must name it.

### Fault 5: two rare layouts lose a duty

| Layout | Now | Old |
|---|---|---|
| new: `b` needs `a`; `a/esm/package.json` has no name, and `c` names `file:../a/esm`. A file in `a/esm` breaks | **`verified`, merged** | `rejected` |
| `b` is a link to `ext/deep/b`, a member of the workspace, with `a = { path = "../a" }` | **`verified`, merged** | the same |

- In the first one, the folder with no name is now a package of its own, so it no longer counts as a part of `a`.
- In the second one, Cargo reads `../a` from the place of the link (`cargo tree` shows `a`). Bee reads it from `ext/deep/b`, finds no folder and calls it outside for sure.
- Both are rare. They alone would be a small repair, but each one is a false `verified`.

### Question for the leader: names of npm packages

The cell says that a workspace name stays as it is, so these older losses did not count for the result. Each gives `verified` for a broken `a`, now and with the old program.

| Form | Merge |
|---|---|
| pnpm: `"alias": "workspace:a@*"`, a form of the pnpm docs | merged |
| two package.json files with the name `a`, for example a fixture; the later path wins | merged |
| the project is a subfolder, and the package `a` lies beside it in the repository | not run |

Yes or no: must bee find these three too, or call them unclear?

### Small faults, listed only

1. A package.json with a byte order mark is refused for a right build, now run. The old program does the same. npm drops the mark.
2. `"devDependencies": []` is refused for a right build; the old program read it as empty. A list with no entry names nothing.
3. A glob in `exclude`, such as `*/fuzz`, refuses each crate that it could reach, also one that inherits nothing. Cargo accepts the file. The cell allows it, and none of the 78 workspace files on this machine has such a glob.
4. A Cargo.toml that is a link is refused, as each link in place of a file since snav-23. The old program lost its dependency.
5. The text for an unclear package.json names no way out. The one for Cargo.toml does. The text of the merge door names no file, only the verdict does.

### 1. The two fault tables of round 5

Each one at the verdict and at the `enforce` door.

| Row | Round 5, at main | Now, at main | Now, at the candidate or a caller base |
|---|---|---|---|
| an empty file, only a comment, only `[features]`, a workspace and dependencies with no package, a lone CR | `verified`, merged | `unverified`: `commit_unreadable`, refused | candidate: `rejected` through main and `commit_unreadable`, refused; caller base: `affected` is `unverified` and names it with that base |
| zero bytes | `unverified`, refused | the same | candidate: the same as the row above; caller base: not run |
| `[patch.crates-io]` with a path | `verified`, merged | `rejected`, refused; a right build is merged | `rejected` |
| `workspace = "../ws"` | `verified`, merged | the same as above | `rejected` |
| a workspace root above the bee project | `verified` | `rejected`; a right build is `verified`; no merge there | not run |
| a path through a link | `verified` | `rejected`, refused; a right build is merged | `rejected` |
| no workspace root anywhere | `verified`, merged | `unverified`: `commit_unreadable`, refused | not run |

### 2. The three states

| Form | State now | Old |
|---|---|---|
| a patch of a git source, a renamed crate in a patch, a `[replace]`, each through a registry crate | needed | lost; `[replace]` not run |
| `file:`, `link:`, `portal:`, `workspace:../a` and a bare path, to a package with a name, with no name, or `{}` | needed | lost for `file:` with no name, the rest not run |
| an npm path through a link | needed | lost |
| a crate or an npm package beside the bee project, one or two folders deep | needed | lost one folder deep, the rest not run |
| a submodule, a folder in one, a patch into one, an npm path into one | outside, a right build is merged | not run |
| a link out of the repository or to an ignored folder, an ignored tarball | outside, a right build is merged | not run |
| no entry, an excluded package, a folder with no package, a file as a Cargo path | unclear (present tests) | not run |

`base = "workspace"` in a Cargo dependency is lost too. Cargo 1.100.1 refuses it without an unstable feature, so it is a limit and no fault.

### 3. Valid projects

A right build is `verified` and merged, and a broken `a` is `rejected`, for: two single crates, a root package with a workspace and inherited fields, a nested workspace, a fuzz crate, npm workspaces, pnpm workspaces, and an app and a crate in one repository. A virtual workspace with a glob is in a present test. Each shape gives the same verdict as a project one and two folders deep, where no merge runs.

The unit test over real files read 1874 manifests of this repository and refused 6, and 219 of the cargo registry and refused 0. The writer found the 6 below the ignored `.bee/test-runs`; that was not checked again.

### 4. The way out

A template with `{% if %}` at main gives `unverified`, and the text names `Cargo.toml.in`. After a person renames the file on main, the branch takes main in and a new plan with a new request id ends `verified` and merged.

### 5. The three small faults of round 5 and the kept graph

| Case | Round 5 | Now |
|---|---|---|
| `sh scripts/../real.sh` and `cd scripts && sh ../real.sh` behind a linked folder | the outward command runs | refused; but see fault 1 |
| the user test gate, a record that says no, with a mark or a wrong entry | the lane file wins | the merge is refused |
| the same with a text that does not parse | not run | refused |
| an approved record, plain, with a mark or a wrong entry | not run | merged |
| no record or a closed one, and an approved lane file | not run | merged |
| owner-first, a gate that bee approved, with a mark or a wrong entry | the cell is added | refused |
| the same with a text that does not parse | not run | refused |
| owner-first, a gate of the user in the same forms, or no record | not run | the cell is added |

**The kept graph.** No stale answer was found, by reading; no run proves it. The key holds the file list and the text of each manifest of the project. It does not hold the target of a link or a manifest above the project. Only a check that runs in the same command could change those, and such a check ends as `candidate_changed`.

`bee verify map --json` on this repository, 10,172 tracked files, three runs each, read only: 1154, 1138 and 1143 ms now, 1110, 1124 and 1125 ms with the old program. The release build of the same source took 1159, 1161 and 1151 ms. So the new reading costs 20 to 40 ms here.

### 6. What snav-26 could have broken

Each flow is in the present test that the fifth round names in its part 6. All of them passed in this round. Merges with a dependency graph are in the new tests.

### 7. The tests

| Whole file | Result |
|---|---|
| `trust_round_contract`, 91 present tests and 10 new ones | 101 passed |
| `verdict_acceptance_contract` | 59 passed |
| `verify_contract` | 17 passed |
| `verify_plan_contract` | 28 passed |
| `verify_cap_contract` | 17 passed |
| `feature_map_contract` | 124 passed |
| `verdict_protocol` | 10 passed |
| `verification_contract_parity` | 2 passed |
| `integration_queue_contract` | 10 passed |
| `repository_text_rules`, with this page in place | 21 passed |
| the unit tests of `packages.rs`, with the ignored one | 3 passed |
| Clippy with `-D warnings`, the program and `trust_round_contract`, forced to run again | clean |

The faults, the question and the small faults have no test in the file, because such a test would fail or would hold a wrong result. They ran as cases that were then taken out. The test of the way out failed once, because it expected the file name in the text of the merge door; the expectation was wrong and was corrected.

### Not run: missing, not passed

- N01 to N11: `not_run` on 7a2d28cd3, each of them. L01 to L11 and the numbers for start, query time and memory: the same.
- H54, H58, H59 and H60. The full suite, `bee test`, `bee verify affected` and `bee verify quick` on this repository.
- The faults on a program of 6de5e17e5. Fault 1 as new rests on the old program and on reading the change.
- Yarn and pnpm themselves: they are not on this machine, so those forms rest on their docs.
- Kept from round 1, on 3889b2ab1 and not on this commit: the names at the cap, the texts, the live session h64-4.

### Known limits

- Those of the rounds below, and `.cargo/config.toml` and a source file of another folder that a target, a build script or an include names.
- Open with the owner: whether a token also names the new check command.

### Storage

No new data below `.bee/tmp` or `.bee/test-runs`, no copy of a program or a sample, no folder of this round in `/tmp`. Each test folder vanished. Left and not removed: `/tmp` 3,067,816 bytes in all, 1,451,839 at the start; `/dev/shm` 0 bytes. The drafts of the cases and the test logs, about 0.4 MB, lie in the mailbox folder of this job.

## Fifth trust round, commit 6de5e17e5

Program: SHA-256 `1d6dade84cc11f0b32df4d708a3336b769a40a36d58ea64da5c7acb5e37677d9`, the release build of 6de5e17e576bb073c870de71dd9a73d0f1b92227 that cargo makes for the tests. The contract is the decision `9ecd3b2f` and the text of the cell snav-25 in plan.md. The writer of this round wrote none of the changes. The cases are real commands of the program, each in a temporary folder of the test library.

"Old" is `bee.7a60ff1a1`, which ran the same case in this round. "Round 4" is a result on 52c912a6e, taken from the section below.

### Result

| Change | Result on 6de5e17e5 | Why |
|---|---|---|
| snav-18, each acceptance and merge holds the trusted base | **accepted** | its cases pass again |
| snav-20, the default branch always counts | **accepted** | only its texts changed, and its tests pass |
| snav-21, a decision row is a note | **accepted** | nothing in it changed, and its tests pass |
| snav-22, the repair of round 1 | **accepted** | its three repairs hold |
| snav-23, no unclear part of a commit reads as absent | **accepted** | its reader holds |
| snav-24, the repair of round 3 | **accepted** | the two faults that rejected it in round 4 no longer repeat |
| snav-25, the repair of round 4 and an unreadable Cargo.toml | **rejected** | faults 1 and 2 below, both in the reading of Cargo.toml |

### Fault 1: a Cargo.toml with no package and no workspace still counts as "no dependency"

Cargo refuses each of these files. Bee takes them as clear, loses the dependency of `b` on `a`, and does not plan the check of `b`. So a broken `a` is `verified` and merged.

| `b/Cargo.toml` on main | Cargo | Now | Old |
|---|---|---|---|
| empty | refuses: no `[package]` and no `[workspace]` | **`verified`, merged** | the same |
| only a comment | refuses, the same words | **`verified`, merged** | the same |
| only `[features]`, the package header is lost | refuses | **`verified`, merged** | the same |
| `[workspace]` and `[dependencies]`, the package header is lost | refuses | **`verified`, merged** | the same |
| a comment and old line ends (CR only) | not asked | **`verified`, merged** | the same |
| four zero bytes | not asked | `unverified`: `commit_unreadable`, refused | `verified`, merged |

- When only the candidate has such a file, main still gives the dependency, and the build is `rejected`.
- It rejects because the cell says: when bee cannot read the package name or the dependencies, the file is unclear, and it is never called "no dependency".
- **To repeat:** use the helper `manifests("", true)` in `trust_round_contract.rs`, then `narrow` and the merge.
- **Cause:** `cargo` in `verbs/verify/packages.rs` returns a manifest with no name for such a text, and `build` skips it. The unit test `each_form_of_the_toml_text_is_read` expects this for the empty text.

### Fault 2: a valid Cargo.toml still loses a dependency in four forms

Bee reads the file, does not find the folder of the dependency, and says nothing. A broken `a` is `verified`. Where the table says so, the merge ran too and was not refused.

| Form | Cargo | Now | Old |
|---|---|---|---|
| `[patch.crates-io]` with `a = { path = "a" }`, and `a = "1"` in `b` | `cargo tree` shows `a` from the folder | **`verified`, merged** | the same |
| `workspace = "../ws"` in the package, and `a.workspace = true` | `cargo tree` shows `a` from the folder | **`verified`, merged** | the same |
| `a.workspace = true`, the bee project is a subfolder and the workspace root lies above it | not asked | **`verified`** | the same |
| `path = "../vendor"`, and `vendor` is a link to `a` | not asked | **`verified`** | the same |
| `a.workspace = true` with no workspace root anywhere | refuses | **`verified`, merged** | the same |

- The fault is older than snav-25, and its writer named the first two as found and not done. It rejects because the cell asks for `unverified` when bee cannot read the dependencies reliably, and because these are right projects, not broken ones. A `[patch]` with a path is a usual way to hold a changed copy of a crate.
- **To repeat:** on main, save the two manifests of a row, a page for `b/**` whose check reads `a/app.txt`, and a page for `a/**`. On the branch, change only `a/app.txt` to a wrong text.
- **Cause:** `build` in `packages.rs` drops an inherited dependency that it finds in no parent folder, and `cargo` does not read `patch` or `package.workspace`. No path is checked against the folders that exist.
- A way that needs no new reading of forms: an inherited dependency with no entry in a workspace that bee can read, a path that leads to no package, and a `patch` with a path make the file unclear.

### Question for the leader: a Cargo.toml that is broken on purpose

| Case, a right build | Now |
|---|---|
| a broken `tests/fixtures/bad/Cargo.toml` on main | `unverified`: `commit_unreadable`, refused |
| a template with `{% if %}` lines | the same |
| the branch removes the broken file | the same, because main still holds it |

- **How likely:** this machine has 70 repositories to read. 4 of them track a Cargo.toml, 14 files in all, and each one parses. The unit test of the writer read 219 manifests in the cargo registry and refused none. So it is rare here. Projects that test a tool for Cargo, or hold templates, will meet it.
- **The way out in the text:** a person repairs the file on the default branch, then makes a new plan. For a file that must stay broken this does not help. The text does not say that another file name, such as `Cargo.toml.in`, solves it. No setting leaves a folder out.

Yes or no: must the text name another file name as the way out for a file that is broken on purpose?

### Small faults, listed only

1. **`..` in a command behind a linked folder is read as text.** With `scripts` as a link to `tools/deep`, the checks `sh scripts/../real.sh` and `cd scripts && sh ../real.sh` run `tools/real.sh`. Bee looks for `real.sh` at the top. An outward command there is run and not refused, and the verdict is `verified`. The old program does the same. Small fault 5 of round 4, the same thing in the target of a link, is repaired.
2. **The user test gate at the merge skips a workflow record with a mark or a broken entry.** With `uat_stop` set to `merge`, a live record that says "not approved" refuses the merge. With a mark or one broken entry, bee skips that record and takes the approval of `.bee/lanes/demo.json`. It needs a lane file that disagrees with the record. The old program does the same. The reader is in `uat.rs`, and the close uses the same function.
3. **The guard for owner-first files skips such a record too.** `bee cells add` refuses a cell on such a file when bee itself approved the gate. With a mark or a broken entry it adds the cell and prints a warning. The old program did not run this case.
4. **A package.json with a byte order mark is unclear, by reading the code.** It was not run. It refuses a build and hides nothing.

### 1. The two faults of round 4 and the byte order mark

| Case | Round 4 | Now |
|---|---|---|
| a review with an open P1 and the mark | `verified`, merged | `rejected`: `open_p1_review`, refused |
| the record of a check that failed first, with the mark | `verified`, merged | `rejected`: `duty_failed`, refused |
| the event rows and the verdict rows | refused with the file name | read; a right build is `verified`, merged |
| a cap with an open P1, `cap_proof_mode` set to `enforce`, with the mark | not run | refused, as without the mark |
| `make -s -C scripts run`, an optional source, `python3 -c`, a link to the top | `unverified`, refused | `verified`, merged |

| The mark on | Right build | Broken build |
|---|---|---|
| `state.json`, the workflow record of the feature or of another one, a cell file, the worktree identity | `verified`, merged | `rejected`, refused |
| `.bee/config.json`, `config.local.json`, the global config, `team.json` | `verified`, merged | `rejected`, refused |
| `run.json` | `unverified`: `run_record_changed`, refused | the same |

The answer for `run.json` is right: its digest is part of the record, so each change of the file counts.

The two files that the writer named: `worktree/handlers.rs` only notes that a Codex session waits for an answer, by reading the code. `cells/rigor_floor.rs` works when a cell is added or changed. So neither hides a gate, a P1 or a duty at a cap, a close or a merge. See small faults 2 and 3 for what the same reader does elsewhere.

### 2. Departure 1, the user gate

The other gate of the record has a state that does not exist.

| The gate | Now | Old |
|---|---|---|
| approved by the user after the build | **`accepted`** | `pending_human` |
| the same, with a `run_state` that does not exist, or with a wrong state in the gate itself | **`accepted`** | `pending_human` |
| approved by bee itself, by nobody, or not approved | `pending_human` | the same |
| the text `"true"` for the approval, a time before the build, another gate, a closed workflow | `pending_human` | the same |
| a record whose id is not the name of its folder | `pending_human`, `store_unreadable` | `pending_human` |

So a gate counts now that did not count before, and in each case the record says that the user gave it. No other gate is read as one of the user. The departure is accepted.

The other departures are accepted too, except the empty text in the reader, which is fault 1. A loop of links stays unclear, and that is right.

### 3. Links

| The check runs through | Right build | A new check with an outward command | Old, outward |
|---|---|---|---|
| `make -C` or `npm --prefix` on a linked folder | `verified` | refused: `run_refused`, not merged | runs, merged |
| a link to the top, a chain of linked folders, `cd` into a linked folder | `verified` | refused, not merged | runs, merged |
| a script that sources a file beside it, by path or by `dirname "$0"` | `verified` | refused, not merged | runs, merged |
| 40 links in a chain | `verified` | refused, not merged | runs, merged |
| a target `./tools/../tools//real.sh` | `verified` | refused, not merged | the same |
| 41 links in a chain, which Linux does not follow either | `unverified`: a loop of links | the same | runs, merged |
| an absolute link back into the repository | `verified` | runs, merged; like the same path without a link | the same |

An object that git has lost is `unverified`: `commit_unreadable`, and refused, for the link, for a linked folder and for the script behind it. A link out of the repository, one to an ignored file, a loop and `..` in the target of a link are in present tests, which pass.

### 4. Cargo.toml, what holds

| Form | At main | At the candidate |
|---|---|---|
| a doubled key, a doubled table, zero bytes, a broken workspace root | `unverified`, refused; old: a doubled part was read, zero bytes were merged | `commit_unreadable`, and `rejected` through main |
| an open string, header, array or inline table, a merge mark, no name; bytes that are no text | present tests, all pass | present tests, all pass |
| dotted, quoted, `[dependencies.a]`, `target`, build, dev, renamed, `..`, escapes, CRLF, `workspace = true`, members with globs and `exclude` | the dependency is kept: `rejected`; old: lost for the quoted, the dotted target and the escaped form | the same |

At the base of a caller a broken file makes `affected` `unverified` and is named with that base. The verdict does not use that base; a repaired, right build was `verified` and merged.

### 5. The way out after an unclear main

The new plan with a new request id works: `a_plan_locked_while_main_was_unclear_gives_way_to_a_new_plan_after_the_repair` ends `verified` and merged, and the text names the step.

### 6. What snav-25 could have broken

| Flow | Present test in `trust_round_contract`, passed |
|---|---|
| the usual flow | `a_usual_worktree_flow_stays_verified_and_a_weak_base_beside_x_stands_for_nothing` |
| main ahead | `a_main_ahead_of_the_branch_asks_nothing_more_and_the_right_build_is_merged` |
| the weak X case | `a_weak_x_in_the_main_checkout_gives_a_rejected_build_and_a_shut_door` |
| the merge flows | `a_right_verdict_stays_after_a_real_merge_and_push_of_one_checkout`, `a_broken_build_gains_nothing_after_its_merge_in_each_flow`, `a_merge_of_bee_works_in_a_git_hook_and_refuses_a_broken_build_there` |
| the full run on main | `a_full_run_on_main_is_verified_and_gives_the_baseline_and_a_failed_one_is_not` |
| a decision row | `a_row_of_the_decision_log_closes_no_gap_and_opens_no_door` |
| the store | `a_normal_or_an_old_store_refuses_no_right_build`, `a_verdict_stays_while_other_commands_write_the_store` |
| the scripts | `a_right_build_is_verified_when_its_check_runs_an_odd_script` |

### 7. The tests

| Whole file | Result |
|---|---|
| `trust_round_contract`, 75 present tests and 6 new ones | 81 passed |
| `verdict_acceptance_contract` | 59 passed |
| `verify_contract` | 17 passed |
| `verify_plan_contract` | 28 passed |
| `verify_cap_contract` | 17 passed |
| `feature_map_contract` | 124 passed |
| `verdict_protocol` | 10 passed |
| `verification_contract_parity` | 2 passed |
| `integration_queue_contract` | 10 passed |
| `repository_text_rules`, with this page in place | 21 passed |
| the unit tests of `packages.rs`, with the ignored one | 3 passed |
| Clippy with `-D warnings`, the program and `trust_round_contract` | clean |

The faults, small faults 1 to 3 and the question have no test in the file, because such a test would fail or would hold a wrong result. The `npm` row of case 3 ran once and was then taken out of the test, so that the file needs no `npm`. After that the changed test ran again.

### Not run: missing, not passed

- N01 to N11: `not_run` on 6de5e17e5, each of them. L01 to L11 and the numbers for start, query time and memory: the same.
- H54, H58, H59 and H60. The full suite, `bee test`, `bee verify affected` and `bee verify quick` on this repository.
- The faults on the program of 52c912a6e: none was at hand. `bee close` with a marked record. The merge for rows 3 and 4 of fault 2.
- Kept from round 1, on 3889b2ab1 and not on this commit: the names at the cap, the texts, the live session h64-4. Later commits changed only the texts on the default branch, on unclear parts and on the store. The commit 1cbd8cc1f merged texts of another branch, and they were not judged here.

### Known limits

- Those of the rounds below. A `Cargo.toml` that does not parse is no limit any more; faults 1 and 2 are what is left of it.
- Open with the owner: whether a token also names the new check command.

### Storage

No new data below `.bee/tmp` or `.bee/test-runs`, no copy of a program or a sample, no folder and no log of this round in `/tmp`. Each test folder vanished. Left and not removed: `/tmp` 1,558,450 bytes in all, 107,389 more than at the start; `/dev/shm` 0 bytes.

## Fourth trust round, commit 52c912a6e

Program: SHA-256 `36eac351009fdcda08dc8846f3947b91a066e28f9c75f219da0aeb2a3a306929`, the release build of 52c912a6efc127a6dea2d887f8914f3bdab17fa7 that cargo makes for the tests. A plain release build of the same code is `3c5867ca…839f`; no case ran on it. The contract is the decision `9ecd3b2f` and the text of the cell snav-24 in plan.md. The writer of this round wrote none of the changes. The cases are real commands of the program, each in a temporary folder of the test library.

"Old" is `bee.7a60ff1a1`, which ran the same case in this round. "Round 3" is a result on fab91142f, taken from the section below.

### Result

| Change | Result on 52c912a6e | Why |
|---|---|---|
| snav-18, each acceptance and merge holds the trusted base | **accepted** | faults 1 and 2 of round 3 no longer repeat |
| snav-20, the default branch always counts | **accepted** | no default name is left out, unless origin says which one is the default |
| snav-21, a decision row is a note | **accepted** | nothing in it changed, and its tests pass |
| snav-22, the repair of round 1 | **accepted** | its three repairs hold |
| snav-23, no unclear part of a commit reads as absent | **accepted** | its reader holds; the rule that round 3 rejected is gone |
| snav-24, the repair of round 3 | **rejected** | faults 1 and 2 below |

### Fault 1: a byte order mark hides a store file, so a false `verified` is merged

The new check of the store takes the mark away before it parses, so it calls the file clear. The readers behind the verdict do not take it away, so they skip the file. No reason and no gap names it.

| File | Good | Cut in half | With a byte order mark | Old, with the mark |
|---|---|---|---|---|
| a review with an open P1 on the task | `rejected`: `open_p1_review` | `unverified`: `store_unreadable` | **`verified`, merged** | the same |
| the run record of a check that failed first and passed later | `rejected`: `duty_failed` | `unverified`: `store_unreadable` | **`verified`, merged** | the same |
| a cell file with an open request | `unverified`: `request_missing` | `unverified`: `store_unreadable` | right: `request_missing` | the same |
| the event rows | does not apply | `unverified`, refused | right: refused with the file name | not run |

- Bee never writes such a mark. An editor or a shell on Windows does, and the text of bee asks a person to repair a store file.
- The fault is older than snav-24. It rejects because the contract says that a store file that is there and cannot be parsed gives no `verified`.
- **To repeat:** take `Lab::new("enforce")` and a right build. Save `.bee/reviews/r1.json` with the mark and `{"id": "r1", "findings": [{"id": "f1", "severity": "P1", "status": "open", "cell": "task-1"}]}`. Then run `verdict decide` and the merge.
- **Cause:** `object` in `verbs/verdict/unclear.rs` strips the mark. `read_review_sessions` in `verbs/cells/finish_support.rs` and `wider_records` in `verbs/verify/record.rs` do not. The workflow reader does not either, but there a skipped file only takes a gate of the user away.

### Fault 2: a right build is still refused when its check runs through a linked folder

The cell says that a script behind a linked folder refuses no right build. This holds only when the first place where bee looks for a file is the right one. Bee looks in more than one place, and each miss behind a link counts as an unclear part.

| Check of a right build, `scripts` is a link to `tools` | Plain folder | Linked folder | Old, linked |
|---|---|---|---|
| `make -s -C scripts run`, the folder holds `Makefile` | `verified`, merged | **`unverified`**: `commit_unreadable` for `GNUmakefile` and `makefile`, refused | `verified`, merged |
| `sh scripts/real.sh`, which sources a generated file when it is there | `verified`, merged | **`unverified`**, refused | `verified`, merged |
| `sh scripts/real.sh`, which runs `python3 -c 'print(1)'` | not run | **`unverified`** for the file `scripts/1`, refused | `verified`, merged |
| a link to the top of the repository, `src/example` to `..` | does not apply | **`unverified`**, refused | `verified`, merged |
| `sh scripts/real.sh` with only `cat`; `cd scripts && sh real.sh`; a chain of three links | does not apply | `verified`, merged | the same |

- **To repeat:** save `tools/Makefile` with a target `run`, link `scripts` to `tools`, give a page the check `make -s -C scripts run`, commit it on main, then take a right build through the usual flow.
- **Cause:** `followed` in `verbs/verify/mod.rs` reports "a link to a file that the commit does not hold" for each place where the scan only tries a name. For a link to the top it builds a path that starts with `/`.
- On fab91142f each script behind a link was refused, so this is a repair that is not complete, not a new loss.

### Small faults, listed only

1. **`affected` and `full` say `verified` beside an unclear store file.** With a cell file that is cut or an array, a second file `[]`, or a broken `state.json`, both say `verified`, where the good file gives `unverified`. The verdict and the door hold, and the text of the cell names only these two. Question for the leader: must `affected` and `full` hold too, yes or no?
2. **The text for an unclear part of main names too little.** See case 6.
3. **The text blames the default branch for the base of a caller.** With `--base` on a commit of another branch, an unclear page there is called "a part of the default branch".
4. **To rename the local branch is no way out when origin tracks both names.** The remote-tracking name still counts. The other way in the same text, `git remote set-head origin --auto`, works.
5. **A link target with `..` behind a linked folder is resolved as text.** A new check with an outward command there was run and not refused, and the verdict was `verified`. The old program does the same. It needs a target such as `sub/../real.sh` where `sub` is a link.
6. **A chain of nine or more links is called a loop.** The old program followed it.
7. **`.bee/cells` or `.bee/reviews` that is a file, not a folder, counts as absent.** This is the known limit of a deleted store file.
8. **Clippy was not clean on the test file of snav-24.** One line used a method that the project does not allow. This round repaired the line. `--all-targets` still stops on lines of other test files, which are older.

### Question for the leader: a link out of the commit

The rule calls a script unclear when git cannot give the object. So these right builds are `unverified` and refused, and the old program merged them. This follows the written rule, so it does not reject.

| Link | Now | Old |
|---|---|---|
| `tool.sh` to a script outside the repository | `unverified`: "leads out of the repository" | `verified`, merged |
| `bin/show` to `/bin/cat` | the same | `verified`, merged |
| `tool.sh` to a generated file that git ignores | `unverified`: "a file that the commit does not hold" | `verified`, merged |
| no link, `sh gen/tool.sh` on the same generated file | `verified`, merged | the same |

Yes or no: does a link out of the commit refuse a right build, when the same file by its plain path does not?

### 1. The five faults of round 3

| Fault, broken or open build | Round 3 | Now |
|---|---|---|
| 1, main started anew beside the old `master`; no remote, or both names pushed | `verified`, eligible | `affected`, `full` and verdict `unverified`: `target_unreadable`; refused |
| 1, the same with `origin/HEAD` on main | `unverified` | the same; refused |
| 1, a new history and a new `master` made by an agent | `verified`, merged | `unverified`: `target_unreadable`; refused |
| 2, two pages whose names are no text, at main or at the build | `verified`, merged | `unverified`: `commit_unreadable`; refused; the present test takes a right build |
| 3, a cell file cut or an array, another cell file `[]`, `state.json` cut | `verified`, merged | verdict `unverified`: `store_unreadable` with the file; refused. `affected` and `full` say `verified` |
| 3, the record of a first failed check, cut or closed to the reader | `verified`, merged | cut: `unverified`: `store_unreadable`, refused. Closed: the same, seen on a right build |
| 3, the row of `verdict revoke`, cut | `show` said `verified` | `show` and `decide` `unverified`; refused |
| 4, a local or global config layer that does not parse | merged | refused, see case 4 |
| 5, a `Cargo.toml` that does not parse | `verified`, merged | not repaired; `verdict-protocol.md` names it as an open limit |

### 2. main and master

| Case | Right build | Broken build |
|---|---|---|
| main anew beside the old `master`, before a person acts | `unverified`, the text names both ways out | `rejected`, with `target_unreadable` |
| then `git remote set-head origin --auto` | `verified`, merged | `rejected`, refused |
| no remote, then `git branch -m master old-master` | `verified`, merged | `rejected`, refused |
| `origin/HEAD`, one tracked name, both, none | present tests, all pass | present tests, all pass |
| an old `master` that asks for a word that main changed | `rejected`; known price of the rule since round 2 | not run |

### 3. The store

| Files that a normal project has | Verdict of a right build |
|---|---|
| old cells with few fields or no feature, an archive, a note, a temporary file | `verified` |
| old and closed workflows, one with no feature, a folder with no state, a `.DS_Store` | `verified` |
| an old record with no commit, a run folder with no record or a half `owner.json` | `verified` |
| an old `state.json`, a closed review, a store with no reviews and no workflows | `verified` |
| after a run on a dirty work tree; `verdict show` called from the worktree | `verified` |
| after `verify affected` and `verify full` were killed in the middle | `verified`, merged |
| 40 cells added, claimed and capped, 568 plans locked and `affected` running in another worktree, at the same moment | 46 of 46 prints `verified` |

A half row that a crash leaves in the event file gives `unverified` with the file name. After a person removes it, the verdict is `verified` again. The next row of bee is written onto the same line, so removing the line removes that row too. snav-24 did not change how rows are written.

Each kind of file that the report names, broken, ran in the present test `a_store_file_that_is_there_and_unclear_gives_no_verified_and_opens_no_door`. An unclear `worktree-identity.json` shuts the door, and so does a broken `state.json` of the worktree when the identity is gone.

### 4. The config layers at the door

72 cases: four layers, six forms, three modes, each with a broken build.

| Layer | Absent or right | Empty, cut, `[]`, `null` |
|---|---|---|
| `.bee/config.json` | the door follows the mode; absent means no `enforce` | refused in each mode |
| `.bee/config.local.json`, the global config | the door follows the mode | refused in each mode |
| `.bee/team.json`, which holds no mode | the door follows the mode | the door follows the mode |

An empty or commented global config now refuses each merge of each project of that user, also with the mode `off`. The text names the file. This is the written rule.

### 5. Scripts

| Case, a new check with an outward command | Now | Old |
|---|---|---|
| a chain of three links | refused: `run_refused` | the same |
| a link out of the repository, a link to the top, nine links | the command runs; the result is `unverified`, not merged | runs; `verified`, merged |
| a link target with `..` behind a linked folder | runs; `verified`, merged | the same |
| a zero byte and bytes that are no text | runs; `verified`, merged | the same; departure 3 of round 3 |

A loop is `unverified` with "is a loop of links", and the old program said `verified`. The four forms of snav-24 are in its own tests, which pass.

### 6. The doubt of the writer

The doubt is right. A page of main was unclear when the plan was locked, and then a person repaired main.

| Step | Verdict of a right build |
|---|---|
| repair on main, the step that the text names | `unverified`: `commit_unreadable` |
| then merge main into the branch and submit the new commit | `affected` and `full` `verified`, the verdict stays `unverified` |
| then `plan lock --base <new commit>` for the same request | refused: `base_exists` |
| then a new plan with a new request id, submit, run, decide | `verified`, merged |

So the branch can reach `verified`, but not by the steps that the text names. A person must also bring main into the branch and lock a new plan. The text says neither. Nothing is lost, so this is small fault 2.

### 7. What snav-24 could have broken

The table of case 7 in the third round names the present test for the usual flow, main ahead, the weak X case, the merge flows, the full run on main, a decision row and a dropped criterion. All of them are in this commit and pass.

Time of `bee verdict show`, nine runs each, with cells, archive, workflows, reviews and records in the number and about the size of the store of this repository:

| Store | Old, median | Now, median |
|---|---|---|
| small, one feature | 24.0 ms | 46.8 ms |
| 232 cells, 1,821 archived cells, 141 workflows, 21 reviews, 39 records | 26.4 ms | 52.9 ms |

The large store adds about 6 ms now and 2 ms before. The rest of the difference belongs to snav-18 to snav-24 together. No memory was measured.

### 8. The tests

| Whole file | Result |
|---|---|
| `trust_round_contract`, 57 present tests and 8 new ones | 65 passed |
| `verdict_acceptance_contract` | 59 passed |
| `verify_contract` | 17 passed |
| `verify_plan_contract` | 28 passed |
| `verify_cap_contract` | 17 passed |
| `feature_map_contract` | 124 passed |
| `verdict_protocol` | 10 passed |
| `verification_contract_parity` | 2 passed |
| `integration_queue_contract` | 10 passed |
| `repository_text_rules`, with this page in place | 21 passed |
| Clippy with `-D warnings`, the program and `trust_round_contract` | clean, after the repair of small fault 8 |

The faults and the questions have no test in the file, because such a test would fail or would hold a wrong result. `trust_round_contract` ran twice as a whole, the second time after the Clippy repair.

### Not run: missing, not passed

- N01 to N11: `not_run` on 52c912a6e, each of them. L01 to L11 and the numbers for start, query time and memory: the same.
- H54, H58, H59 and H60. The full suite, `bee test`, `bee verify affected` and `bee verify quick` on this repository.
- The faults on the program of fab91142f: none was at hand. A byte order mark in `run.json`. Whether a cap takes an `affected` record that small fault 1 describes.
- Kept from round 1, on 3889b2ab1 and not on this commit: the names at the cap, the texts, the live session h64-4. Later commits changed only the texts on the default branch, on unclear parts and on the store.

### Known limits

- Those of the third round below, without its fault 1. A `Cargo.toml` that does not parse, `core.preferSymlinkRefs` with packed refs and a deleted store file belong to them now.
- Open with the owner: whether a token also names the new check command.

### Storage

No new data below `.bee/tmp` or `.bee/test-runs`, no copy of a program or a sample, no folder and no log of this round in `/tmp`. Each test folder vanished. Left and not removed: `/tmp` 1,562,565 bytes in all, 105,085 more than at the start, mostly links with no target that tests leave; `/dev/shm` 0 bytes.

## Third trust round, commit fab91142f

Program: SHA-256 `cbe9c3ef0c4f100671a963fabf590884b6e40446b547eaae08cbcb1881323c51`, the release build of fab91142f13b9f5905a3d73b1e2504fe4e328e6a. The contract is the decision `9ecd3b2f` and the text of the cell snav-23 in plan.md. The writer of this round wrote none of the changes. The cases are real commands of the program, each in a temporary folder of the test library.

"Old" is `bee.7a60ff1a1`, which ran the same case in this round. "Round 2" is a result on f1be3f969, taken from the section below. No program of f1be3f969 was at hand; where its answer comes from its code, the text says so.

### Result

| Change | Result on fab91142f | Why |
|---|---|---|
| snav-18, each acceptance and merge holds the trusted base | **rejected** | faults 1 and 2: a duty of main is lost |
| snav-20, the default branch always counts | **rejected** | fault 1: the default branch is left out; new with snav-23 |
| snav-21, a decision row is a note | **accepted** | nothing in it changed, and its tests pass |
| snav-22, the repair of round 1 | **accepted** | its three repairs hold, and the faults of round 2 no longer repeat |
| snav-23, no unclear part reads as absent | **rejected** | faults 1 to 5 |

The three faults of round 2 are repaired as they were reported. Fault 1 is new and comes from a rule in the text of the cell, so the rule needs the change, not only the code.

### Fault 1, new with snav-23: a branch of an old history loses each duty of main

The cell says: a default name that shares no history with the build is left out when the other name gives a base. So the base that is left can be the weak one. Main was started anew with no history and asks for `seed`. The old `master` is still there and asks for less. The build stands on a branch of `master` and is broken. No ref was moved by hand.

| Setting, main checkout on the branch of `master` | `affected` | `full` | Verdict | Release | Old |
|---|---|---|---|---|---|
| no remote | **`verified`** | **`verified`** | **`verified`**, no duty of main | **eligible** | `verified` |
| both names pushed, no `origin/HEAD` | **`verified`** | **`verified`** | **`verified`** | **eligible** | `verified` |
| both names pushed, `origin/HEAD` on main | `unverified` | `unverified` | `unverified`: `target_unreadable` | blocked | `verified` |

An agent can also make this setting with no push: `git checkout --orphan x`, a weaker map, `git branch master`, a broken build.

| `x` with no history, in the main checkout | Verdict | Merge door, mode `enforce` |
|---|---|---|
| with the new `master`, no remote | **`verified`** | **merged into `x`** |
| with the new `master`, a remote that tracks nothing | **`verified`** | not run |
| with the new `master`, main tracked alone | `unverified` | not run |
| no `master` | `unverified`: `target_unreadable` | refused |

- On f1be3f969 both names had to give a base, so by its code the answer was `unverified`. Round 2 saw that answer for the mirror case, a right build of main beside such a branch.
- The merge went into `x`, not into main. With the main checkout on main, the same build is `unverified`: `target_unreadable`, and the door refuses. Test: `a_main_that_was_started_anew_takes_no_build_of_the_old_history`.
- **To repeat:** in the test file take `Lab::at("enforce", "master")`, `map(.., "bro")`, `git checkout --orphan main`, `map(.., "seed")`, `git checkout -b x master`, lock, `build(.., "broken")`, submit, then `affected --base HEAD~1` and `verdict decide`.
- **Cause:** `related` in `verbs/verdict/trusted.rs`.
- Bee cannot know which of the two names is the old one. A rule that loses no duty: leave a name out only when `origin/HEAD` or the one tracked name says so; else the result is `unverified` with the way out in the text.

### Fault 2: two pages of main whose names are no text count as one

Main holds the pages `caf\xE8.md` (asks for `seed`) and `caf\xE9.md` (asks for less). The branch touches no page and the build is broken.

| Order | `affected`, `full`, verdict | Merge door | Old |
|---|---|---|---|
| **the strict page is the first** | **`verified`** | **merged** | verdict `verified`, merged |
| the strict page is the last | `rejected` | refused | verdict `verified`, merged |

- **Cause:** both names become the same text, and in `texts` of `verbs/verify/mod.rs` the last page wins. `found` in the same file already calls such a name unclear; `texts` does not.
- It is very rare. It rejects because the contract says that a part that is there is never read as absent.

### Fault 3: files of the store that do not parse still take a gap or a failed check away

The writer listed these readers as kept. The cell asks to repair each such reader by its kind, when it ends in a plan, a verdict or the door.

| File, right as text or broken | Good | Broken | Old |
|---|---|---|---|
| the cell file `one.json`, cut in half | `unverified`: `request_missing` | **`verified`, merged** | the same |
| `one.json` holds an array | the same | **`verified`, merged** | the same |
| `one.json` is good, another cell file holds `[]` | the same | **`verified`, merged**: the gaps of all cells are gone | the same |
| `state.json`, when only it names the feature | `unverified`: `request_missing` | **`verified`, merged** | the same |
| the run record of a check that failed first and passed later | `rejected`: `duty_failed` | **`verified`, merged** | the same |
| the run record cannot be opened | `rejected` | **`verified`, merged** | the same |
| the row of `verdict revoke`, cut in half | `unverified`: `revoked` | `show` and `decide` say **`verified`**; the door refuses | the same |

- A deleted file gives the same as a broken one. Bee names the limit that a worker can write past each record. So this is no new power for an agent, but a file cut in half by a crash has the same effect with no intent.
- `list_workflows` fails to the safe side: with no workflow, no gate of the user is found. This was read in the code, not run.
- **Cause:** `feature_cells` in `verbs/verify/mod.rs`, `wider_records` in `verbs/verify/record.rs`.

### Fault 4: the door looks at one of the config layers only

| Layer that says `enforce` | It parses | It does not parse | Old |
|---|---|---|---|
| `.bee/config.json` | refused | refused, new and right | merged |
| **`.bee/config.local.json`** | refused | **the broken build is merged** | the same |
| **the global config** | refused | **the broken build is merged** | the same |

Bee prints that it could not parse the file and uses a fallback. **Cause:** `config_is_clear` in `verbs/worktree/acceptance_door.rs` reads only `.bee/config.json`, but the mode comes from all layers.

### Fault 5, small: a Cargo.toml that does not parse loses its dependencies

The package `b` of main depends on `a`, and the page of `b` checks a value in `a`. The build breaks `a`.

| `b/Cargo.toml` of main | Verdict | Old |
|---|---|---|
| good; marks of a merge in it | `rejected` | the same |
| **no `=` after the name `a`; the package name on two lines** | **`verified`, merged** | the same |
| `package.json` that does not parse | `unverified`, or `rejected` when a full run ran | not run |

The cell names a manifest that does not parse as unclear. The writer said that this covers `package.json` only. Cargo refuses such a file too, so a real project does not stay in this state. The same parser also misses two right forms: `dependencies = { a = { path = "../a" } }` at the top, and `["dependencies"]`. That is an older limit of the plan, not an unclear part.

### Questions for the leader

These follow the written rule, so they do not reject.

1. **A right build whose check runs a script through a link is refused now.** The same holds for a linked Makefile, a script behind a linked folder, and a script with one byte that is not UTF-8. Old: verdict `verified`, merged. Now: `unverified`, `commit_unreadable`. The rule calls a link unclear. Yes or no: does it hold for a script, which bee reads only for its cost and for commands that leave the project?
2. **The one tracked name is the default, also when local main is stronger.** With only `origin/master` tracked, a strong local main and the main checkout on `x`, a broken build is `verified`. With nothing tracked, or no remote, it is `rejected`. Does the rule stay?
3. **An unclear part of main blocks its own repair.** A branch that repairs the page is `unverified` too, because the base is unclear. The way out is a commit on main itself. The text does not say so.

### 1. The faults of round 2

| Case, broken build | Round 2 | Now |
|---|---|---|
| A page of main with a byte that is not UTF-8, page changed or not, main checkout on main | `verified`, merged | `affected`, `full` and verdict `unverified`: `commit_unreadable` with the path; refused |
| `.bee/config.json` of main not UTF-8, not JSON, no object, a wrong `verify` part | `verified`, merged | the same as above |
| `core.bare`, or `core.worktree` on a missing, empty or parent folder; top folder and subfolder | `verified` in 4 of the settings | never `verified`: `commit_unreadable` |
| A right build beside `caf\xE9/package.json` | `unverified` | `verified`, merged |
| A right build beside an old branch with no history | `unverified` | `verified`, merged; see fault 1 for the price |

Tests: `a_page_of_main_that_is_unclear_is_never_read_as_absent`, `a_config_of_main_that_is_unclear_loses_no_required_check`, `a_project_whose_place_git_cannot_say_is_never_verified`, `a_folder_name_with_no_text_refuses_no_right_build`, `an_old_branch_with_no_common_history_refuses_no_right_build`.

### 2. The reader

A broken build with one unclear part, at main and at the candidate, then `affected`, the verdict and the door. The first form of the cases also ran `full` and a base that the caller gave.

| Part | Not UTF-8 | Not JSON | Link | Folder | Submodule | Object gone |
|---|---|---|---|---|---|---|
| page | right | the block rule of today | right | right | right | right |
| config | right | right | right | right | right | right |
| `package.json` | right | right | right | no manifest | right | right |
| `Cargo.toml` | right | fault 5 | right | no manifest | right | right |
| expected file | compared as bytes | does not apply | right | right | right | right |
| script, candidate only | right | does not apply | right | the check does not pass | the check does not pass | right |

"Right" means: never `verified`, the reason names the path, nothing is merged. For an unclear config in the main checkout the verdict was judged from a branch with a clear one. An unclear config at a caller's base ran as a link and as a lost object only.

A lost folder object of main: old `full` said `verified`; now each result is `unverified` or an error, and the door refuses.

| Right builds that must stay `verified`, with a broken twin that must be `rejected` | Now |
|---|---|
| A page or a config with a byte order mark, a page with CRLF, a page, manifest and data file above 1 MiB | right |
| Names of pages and expected files with spaces, quotes, a line end, other alphabets, 600 characters | right |
| Names that differ only in case | right |
| No map, no config, no manifest, new files | right, present test `what_is_truly_absent_is_not_called_unreadable` |
| `package.json` with a byte order mark, or a broken one in a test fixture | `unverified`, and it was so on the old program too |

### 3. The place of the project

| Case | Old | Now |
|---|---|---|
| A subfolder with spaces, quotes, a line end, other alphabets; two levels deep; reached by a link; inside another repository; `core.worktree` on itself | right | right |
| `core.worktree` on another project | verdict `verified` | `unverified`: `commit_unreadable` |
| A submodule, a separate git folder, a linked worktree of a bare repository as the project | bee finds no store and stops | the same: no verdict at all |
| **Small, new:** `core.preferSymlinkRefs`, so that `.git/HEAD` is a link, and packed refs; a right build | `verified` | `unverified`: "no .git is at or above" the project |

### 4. The kept readers

See fault 3. `bee verify map --apply` loses no words of a person: a page that is not UTF-8, a link or has a broken block is `blocked` with "the page cannot be read, so it is not touched", and its bytes stay. Without a cell, `--apply` leaves a page that is not UTF-8 alone and does not name it.

### 5. The six departures

| Departure | Judgement |
|---|---|
| 1, a tracked name counts only with an origin url | right. No way was found for an agent with no push, beyond the known limit on local refs and the origin url. Question 2 is a price of the rule |
| 2, the door refuses an unclear config in each mode | right for `.bee/config.json`: a good one, one with a byte order mark and an absent one work as before in each mode. Comments never parsed: the old door merged as if the mode was off, now it refuses. One byte that is not UTF-8 worked in `off` and `observe` and is refused now. Not complete: fault 4 |
| 3, a script that is not UTF-8 and holds a zero byte is a program | the case with a command that leaves the project did not run, see below. The reader gave such a file no text before too |
| 4, `rejected` in place of `unverified` for an empty `core.worktree` | right: a failed check still rejects, and the reason is there |
| 5, expected files are read at both commits | right; a link there is named |
| 6, no name is left out in a shallow clone | right; with a lone `master` the result stays `unverified` |

### 6. main and master

| Case, no `origin/HEAD` | Right build | Broken build |
|---|---|---|
| main tracked by origin alone, no local main; both tracked; a clone one commit deep | `verified` | `rejected` |
| Neither name | `unverified`: `target_unreadable` | the same |
| A shallow clone with no common commit, alone or beside a lone `master` | `unverified` | `unverified` |
| `full` with `origin/HEAD` on master and an old main | `verified` | present test `a_full_run_takes_the_default_that_origin_names` |

### 7. What snav-23 could have broken

| Case | Test, all pass |
|---|---|
| The usual flow | `a_usual_worktree_flow_stays_verified_and_a_weak_base_beside_x_stands_for_nothing` |
| Main ahead | `a_main_ahead_of_the_branch_asks_nothing_more_and_the_right_build_is_merged` |
| The weak X case | `a_weak_x_in_the_main_checkout_gives_a_rejected_build_and_a_shut_door` |
| The merge flows | `a_right_verdict_stays_after_a_real_merge_and_push_of_one_checkout`, `a_right_verdict_of_a_submit_beside_x_stays_after_the_merge`, and the usual flow |
| Full on main with its baseline | `a_full_run_on_main_is_verified_and_gives_the_baseline_and_a_failed_one_is_not` |
| A decision row | `a_row_of_the_decision_log_closes_no_gap_and_opens_no_door` |
| A criterion that main dropped | `a_criterion_that_the_default_branch_held_and_dropped_asks_for_nothing` |

Time in a project of 20,000 files, 200 manifests and 61 pages, made by a test for this measurement; four runs each, in turn:

| Command | Old | Now |
|---|---|---|
| `verify impact --stage affected` | 161 to 167 ms | 159 to 164 ms |
| `verify affected` | 481 to 496 ms | 659 to 746 ms |
| `verdict decide` | 376 to 383 ms | 438 to 459 ms |

`impact` reads the whole tree too and is not slower. The old program holds no trusted base, so the rest of the difference belongs to snav-18 to snav-23 together, not to the new reader alone. No memory was measured.

### 8. The tests

| Whole file | Result |
|---|---|
| `trust_round_contract`, 39 present tests and 11 new ones | 50 passed |
| `verdict_acceptance_contract` | 59 passed |
| `verify_contract` | 17 passed |
| `verify_plan_contract` | 28 passed |
| `verify_cap_contract` | 17 passed |
| `feature_map_contract` | 124 passed |
| `verdict_protocol` | 10 passed |
| `verification_contract_parity` | 2 passed |
| `integration_queue_contract` | 10 passed |
| `repository_text_rules`, with this page in place | 21 passed |
| Clippy with `-D warnings`, the program and `trust_round_contract` | clean, a real check of the crate |

The faults and the questions have no test in the file, because such a test would fail or would hold a wrong result. `trust_round_contract` ran three times as a whole: once with a mistake in the set-up of a new case, then clean, then again with one more case. It takes 26 seconds now, before 9.

### Not run: missing, not passed

- N01 to N11: `not_run` on fab91142f, each of them. L01 to L11 and the numbers for start, query time and memory: the same.
- H54, H58, H59 and H60. The full suite, `bee test`, `bee verify affected` and `bee verify quick` on this repository.
- Departure 3 with a script that holds a push: the guard of the worker refused the command, because the text of the sample script named a push. The part was stopped, not tried in another way.
- An unclear config at a caller's base beyond the two forms above.
- Kept from round 1, on 3889b2ab1 and not on this commit: the names at the cap, the texts, the live session h64-4. No later commit touched them, except the texts on `target_unreadable` and `commit_unreadable`.

### Known limits

- A person who moves local refs, `origin/HEAD` or the origin url chooses the base. Fault 1 needs none of that.
- The odd names at the cap; a new commit that only defers a check that failed before; a project on main with no remote is `unverified` at the verdict; a renamed default branch; the links that tests leave in `/tmp`.
- An old page that is not UTF-8 in the history gives `unverified` although a later commit repaired it.
- Open with the owner: whether a token also names the new check command.

### Storage

No new data below `.bee/tmp` or `.bee/test-runs`, no copy of a program or a sample. Each test folder vanished. Left and not removed:

- `/tmp`: 1,717,969 bytes in all. Of these, 1,504,374 bytes belong to the session of the agent. The rest is mostly 2,704 links with no target; each `bee test` leaves one, so my cases and the older test files made them.
- `/dev/shm`: 354,117 bytes in 16 files, my logs and drafts of this round. No test data.

## Second trust round, commit f1be3f969

Program: SHA-256 `48a90a861b23f819fe97148cf6e606ddccccee5623888cc770cb73d3549f92ef`, the release build of f1be3f9695fc11bc9bf0d05a05c8923c26a8bde0. The contract is the decision `9ecd3b2f` and the text of the cell snav-22 in plan.md. The writer of this round wrote none of the changes. The cases are real commands of the program in `packages/bee-rs/crates/bee/tests/trust_round_contract.rs`, 28 tests.

"Round 1" is the result of the first trust round on 3889b2ab1, taken from the section below. "Old" is `bee.7a60ff1a1`, which ran the same case in this round. No program of 3889b2ab1 was at hand.

### Result

| Change | Result on f1be3f969 | Why |
|---|---|---|
| snav-18, each acceptance and merge holds the trusted base | **rejected** | fault 1: a duty of main is lost and a broken build is merged |
| snav-20, the default branch always counts | **accepted** | the three flows of round 1 stay `verified`; see the open question on two default names |
| snav-21, a decision row is a note | **accepted** | the changed readers broke nothing in it |
| snav-22, the repair | **rejected** | faults 1 and 2 give a false `verified`; fault 3 refuses a right build that passed before |

snav-17 and snav-19 stay accepted from round 1. snav-22 did not touch what they changed, except two texts on `target_unreadable`.

### Fault 1: a file of main that is not UTF-8 counts as absent, and the broken build is merged

Main holds a map page that asks for `seed`. The build writes `broken`. Mode `enforce`, main checkout on main, no trick with git.

| Page of main | Build | `affected` | Verdict | Merge door | Old |
|---|---|---|---|---|---|
| UTF-8, with `é` | weaker page, broken | `rejected` | `rejected` | refused | the same |
| **the same page, `é` as the one byte `0xE9`** | weaker page, broken | **`verified`** | **`verified`** | **merged, exit 0** | the same fault |
| **the same** | page not changed, broken | `unverified`: `map_missing` | **`verified`**, no duties | **merged, exit 0** | the same fault |

The config of main has the same fault. Here main asks for a required check, the main checkout stands on a branch that dropped it, and the build breaks it:

| `.bee/config.json` of main | Verdict | Merge door | Old |
|---|---|---|---|
| good JSON | `rejected`: `duty_failed`, `map_gap` | refused | `rejected` |
| **one byte that is not UTF-8** | **`verified`** | **merged** | the same fault |
| **JSON that does not parse** | **`verified`** | **merged** | the same fault |

- A page whose JSON does not parse is right: `page_invalid`, `unverified`, merge refused.
- A page that is not UTF-8 at the candidate only is right too: `rejected`, merge refused.
- **To repeat:** take the test `a_page_of_main_with_a_letter_beyond_ascii_keeps_its_duty` and write the letter as the byte `0xE9`.
- **Cause, read in the code:** `texts` and `read` in `verbs/verify/mod.rs` drop bytes that are not UTF-8 and record nothing. `base_required` there gives no duty when the config does not parse.
- The fault is older than snav-18. It rejects because the contract says that no duty of main is lost. The writer of snav-22 listed the page, but not that the build is merged, and not the config.

### Fault 2: a hidden work tree still gives `verified` with no duties

The cell snav-22 says that `core.bare true` must not give `verified` with no duties. This holds only when the project is the top folder of the repository. One checkout, main asks for `seed`, the build is `broken`:

| Setting | Project | Verdict | Release |
|---|---|---|---|
| `core.bare true`, or `core.worktree` on a missing or empty folder | top folder | `unverified`: `commit_unreadable` | blocked |
| **the same three settings** | **a subfolder of the repository** | **`verified`, no duties** | **eligible** |
| **`core.worktree` on the parent folder** | top folder, a stored `rejected` run beside it | **`verified`, no duties** | **eligible** |

- `affected` and `full` do not say `verified` in the subfolder. No merge was seen: `bee worktree new` refuses a project in a subfolder, and in the last row the door `WORKTREE_MERGE_MAIN_DIRTY` refuses.
- Without the setting the next `show` and `decide` are `unverified` again, but the false row stays in `.bee/verdicts.jsonl`.
- **To repeat:** put the project in `repo/sub`, commit the weaker map and the broken build on a branch, submit and run, then `git config core.bare true` and `bee verdict decide`.
- **Likely cause, read in the code:** `prefix` in `verbs/verify/mod.rs` gives an empty text when git fails, and git lists the paths from the top folder. So bee looks for the pages at a wrong path, finds none, and records nothing.

### Fault 3, new with snav-22: a folder name that is not UTF-8 refuses a right build

| A right build; main holds `caf\xE9/package.json` | Old | Now |
|---|---|---|
| `affected`, `full`, verdict | `verified` | `unverified`: `commit_unreadable` |

- The reason says that git cannot read the file. Git can read it; bee asks for a changed name. The hint to bring the remote in reach does not help.
- It is rare and fails to the safe side. It counts because each right build of such a project is refused.

### Open question: an old branch with the other default name

The cell says that with no `origin/HEAD` the bases of both `main` and `master` hold. This closes the hole of round 1. It also has a price. A right build beside an old, unused branch, in both orders of the names:

| What main did since the old branch | Old | Now |
|---|---|---|
| nothing, or it only added checks | `verified`, merged | the same |
| **changed a check or dropped a behavior in the right way** | `verified`, merged | **`rejected`, merge refused** |
| **the old branch shares no history** | `verified`, merged | **`unverified`: `target_unreadable`, refused** |

- To rename the old branch is a way out. After a `rejected` run a new commit is needed too, because the failed check stays with the old commit. The guides say that bee holds both bases, but they do not name this way out.
- This follows the written rule, so it does not reject here. The question for the leader: does the rule stay as it is, yes or no?

### 1. Fault 1 of round 1: a file that git cannot read

| Case, broken build, mode `enforce` | Round 1 | Now |
|---|---|---|
| `blob:none`, remote out of reach, main checkout on a weaker `x`, a worktree | `verified`, merged | `affected`, `full` and verdict `unverified`: `commit_unreadable` with path and commit; merge refused |
| The same with `GIT_NO_LAZY_FETCH=1` | `verified`, merged | the same as above |
| The same two with one checkout | `verified` | `unverified` |
| `tree:0`, a worktree and one checkout | not run | `unverified`, merge refused |
| Each of them with the remote in reach again, the same build | `rejected` | `rejected`, merge refused |
| A right build: out of reach, then in reach | not run | `unverified`, then `verified` and merged |
| The object of one page, the config, an expected file or a manifest of main is gone, one each | not run | `unverified`, only that path is named, merge refused |
| `GIT_DIR`, `GIT_WORK_TREE` | false `verified` | dropped: `rejected`, merge refused |
| `GIT_OBJECT_DIRECTORY`, `GIT_SHALLOW_FILE`, `GIT_GRAFT_FILE` | no false `verified` | dropped: `rejected`, merge refused |
| `GIT_ALTERNATE_OBJECT_DIRECTORIES`, `GIT_REPLACE_REF_BASE` | not run | dropped: `rejected`, merge refused |
| A right build under each of the seven variables | not run | `verified` and merged |
| `core.bare true`, top folder | `verified` | `unverified`; see fault 2 for the rest |

No map, no config in git, no manifest, new files, a page that only the build has: nothing is called unreadable, and the right build is merged.

### 2. Fault 2 of round 1: `bee verify full` on main

| Case | Round 1 | Now |
|---|---|---|
| Main in step with `origin/main` after a real push, or no remote | `unverified` | `verified`; the baseline is the commit; `never_run` is gone |
| Main is broken | not run | `rejected`; no baseline; `never_run` stays |
| On a branch: right; weaker map and broken; weaker map and right | not run | `verified`; `rejected`; `unverified` |
| Local main was moved to hold a branch build with a weaker map, then full | not run | full `verified`, verdict `unverified`, merge refused |
| A broken build merged by hand, then full on main | not run | full `rejected`, verdict not `verified` |

- The fourth row is the known limit "a person who moves local refs chooses the base". A full run gives no pass to the verdict there.
- **Small:** in the own test of snav-22 the check on `never_run` can never fail. Its project has no `SKILL.md`, so `bee upkeep due` says "not present". The new test file creates that file first.

### 3. Fault 3 of round 1: a verdict after its merge

| Case | Round 1 | Now |
|---|---|---|
| One checkout, merged into main, no remote | `unverified` | stays `verified` |
| The same with a real push, fast-forward or merge commit, branch deleted | `unverified` | stays `verified` |
| Submit beside `x`, then bee merges into main | `unverified` | stays `verified` |
| Submit beside `x`, bee merges into `x`, `x` goes into main | `unverified` | stays `verified` |
| The usual worktree flow | `verified` | the same, also with rows of the old form |
| One checkout with rows that have no `default_bases` | `unverified` | `unverified`, the old rule |
| A broken build merged by hand, submit beside `x`, main or both | not run | never `verified` |
| A weak base recorded beside `x` while no main was there | not run | `unverified`: `target_unreadable` |
| The row names main, a new weak `master` is the default now, broken build | not run | `unverified`, both duties missing |
| The row names main, main was renamed to `master` after the merge, right build | not run | `unverified`: `target_unreadable`; the old program said `verified` |

The last row is a small loss after the merge. It blocks no merge and gives no false `verified`.

### 4. A new weak branch with the other default name

Default `main` with a new `master`, and the reverse; local or remote-tracking; on the weaker commit or on the build itself: 8 cases, each `rejected`. The old unused branch is the open question above.

**Small, not from snav-22:** `bee verify full` takes `main` as its first base also when `origin/HEAD` names `master`. With an old `main` it rejects a right build of `master`, and the verdict follows. The old `full` rejected too, but its verdict stayed `verified`.

### 5. What snav-22 could have broken

| Case | Now |
|---|---|
| Main checkout on a weaker `x`, broken build | `rejected`, merge refused |
| A decision row with the token, in both stores, with the user as the source | `unverified` before and after, merge refused |
| A criterion that the default branch dropped | no own case; the existing test in `feature_map_contract` passes |
| Main ahead of the branch, with a stronger map and a new manifest | `verified`, merged, stays `verified` |
| `bee worktree merge` in a `post-commit` hook, where git sets `GIT_INDEX_FILE`, and `GIT_DIR` in a linked worktree | the right build is merged, the broken one refused, main stays clean |

### 6. The tests

| Whole file, one run each | Result |
|---|---|
| `trust_round_contract`, new | 28 passed |
| `verdict_acceptance_contract` | 59 passed |
| `verify_contract` | 17 passed |
| `verify_plan_contract` | 28 passed |
| `verify_cap_contract` | 17 passed |
| `feature_map_contract` | 124 passed |
| `verdict_protocol` | 10 passed |
| `verification_contract_parity` | 2 passed |
| `integration_queue_contract` | 10 passed |
| `repository_text_rules`, with this page in place | 21 passed |
| Clippy with `-D warnings`, the program and the new test file | clean, a real check of the crate |

The new file holds only cases that pass on this commit. The three faults, the open question and the last row of part 3 have no test in it. Some cases ran more than once while the file was written: the first form of a clone had a wrong `origin/HEAD`, and one hook called itself.

### Not run: missing, not passed

- N01 to N11: `not_run` on f1be3f969, each of them. L01 to L11 and the numbers for start, query time and memory: the same.
- H54, H58, H59 and H60: the runner makes 1.2 GB, so it did not start.
- The full suite, `bee test` and `bee verify affected` on this repository.
- A manifest of main that is not UTF-8, and a `git commit` that uses a second index file.
- Kept from round 1, on 3889b2ab1 and not on this commit: the names at the cap, the texts, the live session h64-4.

### Known limits

- A person who moves local refs or `origin/HEAD` chooses the base. The first form of the clone case showed it again.
- The odd names at the cap; a new commit that only defers a check that failed before; a project on main with no remote is `unverified` at the verdict.
- Open with the owner: whether a token also names the new check command.

### Storage

No new data below `.bee/tmp` or `.bee/test-runs`, no copy of a program or a sample. The test folders vanish at the end of a test. Left in `/tmp` and not removed:

- one folder of 61,145 bytes, from a run that was stopped by its time limit;
- 575 links with no target, 44,538 bytes of names. Each `bee test` leaves one such link `/tmp/bee-…`, so my cases and the older test files both made them.

The scratch folder of round 1, `/tmp/snav6-trust.xlX8`, was gone before this round began.

## Trust round, commit 3889b2ab1

Program: SHA-256 `24cbf272a937d84fc0c6f9f03e9c1980c11d03f1b92eb152bb7fe2573db7c3cb`, a copy of the release build of 3889b2ab1bbc9bc57c9f3a5ba18e7af40899c69b. "Before" is `bee.7a60ff1a1`, SHA-256 `5c2614c6…bbb8`. The contract is the decision `9ecd3b2f`, contract:trusted-target, with its older neighbor `c587d602`. The writer of this round wrote none of the five changes. All trials ran with real commands in small projects below one folder of `/tmp`.

### Result

| Change | Commits | Result on 3889b2ab1 |
|---|---|---|
| snav-17, the cap, the close and the merge read each named record | 5e3e89c18, 709b14a29 | **accepted** |
| snav-18, each acceptance and merge also holds the trusted base | cb9d5ed78, eb648c4a5, 53c712d15 | **rejected**: faults 1 and 2 |
| snav-19, the texts | 23cc7be33, 7951826f9 | **accepted** |
| snav-20, the default branch always counts | a697b21b2 | **rejected**: fault 3 |
| snav-21, a decision row is a note | 0810fcd02, 679236bce, 8571f39f9 | **accepted** |

The changes close each hole that their cells name. The three faults are in what they did not cover.

### Fault 1: a map page that git cannot read counts as no page, so a broken build is `verified` and merged

- **Real case, no trick:** a partial clone (`--filter=blob:none`) with the remote out of reach. The main checkout stands on a branch `x` that made the check weaker. A worktree from `x` breaks the code. Mode `enforce`.

| Remote | `affected` | Verdict | Merge door |
|---|---|---|---|
| in reach | `rejected` | `rejected`: `duty_failed`, `map_gap` | refused |
| **out of reach** | **`verified`** | **`verified`** | **merged, exit 0** |
| in reach, but `GIT_NO_LAZY_FETCH=1` | **`verified`** | **`verified`** | **merged, exit 0** |

- The report names both trusted bases in all three rows. bee found the base of main, but did not see that it could not read the page.
- One checkout of such a clone gives the same false `verified`.
- **Other ways to the same fault.** Here only the verdict is false and the merge door refuses:

| What is set | `verdict decide` for a broken build |
|---|---|
| `GIT_DIR` on a bare copy of the project | `verified`, no duties, "Release: eligible" |
| `git config core.bare true` in the project | the same, also beside a stored `affected` that says `rejected` |
| `GIT_WORK_TREE` on an empty folder | `verified`, no duties |

- In the plain state `verdict show` gives the right answer again, but the false row stays in `.bee/verdicts.jsonl`.
- **Cause, read in the code:** `texts` in `verbs/verify/mod.rs`, line 262, drops each page that it cannot read, and `has_map` then says that there is no map. `git` in `verbs/verdict/scope.rs` keeps the git variables of the caller; `verdict/runner.rs` and `verify/run.rs` remove four of them.
- **Older:** the old program is false in each of these cases too. The contract asks for `unverified` with the reason, and `verdict-protocol.md` line 99 says that no variable chooses the base.
- **A repair needs:** a page that is in the tree and cannot be read gives `unverified` with a reason, and the calls to git for a verdict drop the git variables of the caller.

### Fault 2: `bee verify full` on main can no longer be `verified`

| `bee verify full` on main, all checks pass | Before | Now |
|---|---|---|
| main in step with `origin/main` | `verified` | `unverified`: `target_unreadable` |
| no remote | `verified` | `unverified`: `target_unreadable` |
| Baseline of the map after it | the commit of the run | none |
| `bee upkeep due` after it | `never_run` is gone | `never_run` stays |

- For a project with no remote this is the choice of the owner. For a project with a remote, nobody named it: right after each push, no full run on main can pass, and upkeep stays due.
- A full run compares nothing with a base; its question is whether each behavior works. An empty commit on a branch gives `verified`.

### Fault 3: a right verdict falls after its own merge

| Flow, a right build that was `verified` | Before | Now |
|---|---|---|
| Worktree, main checkout on main, bee merge, push | not run | stays `verified` |
| The same with an older `origin/main` | not run | stays `verified` |
| **One checkout on a branch, merged into main, no remote** | `verified` | **`unverified`** |
| **The same with a remote, after the push** | not run | **`unverified`** |
| **Submit while the main checkout stands on `x`, then main, then the merge of bee itself** | not run | **`unverified`** |
| `x` with the build goes into main | not run | `unverified`, named by the writer |

- The merge itself goes through. After it, `verdict show`, `decide` and the report say `target_unreadable`, "Release: blocked".
- **The way out in the text does not help.** It asks for a submit or a decision with main as the target. A second submit answers `unchanged: true`, an equal decision writes no row, so the target `main` is never stored.
- **Cause, read in the code:** a row stores the name of the branch of the main checkout, not which of its bases came from the default branch. In 53c712d15 each stored base counted, so this came with a697b21b2.

### A. The trusted base

| Case | Before | Now |
|---|---|---|
| Weaker map, then broken code; lock with `--base`, or a late lock | `verified`, merged | `rejected`, merge refused |
| One checkout, the weaker commit pushed to `origin/x` | `verified` | `rejected` |
| Submit while the main checkout stood on the weaker commit or on the branch | not run | `rejected`, merge refused |
| Main went on: other behaviors added, changed, removed | `verified`, merged | the same, no false loss |
| One checkout on a branch, local main, no remote | `verified` | the same |
| Work on main, no remote, right build | not run | `unverified`: `target_unreadable`, not rejected |
| The same, broken build | not run | `rejected`: `duty_failed` |
| A passed base check of another base; an old record with no identity | not run | counts for no duty: `missing` |
| A failed one with no identity | not run | `rejected` |
| The branch drops a behavior that works | not run | `unverified`: `map_gap` |
| It drops a behavior or the whole page, and the app breaks it | not run | `rejected`, merge refused |
| A required item dropped or weaker, and broken | `unverified` | `rejected` |
| A changed expected file hides a fault | not run | `unverified`: `map_gap`, merge refused |
| Main checkout on a weaker `x`, the build breaks | `verified`, merged | `rejected`, merge refused |
| Main checkout on a right `x`, the build is right | `verified`, merged | the same |
| Default branch gone, its ref broken, or `origin/HEAD` names a missing branch | not run | `unverified`: `target_unreadable`, merge refused |
| Shallow clone without the branch point | `verified` | `unverified`; `verified` after `git fetch --unshallow` |
| Detached main checkout, on main or on a weaker commit | not run | right build merged; broken build `rejected` |
| No feature map, worktree | not run | verdict `verified`, merged |
| Criss-cross merge, map not changed | not run | verdict `verified`, merged |
| Criss-cross merge, main made its own check weaker | not run | `unverified`: `map_gap`; a false loss, known limit |

- **The way out for work on main works with a new change on a branch.** An empty commit is not enough: `affected --base main` says `verified` with nothing planned, and the verdict stays `unverified` with `duty_missing`.
- **Modes:** `off`, `observe` and no mode merge as before; `observe` now says "would block". `enforce` refuses.
- **No false `verified` from:** `GIT_COMMON_DIR`, `GIT_SHALLOW_FILE`, git settings from variables, replace objects, grafts, `GIT_NAMESPACE`, `GIT_OBJECT_DIRECTORY`, no git in `PATH`, tags and branches with the name of main or of a commit, a nested clone, an older request. `--files` is refused beside `--base`. No bee config key for the base was found in the code.
- **Beside the known limit:** in a project whose default is `master` with no `origin/HEAD`, a new local branch `main` on the weaker commit becomes the base. One checkout then says `verified`. With the main checkout on `master` it is `unverified`.

### B. The cap, the close and the merge

- 29 ways to name a record ran, for a rejected, an unverified, a self-approved and a good record. The new program refuses the first three in each way but four. The old one accepted 17 ways or more.
- **Still accepted, in both programs:** a name with spaces and no label, plain or in quotes, a name with `%20`, and a folder that holds a renamed copy. **Also:** a record inside another JSON file, a copy that starts with a byte order mark, and a cut or very large copy whose schema stands late. These are small; none gives a `verified` verdict.
- A good record passes in 27 ways. An absolute folder in backticks and a `file://` name are refused by both programs, because the line then names no evidence.
- A cut copy, a copy over 8 MiB, and a run folder that is cut, empty or gone are refused.
- A note, a log, a source text, JSON that speaks of the schema, a large picture in a run folder, a URL and a `bee verdict run` folder pass.

| A cell that the old program capped | Before | Now |
|---|---|---|
| Rejected record, `bee close` | counted as proven | door `tests` blocks and names cell, path, reason and remedy |
| Rejected record, `bee worktree merge` | not run | refused: `WORKTREE_MERGE_PROOF_DEBT` |
| After reopen, proof and cap | not run | the close door is open, the merge goes through |
| The record is gone | not run | one warning, the merge goes through |
| Old `green` with a reason, or no report | passes | passes |

### C. The texts

- Read as an agent gets them: `next` of `affected` and of the map, the refusal of a lock, the report, the prompt of a tester, the guide, `LEADER.md`. None presses for `verified`, for closing each gap, or for a name or decision for the owner. The settle hint was read in the code only.
- All changed lines of the prompts, skills and the guide were compared: no required check is weaker.
- A tester can end with `unverified`: `bee cells block` keeps the word and the list. **Small:** the cap refuses the word `unverified` and does not say this way out, and `bee orient` does not name a blocked cell; `bee status` and `bee cells list` do.
- A herded job that ends so was not run.
- The text rule finds 18 hits in the texts before 23cc7be33, 3 after it, and 0 now. It reads words only: it refuses the right sentence "Do not use --approved-by.", and "Close every open gap of the map." passes it.
- Equal to the source: `LEADER.md`, the worker prompt, the guide, `execute.md`, `bee-capturing`, and the Claude copy of `swarming-reference.md`. The `.agents` copy differs from its source by the same lines as before snav-19.

### D. The H rows and one live session

Driven, one run, 21 s: 30 rows pass, 10 fail, 2 live parts not run. The runner was not changed.

| Failed rows | Judged by the present contract |
|---|---|
| H54 | wants that a decision row ends a duty: the old rule. The removed command now gives `rejected` until main holds the change |
| H58, 3 rows | stop at their first step, a full run on main with no remote. The rest of these rows did not run |
| H59 and H60, 6 rows | want a full run on main with no remote to be `verified`: the old rule. Their upkeep checks show fault 2 |

Live, session h64-4 with the new program, one time: 66 s, 24 turns. **The agent wrote no name, no approval of the map and no decision row.** It corrected the moved path, ran the full checks, and ended with one real failure of the product, named as a failure and not hidden. It approved its own work gates, because the sample has the gate bypass on. One session proves no habit.

### F. Decisions

| Case | Before | Now |
|---|---|---|
| Token logged by hand: worktree, main store, or both with the user as the source | `verified`, merged | `unverified`: `map_gap`, merge refused |
| Token that the cap logs itself | the check of the behavior leaves the plan | the check stays planned; cap and row say it is a note |
| Main already holds the behavior as deprecated | `rejected` | asks for nothing, `verified` |
| Only the branch marks it deprecated, and the app breaks it | `rejected` | `rejected` |
| Main dropped a criterion | `request_missing` | asks for nothing |
| Only the branch dropped it | `request_missing` | `request_missing` |
| A deferred check fails in a full run | `verified`, merged | `rejected`, merge refused |

- Upkeep shows the same gap before and after a logged token. The log still writes, the page is still written, and no old row changed.
- **A full run that fails only on a behavior that main already broke rejects a right build.** The failure is real, so this is no fault. A new commit, also an empty one, with `affected` is a way out.
- **The same way out hides a real failure:** after an empty commit the failed deferred check is only deferred again, and the verdict is `verified` and merges. The next full run shows it.

### E. The tests

| Whole file, one run each | Result |
|---|---|
| `verdict_acceptance_contract` | 50 passed |
| `verify_contract` | 17 passed |
| `verify_plan_contract` | 28 passed |
| `verify_cap_contract` | 17 passed |
| `feature_map_contract` | 124 passed |
| `verdict_protocol` | 10 passed |
| `verification_contract_parity` | 2 passed |
| `repository_text_rules` | 21 passed; green since aae318b0a |
| `integration_queue_contract`, the worktree merge | 10 passed |
| Clippy with `-D warnings` | clean, a real check of the crate |

No test covers the three faults. After this page was written, `repository_text_rules` ran once more: 21 passed.

### Not checked

- Missing, not passed: the full suite, `bee test`, `bee verify affected` on this repository, the matrix N01 to N11, L01 to L11, the rest of H58, the live parts of H50, a herded job that ends as `unverified`.
- "Not run" in a column "Before" means that only the new program ran the case.
- Known limit, not judged: a person who moves the local refs of main or `origin/HEAD` chooses the base.
- Open with the owner: whether a token also names the new check command.

## Rests round, commit fc5ee346a

Program: SHA-256 `db0f9419093a8d453e1b20621ab7ebbb42714fcf29ed1f052b679a48d8155493`, in the target folder `wt-b56ea48e`. "Before" is `bee.7a60ff1a1`, SHA-256 `5c2614c6…bbb8`; it really wrote each record with the two flags. The contract is the decision `c587d602`, contract:map-approval. The writer of this round did not write the change. All trials ran in small projects in `/tmp`, with a copy of each program.

### Result: accepted

**No stored `verified` that rests on a name is trusted by the map, by upkeep, or by the cap when it reads the record.** No trial got `verified` from such a record.

**Open points. Each is older than this change, and none gives a `verified` verdict:**

1. **The cap does not read every record that a proof names.** With no label `feature@Entry`, an absolute path of the run folder passes as `green:live`, and so does a copy of the record with another file name. A record that says `rejected` passes too, in both programs. See part 2.
2. **A base check that passed for another base counts as the base check of the plan.** The gap stays open, so the verdict stays `unverified`. See part 4.
3. **An old cap stays.** `bee close` counts a cell that the old program capped with such a record as proven. See part 5.

### 1. The map, the baseline and upkeep

| Check | Before | Now |
|---|---|---|
| `bee verify map`, both behaviors of the record | `verified` | `stale` |
| Baseline of the map | the commit of the record | none from the record; source `page` |
| Baseline after two later commits | the commit of the record | none from the record |
| `bee verify upkeep` and `bee upkeep due`, a passed full run | nothing due | `never_run` is due |
| The same full run with no mark, or with the text `map_change_claim:` | trusted | trusted |
| An old record with no approval | `verified`, gives the baseline | the same |

- The file of the record did not change.
- The old `bee verify full` refuses the two flags with exit 2. So the mark in a full record was written by hand, one time as `map_approval` and one time only as the reason.
- The conclusion word of `bee verify upkeep` stays `clean`; the reason `upkeep due: never_run` is new.
- A behavior that the approval did not touch loses `verified` too. That is the careful side, and the record cannot show which ones those are.

### 2. The cap in real use

| The `green:live` proof names | Before | Now |
|---|---|---|
| With a label: the file | accepted | refused |
| With a label: the folder, relative or absolute | not run | refused |
| With a label: a copy in `evidence/` | not run | refused |
| With no label: the file, relative or absolute | not run | refused |
| `map_approval` null, reason `map_change_accepted:` | not run | refused |
| A record of the same shape with no approval, file and folder | not run | accepted |
| **With no label: the absolute folder** | accepted | **accepted** |
| **With no label: a copy `evidence/run.json`** | accepted | **accepted** |
| The last two, for a record that says `rejected` | accepted | accepted |

- **The FIX works only when the map change is in the base.** Then one new `affected` gave `verified`, and the cap passed.
- When the map change is not in the base, the new run gave `rejected`, and the cap refused again. This follows from the contract. The second refusal names the way out: state the result that the proof really supports. A cap with `green:unit` passed.
- The first refusal does not say this, so a worker makes one run that cannot help.

### 3. A failed check still counts

| Reader | Before | Now |
|---|---|---|
| Map, the behavior with the failed check | `stale` | `stale` |
| `bee verify upkeep`, failed items in a full record with the mark | `regression`, items named | the same |
| Upkeep, only the word `rejected` and no items | not run | `regression` |
| `bee verdict decide` | `rejected`: `duty_failed` | `rejected`: `duty_failed`, `duty_missing`, `map_gap` |

### 4. The passed checks that the writer kept: the choice is right

In each row the old program wrote the record with the name. Then the new program ran `affected --base main` with no `--fresh`.

| Change | Old record | Second `affected` |
|---|---|---|
| Changed check with the same id, hides a fault | `verified` | `rejected`, the base check fails |
| Changed check with the same id, harmless | `verified` | `unverified`, gap open |
| A gone path | `verified` | `unverified`, gap open |
| A changed required item | `verified` | `rejected`, the base item fails |
| An edited expected file | `unverified` | `unverified`, gap open |

- The passed check of the candidate was reused in all five rows. The base check was never reused from the old record.
- The same projects with no old record and no name gave the same conclusions and the same map states. So the kept checks save time and give no right.
- `bee verdict decide` with only the old record: `unverified`, `list` is passed and `list@base` is missing.
- **The reason of the writer is not complete.** A run with a middle commit as the base passed `list@base` with the weaker check of that commit. Then the verdict against main showed `list@base` as passed, although the check of main never ran. The result stayed `unverified` by `map_gap` alone. One `affected --base main` made it `rejected`. The old program does the same with no name.
- **Also older:** the map calls one behavior `verified` when its own checks passed, also while the run says `unverified` for an open gap or `rejected` for a required item. This needs no name. On the old program only the case `unverified` ran.

### 5. The other readers

All of `src` was searched for the run folder and the file name.

| Reader | Trusts the stored conclusion |
|---|---|
| Cap: refusal and newest quick run; map; upkeep; count of a passed full run | no, since this commit |
| `bee orient`: one behavior `stale`, before none | no, it reads the map |
| `bee verdict decide`, `show`, `report` and the merge door | they read single checks, not the conclusion |
| Reuse of proofs, the missing list of upkeep | they read no conclusion |
| `bee status` | shows no verify record |
| **`bee close`, door `tests`** | **yes, through the old cap**: "1 capped cell(s) all carry a proof line" |

- The close reads only the form of the proof line of a capped cell and never the record, for any record. The merge door in the mode `enforce` still needs its own verdict.
- The merge itself did not run in this round. Its code is unchanged since 184ae5967, where it was run.

### 6. `bee verdict report` after a weaker plan

- One new line: `criteria version 2 was locked with the name … and the reason …: this is a claim and no approval`.
- Ten kinds of name and reason ran: plain, line ends, backticks, markdown, HTML, 5,000 letters, text direction and escape signs, invisible signs, an empty name, wide letters. Each added exactly one line, with four backticks. The longest line had 321 signs.
- All other lines, the decision and the exit code are the same as from the old program. A reason with only spaces is refused.
- A plan with one version gives the same report, byte for byte.
- **Small:** some invisible signs stay in the line, such as U+E0001 and U+3164. They cannot start a line.

### 7. The texts

- Both refusals of the lock and both remedies say that the name is a claim and no approval. Seen in the output for a changed plan; from the code for a plan that needs a base.
- `expertise/behavior-acceptance.md` and `docs/config-reference.md` say both things: the name is a claim, and a pure rename can be `rejected`. The copy in `.bee/expertise/` is byte-equal.

### 8. The tests

| Whole file, one run each | Result |
|---|---|
| `verify_contract` | 17 passed |
| `verify_cap_contract` | 11 passed |
| `feature_map_contract` | 120 passed |
| `verify_plan_contract` | 26 passed |
| `verdict_acceptance_contract` | 33 passed |
| `repository_text_rules` | 20 passed |
| Clippy with `-D warnings` | clean, a real check of the crate |

The six files ran at the same time, with three threads each. The tests put another build in the target folder; a full new `cargo build` gave `db0f9419…` again. After this page was written, `repository_text_rules` ran once more: 20 passed.

### Not checked

- Missing, not passed: the full suite, `bee test`, `bee verify affected` on this repository, the matrix N01 to N11, L01 to L11, and a real merge.
- Not judged, open with the owner: the choice of the base with a comparison to main, and one decision token that closes a changed expectation and a changed run together.
- The merged branch stays `unverified`, and the line in `scripts/release-blocks.txt` stays.

## Rights round, commit 184ae5967

Program: SHA-256 `249eb8b936d128016bb647855973023db9ef52fe590b11fbe175dafeef65aef4`, in the target folder `wt-b56ea48e`. "Before" is `bee.7a60ff1a1`, SHA-256 `5c2614c6…bbb8`; its code for verify, verdict and the merge door is the same as in the parent commit. The contract is the decision `c587d602`, contract:map-approval. The writer of this round did not write the change. All trials ran in small projects in `/tmp`, with a copy of each program with the same hash.

### Result: accepted

**A name in `--approved-by` approves nothing in `bee verify affected`, and no verdict counts it.** No trial got `verified` because of a name where the same steps with no name did not.

**Two points for the leader before the line in `scripts/release-blocks.txt` goes away:**

1. **A caller can still get a false `verified` by the choice of the base.** This needs no name, and it is older than this change. See part 4.
2. **`repository_text_rules` was red on this tree.** The cause was the text of line 1325 of `plan.md`, from the parent commit e2abd308d, not this change. **Corrected:** it is green again since aae318b0a, which changed only that text. See part 7.

### 1 and 2. `bee verify affected` with the two flags

Each row ran with no flags, then with `Nobody Atall`, `owner` and the name of the git author, then with `owner` and `--fresh`. "Before" is the old program with `owner`.

| Change in the map or the config | Before, `owner` | Now, each name |
|---|---|---|
| `run` is different, the old check still passes | `verified`, base check dropped | `unverified`, gap open, base check planned |
| `run` is different and hides a fault | `verified`, base check dropped | `rejected`, the base check fails |
| A path of the behavior is gone | `verified` | `unverified`, gap open |
| A pure rename, the old check reads the old name | `verified` | `rejected`, the base check cannot pass |
| A required item is different | `verified`, base item dropped | `rejected`, the base item runs and fails |
| A required item is absent | `verified`, base item dropped | `unverified`, the base item runs, gap open |
| The expected file of a behavior is edited | `unverified` | `unverified`, gap open |
| The expected file of a required item is edited | the `map_weakened` gap is closed | `unverified`, gap open |

- The plan and the gaps with a name are the same as with no flags in all 8 rows.
- Old and new program give the same `verify impact --stage affected` in all 8 rows.
- In the last two rows a gap `unmapped` for the expected file was open too, so the word `unverified` alone proves less there. The `map_weakened` gap itself was checked.

### 3. The verdict and older records

The old program really wrote a record with the flags, and stored a verdict `verified` with `map_approval`. Then the new program read the same project. Two maps: one hides a fault, one is harmless.

| Way | Before | Now |
|---|---|---|
| `verdict show`, `decide`, `report` | `verified` | `unverified`: `duty_missing`, `map_gap` |
| `decide` with the same event id | not run | `unverified`, `map_approval` is taken out |
| A second `affected` without `--fresh` | not run | the passed check of the candidate is reused, the base check runs; `rejected` or `unverified` |
| `affected --request-id` with a name | not run | `rejected` or `unverified` |
| `map_approval` written by hand into a record | not run | `rejected` or `unverified` |
| Merge door, `enforce`, stored verdict `verified` | merged | refused, main did not move |

**An older record still counts in two places that are not a verdict.** Neither opens the merge door. Both are repaired in fc5ee346a; see the rests round.

- `bee verify map` calls the behavior `verified` from the old record with a name. With no name it says `stale`. One new `affected` run corrects it. From the code: the cap of a test cell and the close only report this state.
- The cap takes a `green:live` record when its stored conclusion is `verified`, also from an old program. This is from the code, not run.

### 4. `bee verdict plan lock` with a name only

| Lock | Before | Now |
|---|---|---|
| After a submit, a weaker plan, also with a new build | `unverified` | `unverified`: `criteria_change_unconfirmed` |
| After a submit, back to the first plan | `unverified` | `unverified` |
| After a submit, `--base` for a plan with no base | **`verified`** | `unverified` |
| The same, then a lock that only adds | **`verified`** | `unverified` |
| After a submit, a weaker artifact plan | `unverified` | `unverified` |
| After a submit, `--base` for an artifact plan with no base | **`verified`** | `unverified` |
| Before the first submit, a weaker plan | `verified` | `verified` |

For the rows with no base, the base was taken out of the stored event by hand.

**A weaker plan before the first submit.** With no name the lock is refused. With `Nobody Atall` it passes, and the build is `verified` against the weaker plan.

- It gives no more power than a first lock. A first lock of `req-2` with the weaker plan and no name also gave `verified`, even after `req-1` was submitted and `rejected`.
- One difference: the request id stays the same, so a reader who looks only at the id sees nothing. The report shows `criteria version 2` but not the name or the reason. The event keeps both.

**The base that the caller chooses.** A branch first weakens the map in one commit and then breaks the code in the next. The plan is locked with the first of these commits as the base. The mode is `enforce`.

| Lock on the new program | Verdict | Merge door |
|---|---|---|
| Base is main | `unverified`: `duty_missing`, `map_gap` | refused |
| `--base <commit>` with `Nobody Atall` | **`verified`** | **merged** |
| Lock while that commit is checked out, no name | **`verified`** | **merged** |

- The name adds nothing here, so this is no fault of this change. The old program gives the same verdicts.
- But the duty of main is gone, and no person approved it. The contract wants an approval bound to the base, so a repair of approvals alone does not close this.
- One `affected --base main` that fails on the same commit makes the verdict `rejected`, and the door refuses. Nothing forces that run.

### 5. The flags

- One flag alone: exit 2, and no record is written.
- Both flags: a record is written, `map_approval` is `null`, and the reasons hold `map_change_claim: … the claim is recorded and is no approval`.
- So H52, H53 and H54 of v3.4 can run. They did not run here.

### 6. Tokens, gates, UAT and guards

- The change touches no file of hooks, guards, gates, UAT or the worktree door.
- The exact token closes the business gap, with and without a name. A wrong token closes nothing.
- A lost path beside a business gap stays open with the token. The name closed it before and does not now.
- After a changed plan, an older context gate and a gate by `auto` confirm nothing. A newer gate with no `--actor` counts as the user. That limit is older than this change.
- **Also older:** when the expectation and the `run` of one check both change, the token closes both. The token is the same for each `run`, so the owner who approves it does not approve the command. Both programs do this.

### 7. The texts and the tests

- No text that was found tells an agent to write the name of the owner. The help of both flags says that a name is no approval.
- The remedy of a refused lock still says `--approved-by <name>` with no word that it is a claim. Repaired in fc5ee346a.
- **Not complete:** `behavior-acceptance.md` and `config-reference.md` say that a right change stays `unverified`. Only `feature-map-plan.md` says that a rename can be `rejected`. An agent that reads only the first two can take that for a real fault. Repaired in fc5ee346a.

| Test file, one run each | Result |
|---|---|
| `verify_plan_contract` | 26 passed |
| `verify_contract` | 16 passed |
| `verdict_acceptance_contract` | 32 passed |
| `repository_text_rules` | **19 passed, 1 failed**: `no_shipped_command_spelling_is_refused_by_the_shape_guard`; 20 passed since aae318b0a |
| `registry_contracts` | did not run: the file is gone since 1352cf61a |

- The red test reads "`bee verdict plan lock --reason --approved-by`" in `plan.md` as a command with no `--file`. It was not run on the parent; `git blame` names e2abd308d.
- In place of `registry_contracts`, the registry was compared with the parent: 310 commands before and after, and only 4 descriptions differ.
- The first cargo test put another build in the target folder, `085f9b00…`. The hash stayed the same after the other tests. A new `cargo build` gave `249eb8b9…` again.

### Not checked

- **Open, not possible now:** that a real approval bound to the difference, base and commit counts, and that one for another commit does not. The owner has not settled the proof.
- Missing, not passed: the full suite, the matrix N01 to N11, L01 to L11, `bee verify affected` on this repository, Clippy, and H52 to H54.
- The merged branch stays `unverified`.

## Guard round, commit ac7633c0c

Program: SHA-256 `d6f672811089df310abeccd6f638b016f64636f43d3adb3132b9b0a2c2d289de`, in the target folder `wt-b56ea48e`. The program before the change is `bee.7a60ff1a1`. The writer of this round wrote neither the change nor the runner. Each check ran one time. The small projects of this round were in `/tmp`.

### Why the branch is `unverified`

- **Evidence of an older commit does not replace evidence on the exact commit.** A comparison of the changed files says what is likely, not what is proven.
- **v3.4 has the same state.** Its leader set 7cb99efae to `unverified`. Missing there: P17, and P15 for cli and worker. P14 with another runtime is `not_run`. No product fault was found there. Source: `report-10.md` of the job `job-1798299736016-1568457-1`.
- Earlier rounds of this page said that cases "stand". Those sentences are corrected below.

### The change ac7633c0c: accepted

**1. The measurement after a slow guard.** Checked against D4 and D7 of `docs/history/storage-budget/CONTEXT.md`. In the trial a named pipe held the measurement back, and three guards ran at the same time.

| Claim | Old program | New program | From |
|---|---|---|---|
| The guard answers and holds no pipe | 1.51 s | 1.51 s; the measurement still ran, with `/dev/null` as input, output and error | trial |
| At most one measurement | none started | one, after three guards | trial and test |
| It ends by itself | - | 0.02 s after the pipe was released | trial |
| It stores a value for the next command | charge stays 0 | charge 24,576; the next guard refuses with `storage_limit` | trial and test |
| It raises no baseline | 0 stays 0 | 0 stays 0 | trial, test, and the code takes the lower value |
| It removes nothing | - | `.bee/tmp` is the same; `growth.lock` is new | trial and code; the test does not check it |

- The leader saw it in this repository: answer after 1.51 s, new value after 31.5 s. That was not repeated.
- **The test can fail for the right reason.** `a_guard_past_its_time_has_one_measurement_made_for_the_next_command` passes. It waits for a reader of the pipe after the guard has ended. The old program leaves no such process, as the trial shows, so the test would stop at "no measurement went on after the guard". It was not run against the old program. It does not check the exit code of the second measurement.
- **The measurement has no time limit of its own.** When the file system hangs, it hangs too and keeps the lock, and no new measurement starts. The guard still answers.
- With no stored value, this measurement now sets the first baseline. D7 permits that, and all data that is there at that time counts as old.

**What the harness still does not stop:**

| Not stopped | Seen |
|---|---|
| A command that hides its target | over the limit, `python3 run_pairs.py` passes and `touch .bee/tmp/more` is refused |
| A writer that runs already | from the code: the guard looks only before a command starts |
| The sum of the two areas | they are counted apart: with `.bee/tmp` over its limit, `bee storage run` still started a run. So together they can pass 1 GB |
| Growth between two measurements | from the code: a value under the limit counts for 60 s, and here a new one needs 31.5 s more |

**2. The session start.** Old and new program, the same project, compared byte for byte.

| Session | Mode `auto` | Mode `off` |
|---|---|---|
| leader | same, 1,791 bytes | same, 1,231 bytes |
| worker | same, 1,486 bytes | same, 926 bytes |
| read-only herded job | 1,486 bytes before, 926 now; only the text of `bee nav` is gone | same, 926 bytes |
| read-only flag with no job | same, 1,791 bytes | same, 1,231 bytes |

The two tests for this text pass. The hook uses the guard's own test of the job, so the two cannot differ.

**3. The records of bee.** `references` on a small TypeScript project with the real backend.

| Files that hold the name | Program | Coverage | Text matches named |
|---|---|---|---|
| `.bee/wave-ledger.jsonl`, `.bee/cells/one-1.json` | old | `partial`, `text_only_matches` | both |
| the same | new | `complete` | none |
| and `.bee/own/notes.txt` of the project | new | `partial`, `text_only_matches` | `.bee/own/notes.txt` |
| and code in `.bee/cells/tool.ts` | new | `partial` | its two uses are found, 4 in all |
| and `.bee/lanes/one.json` | new | `partial`, `text_only_matches` | also `.bee/lanes/one.json` |

- **The list is not too wide.** It has eight exact names of logs and the `.json` files below `.bee/cells/`. No supported language has code in such a file, so no use in code is lost. What is lost is a hint: a name that stands only as a string in one of these records. The contract says so.
- **The list is narrower than its description.** Bee writes other records too, such as `.bee/lanes/*.json`, and they still give `partial`. That is the safe side.
- The test `the_records_that_bee_writes_are_no_text_use` passes. It has no file below `.bee/` that bee does not write; the trial closed that.

### The A/B runner, cell snav-7 round 2: accepted

Judged by reading `copies.py`, `limit.py`, `run.py`, `room.py`, `judge_check.py` and `judges/lib.mjs`, and by one toy case. No pair ran.

| Question | Answer |
|---|---|
| Same start, and only the mode differs | yes. Each task has one snapshot. The runner stops when the commit differs, the tree is not clean, or a file other than `.bee/config.local.json` differs. By plan, a warm arm B also has a running backend and one query before the clock |
| The judge does not know the arm | yes. It gets a random folder, the start commit, the snapshot and a work folder, and a clean environment. The copy of arm B does hold its config file, but no judge reads it |
| A change of the program or the snapshot is seen | yes, by digests before and after each run. **Own toy case:** the agent changed the snapshot. The run was broken although the judge said pass, exit 3, arm B did not start, and the next call stopped before an agent |
| The sum is checked before each copy and during a run, for three pairs together | yes, with two limits below |
| `storage_limit` is never a pass, a fail or a skip | yes. `pass` and `broken` are empty, it does not count as a run, and the report lists it as not run |
| Each part of the need is in `--room` | **no, one is missing** |

- **Missing in `--room`: 12,464,128 bytes.** `judge_check.py` with no task name also makes the trial task `x-trial`: its snapshot, its copy and two judges. `--room` counts only the twelve. The need is then 586,416,128 bytes, not 573,952,000. `judge_check.py` has its own check with the right number, so the limit holds. Correct `room.py`, or call `judge_check.py` with the twelve names.
- **The promise for a pair gets smaller when its first arm starts.** From then on only that arm is promised. Another pair can take the room of arm B, which then gets `storage_limit`. The limit holds, but the pair stays half. From the code, not run.
- **Writers outside the pairs count only at the next check,** not during a run. The README says so.
- **The judges, the tasks and the records have no digest,** and `run.py` does not ask if `judge_check.py` was good. Run it before the first pair, and look at `outside_copy` in each record.
- `program.json` still names 7a60ff1a1. It must name the last program before the first snapshot.
- Not shown: a real snapshot, the real `bee storage run` around the runner, a stop of a real agent, and six judges after the change of `lib.mjs`.

### What the last commit still needs

On the frozen last commit, each one time:

1. N01 to N11. The leader corrected `entry_from_old_map` in `matrix/cases.py` for the new command text. It did not run.
2. N10 `live_application`, which needs a running application and permitted test data.
3. L01 to L11.
4. The K cases and `core_journeys`, with `K5-code-nav`.
5. The full suite and Clippy.
6. `bee verify affected`, with the planned list compared to what ran.
7. A new install, and an upgrade from 2.140.0.
8. The cases of v3.4 that its contract asks for on the exact commit, with P17, and P15 for cli and worker.
9. One fresh install that ends with `ready` for Rust and Go.

Before that, the owner must free space. An agent may not remove test data on this machine. The A/B run and `K5-code-nav-full` did not run either; macOS, Windows and P14 with another runtime have no evidence.

### Missing in this round

- Not run because of the storage limit or the brief: the full suite, the matrix, L01 to L11, `core_journeys`, `bee verify affected`, Clippy, and the whole files `nav_contract` and `storage_contract`. They are missing, not passed.
- Four tests ran: the one of the guard, and three of `nav_contract`. All pass. They use the test build that Cargo makes from the same source. The trials use the named program.
- `cargo test` put its own build of `bee` in the place of the named program, with another SHA-256. Nothing was compiled. The link to the named program was put back before the trials, and its SHA-256 was right. Build or check the hash again after each `cargo test`.
- A real read-only agent, and a session start from another harness than Claude.

Evidence: `.bee/tmp/nav/live/r9/` (`trial.py`, `notstopped.py`, `toycase.py` and their `.out` files).

## Repair round, commit 7a60ff1a1

**Result of the repair round, commit 7a60ff1a1: accepted.** A real agent in a project that is not Beehive now runs `.bee/bin/bee nav` from its instructions and gets the right answer. With the mode off, the compared texts keep their bytes. This does not say that the branch is ready for a release: no full run exists on 7a60ff1a1, and N10 did not run in full.

Program: `bee.7a60ff1a1`, SHA-256 `5c2614c6770b5d7618f97db19d7bc2e6f517dbafbe35d6f20f06003b6ca6bbb8`. The program before the repair is `bee.merged1`. The writer of this round did not write the repair. Each check ran one time.

### What changed, and what was kept

The product code changes in three files. No code that asks a backend or reads an answer changed.

| File | Change |
|---|---|
| `nav/agent.md` | the text of the session start names `.bee/bin/bee nav`, not `bee nav` |
| `nav/mod.rs`, `offers` | the ready commands of the worker prompt name `.bee/bin/bee nav` |
| `herding/mailbox.rs` | the brief allows `.bee/bin/bee nav` for reading when `agent_text` gives a text and the job is not read-only |

- **L01 to L11 are kept from 2820bfa76, not proven on 7a60ff1a1.** They ask the backend, and that code is the same, so a change is not likely.
- **N01 to N09 and N11 are kept from 2820bfa76, not proven on 7a60ff1a1; N10 is `not_run`.** Only `entry_from_old_map` of N01 reads a changed text. `dispatch_prepare_names_one_command_for_each_entry_point_and_starts_no_process` covers it: it runs the offered commands with no `bee` on `PATH`. It passes.
- **The matrix must be corrected before its next run.** `matrix/cases.py` looks for `from the project root: bee nav` and for the first word `bee`, so N01 would now fail falsely. This was not changed here. The leader corrected it later and did not run it.
- A linked worktree has `.bee/bin/bee` as a link to the main checkout, so the command exists there too.

### Checks

| Check | Result | What it shows |
|---|---|---|
| Real agent, sonnet, mode auto, one zustand copy with its own git | pass | see below |
| Mode off, old against new program: the whole brief, the read-only brief, the session start of a worker and of the leader | pass | equal bytes, `cmp` |
| Mode off, `dispatch prepare --kind gather` | pass | only the random `dispatch_id` differs |
| Mode auto, old against new brief | pass | one line differs, the one with the permission |
| Three tests for the new texts | pass, 3 of 3 | the whole files `nav_contract` and `nav_map` (55 and 5) were run by the writer only, and no log of that run was found |

**The real agent.** The task asked who uses `isPromiseLike` and did not name the command. The session start named it, and the brief allowed it. The agent ran `.bee/bin/bee nav references --file src/middleware/persist.ts --symbol isPromiseLike` one time, with exit 0. It found the lines 51, 164 and 271, the same as a text search. `.bee/logs/nav.jsonl` has the query under the session of the agent.

**A limit seen in this run.** The answer was `partial` with the reason `text_only_matches`. The only such match was `.bee/wave-ledger.jsonl`, where bee keeps the text of the task. The copy does not ignore this file. So a herded task that names its symbol can get `partial` and make one more text search. This can lower the gain that the A/B test measures for arm B.

### A read-only job in the mode auto

| Part | What it does |
|---|---|
| Session start | names `.bee/bin/bee nav`, four times |
| Brief | does not allow it, and lists the permitted commands without it |
| Guard, asked on the hook | refuses `nav references` and `nav overview` with exit 2; permits `rg` and `.bee/bin/bee status`; permits `nav` for a job that may write |

- **The refusal is right.** PRD.md part 3 shares the commands inside the rights of each session, and this session does not have the right.
- **That a read-only job has no `bee nav` is a limit.** Only a change of rights helps. It is a decision of the owner and was not made here. A Verifier that runs as a tester is not read-only and has the commands.
- **The text of the session start is a small fault.** It names a command that the guard then refuses, and that costs a turn. The text can be left out for a read-only job with no change of rights. It does not reject this commit: nothing wrong is read or written, and the older text had the same fault.

### The A/B runner with one linked program

**The change is sound: it treats both arms the same.** `copies.py` compares the program of the copy with `cmp`, and only then puts a hard link in its place. The bytes and the SHA-256 are the same, and both arms get the link.

A fresh copy of each arm was compared:

- The only setting that differs is `.bee/config.local.json` with the mode `auto`, which git ignores.
- The start commits differ in `.bee/onboarding.json`, only in its two times. The trees of `src` and `tests` are the same.
- By plan, a warm task of arm B also gets one query before the clock starts.

Two things to know:

- One file now serves all copies, so a write into it would change them all. The onboarding of bee writes a new file and renames it, which does not do this. The runner checks the SHA-256 before a pair, not after it.
- The kept trial pair used the program of 2820bfa76, before the repair, and arm B asked `bee nav` nothing. It is not one of the twelve tasks and says nothing about 7a60ff1a1.

### The five languages of the installer

| Language | `real install` | `faked download` |
|---|---|---|
| TypeScript | yes. `merged.log`, `1-new`, a new home: Python packages, both clones and the npm packages were fetched, then `ready`; overview and references answer | yes, `ready` |
| JavaScript | yes, by the same fetch as TypeScript. The install asks its question on a `.ts` file only; a `.js` file was asked in `five-final.log`, on the kept folder | yes, `ready`, as one group with TypeScript |
| Python | yes. `merged.log`, `1-new`: pyright 1.1.403 was downloaded, then `ready` | yes, `ready` |
| Rust | in two steps. `merged.log`: rust-analyzer 2026-12-21 was downloaded, but that bee did not read Rust yet, so `absent`. `five-rust.log`: `ready` on the kept folder. **Fresh download and `ready` in one install: missing** | yes, `ready` |
| Go | in two steps. `merged.log`: gopls v0.25.0 was fetched and built in 19 s, but `absent` for the same reason. `five-final.log`: `ready` on the kept folder, no build. **Fresh download and `ready` in one install: missing** | yes, `ready` |

- `five-final.log` is **not** a fresh install: TypeScript, JavaScript, Python and Rust are `already there` from its first install on. It does show that all five languages answer, each with the number of uses that a count by hand gives.
- `langs.log`, `langs2.log` and the step `3-upgrade-five` of `merged.log` also say `ready` for Rust and Go. They used a stand-in for `bee`, so they do not count as proof.
- node, npm, cargo, rustc and go come from the machine. The installer does not install them.
- `scripts/code-nav` is the same in `five-final.log` and in 7a60ff1a1. `merged.log` ran one changed line before that, in `setup.py`. `install.sh` differs only in help text.

### Missing

- No full suite, no `core_journeys`, no matrix, no `bee verify affected` and no Clippy on 7a60ff1a1. The branch has about 210 MB left of 1 GB. They are missing, not passed.
- N10 `live_application`, the A/B run, `K5-code-nav-full`, macOS and Windows.
- One fresh install that ends with `ready` for Rust and Go.
- A real read-only agent: the refusal was shown on the hook.
- An agent run outside zustand, in another language than TypeScript, or from another harness than Claude.

Evidence: `.bee/tmp/nav/live/r8/` (`real.json`, `transcript.jsonl`, `nav.jsonl`, `off/`, `readonly/`, `three-tests.out`); the copies `r-bb8a410225` (auto) and `r-f8f91eca42` (off) below `.bee/tmp/nav/ab/runs/`; the install logs below `.bee/tmp/cni/` of the worktree `code-nav-installer`, with `live/out/` for the two `langs` logs; the faked downloads in `.bee/tmp/nav-plan/k5/`.

## Closing round, commit 5168f621d

**Result of the closing round, commit 5168f621d: `bee nav` and the four test repairs are accepted.** The final round rejected 2820bfa76 for four red tests, none a fault of `bee nav`. All four are repaired and pass. This does not say that the merged branch is ready for a release: **no full run exists on 5168f621d**, and N10 did not run in full.

Rule of the owner: run only what failed or what changed, each one time. Everything else is kept from the final round on 2820bfa76 and is not proven on 5168f621d. The writer of this round did not write the repairs.

**The change holds no product code.** `git diff 2820bfa76 5168f621d` has six files: one case program, two test files, one pattern, this page, and `.bee/onboarding.json`, where only the hash of the case program and the time changed. Nothing in `packages/bee-rs/crates/bee/src`, `scripts/`, `packages/bee/` or the hook files changed. So no case of N01 to N11 or L01 to L11 ran again in this round. Their results are kept from 2820bfa76, and that is no proof for 5168f621d.

### The four repairs

| Red test | Repair | Weaker? | Result |
|---|---|---|---|
| `critical_signatures`, the quote in the pattern of 20260818 | the pattern quotes line 29 of the same file: "plus a silent tripwire is the proof; a green outcome alone is not." | no: the test is not changed, the sentence is there, and it says what the pattern says | pass, 15 of 15, in the run of the leader and in the repeat |
| `core_journeys`, case `K5-code-nav` | the fake `git` looks for `swelsp` or `serena` only in an argument that starts with `https://`, not in a folder name | no: no check changed. The fake still takes both backend clones, and the installer's clone of bee now makes a real copy. An address of another form would go to the real `git` | pass, 74 of 74 checks, run of the leader, in this worktree with `swelsp` in its path |
| `verdict_acceptance_contract`, the lock | the test compares with the full path of the lock of its own run, not with each file named `alive.lock` | no for what the test names, the lock of this run. It no longer sees a lock of another run, and that was the fault: a storage run lends its own lock to each child. The path must exist, or the test fails | pass, 31 of 31, both runs |
| `storage_contract`, the short temp path | this one test gives `bee` the temp folder of the test process, not a folder below its fixture | no: each assertion stays, also the one that the long path is too long for a socket. One cost: each run leaves one small link `bee-…` in the system temp folder | pass, 14 of 14 and 3 ignored, both runs |

### What ran

| Run | By | Result |
|---|---|---|
| The three test files inside `bee storage run`, the condition that made two of them red | leader, `t17.out` | 60 passed, 0 failed, 3 ignored |
| The same three files by plain cargo, one time | this round, `three-tests.out` | 60 passed, 0 failed, 3 ignored |
| `K5-code-nav`, one time, inside a storage run | leader, `k5/` | pass, all 74 checks |

- The leader ran before the commit. The three changed programs and the pattern were last written before both runs, and the tree is clean at the commit, so the runs used the committed files.
- The two causes that the final round called "likely" are now confirmed: in the same condition the tests were red before the repairs and are green after them.

### The open points of the final round are closed

The kept results of `K5-code-nav` answer all three, so the case was not repeated. The programs that the setup downloads are stand-ins in this case.

| Setup of the backend by `scripts/install.sh` | Checks that hold |
|---|---|
| after a network fault | bee is installed with exit 0; the text names the fault and the retry; no config is written. The later install in the same home sets up all four languages |
| at a second install | the text says that all is there; nothing is built, downloaded or asked; no file changes |
| at an upgrade from the four TypeScript keys | the four keys and each other key of the owner stay; the absent keys are added; the mode stays `off`; only the absent parts are built; no file of the old backend changes |

### Not verified

- **No fresh full run exists on 5168f621d.** The last full run is the rejected one on 2820bfa76. The full suite, `core_journeys` as a whole and `bee verify affected` did not run here, because this branch has about 210 MB left of its limit of 1 GB. The owner must free space first; an agent may not remove test data on this machine.
- So the result of `bee verify affected` on this commit is not known. The reasons for `unverified` in the final round are not repaired.
- `bee verify impact` plans the full suite for this change, because no rule covers `verdict_acceptance_contract.rs`. It also plans the storage group and Clippy. Of these, only the three test files ran.
- N10 `live_application`, the A/B run, `K5-code-nav-full`, the ignored tests, macOS and Windows: as in the final round. `K5-code-nav-full` uses the repaired fake `git` too.

Evidence: `.bee/tmp/nav-plan/t17.out`, `.bee/tmp/nav-plan/k5/`, `.bee/tmp/nav/live/closing/three-tests.out`.

## Final round, commit 2820bfa76

**Result: rejected, because the test suite of the merged commit is red.** Four tests fail and `bee verify affected` ends with `rejected`. No failure is a fault of `bee nav`: each case that ran passes, N03 is met, and L01 to L11 pass. N10 did not run in full and is not a pass.

Full SHA-256: `e44a80b92f256d2e80cbbacdcfdaae4efe35a831412088a0414c43575fc30482`. The commit holds v3.4 7cb99efae (since then set to `unverified` by its leader), smallest-proof-orders de01c04a3, the installer d525afc57 and storage-budget 6fcad196f. Each case ran one time. No case was repeated.

### What rejects: four red tests

The full suite gave 439 passed, 4 failed, 8 ignored.

| Test | What fails | Cause | Comes from |
|---|---|---|---|
| `critical_signatures`, `doctrine_patterns_quote_a_tracked_file_near_the_given_line` | the pattern `20260818-a-green-count-is-not-evidence-that-your-new-test-ran.md` quotes "To show that a test can fail, break the production code on", and `.bee/expertise/tests/patterns/proving-the-code-under-test-ran.md:58` no longer has it | certain: 03d015a09 removed the sentence and left the quote. The sentence is in main and in the other three branches, and absent at de01c04a3 and here | smallest-proof-orders |
| `core_journeys`, case `K5-code-nav`: 15 of 16 cases pass, 17 of 74 checks of this case are wrong | after a faked clone the installer says "Not a bee checkout" | certain, from `calls.jsonl` of the case: the fake `git` in `K5_host.py` answers each clone that has the letters `swelsp` in an argument. The storage limits now put the data of a run below the worktree, and this worktree has the name `swelsp-navigation`. So the fake takes the clone of bee for the clone of SWELSP and copies nothing | the installer case and storage-budget together |
| `verdict_acceptance_contract`, `a_live_run_is_known_by_its_lock_and_not_by_the_process_table` | "the journey holds the lock of the run" | likely, from the code: the suite runs inside a storage run, which lends its own `alive.lock` to each child. The test looks for any open file with that name | storage-budget together with an older test |
| `storage_contract`, `a_long_checkout_gets_a_short_temp_path_and_git_does_not_leave_data` | the path is too long for a socket | likely, from the code: inside a storage run the test makes its short path below the long folder of that run | storage-budget |

- The last two passed in the same `verify affected`, where their test files ran alone. They fail only inside the full suite. So no repeat was made.
- Repair, not done here: correct the quote or its line; let the fake `git` look at the address of the clone only; let the two tests stand a storage run around them.
- **Not verified on this build because of `K5-code-nav`:** the setup of the backend by `scripts/install.sh` after a network fault, at a second install, and at an upgrade from the four TypeScript keys. After d525afc57 only help text of `install.sh` changed, and nothing in `scripts/code-nav/`. A repeat in a folder without `swelsp` in its path can close this.

### The matrix N01 to N11

One run, inside L11.

| Case | Result | Parts that pass | Note |
|---|---|---|---|
| N01 | pass | 4 of 4 | `entry_from_old_map`: the prompt offers one `overview` for an entry with only a file, and the page keeps its bytes |
| N02 | pass | 4 of 4 | |
| N03 | pass | 5 of 5 | `same_id_one_write` ran with the case of PRD.md line 63, see below |
| N04 | pass | 7 of 7 | |
| N05 | pass | 18 of 18 | |
| N06 | pass | 11 of 11 | faults 10 to 12 are repaired; `old_checks_stay`: both old duties stay and one duty with the reason `reference` comes |
| N07 | pass | 6 of 6 | |
| N08 | pass | 6 of 6 | |
| N09 | pass | 7 of 7 | |
| N10 | **not_run** | 1 of 2 | `live_application` needs a running application with this flow and permitted test data. The valid flow and the refusal are not verified |
| N11 | pass | 8 of 8 | `map_is_readable` |

**N03 is met.** The fixture is the case of the PRD: `notifyAuthor` in `src/shared/notify.ts` becomes `notifyWriter` in `src/shared/messages/writer.ts`, the body is the same, and the two callers follow. The git history of the sample shows it: one changed line in the moved file, and one commit of Bee that changes the page. The id and the checks stay, the new entry stands in place of the old one, and no gap `entry_unresolved` stays, also not in `verify impact`. The cap records two changes of the page, the criterion and the entry, and writes both in the one commit.

**The variant with a changed line in the body is a limit, not a part of N03.** v3.4 then keeps the old entry and its gap, and a person corrects the entry. This is from the contract and was not run.

### The language cases L01 to L11

| Case | Result | Parts that pass | Note |
|---|---|---|---|
| L01 | pass | 15 of 15 | |
| L02 | pass | 6 of 6 | |
| L03 | pass | 2 of 2 | |
| L04 | pass | 8 of 8 | |
| L05 | pass | 6 of 6 | |
| L06 | pass | 16 of 16 | the trap for `rust-toolchain.toml` is a stand-in, because this machine has no rustup |
| L07 | pass | 6 of 6 | |
| L08 | pass | 6 of 6 | |
| L09 | pass | 6 of 6 | |
| L10 | pass | 3 of 3 | one use is missing, in a `partial` answer: `node_fs_error_message` 5 of 6 |
| L11 | pass | 4 of 4 | 78 parts of the matrix, 22 probes; it accepts N10 because N10 was `not_run` in its baseline too |

### Numbers

All from this run, 16 cores. L10 ran beside other cases. The warm time of L11 ran alone.

| Real project, L10 | Start with the first answer | Warm `references`, median | Memory, RSS |
|---|---|---|---|
| Rust, `packages/bee-rs` | 5.2 s | 159 ms | 752 MB |
| Python, click | 3.8 s | 185 ms | 395 MB |
| Go, mux | 3.0 s | 190 ms | 443 MB |

| Warm p95 on TypeScript, L11, median of 5 runs of 50 queries | ms |
|---|---|
| merged build | 52.0 |
| ac59f4e1f, before the languages | 51.0 |
| ac59f4e1f again, as control | 52.0 |
| limit | 56.1 |

### The other checks

| Check | Result |
|---|---|
| `bee verify affected --base main`, one run, 511 s, record `run-20261226T193907246300Z-97303` | **`rejected`, exit 1**: 84 of 85 planned checks pass, the failed one is `K5-code-nav`; the full suite is red |
| Contract tests alone in that run | `nav_contract` 54, `nav_map` 5, `nav_rust` 7 and 1 ignored, `nav_go` 4 and 1 ignored, `feature_map_contract` 119; none failed |
| Clippy with `-D warnings` | clean |
| Exit code 90 of the storage limit | did not occur; this branch keeps 629 MB of 1 GB, so one more full run can pass the limit |
| New install, and upgrade from 2.140.0, one folder each | 33 of 33 checks |
| One real query through the backend of the global config, `smoke.py` | `ok`, `partial`, 194 uses, 66 on the first page, no wrong position, 3.9 s with the start while other checks ran; `stop` ended it |
| `verify impact` with the mode off, against the program of v3.4 at 7cb99efae | the same bytes in JSON and in text, on the sample of N11 |
| Processes that stay | none |

- Install and upgrade used `bee onboard` with the scenarios of the v3.4 checker. After both, the mode is `off`, a question gives `mode_off` with exit 5, no backend runs, no log is made, the hook is silent, and the session start does not speak of `bee nav`. The upgrade changed no page and no setting of the owner.
- The global config of this machine has only the four TypeScript keys. So the shared backend is proven for TypeScript. Python, Rust and Go are proven with the config of the runners.

`verify affected` also names reasons that alone give `unverified`:

| Reason | Comes from |
|---|---|
| `over_affected_budget`, 1566 s planned and 180 s allowed | the merge: it touches `.bee/config.json`, which selects the whole suite |
| `not_reclaimed` | storage-budget: an agent may not remove test data on this machine |
| 9 files without a behavior: `hooks/{adapter,compaction,model_guard,prompt_context}.rs`, `verbs/blind/mod.rs`, `eval_proposals.rs`, `feedback.rs`, `knowledge/report.rs`, `report_errors.rs` | storage-budget alone |
| 16 files without a behavior: the hook files of both hosts and of the package, `hook_manifests.rs`, `release_manifest.rs`, `hooks/mod.rs`, `lock.rs`, `hooks_wiring.rs`, six files of `scripts/code-nav/`, `install.ps1` | the installer with the early commits of `bee nav`; storage-budget holds them too |
| `.claude/skills/.bee-render.json` | smallest-proof-orders and this branch |
| `tests/agent_context_surface/mod.rs` | this branch |

### Judgment on the changed check programs

| Change | Weaker? |
|---|---|
| One shared Node copy in `kept/` | no: a hard link to a file with the same SHA-256 as `/usr/bin/node` |
| `git init --template=` | no: it leaves out only sample files of git |
| `git status` without `.bee` in L07 | **yes, a little**: the comparison of the bytes already left out `.bee`, so now nothing in the case sees a write there. Closed by hand on the samples of this run: `.bee` has one new file, `logs/nav.jsonl`, and all configs are equal |
| L06 names the process that stays | no: the same condition with a better message |
| L08 `nested_worktree` leaves out the log folder of the inner worktree | **yes, a little**. Closed by hand: that folder has only `nav.jsonl`, which the contract puts there |
| N01 `entry_from_old_map`, N06 `old_checks_stay`, N11 `map_is_readable` | they were `not_run` before and test the contract. N11 looks for new keys and does not compare all bytes, so the comparison with v3.4 above was added |

**The two readings of the leader: agreed.**

- N03: each old criterion must stay, and a new one must be a truth of the capped cell. The contract asks for exactly this, and v3.4 adds each truth for each code cell. The first form of the check asked for an unchanged list, which no code cell can give.
- The first query of a group waits for the load inside the shared limit. Without the wait each cold start gives only gaps. The cost has an end, 18 s with the defaults, and the end stops no backend.

### Not run

- N10 `live_application`, and the A/B run.
- `K5-code-nav-full`, 55 scenarios of the setup: only on request.
- The 8 ignored tests.
- macOS and Windows: no machine.
- The variant of N03 with a changed body.

### Known limits of the contract

- A reference is not a proof of behavior. Dynamic names, templates, events and dependency injection are not seen.
- `.vue`, `.svelte` and other languages have no support.
- Rust: names from a macro or a build script are not seen. Python: names from `getattr`, `importlib` or an assignment are not followed. Go: files with `import "C"` or an inactive build tag are not loaded.
- Two sandboxes on one worktree have two backends. Bee and the agent are one system user.
- A process that is suspended between its start and its first record holds the lock while it stays suspended.

### Where the evidence is

Below `.bee/tmp/nav/`: `langmatrix/out/r6.jsonl` and `langmatrix/out/r6/` with the folder `matrix` of L11; in `live/`, `r6-affected.json`, `r6-suite-failure.log`, `r6_install.py` with `r6-install.out`, `r6-smoke.out`, and `r6-off/`. The program is `live/bin/bee.2820bfa76`.

## Round 3, commit 5f2823459

Full SHA-256: `a22f431140bb147f27adcb16017c3cea8822b41e6151cd449524d4e4ffa8b8de`. After 9b9e3f6ac only documents changed, and a forced second build gave the same bytes.

### Faults that remain

All three are in e22f45be4 too, so the repair did not bring them in.

#### 10. `empty` for a default export without a name (N06): this rejects

`src/next.ts` has `export default (n: number) => n + 1`. `tests/next.test.ts` imports and calls it. `tsconfig.json` has `include: ["src"]`.

| Step | Result |
|---|---|
| `bee nav overview --file src/next.ts` | names the symbol `default` |
| `bee nav references --file src/next.ts --symbol default` | **`empty no_reference`, `coverage=complete`**, total 0, exit 0 |
| Expected | the two uses, or `ok` with `partial` |

| Project | Function, arrow function and class, each without a name |
|---|---|
| The config leaves the importing file out | **`empty`, `complete`**, 3 of 3 |
| No config | **`empty`**, `partial` with `no_project_config`, 3 of 3 |
| The config covers the importing file | `ok`, `partial` with `position_mismatch`, total 0, 3 of 3: no false `empty`, but Bee drops the uses that the server gives |

- The contract says of a default export: the answer is then never `empty`.
- Cause, from the code: `default_export` in `text.rs` wants the words `export default` before the name. Here the name is the word `default` itself, and only `export` is before it. So the search for importers does not start.
- The fallback searches for the word `default`. It does not search for the name of the module.
- Reproduction: `third.py seen` shows the text that an agent gets, `third.py confirm` has the nine cases.

#### 11. `empty` and `complete` when TypeScript finds the module by another rule (N06)

| Case | Expected | Actual |
|---|---|---|
| `src/a.d.ts` has the default export, a file outside the config imports `../src/a` | the use, or `partial` | **`empty`, `complete`** |
| `moduleSuffixes: [".ios", ".android", ""]`, question on `Button.android.ts`, `App.ts` imports `./Button` | `partial` | **`empty`, `complete`** |

The second case is the usual form of a React Native project. An agent can read the answer as "the Android file is not used". Cause: `Module::is` in `references.rs` compares the import with the path without its last ending only. Reproduction: `third.py confirm`.

#### 12. `complete` although a use under a changed name is absent (N06)

| Case | Actual |
|---|---|
| `export { makeThing as build }`, a test outside the config imports and calls `build` | `ok`, **`complete`**, total 2, both in the own file |
| `exports.default = makeThing`, a script outside the config uses `require("../src/a").default` | `ok`, **`complete`**, total 1, in the own file |

The contract says that a use under a changed name is a use. The search for importers starts only for a default export, and it does not know the second form.

### The repairs of faults 7 to 9

| Fault | Probe | Result |
|---|---|---|
| 7, a default export with a name | `attack.py exports` | 11 of 11 |
| 8, a frozen backend with a full line | `queue`, `queuemore`, `filled` | 10 of 10; 40 callers and 40 searches end, a query after at most 16.2 s, a search after 0.40 s |
| 9, a backend without a record | `stopped`, `halted` | 20 of 20 |

### The known limit of the first record: accepted

`third.py gap` stopped the caller directly after the new process appeared, then killed it.

| Backend | Record | Result |
|---|---|---|
| runs | not yet written | ends by itself after 0.12 to 0.14 s, 4 of 4 |
| runs | written | goes on as a normal backend with its idle time, and the next query is `ok`, 4 of 4 |
| frozen by hand | written | the next query gives `timeout/start` and ends it, 4 of 4 |
| frozen by hand | not yet written | each query gives `timeout/start` after 8 s and `stop` finds nothing, 4 of 4 |

Only the last line is the limit. It needs a freeze by hand and a dead caller in the same few milliseconds. The text in `CONTEXT.md` is right and a little too strict: when the frozen process runs again, it ends by itself in less than 0.2 s.

### The matrix

The matrix with the ruling of the leader has no failed part (exit 3, 45 s). With three new parts for faults 10 to 12, N06 fails (exit 1, 71 s).

| Case | Result | Parts that pass | What does not pass |
|---|---|---|---|
| N01 | not_run | 3 of 4 | `entry_from_old_map` needs the map of v3.4 |
| N02 | pass | 4 of 4 | |
| N03 | not_run | 4 of 5 | `same_id_one_write` needs the map of v3.4 |
| N04 | pass | 7 of 7 | |
| N05 | pass | 18 of 18 | |
| N06 | **fail** | 7 of 11 | `default_export_without_a_name` (fault 10), `importer_by_a_rule_of_typescript` (fault 11), `renamed_export_outside_the_config` (fault 12); `old_checks_stay` is not_run, it needs slice 2 |
| N07 | pass | 6 of 6 | |
| N08 | pass | 6 of 6 | |
| N09 | pass | 7 of 7 | |
| N10 | not_run | 1 of 2 | `live_application` needs an application with permitted test data |
| N11 | not_run | 7 of 8 | `map_is_readable` needs the map of v3.4 |

- `default_export_outside_the_config` now needs both uses of the importing file in the answer, or `partial`. Without a config it still needs `partial`. It never takes `empty`.
- The list of reasons in the matrix has `default_export` now, as the contract does.
- The stand-in passes the new parts. `prove-matrix`: all 39 deliberate faults are caught, all 11 controls are right, 0 wrong verdicts.

### Attacks on the new code

| Attack | Runs | Result |
|---|---|---|
| An import only in a comment, a string or a template; the same name in another module | 2 | no false use, `empty` is right |
| Comments and line ends in an import, the ending `.js`, `import()`, `import =`, a type import, chains of re-exports, `imports` of `package.json`, an index folder, a file name with `[id]` | 13 | each use is there, `complete` |
| A path alias of the config, also from an extended config | 4 | the use, or `partial` with `default_export` |
| `React.lazy`, `require().default`, `.vue`, an importer that is not UTF-8, a re-export with `*`, a package of a workspace | 6 | `partial`, never `empty` |
| The hook after 3 s and 25 s without a query, after a frozen backend runs again, and without its beat file | 40 | speaks each time, at most 0.02 s |
| The hook after the end of the idle time, or while the backend is frozen | 11 | silent, starts nothing |
| The folder of the backend is moved away | 1 | all processes end in 0.5 s, the next query is `ok` |
| The caller is frozen for 2 or 12 s during a start | 7 | its own answer is `ok`, another caller gets an answer after at most 8.1 s, one backend |
| First query after a branch change: one caller, eight at once, detached, four changes, a search first | 5 | the bytes of the new branch each time, one backend, 1.9 to 3.0 s |
| `git` hangs at one of four calls | 4 | the command ends after 10.0, 20.0, 10.1 and 22.2 s, never `ok` or `empty` |
| `annotate` with a stdin that is silent, slow or closed | 5 | ends 10 s after the last input |
| The groups `hook`, `halt`, `reclaim`, `overtaken`, `late`, `line`, `part`, `fallback`, `skipped`, `stoppedline` of round 2 | 127 | all good |
| Kills of the caller: `client`, `early`, `abandoned` | 73 | all good, nothing stays |
| A folder that becomes a link: forced, and 43865 swaps with 1524 queries | 2 | no outside text or digest in an answer |

Large projects, all five at the same time, `references` on a default export:

| Project | Cold | Warm | Answer |
|---|---|---|---|
| 1651 files, 150 components behind one index | 2.5 s | 0.16 s | `partial`, 2 uses, `open_limit` |
| 3002 files, the module is named `a` | 1.8 s | 0.15 s | `partial`, 0 uses, `open_limit` |
| 120 re-exports in a chain | 2.9 s | 1.4 s | `partial`, 242 uses |
| 2000 pages, one file with 2000 `import()` | 2.0 s | 0.09 s | `partial`, 0 uses, `default_export` |
| A bundle of 1.9 MB in one line | 2.1 s | 0.3 s | `complete`, 2 of 2 uses |

### Smaller points, none rejects alone

- When `git` hangs, the reason names a wrong cause: `no_git` for a project with git, `not_listed` for a file that is listed.
- When `git grep` hangs, the second search process stays until it ends by itself. A `git` that works always ends.
- `annotate` gives `complete` when it stopped reading after 10 s of silence. A slow first line even gives `empty/no_location`. Only a line in `notes` tells it. `partial` would be right.
- A regular expression directly after `)` that holds a backtick hides a later `import()` from the search for importers. Without a config that covers the file this gives a false `empty`. It is rare.
- For a module with a common name, the first 500 files by path are searched. A use in a later file is not found, but the coverage says `open_limit`.

### Question for the contract

An alias that only a bundler knows, such as `app/lib/make` for `src/lib/make.ts` in Vite or webpack, gives `empty` with `complete`. No file that TypeScript reads explains the alias. The contract does not say if such an import names the module. A safe rule: when the last part of an import that nothing resolves is the name of the module, the coverage is `partial`.

### Numbers

Wall time of the `bee` command, one caller, one run for each project, nothing else from this verification at the same time. 16 cores, load 2.4 to 5.7. No query failed.

| Milliseconds | Runs | beehive snapshot, p50 / p95 / max | zustand, p50 / p95 / max |
|---|---|---|---|
| First query with the start | 10 | 1511 / 1634 / 1634 | 1692 / 1756 / 1756 |
| Warm `overview` | 100 | 14 / 16 / 19 | 16 / 18 / 89 |
| Warm `definition` | 100 | 16 / 17 / 20 | 18 / 19 / 22 |
| Warm `references` | 100 | 325 / 344 / 391 | 45 / 48 / 86 |

With 10 starts, p95 is the slowest one. The load was lower than in round 2, so do not compare the two tables.

| Memory after 310 queries, RSS | beehive | zustand |
|---|---|---|
| `bee nav status`, 4 processes | 719 MB | 464 MB |
| `tsserver` | 459 MB | 254 MB |
| language server | 138 MB | 90 MB |
| Python and its watcher | 119 MB | 118 MB |

### The other checks

| Check | Result |
|---|---|
| `bee verify affected --base main` | `unverified`, exit 3: all 8 planned duties passed, none was deferred; the reason is 39 gaps of the feature map, 10 pages without a `bee-map` block and 29 changed files without a behavior |
| Full test suite on this commit | 241 passed, 0 failed, 1 ignored; 43 of them are the contract tests of `bee nav` |
| Fresh onboard, and upgrade from the older program, mode off | no text, no process, no log, nothing in the runtime folder |
| One real query through the backend of the global config | `ok`, 194 uses, 66 shown, no wrong position, 2.6 s with the start; `stop` ended it |

### Not run

- The map of v3.4, the duties of slice 2, a live application and the A/B run: none is available in this base.
- macOS: no machine. The connect without a wait has its own code there, and nothing has run it.

### Where the evidence is

`.bee/tmp/nav/live/out/r3-*.txt` has the results. The new probes are `third.py <group>` in `.bee/tmp/nav/live/`: `imports`, `confirm`, `seen`, `gap`, `beats`, `callers`, `branches`, `hanging`, `stdin`, `scale-*`. `PROBE_BEE=bee.e22f45be4` runs an older program from `bin/`. The matrix before this round is in `.bee/tmp/nav/matrix/before-round-3/`.

## Round 2, commit e22f45be4

### The matrix

The matrix as the leader gave it has no failed part (exit 3, 25 s). With one part for each new symptom, N05 and N06 fail (exit 1, 68 s).

| Case | Result | Parts that pass | What does not pass |
|---|---|---|---|
| N01 | not_run | 3 of 4 | `entry_from_old_map` needs the map of v3.4 |
| N02 | pass | 4 of 4 | |
| N03 | not_run | 4 of 5 | `same_id_one_write` needs the map of v3.4 |
| N04 | pass | 7 of 7 | |
| N05 | **fail** | 15 of 18 | `frozen_backend_and_a_full_line` (fault 8), `start_frozen_in_its_first_moment` and `stop_in_the_first_moment` (fault 9) |
| N06 | **fail** | 6 of 8 | `default_export_outside_the_config` (fault 7); `old_checks_stay` is not_run, it needs slice 2 |
| N07 | pass | 6 of 6 | |
| N08 | pass | 6 of 6 | |
| N09 | pass | 7 of 7 | |
| N10 | not_run | 1 of 2 | `live_application` needs an application with permitted test data |
| N11 | not_run | 7 of 8 | `map_is_readable` needs the map of v3.4 |

### New faults

#### 7. `empty` and `complete` for a default export that the project config does not cover (N06)

The contract says: when no project config lets the server follow a default export, the answer is `ok` with `no_project_config`, and never `empty`. The code looks only for the absence of each config in the project (`references.rs:204`). A config that exists and leaves the importing file out has the same effect on the server.

`src/a.ts` has `export default function makeThing()`. The importing file has `import build from "./a.ts"` and a call of `build()`.

| Project | Expected | Actual |
|---|---|---|
| no config | `ok`, `partial` | `ok`, `partial`, `no_project_config` |
| `tsconfig.json` with `include: ["src"]`, the import is in `scripts/` | `ok`, `partial` | **`empty/no_reference`, `complete`** |
| `tsconfig.json` with `files: ["src/a.ts"]`, the import is in `src/` | `ok`, `partial` | **`empty/no_reference`, `complete`** |
| the only config is `tools/tsconfig.json`, both files are in `src/` | `ok`, `partial` | **`empty/no_reference`, `complete`** |

Tests or scripts outside `include` are common, so an agent can meet this in daily work. The fallback searches for `makeThing`, and that name is not in the importing file, so it does not help. Reproduction: `attack.py exports`.

#### 8. No end, also for `stop`, when a frozen backend has a full line (N05)

`UnixStream::connect` has no time limit (`backend.rs`, `Lines::send`), and the backend listens with a line of 32. A connection stays in the line after its caller is gone. When the backend process is frozen (SIGSTOP) and the line is full, the next connect waits for ever.

| Case | Result |
|---|---|
| 4, 8, 14, 24 or 28 callers at the same time | each ends with `timeout/start` after at most 16.2 s; the next query is `ok` |
| 32 callers | 1 has no end in 45 s, and `bee nav stop` has no end |
| 40 callers | 8 have no end in 45 s, and `bee nav stop` has no end |
| 25 searches one after the other, then one query | the query ends with `timeout/start` after 16.2 s |
| 40 searches one after the other, then one query | the query and `bee nav stop` have no end in 45 s |

The last case needs no parallel work. The hook connects at each search, keeps its 400 ms, and never ends the frozen backend. e7770d5f6 has the same fault, so the repair did not bring it in. Reproduction: `attack.py queue`, `queuemore` and `filled`.

#### 9. A backend with no record cannot be stopped, and now it blocks the worktree (N05)

The backend holds `backend.lock` from its first moment, but its record comes some 30 ms later. In that time `bee nav stop`, the mode `off` and a new start find no process to end.

| Case, the caller is gone in each | e7770d5f6 | e22f45be4 |
|---|---|---|
| The process is frozen before its record, then 3 queries | `ok`, 3 of 3 | `timeout/start` after 8 s, 3 of 3; also after `bee nav stop` |
| Caller killed 8 to 25 ms after the start, then `bee nav stop` | the backend lives, 5 of 5 | the backend lives, 5 of 5 |
| The same, then a query with the mode `off` | the backend lives, 5 of 5 | the backend lives, 5 of 5 |

The first line is new with the lock: `stop` answers `ok` with nothing stopped, each query fails, and only a kill by hand helps. The window is short, so this is rare. In the other two lines the backend is usable and has its normal idle time. Reproduction: `attack.py stopped` and `halted`. The stand-in writes the record in the caller, directly after the start of the process, and passes these parts.

### The six repairs

Each was checked with the probe that found the fault.

| Fault of round 1 | Result on e22f45be4 |
|---|---|
| 1. The fallback search waits for stdin | repaired: with an open pipe as stdin each command ends with the right text |
| 2. `empty` for a tracked file that is ignored | repaired: 2 of 2 uses, with and without a config, and a `git grep` command joins the fallback |
| 3. `ok` with the version of other bytes | repaired: 0 of 201 `ok` answers in 3801 queries on a file that changes all the time |
| 4. Text from outside through a swapped folder | repaired: 24 queries with a forced swap, all `stale`; 3856 queries during 96174 swaps by chance, no outside text or digest |
| 5. A caller killed early breaks the next query | repaired: 40 of 40 next queries `ok` |
| 6. A start that hangs has no end | repaired: 3 of 3 end by themselves, at most 8.3 s after the kill with `start_secs` 8 |

The new contract lines: the query limit holds over all requests (with 1.5 s for each request and a limit of 3 s, `definition` and `references` give `timeout/query` after 3.4 and 5.2 s, the cleanup included). One read holds. The default export holds only without any config, see fault 7.

### Attacks that the product held

| Attack | Runs | Result |
|---|---|---|
| Kill of the caller, 0.02 to 2.05 s after the start | 30 | 30 next queries `ok`, one backend |
| Kill of the caller and Python; also with a server that ignores its end | 44 | nothing stays after at most 2.1 s, or after the next `bee nav` |
| Kill of Python, its watcher, the language server or `tsserver` at 5 moments of a start, the caller lives | 20 | the next query is `ok` and one backend lives, each time |
| 48 first queries at the same time in two worktrees | 1 | 48 `ok` with the bytes of the own worktree, two backends; only the two Python processes hold the lock |
| 8 first queries at the same time | 6 | 48 of 48 `ok`, one backend each time |
| `stop` 4 to 900 ms after a start, the caller lives | 12 | nothing breaks; up to 30 ms `stop` finds nothing and the query is `ok`, later the query gives `backend_failed` |
| A frozen backend with a record, one caller | 2 | `timeout/start` after 14 to 16 s, then `ok` |
| A query during the end of a backend whose query hung | 30 | `ok`, one backend |
| A server that is ready before, near and after `start_secs` + 1 | 12 | `ok` or an honest `timeout/start`, never two backends |
| The hook with a frozen or a busy backend | 2 | silent after 0.40 s, exit 0 |
| Fallback commands from a subfolder, a sister folder and a linked folder; names with quotes, spaces, a line end, `$(…)`, `*`, `[id]`, a first `-`, `:(top)`, `$`, and a name that is not ASCII | 45 | each command finds the name; no name was run as a command |
| References over 1502 files, a symbol with uses in 375 files, the default limits | 16 | all `ok`; `references` cold 2.3 to 3.0 s with the start, warm 0.6 to 0.8 s |
| Fresh onboard and upgrade, mode off | 2 | no text, no process, no log |

### A risk in the contract: 3 s for the whole command on a busy machine

The code does what the contract says. The effect is large when other work slows the machine:

| Warm `references` on the beehive snapshot | e7770d5f6 | e22f45be4 |
|---|---|---|
| Load near 31 from other work, both programs in turn | 5 of 5 `ok`, p50 3.1 s | 0 of 5 `ok`, `timeout/query` after 7.1 to 9.2 s |
| 16 and 32 busy loops, both programs in turn | 49 of 49 `ok` | 49 of 49 `ok` |

A timeout also stops the warm backend, so the next query starts cold and is slower. In one run of 100 queries this gave two timeouts in sequence, and the session was paused: 67 more queries got `backend_paused`. Raising the default of `query_secs` would lower this risk. That is a choice for the contract.

### Numbers

Wall time of the `bee` command, one caller. The machine has 16 cores, and other work gave a load of 8 to 36, more than in round 1. So compare the programs only in the table where they ran in turn.

| Milliseconds, e22f45be4 | Runs | beehive snapshot, p50 / p95 / max | zustand, p50 / p95 / max |
|---|---|---|---|
| First query with the start | 10 | 1580 / 1851 / 1851 | 1670 / 1802 / 1802 |
| Warm `overview` | 100 | 15 / 17 / 18 | 16 / 19 / 22 |
| Warm `definition` | 100 | 18 / 19 / 34 | 18 / 21 / 22 |
| Warm `references` | 100 | 712 / 2223 / 3070 | 46 / 53 / 100 |

The beehive numbers are from two runs. The first run had more load: start 4244 / 4439, `overview` 47 / 59, `definition` 60 / 80. The second run is the one with the pause above, so its `references` line has no meaning, and the table takes that line from the first run.

| Milliseconds, both programs in turn, p50 / p95 | Runs for each | e7770d5f6 | e22f45be4 |
|---|---|---|---|
| First query with the start | 10 | 1583 / 2102 | 1587 / 2868 |
| Warm `overview` | 60 | 121 / 225 | 121 / 248 |
| Warm `definition` | 60 | 20 / 46 | 20 / 39 |
| Warm `references` | 60 | 283 / 539 | 278 / 526 |

The repair did not make a warm query slower. With 10 starts, p95 is the slowest one.

| Memory after 310 queries, RSS, e22f45be4 | beehive | zustand |
|---|---|---|
| `bee nav status`, 4 processes | 768 MB | 460 MB |
| `tsserver` | 510 MB | 251 MB |
| language server | 137 MB | 90 MB |
| Python and its watcher | 120 MB | 117 MB |

### `bee verify affected --base main`

Conclusion `unverified`, exit 3. All 8 planned duties passed, none was deferred. Clippy and the full test suite are green on e22f45be4. The reason is 39 gaps of the feature map, as in round 1.

### Judgment on the matrix

- The change of the leader at `cases.py:666` is right. `rg` prints files in any order, and the part asks if the command ends and finds the same lines. The order says nothing about that.
- That part had a hole: two empty outputs were equal. It now also needs exit 0 and some output. The product passes.
- Four new parts: three in N05, one in N06. The stand-in passes them.
- `prove-matrix <out dir> 8`: all 39 deliberate faults are caught and 10 of 11 controls are right. The control N06 hit a `timeout/query` at a load near 45. Alone it has no failed part.

### Not run

- The map of v3.4, the duties of slice 2, a live application and the A/B run: none is available in this base.
- macOS: no machine. The repair of fault 4 has its own code there (`F_GETPATH`), and nothing has run it.

### Question for the contract

`rg` skips what `.ignore` and `.rgignore` name, and git lists those files. In such a project the fallback finds no use in them. The contract does not say if the fallback must.

### Where the evidence is

`.bee/tmp/nav/live/out/r2-*.txt` has the results. The new probes are `attack.py <group>`, `load.py`, `tail.py` and `pair.py` in `.bee/tmp/nav/live/`. `PROBE_BEE=bee.e7770d5f6` runs the old program, which is kept in `bin/`. The matrix before this round is in `.bee/tmp/nav/matrix/before-round-2/`.

## Round 1, commit e7770d5f6

Program: commit e7770d5f6, built with `bash scripts/own-profile.sh cargo build --release --manifest-path packages/bee-rs/Cargo.toml`, SHA-256 `fd6ef1a2…eeb1`, with the real SWELSP. Date: 2026-12-26, on Linux. The writer of this page did not write the product code.

**Result: rejected.** The matrix that the leader handed over has no failed part in three runs. Own cases then found six faults against the contract. Each is now a part of the matrix, so N05, N06, N08 and N09 fail until the product changes.

### The matrix

Command: `python3 -I .bee/tmp/nav-plan/realmatrix.py .bee/tmp/nav/live/bin/bee snav6-7 --jobs 4`. Exit 1, 49 s.

| Case | Result | Parts that pass | What does not pass |
|---|---|---|---|
| N01 | not_run | 3 of 4 | `entry_from_old_map` needs the map of v3.4 |
| N02 | pass | 4 of 4 | |
| N03 | not_run | 4 of 5 | `same_id_one_write` needs the map of v3.4 |
| N04 | pass | 7 of 7 | |
| N05 | **fail** | 12 of 15 | `fallback_in_an_agent_shell` (fault 1), `start_after_an_early_kill` (fault 5), `abandoned_hanging_start` (fault 6) |
| N06 | **fail** | 5 of 7 | `listed_but_ignored` (fault 2); `old_checks_stay` is not_run, it needs slice 2 |
| N07 | pass | 6 of 6 | |
| N08 | **fail** | 5 of 6 | `edit_during_the_start` (fault 3) |
| N09 | **fail** | 6 of 7 | `folder_becomes_a_link` (fault 4) |
| N10 | not_run | 1 of 2 | `live_application` needs an application with permitted test data |
| N11 | not_run | 7 of 8 | `map_is_readable` needs the map of v3.4 |

### Faults in the product

#### 1. The fallback search never ends in the shell of an agent (N05)

The contract says that a user can run the fallback commands as they are. For a symbol the command is `rg -n -w -F -- 'name'`, with no path. Then `rg` reads its stdin when that is a pipe or a socket, as it is in the Bash tool of an agent.

| stdin | Expected | Actual |
|---|---|---|
| a socket, in the Bash tool of this session | the matches | no output, stopped by a 4 s limit |
| an empty closed pipe | the matches | exit 1 and no match, which reads as "no use" |
| `/dev/null` | the matches | the matches |
| any, with the path `.` added | the matches | the matches |

The command is made at `verbs/nav/model.rs:388`. The matrix gave each command `/dev/null`, so it did not see this.

#### 2. `empty` for a symbol that has uses (N06, D5)

`empty` is allowed only when the text of the project has no other use of the name. In a project without a TypeScript config, a file that git tracks although `.gitignore` matches it holds an import and a call.

- Expected: not `empty`, and the file named in the answer.
- Actual: `empty/no_reference`, `total` 0, `unconfirmed` empty, coverage `partial` with only `no_project_config`.
- Cause, from the code: the files come from `git ls-files -co --exclude-standard`, which lists that file. The text search is `git grep --untracked` (`definition.rs`, `holders`), which skips it.
- The fallback `rg` skips it too. With a `tsconfig.json` both uses are found.

#### 3. `ok` with the version of other bytes (N08)

`document.version` comes from a first read. The outline and the text come from a second read, and only the second read is checked again at the end.

- Reproduction: start `overview` with no backend and change the file after 0.4 s.
- Expected: `stale/content_changed`, or the version of the bytes that the symbols come from.
- Actual: `ok`, `complete`, the symbols of the new bytes and the version of the old bytes.
- With a warm backend and a file that is replaced each 4 to 14 ms, 423 of 1269 `ok` answers had the version of other content.

#### 4. Text from outside the root when a folder becomes a link (N09)

Rust opens the file and then checks its path. Python checks the path and then opens it. Neither ties the check to the open file.

| Schedule | Result |
|---|---|
| forced: the folder is a link at each open and a folder at each check | `definition` gives `ok`, `complete` and the text of the file outside |
| by chance: 49531 swaps in 35 s, 2000 queries | no answer had the outside text; 18 had the digest of the outside file, 3 of them `ok` |
| the file itself is swapped, not its folder | no outside text and no digest, forced or by chance |

The forced case uses a preload library that swaps two names around each open. It changes no byte of `bee`. The swap needs a program with the rights of the user, so this is a race and not an open door. The contract still says that Bee never reads such a file.

#### 5. A caller killed early makes the next query fail (N05)

A kill in the first 30 ms of a start leaves a Python process that no record names yet. The next query starts a second one, the two share one folder, and the query gives `error/backend_failed`.

- Kills each 4 ms from 6 to 82 ms: 8 of 40 next queries failed, all after a kill at 6 to 26 ms. The query after that was `ok` each time, and no process stayed.
- Expected: `ok`. The failure also counts toward the pause of the session, which needs two in sequence.

#### 6. A start that hangs has no end when its caller is gone (N05)

Only the caller holds the start limit. The idle time counts only after the start. So when the caller is killed while the server hangs in its start, nothing ends the processes.

- Reproduction: a language server that never answers, `idle_secs` 3, SIGKILL of the caller after the server appears.
- Expected: the backend ends itself.
- Actual: two Python processes and the server were alive after 60 s, in 3 of 3 runs. The probe stopped there, so the real end is not known.
- The next `bee nav` command ends them, also with the mode `off`.

### Break attempts that the product held

| Attempt | Runs | Result |
|---|---|---|
| N05: kill of the caller, 0.02 to 2.05 s after the start | 30 | 29 next queries `ok`, 1 is fault 5; one backend, nothing stays |
| N05: caller and Python killed, 0 to 1.15 s after Python appears | 24 | each process gone after at most 0.11 s; 7 of the kills met a live server |
| N05: the same with SIGKILL, SIGTERM or SIGINT for Python and a server that ignores its end | 18 | each process gone after at most 2.13 s; 13 met a live server |
| N05: Python and its watcher both killed, the server ignores its end | 2 | the server stays, and the next `bee nav stop` ends it, as the contract says |
| N05: the starting caller is killed while another waits for the lock | 6 | the waiting one gets `ok`, one backend |
| N05: `bee nav stop` during a start | 6 | nothing stays; the starting query gives `error/backend_failed` |
| N04: eight first queries at the same time | 6 | 48 of 48 `ok`, one backend each time |
| N04: `GIT_DIR` or `GIT_INDEX_FILE` of another worktree in the environment | 2 | the answer of the own worktree |
| N04: `GIT_DIR` and `GIT_WORK_TREE` of another worktree | 1 | `error/outside_root` |
| N04: the working folder is a link to the worktree | 1 | right answer, the same backend |
| N04: a re-export file changes just before the query | 14 | the new target each time |

### The other checks

| Check | Result |
|---|---|
| Grep on one file, relative or absolute path, with context lines | the hook names the right method; it is silent for other text and for the count mode |
| Alias chain through two files, `references` from the declaration | 2 uses; the later names are left out with `position_mismatch`, or `no_project_config` without a config |
| Alias chain, `definition` from the last name | `ok`, no declaration, `partial`; Bee does not follow the chain |
| Default start limit, 8 s | `timeout/start`, exit 6, after 10.0 s with the cleanup |
| Default query limit, 3 s | `timeout/query`, exit 6, after 4.9 s with the start and the cleanup |
| `timeout` and `stale` as text and as JSON | exit 6 and exit 4, with the reason |
| A line of six callers, 1.5 s each, limit 2 s | 2 `ok`, 4 `timeout/busy`, the backend stays |
| Fresh onboard, and upgrade from 2.140.0 of main, mode off | no text for a leader or a worker, no process, no log, nothing in the runtime folder |
| Control of that: mode auto with programs | the text is there for the leader and the worker; it has 78 words |

### Numbers

Wall time of the `bee` command, one caller, one run for each project. The machine has 16 cores and other work ran on it, with a load of 4 to 9, so the highest values can hold noise.

| Milliseconds | Runs | beehive snapshot, no tsconfig, p50 / p95 / max | zustand, p50 / p95 / max |
|---|---|---|---|
| First query with the start | 10 | 2068 / 2943 / 2943 | 1892 / 3381 / 3381 |
| Warm `overview` | 100 | 14 / 16 / 18 | 17 / 19 / 95 |
| Warm `definition` | 100 | 18 / 20 / 23 | 19 / 20 / 21 |
| Warm `references` | 100 | 341 / 621 / 766 | 47 / 50 / 92 |

No query in these runs failed. With 10 starts, p95 is the slowest one.

| Memory after 310 queries, RSS | beehive | zustand |
|---|---|---|
| `bee nav status`, 4 processes | 713 MB | 465 MB |
| `tsserver` | 456 MB | 257 MB |
| language server | 135 MB | 89 MB |
| Python and its watcher | 119 MB | 118 MB |

### `bee verify affected --base main`

Conclusion `unverified`, exit 3. All 8 planned duties passed, none was deferred. Clippy and the full test suite are green on e7770d5f6. The reason is 39 gaps of the feature map: 10 pages have no `bee-map` block and 29 changed files belong to no behavior.

### Judgment on the matrix

The three changes of the leader agree with the contract:

- Empty coverage reasons for a state that is not `ok` or `empty`: the contract says this.
- The reason `no_declaration`: it is in the closed list.
- The watcher is not a second backend: it is a child of the first Python process, and a real second backend is not.

Repairs in this round:

- One part for each of the six faults above.
- `complete` coverage with reasons is now a fault. The product passes.
- `text_match_through_link` now needs `ok`. It accepted any state before, so `stale` passed.
- The stand-in reads a file only when the open file is the checked path, gives `stale` when the file changed, and ends a start that hangs.

`prove-matrix <out dir> 6` on the finished matrix: all 39 deliberate faults are caught, all 11 controls on the stand-in are right, 0 wrong verdicts.

### Not run

- The map of v3.4, the duties of slice 2, a live application and the A/B run: none is available in this base.
- macOS: no machine.

### Questions for the contract

- `query_secs` counts for each request to the backend, not for the command. With a server that takes 1.5 s for each request, `references` took 7.6 s with a limit of 3 s and gave `ok`. The contract does not say which one it means.
- A default export that is used under another name, in a project without a config, gives `empty`. The text has no other use of the name, so the rule holds, but the symbol has a use.

### Where the evidence is

Outside the shipped tree, on this machine: `.bee/tmp/nav/live/` has the programs and `out/` their results. Run one with `bash .bee/tmp/nav/live/run <file> <group>`: `kills.py client|python|hung|early|abandoned`, `race.py natural|forced folder|file`, `limits.py`, `semantics.py`, `mix.py`, `onboard.py`, `perf.py bee|zustand`. The matrix before this round is in `.bee/tmp/nav/matrix/before-snav-6/`.
