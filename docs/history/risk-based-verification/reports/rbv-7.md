# rbv-7: check of the four contracts on the built program

## Risk list

Written at 2027-01-01T16:35:41Z, from CONTEXT.md, the Test matrix of plan.md and the diff `main...1c8a9b710`, before any report of an implementer was opened. One limit: the brief of this job was made by the installed program and put one-line summaries of the other cells above the task, so those lines were seen first. No case below rests on them.

### The test record and the merge door

| # | Risk | Case |
|---|---|---|
| A1 | One HEAD with two uncommitted diffs: the run on the first proves the second | test diff one, commit diff two, merge |
| A2 | Good work is refused: tested content that is committed with no change | test, commit, merge |
| A3 | A compiled prompt that changes after the run counts as bookkeeping | change a mapped `.md`, then a page in `docs/`, and merge each |
| A4 | The record of another checkout is copied in | copy the record, merge |
| A5 | An input that changes during the run still gives green | a test command that edits a tracked file |
| A6 | A full run of zero tests is green | a command that prints a count of zero |
| A7 | An old record without the new fields passes | remove the fields, merge |
| A8 | A project that ignores `.bee/config.json` can prove nothing, or its config can change unseen | ignored config, equal and then changed |

### The run of a cell and the cap

| # | Risk | Case |
|---|---|---|
| B1 | `green:unit` with no run passes | cap with no record |
| B2 | A red run, zero tests, another command or another checkout passes | one cap for each |
| B3 | A run record written by hand passes | write the JSON by hand with a true tree |
| B4 | Two workers in one worktree void the record of each other | two cells, the other edits its own file after the run |
| B5 | A short file list hides a changed file when the cell has two trailer commits, because the door reads only one trailer commit | two trailer commits, the first changed after the run, list only the second file |
| B6 | `green:live` with a missing or empty file passes | both |
| B7 | A test verify is capped as `green:static` and so skips the record | cap the same cell with that word |
| B8 | The sync door judges the commit of the other worker at HEAD | two cells in one worktree, the HEAD commit changes a skill |
| B9 | A brief bars the command that the cap needs | render a brief of a cell job |

### Build folders

| # | Risk | Case |
|---|---|---|
| C1 | A folder in use or unclear counts as reclaimable | owner present, absent, outside, no owner file, wrong hash, link, open lock |
| C2 | A build that fails leaves no owner | a failing cargo through `own-profile.sh` |
| C3 | A cleanup is silent or deletes the folder | merge cleanup in the throwaway repository |

### Upkeep

| # | Risk | Case |
|---|---|---|
| D1 | A run that is stopped in the model turn moves its marks | kill the run in the turn, run again |
| D2 | The same evidence is read twice | run again after a save |
| D3 | No new source still calls the model or writes a proposal | count the calls and compare the store and the queues |
| D4 | One cause from many sessions becomes many causes | two sessions, one locus, then a later third one |
| D5 | The lock is held in the model turn and stops other work | run another verb during the turn |
| D6 | A cause closes with no later evidence | `checked` with an old job |
| D7 | The switch is off and the kind is still due | `upkeep due` without the config |

### The guidance and the pages

| # | Risk | Case |
|---|---|---|
| E1 | The prompt of a new session still forbids a unit test, or names more than one page | render an implementer and a tester prompt |
| E2 | A knowledge page says what the program does not do | read each changed page against the runs |

## Verdict

**Rejected on one sentence of the contract `rbv-cell-run`.** The rest of the Test matrix holds, with the limits named below. Commands and outputs are in [rbv-7-runs.md](../evidence/rbv-7-runs.md).

**F1: a short file list still hides an untested file when the cell has two commits.** CONTEXT.md says: "The input paths of the trailer commit are compared too, so a short or empty file list hides nothing."

