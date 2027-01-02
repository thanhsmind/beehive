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
- The commit with the trailer `cell: rov-4`: guidance, knowledge and this file.

## How to go back

Revert the commits in reverse order with `git revert`, or drop the branch. Old cells are not changed.

## Measured numbers

The Leader adds them.

## Not proven

- No commit of the brief change was built alone; another worker's uncommitted edits were in the tree.
- No real `dispatch prepare` showed the new owner block.
- The new refusal and remedy texts of the duty were not seen on a real run, and no test asserts them.
- The wiring of the named files into the door in `proof.rs` has no test and no real door run.
- The lock time while git runs inside the cell lock is not measured.
- Clippy, the full suite and, for the acceptance pass, the integration tests under `crates/bee/tests` were not part of the cell checks.
- No real herding wave ran the pass from end to end.
