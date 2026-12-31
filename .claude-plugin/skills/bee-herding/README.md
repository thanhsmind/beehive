# bee-herding — operator's guide

`SKILL.md` is written for the agent. This is written for you.

## What you get

One herdr workspace, two tabs:

```
cockpit ─┬─ chat      (yours)
         ├─ dispatch  (loops: starts work in isolated worktrees)
         └─ merge     (idle: an owner gesture you run by hand)

runtime ─── up to `herding.limits.concurrency` working agents, one per backlog item, each in its own worktree
```

Every interval, **dispatch** looks for a free runtime slot and a ready backlog item, and starts an agent on it — but only if you have turned dispatch on (see step 3 below), and only in an isolated worktree that never touches main. **Merge is not a loop.** You run it by hand to retire finished worktrees. That is deliberate: merge is the one action that lands work in main, so a human is present whenever it happens.

## Before you turn it on

**1. Main must be clean.** `bee worktree merge` refuses on a dirty main, and the merge role runs *in* main. Check:

```
git -C <main-root> status --porcelain
```

If bee's session logs show up there, untrack them once (they are meant to be ignored):

```
git -C <main-root> rm --cached .bee/logs/*.jsonl
git -C <main-root> commit -m "chore: untrack bee session logs"
```

**2. Know where the loop stops.** It runs `tiny` and `small` work, and parks `standard` and `high-risk` work at the scope stop for your answer, at every `gate_bypass` level (rule: agents-gates-never-self-approved).

**3. You must explicitly enable dispatch — it will not run on its own.** Dispatch refuses to build *any* dispatchable set until you create an owner enable marker:

```
touch <main-root>/.bee/tmp/bee-herding.enable
```

The CLI verbs `bee herding enable` and `bee herding disable` are **not built into the current binary**: `touch` and `rm` are the gesture, and bee automation never makes it. `ls <main-root>/.bee/tmp/bee-herding.enable` or `bee herding status` reports whether the marker is present.

To disable dispatch again, remove the file (`rm <main-root>/.bee/tmp/bee-herding.enable`). The loop keeps running, and from the next interval it polls and does nothing. This interlock is load-bearing: a feature that has just finished exploring already meets every condition of step 4, so without the marker dispatch would start unattended work on whatever exploring last produced. Only you create the marker — never an agent.

**4. There must be something ready.** The loop does not invent work — it picks up items *you* have already taken through exploring. Once dispatch is enabled, an item is dispatchable only when **all four** hold:

- its backlog row is `in-flight` and carries a `` Feature `<slug>` `` annotation
- `docs/history/<slug>/CONTEXT.md` exists (exploring is done)
- no worktree exists for it yet
- it has no cells yet

If nothing satisfies that, the loop does nothing. That is not a bug: the queue is empty, and you fill it.

## Turn it on

```
herdr workspace list                     # find your workspace id
bash .claude/skills/bee-herding/scripts/bootstrap-cockpit.sh \
    --workspace <id> --main-root <absolute path to the MAIN checkout>
```

`--main-root` is required and must be the main checkout, never a worktree — `bee worktree new` and `bee worktree merge` both refuse from inside a linked worktree, and a misrooted dispatcher would fail every cycle while dutifully continuing.

This starts **only the dispatch loop.** The merge pane is created but left idle (see "Retiring finished work" below).

Useful first: `--dry-run` prints the herdr commands and executes nothing. `--no-start` builds the layout without launching the loop.

**Or start the skill.** Type `/bee-herding` with no `--role`, or ask your agent in words to start the herding. The agent resolves `<main-root>` and the workspace id, checks that main is clean and that no cockpit is running, and then runs `bootstrap-cockpit.sh` for you, with `--dry-run`/`--no-start` if you ask.

## Retiring finished work (the merge gesture)

When you want finished worktrees merged into main, run merge yourself, in the merge pane (or any shell rooted at the main checkout):

```
<main-root>/.bee/bin/bee herding control-loop \
    --role merge --main-root <main-root> --timeout 5400 --once
```

It makes one pass: checks each finished worktree's capped cells for a recorded proof line, merges it, closes the merged pane, and stops cold — no retry — on a conflict or missing proof. Then it exits; nothing merges again until you run it again.

## Is it working?

Watch your chat pane. Working looks like:

- `dispatch: picking <PBI-ID> — <reason>` before anything is created
- `dispatch: refusing <PBI-ID> — <what it saw>` when it declines something
- `merge: <slug> merged and cleaned up`

**Silence is ambiguous**: either nothing is ready, or all worker slots (`herding.limits.concurrency`) are busy. Both are normal. `herdr pane list --workspace <id>` shows which — a runtime pane per live item, labelled with its worktree.

