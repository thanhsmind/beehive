---
type: bee.area
title: "Hook Runtime — the catalog of record, its rendered projections, the third runtime's own belt, and checkpoint activation"
description: "One logical definition of every checkpoint, rendered deterministically into one projection per runtime that can consume a rendered file; a runtime whose own before-tool surface cannot consume one carries its own hand-authored belt instead, held to the identical parity guarantee by a coverage gate — every difference named rather than drift — and the separate question of whether a project's checkpoints are enabled, rooted, and trusted enough to run at all."
timestamp: 2026-08-12
bee:
  id: hook-runtime-catalog-projections-and-activation
  lifecycle: active
  areas: [hook-runtime]
  required_context: [areas/hook-runtime/overview.md]
  decisions: ["codex-hook-state-parity D1-D3, D8-D13", "codex-runtime-parity D1, D2", d91a8398-2d63-426b-a133-341568453200, "opencode-support D1, D2, D5, D6", opencode-250-registry D1-D4, "pi-support D1, D2, D3, D4 (named deviation), D5", "pi-beehive D1, D2, D6, D7", 1edd8a90, b1a26071, 663c642e, 8d8ac85f, "c47fa930 (pi-worktree-session-relocation D1 — active-session replacement, no cwd mutation)", 1f947417 (pi-worktree-session-relocation D2 — forkFrom and switchSession), 85d85ede (pi-worktree-session-relocation D3 — CLI transition intent and Pi harness action), "0b4ff55b (pi-worktree-session-relocation D4 — enter after creation, exit before merge, no exit deletion)", 538c723d (pi-worktree-session-relocation D5 — zero-mutation worktree enter command for existing grant), 113e9f2c (pi-worktree-session-relocation D6 — Pi queues relocation until agent_settled)]
  sources: ["codex-hook-state-parity cells 2, 3, 5 (paired Codex subagent audit, package authority, exclusive hook-source arbitration, and fresh-host handler delivery; capped traces and reports, 2026-07-16)", "codex-runtime-parity Safety foundation — cells codex-parity-2, 2b, 3, 4 (traces in .bee/cells/), reports in docs/history/codex-runtime-parity/reports/", "codex-native-runtime-v2 cnr2-2 (state-sync trigger extended at the generator sources to both runtimes' plan tools)", "opencode-support cells oc-2, oc-3, oc-6, oc-8, oc-9, oc-10 (OpenCode's own guard belt: live-proved throw-blocking, the apply_patch/lsp/list coverage-gate closures, and exit-0 repair/ask verdict honoring; capped traces in .bee/cells/, evidence in docs/history/opencode-support/discovery.md, 2026-08-11)", "opencode-support cell oc-12 (live nested-dispatch proof: the belt engaged correctly on a real cross-session hold and a real concurrent-worker git guard, and surfaced the session-identity gap named below; trace .bee/cells/archive/opencode-support/oc-12.json)", "opencode-support cell oc-13 (bee onboard --apply installs the belt; this concept's own Pointers correction landed in passing; trace .bee/cells/archive/opencode-support/oc-13.json)", "docs/specs/hook-runtime.md#B5", "docs/specs/hook-runtime.md#B6", "docs/specs/hook-runtime.md#R1", "docs/specs/hook-runtime.md#R6", "docs/specs/hook-runtime.md#E4", "docs/specs/hook-runtime.md#E5", "docs/specs/hook-runtime.md#E7", "docs/specs/hook-runtime.md#P3", "pi-support cell pis-1 (the Pi belt itself: .pi/extensions/bee-guard/, entry index.ts, enumerated tool map with fail-safe unknown-tool routing, per-call passivity, model-guard named exclusion; commit 9a36fe28, 2026-08-29)", "pi-support cell pis-2 (the pi dispatch door: DISPATCH_RUNTIMES/RUNTIMES widened, the pi_requires_herding refusal helper, the \"pi\" => None label arm, the hook_manifests.rs named exclusion extended to Pi, onboard copy_pi_extension; commit 954e6d3c, 2026-08-29)", "pi-beehive cells pib-1..pib-4, pib-6 (the Pi belt reaches per-event parity: the two passive measurement checkpoints wired, session-close fired at turn end, compaction boundary and shutdown with a reason filter, the continuation verdict enforced behind a shape gate, and the advisory-gap coverage gate generalised over both hand-authored belts with comment-stripped derivations; commits 5bb29c38, fe1b670d, 860f07a5, 7e831404, 8276f6cb, cd940171, 2026-09-02)", docs/history/pi-worktree-session-relocation/CONTEXT.md and plan.md]
  authoritative_for: "hook-runtime: the catalog of record, projection parity, and checkpoint activation"
  anchors: [.opencode/plugins/bee-guard.ts, packages/bee-rs/crates/bee/src/devtools/hook_manifests.rs, packages/bee-rs/crates/bee/src/catalog.rs, packages/bee/hooks/hooks.json, packages/bee/hooks/claude-hooks.json, .claude-plugin/plugin.json, .pi/extensions/bee-guard/, .agents/skills, packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs, packages/bee-rs/crates/bee/tests/pi_plugin_contracts.rs, packages/bee-rs/crates/bee/src/herding/mailbox.rs, packages/bee-rs/crates/bee/tests/opencode_plugin_contracts.rs, packages/bee-rs/crates/bee/src/hooks/model_guard.rs, packages/bee-rs/crates/bee/src/hooks/write_guard/checks.rs]
  verified_at: 2026-11-10
  verified_commit: 471430df16c5b9bc6af2a3f891ee1180729d1916
