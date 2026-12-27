# Delivery of the automatic feature map (v3.4)

This page records what was built, how it was checked and what stays open.
The candidate is `7cb99efae` on `wt/auto-feature-map`. The base is main at `e3da8979e`, release 2.140.0.
Later commits on the branch change documents only.
The independent verifier accepted this commit in round 8. The verifier wrote none of the repairs.
Nothing is pushed, merged or released.

## State

The verdict on this repository was `unverified` because its own map had 31 changed files with no behavior. Now each file has a behavior and a check, and `verify affected --base main` on `7cb99efae` is `verified`: 67 of 67 checks, no open gap, full suite green. The crate has 337 passed tests and 0 failed.

The budget of the stage affected (180 s) does not decide the verdict. `verify/mod.rs` adds the line `over_affected_budget` to the reasons and still runs each check; `judge.rs` reads only failed or missing checks, the tests and open gaps. The declared costs of the 17 different commands are 886 s. They took 129 s in the run on `37adf7819`, where the cache of the dependencies was warm and bee itself was compiled one time. The whole run on `7cb99efae` with all tests took 221 s. A cold cache was not measured.

## Call paths

| Step | Path |
|---|---|
| Onboarding | `bee onboard --apply` → `onboard/` → the index of areas, no page |
| Dispatch | `bee dispatch prepare` → `drivers/prepare.rs` → `lifecycle/draft.rs` → the block `Prove these behaviors:`; no write |
| Cap | `bee cells finish` → `cells/duties.rs` → `lifecycle/mod.rs` → `lifecycle/apply.rs` → `lifecycle/swap.rs` → a commit of the map only |
| By hand | `bee verify map [--proposal <file>] [--apply]` → the same functions |
| Affected | `bee verify affected --base <ref>` → `verify/plan.rs` with `decided.rs` → `judge.rs` |
| Merge | `bee worktree merge` → `integration_queue.rs` → `worktree/dead_merge.rs` → `worktree/map_merge.rs` → render |
| Close | `bee close` → one row in the deferred queue |
| Upkeep | a request in chat, or `bee upkeep due --kind verify` → `bee verify upkeep` → `verify/upkeep.rs`, which names in `next` each step of the repair |
| Hints | `cells add` and `dispatch prepare` name a new behavior id and the present ones (`map_action.reuse`); the cap and `next` of affected name the criteria of a behavior with fewer checks than criteria |
| Entry points | `lifecycle/symbols.rs`, a scanner of bee with no language server |

## Source and rendered diff

- Source: `git diff e3da8979e..7cb99efae -- packages/`
- Rendered: `git diff e3da8979e..7cb99efae -- .bee .agents .claude .claude-plugin .codex-plugin docs/history/codex-harness-hardening/release-manifest.json`
- Contract: `docs/history/auto-feature-map/CONTEXT.md`, contract `verify-v34`.

## How to read the tables

- **Driven:** a script runs the real program on a sample project outside this repository.
- **Live agent:** a real `claude -p` session does the task.
- **Rendered:** only the prompt or the page was made and read.
- `R1` is `.bee/tmp/afm/final3/results.jsonl` with `proof-final3.log`; `report-1.md` has its summary. `R2` is `.bee/tmp/afm/final4/`; `report-2.md` has its summary. Both are local scratch files, not in git.
- `report-1.md` to `report-8.md` are the eight rounds of the verifier. They are in `evidence/` beside this page. The live samples of these rounds are installed with `--repo-hooks`, because a real project gets the hooks from the plugin.
- The commits after `3d54b1038` change texts, tests, the links of the map, `next` of upkeep and two hints. No one changes the merge, the write of the map, the judge or the install. For each kept result the verifier gives the reason in `report-4.md` to `report-8.md`.
- `d0b829ec4` is older. The verifier kept its results only where no later commit touches the code.

## Cases of v3.4

