# Delivery: risk-based-verification

Beehive v4.0, PRD revision 1.0. Branch `wt/risk-based-verification`, base `b86347a91`. Merged into main at `7b60808ff` and released as 2.146.0 (`86940db8b`).

## What changed

1. **Evidence.** A test record names the checkout and the content that ran. The merge door refuses other content. A cap with `green:unit` or `green:red-first` needs a run that bee recorded (`bee test --cell <id>`). Zero tests is red in each scope.
2. **Guidance.** A useful unit test is allowed and none is owed. The worker prompt gives the small scope rule and at most one feature page. The tester writes its risks before it reads a report.
3. **Build folders.** `bee worktree caches` lists them as active, gone or unknown. A merge or a prune names the folders that a closed checkout leaves. bee deletes none.
4. **Upkeep.** The kind `verification` of `bee upkeep due` is off by default. It folds repeated faults into one cause at one source and files no ticket.

## Commits

| Cell | Commit | Work |
|---|---|---|
| rbv-1 | `297eb6178` | content in the test record, merge door |
| rbv-4, rbv-9 | `dfefeec2f`, `e8cfd6876` | list of build folders, also those of workers |
| rbv-2, rbv-10, rbv-15 | `91af3f2d7`, `10d673509`, `7b47fc1fd` | cell run and cap, ignored config, each commit of a cell |
| rbv-3, rbv-11 | `ebfe81395`, `ecc5aa796` | guidance, and the worker brief that allows the new command |
| rbv-5, rbv-6 | `12a2b38be`, `52086f299` | verification upkeep, due row and states |
| rbv-12, rbv-14 | `f37f20677`, `1c8a9b710` | repair of cause UC-527e129372 |
| rbv-8, rbv-13 | `c30594561`, `5d3a353bc` | knowledge pages, build folder in the record |
| rbv-7, rbv-16 | `25a2e9330`, `292a95d46` | two independent checks |
| rbv-17 | `8f1daa688` | repair of the drive script |

## Evidence

- Independent check: [rbv-7](reports/rbv-7.md) rejected one point (F1) and [rbv-16](reports/rbv-16.md) verified its repair.
- `control-bee drive --full`: 13 of 13 on this branch. Main fails 3 of 13 with the old script, before the cap and the close.
- `bee test --affected --base main` takes the full suite, because `router.rs` is a shared path. The result on the last content is in the closing report of the leader.

## The real upkeep runs

They ran on the Lenovo host with the program of this branch, in the background, on 2027-01-01 (UTC).

| Start | End | Feature | Model calls | Result |
|---|---|---|---|---|
| 16:25:39 | 16:26:34 | swelsp-navigation | 1 | no cause; the reply gives its reasons |
| 16:26:51 | 16:27:49 | swelsp-navigation | 1 | one cause, UC-527e129372 |
| 16:27:49 | 16:27:49 | three other features | 0 | each run stopped at the waiting cause |

The backlog, the capture queue and the deferred queue had the same hash before and after.

**The cause.** The sync door of a cap judged the files of the newest commit of the shared worktree, also when another cell made it. The leader met the same fault in this feature: the cap of rbv-10 was refused for files of rbv-3. It is repaired one time at its source. Its state is `fixed`, not `checked`: that needs the repair in main and a comparable job after it.

## After the release

- **Windows.** The first Windows run of the branch failed on three unit tests whose fixtures used Linux paths. `rbv-windows-fixtures` (merge `f271065a3`) repaired them and moved the new code to `dunce::canonicalize`. CI and Windows are green on the release commit.
- **A real worker** ran `bee test --cell` for rwf-1, and `bee cells finish --from-job` read that record: `proof_run` is on the cell.
- **Upkeep with the published program** ran for this feature in 72 seconds: one model call, two new causes, UC-da1cc4859f (one `--sync-ack` turns off every check of the cap sync door) and UC-e690f7e285 (`decisions log` takes a contract with no `contract:<name>` tag). Both wait for a code repair.
- **The switch** `verification_upkeep.enabled` is on for this project, with `since` at the merge.

## Limits

- **The schedule does not start this kind on the host.** The waggledance config there has no `[upkeep]` section. Its daily dry run of 2027-01-01 sees the kind and says `not run daily: fix-at, eval, ci, verification`. The owner of that config must add it.
- A worker with shell access can write a false record by hand. The checks stop a false claim and a run on other content.
- bee looks for the commits of a cell in the last 50 commits only.
- Content inside a submodule is not in the recorded tree.
- After the merge and a release, a record made by an older program asks for one new run at the merge door.
- UC-527e129372 stays `fixed`: no later job met the condition that two cells share one worktree, so nothing proves it `checked`.
- On Windows `bee worktree caches` can show a folder as unknown, because Git Bash and the program spell the owner path in two ways. It then never counts as reclaimable.

## Rollback

`verification_upkeep.enabled` set to false, or left out, stops upkeep. A revert of the merge commit removes the rest. Older programs ignore the new fields of the record.
