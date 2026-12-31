# Hat synthesis: hat-once

Scope consulted: D1 to D10 of `CONTEXT.md` at `da88d1d8b`, before a solution existed. One round, 2026-12-31. Answered: all five seats. Silent: none.

| Seat | Model | Dispatch | Job |
|---|---|---|---|
| hat-facts-gaps | opus | 83b1212d | job-1798714074728-8197-1 |
| hat-alternatives | opus | 7db70630 | job-1798714074729-8199-1 |
| hat-user-impact | opus | 46143bd6 | job-1798714074735-8214-1 |
| hat-risks | fable | 2f7d55c2 | job-1798714074726-8191-1 |
| hat-value | opus | 3f5d35a0 | job-1798714074724-8190-1 |

## Taken

- The report line "given, never used" counts a silent cell as "not used" (all five seats). It must count only cells that answered. Cell hatonce-1.
- `worker-cell.md:154` still orders a principle answer (user-impact, value). Cell hatonce-1.
- The refusal, its helper and the hint in `run.rs` go; no new field is needed, because the trace already keeps three states (alternatives, value). Cell hatonce-1.
- One text with two branches at the three Rust sites: answers for this scope exist, so finish the plan and record; none exist, so run the hats. The program cannot know which one is true, and the text says so (all five seats). Cell hatonce-2.
- Order of the record: decisions, last plan edit, ref, gate. A ref that is old only because a decision of another lane moved the anchor is recorded again, with no new run (facts-gaps, risks, user-impact). Cell hatonce-2.
- The digest names the seats that answered, the seats that did not and the scope, in its first 500 characters, because the ref keeps only those (risks). Cell hatonce-2.
- The claims audit and the structure check need a plan, so they move from the facts-gaps seat to the one self-check of the leader (facts-gaps, alternatives, value). Cell hatonce-2.
- An old fresh ref stays valid after an upgrade. A stale one that did not come from hats opens the five seats one time (user-impact). Cell hatonce-2.
- The gate message names a silent seat. When proof on a major risk is missing, the dependent part stops (user-impact). Cell hatonce-2.
- The shuffled scoring of hat answers goes, because the seats answer different questions (value). Cell hatonce-2.
- Blind lanes: only the opening rules change, not the procedure (value). The opening rules in `bee-architect` and `design-sketch.md` change too (facts-gaps, alternatives). Cell hatonce-2.

## Changed

- "Delete the principle rule" becomes "cut the principle half": the same rule also covers spoken rule ids, which D1 does not name (alternatives).
- Tests: no test guards this area (facts-gaps). The proof is a run of the real program in a throwaway project by the tester. No new unit test: the owner refused them on 2026-12-27.

## Not taken

- A check in the program that a digest comes from hats. D9 keeps the gate conditions, so only the text guards this. It is named to the owner as an open limit.
