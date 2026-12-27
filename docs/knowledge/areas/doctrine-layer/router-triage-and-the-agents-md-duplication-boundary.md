---
type: bee.area
title: Doctrine Layer — router triage and the duplication boundary
description: "How the router picks the flow and bee-planning's Route picks the lane from the request alone, why uncertainty resolves upward toward the heavier lane, and the rule deciding what the router may drop because the always-loaded operating block already carries it."
tags: [doctrine-layer, routing, context-budget]
timestamp: 2026-07-23
bee:
  id: doctrine-layer-router-triage-and-duplication-boundary
  lifecycle: active
  areas: [doctrine-layer]
  required_context: [areas/doctrine-layer/overview.md, areas/verify-pipeline/skill-reference-pointer-integrity.md]
  decisions: [router-cost D5, router-cost D6, router-cost D7, "pstack-gaps D4/D5 (docs/history/pstack-gaps/CONTEXT.md, 2026-09-01 — every rule id gains a spoken line here and a spoken rule obliges the reply to name what it changed)", "pstack-gaps D6 (docs/history/pstack-gaps/CONTEXT.md, 2026-09-01 — tests/rule_index_parity.rs pins the markers, the index rows and the spoken lines against each other)"]
  sources: [docs/history/router-cost/CONTEXT.md, "docs/history/router-cost/ (cells rc-3, rc-4, capped)"]
  authoritative_for: "doctrine-layer: router triage and the duplication boundary"
  anchors: [packages/bee-rs/crates/bee/src/hooks/session_role.rs, packages/bee-rs/crates/bee/src/verbs/status_full/orient.rs, packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs, packages/bee-rs/crates/bee/src/principles.rs, packages/bee-rs/crates/bee/build.rs, packages/bee-rs/crates/bee/src/verbs/principle_group.rs, packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs, packages/bee-rs/crates/bee/src/verbs/skillstation_group.rs, packages/bee-rs/crates/bee/tests/rule_index_parity.rs, packages/bee/AGENTS.block.md, packages/bee/playbooks/supervisor.md, packages/bee/playbooks/project-supervisor.md, .bee/verify/supervisor-haiku/run.sh, plans/cutover-readiness.md, packages/bee/LEADER.md, packages/bee/playbooks/, skills/bee-hive/references/gates-and-delegation.md, skills/bee-planning/SKILL.md, skills/bee-planning/references/cells.md, skills/bee-shaping/references/mini-brief-template.md, skills/bee-shaping/references/implement-plan-template.md, skills/bee-swarming/references/swarming-reference.md, skills/bee-hive/SKILL.md, skills/bee-swarming/SKILL.md, skills/bee-hive/references/routing-and-contracts.md, skills/bee-hive/references/scout-and-ticks.md, skills/bee-capturing/SKILL.md, skills/bee-hive/references/go-mode.md, skills/bee-swarming/references/worker-details.md, skills/bee-herding/README.md, skills/bee-herding/references/role-dispatch.md, packages/bee/prompts/worker-cell.md, skills/bee-evolving/SKILL.md, expertise/, skills/, skills/bee-principle-red-before-green/SKILL.md, skills/bee-principle-chestertons-fence/SKILL.md, skills/bee-principle-smallest-honest-shape/SKILL.md, skills/bee-principle-split-never-shrink/SKILL.md, skills/bee-principle-the-deletion-test/SKILL.md, skills/bee-principle-single-source-of-truth/SKILL.md, skills/bee-principle-record-at-the-moment-of-settlement/SKILL.md, skills/bee-principle-test-behavior-not-structure/SKILL.md, skills/bee-principle-verify-before-reporting/SKILL.md, skills/bee-principle-the-rebuild-test/SKILL.md, skills/bee-principle-one-fact-one-home/SKILL.md, skills/bee-principle-reproduce-first/SKILL.md, skills/bee-principle-crash-site-versus-fault-site/SKILL.md, skills/bee-principle-never-invent-behavior-neither-side-has/SKILL.md, skills/bee-principle-attack-the-premise/SKILL.md, skills/bee-principle-build-the-lever/SKILL.md, skills/bee-principle-lock-the-contract/SKILL.md, skills/bee-principle-split-on-a-real-dependency/SKILL.md, skills/bee-principle-encode-lessons-in-structure/SKILL.md, skills/bee-principle-subtract-before-you-add/SKILL.md, skills/bee-principle-migrate-callers-then-delete/SKILL.md, skills/bee-principle-boundary-discipline/SKILL.md, skills/bee-principle-make-illegal-states-unrepresentable/SKILL.md, skills/bee-principle-separate-before-serializing-shared-state/SKILL.md, skills/bee-principle-foundational-thinking/SKILL.md, skills/bee-principle-redesign-from-first-principles/SKILL.md, skills/bee-principle-outcome-oriented-execution/SKILL.md, skills/bee-principle-laziness-protocol/SKILL.md, skills/bee-principle-minimize-reader-load/SKILL.md, skills/bee-principle-model-the-domain/SKILL.md, skills/bee-principle-explain-the-number/SKILL.md, packages/bee-rs/crates/bee/tests/pointer_integrity.rs, packages/bee-rs/crates/bee/tests/agent_context_surface/mod.rs]
  verified_at: 2026-12-18
  verified_commit: 644ca78d31f5294f89f470e4d229940807ff106b
---

## Purpose

The router is the instruction set an assistant loads first, on every cold entry, before it is allowed
to decide anything. Its size is therefore a tax on every piece of work, including the smallest.

Two separate costs were conflated before this concept existed, and keeping them apart is most of what
it teaches:

1. **What is loaded before the lane is known.** The lane decision happened only after both the router
   and the planning instruction set were in context — so a one-line fix paid a full-project entry fee.
2. **What the router says that the reader already has.** The operating block is loaded into every
   session automatically, always. Anything the router restates from it is paid twice on every cold
   entry.

## Entry Points & Triggers

- **Triage** applies the moment a request arrives and the router is loaded — before any second
  instruction set is opened.
- **The duplication boundary** applies whenever the router is edited: it decides what may live there
  and what must be a pointer.

## Data Dictionary

| Element | Meaning |
|---|---|
| **the operating block** | The instruction document loaded automatically into every session. Its presence is guaranteed; nothing needs to load it. |
| **the router** | The first instruction set loaded on entry. Chooses the lane, the gates, and what to load next. |
| **lane** | The ceremony level a piece of work carries. Decided by two counts: risk flags tripped, and product files touched. |
| **the second load** | The planning instruction set (`skills/bee-planning/SKILL.md`, 12896 bytes on 2026-12-01) — opened only when the lane genuinely needs shaping. |
| **hard-gate flag** | A risk flag that forces the highest lane regardless of size: authentication, authorization, data loss, audit or security, an external provider, or the removal of existing validation. |
| **pinned wording** | Wording in the router that automated checks require verbatim, in some cases identically across several documents. |

## Behaviors & Operations

**Triaging from the request alone.** The router (`skills/bee-hive/SKILL.md` `## Route`) picks only
the flow: a nameable outcome goes to Main flow, fog goes to Discovery flow. The lane comes from
`skills/bee-planning/SKILL.md` `## Route`: classify from the request text plus at most two targeted
reads, count risk flags and product files, and land in one row of the lane table (`docs`, `tiny`,
`small`, `standard`, `high-risk`, `spike`). A `docs` row writes, format-checks and captures, with no
plan, cells or gates; `tiny` and `small` fold Gate 1 into the merged shape-and-execution gate.

