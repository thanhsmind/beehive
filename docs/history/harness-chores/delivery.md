# Delivery record: harness-chores

Candidate: `3ea0f8879`. Base: `152a27f1d` (`wt/runtime-drift`). Date: 2027-01-01. The checker did not write the code.

**State: the independent check found no blocking fault.** The affected checks are green. The full suite was not run, and a merge to `main` needs it.

Two checks were done. Job `job-1798779946756-16533-1` checked `4e2573e47` and gave the findings F1 to F4. Job `job-1798781353659-38445-1` checked the changes after that commit. Code that did not change was not checked again.

## Pass criteria

| # | Criterion | Command | Output | State |
|---|---|---|---|---|
| 1 | The next cell sees the red test | Upstream section of `hatonce-2`, from the stored cells | `skipped, for this cell: skill_triggers is red on 54d68aec7 for the bee-architect description; hatonce-2 owns that file and corrects it` | Pass |
| 2 | A leader note stays out; `x-1` is not `x-10` | Upstream section of `rd-3`; for the ids, the run of hc-1 | `1 item(s) for the leader or another cell not shown: bee cells show --id rd-2` | Pass |
| 3 | No field, or a broken report, does not read as passed | Replay; for the unreadable file, the run of hc-1 | `open items: no answer`; `capped with no stored report: nothing is known, which is not a pass`; `unreadable: its cell file cannot be read, so nothing is known` | Pass |
| 4 | One report is sufficient; old calls work; two errors come together | `bee cells finish --id p-1 --report '<json>'` | `Capped p-1`, source `cell commits`; the old call `Capped p-3`; `--report has 2 errors` | Pass |
| 5 | False refusals pass; real ones stay | Hook JSON to the base program and to `4e2573e47` | 5 of 5 pass; 29 of 29 stay refused | Pass |
| 6 | Cache read and cache write are apart; old fields stay | `bee report usage --transcript <file> --json`, at `4e2573e47` | `new_input 68, cache_read 3837730, cache_write 157702`; `input`, `cache`, `output` and `total` are equal on both programs | Pass |
| 7 | An old proof shows as old, a fresh one as fresh | `bee orient` in a throwaway project, at `4e2573e47` | `merge proof: fresh — the merge is the owner's`; after a code commit `merge proof: old — …` | Pass |
| 8 | An empty wave, a waiting job and a silent worker are not success | The wave result function of the candidate; the real command, run by hc-4 | `empty` exit 1 (base: 0); `waiting` exit 0; `incomplete` exit 1 with the cell id | Pass |

The code for the criteria 5, 6 and 7 did not change after `4e2573e47`.

## Affected checks

Command: `bee test --affected --base wt/runtime-drift`, with the program built from this branch.

Result of the checker at `3ea0f8879`: exit 0, 20 of 20 commands passed. `knowledge_ratchet` is green. Its baseline did not change.

## Findings of the first check

| Finding | State | Proof |
|---|---|---|
| F1: `knowledge_ratchet` was red | Corrected | The affected run above |
| F2: an item was hidden when it only contained the word `leader` or a cell id | Corrected | Replay: each hidden item is handed to the leader or to a different cell |
| F3: the help of `dispatch wave --run` was old | Corrected | The help gives the keys and the exit rule of `wave_run.rs` |
| F4: a finish with no commit of the cell stored the branch HEAD | Corrected | The finish stores `pending` and no patch id |

## Before and after

- **Hand-over.** Before, the next cell did not see skipped checks, open questions or stopped work. Now it sees them below the source cell and its commit.
- **Report.** Before, a worker gave the outcome and the files more than one time. Now the worker gives one report, and bee takes the commit and the files from the commits of the cell.
- **Commit.** Before, a finish from a job stored the branch HEAD, which can be the commit of a different cell. Now it stores the commit of the cell. If there is none, it stores `pending` or `unknown`.
- **Merge door.** Before, a cell with the word `pending` or `unknown` passed with a warning. Now bee checks its listed paths. It refuses the merge if the branch does not have a path. A cell with a commit gets the same result as before.
- **Native worker prompt.** The return part decreased from 214 to 207 words (1,518 to 1,494 characters). The remaining template text is the same. The numbers come from the template text.
- **Guard.** The command `echo "a\"" ; rm -rf x ; echo "b"` passed the read-only guard at the base. It is now refused.

## Replay of the stored cells

The replay read 917 cells with 1,354 dependencies.

| Measure | Number |
|---|---|
| Characters of all upstream sections, base | 912,557 |
| Characters at `4e2573e47` | 1,100,128 (+20.6%) |
| Characters at `3ea0f8879` | 1,056,925 (+15.8%) |
| Lines for this cell | 31 |
| Lines for the leader, shown because they are important | 2 |
| Lines for another cell, shown because they are important | 6 |
| Lines with no receiver | 766 |
| Items not shown, with a count in the prompt | 31 (48 at `4e2573e47`) |
| Items cut by the limit of six | 11 |
| Texts cut at 300 characters | 0 |

Characters are not tokens.

The checker read each hidden item and each cut item. None is a red test, a blocker or a safety fact.

One of the 31 lines for this cell is not a real hand-over. `ata-2` gets "test_impact_map stays red after ata-2", which names a time and not a receiver.

## Limits

- bee uses a word list to find an important item. The list has `red` but not `reds`, `panic` or `crash`. An item with only such a word is hidden if it is handed to a different receiver. The prompt gives the count and the command to read it. No stored item has this problem.
- A text such as "not covered by x-9" reads as a hand-over to `x-9`. No stored item has this problem.
- If the work of a `pending` cell is only on main, the merge door refuses. Use `--allow-unlanded "<reason>"` if this is correct.
- A quoted lone separator, such as `rg "|" file`, is still refused.
- A quote in a comment, or a `$'…'` quote, can hide a command from the read-only guard. The base has the same fault (found by hc-2).
- `fresh` does not include changes that are not committed. The view then shows `uncommitted changes`.
- `waiting` and `needs_settle` exit 0. Read `state`, not only the exit code.
- The installed program is 2.141.0. It stored the commit of a different cell for hc-1 and hc-4. The branch corrects this fault; the stored records stay.

## Not proven

- The full suite was not run.
- The checker did not run the whole prompt or the real wave command, because `bee dispatch` was not permitted. It ran the functions from the source. hc-1 and hc-4 ran the commands before the last changes to the hand-over text.
- No model ran with the new prompt, so there is no number for saved tokens or turns.
- The finish and the merge door were run as separate steps, and not as one sequence.
- No real finish gave the word `unknown`. Without `--commit-pending`, bee refuses a finish that has no commit of the cell.
- The usage split was checked on one Claude transcript. For Codex there are only the fixtures of hc-2.
- A started cell with no result row was checked only in the function, not with the real command.
- A second `bee dev regen` was not run again after the run of hc-3.
