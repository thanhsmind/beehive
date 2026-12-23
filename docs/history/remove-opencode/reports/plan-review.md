# Plan review: remove-opencode

Five hat seats read the draft plan on 2026-12-23. The job mailbox was read-only for them, so the leader took each digest from the final message of the seat.

| Seat | Dispatch | Findings | Confidence |
|------|----------|----------|------------|
| hat-value | b1055baa | 4 warnings | 88 |
| hat-facts-gaps | e89c0f60 | 1 blocker, 5 warnings | 90 |
| hat-risks | 4029eb5f | 3 blockers, 3 warnings | 78 |
| hat-alternatives | 0be1647b | 2 blockers, 2 warnings | 88 |
| hat-user-impact | cb277340 | 3 blockers, 3 warnings | 90 |

hat-value read the first draft. The other four read the draft that had its fixes.

## Accepted, and where it went

- Split the install stop from the cleanup: rmoc-2 and rmoc-6.
- The cleanup comes before the tree delete, because only the cleanup can drop the ledger rows: rmoc-6 before rmoc-3.
- The CI change goes first: rmoc-1.
- No recursive delete, and a new helper that removes only an empty folder: rmoc-6.
- The proof reads `HEAD`, so the next run finishes a delete that failed in part: rmoc-6.
- A unit that a live skill root links to stays: rmoc-6.
- Raw bytes for the git check: rmoc-6 and CONTEXT.md.
- All checks again directly before the first delete: rmoc-6.
- One notice for the end of support, the removal and the lost guards, also in the installer preview: rmoc-6.
- One remedy for each kept reason: rmoc-6.
- No new warning for a fallback chain key that only `team.opencode` uses: rmoc-3.
- The staging permission stays, so that a project can commit the cleanup: rmoc-6.
- The Pi half of the advisory test moves: rmoc-1.
- External programs named opencode still resolve, and one doc part tells it: rmoc-3 and rmoc-5.
- The parked backlog item, the full suite, the test-name comparison and the CI times are leader steps.

## Not accepted

- Drop the release-tag proof for skills. A sidecar from before 2.136.2 has no rows for design skills, so the tag still has a use.
- Move to raw comparison in the proof of no edit too. A released file with other line ends is still not an edit.
