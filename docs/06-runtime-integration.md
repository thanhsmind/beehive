# 06 — Runtime Integration: The Automation Skeleton

bee supports **four runtimes** — Claude Code, Codex, Pi, and agy — and none is a port of another. Claude and Codex share one rendered hook belt; Pi and agy each carry a hand-written belt, because neither can consume a rendered manifest that shares the Claude/Codex catalog. All of them sit on the same helper floor underneath:

- **Hooks on Claude and Codex** (learned from claudekit). The 9 scripts in `hooks/` are rendered from one shared catalog and wired per runtime: `.codex/hooks.json` carries 8 lifecycle events for Codex, `hooks/claude-hooks.json` carries 7 for Claude Code. The workflow chain, gates, reservations, and state are refreshed *mechanically*, not by hoping the model remembers.
- **The Pi and agy belts.** `.pi/extensions/bee-guard/` maps Pi's events, and `.agents/hooks.json` with `bee hook agy-belt` maps agy's payloads, onto the same checks the other two runtimes run. `bee onboard --apply` installs both in a host project.
- **The helper floor underneath all of them** (learned from khuym). The same rules are enforced inside the vendored CLI (`bee`) — identically on every runtime — plus the AGENTS.md block and compact-prompt recovery instructions.
- **Live-verified Codex hook execution.** The installed Codex 0.154.0 CLI is verified through an isolated canary runner (`scripts/codex-parity-canary.sh` with a dedicated `CANARY_CODEX_HOME`). The runner proved live tool execution and denials: `PreToolUse` denied unauthorized `apply_patch` and `Bash` writes, preserved backlog bytes, and allowed approved writes; `bee-model-guard` denied opaque native spawn calls. This evidence separates live canary proof from static doctor attestation (`bee doctor attest`).

The principle that makes multi-runtime cheap: **enforcement lives in the shared helpers first; hooks are a second belt, not the only belt.** `bee cells cap` refusing to cap an unverified cell works identically on every runtime. A hook or belt block that stops an unreserved write is a bonus on top of the same check a worker runs through the helper.

## What claudekit teaches (and bee adopts)

Reading claudekit's installed skeleton (`.claude/settings.json` + 16 hooks + `lib/`), five patterns are load-bearing:

