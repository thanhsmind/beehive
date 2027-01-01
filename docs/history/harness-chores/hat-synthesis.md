# Hat synthesis: harness-chores

Scope consulted: D1 to D9 of `CONTEXT.md` at `26928a61d`, before a solution existed. One round, 2027-01-01, about 04:29 to 04:32 UTC. Answered: all five seats (facts-gaps, alternatives, user-impact, risks, value). Silent: none.

| Seat | Model | Dispatch | Job |
|---|---|---|---|
| hat-facts-gaps | opus | f755d9ac | job-1798777734382-5861-1 |
| hat-risks | fable | 0b4cfc92 | job-1798777734383-5863-1 |
| hat-user-impact | opus | 1ef0fc29 | job-1798777734391-5873-1 |
| hat-value | opus | 8731ef52 | job-1798777734394-5881-1 |
| hat-alternatives | opus | 770bff67 | job-1798777734396-5890-1 |

## Taken

- The native worker is never asked for `skipped`, `unknowns` and `stopped`. The form gets the three keys (facts-gaps, alternatives, user-impact). Cell hc-3.
- `[]` and "no answer" are mixed on the mailbox path. `[]` is kept, and the brief asks for it (facts-gaps, alternatives, user-impact). Cell hc-1.
- An item with no receiver is shown with that label, under a visible limit, and is not classified (value, alternatives). Only an item that names the leader or a different cell stays out, with a count. Cell hc-1.
- A lead sentence and the source commit tell the reader that a line is a record and not an order or a present blocker (user-impact, risks). Each item is one line, so it cannot forge a label (risks). Cell hc-1.
- An unreadable cell, an absent cell and a capped cell with no report get different words (facts-gaps, risks). Cell hc-1.
- The leader digest and the wave row show the left items, also `stopped` (value, alternatives). This is the route for an item that names a cell with no dependency. Cells hc-1 and hc-4.
- Outcome and files are filled before the commit trailer check, because an empty list skips it (all five seats touch this; facts-gaps and value give the line). Cell hc-3.
- The git source for one cell is the union of its trailer commits, not HEAD and not the branch diff (facts-gaps, alternatives, value, risks). A list of the worker stays, and a difference is stored beside it (risks). No trailer commit never gives an empty list (risks). Cell hc-3.
- One quote rule for each scanner that reads the same command (facts-gaps, risks, alternatives). The fault also hides a real command, so the check has refusal cases. A quoted `>` is a second cause (facts-gaps, alternatives). Cell hc-2.
- `cd` counts only as `cd <literal folder> && …`, one time, first (risks, alternatives). Cell hc-2.
- The merge view has its own states and does not read `Ok` of the door as fresh. A dirty tree is named (facts-gaps, risks, user-impact, alternatives). It is computed at read, only for the worktree of the active feature. Cell hc-4.
- A wave with only native items is `waiting`, not a failure (user-impact). A done row that is not capped has its own count (value). Cell hc-4.
- Text goes only where hc-3 makes it redundant. No selector is built, because the template has the role and path conditions (value, alternatives).

## Dismissed

- Give a code cell only a count of items with no receiver (user-impact): a red test with no named receiver is then not in the prompt, and D1 forbids that.
- No file matcher (value): D1 names it. It matches a full path only, and a glob names nobody.
- A tokenizer only for the read-only guard (risks, second option): it leaves the hole in the other guards.
- Exit code 1 for each wave that is not done (risks): a native wave is normal. The state carries the meaning.
- Permit `$(` inside single quotes: D4 does not ask for it, and the refusal protects the double-quoted form.
- A quoted lone separator, `rg "|" file` (facts-gaps): it needs a token type in ten callers. It is named as a limit.
- Move the file list to git only (value): a worker list that differs is evidence.
