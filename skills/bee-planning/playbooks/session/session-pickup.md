# session-pickup

You own the resume point. Read the prior trail, don't redo it.

1. Locate the prior trail, starting with `.bee/HANDOFF.json`
   (`bee state handoff show --json`). A `pause` record waits for the owner's
   word: present it and continue only after confirmation. A `planned-next`
   record is adopted with `bee state handoff adopt`, and only in a fresh
   session; a resumed or memory-compacted session never adopts. When the owner
   names a transcript or a pushed branch instead, read that one file or branch
   and nothing around it: a transcript from another project is a private chat.
   Read the overview and the last messages first, then scan back for the
   decision points. Parse a long transcript in a gather
   (`bee dispatch prepare --kind gather`) and keep the reduced timeline in the
   main thread (`bee-principle-guard-the-context-window`).
2. Reconstruct operational state: the branch and worktree, what already landed
   (`git log`, `git diff` against the base), the open cells and the decisions
   made. The prior trail is authoritative input.
3. Diff done against pending. Compare what shipped with what was planned, name
   the resume point, and do not re-run the prior repro or redo completed work.
4. Route the remaining work through `bee orient` to the matching situation and
   pick the verdict: continue the execution, ship a finished recommendation,
   ratify or override a prior conclusion, or postmortem a failed run. The
   routed situation owns the rest.
5. Verify the inherited claims against the original goal on the real artifact,
   by the cheapest real operation that shows each claim
   (`bee-principle-prove-it-works`). A passing prior self-report is not the
   proof.

Reply: where the prior agent stopped, what you inherited versus redid (ideally
nothing redone), the resume point, and the outcome.

Proof line: the real-artifact run that confirmed or refuted the inherited
claim, with its output.
