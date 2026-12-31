# Coverage: ps-2 (router, gate references, leader playbooks)

Base: `9f253eb96`. Each file was read one time, in full.

| Path | Changed or kept | Reason or what left |
|---|---|---|
| `AGENTS.md` | kept | A repository map, the cargo command and the bee block. The block must equal `AGENTS.block.md`. No line repeats a different line. |
| `CLAUDE.md` | kept | It asks for dispatch in the words that a host looks for. The line in `AGENTS.md` only says that dispatch is allowed. It also holds two limits: run what `prepare` returns, and dispatch only, never a gate. |
| `packages/bee/LEADER.md` | kept | It was cut a short time ago. The marked rules stay as they are. Each other line is a rule or a pointer, and no repeat has its full home beside it. The hat line stays under D7. |
| `packages/bee/AGENTS.block.md` | kept | Eight lines. Each is a right, a limit or a command. |
| `packages/bee/AGENTS.windows.md` | kept | Short. Each line is a Windows fact or a shell rule. The last paragraph says how to set the host shell. |
| `packages/bee/playbooks/bee-defects.md` | kept | One marked rule and its heading. |
| `packages/bee/playbooks/cli-before-mcp.md` | kept | One marked rule with its fallback limits. |
| `packages/bee/playbooks/cross-project.md` | kept | One marked rule, and two lines that say what the beehive leader does with owner feedback. |
| `packages/bee/playbooks/handoff.md` | kept | The two kinds of record are not said again in the marked rule. The rule is now the one home that `go-mode.md` and `routing-and-contracts.md` point to. |
| `packages/bee/playbooks/multi-session.md` | kept | Each paragraph is a different limit for parallel sessions, and one is a marked rule. |
| `packages/bee/playbooks/project-supervisor.md` | changed | Left: three intro sentences, Part 1 step 3, the second "never read that project's code" in step 10, and four lines of Part 5. The marked rule or Part 3 says each of them. The `[bee lead]` line keeps only "relay the asks and end the turn". |
| `packages/bee/playbooks/supervisor.md` | changed | Left: three intro sentences, Part 1 step 3, and three lines of Part 5 (claim, gate and merge; answer for the human; build). The marked rule or Part 3 says each of them. |
| `packages/bee/playbooks/verb-shapes.md` | kept | Each bullet is a different verb shape or refusal. No repeat inside the file. |
| `skills/bee-hive/SKILL.md` | changed | Left: the lifecycle line (the Start section and the Main flow row say it; `next.skill` moved to Start), the "three steps" line (the References row says when to load `onboarding.md`), and the line about headings that resolve (no rule). The section on skills that only the user starts is not changed: it is short, and the trial patch changed a right there. |
| `skills/bee-hive/agents/openai.yaml` | kept | The interface text of the skill. Its description is a trigger. |
| `skills/bee-hive/references/gates-and-delegation.md` | changed | Left: the old gate numbers (`provenance.md` holds them), history and metaphors, the five-line summary of blind lanes (Move 0 and the four moves say it), the long parallel rule (now a pointer, with the ack key and the serial rule), and repeats in the green base check and the judge tier. Fixed: the skill catalog is in `SKILL.md`. The Hat wave section is not changed. |
| `skills/bee-hive/references/go-mode.md` | changed | Left: repeats of the review rule, the lane fast paths (now a pointer to "Lane ceremony in full"), the judge detail, the gate presentation detail, and the handoff procedure (now a pointer to `handoff.md`). Fixed: the Gate Presentation Contract is in `gates-and-delegation.md`. |
| `skills/bee-hive/references/onboarding.md` | changed | Left: a repeat of the intro, one history sentence and the self-check list (steps 4, 5, 6 and 9 and "What good looks like" say it; "every key has a source" moved there). The list asked for the `onboard` result before the commit, but step 9 runs after it. |
| `skills/bee-hive/references/provenance.md` | kept | The store for history that live text drops. No route loads it as a rule. |
| `skills/bee-hive/references/routing-and-contracts.md` | changed | Left: repeats of the review, handoff, brief, worktree and fast-path rules, each now in one place, and the comment under the reply example. Fixed: Topology said that staging is on and that main gets a feature only after `uat`. Staging is opt-in (`verbs/staging/mod.rs`), and the default `uat_stop` is `"close"` (`uat.rs`). |
| `skills/bee-hive/references/scout-and-ticks.md` | changed | Left: the second copy of the area reading order (its decision-index detail moved to "State layer reading order"), status sentences, one metaphor, and repeats in the re-lane and tick rules. Fixed: the gates are in `gates-and-delegation.md`. |
