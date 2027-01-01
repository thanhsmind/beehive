# Delivery record: harness-chores

Candidate of the check: `4e2573e47`. Base: `152a27f1d` (`wt/runtime-drift`). Date: 2027-01-01. The checker did not write the code.

The checker gave this text in job `job-1798779946756-16533-1`. The leader then corrected the one blocking finding and wrote the sections "Affected checks" and "Open points".

## Pass criteria

| # | Criterion | Command | Output | State |
|---|---|---|---|---|
| 1 | The next cell sees the red test | Upstream section of `hatonce-2`, from the stored cells | `skipped, for this cell: skill_triggers is red on 54d68aec7 …; hatonce-2 owns that file and corrects it (from hatonce-1 at 54d68aec7)` | Pass |
| 2 | A leader note stays out; `x-1` is not `x-10` | Upstream section of a cell that depends on `rd-2`; for the ids, the run of hc-1 | `1 item(s) for the leader or another cell not shown: bee cells show --id rd-2` | Pass |
| 3 | No field, or a broken report, does not read as passed | Replay; for the unreadable file, the run of hc-1 | `open items: no answer`; `capped with no stored report: nothing is known, which is not a pass`; `unreadable: its cell file cannot be read, so nothing is known` | Pass |
| 4 | One report is sufficient; old calls work; two errors come together | `bee cells finish --id p-1 --report '<json>'` | `Capped p-1`, source `cell commits`; the old call `Capped p-3`; `--report has 2 errors` | Pass |
| 5 | False refusals pass; real ones stay | Hook JSON to the base program and the candidate | 5 of 5 pass; 29 of 29 stay refused | Pass |
| 6 | Cache read and cache write are apart; old fields stay | `bee report usage --transcript <file> --json` | `new_input 68, cache_read 3837730, cache_write 157702`; `input`, `cache`, `output` and `total` are equal on both programs | Pass |
| 7 | An old proof shows as old, a fresh one as fresh | `bee orient` in a throwaway project | `merge proof: fresh — the merge is the owner's`; after a code commit `merge proof: old — …` | Pass |
| 8 | An empty wave, a waiting job and a silent worker are not success | The wave result function of the candidate; the real command, run by hc-4 | `empty` exit 1 (base: 0); `waiting` exit 0; `incomplete` exit 1 with the cell id | Pass |

## Affected checks

Command: `bee test --affected --base wt/runtime-drift`, with the program built from this branch.

- At `4e2573e47`, the checker: 19 of 20 commands passed. `knowledge_ratchet` was red (`dangling_code_path: 332 findings, baseline 331`), and green at the base. A short path in `cells-authoring-and-revision.md` was the cause.
- At `d34c86490`, the leader, after the correction: exit 0, 20 of 20 commands passed. The baseline did not change.

The correction of the path and of the help text of `wave --run` had no second independent check.

## Before and after

- **Hand-over.** Before, the next cell did not see skipped checks, open questions or stopped work. Now it sees them with the source cell and its commit.
- **Report.** Before, a worker gave the outcome and the files more than one time. Now the worker gives one report, and bee takes the commit and the files from the commits of the cell.
- **Native worker prompt.** The return part decreased from 214 to 207 words (1,518 to 1,494 characters). The remaining template text is the same. The numbers come from the template text.
- **Guard.** The command `echo "a\"" ; rm -rf x ; echo "b"` passed the read-only guard at the base. It is now refused.

## Replay of the stored cells

One run of 5 seconds read 917 cells with 1,354 dependencies.

| Measure | Number |
|---|---|
| Characters of all upstream sections, before | 912,940 |
| Characters of all upstream sections, after | 1,100,934 (+20.6%) |
| Lines for this cell | 31 |
| Lines with no receiver | 710 |
| Items not shown, with a count in the prompt | 48 |
| Items cut by the limit of six | 11 |
| Texts cut at 300 characters | 0 |

Characters are not tokens. The plan gave 8.6% for the text of the items only. The 20.6% also includes labels, the source, the lead line and the "no answer" words.

Each of the 31 lines for this cell names that cell. One is not a real hand-over: `ata-2` gets "test_impact_map stays red after ata-2", which names a time and not a receiver. Some items are hidden although they name no receiver, for example "red run against mutated real leader files" for `ata-3`.

## Limits

- A quoted lone separator, such as `rg "|" file`, is still refused.
- A quote in a comment, or a `$'…'` quote, can hide a command from the read-only guard. The base has the same fault (found by hc-2).
- `fresh` does not include changes that are not committed. The view then shows `uncommitted changes`.
- `waiting` and `needs_settle` exit 0. Read `state`, not only the exit code.

## Not proven

- The whole prompt and the real wave command were not run again by the checker, because `bee dispatch` was not permitted. hc-1 and hc-4 ran them, and that code did not change since.
- The full suite was not run. A merge to `main` needs it.
- No model ran with the new prompt, so there is no number for saved tokens or turns.
- The usage split was checked on one Claude transcript. For Codex there are only the fixtures of hc-2.
- A started cell with no result row was checked only in the function, not with the real command.
- A second `bee dev regen` was not run again after the run of hc-3.

## Open points, not blocking

- An item that contains the word `leader` or the id of another cell is hidden from the next cell, also when that word is not the receiver. The prompt gives the count and the command to read it.
- `cells finish --from-job --commit-pending` with a worker list and no trailer commit stores the branch HEAD as the commit, with no mark that it is not sure. The base does the same.
- The installed program is 2.141.0. It stored the commit of a different cell for hc-1 and hc-4. The branch corrects this fault; the stored records stay.
