# Spawn Proof — a real herdr 0.8.0 round trip (start, prompt, read)

This is the authoritative worked example for §8's spawn sequence, run once
for real against the installed `herdr 0.8.0`, with a throwaway feature slug
(`ho2-spawn-rt`), torn down completely afterward. All values below are
observed, not descriptions.

Run in workspace `w4` (label `beehive`), a live workspace with other real bee
workers. The proof session owns pane `w4:p1` (tab `w4:t1`, label `dispatch`),
resolved via `herdr pane current --current` and never split, renamed, closed, or
otherwise touched.

## Step 0 — create the worktree (MAIN checkout only)

`bee worktree new` refuses when the caller's cwd is inside a linked
worktree, so this step runs with cwd set to the MAIN checkout; the rest of this
proof runs from a feature worktree:

```
.bee/bin/bee worktree new --feature ho2-spawn-rt --json
```

Result:
- `id`: `beehive--wt--ho2-spawn-rt`
- `worktreeRoot`: `/home/thanhsmind/projects/goglbe/beehive--wt--ho2-spawn-rt`
- `branch`: `wt/ho2-spawn-rt`

## Step 1 — open a dedicated experiment tab

This workspace has no runtime tab, so a fresh tab is opened, and nothing
created by this proof can be mistaken for a live working agent:

```
herdr tab create --workspace w4 --cwd /home/thanhsmind/projects/goglbe/beehive \
  --label ho2-spawn-rt-experiment --no-focus
```

Result: new tab `w4:tA`, root pane `w4:pA`. This root pane stands in for
"the runtime pane" that §8 splits.

## Step 2 — split a pane into the worktree

Geometry check first, per §8's tie-break rule:

```
herdr pane layout --pane w4:pA
```

`rect`: `width 173, height 50` — wider than tall → `--direction right`.

> Recorded as run. The `--ratio 0.5` and the choice of direction by the rect
> are retired: `role-dispatch-spawn.md` §8 now fixes both.

```
herdr pane split w4:pA --direction right --ratio 0.5 \
  --cwd /home/thanhsmind/projects/goglbe/beehive--wt--ho2-spawn-rt --no-focus
```

Result: new pane `w4:pB`, `tab_id w4:tA`, `cwd` and `foreground_cwd` both
the new worktree path, `agent_status: "unknown"`, no `label`, 86 columns on
each side.

**Settle check.** `pane split` returns as soon as the pane exists, before
its shell is necessarily at an interactive prompt. Reading the pane
immediately after (`herdr pane read w4:pB --source detection --lines 20`)
already showed a plain `$` prompt with no retry needed in this run — on a
slower shell start (the documented Windows/ConPTY risk) this read should be
polled until the prompt appears before issuing `agent start`.

## Step 3 — start the working agent (the previously unproven wiring)

```
herdr agent start ho2-spawn-rt --kind claude --pane w4:pB --timeout 60000 \
  -- --model sonnet --permission-mode bypassPermissions \
  "Print exactly one short sentence and nothing else: the word DONE followed by a period. Do not read any files, do not run any commands, do not do anything else."
```

This is the split-then-start form D12 fixes: the pane is created by
`pane split` first, and `agent start` is handed that pane's id via
`--pane`. This binary refuses `--cwd` on `agent start` (`unknown option: --cwd`).

**Observed exact argv, echoed back verbatim by `agent start`'s own JSON
result (`result.argv`):**

```json
["claude","--model","sonnet","--permission-mode","bypassPermissions",
 "Print exactly one short sentence and nothing else: the word DONE followed by a period. Do not read any files, do not run any commands, do not do anything else."]
```

`result.agent`: `pane_id: "w4:pB"` (the exact pane passed via `--pane`; no
second pane was opened), `tab_id: "w4:tA"`,
`workspace_id: "w4"`, `name: "ho2-spawn-rt"`, `agent_status: "idle"`,
`interactive_ready: true`.

**Observed side effect — `agent start` moved global tab focus, unlike
`pane split`/`tab create`.** `agent start` carries no `--no-focus` flag.
Before this call the workspace's `active_tab_id` was `w4:t1` (this
session's own tab); immediately after, `herdr workspace list` showed
`active_tab_id: "w4:tA"` — the experiment tab.

## Step 4 — prompt the agent and wait

```
herdr agent prompt ho2-spawn-rt "Reply with exactly one word: PONG" --wait --timeout 60000
```

Result: `agent_status: "done"`, `focused: false` on the target pane. This
was observed **without issuing any focus command** in between: the tab
(`w4:tA`, holding root pane `w4:pA` and agent pane `w4:pB`) had stayed active
since step 3, but the agent pane's own `focused` field read `false`. `done` is
documented as "the same underlying idle state after unseen background work
finishes"; this confirms the D7 hazard (takeaway 3).

## Step 5 — read the reply back

```
herdr agent read ho2-spawn-rt --source recent-unwrapped --lines 60
```

Observed transcript (trimmed to the relevant lines):

