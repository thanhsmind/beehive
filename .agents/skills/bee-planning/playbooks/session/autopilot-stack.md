# autopilot-stack

You own the chain, never an owner's merge. Build and verify the queue with full
autonomy, then land the verified chain in one ordered pass and stop at the uat
door, where the owner reviews it.

This is `autopilot-full` with a different terminal. There a clean verdict
authorizes that unit's own merge. Here it appends a link to one verified
chain, and the chain lands as a whole.

1. **Run the owner loop unchanged.** Start one owner per unit as
   `autopilot-full` step 2 says. Owners parallelize when the work is
   self-contained.
2. **Audit on a fixed cadence.** The root runs the audit tick of
   `autopilot-full` step 6, armed as `bee herding control-loop`, never left to
   memory. The playbook that each tick re-reads from main is this one
   (`git show main:skills/bee-planning/playbooks/session/autopilot-stack.md`),
   and the exit condition is the one from step 3.
3. **Hold the owner's gates.** State-then-wait, so a request to state the plan
   is not a go. On the owner's explicit go, write the program objective as a
   checkable exit condition and drive it as `autonomous-run` does, so the run
   continues across turns until the chain is done. On the owner's stop, every
   owner takes an immediate zero-writes hold.
4. **Verify at STACK-READY.** The owner reports STACK-READY with the exact
   head SHA. The root verifies that SHA as `autopilot-full` step 4 says.
   Nothing enters the chain unverified.
5. **Append on a clean verdict, never land early.** No owner merges, arms
   auto-merge or closes: exactly one merger runs `bee worktree merge`, and only
   at step 8. A clean verdict appends the unit to the one chain, in verified
   order or an order the owner specified.
6. **Single writer on order, parallel writers on builds.** An owner pushes
   only its own branch, `git push --force-with-lease` after an `ls-remote`
   check, and reports its tip and the unit it follows. The root owns the
   chain's order and records it in the decision trail. Nobody else reorders
   it.
7. **Absorb drift at the root, then re-verify what moved.** The root absorbs
   movement of main through the merger: owners never rebase, and a conflict
   goes to the merger as a cell, per `orchestrate` § Merge safety. Re-check
   the verdicts per `shipping` step 3; anything that actually drifted goes
   back through step 4 before delivery. A genuinely new pin stops for the
   root's countersign (`autopilot-full` step 6).
8. **Land the chain in order, then stop at the uat door.** When every link is
   verified at its current head, land bottom first with
   `bee worktree merge --id <unit>` from the main checkout, without asking,
   one merge at a time in one pass over the chain. A project that sets
   `uat_stop` to `"merge"` presents the chain for the owner's yes first, as
   `bee-swarming` describes, and this playbook does not override that choice.
   Stop at the `uat` door of `bee close`, which stays the owner's
   (`opening-a-pr` step 6). Stop at the first refusal of the verb, with its
   own message.
9. **Deliver the chain.** The deliverable is one linear chain of verified units,
   reviewable bottom-up, every link carrying its verifier verdict in the PR body
   or a comment. The owner reviews it at the uat door.

**Choosing between the autopilots.** `autopilot-full` when the units are
independent and each may land as its verdict arrives. `autopilot-stack` when
the owner wants to see the verified chain whole, the work is sequenced or
coupled, or a single landing is wanted.

Reply: the first and last unit of the chain, a one-line verdict summary per
link, and anything parked or excluded with the reason.

Proof line: `git merge-base --is-ancestor <head> main` for each landed link, and
the verdict comment link per link, verbatim.
