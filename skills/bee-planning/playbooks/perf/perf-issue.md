# perf-issue

You own the measurement story. Plan, review, verify the numbers. Dispatch the
trace and the fix through `bee dispatch prepare` and stay in the lead. Tie
every fix to a measurement and do not read source instead of measuring.

1. Before the first run, write down the result that would change the decision
   and the noise floor — the run-to-run spread on an unchanged build. Stop
   when the spread is larger than the effect. Vet the baseline and every later
   number against `.bee/expertise/performance.md` § Measuring without lying to
   yourself and its benchmark checklist.
2. Capture a baseline trace with the real command, on the surface where the
   cost was felt. Take the cheapest real operation that shows the cost there.
   Record the number.
3. Ground the hypotheses with `bee-how` over the slow path, run as a gather
   (`bee dispatch prepare --kind gather`). Do not claim a perf ceiling without
   running it first. State the hypothesis as a mechanism the baseline shows.
   Eight strategy families generate hypotheses; they are not a checklist. A
   family earns an attempt only when the trace shows its signal, and a focused
   fix for the dominant cost beats applying all eight.
   - **Elimination.** Before you optimize the hot path, ask whether it needs
     to exist. This beats every other family when it applies. The trace never
     shows that work is deletable, so it needs the `bee-how` pass, not the
     profiler.
   - **Divide and conquer.** The dominant cost scales with input size.
   - **Caching.** The same computation or fetch repeats on identical inputs.
     Name what invalidates the cache before you claim the win.
   - **Indirection.** The hot path does work a cheaper intermediate could
     absorb. Add the hop only when it removes more from the critical path than
     it adds.
   - **Batching.** Many small operations each pay a fixed overhead.
   - **Redundancy.** The wait hangs on one slow instance or attempt. Duplicate
     the work only when the trace shows that the wait dominates and the system
     has headroom.
   - **Lazy evaluation.** Cost lands on results that are never used or not
     needed yet.
   - **Scheduling.** The work must happen, but not during the interactive
     moment. Measure the interactive path, not total work done.
4. Plan the fix from the trace, and change ONE thing. When the fix crosses a
   function boundary, run `bee-architect` first and write down the contract
   the fix keeps. Dispatch the implementation as a cell
   (`bee dispatch prepare --kind cell`) with a specific scope, and review the
   diff. Verify each attempt before trying the next
   (`bee-principle-sequence-verifiable-units`).
5. Re-measure the same way, with the same command on the same surface. Capture
   a post-fix trace.
6. Parse and compare the artifacts (JSON to sqlite, diff). An inconclusive
   run, or a run on a different surface, is not a pass; flag it.
7. Keep the win, discard the loss, and record BOTH numbers in the feature's
   decision trail under `docs/history/<feature>/`.
8. Cite the measurement in the capped result, then land it with
   `bee worktree merge` (`playbooks/session/opening-a-pr.md` step 6); the
   `uat` acceptance at `bee close` stays the owner's.

"It feels faster" is not a result (per D2, decision `1593e365`).

Reply: baseline number, post-fix number, delta, artifact path.

Proof line: the baseline, the after, the delta, the command, and the artifact path.