```
❯ Print exactly one short sentence and nothing else: the word DONE followed by a
  period. Do not read any files, do not run any commands, do not do anything else.

● DONE.

✻ Sautéed for 3s

❯ Reply with exactly one word: PONG

● PONG

✻ Crunched for 2s

  /home/thanhsmind/projects/goglbe/beehive--wt--ho2-spawn-rt | wt/ho2-spawn-rt | …
  sonnet-5 103k new/26k cached
  sonnet-5 $0.42 billed
  ⏵⏵ bypass permissions on (shift+tab to cycle) · ← 1 agent
```

Both replies (`DONE.` and `PONG`) are present, in order, matching the two
prompts. The status bar **`⏵⏵ bypass permissions on (shift+tab to cycle)`**
confirms that `--permission-mode bypassPermissions` took effect, and the cwd
row shows branch `wt/ho2-spawn-rt`, the throwaway worktree.

## Teardown (back to starting state)

> Recorded as run with `--force`. That flag is retired: the plain command
> refuses a tree with unsaved work, and that refusal is the reason to look.

```
herdr pane close w4:pB
herdr tab close w4:tA
herdr tab focus w4:t1
git worktree remove /home/thanhsmind/projects/goglbe/beehive--wt--ho2-spawn-rt
git branch -d wt/ho2-spawn-rt
.bee/bin/bee worktree unregister --id beehive--wt--ho2-spawn-rt
```

Observed results:
- `herdr pane close w4:pB` → `{"type":"ok"}`.
- `herdr tab close w4:tA` → `{"type":"ok"}` — removes the root pane
  (`w4:pA`) along with the tab.
- `herdr tab focus w4:t1` → restores the workspace's active tab to this
  session's own tab (a courtesy, not a requirement).
- `herdr pane list --workspace w4` afterward: exactly the same five panes
  present before this proof started (`w4:p1`, `w4:p4`, `w4:p5`, `w4:p6`,
  `w4:p7`) — no `w4:pA`/`w4:pB` remnant, no `w4:tA` remnant.
- `git worktree remove --force …` → exit 0, run from the feature worktree:
  unlike `bee worktree new`, this git subcommand needs no `cd` to MAIN.
- `git branch -d wt/ho2-spawn-rt` → deleted cleanly (plain `-d`, not `-D` —
  the branch had zero commits beyond the base it forked from).
- `.bee/bin/bee worktree unregister --id beehive--wt--ho2-spawn-rt` →
  `Removed worktree grant for id beehive--wt--ho2-spawn-rt.`
- `git worktree list` afterward: no `ho2-spawn-rt` row.
- `git branch --list 'wt/ho2-spawn-rt'`: empty.
- `.bee/bin/bee worktree list --json` afterward: no key containing
  `ho2-spawn-rt` (other concurrent worktrees' grants in this live repo are
  unrelated and untouched).

## Takeaways for §8

1. **`agent start` occupies the pane it is handed.** Under `--kind`/`--pane`
   the step-2 split pane IS the agent's pane, and nothing stray is left to close
   on success. A start *failure* leaves that pane behind, unlabelled, at the
   worktree cwd; §8's cleanup rule covers it.
2. **`agent start` has no `--no-focus`.** Unlike `pane split` and
   `tab create`, starting an agent moves the workspace's active tab to the
   agent's own tab. A caller that wants to preserve its own tab's focus
   (as this proof did, via `herdr tab focus <own-tab>` in teardown) must
   restore it explicitly afterward; nothing in `agent start` offers to skip
   the focus move.
3. **`idle` vs `done` is a per-pane UI-attention signal, not a per-tab
   one.** The first turn read `idle` because starting the agent itself
   focused its tab; the second turn — sent and completed with no further
   focus command — read `done`, because the individual pane's own
   `focused` field had gone false even though its tab remained the
   workspace's active tab. A caller must not treat "the tab is active" as
   "every pane in it has been seen."
4. **Never pass `-p`/`--print`.** A headless one-shot argv closes its own pane
   when the process exits (not re-tested in this proof), so the working agent
   must stay a plain interactive `claude`.
5. **Self-naming still needs an explicit instruction.** This proof's opening
   prompt had no self-naming step, so the pane got no `label` (only
   `name: "ho2-spawn-rt"` at the agent level). §8's production argv needs its
   own self-naming instruction.

## Incident measurements (moved from `role-dispatch.md` §8)

- **Aspect-ratio `right` splits collapsed width:** a 120-column tab went `60 / 30 / 15`, and both the 30- and 15-column children died mid-submission with `agent_prompt_stalled`. With `down` for every later spawn, width narrows at most once and no worker pane drops below the width that accepts a submitted prompt.
- **Unexcluded caller pane lost rows:** choosing the roomiest pane overall chewed the human's own pane — five spawns on a `173x50` tab cut it from 50 rows to 13, which is why the caller's own pane is excluded.
- **`--ratio` is the parent's share:** measured live against `herdr 0.8.0`, `--ratio 0.25` on a 173-column pane left the parent 43 columns and gave the child 130.