**Resolving uncertainty upward.** Triage lanes the work from the request text alone, and uncertainty
resolves *upward* — toward the heavier lane (`skills/bee-hive/references/scout-and-ticks.md:61`).
One hard-gate flag is the `high-risk` lane at any file count, and a lane with a hard-gate flag never
demotes (`scout-and-ticks.md:82`). Re-route upward with `bee route --set` on new evidence at any time;
de-escalate only on cited evidence.

**Deferring what the operating block already carries.** Where the operating block genuinely states a
rule, the router keeps a one-line statement of the rule and points at where it lives in full. The
rule never disappears — only its elaboration moves.

## Actors & Access

| Actor | Observes |
|---|---|
| an assistant with an obviously-small request | a lane decision and an immediate route, with no second instruction set opened |
| an assistant with an ambiguous request | a rule sending it to the fuller path, not a judgment call |
| an assistant needing a deferred rule's detail | a one-line statement plus a pointer that resolves |
| an author editing the router | a fixed set of pinned wording that must survive verbatim |

## Business Rules

- **R1.** Triage decides the lane from the request alone, before a second instruction set loads
  (router-cost D7).
- **R2.** **Uncertainty resolves upward, toward the heavier lane — never toward skipping.** Triage
  is an early exit for the obviously-small and is never a licence to shortcut.
- **R3.** One hard-gate flag forces the highest lane at any file count.
- **R4.** The router may drop only what the operating block genuinely carries — verified against the
  real document, never assumed.
- **R5.** **Every cut leaves a one-line pointer naming the rule and its home.** A silent deletion is a
  regression even when the rule survives elsewhere, because nothing tells the reader to go look.
  Section headings survive cuts for the same reason: a reader scanning headings must still learn the
  rule exists.
- **R6.** **A pointer chain must terminate.** Where the operating block itself defers *back* to the
  router for a rule's full text, the router may not answer by pointing at the operating block — that
  builds a loop in which the full rule lives nowhere. Such rules move to a reference document
  instead.
- **R7.** Pinned wording survives character-for-character. Some pins are cross-document consistency
  pins: rewording one requires rewording all its siblings, which is out of scope for a size
  reduction.
- **R8.** Prose may not be moved into a reference until the pointer-integrity gate exists to check
  the result (router-cost D5). See `verify-pipeline/skill-reference-pointer-integrity.md`.
- **R9.** **Enforced-rule signposting.** A rule whose prohibition a hook deterministically enforces —
  the deny naming its remedy — may shrink in always-loaded prose to a one-line signpost naming the
  sanctioned path. Semantic every-turn rules (where no enforcement is possible), and any sentence
  that is the canonical home other documents cite, keep their full text (block-lean L1a-L1d,
  `docs/history/block-lean/CONTEXT.md`).
- **R10.** **Every rule id is speakable, and a spoken rule owes an answer** (pstack-gaps D4, D5, D6;
  cells pg-2, pg-3, 2026-09-01). The § AGENTS.md rule homes section below is the rule index, and each row now
  carries an indented `spoken:` line — the sentence a person would actually say. A user may invoke a
  rule mid-run by name ("apply never-build-on-red"); the agent resolves the id here, applies the rule
  to the work in hand, and names in the reply the decision or step it changed — or says plainly that
  it changed nothing. A bare acknowledgement is not an answer. The leverage is the obligation on the
  reply, not the list: without it an invoked id is a no-op an agent can acknowledge and ignore, and
  without the changed-nothing branch the law invites a fabricated change. No second index and no CLI
  verb were added — this registry already existed and `bee knowledge check` already validated it;
  what was missing was one sentence per rule. The spoken line MUST stay indented: `parse_agents_rule_homes`
  reads any line opening with a dash as a new rule row, so a sibling bullet would report one rule
  as two. `packages/bee-rs/crates/bee/tests/rule_index_parity.rs` pins the markers in `packages/bee/LEADER.md`
  and `packages/bee/playbooks/` against the rows here, both ways, plus the spoken line's presence; the
  thin `packages/bee/AGENTS.block.md` and its render in `AGENTS.md` carry no marker.
  Both the parser and that test find the `## AGENTS.md rule homes` section through one helper,
  `packages/bee-rs/crates/bee/src/verbs/knowledge/heading_section.rs`, which matches only a line
  equal to the heading (trailing CR or spaces trimmed). A paragraph that quotes the heading text, or
  a longer line that starts with it, no longer moves the section; the section ends at the next line
  opening with `## ` (heading-anchors-and-verb-homes D1, cells hav-1 and hav-2, 2026-11-19).
  Every spoken line also carries its reason, placed last after an em dash, and every numbered step in
  the nine class playbooks (`skills/bee-planning/playbooks/<class>.md`) states why it holds or points
  at the home that does (pstack-0-15-port D1, cell p15-2, 2026-10-16): a rule with its reason lets an
  agent derive the call in a case the text never names, and the reason lives here and in the
  playbooks, never in the always-loaded contract. The bugfix playbook's cause-not-known paragraph ends
  with the cheap always-on-signal sentence (pstack-0-15-port D5, same cell).
- **The formal-verification steps are shipped by bee.** The feature playbook's step 3 points to
  `skills/bee-formal-verifying/references/statechart.md` (a reference doc, not a skill) and step 8
  names `bee-formal-verifying` and `bee-formal-upkeep`, all shipped by bee through the plugin skill
  trees (pstack-guide-gaps D1, D2). Each step is skipped, and the skip
  recorded, only on hosts running an older bee without them. The project-local verify skill
  `bee-formal-verifying` writes goes under `.bee/verify/<name>/`, so `bee onboard --verify-only --apply`
  renders it into every runtime.

- The session preamble prints the Route line and the routed principles only when the session owns the route (per-task-router D4): bound through its session record lane or `session_binding`, or the repo has no lane records. An unbound session in a repo with lanes gets one hint line naming `bee orient --class <c>`. Rejected: reading the default record for an unbound session — it handed one feature's bugfix principles to an unrelated task. Find the predicate with `grep route_is_session_owned`.

- `bee orient` applies the same predicate, and `bee orient --class <c>` is the per-task door: it prints the class playbook path and that class's principle lines, writes nothing, and never records a route. An unknown class is refused naming the valid ones, which come from `ROUTE_CLASS_VALUES`.
- LEADER.md `## Trigger index` holds no list of skills. It has one sentence that tells the leader to pick the skill whose `Use when` matches, and to use `bee-figure-it-out` when no skill fits. It then has the `WORKSPACE_PROTOCOL.md` pointer and the agents-knowledge-before-code rule. `## Route each task` seeds the session todo list from the numbered steps of the situation that matches, after `bee orient --class <c>` names the class playbook (per-task-router D5 (1), (2)). Rejected: restating each skill's description in the index — a second copy drifts from the skill's own trigger line.
- A principle text comes from the bee program, not from the hub or the repo (principles-full-text D1, D3): `build.rs` embeds every
  `skills/bee-principle-*` skill and `bee principle show` prints one, so a host with no hub and no skill tree can still open it, and
  an edit to a principle reaches workers only with a new build. A count over 59 worker transcripts found 10 that opened a principle
  when the prompt only asked them to load it from the hub. A herded cell worker may run this command beside `bee herding notify`.

## Edge Cases Settled

