# Hat synthesis: prompt-shrink

Scope consulted: D1 to D9 of `CONTEXT.md` at `9f253eb96`, before a solution existed. One round, 2026-12-31. Answered: all five seats. Silent: none. Only hat-risks (Fable) read the trial patch; the other four judged the source text.

| Seat | Model | Dispatch | Job |
|---|---|---|---|
| hat-risks | fable | d644344e | job-1798729763075-5041-1 (report-1, report-2) |
| hat-facts-gaps | opus | 9e8a720e | job-1798729763075-5042-1 |
| hat-alternatives | opus | 92d290da | job-1798729763075-5043-1 |
| hat-user-impact | opus | 27486c2c | job-1798729763075-5044-1 |
| hat-value | opus | e7986409 | job-1798729763076-5045-1 |

The first path of the patch was not readable in the sandbox of the seats. This was an error of the leader. The Fable seat stopped with status `question`. The leader answered that question one time with a readable path, and the seat finished its one answer. No second round opened.

## Taken

- The trial patch does not go in as it stands. One hunk fails a contract test (`bee-eval-upkeep` leaves `bee-hive/SKILL.md`). Five change a safety boundary or a right of the owner. About 30 lose a limit or a stop condition (hat-risks). Each writer judges the hunks by the rows T1, S1 to S5, H1 to H3, W, A, V, R, P, X, Q and K of report-2. Cells ps-1 to ps-5 and ps-10.
- Shrink by reader, not by file. A herding worker does not get `execute.md`, and its boot text forbids process documents. A rule in a worker prompt stays in full there (all five seats). Cell ps-1.
- The most loaded text is the brief of a dispatched worker: the envelope in `mailbox.rs` with the rendered `worker-cell.md`. "Check limits" and "Proof rules" say the same thing two times (hat-value, hat-user-impact, hat-alternatives). Cell ps-1.
- Five habits lose rules: "only" and "never" fall off, a stop condition goes as filler, a merge drops the safety half, a named thing becomes an adjective, the actor changes (hat-risks). They stand in `writer-card.md`.
- Bytes that code reads or tests pin stay as they are (hat-facts-gaps, hat-risks). The list is in `writer-card.md`.
- Each shared file has one owner (hat-alternatives).
- One reader who wrote nothing compares the removed lines (hat-alternatives). This is the tester of the feature, not an extra checker for each writer.
- References, expertise and principles: many files are kept with a reason (hat-value, hat-alternatives, D6).
- The generator runs one time, after the last writer. Dispatch runs from the main checkout, because an edited template stops a dispatch from this worktree (hat-facts-gaps). Cell ps-12.
- Design text: only the six `SKILL.md` files and `additions/` belong to bee (hat-facts-gaps, corrected by the sync script). Cell ps-11.

## Decided by the leader

- **Trigger of `bee-researching` (row P1).** The audit names this change on purpose and D2 removes orders that make unneeded work. The new trigger is: the user asks, the territory is unfamiliar, or approaches lead to different results and the repository has no pattern. "Unfamiliar territory" stays, because a planner cannot see there what evidence would change.
- **Expertise.** The guides stay universal, as their README demands. A writer removes a repeat, an explanation that gives no rule, and an order that starts unneeded work. Headings, rules, checks and thresholds stay.
- **`worker-details.md:259`** names a consult before the cap that no text orders since the hats became the consult. The dead name goes. The form of the short digest stays, because the nudge consult uses it.
- **Three conflicts for a native worker** (hat-user-impact, fact 2). `execute.md` joins the list of inputs for a native worker. A short file may be read whole. A worker adds a missing piece only inside the files of its cell; a different file is a question.
- **Pins.** A `doctrine_ref` line number, a list row or an allowlist line that points at moved text may be corrected to the new place. No pin is made weaker and no test is added.

## Not taken

- Edit only the text that loads most (hat-value, as an order of work). D1 wants all text read. It sets the depth, not the scope.
- One finished example before the other writers start (hat-alternatives). The rows of report-2 give the same help, and all writers can start together.
- Remove duties that the owner set: the diagram rule of `bee-capturing`, the deep-verify item first, the reference before a long reply (hat-user-impact, marked as duty). D3 keeps them. The owner hears them in the closing report.
- The prompts teach three proof results and the code takes four (`green:red-first`). It was so before, and it is not a shrink. The owner hears it.