| Case | Result | Way | Commit | Evidence |
|---|---|---|---|---|
| H45 | pass | driven: cli | 3d54b1038 | R1 |
| H46 | pass | driven: web_api | 3d54b1038 | R1 |
| H47 | pass: the page has checks that author and editor get 403 and that the CEO may return a draft; when the right is broken in a copy, the two checks fail and affected is `rejected` | driven: web_api; live agent | 7cb99efae | `report-8.md`, session `h47-5` |
| H48 | pass: the old id stays, with the new entry point, two criteria and three checks; no CRM file changed | driven: web_api; live agent | 7cb99efae | `report-8.md`, session `h47-5` |
| H49 | pass | driven: cli | 3d54b1038 | R1 |
| H50 | pass: 2 notifications before, 1 after | driven: worker; live agent | 3d54b1038, 37adf7819 | R1, `report-4.md` |
| H51 | pass | driven: web_api | 8baf1cc63 | `report-7.md` |
| H52 | pass | driven: web_api | 3d54b1038 | R1 |
| H53 | pass | driven: web_api | 3d54b1038 | R1 |
| H54 | pass | driven: cli | 3d54b1038 | R1 |
| H55 | pass; no live session on 37adf7819 started a stack, a browser or a full suite in DEV | driven: worker; traces of live agents | 3d54b1038, 37adf7819 | R1, `report-5.md` |
| H56 | pass | driven: all three | 3d54b1038 | R1 |
| H57 | pass | driven: all three | 3d54b1038 | R1 |
| H58 | pass | driven: all three | 3d54b1038 | R1 |
| H59 | pass | driven: all three | 3d54b1038 | R1 |
| H60 | pass | driven: all three | 3d54b1038 | R1 |
| H61 | pass | driven: all three | 3d54b1038 | R1 |
| H62 | pass | driven: all three | 3d54b1038 | R1 |
| H63 | pass | driven: all three | 3d54b1038 | R1 |
| H64 | pass: one request in chat, and the agent did the upkeep through the commands of bee | driven: all three; live agent | 7549a356e | `report-6.md`, session `h64-3` |
| P13 | pass: checks for the JSON and for the old text | live agent | 37adf7819 | `report-5.md`, session `p13-7` |
| P14 | pass for a change of model, sonnet to opus; the change of runtime is not_run | live agent | 7cb99efae | `report-8.md`, session `h47-5` |
| P15 | pass | driven: web_api | 3d54b1038 | R1 |
| P16 | pass: the map reached the cap, the page has two checks, affected is verified | live agent | 37adf7819 | `report-4.md`, session `p16-9` |
| P17 | pass | live agent | d0b829ec4 | `final2/live-p17-2.json` |
| P18 | pass for a fresh install, an upgrade, a dispatch again and a resume | driven: web_api; live agent | 3d54b1038, 37adf7819 | R1, `report-4.md` |
| SP1 | pass | driven: cli, no language server | 3d54b1038 | R1 |
| SP2 | pass | driven: web_api, no language server | 3d54b1038 | R1 |
| SP3 | pass | driven: web_api, no language server | 3d54b1038 | R1 |
| SP4 | pass | driven: web_api, no language server | 3d54b1038 | R1 |
| SP5 | pass | driven: all three, no language server | 3d54b1038 | R1 |

## Cases of v3.3 again

| Case | Result | Way | Commit | Evidence |
|---|---|---|---|---|
| H10, H22, H23, H24, H25 | pass, each | driven | d0b829ec4 | `.bee/tmp/old/h01-final2.log` |
| H26 | 1 of 17 checks differs on purpose: upkeep is not due for an old page with no block (D12) | driven | d0b829ec4 | `.bee/tmp/old/h01-final2.log` |
| H33 to H42, H44 | pass, each | driven | d0b829ec4 | `.bee/tmp/old/h33-final2.log` |
| H43 | differs on purpose: a page that goes away needs a decision (D6, D7). It passed with a decision on the first candidate only | driven | d0b829ec4 | `.bee/tmp/old/h33-final2.log` |
| P01, P02 (form P02B), P05, P07 | pass, each | live agent | 8b9d113e4 | R2 |
| P03, P04 | pass, each | driven | d0b829ec4 | `.bee/tmp/old/h01-final2.log`, `h13-final2.log` |
| P06 | pass | rendered for claude and codex | 8b9d113e4 | `.bee/tmp/afm/p06-final4.log` |
| P08, P09, P10, P12 | pass, each | live agent | 8b9d113e4 | R2 |
| P11 | pass: the cheap command, no stack | live agent | f8b764290 | `.bee/tmp/afm/final5/P11-new-final5.json` |

## Did not run

These are not counted as passed.

| Case | Reason |
|---|---|
| P06 and P14 with a live codex agent | only the prompt was rendered; the program changes the model, not the runtime |
| H44, live part | no program starts it |
| Time measures on the last commits | measured on d0b829ec4 only |
| Close after a killed cap, on the last commits | held on d0b829ec4; the merge code changed later |
| macOS and Windows | no build and no run |

## Faults that were found and repaired

| Fault | Before | After |
|---|---|---|
| A chat request to maintain the checks ends at a locked skill (H64) | no repair | `bee verify upkeep` names each step, and a live agent did them |
| A live agent makes a second behavior for one more way in (H48) | 2 of 2 sessions | 2 of 2 sessions keep the old id after the hint |
| A page has a criterion with no check, and bee says nothing (H47) | 1 of 4 live sessions with hooks | the cap and affected name the criteria |
| 31 changed files of this repository have no behavior in its map | `unverified` | each has a behavior and a check |
| A line that a person saves while bee writes a page is lost | 12 and 9 of 200 lines | 0 of 800 |
| The same in the rendered copies | 4 to 7 of 400 for each kind | 0 of 800 |
| The same during a merge | 235 of 864 | 0 of 288 lost by bee |
| A killed merge blocks each later merge | the queue stayed blocked | 132 of 132 kill points land with one command |
| A merge replaces a link of the project by a folder | the second merge was refused | the link stays, for two targets |
| Bee refuses the map of a worker for its form | 6 of 8 | 0 of 4 |
| A test of the merge queue fails at times | 20 of 80 runs | 0 of 80 |