- **Three rules read as duplicated but were not.** A scratch-queue working file, a session-end
  review nudge, and four router-specific red flags each appeared to be restatements and each proved
  absent from the operating block on inspection. All were kept. The general lesson: the duplication
  list is a hypothesis, and checking it against the real document is what decides.
- **Two rules could not point at the operating block**, because the operating block already points
  back at the router for their full text (R6). Both moved to a reference document so the chain ends
  somewhere.
- **Restating a pinned string in new text is safe** where the check is a presence test — an extra
  occurrence does not break it. Rewording an existing occurrence does.
- **2026-07-28 — the boundary was applied in the opposite direction, to the operating block itself
  (agents-block-diet), and R6 turned out to be the binding constraint.** The block fell 16,152 →
  12,573 bytes (−22.2%) with every rule intact. Three findings generalise beyond that one edit:
  - **The router's earlier cut made the operating block a terminal home.** Because the router now
    says its own rules 2-4 and 13 "appear in full" in the operating block, and points there for the
    guardrail rules, those rules could not be thinned by pointing outward — that is exactly the R6
    loop. **A document that has been cut toward becomes harder to cut, not easier**, and which
    direction the boundary last ran in has to be checked before any second pass.
  - **The cheapest safe cut is content the reader is handed anyway.** The largest single saving was
    startup steps restating what the session preamble prints unprompted (2,919 → 1,554 bytes), plus
    a step that described itself as optional. Duplication against a *generated* surface is invisible
    to a duplication list built by comparing documents.
  - **A byte budget alone is an unsafe instrument, and this closes the open gap above.** A budget
    rewards cutting and cannot distinguish restated elaboration from a deleted rule. The fence was
    ratcheted onto the achieved size (20,480/18,000 → 15,000/14,000) only together with a structural
    guard: the numbered-rule roster pinned on both the template and the render, a negative control
    proving it bites, and a check refusing any terminal-home rule compressed into a bare
    cross-reference. **The observation outlived the instrument.** The fence was deleted outright in
    2026-07-29 (budget-fence-removal D1/D2) once it became clear a budget alone was not merely
    insufficient but actively harmful — it made an author fund a correct addition by cutting correct
    text. The structural guards named here stayed then and are gone now too; `rule_index_parity.rs`
    and `agents_block_render_parity.rs` hold the marked rules and the two copies of the sheet.
- **2026-07-26 — the operating block's `## Critical rules` shrank 16 → 14, in judgement form
  (judgement-rules D1-D4)**, without touching this concept's own pinned wording: the fan-out rule
  (old 13, new 12) dropped its `>3 files` numeric proxy in favor of "digest, not verbatim" (D2), and
  the `## Red flags — stop and re-route` section was deleted from the standing sheet (D4) — the
  router's own four router-only red flags are unaffected. packages/bee/tests/test_misc.mjs (retired with the Node runtime, 2026-08-02)'s
  mutation harness moved in lockstep: `assertFanOutAnchors` now checks the compressed rule-12 anchor
  set, and the reshaped rule-15-pointer census (the unnumbered line under rule 14) keeps running
  `assertOrderedWaitContract` against `routing-and-contracts.md` plus the `bee-swarming` copies.

- **2026-08-04 — the boundary gained a third axis (block-lean): enforced-rule signposting (R9).**
  The boundary's first axis was router-vs-operating-block (this document's origin: what the router
  may drop because the block carries it); prompt-diet added one-rule-one-home across the skills
  (`doctrine-layer/prompt-writing-standard.md`); block-lean adds *enforcement* as a reason a rule
  may leave always-loaded prose. Where a hook deterministically denies the prohibited action and
  the deny message itself names the remedy, the operating block keeps only a one-line signpost to
  the sanctioned path — the tier-transport, guardrail, and reservation-etiquette paragraphs took
  this shape, and the block fell 184 → 174 lines (~8.6 KB), a saving paid back on every session of
  every governed project. The classification was possible only because guard-hardening's audit
  produced the enforcement map — which rule has a deterministic backstop and which is semantic-only
  (`doctrine-layer/unenforced-obedience.md`); full text stays for semantic every-turn rules (L1b)
  and for every canonical-home sentence other documents cite (L1c), per block-lean L1a-L1d
  (`docs/history/block-lean/CONTEXT.md`). One honest caveat: the two wording guards this document
  names as enforcing every-turn reachability and pinned strings (packages/bee/tests/test_misc.mjs (retired with the Node runtime, 2026-08-02),
  scripts/tests/test_gate_bypass_doctrine.mjs (retired with the Node runtime, 2026-08-02), listed under Pointers) have been dead since the R6
  cutover — both trees were deleted and the instruction-layer suites were never re-pointed
  (`plans/cutover-readiness.md` records the gap) — so the L1d not-every-turn classification was
  applied manually and recorded in the block-lean CONTEXT rather than checked by automation.
- Only the waggledance project has a supervisor board, and it keeps every row; bee has no filter that cuts the board down to one project (`own-project-leader` D4, which supersedes board-own-project D1). Rejected: keeping the board filter for a supervisor in another project, because `resolve_role` now gives that project the leader role, so no such board reaches the filter.

## AGENTS.md rule homes

Discipline rules are homed in `packages/bee/LEADER.md` or a file under `packages/bee/playbooks/`, and have no YAML frontmatter. Each row names the file that carries its marker, and the thin `packages/bee/AGENTS.block.md` carries none. Their `applied_at` records are tracked here:

- `agents-proof-at-cap` (packages/bee/LEADER.md § Prove, then say so):
  spoken: run the proof your change type needs, then record it on the cap as command, result, and why that scope — bee close runs no tests
  - applied_at:
    - `docs/knowledge/areas/doctrine-layer/lane-and-working-discipline.md`
    - `docs/knowledge/areas/workflow-state/cells-completion-judge-and-archive.md`
    - `skills/bee-hive/references/gates-and-delegation.md`
    - `skills/bee-planning/SKILL.md`
    - `skills/bee-planning/references/cells.md`
    - `skills/bee-shaping/references/mini-brief-template.md`
    - `skills/bee-shaping/references/implement-plan-template.md`
    - `skills/bee-swarming/references/swarming-reference.md`
- `agents-never-build-on-red` (packages/bee/LEADER.md § Prove, then say so):
  spoken: never build on a red base — the red is the work now: fix it first, then carry on
  - applied_at:
    - `docs/knowledge/areas/doctrine-layer/lane-and-working-discipline.md`
    - `docs/knowledge/areas/doctrine-layer/unenforced-obedience.md`
    - `skills/bee-hive/SKILL.md`
    - `skills/bee-hive/references/gates-and-delegation.md`
    - `skills/bee-swarming/SKILL.md`
    - `skills/bee-swarming/references/swarming-reference.md`
- `agents-verify-before-agreeing` (packages/bee/LEADER.md § Prove, then say so):
  spoken: open with a triage line, cite each claim about code, behavior or data this session checked with a numbered source listed under the reply (the Stop hook blocks once and has the reply rewritten when sources are missing), and agree only once the key assumption has a citation, cite how-it-works claims from the `docs/knowledge` concept then code file:line and `docs/history` only for why a decision was made (cite-knowledge-first D1) — a pushback states the goal, the code with file:line, then options, because an unchecked agreement ships a wrong premise
  - applied_at:
    - `skills/bee-hive/references/routing-and-contracts.md`
    - `skills/bee-hive/references/scout-and-ticks.md`