---

# Hook Runtime — the catalog of record, its rendered projections, the third runtime's own belt, and checkpoint activation

Which checkpoints exist is one question; whether they fire in a given project is
another. The first is answered by a single catalog of record. Two of bee's five
runtimes each consume a projection rendered from that catalog, where every
difference between the two rendered projections is a named export rather than
drift. The other three runtimes cannot consume a rendered projection at all — one
because its before-tool checkpoint surface carries no deny return value, one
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
- OpenCode's own before-tool checkpoint surface has no abort or deny return
  value at all — the surface can only proceed normally or raise an error —
  so it cannot consume a rendered projection the way Claude Code and Codex
  do. OpenCode instead loads its own belt: one project file, checked into
  the repository and vendored into a host project by onboarding, that
  raises the same checkpoints through the same helper commands every other
  runtime calls. This is a named per-runtime difference the catalog's own
  parity rule already anticipates, never drift (opencode-support D1, D2).
- The fourth runtime — Pi — has no checkpoint-configuration surface of any
  kind, so it cannot even be given a rendered file to load. It carries the
  same kind of belt OpenCode does, by the same named-exclusion precedent: a
  repository-local extension the runtime auto-discovers from the workspace
  working directory, shipped out of bee's own checkout by the onboarding copy
  step, translating that runtime's events onto the identical helper commands
  (pi-support D1/D2). Its blocking checkpoints fail closed and its advisory
  ones fail open, exactly as the sibling belt's do (pi-support D3). Context
  rides the belt on Pi's own cadence: the full session preamble injects once
  per `session_start` (cached, reload-idempotent) and each turn appends only
  the existing `prompt-context` output as the slim delta (pi-support D8).
  This belt carries one exclusion of its own, described in B9.
- The fifth runtime — `agy` (Antigravity CLI 1.5.17+) — takes the same named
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
| runtime's own belt | A runtime's hand-authored equivalent of a projection: one project file translating that runtime's own events into the same helper calls every projection makes, held to the catalog's coverage guarantee by a derived registry check rather than by shared generation. Three runtimes carry one — OpenCode, Pi, and agy. |
| allowed difference | A named, exported exception explaining why one projection — or one runtime's own belt — carries or omits a checkpoint the others do not. Any un-named difference is a defect. |
| activity checkpoint set | The lifecycle checkpoints that record what a session is doing rather than judging it. Claude carries prompt, before-tool, after-tool, after-tool-failure, permission request, stop, notification, and session end. Codex carries activity on its supported shipped events: prompt, before-tool, after-tool, and stop (`SessionStart` runs `session-init`, and `SessionEnd` is observer-only in canary test harnesses, not in the shipped manifest). One handler serves all activity events. No runtime records activity on `SubagentStart` or `SubagentStop` (`SubagentStart` runs audit only; `SubagentStop` runs audit, state sync, and chain nudge). What the handler writes is in `agent-activity-record.md` (decision b17bfa89). |

## Behaviors & Operations

**B5 — Two projections, one truth.** Changing the catalog of record and
re-rendering updates both projections in the same change; the parity check in
the installation suite compares the assistant-facing settings against the
correct projection for that runtime and fails on any un-allowed drift. Each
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

