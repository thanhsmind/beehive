---
type: bee.area
title: "Hook Runtime — the catalog of record, its rendered projections, the hand-authored belts, and checkpoint activation"
description: "One logical definition of every checkpoint, rendered deterministically into one projection per runtime that can consume a rendered file; a runtime whose own before-tool surface cannot consume one carries its own hand-authored belt instead, held to the identical parity guarantee by a coverage gate — every difference named rather than drift — and the separate question of whether a project's checkpoints are enabled, rooted, and trusted enough to run at all."
timestamp: 2026-08-12
bee:
  id: hook-runtime-catalog-projections-and-activation
  lifecycle: active
  areas: [hook-runtime]
  required_context: [areas/hook-runtime/overview.md]
  decisions: ["codex-hook-state-parity D1-D3, D8-D13", "codex-runtime-parity D1, D2", d91a8398-2d63-426b-a133-341568453200, "opencode-support D1, D2, D5, D6", opencode-250-registry D1-D4, "pi-support D1, D2, D3, D4 (named deviation), D5", "pi-beehive D1, D2, D6, D7", remove-opencode D2, 1edd8a90, b1a26071, 663c642e, 8d8ac85f, "c47fa930 (pi-worktree-session-relocation D1 — active-session replacement, no cwd mutation)", 1f947417 (pi-worktree-session-relocation D2 — forkFrom and switchSession), 85d85ede (pi-worktree-session-relocation D3 — CLI transition intent and Pi harness action), "0b4ff55b (pi-worktree-session-relocation D4 — enter after creation, exit before merge, no exit deletion)", 538c723d (pi-worktree-session-relocation D5 — zero-mutation worktree enter command for existing grant), 113e9f2c (pi-worktree-session-relocation D6 — Pi queues relocation until agent_settled)]
  sources: ["codex-hook-state-parity cells 2, 3, 5 (paired Codex subagent audit, package authority, exclusive hook-source arbitration, and fresh-host handler delivery; capped traces and reports, 2026-07-16)", "codex-runtime-parity Safety foundation — cells codex-parity-2, 2b, 3, 4 (traces in .bee/cells/), reports in docs/history/codex-runtime-parity/reports/", "codex-native-runtime-v2 cnr2-2 (state-sync trigger extended at the generator sources to both runtimes' plan tools)", "opencode-support cells oc-2, oc-3, oc-6, oc-8, oc-9, oc-10 (OpenCode's own guard belt: live-proved throw-blocking, the apply_patch/lsp/list coverage-gate closures, and exit-0 repair/ask verdict honoring; capped traces in .bee/cells/, evidence in docs/history/opencode-support/discovery.md, 2026-08-11)", "opencode-support cell oc-12 (live nested-dispatch proof: the belt engaged correctly on a real cross-session hold and a real concurrent-worker git guard, and surfaced the session-identity gap named below; trace .bee/cells/archive/opencode-support/oc-12.json)", "opencode-support cell oc-13 (bee onboard --apply installs the belt; this concept's own Pointers correction landed in passing; trace .bee/cells/archive/opencode-support/oc-13.json)", "docs/specs/hook-runtime.md#B5", "docs/specs/hook-runtime.md#B6", "docs/specs/hook-runtime.md#R1", "docs/specs/hook-runtime.md#R6", "docs/specs/hook-runtime.md#E4", "docs/specs/hook-runtime.md#E5", "docs/specs/hook-runtime.md#E7", "docs/specs/hook-runtime.md#P3", "pi-support cell pis-1 (the Pi belt itself: .pi/extensions/bee-guard/, entry index.ts, enumerated tool map with fail-safe unknown-tool routing, per-call passivity, model-guard named exclusion; commit 9a36fe28, 2026-08-29)", "pi-support cell pis-2 (the pi dispatch door: DISPATCH_RUNTIMES/RUNTIMES widened, the pi_requires_herding refusal helper, the \"pi\" => None label arm, the hook_manifests.rs named exclusion extended to Pi, onboard copy_pi_extension; commit 954e6d3c, 2026-08-29)", "pi-beehive cells pib-1..pib-4, pib-6 (the Pi belt reaches per-event parity: the two passive measurement checkpoints wired, session-close fired at turn end, compaction boundary and shutdown with a reason filter, the continuation verdict enforced behind a shape gate, and the advisory-gap coverage gate generalised over both hand-authored belts with comment-stripped derivations; commits 5bb29c38, fe1b670d, 860f07a5, 7e831404, 8276f6cb, cd940171, 2026-09-02)", docs/history/pi-worktree-session-relocation/CONTEXT.md and plan.md]
  authoritative_for: "hook-runtime: the catalog of record, projection parity, and checkpoint activation"
  anchors: [packages/bee-rs/crates/bee/src/devtools/hook_manifests.rs, packages/bee-rs/crates/bee/src/hooks/combined.rs, packages/bee-rs/crates/bee/src/lock.rs, packages/bee-rs/crates/bee/src/onboard/hooks_wiring.rs, packages/bee-rs/crates/bee/src/catalog.rs, packages/bee/hooks/hooks.json, packages/bee/hooks/claude-hooks.json, .claude-plugin/plugin.json, .pi/extensions/bee-guard/, .agents/skills, packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs, packages/bee-rs/crates/bee/src/herding/mailbox.rs, packages/bee-rs/crates/bee/src/hooks/model_guard.rs, packages/bee-rs/crates/bee/src/hooks/write_guard/checks.rs]
  verified_at: 2026-11-10
  verified_commit: 471430df16c5b9bc6af2a3f891ee1180729d1916