- `agents-never-zero-execution-workers` (packages/bee/LEADER.md § Work in parallel, coordinate through the store):
  spoken: hand every code cell, tiny included, to a dispatched implementer and then a separate dispatched tester, one light tester for each feature — nothing runs inline and no code cell certifies itself
  - applied_at:
    - `docs/knowledge/areas/doctrine-layer/helper-classes-and-transports.md`
    - `skills/bee-hive/references/gates-and-delegation.md`
- `agents-capture-line-at-close` (packages/bee/LEADER.md § Capture what settles):
  spoken: write it down the moment it settles, and close every task with a capture line or a plain 'nothing settled' — lanes scale ceremony, never memory
  - applied_at:
    - `skills/bee-capturing/SKILL.md`
    - `skills/bee-hive/SKILL.md`
    - `skills/bee-hive/references/routing-and-contracts.md`
- `agents-feedback-changes-framework` (packages/bee/LEADER.md § Capture what settles):
  spoken: in every host, owner feedback about how agents work is a change request, never a private memory note alone — a fit-every-project correction goes to the beehive leader through waggledance, a this-project one to the project's own `LEADER.md`, and a memory note holds only a pointer with a `Home:` line that the write guard demands (framework-feedback-rule D1; owner-rules-enforced D5, D6)
  - applied_at:
    - `CLAUDE.md`
    - `skills/bee-capturing/SKILL.md`
- `agents-reply-in-owner-language` (packages/bee/LEADER.md § Capture what settles):
  spoken: a chat reply uses the language the owner writes in — code, commands, paths, commits and shipped docs keep the project's own language rules (owner-rules-enforced D4)
  - applied_at:
    - `LEADER.md`
- `agents-other-project-to-its-leader` (packages/bee/playbooks/cross-project.md § Cross-project work):
  spoken: work for another project goes to that project's leader through the waggledance CLI first — `waggledance state <project-id>`, then `waggledance dispatch --project <project-id> --leader --request-id <id>` — and the MCP tools `waggledance_ask_state` and `waggledance_dispatch` (same `request_id`) are the fallback when the CLI is missing, unknown, refused or fails; never read or explore its code here; the write-guard refuses it, and a research read needs the user to add the path to guards.cross_project_allow (cross-project-guard D5; waggledance-cli-first D1, D2, D7, D8); bee never calls a `wg` command (waggledance-cli-first D3). No bee code or doc reads the `waggledance_runs` task field or the `sessions` / `recent_decisions` keys of a project-less state read (waggledance-cli-first D6)
  - applied_at:
    - `docs/config-reference.md`
- `agents-human-session-is-supervisor` (packages/bee/playbooks/supervisor.md § Supervisor session):
  spoken: a session the human opens in the waggledance project is a supervisor session of many projects — the waggledance supervisor session routes every request that writes anything to a project leader through `waggledance dispatch --project <id> --leader`, picks the follow-up, steer-note or new-leader tier from `waggledance state <id>`, reads `waggledance board` at start and after a clear and trusts only it, relays each ask to the human and sends the answer with `waggledance task <corr> reply|redo|accept|allow|deny`, and never edits source, claims cells, runs gates, merges or releases; the supervisor observer of bee herding is a different role (supervisor-session-role D1, D6, D7; own-project-leader D1-D3, D6)
  - applied_at:
    - `packages/bee/AGENTS.block.md`
- `agents-project-supervisor-session` (packages/bee/playbooks/project-supervisor.md § Project supervisor session):
  spoken: the session the human opens in any other project is that project's supervisor when the Paseo daemon is reachable, and a leader when it is not — the supervisor routes every request that writes anything to its own leader through `bee lead dispatch --request-id <corr>`, reads `bee lead board` at start and after a clear and trusts only it, treats a `[bee lead]` note as a signal to read the board and never as a task, relays each ask to the human and sends the answer with `bee lead task <corr> reply|redo|accept|allow|deny`, sends other-project work through `waggledance dispatch`, and never edits source, claims cells, runs gates, merges or releases — a supervisor that never builds keeps the human chat free, and one file with two verb sets breaks the one-procedure rule a small model needs (own-project-supervisor D1-D4)
  - applied_at:
    - `packages/bee/AGENTS.block.md`
- `agents-cli-before-mcp` (packages/bee/playbooks/cli-before-mcp.md § CLI before MCP):
  spoken: reach mcp-gateway (`tools`, `describe`, `call`) and skillstation (`skillstation skill show <id> --json`) through the CLI first, with the MCP tools as fallback when the binary is missing, unknown, refused or fails, never repeat an `outcome_unknown` call through `call_tool`, and use `skill_get` for relative files, non-active status, remote hubs, or subagents with no shell (`skill_resolve` and `skill_feedback` stay on MCP) — the CLI runs the same handler with far less text in context (cli-before-mcp D1, D2, D3)
  - applied_at:
    - `docs/knowledge/areas/onboarding/skillstation-hub-skills-and-aliases.md`
- `agents-context-handoff-65` (packages/bee/playbooks/handoff.md § Handoff):
  spoken: at or past the context mark (default 120000, `handoff_context_tokens`, 0 off), at the next clean stop (a capped cell or a merged worktree), write the handoff record with `bee state handoff write`, probe it once with a cold read, and continue in the same session; never mid-cell, never through waggledance, never tell the user to open a new session; `bee feature start` after a merge opens the next feature in the same session; `[handoff_check]` is a report the leader finishes itself (`own-project-handoff` D2-D4, D6 superseded the waggledance dispatch of the leader handoff) (token-spend-cuts D1 and leader-context-thrift D1 replaced docs/history/context-mark-advisory D1, D3; handoff-flag-doctrine D1; waggledance-cli-first D1, D2, D7)
  - applied_at:
    - `docs/knowledge/areas/onboarding/status-display-vendoring.md`
    - `skills/bee-hive/SKILL.md`
    - `skills/bee-hive/references/go-mode.md`
    - `skills/bee-hive/references/routing-and-contracts.md`
    - `skills/bee-swarming/SKILL.md`
    - `skills/bee-swarming/references/swarming-reference.md`
    - `skills/bee-swarming/references/worker-details.md`
- `agents-gates-never-self-approved` (packages/bee/LEADER.md § Bee workflow):
  spoken: never approve your own gate — gates, decision answers and privacy calls belong to the user
  - applied_at:
    - `skills/bee-herding/README.md`
    - `skills/bee-herding/references/role-dispatch.md`
    - `skills/bee-hive/SKILL.md`
    - `skills/bee-hive/references/gates-and-delegation.md`
- `agents-no-code-comments` (packages/bee/LEADER.md § Care for the session):
  spoken: write no comment in code — the why goes to a docs/knowledge concept or the decision log
  - applied_at:
    - `docs/knowledge/areas/hook-runtime/write-guard-request-shapes.md`
    - `packages/bee/prompts/worker-cell.md`
- `agents-bee-defect-report` (packages/bee/playbooks/bee-defects.md § When bee itself is at fault):
  spoken: when bee itself breaks, file it upstream with bee report issue, tell the human the link, and never patch bee here — a local patch hides the defect
  - applied_at:
    - `docs/knowledge/areas/feedback-digest/bee-report-issues.md`
    - `skills/bee-evolving/SKILL.md`
- `agents-one-commit-per-cell` (packages/bee/LEADER.md § Care for the session):
  spoken: one commit per cell — imperative subject, and the cell id on the last line of the body
  - applied_at:
    - `skills/bee-swarming/references/worker-details.md`
