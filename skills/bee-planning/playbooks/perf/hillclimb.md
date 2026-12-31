# hillclimb

You own the metric and the experiment's integrity. Supervise and review;
dispatch the attempts through `bee dispatch prepare`. This is for sustained,
iterative improvement of one measurable thing against a target. A one-off fix
is `bug-fix` or `perf-issue`; this is the loop.

Core discipline: one change, one measurement, keep or revert. Never stack
untested changes, and never claim a win from code inspection
(`bee-principle-prove-it-works`).

1. Ground the workload and architecture before choosing the ruler. Run
   `bee-how` over the target as a gather
   (`bee dispatch prepare --kind gather`), name the realistic workload
   dimensions that can move the result (data size, history, state,
   concurrency), and select a case that reproduces the user's complaint. If no
   case reproduces it, fix the repro instead of hillclimbing. Then fix one
   metric, the direction that counts as better, and a checkable stop predicate
   that pairs a target with a floor on attempts (for example "at least 50%
   better than baseline and at least 10 iterations"). Use the user's numbers
   when given, otherwise agree them.
2. Build the measurement harness, prove its sensitivity, then freeze it
   (`bee-principle-build-the-lever`). Run contrasting realistic workloads and
   confirm the target case reproduces the symptom while easier cases separate
   as expected. If the ruler cannot distinguish them, revise the workload or
   metric. Once frozen, one repeatable command emits the metric, sampled
   enough to clear the noise (the median of several runs, not a single run);
   changing it invalidates every earlier number. Vet the harness against
   `.bee/expertise/performance.md` § Measuring without lying to yourself and
   its benchmark checklist before it freezes. Record the baseline metric and a
   green run of the regression gate (the tests that must keep passing) before
   any change.
3. Open the decision trail with `bee-show-me-your-work`, committed under
   `docs/history/<feature>/`: one row per attempt with id, hypothesis, change,
   before, after, delta, tests, verdict (kept or reverted) and note. Read it
   before each attempt. Keep the trail file outside the files an attempt
   touches, so a revert never removes it.
4. Ground each hypothesis in the architecture model from step 1, so it names a
   specific mechanism ("defer X off the boot path because it blocks first
   paint"), not "try memoizing something".
5. Loop, one hypothesis per iteration:
   - Dispatch the change as a cell (`bee dispatch prepare --kind cell`) on the
     code role's configured model with a tight scope; supervise and review the
     diff rather than typing it (`bee-principle-guard-the-context-window`).
     When several independent hypotheses are live, fan them to parallel cells,
     each in its own worktree
     (`bee-principle-separate-before-serializing-shared-state`).
   - Measure before and after with the frozen harness, and run the regression
     gate.
   - Accept only when the metric moves past noise and the gate stays green.
     Otherwise revert the change in full; a tweak that "might help" does not
     ride along.
   - One commit per accepted fix, staging only the files you changed
     (`git add <files>`, never `-A`). Log the row either way, kept or
     reverted.
   Each iteration ends in a check before the next begins
   (`bee-principle-sequence-verifiable-units`). If the run is unattended,
   borrow only the wake mechanism from the autonomous-run playbook
   (`playbooks/session/autonomous-run.md`), not its stop rule: this playbook's
   stop criteria below govern.
6. Push past the first plateau. A plateau is not a stop — it means pivot the
   hypothesis, not give up. On a stall, several rejects in a row, pivot
   category, combine near-misses, re-read the source, or try something more
   radical before concluding the hill is climbed. Correctness and simplicity outrank the number
   (`bee-principle-laziness-protocol`): revert a win that breaks behavior, and keep a
   simplification that holds the number.
7. Stop when the predicate of step 1 is met, or when the remaining ideas are
   genuinely marginal and not worth their cost. Never loosen the stop rule,
   and do not quit while cheap untried hypotheses remain. If you are stuck,
   surface it instead of spinning.
8. Land the accepted commits with `bee worktree merge`
   (`playbooks/session/opening-a-pr.md` step 6), capped and in the order they
   landed; the `uat` acceptance at `bee close` stays the owner's.

"It feels faster" is not a result (per D2, decision `1593e365`).

Reply: the metric and target, baseline to final with the percent delta,
iterations run (kept vs reverted), each accepted fix on one line, the decision
trail path, and the best idea you would try next if pushed further.

Proof line: the baseline, the after, the delta, the command, and the artifact path.
