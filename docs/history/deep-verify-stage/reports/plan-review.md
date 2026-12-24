# Plan review synthesis

Seats that answered: facts-gaps, risks, value, user-impact. Dropped: alternatives (spawn refused while the installed binary was replaced). The mailbox was read-only for each seat, so the digests came from the pane logs.

## Taken

- The two marks, `range` and `range --risk` start points, and the step back after a serious fault (facts-gaps 1, risks R1 and R2, user-impact 1 and 4).
- `void`, `start --again` and `waive`, each with an audit row (R3, R6, user-impact 2).
- A report file for a finished run, the actor, `merge=union`, and who commits the row (R4, R5, facts-gaps 4, user-impact 6).
- `.bee/config.json` is always shared, and the check uses the globs of both ends (R7, facts-gaps 6).
- An unreadable base at the merge gives the full suite when a map exists (R10).
- The cadence counts finished `all` runs only (user-impact 5).
- The door tests, the pinned release tests, the four Rust strings and the claim door have an owner cell (facts-gaps 5, 7, 8, 9).
- A coarse map with no hole check, and one early timing run (value 3 and 4).
- The refusal text (user-impact 8), the binary install after the merge (R12), the expertise file (R11).

## Dismissed

- Keep the release door off until one deep run is clean (value): D6 is an owner rule. The door names the range to run, so one risk run opens it.
- Move the D4 text to an own first cell (value): all cells reach main in one merge, so it saves no time.
- A `bee doctor` advisory for a map with no CI (R9): the rule text and the config reference state it. It can become a backlog item.
- Judge zero tests for each target of one command (R8): cargo prints zero for normal targets. One command names one target instead.

## After the review

The owner changed D6 (no block by default) and D8 (no CI wait in the bee release) and asked for D10. The reviewers did not see these parts. D6 removes a block and the waive verb. dvs-8 has its own tests, and dvs-6 checks it.