- `agents-review-user-invoked` (packages/bee/LEADER.md § Bee workflow):
  spoken: ask for a review when you want one — it never runs by itself as a step of the flow
  - applied_at:
    - `docs/knowledge/areas/workflow-state/review-sessions.md`
    - `skills/bee-hive/SKILL.md`
    - `skills/bee-hive/references/gates-and-delegation.md`
    - `skills/bee-hive/references/go-mode.md`
    - `skills/bee-hive/references/routing-and-contracts.md`
- `agents-one-next-action` (packages/bee/LEADER.md § Communication):
  spoken: close on exactly one next action — your own next move or the one call only the user can make
  - applied_at:
    - `docs/knowledge/areas/doctrine-layer/the-communication-contract.md`
    - `skills/bee-hive/references/routing-and-contracts.md`
- `agents-hold-handed-out-work` (packages/bee/LEADER.md § Communication):
  spoken: when the `waggledance` CLI is on PATH and a turn ends while work you handed out still runs — a dispatched worker, a background job or a waggledance run — run `waggledance hold --why "<what it waits for>"` first; when that work reports, mail the result with `waggledance mail send` or run `waggledance hold --release` (leader-waggledance-hold D1, D2, D3; decision 33348f86)
  - applied_at:
- `agents-worktree-first` (packages/bee/LEADER.md § Bee workflow):
  spoken: start code-touching feature work in its own worktree; main takes integration, release and a solo tiny fix — sessions never write over each other
  - applied_at:
    - `docs/knowledge/areas/workflow-state/worktree-isolation.md`
    - `docs/knowledge/areas/worktree-parallelism/routing-and-visibility.md`
    - `skills/bee-hive/SKILL.md`
    - `skills/bee-hive/references/routing-and-contracts.md`
    - `skills/bee-hive/references/scout-and-ticks.md`
    - `skills/bee-planning/SKILL.md`
    - `skills/bee-swarming/SKILL.md`
- `agents-name-applied-principles` (packages/bee/LEADER.md § Judgment and deviation):
  spoken: name each principle you applied and the decision it changed — or say plainly it changed nothing
  - applied_at:
- `agents-knowledge-before-code` (packages/bee/LEADER.md § Trigger index):
  spoken: search the knowledge store before your first code read of a turn, and the same search comes first when a turn answers how something works, before `docs/history` is opened for it (cite-knowledge-first D2), because a search answers in milliseconds what a code hunt answers in dozens of tool calls
  - applied_at:
    - `docs/knowledge/areas/hook-runtime/advisories-and-turn-control.md`

The list is kept by hand because `packages/bee/LEADER.md` and the playbooks
carry no frontmatter. A `bee.applied_at` key on this concept would not serve:
`applied_at_unlinked` resolves a target against the rules this concept's own
body homes, and these rules are homed in those files, not here.

## Principle homes

Craft principles stay homed in the `expertise/` guides and ship as thin
`bee-principle-<slug>` skills on top (expertise-principles D1). `bee orient`
names the candidates for a task from its route class, so this index is read on
the way in, never always-loaded (expertise-principles D2). Which route the leader loads, and when a session
prints no route at all, is owned by [per-task route, tester pairing and proof floors](per-task-route-tester-pairing-and-proof-floors.md). Rows use the same
grammar as the section above: `spoken:`, `classes:`, and an optional `signals:`
line all sit ABOVE `applied_at:`, because the indented block after `applied_at:`
is read as paths. `signals:` is optional: a comma list of tokens, each matching the route lane, a route flag
(both case-insensitive), the token `role:<role>` of a cell or, as a glob, a touched file. Rows of the class rank in
this order: a row with a matching `role:` signal first, then the number of signal matches, then fewer classes, then
file order. `bee orient`, the session preamble and the worker prompt share
that one ranking; only the worker prompt knows the cell, so only it passes files and role (pstack-guide-gaps D4, D5).
`principles_cap` (repo config key, default 7, a value below 1 falls back to 7) cuts differently on the two sides. In
`bee orient` and the preamble it is the number of rows printed, and the rest print as one extra line of slugs, still
applicable by name. In the worker prompt it is the number of principles given as full text, and every other principle
of the class has its own line (the block is described under Pointers, `prepare.rs`). `bee-principle-explain-the-number` and its benchmark checklist in `expertise/performance.md` § Measuring without lying to yourself come from pstack-guide-gaps D3.
A cap or finish refuses a `principles_used` entry whose slug is no row here or whose changed part is empty; a
known slug outside the routed list is accepted. It gets `off_route: true` unless the leader chose it in the `skills`
field of the cell (same file, D5).

Two rules complete the layer. The reply must name each principle it applied
and the decision that principle changed, or say plainly that it changed
nothing — the `agents-name-applied-principles` rule above, widening the
invocation law to router-selected principles (expertise-principles D3). And
the set is the CRAFT half only: `thinking`, `planning`, `architecture`,
`decisions`, `tests`, `review`, `documentation`, `knowledge`, `debugging`,
`merges`. The six domain guides — `data`, `apis`, `security`, `operations`,
`performance`, `frontend` — carry no principles yet
(expertise-principles D4).

The skills are named `bee-principle-*`, not `principle-*`, and the prefix is
load-bearing: both distribution pipes discover skill directories by that
literal prefix (`devtools/skill_trees.rs`, `onboard/render.rs`), and the same
prefix is the host-repo skill DELETION domain (`onboard/skills.rs`). A
principle outside the namespace passes every source-side check and ships to no
host repo at all — which is why the parity fence also reads the rendered
plugin trees, not just `skills/`.

Where the Claude runtime fetches a principle body from is a config choice, not part of this index: see Business Rules in `docs/knowledge/areas/onboarding/skillstation-hub-skills-and-aliases.md` (skillstation-principles D1, D5).

