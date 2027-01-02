# Delivery: risk-owned-verification

PRD v4.2, phase 1, Beehive part. Branch `wt/risk-owned-verification`. The owner approved the merge, the push, the release and the install on 2027-01-02.

## What changed

- The worker prompt shows the stored request of the owner as marked excerpts, apart from the cell, names no advisor and drops repeated text.
- The risk of the final change owes the independent check, not the lane label. Cells made earlier keep their rule.
- An acceptance pass binds a product cell to its check cell, counts rounds and stops a dispute at the Leader.
- The guidance and the knowledge pages say the same.

## Commits

- `f8526399f`, `c1cf07926`: scope and plan.
- `0cdcc0c62`, `0f0b2afcf`, `952a490d0`: the duty of the check.
- `1709fa851`, `45ff3b604`, `9d74d1a8f`: the words of the owner in the brief.
- `7b4891d92`, `ed3a67fdc`: the acceptance pass.
- `9ab0742cc`, `0e8131fe1`, `95a589b57`: guidance, knowledge and this file.
- `6dc0e84a9`, `5551193ee`: repairs of faults F2 and F5.
- `8b7028052`, `88d49de87`, `25ec20619`: repairs of faults F1, F3 and F4.
- `36ebcfbf1`, `a2539afec`, `c213324bc` and the later commits with the trailer `cell: rov-5`: the reports of the independent check.

## How to go back

Revert the merge with `git revert -m 1 <merge>` and install the program of the release before. Cells made without the stamp `check_rule` are not changed. A cell made by the new program keeps the fields `check_rule` and `trace.acceptance`; that the old program ignores them is read from its code, not run.

## Measured numbers

Ten real cells of this repository went through `bee dispatch prepare` two times: with the released program 2.147.0 on the tree of its tag, and with the program of this branch on the tree of this branch. Both sides had the same store, the same cells in a fresh claimed state and the same configuration. The cells are the five of this feature, which has a long stored request, and the five of `scoped-leader-context`, whose request is not stored any more. A token is an input token that Claude Sonnet 5.6, the worker model, reported for the brief, less the same call with no brief.

| Brief of the cell | Characters before | after | Bytes before | after | Tokens before | after | Token change |
|---|---|---|---|---|---|---|---|
| rov-1 | 22,619 | 17,941 | 23,935 | 18,226 | 9,174 | 6,576 | -28.3% |
| rov-2 | 22,453 | 17,775 | 23,929 | 18,220 | 9,360 | 6,762 | -27.8% |
| rov-3 | 24,428 | 19,758 | 25,924 | 20,223 | 10,098 | 7,504 | -25.7% |
| rov-4 | 23,797 | 19,243 | 25,488 | 19,905 | 9,903 | 7,360 | -25.7% |
| rov-5 | 23,134 | 18,717 | 24,749 | 19,301 | 9,581 | 7,063 | -26.3% |
| slc-1 | 23,340 | 23,079 | 23,469 | 23,198 | 8,207 | 8,089 | -1.4% |
| slc-2 | 24,311 | 24,064 | 24,442 | 24,185 | 8,533 | 8,423 | -1.3% |
| slc-3 | 21,159 | 20,912 | 21,286 | 21,029 | 7,477 | 7,367 | -1.5% |
| slc-4 | 23,940 | 23,948 | 24,081 | 24,079 | 8,346 | 8,311 | -0.4% |
| slc-5 | 22,575 | 22,328 | 22,706 | 22,449 | 7,905 | 7,795 | -1.4% |
| Sum | 231,756 | 207,765 | 240,009 | 210,815 | 88,584 | 75,250 | -15.1% |

So the saving is the cut of a long stored request. A brief with no stored request stays about the same. The sum depends on this choice of cells and is no average of real use. The request of `rov` is in Vietnamese, which costs more tokens for each character.

The text that a session gets at its start (2,759 characters) and the text on one prompt (109 characters) are equal on both sides. Some guidance became longer: `.bee/LEADER.md` 8,370 to 8,718 characters, `execute.md` of bee-swarming 6,151 to 7,950. `worker-details.md` became shorter, 19,673 to 16,676.

Not measured: a brief with the reports of earlier cells, a reviewer brief, and the tokens of a whole feature.

Leader relays before this change, from the stored cells: PRD v4.0 had 13 judge records, 6 repair cells and 2 second checks; v4.1 had 3, 1 and 0. Which cells are repairs is a reading of their titles. There is no number after the change, because no feature ran with the new program.

The work of this phase ran with the installed program. The time and token numbers come from the session records of the workers and do not include the Leader: see the final report of the Leader. They measure the cost of this phase, not a saving.

## Real faults found

- F1: a guard change after the PASS was hidden when an open cell named it. Found by the independent check.
- F2: a guard change that no cell names was free when the capped cells named no file. Found by the independent check.
- F3: after the ruling uphold, a PASS on the same content was taken. Found by the Leader in a made repository.
- F4: one more pass with no ruling dropped the upheld finding. Found by the independent check.
- F5: the repair of F2 blocked a test file that an independent reader had read. Found by the independent check.
- A request stored in a worktree did not reach a brief made from the main checkout, and terms of the Leader stood under the label of the owner. Found by the Leader in real briefs.

## Remaining risks

- A project with no git history owes a check for each new cell, because its diff cannot be read.
- When git cannot read the history of a check cell, its test changes count as none, so the rule of the independent reader can be skipped.
- After two upheld rulings on different contents, a return to the first content is not refused.
- A merge of main into the branch after a PASS makes the pass outdated when no capped cell names the merged paths.
- The brief leaves a secret out, but it prints the path of the stored request, and that file still holds the secret.
- Only a herding worker is refused when it opens a pass. Another local session is not.
- `judge-verdict/1` has no word for "not verified".
- A repaired product cell caps only with a new PASS, and a check cell cannot be claimed while that product cell is not capped. Keep the check cell claimed during the repair.
- After a merge the dispatch is refused until the new program is installed, because the template on disk differs from the one in the program.

## Not proven

- No real feature ran from end to end with the new program.
- The Leader ran the real `dispatch prepare`, `close --dry-run`, `worktree merge` refusal and ruling in made repositories with made cell states.
- The lock time while git runs inside the cell lock is not measured.
- Fewer Leader relays, less time and fewer tokens are not shown.
- Clippy ran without `--all-targets`; with it, test files that this work did not change fail.
