# Delivery: risk-owned-verification

PRD v4.2, phase 1, Beehive part. Branch `wt/risk-owned-verification`. Not merged, pushed, released or installed.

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

Nothing is merged, so the branch can stay unused. After a merge, revert the merge with `git revert -m 1 <merge>` and install the program of the release before. Cells made without the stamp `check_rule` are not changed. A cell made by the new program keeps the fields `check_rule` and `trace.acceptance`; that the old program ignores them is read from its code, not run.

## Measured numbers

Counted, not estimated:

| What | Before | After |
|---|---|---|
| Brief of the same cell, rov-3 | 21,933 characters | 18,483 (-15.7%) |
| Brief of the same cell, rov-4 | 23,717 characters | 20,260 (-14.6%) |

Both were made by the same program in a scratch store, each with its own template. The scratch store does not hold the large principles text, so a live brief is longer. Two cells are a small sample.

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