---

# Hook Runtime — the catalog of record, its rendered projections, the hand-authored belts, and checkpoint activation

Read when: you change the hook catalog or a belt, the hook manifest check in `repository_text_rules.rs` fails, or a project's checkpoints do not fire.

Which checkpoints exist is one question; whether they fire in a given project is
another. The first is answered by a single catalog of record. Two of bee's four
runtimes each consume a projection rendered from that catalog, where every
difference between the two rendered projections is a named export rather than
drift. The other two runtimes cannot consume a rendered projection at all — one
because it ships no checkpoint-configuration surface whatsoever, and one because
its camelCase hook payload and `PreToolUse` verdict contract require a
translator — so each carries its own hand-authored belt instead, itself one more
named difference under the same rule, held to the identical parity guarantee by
proof rather than by shared generation. The second question
— whether a project's checkpoints are enabled at all — is answered by the
project's own configuration and by the human owner's trust in each command
definition.

## Entry Points & Triggers

- Which checkpoints are active comes from one **catalog of record** rendered
  into projections. Claude Code and Codex each consume only their own
  rendered projection; the projections differ only by an explicitly named
  allowed list. The directional differences: both carry a pre-spawn dispatch
  guard — Claude on its dispatch tools, Codex on its native spawn call
  (`spawn_agent` and observed `collaborationspawn_agent`), enforcing configured
  model and reasoning effort while refusing unverifiable or opaque native
  dispatch — while Codex alone has child-start and child-stop lifecycle audits
  (codex-native-runtime-v2, cnr2-8).
- Pi has no checkpoint-configuration surface of any kind, so it cannot be
  given a rendered file to load. It carries its own belt: a repository-local
  extension the runtime auto-discovers from the workspace working directory,
  shipped out of bee's own checkout by the onboarding copy step, translating
  that runtime's events onto the identical helper commands (pi-support D1/D2).
  Its blocking checkpoints fail closed and its advisory ones fail open
  (pi-support D3). Context rides the belt on Pi's own cadence: the full
  session preamble injects once per `session_start` (cached,
  reload-idempotent) and each turn appends only the existing `prompt-context`
  output as the slim delta (pi-support D8). This belt carries one exclusion of
  its own, described in B9.