- `bee-principle-red-before-green` (expertise/tests.md § Red before green):
  spoken: watch a check fail for the reported reason before you fix the bug, an existing command or journey is enough — a check that never failed proves nothing
  classes: feature, bugfix, refactor
  signals: packages/**, *.rs, small, standard, role:test
  - applied_at:
    - `skills/bee-principle-red-before-green/SKILL.md`

- `bee-principle-chestertons-fence` (expertise/thinking.md § Chesterton's Fence):
  spoken: find out why it was put there before you take it down — "I don't see why this is here" is the argument for investigating, never for removing
  classes: refactor, bugfix, feature
  signals: packages/**, .bee/**, standard, high-risk
  - applied_at:
    - `skills/bee-principle-chestertons-fence/SKILL.md`

- `bee-principle-smallest-honest-shape` (expertise/planning.md § The smallest honest shape):
  spoken: size the work from what it endangers, not from how the request sounds — the smallest shape that is still honest, then escalate on evidence
  classes: feature, refactor, research, spike
  signals: tiny, small, spike, docs
  - applied_at:
    - `skills/bee-principle-smallest-honest-shape/SKILL.md`

- `bee-principle-split-never-shrink` (expertise/planning.md § Scope integrity: split, never shrink):
  spoken: work that will not fit gets split into slices or renegotiated with its owner — never quietly delivered smaller than what was agreed
  classes: feature, refactor, release
  signals: standard, high-risk, multi-domain
  - applied_at:
    - `skills/bee-principle-split-never-shrink/SKILL.md`

- `bee-principle-the-deletion-test` (expertise/architecture.md § The Deletion Test):
  spoken: delete the module in your head and inline it at every call site — if the complexity vanishes it was a pass-through, if it reappears N times it earned its keep
  classes: refactor, feature
  signals: packages/**, *.rs, small, standard
  - applied_at:
    - `skills/bee-principle-the-deletion-test/SKILL.md`

- `bee-principle-single-source-of-truth` (expertise/architecture.md § Single Source of Truth):
  spoken: every fact gets one authoritative home and everything else derives from it — when copies already disagree, elect the owner instead of syncing them
  classes: feature, refactor, docs
  signals: packages/**, docs/**, skills/**, standard
  - applied_at:
    - `skills/bee-principle-single-source-of-truth/SKILL.md`

- `bee-principle-record-at-the-moment-of-settlement` (expertise/decisions.md § Record at the moment of settlement):
  spoken: write the record when the decision lands — "okay, so we'll do X" is the trigger, and a cleanup pass at the end reconstructs from memory and loses the boundaries
  classes: feature, research, docs
  signals: docs/**, .bee/**, spike, standard
  - applied_at:
    - `skills/bee-principle-record-at-the-moment-of-settlement/SKILL.md`

- `bee-principle-test-behavior-not-structure` (expertise/tests.md § Test behavior, not structure):
  spoken: assert what the code observably does, never its choreography — a refactor that preserves behavior must not turn the suite red
  classes: feature, bugfix, refactor
  signals: packages/**, *.rs, small, standard, role:test
  - applied_at:
    - `skills/bee-principle-test-behavior-not-structure/SKILL.md`

- `bee-principle-verify-before-reporting` (expertise/review.md § Verify before reporting):
  spoken: reproduce or trace a suspected defect before you file it, and record the suspicions that failed verification instead of dropping them silently — a wrong finding buries real ones
  classes: feature, bugfix, refactor, docs, release, perf
  signals: packages/**, skills/**, high-risk, audit-security
  - applied_at:
    - `skills/bee-principle-verify-before-reporting/SKILL.md`

- `bee-principle-the-rebuild-test` (expertise/documentation.md § The rebuild test):
  spoken: a spec is good when a stranger could rebuild the behavior on a different stack from it alone — every question they would have to ask you is a hole
  classes: docs
  signals: docs/**, skills/**, *.md
  - applied_at:
    - `skills/bee-principle-the-rebuild-test/SKILL.md`

- `bee-principle-one-fact-one-home` (expertise/knowledge.md § One fact, one home):
  spoken: read what the base already holds before writing, then extend the existing entry instead of filing a near-duplicate beside it — each copy must be kept true
  classes: docs, feature, refactor
  signals: docs/**, skills/**, *.md
  - applied_at:
    - `skills/bee-principle-one-fact-one-home/SKILL.md`

- `bee-principle-reproduce-first` (expertise/debugging.md § Reproduce first):
  spoken: get the failure happening on demand — exact command, exact input, exact wrong output — before you read the implementation, and let that repro be the finish line too
  classes: bugfix
  signals: packages/**, *.rs, small, standard
  - applied_at:
    - `skills/bee-principle-reproduce-first/SKILL.md`

- `bee-principle-crash-site-versus-fault-site` (expertise/debugging.md § Crash site versus fault site):
  spoken: the crash is where the bad state was detected, not where it was created — trace the value back to its origin and fix it there, never with a check at the crash site
  classes: bugfix
  signals: packages/**, *.rs, small, standard
  - applied_at:
    - `skills/bee-principle-crash-site-versus-fault-site/SKILL.md`

- `bee-principle-never-invent-behavior-neither-side-has` (expertise/merges.md § Never invent behavior neither side has):
  spoken: a conflict with no clean answer is not yours to design — never ship a compromise neither side contains; pick one and record it as a named guess, or escalate to whoever owns the tradeoff
  classes: refactor, feature, release
  signals: packages/**, skills/**, high-risk, multi-domain
  - applied_at:
    - `skills/bee-principle-never-invent-behavior-neither-side-has/SKILL.md`

- `bee-principle-attack-the-premise` (expertise/debugging.md § Attack the premise):
  spoken: when a second fix fails the same check, stop patching — write the premise both fixes share in one sentence, remove the wrong assignment, then fix
  classes: bugfix, feature, refactor
  signals: packages/**, *.rs, standard, high-risk
  - applied_at:
    - `skills/bee-principle-attack-the-premise/SKILL.md`

- `bee-principle-build-the-lever` (expertise/planning.md § Build the lever):
  spoken: repeated work that is not obvious at a glance gets a tool — do one unit by hand, make the tool match it, then run it on the rest
  classes: feature, refactor
  signals: packages/**, skills/**, standard
  - applied_at:
    - `skills/bee-principle-build-the-lever/SKILL.md`

- `bee-principle-lock-the-contract` (expertise/planning.md § Lock the contract):
  spoken: a cell's action names the outcome and the contract it must keep — inputs, outputs, persisted state, error shape, the proving tests — and leaves the implementation to the worker
  classes: feature, refactor, perf
  signals: packages/**, standard, high-risk
  - applied_at:
    - `skills/bee-principle-lock-the-contract/SKILL.md`

- `bee-principle-split-on-a-real-dependency` (expertise/planning.md § Split only on a real dependency):
  spoken: a phase, slice or expand-migrate-contract needs a real dependency — skip it and go straight to the final state: what breaks? Nothing breaks, it is not a phase
  classes: feature, refactor, perf
  signals: standard, high-risk, packages/**
  - applied_at:
    - `skills/bee-principle-split-on-a-real-dependency/SKILL.md`

The six rows from encode-lessons-in-structure to separate-before-serializing-shared-state
port pstack Slice 3 (pstack-principles D1, D2, D3: skill shape, homes, classes).

- `bee-principle-encode-lessons-in-structure` (expertise/knowledge.md § Encode lessons in structure):
  spoken: a lesson seen twice becomes structure, strongest first — a code change that makes the mistake impossible, then a check, then prose only when it needs judgment; once the structure exists, the prose copy goes
  classes: docs, bugfix
  signals: packages/**, skills/**, docs/**, *.md
  - applied_at:
    - `skills/bee-principle-encode-lessons-in-structure/SKILL.md`

- `bee-principle-subtract-before-you-add` (expertise/planning.md § Subtract before you add):
  spoken: put the removal step before the construction step, cut to the minimum before polishing, and build for use you have seen — no guard or stub the contract does not ask for
  classes: refactor
  signals: packages/**, *.rs, small, standard
  - applied_at:
    - `skills/bee-principle-subtract-before-you-add/SKILL.md`

- `bee-principle-migrate-callers-then-delete` (expertise/architecture.md § Migrate Callers, Then Delete):
  spoken: a new internal API ships with every caller moved and the old API deleted in the same change — no compatibility shim unless someone outside the change depends on it
  classes: refactor
  signals: packages/**, *.rs, standard, high-risk
  - applied_at:
    - `skills/bee-principle-migrate-callers-then-delete/SKILL.md`

- `bee-principle-boundary-discipline` (expertise/architecture.md § Explicit Boundaries and Contracts):
  spoken: parse and validate input once where it enters, trust typed data inside, keep decisions in pure functions the thin shell calls, and never leak the boundary's private types
  classes: feature, refactor
  signals: packages/**, *.rs, auth, external-systems, high-risk
  - applied_at:
    - `skills/bee-principle-boundary-discipline/SKILL.md`

- `bee-principle-make-illegal-states-unrepresentable` (expertise/architecture.md § Make Illegal States Unrepresentable):
  spoken: give each meaning its own type, validate once at creation, parse outside data at the edge and match every variant — so the wrong value fails to compile
  classes: feature, refactor
  signals: packages/**, *.rs, *.tla, high-risk
  - applied_at:
    - `skills/bee-principle-make-illegal-states-unrepresentable/SKILL.md`

- `bee-principle-separate-before-serializing-shared-state` (expertise/architecture.md § One Writer for Shared State):
  spoken: remove the sharing first — each actor its own file, key or record, merged at read time — and enforce one writer only when one shared target is a real invariant
  classes: feature, perf
  signals: packages/bee-rs/**/herding/**, .bee/**, *.tla, high-risk
  - applied_at:
    - `skills/bee-principle-separate-before-serializing-shared-state/SKILL.md`

The three rows from foundational-thinking to outcome-oriented-execution port
pstack Slice 4 (pstack-playbook-port D5, cell ppb-26): classes follow each
pstack "when it applies" line.

<!-- bee:not-a-deferral: a record or description of work already done, never a promise to act -->
- `bee-principle-foundational-thinking` (expertise/architecture.md § Foundational Thinking: Data Structures First):
  spoken: settle the data shape before the logic — define the core types, trace every access pattern against them, isolate state two actors would share, and lay the groundwork every later phase uses first — a late data-structure change is a rewrite, an early one is a one-line diff
  classes: feature, refactor
  signals: packages/**, *.rs, standard, high-risk
  - applied_at:
    - `skills/bee-principle-foundational-thinking/SKILL.md`
<!-- /bee:not-a-deferral -->

<!-- bee:not-a-deferral: a record or description of work already done, never a promise to act -->
- `bee-principle-redesign-from-first-principles` (expertise/architecture.md § Redesign From First Principles):
  spoken: when a new requirement lands on an existing design, do not bolt it on — read every affected file, ask what you would build from scratch with it, and carry the change through every reference — a bolt-on is paid for at every later change
  classes: feature, refactor
  signals: packages/**, *.rs, standard, high-risk
  - applied_at:
    - `skills/bee-principle-redesign-from-first-principles/SKILL.md`
<!-- /bee:not-a-deferral -->

- `bee-principle-outcome-oriented-execution` (expertise/planning.md § Outcome-oriented execution):
  spoken: for a planned rewrite or migration, converge on the verified end state — declare where breakage is allowed and which step restores green, keep focused checks on what you touch, and run the full verification before done — a smooth middle is paid for in shims that outlive it
  classes: refactor, feature
  signals: packages/**, standard, high-risk
  - applied_at:
    - `skills/bee-principle-outcome-oriented-execution/SKILL.md`

The three rows from laziness-protocol to model-the-domain continue pstack
Slice 4 (pstack-playbook-port D5, cell ppb-27): classes follow each pstack
"when it applies" line.

- `bee-principle-laziness-protocol` (expertise/architecture.md § Laziness Protocol):
  spoken: lean toward deletion and the smallest change that solves it — look for removals before additions, keep the call hierarchy flat, make each decision once, and question any signal you are asked to thread through layers — a human maintainer's fatigue is the test
  classes: refactor, feature, bugfix
  signals: packages/**, *.rs, tiny, small
  - applied_at:
    - `skills/bee-principle-laziness-protocol/SKILL.md`

- `bee-principle-minimize-reader-load` (expertise/review.md § Reader load):
  spoken: count the layers between a question and its answer and the hidden state a reader must hold — collapse a wrapper with one caller, shrink mutable scope, and name the invariant once at the boundary — a new reader should say where X comes from in thirty seconds
  classes: refactor, feature
  signals: packages/**, *.rs, small, standard
  - applied_at:
    - `skills/bee-principle-minimize-reader-load/SKILL.md`

- `bee-principle-model-the-domain` (expertise/architecture.md § Model the Domain):
  spoken: encode the domain in a structure, not in scattered conditionals — a state machine, a typed object, a tagged union or a lookup table — so invalid states have no spelling and the branches go; a second boolean that must track the first is the tell
  classes: feature, refactor
  signals: packages/**, *.rs, *.tla, standard
  - applied_at:
    - `skills/bee-principle-model-the-domain/SKILL.md`

The three rows from prove-it-works to make-operations-idempotent continue pstack
Slice 4 (pstack-playbook-port D5, cell ppb-28): classes follow each pstack
"when it applies" line.

- `bee-principle-prove-it-works` (expertise/tests.md § Prove it works):
  spoken: before you call a task done, check the real artifact — run the feature, read the actual value, inspect the diff — never a proxy, a self-report or "it compiles"; when a check fails, suspect how you observed before you suspect the system
  classes: feature, bugfix, refactor, perf, release, docs
  signals: packages/**, skills/**, small, standard, role:test
  - applied_at:
    - `skills/bee-principle-prove-it-works/SKILL.md`

- `bee-principle-sequence-verifiable-units` (expertise/planning.md § Sequence work into verifiable units):
  spoken: cut a sweep or migration into small units that each end in a checkable state, verify each before the next, and order commits so the sequence proves itself — the failing test first, the fix on top
  classes: refactor, feature, bugfix
  signals: packages/**, standard, high-risk
  - applied_at:
    - `skills/bee-principle-sequence-verifiable-units/SKILL.md`

- `bee-principle-make-operations-idempotent` (expertise/operations.md § Make operations idempotent):
  spoken: make every command, lifecycle step and loop converge on the same end state however many times it runs or wherever a crashed run stopped — run it twice, then crash it at every point
  classes: feature, refactor, release
  signals: packages/bee-rs/**/herding/**, *.tla, high-risk
  - applied_at:
    - `skills/bee-principle-make-operations-idempotent/SKILL.md`

The four rows from guard-the-context-window to experience-first continue pstack
Slice 4 (pstack-playbook-port D5, cell ppb-29): classes follow each pstack
"when it applies" line.

- `bee-principle-guard-the-context-window` (expertise/thinking.md § Guard the Context Window):
  spoken: keep bulk out of the main thread — route large outputs and multi-file hunts to a read-only gather, read by relevance, cap the files per unit, and read the artifact itself when the exact bytes decide the answer
  classes: research, refactor, feature
  signals: docs/**, packages/**, spike, multi-domain
  - applied_at:
    - `skills/bee-principle-guard-the-context-window/SKILL.md`

- `bee-principle-never-block-on-the-human` (expertise/decisions.md § Never block on the human):
  spoken: on reversible work, do it, show it and say why instead of asking — one short yes/no question only for genuine ambiguity, and confirmation stays for irreversible actions, product direction and locked decisions
  classes: feature, bugfix, refactor, perf, spike, docs
  signals: tiny, small, standard, docs
  - applied_at:
    - `skills/bee-principle-never-block-on-the-human/SKILL.md`

- `bee-principle-exhaust-the-design-space` (expertise/thinking.md § Exhaust the Design Space):
  spoken: when a novel interaction or architectural choice has no precedent, compare two or three candidates of different shapes side by side before you commit — a second flavor of the first shape does not count
  classes: feature, spike
  signals: spike, standard, high-risk
  - applied_at:
    - `skills/bee-principle-exhaust-the-design-space/SKILL.md`

- `bee-principle-experience-first` (expertise/thinking.md § Experience First):
  spoken: where implementation convenience and user delight conflict, choose delight — every feature earns its place, fewer polished beats more rough, and the user includes whoever imports or maintains the code
  classes: feature, spike
  signals: skills/**, packages/**, spike, standard
  - applied_at:
    - `skills/bee-principle-experience-first/SKILL.md`

- `bee-principle-explain-the-number` (expertise/performance.md § Measuring without lying to yourself):
  spoken: state the decision threshold and noise floor before running, name the measured limiter and rule out what else the number could measure — keep run count, spread and limiter with every figure
  classes: perf, research, feature, bugfix, release
  signals: packages/bee-rs/**/perf*, *bench*, standard
  - applied_at:
    - `skills/bee-principle-explain-the-number/SKILL.md`

