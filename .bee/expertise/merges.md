# How to resolve merge conflicts

Craft for turning an in-progress merge or rebase conflict into a finished,
intent-preserving result — never a diff-guessing exercise, and never a
silent `--abort`.

## Where to look

| Situation / goal | Entry |
|---|---|
| A merge or rebase just landed in conflict | See the whole state first |
| About to resolve a hunk | Recover intent from primary sources, not the diff |
| Two sides changed the same code differently | Resolve each hunk: preserve, or pick and record |
| Tempted to fill a gap neither side wrote | Never invent behavior neither side has |
| The conflicts are resolved and staged | The checks are part of the resolution |
| Ready to close it out | Finish the merge; abort is a recorded escalation |
| Conflicts recur commit after commit during a rebase | Rebase: same discipline, once per commit |

## See the whole state first

When a merge or rebase conflict lands → do not open the first conflicted file
and start typing. Look at the whole state first: which paths are conflicted, the
commit sequence on both sides, and a full read of each conflicted file end to
end — including hunks git resolved automatically, which can still be wrong.

## Recover intent from primary sources, not the diff

When about to resolve a hunk → read the commit message on each side, the PR
description if one exists, and the linked ticket. The diff shows what changed,
never why.

## Resolve each hunk: preserve, or pick and record

When two sides changed the same code differently → try to keep both intents in
the final hunk. When the two are genuinely incompatible, pick the side that
matches the merge's stated goal and write one line next to the resolution (the
merge commit or a decision-log entry) naming what you kept and what you dropped.

## Never invent behavior neither side has

When a hunk conflict has no clean answer → do not write a compromise
neither side actually contains — a threshold halfway between the two, a
fallback neither commit tested, a "safe default" invented on the spot.
If preserving both is impossible and neither's stated goal clearly wins,
that is a decision for whoever owns the tradeoff, not a hunk to resolve
alone.

Flag it and ask, or pick one and record it as an explicit, named guess — never
let it look like a considered decision.

## The checks are part of the resolution

When the conflicts are resolved and staged → run the project's checks —
typecheck, then tests, then format, in the order the project declares them —
before treating the merge as done. Fix whatever the merge broke in this same
pass, not as a follow-up task.

## Finish the merge; abort is a recorded escalation

When the resolution and checks are green → stage everything and finish it —
commit for a merge, continue for a rebase, repeating across every remaining
commit. Aborting is not the default off-ramp; reach for it only as a
deliberate, recorded escalation — a decision that this merge should not happen
at all, made and stated out loud.

## Rebase: same discipline, once per commit

When rebasing rather than merging → apply the same moves once per commit: see
the state of the current conflicted commit, recover its intent from its own
message, resolve each hunk, never invent, run the checks, then continue. The
intent that governs each conflict is that of the commit being replayed, not of
the branch it lands on.

## Related guides

Neighboring disciplines, each loaded only when its trigger applies —
never alongside this file by default.

- [debugging.md](debugging.md) — read when the checks fail after a
  resolution and the cause of the break is not obvious from the merge
  itself.
- [operations.md](operations.md) — read when the change the merge lands
  is risky enough to need its own rollout thinking, independent of how
  the conflict was resolved.
