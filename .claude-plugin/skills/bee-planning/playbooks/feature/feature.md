# feature

You own the design. Plan, review, verify. Delegate implementation through
`bee dispatch prepare` and stay in the lead.

1. Map the affected subsystem with `bee-how`, run as a gather
   (`bee dispatch prepare --kind gather`), before you design anything.
2. Name the DATA shape first: the record the feature turns on, before any
   verb, flag or screen reads it. Pick its organizing structure before the
   delegate writes logic: a state machine over scattered booleans, a table or
   registry over branching, a typed model over repeated shape assumptions
   (`bee-principle-model-the-domain`). Decide the core types and the state
   that concurrent actors share first and on purpose. Run `bee-architect` and
   compare candidate shapes yourself; runners open only when the owner asks.
   Skipping stays as `architect skipped: <reason>`; do not fold the design
   decision silently into implementation.
3. Model an event-order flow with
   `bee-formal-verifying/references/statechart.md`: payment hold, capture and
   refund with retry, a message queue, a re-run or idempotent job, a
   multi-state workflow, a lock or lease. Do this only when a wrong order has
   a high impact and reading the code cannot settle it. Do it before the
   flow's code, when the host has that reference. Each break it reports stays
   a guess until a test on the real code fails the same way. With no such
   reference on the host (only for hosts on an older bee), skip this step and
   say so.
4. For a package or API that other code calls, write the caller's tutorial
   first: the README or usage page a stranger would follow to call it, with
   the real import, the call and its output. Check the design against that
   tutorial before any delegate writes code, and again at verify
   (`bee-principle-the-rebuild-test`). A tutorial step the code cannot honor
   sends the design back, not the tutorial. A feature no other code calls
   skips it as `tutorial skipped: <reason>`.
5. Write the throughput checkpoint as four todo items. A dimension that
   genuinely does not apply (single file, no fan-out) keeps its item with
   `n/a: <reason>` rather than being dropped.
   - **Blocking first steps.** Gates run before fan-out.
   - **Independent workstreams.** Disjoint files, services or layers
     parallelize. Shared writes serialize.
   - **Shared mutable state.** Default to splitting the target
     (`bee-principle-separate-before-serializing-shared-state`). Serialize only
     for real invariants.
   - **Smallest safe decomposition.** If one worker is best, name why.
6. Delegate the code to a worker started as a cell
   (`bee dispatch prepare --kind cell`) on the code role's configured model,
   with a specific scope: the file paths, the named data shape from step 2 and
   its organizing structure, and success criteria. Review its diff yourself.
   When the implementation admits several valid shapes (error handling,
   abstraction layer, test structure), compare the shapes yourself before you
   dispatch. Run `bee-arena` only when the owner asks.
   - Build a walking skeleton end to end first, with no stub left on that
     path.
   - Build the CURRENT slice only: headline the rest and leave it out of the
     cells.
   - Delegation is mandatory, with no skip-with-reason escape: neither a wish
     to save lines (`bee-principle-laziness-protocol`) nor "the app is small"
     exempts, because the gain is review separation, not lines saved. A lead
     that cannot dispatch owns the diff directly with the same review
     separation, and never replies that it is standing by for a nested agent.
   - Write no comment in the code, in any language. The why goes to a
     `docs/knowledge/` concept or to `bee decisions log`.
   - Edits are surgical. Re-ground against the source for upstream-derived
     files. Port a shared-primitive improvement to all its consumers and
     verify each. Commit liberally.
7. Check on the matching surface, and show the user-visible path, not only the
   unit under it. Use the cheapest real operation there, and name what waits
   for affected (`.bee/expertise/behavior-acceptance.md`, "Three times to
   verify"). An inconclusive run, or a run on a different surface, is not a
   pass; flag it.
8. Sync `docs/knowledge/` in the SAME change when behavior moves.
9. Keep a model that must stay true as the code moves with the
   `bee-formal-verifying` skill: it picks the code where a break costs most,
   proves the property can fail, and leaves a project-local verify skill under
   `.bee/verify/<name>/` with the files it covers and its sync commit. A
   change to covered code runs that verify skill; drift that piled up across
   merges takes `bee-formal-upkeep`. With neither skill on the host, skip this
   step and say so.
10. Leave small, ordered commits and stack follow-ups: build, verify and
    commit each small unit before the next
    (`bee-principle-sequence-verifiable-units`). Each cap commit ends with the
    `cell: <id>` trailer.
11. When the design is contested, tell the owner before shipping. Run
    `bee-interrogate` over the change only when the owner asks.
12. Land through the bee path in `playbooks/session/opening-a-pr.md`: the
    draft PR, `bee worktree merge` on green, and the `uat` door of
    `bee close`, which stays the owner's. Nothing here marks the PR ready or
    merges it by hand.

Code-coupled work (one feature, one migration) goes to a single owner with the
checkpoint inline; that owner fans out internally after the blocking phase.
Parent-level fan-out is for slices that produce independent artifacts (audits,
cross-subsystem investigations, competing experiments). Rewrite the checkpoint
at phase boundaries and start a fresh owner rather than chaining interrupts.

A green unit behind a path nobody can walk is not a result.

Reply: what you built, what you chose and why, open decisions. Tables for
design alternatives.

Proof line: the user-visible path shown, with its evidence (`green:live`).