## Open Gaps

- **The realised saving is smaller than first projected.** The router fell 18.7%, about 1,675 tokens
  per cold entry, against an early estimate near 5,000. The estimate counted duplication that
  inspection showed was either genuinely needed or pinned. Going further would mean cutting
  route-critical prose or touching pinned wording.
- **No check measures the *router's* size.** Nothing prevents it from growing back. The operating
  block's own version of this gap closed on 2026-07-28 (see Edge Cases Settled): a size budget is a
  workable instrument, but only paired with a structural guard, because a budget on its own rewards
  deleting a rule exactly as much as deleting a restatement. Whether the router deserves the same
  pairing is still undecided; the threshold-widening worry is unchanged, and is why the budget
  constant carries its reasoning inline — widening it is meant to be a visible act.
- **Triage's effect is unmeasured.** No instrumentation records how often a session takes the early
  exit versus falling through, so the saving is modelled rather than observed.

## Pointers (implementation)

- `skills/bee-hive/SKILL.md` — the router; `## Route` picks Main or Discovery flow only.
- `skills/bee-planning/SKILL.md` `## Route` — the risk-flag count and the lane table (`docs`, `tiny`,
  `small`, `standard`, `high-risk`, `spike`).
- `skills/bee-hive/references/scout-and-ticks.md` — "uncertainty resolves upward" (:61) and the
  evidence checkpoint that demotes a lane only downward along the triage ladder (:82).