**B7 — OpenCode's own belt earns the same parity guarantee by proof, not by
generation.** Because this belt is hand-authored, no re-render can prove it
stayed in step with the catalog the way B5 proves the two rendered
projections. Parity instead rests on three independent proofs, all run in
the installation suite: (1) every checkpoint the catalog marks blocking is
shown to deny, allow, fail closed on a crash, and fail closed on a missing
helper, through this belt specifically; (2) a derived inventory of every
tool OpenCode's own installed program registers is checked against the
belt's own routing, so a newly registered write- or read-capable tool the
belt does not yet route is caught by name instead of silently reaching an
unchecked default — this has already caught two real gaps this way, one a
patch-apply tool and one a code-navigation tool (opencode-support
oc-3/oc-9/oc-10); and (3) every checkpoint the catalog marks advisory-only
that this belt does not wire is named on its own line in the feature's own
record, never left to blend into surrounding prose, so a future catalog
addition this belt silently fails to carry is caught by name too.

**B8 — A verdict reaching OpenCode's belt has only two shapes to arrive in,
and both must be honored.** OpenCode's own before-tool surface returns void
on success or raises an error on failure — it carries no structured deny
value the way Claude Code's and Codex's checkpoint surfaces do. The belt
therefore raises a checkpoint's denial text as that error. Because a
checkpoint's verdict is not always a bare allow-or-deny, the belt also
inspects what a not-denying checkpoint returned: a mechanically repaired
argument is applied before the call proceeds, and a checkpoint that answers
"ask" rather than "allow" is still raised as an error rather than treated
as a pass-through allow — "ask" is a checkpoint's own dominant way of
stopping a repaired call for human confirmation, and honoring it only at
the deny value while silently allowing at "ask" would make that stopping
mechanism inert on OpenCode alone while it keeps working on every other
runtime (opencode-support D6, oc-8).

**B9 — Pi's belt takes the same named exclusion, and carries one exclusion of
its own.** Pi joins the catalog exactly the way OpenCode does and for a
stronger reason: OpenCode's before-tool surface merely lacks a deny value,
while Pi has no checkpoint-configuration surface at all, so no rendered
projection could be pointed at anything. The belt file itself is the
projection; adding a fourth runtime to the catalog's enum would make the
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
it.** Both hand-authored belts are now held to the same coverage gate: it
derives the catalog from the checked-in projections, derives what each belt
actually calls from the belt itself, and fails when a checkpoint is neither
called nor named as an exclusion on a single line of that belt. The gate reads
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

## Business Rules

- R1 — One catalog of record; Claude Code's and Codex's projections are
  rendered, never hand-edited; all directional differences between them
  must be exported by name (codex-runtime-parity D1; codex-hook-state-parity
  D1-D3). OpenCode's own before-tool surface cannot consume a rendered
  projection at all and carries its own hand-authored belt instead — one
  more named difference under this same rule, never drift, and held to the
  identical coverage guarantee by the proofs in B7 rather than by shared
  generation (opencode-support D1, D2). Pi takes that same named exclusion,
  on the same precedent and by explicit reference to it — no enum variant, no
  fourth generated projection, the belt file being the projection — plus the
  named dispatch-guard exclusion of its own (B9, pi-support D4's recorded
  deviation and D5).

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

- R42 — The OpenCode coverage gate reads the tool-id registry of both
  OpenCode lines: the 1.x set and the 2.x set (`shell`, `patch`,
  `subagent`, `execute`, and the rest). The belt maps the 2.x ids `shell`,
  `patch` and `subagent` onto the 1.x ids `bash`, `apply_patch` and `task`,
  and reads `path` as `filePath` for `write`, `edit` and `read`; `grep` and
  `glob` already take `path`. Every other 2.x id that the belt does not map
  (`execute`, `artifact_create`, `artifact_update`, `schedule_create`)
  carries its own NAMED GAP line, and each read-only id its own NAMED
  EXCLUSION line, in `docs/history/opencode-support/discovery.md`, section
  oc2x-1. On 2.x the gate never counts a tool as safe from a `filePath`
  scan, because 2.x tools take `path`. The 2.x loader accepts only a default
  export `{id, effect}` or `{id, setup}`, which is why the belt's one
  default export carries a `setup` key (opencode-2x-guard-port D1;
  opencode-2x-tool-ids, oc2x-1).

- R43 — `.opencode/plugins/bee-guard.ts` default-exports ONE object
  `{id, server, setup}`. opencode 1.18 calls `server` and logs an ERROR for
  an object without it; opencode 2.2 calls `setup` and logs a WARN for a
  1.x function export. Probed 2026-11-19: neither runtime fails to start,
  and a three-key object loads on both. So one file, one rule core: the 2.x
  `setup` subscribes `api.tool.hook("execute.before")`, folds `shell`,
  `patch`, `subagent` onto `bash`, `apply_patch`, `task` and `path` onto
  `filePath` for write, edit and read, then calls the same `mapToolCall`
  and `runBlockingHook`. A rejected option was a second 2.x file: it would
  need its own onboard install entry and a shared module opencode does not
  load. The coverage gate counts the alias ids as mapped. Advisory hooks
  stay 1.x only on 2.x (opencode-2x-guard-port oc2-1).

