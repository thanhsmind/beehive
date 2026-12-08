# handoff-done-follow-up — CONTEXT

## Request

Owner feedback from anphabe-goglbe (2026-12-08, verbatim): "chủ động báo waggle việc tách rồi làm này lần sau không cần hỏi tôi lại nữa".

A leader handed two owner requests to fresh leaders through `bee state handoff send` and `bee feature start --handoff-task`. Run `run-ce3cb9a7dff89e42` reported done, but its branch stayed capped and unmerged. The released session told the owner and asked for "go" before it sent a follow-up. The owner wants the follow-up to be automatic in every project.

## Gap

1. `execute_handoff` records `wt/<feature>` only when that branch exists and is unmerged at send time. `feature start --handoff-task` names a new feature whose branch does not exist yet, so the ledger row has no expectation. `decide` then marks the row `met` when the run reports done. Evidence: 20 of 45 rows in `.bee/handoffs/` have `expects: []` and status `met`.
2. Doctrine says nothing about a done notice. A released session reads it as information for the owner.

## Locked decisions

- D1: Add `Expectation::BranchMergedIfCreated { branch }` (JSON kind `branch-merged-if-created`). It is unmet only when the branch exists and is not merged into main. An absent branch is met, because `worktree merge` deletes the branch after a merge.
- D2: `execute_handoff` records `BranchMergedIfCreated` for `wt/<feature>` when that branch is absent at send time, and for each `--expect-merge` branch that is absent at send time. An existing unmerged branch keeps `BranchMerged`. A merged branch records nothing.
- D3: The handoff doctrine (rule `agents-context-handoff-65`) states: a done notice from a handed-off run is a check trigger. The session that sees it runs `bee state handoff check`. When work stays undone and no follow-up went out, it runs `bee state handoff send --follow-up-of <run> --expect-merge <branch>` itself, a released session included, and tells the owner after. It never asks the owner for "go". A sender that hands off new work names the branch with `--expect-merge wt/<slug>` when it knows the slug.
- D4: The `needs-owner` cap after 3 follow-ups and the owner-held-merge stop stay unchanged.

## Out of scope

- A `BranchMerged` row whose branch is deleted after merge reads as unmet (`branch_merged` returns `None`). Not changed here.
