# autonomous-run

You own the exit condition. Define done, then drive to it without stopping.

1. Check four trust preconditions before the first iteration, and stop on any
   no: the task was done once by hand, so you know what finished looks like;
   the agent has the tools the task needs; every stage can stop the line, so a
   red check halts the run instead of passing a bad state along; and failures
   that repeated already became checks.
2. State the exit condition as a checkable predicate before the first
   iteration: tests green, repro fixed, all N cells capped, pixel-diff zero.
3. Pick the wake mechanism. Work that fits this session keeps driving in it.
   Work that must outlive the session runs under `bee herding control-loop`,
   which wakes one cold iteration per role, and each iteration reads the state
   on disk, never a memory of the last one. Size the wake interval to when the
   result is worth re-checking.
4. Each iteration makes the smallest change the evidence justifies, verifies
   it against the predicate, commits if it advanced, and discards changes that
   did not help, including any that only "might help". Sequence the work in
   verifiable units (`bee-principle-sequence-verifiable-units`) and verify
   each one before the next, not in one batch at the end.
5. Mid-run discoveries are yours. Address broken skills, related bugs, flaky
   verifiers, review noise, tooling failures, orphaned follow-ups and fixable
   drift yourself, routed through `bee orient` like any task. Put out-of-band
   fixes in their own cell. Do not park reversible work for the owner and do
   not stop to ask. Surface only irreversible actions, genuine product or
   preference calls no experiment can settle, or a real dead end. Keep the
   predicate as the main drive and return to it after each side fix.
6. Checkpoint every iteration with a row in the feature's decision trail
   (`bee-show-me-your-work`) under `docs/history/<feature>/`: what changed and
   whether the predicate moved.
7. Stop when the predicate is met. A plateau is not a stop, so keep going and
   pivot the approach to push past it. Surface a genuine dead end rather than
   spinning, and never relax the predicate to declare victory. When the work
   lives in a worktree, land it on green with `bee worktree merge` from the
   main checkout without asking, and stop at the `uat` door of `bee close`,
   which stays the owner's (`opening-a-pr` step 6).

Reply: the exit condition, iterations run, what landed, what was discarded,
final predicate state.

Proof line: the predicate's own output on the final state, verbatim.