1. **Config-gated hooks.** Every hook begins with `isHookEnabled('<name>')` against one config file and exits 0 if disabled. The skeleton is one JSON edit away from silent, per-repo, per-hook.
2. **Fail-open crash wrappers.** Every hook wraps its whole body in try/catch, logs the crash to a file, and exits 0. A broken hook never breaks a session.
3. **Injection dedup.** Context-injecting hooks (claudekit's `dev-rules-reminder` on UserPromptSubmit) reserve an "injection scope" and skip when recently injected — the reminder costs tokens once, not on every prompt.
4. **Chain-nudging via SubagentStop matchers.** When a `Plan` agent finishes, `cook-after-plan-reminder` fires and tells the main agent the next stage. The workflow chain is advanced by the harness, not by memory. This is the heart of the "automation skeleton".
5. **State persistence via PostToolUse/Stop.** `session-state.cjs` fires after task-tool calls, on SubagentStop, and on Stop — state files stay fresh as a side effect of working, not as a discipline the model must maintain.

And one anti-lesson bee keeps from the earlier audit: claudekit injects context via env vars and ~16 scripts with overlapping concerns. bee caps the skeleton at **9 thin scripts**, puts shared logic in `lib/` modules (claudekit itself extracts `project-detector.cjs` etc. into `lib/` precisely so another runtime's plugin can reuse it — the exact pattern bee needs), and keeps subagent context inline in spawn prompts, not env magic.

## The bee hook skeleton (Claude + Codex, the shared catalog)

This section covers the ONE rendered catalog Claude Code and Codex share (`hook_manifests.rs`'s `Runtime { Claude, Codex }`). The Pi and agy belts are NAMED EXCLUSIONS from this catalog (no rendered manifest, no `Runtime` variant), never omissions; see [catalog projections and activation](knowledge/areas/hook-runtime/catalog-projections-and-activation.md) and [the agy belt](knowledge/areas/hook-runtime/the-agy-belt.md).

Nine scripts, wired from one shared catalog across 8 Codex lifecycle events (`.codex/hooks.json`) and 7 Claude Code ones (`hooks/claude-hooks.json`). All ship inside the plugin (`hooks/` + `hooks.json`), so no user `settings.json` surgery is required. The six **core** hooks are tabled below; `bee-model-guard`, `bee-tools-logger` and `bee-codex-subagent-audit` were added later and are documented with the features that introduced them. Every script:

- exits 0 silently if the repo has no `.bee/onboarding.json` (plugin enabled ≠ repo onboarded),
- checks `.bee/config.json → hooks.<name>` and exits 0 if disabled — that is the six-toggle set below; the three later scripts are not individually toggleable,
- is wrapped fail-open with crash logging to `.bee/logs/hooks.jsonl`,
- runs as `bee hook <name>`, a subcommand of the same `.bee/bin/bee` binary the CLI helpers run as, not a separate script — so hook behavior and helper behavior cannot diverge (they are literally the same code).

| # | Hook | Event (matcher) | What it does |
|---|---|---|---|
| 1 | `bee-session-init` | SessionStart (`startup\|resume\|clear\|compact`) | Runs the `bee status` logic inline and injects: onboarding health, current phase + gate states, `HANDOFF.json` surfacing ("do not auto-resume — present and wait"), `critical-patterns.md` digest, top-3 recent active decisions. This is superpowers' session-start injection + gstack's preamble, done once by the harness. |
| 2 | `bee-prompt-context` | UserPromptSubmit | Injects a one-to-three-line reminder: `phase / mode / next_action / open gate`. **Deduped**: only when state changed since the last injection or after a compaction (claudekit's injection-scope reservation). Costs ~0 on quiet turns. |
| 3 | `bee-write-guard` | PreToolUse (`Edit\|Write\|MultiEdit\|Bash`) | Three checks in one script, first hit wins: **(a) Gate guard** — if `state.json` shows execution not yet approved (Gate 2's execution component — the old standalone execution gate folded into it, validation-diet D2) and the target is source code (paths outside `.bee/`, `docs/history/`, `docs/`, `.spikes/`), block with the reason and the gate to ask for. Mechanically enforces "no execution before its approval". **(b) Reservation guard** — during `swarming`, a write to a path not reserved by this agent identity is blocked with a pointer to `bee reservations` (direct descendant of khuym's `khuym_pre_tool_use.mjs`, which already parses Bash commands for broad write patterns like `sed -i`, `tee`, `rm`). **(c) Privacy/scout guard** — reads of secret globs (`.env*`, `*.pem`, key files) emit a structured `@@BEE_PRIVACY@@` JSON marker that the skill contract turns into an AskUserQuestion approval; reads of `node_modules/`, `dist/`, `.git/` internals are blocked outright (claudekit privacy-block + scout-block, merged). |
| 4 | `bee-state-sync` | PostToolUse (`TaskCreate\|TaskUpdate\|TodoWrite`) + SubagentStop + Stop | Persists a state snapshot: worker registry, cell status counts, last activity. State files stay fresh as a side effect of tool use (claudekit `session-state` pattern). |
| 5 | `bee-chain-nudge` | SubagentStop | When a registered bee worker/reviewer subagent stops, inject the contract's next step: "Worker for cell auth-3 returned — collect its `[STATUS]`, update the cell, release/verify reservations" or, when the last review agent stops, "All reviewers done — synthesize findings, then Gate 3." The chain advances mechanically (claudekit `cook-after-plan-reminder` pattern generalized to the bee chain). |
| 6 | `bee-session-close` | Stop | Warns when the session ends mid-phase with no `HANDOFF.json`, with active reservations, or with claimed-but-uncapped cells — the "you are about to leave the hive door open" check. Also nudges (deduped, warn-only): source files changed with no bee flow and no recent decision logged; and the newest decision more recent than every `docs/specs/*.md` update — something settled was never captured (decision 0003). |

Not hooks (deliberately): subagent context injection (inline in spawn prompts — claudekit's own protocol says "craft prompts explicitly", the env-var channel is its bloat), naming enforcement, kanban rendering, usage-quota caching, statusline. Any future addition must name which of the nine it replaces.

### Hook Response Protocol (skill-side contract)

Hooks can only block or inject text; the *skills* define how the agent responds (claudekit documents this in CLAUDE.md — bee does the same in the hive skill and the AGENTS.md block):

- `@@BEE_PRIVACY@@ … @@END@@` marker → the agent MUST route through AskUserQuestion; on approval, retry with the documented approval prefix. Never work around the block.
- Gate-guard block → the agent MUST NOT retry the write; it surfaces the gate question to the user (Gate 2's execution wording from the workflow doc — the old standalone execution gate folded into it).
- Reservation block → the worker returns `[BLOCKED]` with the conflict; the orchestrator fixes reservations or cell scope.

## Runtime parity: the helper-enforced skeleton

Codex loads its own project hooks from `.codex/hooks.json` (SessionStart, UserPromptSubmit, PreToolUse, PostToolUse, SubagentStart, SubagentStop, PreCompact, Stop — 8 events, rendered from the same shared catalog as Claude Code), live-proven on Codex 0.154.0. Helper-level enforcement stays the floor on every runtime either way — hooks and belts are a second belt, never the only one. The table shows the two runtimes of the shared catalog; Pi and agy reach the same checks through their belts.

| Automation | Claude Code (hooks) | Codex (hooks + helpers) |
|---|---|---|
| Session bootstrap & routing | `bee-session-init` injects it | `bee-session-init` injects status digest on SessionStart; AGENTS.md BEE block bootstraps CLI access |
| HANDOFF surfacing, never auto-resume | Hook injects the handoff and the wait rule | `bee-session-init` injects HANDOFF on SessionStart; `bee status` prints handoff block; AGENTS.md rule |
| Phase/gate reminder per prompt | `bee-prompt-context` (deduped) | `bee-prompt-context` on UserPromptSubmit (deduped); skill preambles inspect expected gate state |
| Gate 2 "no execution before its approval" (folds in the old standalone execution gate) | `bee-write-guard` blocks source writes pre-approval | **`bee-write-guard` BLOCKS** native `apply_patch` and `Bash` writes before gate approval (live-proved in canary `ZPuEAI`); `bee cells claim` refuses while `approved_gates.execution: false` |
| Reservation enforcement | `bee-write-guard` blocks unreserved writes | **`bee-write-guard` BLOCKS** unreserved writes on native tools; skill contract mandates `[BLOCKED]`; `BEE_AGENT_NAME` env prefix |
| Cap requires verification | (same helper) | `bee cells cap` refuses without a recorded verify pass — **helper-level, identical on every runtime** |
| Privacy / scout blocking | `bee-write-guard` check (c) | **`bee-write-guard` BLOCKS** secret globs and returns `@@BEE_PRIVACY@@` on `read`/`Bash`; AGENTS.md guardrail |
| State freshness | `bee-state-sync` | `bee-state-sync` on PostToolUse/Stop; `bee-activity` updates activity record on shipped lifecycle events (UserPromptSubmit, PreToolUse, PostToolUse, Stop); Stop with persisted transcript updates `state.json.waiting_on` to `turn-end` |
| Chain advancement after workers finish | `bee-chain-nudge` | `SubagentStart` runs audit only; `SubagentStop` runs audit, state sync, and chain-nudge; swarming skill's tend-loop is the nudge |
| End-of-session hygiene | `bee-session-close` | `bee-session-close` on Stop warns on claimed-uncapped cells, missing HANDOFF, or unlogged decisions |

Codex project hooks are live-verified on installed Codex 0.154.0: `apply_patch` and `Bash` are protected by `bee-write-guard`, and `collaborationspawn_agent` is intercepted by `bee-model-guard`. In the shipped production manifest (`.codex/hooks.json`), `hook activity` is wired ONLY on `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, and `Stop`; `SessionStart` runs `hook session-init`, while `SessionEnd` is not a shipped production activity hook (it is observer-only in canary test harnesses). `SubagentStart` runs audit only; `SubagentStop` runs audit, state sync, and chain nudge (neither updates `hook activity`). Because native `spawn_agent` in 0.154.0 delivers opaque host-wrapped messages to hooks, `evaluate_codex_spawn` in `model-guard` denies unmarked/opaque native spawns as transport `codex-spawn-unmarked` (exit 2), and `dispatch prepare` refuses unverifiable native cell dispatch (`native_hook_input_opaque`). For non-cell read-only jobs (gather, reviewer, advisor), explicit herding or CLI configurations stay explicit, while model-shaped or prompt-budget non-cell roles route to an explicit read-only CLI sandbox: `codex exec --sandbox read-only --ephemeral -`. Explicit unknown `--role` is refused, never granted fallback. Source wiring and actual observed events remain distinct: live canary runs observe `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, and `Stop`, while Windows execution, PreCompact compaction flushes, and native privacy/reservation blocks remain untested live in canary. Everything gate- and integrity-critical remains helper-enforced first regardless.

Codex's `approval_policy` (tool-call permission, `.codex/config.toml`) and bee's `gate_bypass` (workflow-gate auto-approval, `.bee/config.json`) are distinct layers, which is exactly why this table's helper-level enforcement column holds regardless of either setting: gate, reservation, and verification checks live in the shared helpers, not in Codex's permission mode. Codex hook trust is a third, independent layer underneath — a changed `.codex/hooks.json` may be skipped pending a `/hooks` review no matter how `approval_policy` or `gate_bypass` are configured. See [INSTALL.md](../INSTALL.md) §2 for the recommended `bee-safe`/`bee-autopilot` profiles.

## Render model: one source tree, runtime-conditional blocks (D9)

The runtime-sensitive skills (`bee-hive` and `bee-swarming` — whose "Execute" section carries the old standalone worker skill — with `bee-reviewing` historically in the set) are **one human-edited source tree**, not a fork per runtime. A skill file may fence a runtime-only passage with a strict, full-line HTML-comment marker pair:

```text
<!-- bee:only claude -->
...content that only makes sense on Claude Code (subagent_type, .claude/agents, bee-model-guard)...
<!-- bee:end -->
<!-- bee:only codex -->
...content that only makes sense on Codex (wait_agent/list_agents native tending, read-budget tier enforcement)...
<!-- bee:end -->
<!-- bee:only pi -->
...content that only makes sense on Pi (bee herding dispatch, the Pi guard belt)...
<!-- bee:end -->
```

`render(bytes, runtime)` drops the block not meant for the target runtime and strips every marker line; a file with no markers passes through byte-identical (BOM, CRLF, final-newline state, and arbitrary bytes all preserved — nothing is decoded-and-re-encoded unless a marker line is actually present). The attribution rule is **who must act, not who is mentioned**: a passage is tagged only when it names a mechanism the agent invokes differently per runtime (a spawn call, a tool name, a config path); a sentence that merely mentions "Claude", "Codex", or "Pi" as a config example or a data fact stays shared, untagged prose. A malformed marker anywhere (unclosed, nested, stray, inside frontmatter, inside a fenced code block) refuses the **entire** render with zero writes — never a partial or best-effort render.

The two render sites differ on the retired label. `onboard/render.rs` still accepts a `<!-- bee:only opencode -->` block in a project skill and drops it from every render; `devtools/skill_trees.rs` refuses the label in the skills that bee ships.

This produces **four rendered-tree roots**, all generated from canonical `skills/` and never hand-edited:

| Root | Runtime | Generated by |
|---|---|---|
| `.claude/skills/` | claude | the onboarding sync path (`bee onboard`'s `applySyncSkill`), run via `bee onboard --repo-root . --apply` |
| `.agents/skills/` | codex | the same onboarding sync path, codex target |
| `.claude-plugin/skills/` | claude | `bee dev render-skill-trees` |
| `.codex-plugin/skills/` | codex | `bee dev render-skill-trees` |

`bee dev render-skill-trees`'s `RENDER_RUNTIMES` is `["claude", "codex"]`. Its marker grammar's `MARKER_RUNTIMES` is a strict superset (`claude`, `codex`, `pi`, `agy`): a `pi` or `agy` block is valid syntax and is stripped from the plugin trees this pipeline writes.

Each rendered root is stamped with a `.bee-render.json` provenance sidecar (`{schema:"bee-render/2", target_runtime}`). `onboard/source.rs`'s `classify_source_kind` — the Rust port of the deleted `lib/source-identity.mjs` — classifies any skills root carrying that sidecar as a **rendered projection** and refuses it as an onboarding source for **any** target, own-runtime included — a projection can never become someone else's (or its own) source of truth, closing the loop that would otherwise let a stripped copy silently re-seed itself. Canonical `skills/` is the only valid onboarding source.

Today only the 5 adapter-split skills carry any marker at all; the other 10 workflow-semantic skills and the always-loaded doctrine layer (`AGENTS.md`, `AGENTS.block.md`) stay deliberately unsplit — identical prose on every runtime — because their content genuinely doesn't differ by runtime. When a cross-runtime contrast is useful for a human reading the docs but isn't itself part of any runtime's operating instructions, it belongs here, in this file, rather than duplicated (untagged) into every projection or shoehorned into a marker block that no runtime actually needs to act on.

## One binary, every belt

```
.bee/bin/
  bee            ← sole shipped CLI AND the whole hook implementation:
                    `bee hook <name>` (9 subcommands) and `bee <group> <verb>`
                    (all 9 command groups) live in the same native Rust
                    binary. There is no separate `lib/` of `.mjs` modules and
                    no per-hook wrapper script anymore — that layer was
                    deleted at the R6 cutover (release_manifest.rs's dropped
                    `runtime_lib` role, see that file's header).
packages/bee/hooks/    ← JSON manifests ONLY (claude-hooks.json, hooks.json):
                          each event's `command` execs
                          `.bee/bin/bee hook <name>` directly, nothing else.
.pi/extensions/bee-guard/ ← the Pi belt, an out-of-process wrapper: no rule
                            logic in TypeScript, every guard decision is a call
                            into `.bee/bin/bee hook <name>`
.agents/hooks.json        ← the agy belt: it runs `bee hook agy-belt`
```

Claude/Codex hooks and the CLI helpers are not wrappers around a shared `lib/` anymore — they ARE the same binary, invoked two different ways (`bee hook <name>` from a JSON manifest's `command` line, `bee <group> <verb>` from a shell or a skill). The Pi belt is the one genuine wrapper left: an out-of-process shell-out to `.bee/bin/bee hook <name>` rather than an in-process call, because TypeScript cannot link a Rust binary. When a rule changes (say, a new secret glob), every runtime picks it up from the same recompiled binary — the property claudekit's `lib/` extraction pattern was for, kept intact after the Node-era `lib/` it originally named was folded into the binary at the R6 cutover.

## Onboarding responsibilities (one script, every runtime)

`bee onboard` (with `--apply` after approval):

1. Installs/updates the `AGENTS.md` BEE block (BEE:START/END markers) — bootstraps Codex and any AGENTS.md-reading tool.
2. Vendors `.bee/bin/bee` (the single binary; no separate `lib/` to copy) into the repo, removes any retired `bee_*.mjs` shims found there (`RETIRED_HELPERS` pass, D2 — a pre-R6 upgrade path), writes `.bee/` runtime files and `config.json` (all six hooks default-on, each toggleable).
3. Claude Code hooks need **no repo install** — they ship with the plugin and self-arm when `.bee/onboarding.json` appears. `--repo-hooks` exists as a fallback that writes them into `.claude/settings.json` for environments that don't load plugin hooks.
4. Installs the Pi guard folder `.pi/extensions/bee-guard/` and merges the `bee` key of `.agents/hooks.json` for agy. An upgrade also removes the retired OpenCode files that it can prove unchanged; see [config-reference.md](config-reference.md#opencode-support-ended).
5. Verifies drift on later runs: managed block version, helper versions, config keys (khuym's `onboarding.json` managed-versions pattern).

The session-start preamble content is generated from one source (`hooks::session_preamble`, the Rust port of the deleted `lib/inject.mjs`) for all three consumers — the plugin hook, the AGENTS.md block text, and `bee status` output — so no runtime can drift apart in what it tells the agent. (gstack's docs-from-code rule, applied to bee's own bootstrap.)

## Tier 3: the repo-native playbook (any agent, no plugin)

repository-harness proves a distribution model skills cannot match: because its knowledge lives *in the repo* (AGENTS.md, intake docs, durable records), **every** agent that enters the repo is governed — regardless of runtime, plugin installation, or whether any skill triggers. Skill suites are activation-dependent: no plugin, or a missed description match, and the agent is blind.

bee is already half repo-native (helpers enforce mechanically for any agent; the AGENTS block bootstraps). The gap is workflow knowledge: how to actually run the stages lives only in SKILL.md files on the plugin side. Close it with a third degradation tier:

1. `bee onboard` additionally installs **`.bee/PLAYBOOK.md`** (~150 lines, hard cap): the compressed chain — per-stage minimum checklists, the three gates verbatim, the risk-flag mode gate, key report formats (reality gate, status tokens), and the helper command surface. Enough for a plugin-less agent (Cursor, Copilot, Gemini CLI…) to run the chain correctly at a basic level.
2. **Generated, not hand-written**: the playbook is produced from the SKILL.md sources at plugin build time (gstack's docs-from-code rule) — one source, two forms: full skills (lazy-loaded, persuasion-hardened) and compressed playbook (always-on, procedural only). Anti-rationalization content stays in skills; the playbook carries procedure, the helpers carry enforcement.
3. The AGENTS block gains one routing line: *"If bee skills are not available in this runtime, follow `.bee/PLAYBOOK.md`."*
4. `bee status`'s `recommended_next` points at the playbook section for the current phase — the repo navigates any agent, independent of skill triggering.

Degradation ladder, complete: **skills** (Claude Code/Codex with plugin, Pi and agy with their belts) → **playbook** (any AGENTS.md-reading agent without one of the three above) → **helpers** (mechanical enforcement for everyone, including agents that read nothing). Scheduled with the phase-4 docs-from-code work in [05-roadmap.md](05-roadmap.md).

## Testing the skeleton

- Each hook gets a fixture test: feed a recorded stdin payload, assert block/inject/silence (khuym's `test_onboard_khuym.mjs` style, no framework).
- The core cases check the refusals: `K1-write-guard` and `K1-role-guards` through the hooks that Claude Code and Codex call, and `K1-pi-and-agy` through the Pi extension and the agy adapter (`bash .bee/verify/core/run-core --build --out <dir>`). No automatic check proves that each blocking rule and verdict shape reaches each belt. Without `node`, `K1-pi-and-agy` does not run and the whole run fails.
- Pressure scenarios for the skill-side contracts (e.g., agent tries to work around a privacy block) live with the hive skill per the Iron Law.
