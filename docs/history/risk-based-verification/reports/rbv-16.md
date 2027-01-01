# rbv-16: check of the repair of F1 on the built program

## Verdict

**F1 is repaired: verified.** The built program refuses the short list and names the untested file, and true records still cap.

**The recipe does not work as written from top to bottom.** Each corrected line is right on a fresh cell. But the page caps the same cell three times, and the program refuses the second and third cap. The order of the steps is older than the repair, and it blocks no criterion of this cell.

Commands and outputs: [rbv-16-runs.md](../evidence/rbv-16-runs.md). Program: this checkout at `7b47fc1fd`.

## The repair

| Case | Result | Verdict |
|---|---|---|
| F1: run, change `src/f.txt`, commit it, commit `src/g.txt`, list only `src/g.txt` | `cap` and `finish` both refuse: `cell files changed since the recorded run or are not committed: src/f.txt. FIX: bee test --cell c-split` | holds |
| The opposite: `bee test --cell` after the second commit, the same short list | `capped`, with `proof_run` | holds |
| A cell with one commit | `capped` | holds |
| Two cells in one worktree, the other commits later | the first cell is `capped` | holds |

## The recipe

`.bee/verify/verify-app/features/cells-and-proof.md`:

| Lines | On a fresh cell | In the order of the page |
|---|---|---|
| 87-91, `test --cell`, then `green:unit` | caps. Without the run it is refused with `no run record backs this pass`, so the new step is needed | caps |
| 96-100, `green:live` with `launch-onboard.json` | caps. A directory and an empty file are refused, as the page says | **refused**: `is already capped` |
| 111-114, `test --cell`, then the exact command | caps, and the four trace fields hold the values of the page | the run is green, the cap is **refused**: `is already capped` |

The cause is line 91, which leaves the cell capped. Lines 92-95 then get `is already capped` too, and not the text that the page promises. Line 110 still expects `claimed`; lines 101-110 were read and not run, because the repair did not change them. A short repair is one sentence: each step that caps needs a cell of its own.

Line 95 is also wrong, and the repair did not change it: "The message names the three locator shapes". The message now tells the reader to save the output to a file under `docs/history/<feature>/evidence/`, and names no list of three shapes.

## The corrected sentences

| Sentence | Against the program |
|---|---|
| `verify-pipeline/overview.md:75`, `:84`, `:85`, `:106`: the listed files and the inputs of every trailer commit are compared, against the newest of them | true in the runs above, with one limit: `cell_commits` reads only the last 50 commits (`COMMIT_TRAILER_WINDOW`). By the code, a commit of the cell that is further back is not compared, so a short list can still hide its files. The pages and CONTEXT.md do not say it |
| `okf-profile/overview.md:156`: a cause with evidence only from leader sessions gets no check order, and `checked` with a job id still works | agrees with `check_orders` and `checked` in `session_learning/verification.rs`, and with the run in rbv-7. Read, not run again |
| `behavior-acceptance.md:83`: the caller is part of the condition | guidance, with no claim about the program. It covers the four missed cases of the paper check in rbv-7 |

## Limits

- No gate was approved in the throwaway repository, because workers may not run `bee gate`. So no cell could be claimed. The cells came through `bee cells add` in features that were never started.
- The fixture cell has the lane `small`, and its cap needs a worker that a claim registers. It was refused for that reason, also after a green run. The capped results of the recipe come from copies with the lane `tiny`, another id and another feature.
- The 50-commit limit was read in the code and not reproduced.

## Found outside this check

`bee cells cap` capped `tiny` cells that were `open` and never claimed, while `bee cells claim` refused four such cells because the execution gate was not approved. This check does not judge if that is intended.

## Judge record

| Cell | Verdict | Reason |
|---|---|---|
| rbv-15 | verified | F1 is refused by name, true records cap, the corrected sentences match with the 50-commit limit, and each corrected recipe line works on a fresh cell |
| rbv-2 | F1 closed | the contract sentence on a short list holds with two commits |
| rbv-10 | F1 closed | the same |
