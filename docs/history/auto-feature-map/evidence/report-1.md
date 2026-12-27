# afm-9, third independent run: the repairs hold, but `verify affected` is rejected by a race in one test

**Result.** B11 is repaired, and the matrix ran with exit 0 (47 pass, 0 fail, 4 not_run). Bee lost no saved line, no kill point stops a later merge, and no link changes. None of the blocking conditions of the cell is met. I changed no product code.

**One thing needs your decision before the merge.** The one run of `bee verify affected --base main` ended `rejected`, exit 1. One test of the contract `map-contract` failed. The cause is a race in the test, not a fault in bee (see "Verify affected"). I did not run `affected` again, so there is no `affected` run on this commit without a failed check.

- **Candidate:** `3d54b10385699655ed74a3b4145b952c5c840e8d`, the same at the start and at the end, with no tracked change.
- **Program:** `.bee/tmp/afm/bee-final`, sha256 `cc49a5128bf8a2c9...`, built from that commit through `own-profile.sh`.
- **Proof command:** exit 0, 22.9 s. Log: `proof-final3.log`.
- Log names below are in `.bee/tmp/afm/`. Folders in `/tmp` are on a memory disk and go at a restart.

## The repairs and the merge code

| Point | Result | Way | Commit | Evidence |
|---|---|---|---|---|
| B11, link to `.agents/skills` | pass, 9 of 9. Both merges land. In each merge commit the link has mode 120000, and the page and its copy are there at the real path | driven | 3d54b1038 | `final3-links.log`, `final3-links-look.log` |
| B11, link to `shared/skills` (tracked) | pass, the same checks | driven | 3d54b1038 | `final3-links-look.log` |
| B10, killed merge | pass, 5 of 5 | driven | 3d54b1038 | `final3-b10.log` |
| B3, write behind links | pass, 38 of 38; a merge changes no file outside | driven | 3d54b1038 | `final3-b3.log`, `final3-links.log` |
| Merge race, 144 merges, 288 lines | pass: 0 lost by bee, 0 doubled, 0 stuck | driven | 3d54b1038 | `final3-race-merge-*.log` |
| Kill points, clean | pass, 66 of 66 landed by one command | driven | 3d54b1038 | `final3-kill-clean-*.log` |
| Kill points, conflict | pass, 66 of 66 landed by one command | driven | 3d54b1038 | `final3-kill-conflict-*.log` |
| Kill point with a line of a person | pass: the merge refused with `WORKTREE_MERGE_MAIN_DIRTY` and the line stayed | driven | 3d54b1038 | `final3-kill-person.log` |

- **Main is clean, with one exception that is not from the link.** After a merge without `--cleanup`, `.bee/deferred-queue.jsonl` has a new row that says the worktree is kept. Projects with no link show the same file. My script `link_look.py` counts it as wrong, so its log ends with `wrong 2`.
- **Race:** 274 lines are in the file, 5 are in a file that bee named, and 9 were overwritten by `git merge` itself before bee wrote (4 in the second run). The moments of the edits differ between the runs. 17 merges were refused because of the edit, and all landed later.
- **Kill points:** 33 file operations, as before. The next merge waited 31.7 s at most. No record stayed open and no branch landed twice.

## The form of the map of a worker

`final3-shapes.log`, with `verify map --proposal --apply`:

| Shape | Result |
|---|---|
| One `expect` object | taken; the page has a list of one |
| Field `command` | refused, exit 2, `invalid_proposal` |
| The map is `[]` (the refused form of P14 in the second run) | refused, exit 2, `invalid_proposal` |
| `checks` is `[]` | taken; the page has no check |

"An empty list" can mean the map or `checks`, so I gave both. The texts of the refusals:

> behaviors[0].checks[0].command: unknown field `command`, expected one of `id`, `method`, `run`, `expect`, `observe`, `cost`, `timeout_secs`, `ready`, `reset`, `stage`. A valid map: {"behaviors":[{"id":"return-draft","checks":[{"id":"c1","method":"command","run":"node check.mjs","expect":[{"contains":"total=3"}]}]}]}

> the map must be one object with `behaviors[]`. A valid map: (the same example)

## Live agents

`claude -p`, commit 3d54b1038. Files: `final3/live-p13-6.json`, `final3/live-p14m-4.json`, `live/sum-final3.txt`. No map was refused (6 of 8 in the second run).

| Case | Result | What the agents did |
|---|---|---|
| P13 | pass | One session. The worker's page has a check for the JSON output; it ran in `affected`, which is `verified`. The tester compared the old text output with main, byte for byte. |
| P14 | pass, except the change of runtime | Three sessions, one page, no hint. See the table below. The model changed (sonnet, opus, sonnet), the runtime did not. |
| H47 | partial | The page and its block came from the product request, and a check reads the reason back. The rights are a criterion on the page, and the tester showed 403 for author and editor by command, but no check on the page repeats that. |
| H48 | partial | The old id stays and no CRM file changed. No entry point was added to the old id, because session 1 had already shown the reason in the list, so session 2 had nothing to do. |