- `agy` (Antigravity CLI 1.5.17+) takes the same named
  exclusion from the hook catalog: no `Runtime::Agy` enum variant and no
  generated projection file. Its belt is `.agents/hooks.json` plus
  `bee hook agy-belt`, which translates `agy`'s camelCase payloads onto the
  same checks Claude Code runs (agy-runtime D2, D3; details in
  [the agy belt](the-agy-belt.md)).

## Data Dictionary

| Element | Meaning |
|---|---|
| catalog of record | The single logical definition of every checkpoint: event, matcher, handler. Claude Code's and Codex's rendered projections are both derived from it deterministically — rendering again must reproduce both byte-for-byte. |
| projection | The runtime-specific checkpoint list Claude Code or Codex actually loads. One per runtime, checked in, never hand-divergent. |
| runtime's own belt | A runtime's hand-authored equivalent of a projection: one project file translating that runtime's own events into the same helper calls every projection makes, held to the catalog's coverage guarantee by a derived registry check rather than by shared generation. Two runtimes carry one — Pi and agy. |
| allowed difference | A named, exported exception explaining why one projection — or one runtime's own belt — carries or omits a checkpoint the others do not. Any un-named difference is a defect. |
| activity checkpoint set | The lifecycle checkpoints that record what a session is doing rather than judging it. Claude carries prompt, before-tool, after-tool, after-tool-failure, permission request, stop, notification, and session end. Codex carries activity on its supported shipped events: prompt, before-tool, after-tool, and stop (`SessionStart` runs `session-init`, and `SessionEnd` is observer-only in canary test harnesses, not in the shipped manifest). One handler serves all activity events. No runtime records activity on `SubagentStart` or `SubagentStop` (`SubagentStart` runs audit only; `SubagentStop` runs audit, state sync, and chain nudge). What the handler writes is in `agent-activity-record.md` (decision b17bfa89). |

## Behaviors & Operations

**B5 — Two projections, one truth.** Changing the catalog of record and
re-rendering updates both projections in the same change;
`repository_text_rules.rs` runs `bee dev render-hook-manifests --check`, which
fails when a committed manifest differs from the catalog. No automatic check
compares `.claude/settings.json` with its projection now. Each
difference is declared by runtime, event, and handler, and each projection is
proved independently.

**B6 — Project checkpoints are active, rooted, and reviewed.** Project
checkpoints are enabled unless an active configuration explicitly disables
them. A checkpoint command starts with the session's working directory, which
may be below the project root, so a project-local command first resolves the
project root and then launches its handler. A new or changed non-managed
definition is listed for review and skipped until the human owner trusts that
exact definition. Afterwards, a fresh lifecycle event uses the reviewed
definition; until then the assistant continues without that checkpoint and the
owner sees the pending-review warning.