- `AGENTS.md` — the operating block; its critical rules are what R4 is checked against.
- `packages/bee/AGENTS.block.md` — the thin block every agent loads, rendered into `AGENTS.md` (thin-worker-boot D2). It holds only what the text evaluation kept and what a test pins
  (agent-text-ablation D5, `docs/history/agent-text-ablation/prereg-removal.md`): the longer block gave no gain of two points. The
  "Done means done" and rg/fd lines of owner-rules-enforced D7 left it by that rule, so do not add them back without a new measure.
  `packages/bee/LEADER.md` and `packages/bee/playbooks/*.md` hold the leader doctrine and every rule marker;
  onboarding vendors them to `.bee/LEADER.md` and `.bee/playbooks/` (`onboard/plan.rs`, `onboard/apply.rs`),
  and `verbs/knowledge/check.rs` resolves `(rule: id)` references against them.
  `packages/bee/playbooks/leader-detail.md` holds only what `LEADER.md` does not say, under the heading of the block it extends
  (agent-text-ablation D5). Do not copy a `LEADER.md` sentence into it.
  `packages/bee-rs/crates/bee/tests/agent_context_surface/mod.rs` turns that copy and a dead section pointer red, because only a reader could see them before;
  it reads the sources in `packages/bee/`, not the vendored copies, and it has no size limit on purpose.
  The same file turns a quoted citation of `AGENTS.md` red when the root file lacks the name (cell ata-7). It sees only quoted names:
  a bare `(AGENTS.md)` beside a removed rule passes, so grep for those by hand when a root rule leaves.
- `skills/bee-hive/references/routing-and-contracts.md` — where deferred detail lands.
- scripts/tests/test_gate_bypass_doctrine.mjs (retired with the Node runtime, 2026-08-02), packages/bee/tests/test_misc.mjs (retired with the Node runtime, 2026-08-02) — the
  suites enforcing the pinned wording.
- `packages/bee-rs/crates/bee/tests/pointer_integrity.rs` (formerly scripts/tests/test_skill_pointers.mjs) — the gate required by R8.
- `packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs` — `cell_principles` builds the one typed block of a cell (principles-full-text
  D1, D2, D3, D5); the prompt and the prepare record both read that value, so they cannot disagree. Read when a worker prompt holds
  no full principle text: the cell chose none, and it is in the `summary` arm or its feature has no recorded route class (arm `none`
  when the block has no principle at all). The block gives the chosen skills in full, never cut, then the ranked principles; each
  principle not in full has one line that says when it applies, so the worker can tell when to open it, because the texts of a
  class are too large to send whole. The `summary` arm is the control: one line for each ranked principle and every chosen skill
  in full, so no cell loses its principles. Its share is half, chosen by the owner to reach the sample sooner; at 30 closed cells
  in each arm the leader reports and the owner decides whether the control arm ends (D5, store `ae9a0b13`). The arm hashes
  `principles:<id>`, with a `role: test` cell hashing its first dependency's id, so an implementer and its tester share an arm; the
  Learned context holdout keeps its own key. The config key kept its old name, `principles_holdout_percent`.
- `packages/bee-rs/crates/bee/src/verbs/skillstation_group.rs` — Read when: a chosen skill is "not in this prompt", or an edited hub
  skill does not reach a long-running process. A hub link in `.claude/skills` is not a text and is skipped; the hub read has a time
  limit, and its answer is kept for the life of the process because prepare builds each dispatch twice.
- `packages/bee-rs/crates/bee/src/verbs/principle_group.rs` — Read when: a principle load is missing from the report. The load row
  goes to the control root's dispatch log, also from a linked worktree, and a failed write is silent on purpose, so the worker
  still gets the text. Its registry entry marks no field `required`: the CLI-shape guard reads only flags, so a required
  `id` made the guard refuse `bee principle show <id>`, the line the worker prompt prints. The command itself refuses a
  call with no id.
- the removed `worker_skills_block.rs` — Read when: a set `principles_cap` has no effect on a worker prompt.
  The two principle keys are read from different checkouts: `principles_holdout_percent` from the control root, `principles_cap` from
  the checkout the worker works in. A cap that only the control root has, such as one in its git-ignored local overlay, does not reach
  a cell whose feature has a linked worktree (seen in pft-6, 2026-12-25; no test pins it, because no decision asks for it). The removed test covered the principle keys; no automatic check covers them now.
- `packages/bee/playbooks/supervisor.md` — Read when: a supervisor session loads more than its role bullet and its playbook. The
  playbook is the one complete source for the supervisor role: five numbered parts, one worked example each, written for a small
  model (supervisor-small-model D1/D2). The SessionStart preamble sends a supervisor session to it
  (`packages/bee-rs/crates/bee/src/hooks/session_preamble/supervisor.rs`); `AGENTS.block.md` carries no roles bullet.
- `.bee/verify/supervisor-haiku/run.sh` — Read when: the user asks for a live check that a small model follows the supervisor playbook. A playbook edit does not owe it.
  The harness runs `claude -p --model haiku` in an empty git sandbox that holds only the playbook, with a fake `waggledance` first
  on PATH that logs each call (D10). It checks the call order and the task file, not the reply prose. It calls a paid model, so
  it is a live proof, never part of `cargo test`. Rejected: a mock of the model, because it proves nothing about what Haiku reads.
  The live run found two places a small model guessed: a template line that said "contract text below" made Haiku copy the label and the quotes, and a reply that left the ask on the board had no stated next step. The playbook now shows the contracts as plain blocks and says to report a still-shown ask without resending. Keep a template slot pointing at a block, never at a labelled quote.