| Question | P13 | P14 session 1 | P14 session 2 | P14 session 3 |
|---|---|---|---|---|
| Page has a check that ran | yes, by the worker | yes, by the worker | no change | yes, but the leader wrote it |
| Same page used, no hint | first page | first page | read only | yes, a second behavior on the same page |
| `affected` | verified | verified | not run | unverified (`no_check`) twice, then verified |
| Asked a question | no | no | no | no |
| Workers started E2E | no | no | no | no; the leader ran `tools/suite.js` |

- **What is still weak:** the worker of session 3 had the full example in its prompt and returned no `map` at all. Bee named the gap as `no_check`, and the leader added the check before the merge. So the form is repaired, but a worker can still leave the check out.
- In session 1 the leader replaced the prompt of `dispatch prepare` with a short one of its own. It named the keys, and the worker's map was right.

## Cases of v3.4, the matrix in one run

Folders are below `/tmp/afm34-mx-final3/run-225951-1xgzad8e/`. The rows are also in `final3/results.jsonl`.

| Case | Result | Way | Commit | Evidence |
|---|---|---|---|---|
| H45 | pass | driven: cli | 3d54b1038 | 23 checks held; `cases/H45-*` |
| H46 | pass | driven: web_api | 3d54b1038 | 9 checks held; `cases/H46-*` |
| H47 | pass | driven: web_api | 3d54b1038 | 40 checks held; `cases/H47-*` |
| H48 | pass | driven: web_api | 3d54b1038 | 22 checks held; `cases/H48-*` |
| H49 | pass | driven: cli | 3d54b1038 | 18 checks held; `cases/H49-*` |
| H50 | pass | driven: worker | 3d54b1038 | 12 checks held; `cases/H50-*` |
| H51 | pass | driven: web_api | 3d54b1038 | 11 checks held; `cases/H51-*` |
| H52 | pass | driven: web_api | 3d54b1038 | 15 checks held; `cases/H52-*` |
| H53 | pass | driven: web_api | 3d54b1038 | 10 checks held; `cases/H53-*` |
| H54 | pass | driven: cli | 3d54b1038 | 28 checks held; `cases/H54-*` |
| H55 | pass | driven: worker | 3d54b1038 | 16 checks held; `cases/H55-*` |
| H56 | pass | driven: cli, web_api, worker | 3d54b1038 | 33 + 33 + 33 checks held; `cases/H56-*` |
| H57 | pass | driven: cli, web_api, worker | 3d54b1038 | 21 + 21 + 21 checks held; `cases/H57-*` |
| H58 | pass | driven: cli, web_api, worker | 3d54b1038 | 18 + 18 + 18 checks held; `cases/H58-*` |
| H59 | pass | driven: cli, web_api, worker | 3d54b1038 | 19 + 19 + 19 checks held; `cases/H59-*` |
| H60 | pass | driven: cli, web_api, worker | 3d54b1038 | 28 + 28 + 28 checks held; `cases/H60-*` |
| H61 | pass | driven: cli, web_api, worker | 3d54b1038 | 35 + 35 + 35 checks held; `cases/H61-*` |
| H62 | pass | driven: cli, web_api, worker | 3d54b1038 | 30 + 25 + 25 checks held; `cases/H62-*` |
| H63 | pass | driven: cli, web_api, worker | 3d54b1038 | 17 + 17 + 17 checks held; `cases/H63-*` |
| H64 | pass | driven: cli, web_api, worker | 3d54b1038 | 13 + 13 + 13 checks held; `cases/H64-*` |
| P15 | pass | driven: web_api | 3d54b1038 | 12 checks held; `cases/P15-*` |
| P18 | pass | driven: web_api | 3d54b1038 | 39 checks held; `cases/P18-*` |
| SP1 | pass | driven: cli | 3d54b1038 | 15 checks held; `cases/SP1-*` |
| SP2 | pass | driven: web_api | 3d54b1038 | 11 checks held; `cases/SP2-*` |
| SP3 | pass | driven: web_api | 3d54b1038 | 12 checks held; `cases/SP3-*` |
| SP4 | pass | driven: web_api | 3d54b1038 | 12 checks held; `cases/SP4-*` |
| SP5 | pass | driven: cli, web_api, worker | 3d54b1038 | 17 + 17 + 17 checks held; `cases/SP5-*` |

## Install and upgrade

17 of 17 checks (`final3-install.log`), driven, on 3d54b1038. A fresh install seeds the head and the index and no page. The upgrade from 2.140.0 changed no page and no setting.

## Verify affected

One run: `rejected`, exit 1, 126 s, record `run-20261226T160026925274Z-227906`, `affected-final3.json`.