- Steps: run `bee test --cell c-split`. Change `src/f.txt` and commit it with the trailer. Commit `src/g.txt` with the same trailer. Cap and list only `src/g.txt`.
- Expected: a refusal that names `src/f.txt`. Actual: `capped`, with `proof_run` set. `bee cells finish` does the same.
- Cause: `committed_files_equal` in `cells/cell_run.rs:166` takes one commit from `commit_with_trailer`, the newest. `cell_commits`, which rbv-14 added, returns all of them.
- Effect: a cap can claim a pass on a file that never ran. The merge door still asks for a run on the merged content, so this does not reach main alone.
- A worker who follows "Commit once" does not meet it. A second round of the same cell does.

## Test matrix

| Case | Result | Verdict |
|---|---|---|
| One HEAD, two uncommitted diffs | Two different trees. After a commit of the second diff the door says `old` and names `src/a.txt`. Tested content that is committed unchanged is `fresh` | holds |
| A run with zero tests, a pass that the worker wrote | Zero tests is red in `bee test` and in a cell run. A cap with no run is refused. **A run record or test record written by hand is accepted** | holds for a claim; not for a forged file |
| The program of another checkout | The door and the cap refuse the record and name the other checkout. The record only shows `target_dir` and does not judge it, as the contract says | holds |
| A new session asks for a cell prompt | Two unit tests render the real template: small scope rule, unit tests allowed, `bee test --cell`, risk list before the upstream reports. The page match gives one page or none | holds by unit test; `bee dispatch prepare` was not run |
| A source that grows, fails or is read again | `kill -9` in the turn leaves one `started` row and no mark. The next run reads all three lines. Later runs send only the new line. Other verbs answered in 90 ms during the turn | holds |
| No new source | `model_calls: 0`, and the state file is byte-identical | holds |
| Many sessions with one cause | Three sessions gave one cause. Later evidence opened it again. Nothing was written outside logs, locks, cache and sessions | holds with a stub; no real model |
| A build folder in use or unclear | Active, open lock, link, wrong hash, no owner and an outside owner are never `gone`. Only `gone` counts as reclaimable | holds |

## Attacks

| Attack | Result |
|---|---|
| A commit of tested content | accepted, as it must be |
| A mapped prompt changed after the run | refused; a page in `docs/` changes nothing |
| A record without the new fields, or with an unreadable tree | refused |
| An input that changes during the run | red, and the path is named |
| A red run, another verify, a cell file changed after the run | each refused with its own reason |
| `green:live` with a missing or an empty file | refused |
| `green:static` on a cell with a test floor | refused as weaker than `green:unit` |
| Two workers in one worktree | the later commit of the other worker does not void the record |
| The sync door of rbv-12, two cells in one worktree | the cell with the older commit caps. The cell that owns the skill commit is asked for it, also with a short list |
| A project that ignores `.bee/config.json` | its run proves its content; an edit of the config makes the record old |
| A repair recorded with the wrong commit, or checked with a job from before it | both refused |

**A local file can be forged.** Both records are plain JSON with no signature. A worker with shell access wrote a true tree id into each, ran nothing, and the door said `fresh` and the cap passed. The knowledge page says this plainly. The checks stop a false claim and a run on other content, not a worker who lies in the file.

**A worker brief and `bee test --cell`.** The unit test renders the brief and finds the command for the cell of the job, and not in a read-only job. The guard of the built program allows the command for the own cell and refuses another cell and the plain suite. A brief was not made through `bee herding run`. The brief of this job still bars the command, because the installed program made it.

## Not proven

- `bee worktree merge` was not run. The door was read through `bee orient`, which shares the verdict function. The waiver, and the refusal when HEAD cannot be read, were not run.
- The line and field `left_build_folders` after a real cleanup. Only the unit test covers them.
- `bee dispatch prepare` and `bee herding run` were not run, so the prompt and the brief were not seen through the real door.
- `bee cells finish --from-job` was not run.
- One background upkeep run with a real model. The plan gives it to the leader.
- `bee test --affected --base main`. It belongs to the leader. Its dry run says that it takes the **full suite**, because `router.rs` is a shared path.

## The pages

Sentences that are not true, or that say less than the reader needs:

