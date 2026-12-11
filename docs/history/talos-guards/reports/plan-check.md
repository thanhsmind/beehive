# talos-guards — plan check (hat wave, 5 seats)

Seat reports (main checkout mailbox):
- hat-facts-gaps: .bee/mailbox/job-1796984646071-1676561-1/report-1.md
- hat-risks: .bee/mailbox/job-1796984646071-1676562-1/report-1.md
- hat-value: .bee/mailbox/job-1796984646071-1676564-1/report-1.md
- hat-user-impact: .bee/mailbox/job-1796984646071-1676566-1/report-1.md
- hat-alternatives: .bee/mailbox/job-1796984872056-1700629-1/report-1.md (first spawn failed on a binary check; the rerun succeeded)

## Blockers and the fix applied

| Blocker | Seats | Fix |
|---|---|---|
| The check sat after `teardown_companion_if_present`, the first mutation on a companion worktree | facts-gaps, risks, value | D4: the check runs after `split_carried_proof` and before the teardown; tg-2 row (b) |
| D2 refused paths in the bookkeeping roots and on re-merge | risks | D2: skip `main_bookkeeping_roots`; exempt a cell whose commit is on main |
| D1 as a refusal broke `a_stored_patch_id_missing_from_the_branch_reads_stale` | alternatives | D1 classifies only; D2 alone refuses |
| An unpinned install with a MAL- id on an old version was denied | user-impact | D7: deny only a pinned spec |

## Warnings applied

Path normalisation (D2), work on main (D1), escape flag (D4a), remedy verbs (D4), off switch and narrow role nouns (D12, D14), snapshot per tool_use_id with temp+rename (D11), git hooks dir in a worktree (D11), audit only around package-manager commands and no repo-tracked files (D11), skipped-verification cache (D10), private index (D8), allow list (D11a), outbound call documented (D11a), herded workers run the hook (D5), the older-binary skew (tg-11 does not rewire this repo's settings), tg-5 split into tg-5, tg-9 and tg-11 with testers, regen steps inlined, real prepare payloads in tg-4 row (g), shared merge base and patch ids (tg-1).

## Warnings recorded, not applied

- D12 is easy to evade with a typed marker: recorded as a misuse guard, nonce deferred (CONTEXT Deferred Ideas).
- Codex spawn path not covered: deferred.
- Hook cost on Bash: the audit runs only on package-manager commands; the hook process itself still starts on every Bash call and returns early.