**B9 — Pi's belt is a named exclusion, and carries one exclusion of its
own.** Pi has no checkpoint-configuration surface at all, so no rendered
projection could be pointed at anything. The belt file itself is the
projection; adding Pi to the catalog's runtime enum would make the
projections-match-disk proof demand a generated file that cannot exist. The
belt's own exclusion is the **dispatch guard**: Pi ships no subagent or
agent-spawn tool for a worker dispatch to travel through, so a dispatch-guard
checkpoint wired into this belt could never fire on anything — a vacuous
name-match reading green forever. It is therefore excluded BY NAME, and the
belt's coverage proof asserts that exclusion by name rather than letting the
absence pass unread. Two consequences follow for how work reaches a Pi
session: every worker dispatch leaves it as an ordinary shell command, which
the write-capable routing already covers, and the dispatch door itself opens
for that one transport only (pi-support D5 — every model slot for this
runtime must resolve to the pane-based worker transport, and every other
resolution is refused by name with its own fix, an escalated unit of work
being told to run inline in the session instead). The worker-result transport
that door was waiting on has since shipped as its own feature (pi-support D7 →
pi-result-mailbox): a Pi worker's result comes back through `bee herding run`'s
own output — the synchronous path every runtime shares, and the one to plan on
— and the belt additionally drains an OPT-IN async inbox for jobs nothing is
waiting on. That async half carries named limits rather than a caveat:
at-least-once delivery with `job_id` as the dedupe key, a drain that runs only
inside a live Pi session (pi-result-mailbox D4 — pi-peer's claim discipline:
`.processing` rename held through the turn, requeue on failed injection,
orphan reclaim at session start), and header-only injection whose fenced
envelope is DATA, never instructions — job id, cell id, status, summary,
proof and the report PATH, with the report body itself never riding the
injection (pi-result-mailbox D5). The lift of the old not-production caveat
and this replacement text are themselves the recorded act
(pi-result-mailbox D7). The inbox token is `$PI_SESSION_ID`, the variable
Pi's bash tool exports; the payload note names it, and an empty value means
run in the foreground with no flag (pi-stage-dispatch D2). A job run with
`--seat <name>` carries `seat` in its marker, and the drain adds a `seat:`
row right after `job_id`, for done and non-done results alike, so a hat
wave matches each result to its seat (pi-stage-dispatch D3). The injected
summary is one line; on every Pi dispatch kind the leader reads the worker's
full answer from the file at `report_path`, and the stage skills tell it to
(pi-stage-dispatch D4). A session that MOVES — into a feature worktree, or back
to the main checkout before a merge — is replaced by a new session with a new
token, so the drain now carries the old token instead of losing what was
addressed to it: the moving session records the pair, and the arriving session
drains its own inbox folder plus every carried one (pi-relocation-delivery D1).
Three limits keep that carry honest. Every folder resolves under the MAIN
checkout's `.bee`, the one root the dispatch side always writes to, so a job
dispatched after the move is still found and worktree cleanup cannot delete a
pending marker. A carried folder is read for unclaimed markers only — orphan
reclaim runs on the arriving session's own folder alone, so a result already
injected before the move is not injected a second time into the transcript that
already carries it. And the carry outlives the session-shutdown that fires
mid-move, because it is exempt from the clears that retire the other relocation
state and is mirrored in one small pointer file for a host restart.

**B10 — A belt reaches parity per checkpoint AND per lifecycle moment, not per
checkpoint alone.** Pi's belt shipped firing four checkpoints while the catalog
fires seven, and the gap stayed invisible because the coverage proof asked only
whether each checkpoint was wired somewhere. It now fires the two passive
measurement checkpoints — the one that records what a session is doing, and the
one that appends a line per tool call — and the session-close checkpoint at
three moments rather than one: turn end, the compaction boundary, and session
shutdown. The compaction row does nothing observable today, because the
checkpoint's own compaction arm reports itself undecidable; the row exists so
the belt is already in step when that arm becomes real, and its handler returns
nothing, since this runtime reads any returned value there as a request to
cancel or replace the user's compaction.

Shutdown is filtered by reason: every reason closes the session record except a
reload, which keeps the same session running. That filter matters beyond
tidiness — an unclosed record keeps holding its worktree against the reclaim
sweep for the whole liveness window, so a session that quits and is never
marked closed blocks reuse of the tree it left behind.

**B11 — One word, two runtimes, opposite meanings.** The passive
session-state checkpoint decides what a shutdown means by reading its reason,
and deliberately ignores the reasons that end a transcript rather than a
session. One reason word — a resume — appears in both vocabularies with
opposite meanings: for the rendered runtimes it means the same session
continuing, and for this runtime it means leaving this session for another one,
which genuinely ends it. A belt that forwards its runtime's own reason word
unchanged therefore skips the very transition it was wired to record, silently
and while looking correct. The belt normalises instead: every reason it treats
as terminating is reported in the catalog's own vocabulary, and the two
checkpoints firing at that moment partition the reason space identically, so one
of them can never close a record the other leaves alive.