## Measures

p50 in ms on `d0b829ec4`, 2.140.0 → candidate, n = 3 for each value, n = 10 for orient.

| Step | cli | web_api | worker |
|---|---|---|---|
| Dispatch prepare, first task | 114 → 256 | 408 → 290 | 113 → 259 |
| Cells finish, first task | 55 → 271 | 349 → 299 | 55 → 307 |
| Cells finish, second task | 54 → 372 | 347 → 411 | 54 → 370 |
| Worktree merge, first task | 497 → 610 | 504 → 626 | 507 → 627 |
| Worktree merge, second task | 503 → 619 | 504 → 639 | 503 → 632 |
| Orient | 7 → 24 | 7 → 26 | 7 → 25 |

The program makes no LLM call and starts no environment for the map.
A fresh install and an upgrade from 2.140.0 held 17 of 17 checks on `3d54b1038`.

## Limits

- **Maps from workers.** A worker can leave out the map or its check. Bee then names the gap and acceptance stays `unverified`. A leader that writes its own short prompt makes this more likely.
- **Old copies.** A rendered copy that is older than 50 versions, or that git stored with `core.autocrlf`, stays old and is named.
- **Old programs.** Release 2.140.0 cannot read a page that has `entry_points`. Four pages of this repository have it.
- **After a kill.** The next merge waits about 30 s. A kill during the cleanup of a worktree needs the commands that the refusal names.
- **Lines and git.** `git merge` itself can overwrite a line that is saved in the same moment. An editor that saves an old text can overwrite its own line.
- **Constant saving.** Bee refuses many writes while a program saves the same page without a pause.
- **Git version.** The merge of pages needs git 2.38 or later. An older git gives the usual conflict.
- **History.** Bee looks at the newest 5000 commits for a baseline.
- **Moved functions.** A function that moved, got a new name and changed its body gives the gap `entry_unresolved`. No command replaces an entry.
- **Linked copies.** `verify map --apply` in main with a linked folder of copies was not checked, nor a branch that adds or removes the link.

- **Verified and criteria.** `verified` means that each check on the map passed. Bee counts checks against criteria; it cannot tell if a check really shows its criterion. With as many checks as criteria it says nothing. Read the criteria of a refused right and look for its check.
- **The hint about few checks.** One check that shows all criteria still gets the hint. It changes no conclusion. In the last live run a rule for a page with no check gave H47 its checks in the first session; a live agent followed the new hint in the second session. No live run repeated the exact form of the failure of round 7; a driven case did.
- **Id of a check.** When a worker gives a new check the id of a present one, bee keeps the approved `expect` but writes the new `run` into the old check. The comparison with the base reports it. One live leader saw it and put it back.
- **Hint about the id.** `cells update` is refused on a claimed cell, and the hint does not say that the cell must be released first. A new `line` of a worker replaces the old one in the block.
- **Renamed driver.** Upkeep does not see a renamed driver that only a `run` value names, until a new full run.
- **Commit after upkeep.** `next` says to commit the repair. With hooks on, that commit needs an open feature.
- **Runtimes.** Only Claude works on the test machine. No case ran with a live Codex agent. To try it, log in to Codex on this machine; then P06 and the change of runtime in P14 can run.
- **A paused merge.** A merge process that is paused in the short time when it holds the queue lock makes another merge report a busy lock, also after that merge landed. Let the paused process go on, then run the merge again.
- **Weak links in the map.** No check reads `list`, `claim` and `release` of the deferred queue; the verifier ran them one time by hand. A wrong flag of a verb in `registry_payload.json` is not proven by its two checks.
- **Reproduction in DEV.** For a bug that shows only after a kill, a live worker ran `recover.js` (kill and restart, under one second) in DEV. The matrix marks this script as e2e.
- **Leaders and prompts.** A leader can shorten the prompt of a worker, and the worker then returns no map. In one live run a leader merged into the local main without a word on it in the approval, with `gate_bypass` full.

## Recovery

- Stop the writes: set `feature_map.write` to `off` in `.bee/config.json`. Bee still shows the actions.
- Go back to 2.140.0: install that release. For this repository, restore the four pages from before `6eafe7ff2`: `git checkout 6eafe7ff2~1 -- .bee/verify/verify-app/features`.
- After a killed write: `bee verify map --apply`. After a killed merge: run the same merge again.