- R44 — The coverage gate anchors on tool ids and registration values,
  never on a minified identifier. The leading registration helper is `V(` in
  opencode-ai 1.18.16 and `j(` in 1.18.21, so the anchors start after it and
  match both builds. `the_registry_derivation_reads_both_the_1_18_and_the_2_x_set_literal`
  is the regression pin for both shapes. CI runs the suite on every opencode
  version a developer installs: `ci.yml` pins `opencode-ai@1.18.16` and
  `@opencode/cli@2.2.5` as a matrix, and `windows.yml` pins 1.18.16
  (test-ci-hygiene D2).

- R45 — opencode 2.5.0 changes the tool registry, and the gate reads it
  as a second shape. Read when: the registry gate fails on a 2.5.0 binary,
  or a 2.5.0 tool id reaches the belt unmapped.
  - A namespaced tool reaches `execute.before` under the key
    `<namespace>_<name>`, with each `.` in the namespace turned into `_`
    (`automation_create`, `opencode_artifact_create`). The ids come from a
    static read of the binary, not a live probe: a guess until a live run
    confirms them.
  - `schedule_create` is gone. The `automation` namespace replaces it.
  - The gate picks a shape by its Set literal and an optional marker
    anchor; the 2.5.0 marker is
    `description:"Create an automation that runs a prompt`. The 2.2.5 shape
    stays as it was (opencode-250-registry D2).
  - `automation_create` with `action.type` `"shell"` maps to write-guard
    `Bash`, with `action.command` as the command. Any other action maps to
    nothing (opencode-250-registry D3).
  - Every other new write-capable tool is a NAMED GAP on its own line, and
    each tool with no file path and no shell a NAMED EXCLUSION, in
    `docs/history/opencode-support/discovery.md`, section opencode 2.5.0
    (opencode-250-registry D4). Find the list there; it is not copied here.
  - The resolver that feeds the gate walks PATH and follows a sh exec
    wrapper (opencode-250-registry D1); see
    `docs/knowledge/patterns/20260826-a-wrapper-on-path-is-not-the-binary-a-derivation-reads.md`.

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
  contract row driving a real `update_plan` payload (codex-native-runtime-v2,
  cnr2-2).

## Open Gaps

- On 2.5.0 the belt guards only the `automation_create` shell action; the
  other write-capable tools in R45 are NAMED GAPs (opencode-250-registry
  D4). The four 2.x gaps below hold for 2.2.x; `schedule_create` no longer
  exists on 2.5.0.
- OpenCode 2.x runs the blocking belt for `shell`, `patch`, `subagent`,
  `write`, `edit` and `read`, but four 2.x tools still reach no bee guard:
  `execute` (code mode calls other tools from a script), and the
  experimental-flag tools `artifact_create`, `artifact_update` and
  `schedule_create`. The advisory hooks (`tool.execute.after`, `shell.env`)
  run on 1.x only. Each gap has its own line in
  `docs/history/opencode-support/discovery.md`, section oc2x-1
  (opencode-2x-guard-port D1, D2).
- The pre-spawn dispatch guard's explicit-model-choice check still only
  recognizes the models configured for Claude Code and Codex. OpenCode's
  own dispatch tool carries no model argument at all today, so this gap has
  not yet misfired in practice, but a future OpenCode version that adds one
  would reach this unwidened check unchanged (opencode-support oc-11/oc-13).
- OpenCode's own command line can reach a pinned helper identity only
  through a nested spawn call made from a running session — there is no
  direct "run as this helper" entry point the way a primary session has one
  for itself; a caller expecting that shortcut finds none (opencode-support
  oc-12).
- A file reservation made by the session that goes on to dispatch a nested
  helper on OpenCode is not automatically recognized as the same actor once
  that nested helper performs the write: the outer session and the nested
  helper carry different native session identities on this runtime, so the
  reservation's own cross-session check can deny a nested helper writing
  the exact file reserved on its behalf. Proven live and not yet resolved;
  the remedy needs either the belt to forward a shared identity, or the
  reservation to accept a not-yet-known child identity, or a documented
  convention for who reserves in a nested dispatch (opencode-support oc-12).