**B12 — An unwired checkpoint is named on its own line, and a gate enforces
it.** Pi's belt is held to a coverage gate: it derives the catalog from the
checked-in projections, derives what the belt actually calls from the belt
itself, and fails when a checkpoint is neither called nor named as an
exclusion on a single line of that belt. The gate reads
one line at a time on purpose — a name and the exclusion marker on neighbouring
lines do not count — so an exclusion is granted deliberately or not at all.
Because the derivations read the belt as text, they first strip its comments:
without that, commenting a call out would leave the gate green while the
behavior disappeared.

**B13 — Pi session relocation bridges CLI transition intent to active session
replacement (c47fa930, 1f947417, 85d85ede, 113e9f2c).** Pi binds tools,
resources, trust, and persistence to session cwd. Mutating process cwd would
corrupt these bindings. Pi instead replaces the active session using
`SessionManager.forkFrom(sourceSessionFile, targetCwd)` and
`ctx.switchSession(forkFile, { withSession })`.

Because Pi event handlers receive `ExtensionContext` (which cannot switch
sessions), the belt cannot relocate during tool execution. When a bee CLI
process (`worktree new`, `worktree enter`, or linked `worktree merge`) exits 0
under `PI_SESSION_ID`, it emits `@@BEE_SESSION_TRANSITION@@ <json>` on stderr.
The belt captures this marker in `tool_result` for shell tools (`bash`,
`powershell`), strips the marker from visible tool results, and holds the intent.
After `agent_settled`, the belt dispatches private command
`/bee-worktree-relocate <token>` via `pi.sendUserMessage(..., { expandPromptTemplates: true })`.
That command handler receives `ExtensionCommandContext` when idle, validates the
intent against current cwd, forks the session, and switches. For exit
transitions, the reconstructed merge runs within the post-switch `withSession`
callback on main. Failure handling operates across three phases: (1) before
fork, pre-switch validation failures fail closed with no fork created or
deleted; (2) fork exists plus cancellation or pre-teardown switch failure, where
a created fork file is deleted via rmSync to preserve the source session cleanly;
and (3) post-teardown failure, where once ctx.switchSession begins teardown of
the old context, failures during target service reconstruction cannot promise
rollback and are logged honestly without deleting the fork or claiming false
recovery.

**B14 — Onboarding joins the tool hooks of Claude into one process each
side.** The project settings that onboarding writes for Claude
(`.claude/settings.json`) start `bee hook pre-tool` before a tool and
`bee hook post-tool` after it. Each reads the payload once and runs the parts
whose matcher hits the tool; the matchers live in one table in
`packages/bee-rs/crates/bee/src/hooks/combined.rs`. Every part runs and decides, so one refusal never hides
another, and the old hook names keep working (lean-prompt D6).

- The wiring is joined only when the program installed in the project lists
  both names in `bee hook --help`, or when the same apply installs this
  program.
- A checkout can hold a program older than the tracked settings it pulls, and
  onboarding cannot see that case. The wired command covers it: an old program
  refuses an unknown hook name with exit 1 before it reads stdin, so on exit 1
  the command runs the old names with the same stdin and exits 2 when one of
  them does. For this reason `pre-tool` and `post-tool` must never exit 1. The
  old program's `unknown hook` line stays at the head of the output.
- In a herded pane an old program answers every unknown name with exit 0, which
  would drop the guards without a sign. It tests the marker
  `BEE_HERDING_WORKER` for a value that is not empty before it reads the name,
  so the command starts the joined name with the marker empty and its value in
  `BEE_HERDING_WORKER_HELD`, for that one process. The old program then exits 1
  and the old names run with the real marker. `pre-tool` and `post-tool` put
  the value back before a part reads it.
- The held value counts only beside a marker that is set and empty. A held
  value alone would otherwise turn a session into a herded one, which skips the
  model guard.
- Rejected: probing the program in the command, because it adds a process to
  each call.
- The command does not `exec` the joined name, because it must read the exit
  code. The shell that waits costs about a millisecond on each side.