## Stop and resume

```
touch <main-root>/.bee/tmp/bee-herding.stop     # dispatch loop exits at the next boundary
rm    <main-root>/.bee/tmp/bee-herding.stop     # it can be started again
```

Nothing needs killing. The dispatch loop checks that file both before and after every iteration, so a stop created mid-iteration takes effect at that boundary, not a full interval later. The path is under the **main checkout** — that is the file the loop and the bootstrap both look at.

**The stop file does NOT stop working agents already running.** Each one is its own `claude` session in its own runtime pane and worktree, and never reads the file; stopping the loop only means that no *new* agent is spawned. To stop a running one — also one that does something you do not want — close its pane (`herdr pane close <pane_id>`) or open it and talk to the agent. Its worktree survives either way (`bee worktree list` shows it). To disable *dispatch* without stopping the loop, remove the enable marker (step 3 above).

Removing the stop file does not restart the loop: it only lets it be started again. Re-run the bootstrap.

## When something happens

**`merge: <slug> came back MERGE_CONFLICT` — needs you.** The merge was abandoned before any commit existed; main is untouched. It is a real semantic conflict. Investigate, then clear the marker so a later merge gesture will consider that worktree again:

```
rm <main-root>/.bee/tmp/bee-herding.red.<slug>
```

**`merge: <slug> came back WORKTREE_MERGE_PROOF_DEBT` — needs you.** One or more capped cells for that feature carry a report with no valid proof line; the merge refused before touching main. Re-cap the named cell(s) with a real proof line (`bee cells finish --id <id> --report '{...}'`), then clear the same marker.

Until you remove the marker, the merge gesture skips that worktree. **This is on purpose.** Merge never retries a red on its own: both refusals change nothing, so only your fix (resolve the conflict, or re-cap the cell) changes the outcome.

**An anomaly is reported once, not once per cycle.** An unlabelled runtime pane, or one whose agent died mid-item, is reported and then left alone — never silently reclaimed. Its slot stays held until you deal with it. Four of those deadlock the runtime.

**Bootstrap refuses: "a pane labelled `dispatch` already exists".** Either a loop is running (stop it first), or the label is left over from a dead one — a label outlives the process that set it. Clear it:

```
herdr pane close <pane_id>          # or
herdr pane rename <pane_id> --clear
```

Stopping the loop alone does not clear the label.

## What it will not do

- **It will not merge past a real conflict or a capped cell with no recorded proof**, ever, on its own — CI runs the full declared suite against the merged main on every push, the deterministic net.
- **It will not exceed `herding.limits.concurrency` concurrent working agents (unset, bee sizes it from the CPU count).**
- **It will not decide an item is finished because its agent went quiet.** Only bee's own record — cells capped with recorded evidence — counts as finished. An agent reports idle the moment it stops typing, whether it is thinking, waiting, or dead.

## What it does NOT reliably do — read this

- **The lane filter is NOT a hard-gate containment.** Do not assume the loop "will not pick up hard-gate work": in an adversarial review the classifier passed **8 of 8** real backlog rows, one of them "delete the entire JS runtime." It matches English keywords against the row's text, and most real rows are not in English. Treat a lane-safe verdict as "no obvious keyword hit," never as "safe." The dispatcher's own reading of each row, refusing when unsure, is the real filter, and even that is advisory. What contains this system is the enable marker, merge being a gesture, worktree isolation, the slot cap, and the stop file — **not** the lane filter.

## Things worth knowing

- **The working agents run with permission checks bypassed and no allowlist — this is a knowingly accepted risk (owner decision).** This, not the lane filter, sets what damage is possible: the filter decides *which item* is picked up, not *what commands* the agent may run. **Blast radius:** each agent is confined to its own git worktree and branch until a merge — a git boundary, not a security sandbox: it shares the machine, network, credentials and every ambient tool. What bounds it: see "What it does NOT reliably do" above, and SKILL.md "Safety boundaries".
- **The two control panes are NOT bypassed — they run an enumerated command surface.** Dispatch and merge each carry an `--allowedTools` allowlist sized to what they do, never "read-only" (which would stall them) and never `bypassPermissions`. Dispatch creates worktrees. Merge writes to main (aborts, merges, deletes branches, drops grants), but runs no verify and executes no code the working agents wrote; its proof check only reads cell records. See SKILL.md "Safety boundaries".
- **Verify runs one at a time**, behind a lock shared by main and every worktree. Several concurrent verifies on a normal laptop produce red results caused by memory pressure, which look exactly like real failures. If you adopt this skill elsewhere, set your own lock path in `commands.test`.
- **The impact ranking is judgement, not a stored field.** Two cycles over the same backlog can choose differently. The reason announced in chat is the only audit trail.