- Worker dispatch through OpenCode is proven functional end to end — a real
  unit of work claimed, written, committed, and capped from inside a nested
  session — but, under OpenCode's current dispatch mechanism, one dispatch
  runs at a time; concurrent dispatch is expected once OpenCode's own
  upstream limitation closes (opencode-support D5, oc-12).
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
  OpenCode is a NAMED EXCLUSION from this catalog (opencode-support D1/D2,
  R1): its belt is the checked-in TypeScript plugin at
  `.opencode/plugins/bee-guard.ts`, not a rendered JSON manifest sharing this
  catalog's `Entry`/`Group` rows — see `hook_manifests.rs`'s own `Runtime`
  doc comment for why `Runtime::Opencode` would be the wrong shape.
<!-- bee:not-a-deferral: "deferring relocation until `agent_settled`" names the shipped Pi belt mechanism, not work put off -->
- Pi is a NAMED EXCLUSION from the same catalog, on the OpenCode precedent
  and written into the same `Runtime` doc comment (pi-support D4's recorded
  deviation, B9, R1): no `Runtime::Pi`, no fourth projection — the belt folder
  `.pi/extensions/bee-guard/` (entry `index.ts`) IS the projection, and
  `devtools/mod.rs`'s `render_projection_text_for` carries `"pi" => None` as
  a RECOGNIZED runtime with no rendered file, never an unmatched name.
  Pi has no skill root of its own either: it reads the shared `.agents/skills`
  root that onboarding renders for Codex, and that one root keeps
  `bee:only pi` blocks beside the Codex blocks, while the Claude, OpenCode and
  plugin skill roots strip them. Every dispatch and result-collection step a
  Pi leader reads is therefore one Pi can run (pi-stage-dispatch D1). Belt
  internals mirror the OpenCode belt's shape (tool→hook routing map with
  fail-safe unknown-tool routing, throw-on-deny blocking runner, never-throw
  advisory wrappers) plus per-call passivity: each handler re-checks for the
  `.bee` directory at call time, so onboarding mid-session starts guarding
  without a reload. The Pi version those enumerated tool and event names were
  read against, and the disposition of every Pi extension-API change since,
  live in [the Pi version pin and capability audit](pi-version-pin-and-capability-audit.md). The model-guard exclusion is commented at the top of
  `index.ts` and asserted by name in the belt parity test that already covers
  Claude, Codex and OpenCode — the test keeps its name; the Pi rows are
  derived from the TS source and join its row set. The belt folder grew a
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
  `packages/bee-rs/crates/bee/tests/pi_plugin_contracts.rs`, including end-to-end
  lifecycle parity test `pi_lifecycle_end_to_end_onboarded_repo_parity` covering session
  identity, early write denial, gate packet preview, intent anchor and purpose retention,
  replayable proof, and concurrent herding allocations). Onboarding ships the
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
  returns exit 0. The row's hook must stay `write-guard`: the belt parity test
  (`pi_plugin_contracts.rs:1879-1884`) fails any routed pair whose blocking
  destination is anything else, which is also what keeps model-guard a named
  exclusion here.
<!-- /bee:not-a-deferral -->
- OpenCode belt internals (B7, B8): `mapToolCall` (tool→hook routing),
  `runBlockingHook` (throw-on-deny, exit-0 `updatedInput`/`ask`/unparseable
  handling), `runAdvisoryHook` (swallow + log), all in
  `.opencode/plugins/bee-guard.ts`. Parity/coverage proofs:
  `packages/bee-rs/crates/bee/tests/opencode_plugin_contracts.rs` —
  `every_blocking_mapped_row_denies_allows_crashes_and_reports_a_missing_binary`,
  `every_registered_write_or_read_capable_opencode_tool_is_mapped_or_named_as_a_gap`,
  `advisory_gaps_the_plugin_does_not_wire_are_named_not_silent`,
  `three_belt_parity_every_blocking_rule_hits_helper_claude_codex_and_opencode`;
  the fail-not-skip opt-out (R28) is `BEE_OPENCODE_SUITE_ALLOW_SKIP`.
  Model-parameter allowlist gap (Open Gaps): `evaluate_claude_dispatch` in
  `packages/bee-rs/crates/bee/src/hooks/model_guard.rs` (no `team.opencode`
  branch yet). Nested-dispatch session-identity gap (Open Gaps): reservation
  identity is the acting CLI session (`verbs/reservations/reserve.rs`);
  the belt forwards OpenCode's own `input.sessionID` as `session_id`
  (`.opencode/plugins/bee-guard.ts`); the mismatch is evaluated by
  `find_session_conflicts` (`packages/bee-rs/crates/bee/src/hooks/write_guard/checks.rs`). Evidence for all
  three gaps: `docs/history/opencode-support/discovery.md` (oc-12).