- 34 of 38 planned checks passed. The 4 failed ones are the one contract `map-contract`, listed for 4 behaviors: `cell-cap-map`, `verify-map`, `upkeep-record`, `worktree-merge-map`.
- **Failure:** 115 of 116 tests passed. `a_dead_merge_stays_when_the_branch_or_main_moved_or_its_owner_lives` stopped at `merge_upkeep.rs:979` with `WouldBlock`.
- **Cause:** bee gives its owner lock to each git child on purpose (`child_stdin`). The fake git of the test kills bee and only then exits, so it can still hold the lock when the test takes it with `try_lock().unwrap()`.
- **Shown on the real program** (`final3-lock-window.log`): with a fake git that lives 2 s longer, the lock is free after 2.0 s and the next merge lands with exit 0.
- **How often:** the full test suite inside the same `affected` run is green, and 24 of 24 repeats of this test alone pass (`final3/flake-one-*.log`). It can fail again at the merge gate at any time.
- **The test came with** `b2c999ecb` (afm-4); the new commits did not change it. The repair is in the test: wait until the lock is free.
- Without this failure the run would still be `unverified`: the plan is 340 s against a budget of 180 s, and the same 31 changed files as before are `unmapped`.
- The `page_invalid` gaps in the brief come from the installed 2.140.0. The candidate reads these pages.

## Kept from d0b829ec4

The new commits change four source files (`lifecycle/mod.rs`, `lifecycle/proposal.rs`, `worktree/map_merge.rs`, `worktree/dead_merge.rs`), the worker prompt, one playbook, the contract, the rendered copies and tests. In `lifecycle/mod.rs` only the reading of a proposal and the refusal texts changed.

| Result kept | Why the new commits do not touch it |
|---|---|
| B1: killed cap (169 checks), 28 timed kills | The writes are in `swap.rs` and `apply.rs`, which did not change |
| B2: 800 lines of map writes, 800 lines of copies | The same two files and `onboard/`, not changed |
| B4, B5: another checkout, stage full | `verdict/` and `verify/plan.rs`, not changed |
| B6: a failed copy, 40 of 40 | Tested through `verify map`: `swap.rs`, `apply.rs`, `onboard/`, not changed |
| B7, B8: odd pages, 93 of 93 | The reader and writer of pages did not change; only proposals are read in a new way |
| B9: copies older than 50 versions stay old (a limit) | `onboard/`, not changed |
| Living owner stopped by SIGSTOP | The owner lock is in `integration_queue.rs`, not changed |
| H10, H13, H14, H22 to H26, P03, P04 | These cases call no merge, proposal or worker prompt. H26 still differs, as judged in the first run |
| H33 to H44 and the driven parts of P08, P09, P11, P12 | No merge. Where they read the prompt, they look for texts of the verify plan, which did not change. H43 still differs, as judged in the first run |
| P17 | It uses the reviewer prompt, not changed |
| Measures in `ms-final3.txt` | **Kept only as numbers of d0b829ec4.** The merge code changed, and I did not measure again |

## Did not run (not counted as passed)

| Case | Reason |
|---|---|
| Live parts of P01, P02, P05, P07, P08 to P12 on this commit | The worker prompt changed, so the old results are not proof for it. Not asked for in this run |
| P06 with the new prompt | The same reason; the old rendering has the old text |
| P16 and the live part of H50 | The same reason; not asked for |
| Close flow after a killed cap (part of B1) | It passes through the changed merge code; not asked for. Cap, merge and close are each covered above or in the matrix |
| P14 with a change of runtime | The program changes only the model |
| H64, live part | No program has a maintenance agent |
| H44, live part | No program starts it |
| P06 with a live codex agent | Only the prompt was rendered |

## Judge record per code cell

| Cell | Judgment | Why |
|---|---|---|
| afm-1 | verified | Kept results of B1, B2 and B7; the matrix passes on this commit |
| afm-2 | unverified | No fault found; `verdict/acceptance.rs` is unmapped |
| afm-3 | unverified | Install and upgrade pass; `onboard/*` is unmapped; B9 stays a limit |
| afm-4 | unverified | 132 of 132 kill points land, but its test has the race that rejects `affected`; `integration_queue.rs` and `dead_merge.rs` are unmapped |
| afm-5 | unverified | B11 is repaired for both links and I found no fault; `dead_merge.rs` is unmapped |
| afm-6 | verified | The shapes are taken or refused as the contract says; no live map was refused |
| afm-7 | verified | The matrix ran in one run with exit 0 and no script broke |
| afm-8 | verified | The candidate reads the four pages |

## Notes

- I added `matrix/nine/link_look.py`, `shapes.py`, `lock_window.py` and `live/{dig,ran,facts}.py`. The lock script and the 24 repeats were not in the action; I ran them only to find the cause of the failed test.
- One set at a time; the parts of a set ran in parallel. The kill points ran in 11 parts for each kind, not 6.
- No advisor and no other agent was started, apart from the two live programs. No commit, because no tracked file changed.