1. `verify-pipeline/overview.md:85`: "Only the files of the cell are compared". The inputs of the newest trailer commit are compared too, as line 75 of the same page says.
2. `verify-pipeline/overview.md:106`: a short list hid a changed input, "so the inputs of the trailer commit are compared too". That is true for one commit only (F1).
3. `okf-profile/overview.md:156`: the check order for "a comparable job". A cause whose evidence is only from leader sessions never gets one, because such evidence names no cell. In the run, a later job on the same source file gave no order. `checked` with a job id still works. The page does not say it.

Outside the pages of rbv-8: the recipe `.bee/verify/verify-app/features/cells-and-proof.md`, lines 88 and 109, caps with `green:unit` and no `bee test --cell`. The program now refuses that. The worker prompt can name this page, so a worker can meet it.

The other claims about the record, the cap, the states of a cause, the failures and the folder states match the runs, as far as the runs above reach.

## Paper check

Nothing in this section was run again. "Row" is the first step of the six-row table.

| Past bug and source | Condition that caused it | Smallest check that keeps it | Would the row miss it? |
|---|---|---|---|
| Upgrade said applied while a write failed (`ous-1`, `3a89dbd98`) | one project file cannot be written | a made folder with one unwritable target; read exit, status and version | no (Installer) |
| Upgrade destroyed an edited skill (`kes-1`, `5e1ac738c`) | the version marker is present and one skill is edited | a made folder with both facts; compare bytes | no (Installer) |
| The parse of a real reply was never tested (pattern 2026-08-21, faked seam) | the real JSON shape of the other tool | a unit test on one captured reply | no (Parser) |
| Parallel workers swept each other's staged files (pattern 2026-08-17) | two workers commit in one checkout | two commits at the same time in one small repository | no by Resume and dispatch; the Worktree row reaches it only after it is widened |
| The sync door blamed a cell for the files of another (`rbv-12`, `f37f20677`) | a later commit of another cell is at HEAD | two cells in one small repository, cap the older one | yes at the CLI start; its widen column reaches it |
| A test ran the program of another checkout (pattern 2026-12-24) | one target folder, two checkouts, older sources in the second | two checkouts with that order of file times | yes at the Worktree start; widening adds the second checkout, but not the order of times |
| `rg` without a path hung or found nothing (pattern 2026-12-26) | stdin is an open pipe, not a terminal or `/dev/null` | the printed command with an open pipe as stdin | **yes**, CLI |
| The sandbox registered real workspaces (pattern 2026-11-12) | `PASEO_*` variables of the caller are inherited | the command with one such variable set | **yes**, CLI |
| A project that ignores its config could prove nothing (`rbv-10`, `10d673509`) | git ignores `.bee/config.json` | a small repository with that ignore line | **yes**, Worktree: the row asks for a tracked folder only |
| A test that empties `PATH` broke its neighbours (pattern 2026-11-14) | two tests run in parallel in one process | the two tests together, with threads | **yes**: no row fits, and the test passes alone |

Four of ten are missed, and all four have one cause: the condition is in the environment of the caller (stdin, variables, ignore rules, other threads), and no row names it. The sentence above the table, "keep the condition that causes the fault", is right for all ten. A worker who reads only the row goes wrong. One more row, or the words "the same stdin, variables and ignore rules" in the CLI and Worktree rows, would cover them. That change is not made here.

## Judge record

| Cell | Verdict | Reason |
|---|---|---|
| rbv-1 | verified | through `bee test` and `bee orient`; a real merge was not run |
| rbv-2 | rejected | F1: it holds for one trailer commit, not for two |
| rbv-3 | verified by unit test | the dispatch door was not run |
| rbv-4, rbv-9 | verified | the listing with the real program; the cleanup line by unit test only |
| rbv-5, rbv-6 | verified with a stub | a real model turn is open |
| rbv-8 | two sentences to correct | see The pages |
| rbv-10 | rejected | the ignored config holds; its truth about a short list fails with two commits (F1) |
| rbv-11 | verified | brief by unit test, guard with the real program |
| rbv-12 | verified | two cells in one worktree with the real program |
| rbv-13 | verified by unit test | `target_dir` is in the record |
| rbv-14 | verified by unit test | the changed words were not driven through a cap |