- On the clock the gain over the release before is small, and it does not come
  from joining. For one Bash call, both sides, on one 16-thread Linux machine
  (three rounds of 100 alternating calls each): the program before this feature
  with the old wiring took 19.7 to 19.9 ms, the new program with the old wiring
  17.7 to 17.9 ms, the new program with the joined wiring 19.1 ms. What made it
  faster is the single `git worktree list` run of the note scan
  (`memory_scope`). Joining gives fewer processes, and costs about 1.3 ms
  against the old wiring of the same program.
- The Codex projection stays unjoined, because Codex skips a changed command
  until the owner trusts it (B6).
- The plugin manifest stays unjoined, because the marketplace updates it
  without the program, and its guards differ (`supply-chain`).
- The parts run at the same time, one thread for each, because run one after
  the other they were slower on the clock than the separate processes. The
  replies join in the order of the table. `state-sync` and `activity` share a
  thread, because both take store locks.
- The threads of one process take the `sessions` store lock in turns
  (`sibling_turn` in `packages/bee-rs/crates/bee/src/lock.rs`). The lock is
  tried once, so without the turn a `bee` verb call would lose either the
  context record of `write-guard` or the activity record. A new part that takes
  a store lock needs the turn or the thread of the other holder.

## Business Rules

- R1 — One catalog of record; Claude Code's and Codex's projections are
  rendered, never hand-edited; all directional differences between them
  must be exported by name (codex-runtime-parity D1; codex-hook-state-parity
  D1-D3). Pi has no checkpoint-configuration surface and carries its own
  hand-authored belt instead — one more named difference under this same
  rule, never drift — with no enum variant and no third generated projection,
  the belt file being the projection, plus the named dispatch-guard exclusion
  of its own (B9, pi-support D4's recorded deviation and D5).

- R6 — Project checkpoints are enabled by default, resolve project-local
  handlers from the project root even when a session starts below it, and any
  changed non-managed definition requires fresh human review before execution
  (decision d91a8398-2d63-426b-a133-341568453200).

- R28 — A proof whose only job is to show a runtime's own belt still has
  full checkpoint coverage must fail when the environment it needs (the
  runtime program itself, or the capability that lets its fixtures run) is
  unavailable, never quietly report success by skipping — a coverage proof
  that goes green having proved nothing is worse than no proof at all. A
  named, explicit opt-out may still choose to degrade to a visible skip
  that states its own reason; the default is fail (opencode-support oc-9).
  No automatic check covers this rule now.

- R46 — When a runtime leaves bee, a test that also proves a rule for another
  runtime stays and runs (remove-opencode D2). The parity test lives in
  `belt_parity_contracts.rs`, carries no ignore mark, and covers Claude, Codex
  and Pi. The reason: while the OpenCode suite was parked, the parity test
  inside it was parked too, so it hid the other three runtimes. The owner removed
  that test on 2026-12-25 (remove-old-tests D2). No automatic check compares the
  runtimes now, and none covers the Pi and agy refusals.

## Edge Cases Settled

- Explicitly disabling checkpoints produces no project lifecycle execution;
  the absence of an opt-in flag does not disable them.

- Editing a reviewed command definition makes only the changed definition
  pending review; automation never rewrites or bypasses the owner's trust
  record.

- The state-sync trigger matches the plan/task tools of BOTH runtimes as a
  superset — Codex's native plan tool (`update_plan`) alongside the legacy
  Claude names — extended at the generator sources (catalog + both host
  renderers), never by hand-editing a rendered manifest; behavior proven by a
  contract row, gone with the Node runtime on 2026-08-02, that drove a real `update_plan` payload (codex-native-runtime-v2,
  cnr2-2).

## Open Gaps

- Source wiring and actual observed events remain distinct on Codex: while
  `apply_patch`, `Bash`, and unmarked `spawn_agent` denials (`codex-spawn-unmarked`, exit 2) are live-verified in the
  canary runner, Windows live execution, PreCompact compaction flushes, and
  native privacy/reservation blocking remain untested live in canary.

## Pointers (implementation)

- The `supply-chain` hook is a catalog entry: a command-only group on Bash for
  PreToolUse and PostToolUse, on both rendered projections, with no `.mjs` shim.
  What it checks is owned by [the supply-chain hook](supply-chain-hook.md). Count
  the catalog's hooks in `CATALOG`, never from this list.
- Catalog + renderer: `packages/bee-rs/crates/bee/src/devtools/hook_manifests.rs`
  — the Rust port of the deleted Node `packages/bee-rs/crates/bee/src/catalog.rs` (formerly packages/bee/hooks/catalog.mjs)
  (retired at the R6 cutover, commit 5c62cad0). It exports `Runtime {
  Claude, Codex }`, `Target { Plugin, Repo }`, and the `ALLOWED_DIFFERENCES`
  table; `render_projection`/`render_projection_text` take an explicit
  `Target` (`Plugin` default, `Repo`) so both rendering targets still share
  one function, never forked logic. Projections: `packages/bee/hooks/hooks.json`
  (Codex, plugin target), `packages/bee/hooks/claude-hooks.json`
  (Claude, plugin target; `.claude-plugin/plugin.json` points here).
<!-- bee:not-a-deferral: "deferring relocation until `agent_settled`" names the shipped Pi belt mechanism, not work put off -->
- Pi is a NAMED EXCLUSION from this catalog, written into the `Runtime` doc
  comment (pi-support D4's recorded
  deviation, B9, R1): no `Runtime::Pi`, no fourth projection — the belt folder
  `.pi/extensions/bee-guard/` (entry `index.ts`) IS the projection, and
  `devtools/mod.rs`'s `render_projection_text_for` carries `"pi" => None` as
  a RECOGNIZED runtime with no rendered file, never an unmatched name.
  Pi has no skill root of its own either: it reads the shared `.agents/skills`
  root that onboarding renders for Codex, and that one root keeps
  `bee:only pi` blocks beside the Codex blocks, while the Claude and plugin
  skill roots strip them. Every dispatch and result-collection step a
  Pi leader reads is therefore one Pi can run (pi-stage-dispatch D1). Belt
  internals are a tool→hook routing map with fail-safe unknown-tool routing, a
  throw-on-deny blocking runner and never-throw advisory wrappers, plus
  per-call passivity: each handler re-checks for the
  `.bee` directory at call time, so onboarding mid-session starts guarding
  without a reload. The Pi version those enumerated tool and event names were
  read against, and the disposition of every Pi extension-API change since,
  live in [the Pi version pin and capability audit](pi-version-pin-and-capability-audit.md). The model-guard exclusion is commented at the top of
  `index.ts` and asserted by name in the belt parity test
  (`belt_parity_contracts.rs`), which derives the Pi rows from the TS source (removed 2026-12-25; no automatic check asserts the exclusion now). The belt folder grew a
  SECOND job with pi-result-mailbox: beside the guard routing it runs the
  result-inbox drain (`result-inbox.ts`, registered from `session_start` in
  `events.ts`, never at load time), so the same projection-shaped folder now
  also carries an advisory delivery path — at-least-once, `job_id` as the
  dedupe key, live session required, and header-only injection. Dispatch door
  (D5, no longer preview — the result transport landed):
  `pi_requires_herding_refusal` and the `PI_HERDING_ONLY_REASON` reason word
  `pi_requires_herding` in
  `packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs`, fired from both
  the prepare and wave paths, beside `DISPATCH_RUNTIMES` there and `RUNTIMES`
  in `verbs/drivers/models.rs`; operator-facing contract:
  `docs/config-reference.md` (§ Pi) and the `team.pi` block in
  `.bee/config-sample.json`. The belt folder grew a THIRD capability with
  pi-worktree-session-relocation (c47fa930, 85d85ede): registering public
  commands `/bee-worktree-new`, `/bee-worktree-enter`, `/bee-worktree-merge`
  (in `commands.ts`), and private `/bee-worktree-relocate`, capturing `@@BEE_SESSION_TRANSITION@@`
  markers from shell tool results, deferring relocation until `agent_settled`, and
  executing session replacement via `SessionManager.forkFrom` and
  `ctx.switchSession` (contracts proven in
  the removed `pi_plugin_contracts.rs`, including end-to-end
  lifecycle parity test `pi_lifecycle_end_to_end_onboarded_repo_parity` covering session
  identity, early write denial, gate packet preview, intent anchor and purpose retention,
  replayable proof, and concurrent herding allocations; all removed 2026-12-25,
  and no automatic check covers them now). Onboarding ships the
  belt from this checkout's own tree via the `copy_pi_extension` step
  (`onboard/apply.rs`, `onboard/plan.rs`).
  The belt file grew a FOURTH capability with pi-worker-surface (`6b7e8f49`,
  `7dfd593d`, contract `172cb2af` as amended by `73141b63`), and it is two
  surfaces plus one rule that binds every future one:
  a terminating **`verdict` tool** the worker calls to end its run — its
  parameter schema MIRRORS `MailboxResult`
  (`packages/bee-rs/crates/bee/src/herding/mailbox.rs:490`, parsed at
  `:655-690`) rather than defining a second one, it writes the same
  `result-N.json` the mailbox already reads, and it returns `terminate: true`
  so the worker pays no follow-up assistant turn; Pi validates the fields
  before `execute()` runs, so the `malformed_result` case a worker used to
  produce by omitting a field is refused at the host instead. A worker that
  never calls it is unchanged — the leader still reads `report-N.md`.
  And an **in-flight worker widget** below the editor
  (`ui.setWidget(..., { placement: "belowEditor" })`), sourced from the pending
  markers the result-inbox drain already polls and re-rendered on that existing
  timer, never a second one. A row names its seat, or `<seat> · <cell_id>`,
  falling back to the job id's short suffix only when the marker carries
  neither — the raw job id is never a row label. A row is removed when its
  marker clears and the widget is not drawn at all when none remain, because
  the drain already delivers each finished worker's outcome into the
  conversation. Only DETACHED workers appear: `write_inbox_marker`
  (`herding/run.rs:2271`) returns early without `--inbox-session`, so a
  foreground run writes no marker — and it blocks the leader anyway.
  **The rule: any NEW tool registered on this belt needs its own explicit
  `mapToolCall` row, or every call to it is DENIED.** The fail-safe default arm
  (`.pi/extensions/bee-guard/` module `tool-map.ts`, entry `index.ts`) routes an unknown tool whose
  arguments carry no `command`, no path field and no `url` to `tool_name`
  `Write` with an empty `file_path`, and write-guard refuses that shape with
  exit 2 ("could not be canonically contained inside the physical worktree") —
  proven by running the real hook with that payload from both a worktree cwd
  and the main cwd, and again after the row landed, where the same route
  returns exit 0. The row's hook must stay `write-guard`: the Pi belt suite
  (`pi_plugin_contracts.rs`) fails any routed pair whose blocking
  destination is anything else, which is also what keeps model-guard a named
  exclusion here. That suite was removed on 2026-12-25; no automatic check
  refuses another destination now.
<!-- /bee:not-a-deferral -->
- Pi belt proofs:
  the removed `pi_plugin_contracts.rs` held the tool
  routing and the deny, crash and missing-binary cases, and the fail-not-skip
  opt-out (R28) was `BEE_PI_SUITE_ALLOW_SKIP`.
  the removed `belt_parity_contracts.rs` held the parity
  run and the advisory-gap gate (R46). Both suites were removed on 2026-12-25.
  No automatic
  check covers the deny and missing-binary cases, the routing table, the parity
  run or the advisory-gap gate.
