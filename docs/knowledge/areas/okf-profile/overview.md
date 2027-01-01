---
type: bee.area
title: "Bee OKF Profile — purpose, entry points, and actors"
description: "Why bee closes OKF v0.1's deliberate permissiveness with a profile of its own, which verbs enter it, who is bound by it, and what it does not yet answer."
timestamp: 2026-12-26
bee:
  id: okf-profile-overview
  lifecycle: active
  areas: [okf-profile]
  decisions: [D2, D10, D13, D15, D20, D21, D23, D24, D27, D29, D30, D34, D37, D38]
  sources: ["okf-foundation cell okf-1 (knowledge.mjs core — emitter-first frontmatter codec, concept model, two-level check verb; trace in `.bee/cells/`, report `docs/history/okf-foundation/reports/`, 2026-07-22)", "okf-foundation cell okf-2 (bundle skeleton + this spec, 2026-07-22)", CONTEXT.md `docs/history/okf-foundation/CONTEXT.md`, "okf-switchover-f3 cell f3-5 (G6 — this spec migrated into the bundle it describes; trace in `.bee/cells/`, 2026-07-22)", "docs/specs/okf-profile.md#P4", "docs/specs/okf-profile.md#P6", "docs/specs/okf-profile.md#P7", "knowledge-show-new cell ksn-1 (`bee knowledge show` and `bee knowledge new` verbs; trace .bee/cells/archive/knowledge-show-new/ksn-1.json, capped 2026-09-06)"]
  authoritative_for: "okf-profile: purpose, entry points, and actors"
  owns.code: [packages/bee-rs/crates/bee/src/verbs/knowledge/*]
  owns.skills: []
  owns.tests: [packages/bee-rs/crates/bee/tests/specs_fence.rs, packages/bee-rs/crates/bee/tests/pointer_integrity.rs]
  anchors: [scripts/, skills/bee-knowledge-setup/SKILL.md, skills/bee-knowledge-upkeep/SKILL.md, skills/bee-verify-upkeep/SKILL.md, skills/bee-curating/SKILL.md, packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs, packages/bee-rs/crates/bee/src/verbs/session_learning/verification.rs]
  verified_at: 2026-12-23
  verified_commit: f9511e5d90bc7259ee76db8e5b649414db90502f
---

# Bee OKF Profile (purpose, entry points, and actors)

## Purpose

The Open Knowledge Format (OKF) v0.1 is deliberately permissive: `type` is its only required
field, consumers MUST tolerate unknown types, MUST NOT reject unknown fields, and MUST tolerate
broken links (OKF §5, §8). That permissiveness is right for a spec meant to fit many organizations,
but it gives an agent nothing to check. The **Bee OKF Profile** is the closed layer bee adds on top:
a nine-type vocabulary, a fixed field set with an identity/path direction, authority-uniqueness
rules, and a two-level validator (`bee knowledge check`) that turns "is this bundle in good shape"
into a machine-checkable question instead of a matter of taste.

**The profile is bee's own contract, not a standard.** OKF profiles are an open, unratified
proposal — `https://github.com/GoogleCloudPlatform/knowledge-catalog/issues/212` — not yet
standardized by the spec's maintainers. Nothing in this document binds any bundle outside this
repository; a different OKF consumer is free to define its own profile, or none.

## How this area is split

The split follows what each part of the profile *governs*, not the section heading it was written
under:

- what a concept **is** — the nine types, the frontmatter field rules, the identity/path direction,
  the authority rules and the legacy carry-over map — and how one is authored, with the four
  canonical worked examples and the rebuild bar: `concept-model-and-authoring.md`;
- how a bundle is **graded** — the two-level check, its exact finding codes, the emitter-first
  codec, and the checker's read-only boundary: `conformance-check.md`;
- how curated knowledge is **consumed and proposed** — the budget-aware context manifest, its
  relevance ranking, the promote proposer, and the session preamble that makes the bundle
  load-bearing rather than optional: `context-and-promote.md`;
- how a legacy source is **migrated** into the bundle and what grades that migration — the coverage
  gate, the content-addressed pin, the unparsed report, the fidelity floor and the drift telemetry:
  `migration-and-coverage-gates.md`;
- which kinds of truth live in the bundle and which live in code, how an area concept is anchored to
  files and graded against git, the cap re-confirm step, the host seed, the pull-rate measure, the
  read set, the templates rule, and the decision-link error:
  [freshness-and-document-homes.md](freshness-and-document-homes.md).

## Entry Points & Triggers

- `bee knowledge check [--strict] [--json]` — the profile validator; every `knowledge` verb
  supports `--json` (D13). Walks **only** `docs/knowledge/` and never touches a file outside it
  (D23); a missing or empty bundle passes.
- `bee knowledge index [--check] [--json]` — regenerates every `index.md` inside the bundle from
  concept frontmatter (D21); `--check` re-renders in memory and fails naming any stale file.
- `bee knowledge list [--type T] [--lifecycle L] [--area A] [--json]` — one row per concept (path,
  id, type, lifecycle, title), never file content (D15).
- `bee knowledge context --work <id> --budget <tokens> [--json]` — the budget-aware consumer (D27):
  the curated context for a work item, as an ordered **manifest**, never content (B6, in
  `context-and-promote.md`).
- **The session preamble** — when the active feature has a matching `bee.work-item`
  concept, the preamble names the `context` command and instructs the session to load its manifest
  before touching code (B7, in `context-and-promote.md`). This is the trigger that makes the bundle
  load-bearing rather than optional.
- `.bee/bin/bee test` (the declared `commands.test`) — the test chain `knowledge check` and `knowledge index --check`
  both join (D34); a profile violation fails the chain the same way any other suite does. The
  per-migration coverage gates (D35) left the chain when commit 5c62cad02 removed the migrator with
  the Node runtime.
- `bee knowledge search --text "<symptom>" [--limit N] [--json]` — the mid-flow symptom pull
  (knowledge-search D1-D7): ranked term-hit search over the bundle's patterns and area concepts,
  read-only at any phase from any checkout (B10, in `context-and-promote.md`).
- `bee knowledge bootstrap [--json]` — stands up an empty, well-formed bundle skeleton in a host
  repo that has none, so a fresh project can start capturing into `docs/knowledge/` without
  hand-typing frontmatter (knowledge-usable U9, cell ku-9, 2026-08-10).
- `bee knowledge report [--json]` — recurrence counts for critical patterns grouped by failure
  signature, the measurement feeding the selective `bee.critical` bar (knowledge-usable U8, cell
  ku-8; the bar itself: `critical-bar.md`).
- `bee knowledge promote --work <id> [--json]` — the loop closer (D38): finished work **proposes**
  the knowledge it earned. It reads the work item's concept and the **capped** cell traces of that
  feature from cell traces * (purged from .bee/cells/) (a read of the runtime store — D2 permits reads and forbids
  writes) and prints three proposals: a delivery draft, candidate area spec-sync bullets, and
  candidate pitfall patterns. It writes nothing (B5, in `context-and-promote.md`).
- `bee knowledge show --id <bee.id> [--json]` — reads ONE concept whole: metadata, every `bee.*`
  field, its outbound links, its inbound referrers, then the body. The read companion to `list`,
  which returns rows and never content (behavior: `concept-model-and-authoring.md`).
- `bee knowledge new --type pattern|area --title <t> --summary <s> --area <a> [--tags]
  [--lifecycle] [--file <body.md>] [--json]` — the ONE authoring verb: it derives the id and the
  path from the title, emits canonical frontmatter, and re-renders the indexes. The second write
  path into the bundle after `index`; the checker still writes nothing (B4, D2)
  (behavior and refusals: `concept-model-and-authoring.md`).
- The two skills that own a bundle's life (knowledge-skill-pair D1-D4, D7): `bee-knowledge-setup`
  builds `docs/knowledge/` once from the tree, orientation file at
  `areas/project/overview.md`; `bee-knowledge-upkeep` audits it periodically, at most 5 concepts
  per run, picked by reported-wrong, orphan, suspect-and-loaded, then loaded-never-used (the last
  never makes a run due alone while silent caps outnumber answered ones). The in-flow write stays
  with `bee-capturing`; a loaded concept a cell proves wrong is fixed in that cell's commit, or
  reported with `--knowledge-wrong`. The due table lives in the upkeep skill, its one home.
- Migration authoring (the D20 loop: read a legacy source, split it into concepts, carry its
  frontmatter across per D33, replace it with a pointer stub per D37) is the human/agent trigger
  that populates the bundle the checker then grades. The checker itself performs no writes (D2).

## Scheduled upkeep

Both upkeep skills keep `disable-model-invocation: true`, so nothing starts them
by itself; the slash command is how a run starts (upkeep-due-signal D6). The
owner's periodic waggledance job runs `.bee/bin/bee upkeep due --json` in the
project. Exit 0 means nothing is due. On exit 10, for each item with `due` true,
the job dispatches that item's `invoke` text (`/bee-knowledge-upkeep`) to the project leader as the task:

`waggledance dispatch --project <id> --leader --request-id <id> --task "<invoke>"`

The verb is read-only (upkeep-due-signal D1, D2). A run clears its own signal by ending with a
`knowledge-upkeep` audit row (D3); the reasons that make it due are upkeep-due-signal D4. bee gives
the signal and owns no scheduler.

A release no longer makes knowledge upkeep due (upkeep-release-decoupled D1). The verb
still reports `release_since_last_run`, but under `info` only, so the daemon tick does not
dispatch upkeep after a release. The owner sets the run time. `never_run` and the knowledge
signals still make a run due.

The `curator` item (scheduled-curator D1, D2) differs from the other kinds in one way: it is
opt-in per project through the `curator` block of `.bee/config.json`, and its due test adds a
debt threshold and a cadence window to the audit-row check. Debt inside the window is shown under
`info` and never sets due, so a scheduler that ticks often does not re-dispatch a pass that just
ran. Read the verb's output or the registry entry `upkeep.due` for the reason codes and defaults,
not this page.

Its invoke text is `/bee-curating`, a skill that drains the capture queue, unsettled promote
proposals and orphaned scribing in one bounded pass and ends with a `curator-run` audit row
(scheduled-curator D3). The owner turns a project's curator on with
`.bee/bin/bee config set curator.enabled true`; the block's other keys (`cadence_hours`, `kinds`,
`thresholds`) are optional and default as `docs/config-reference.md` lists, and a missing or bad
value falls back to its default (scheduled-curator D1). The schedule is waggledance's: its daemon
runs `bee upkeep due --json` on every registered project on a fixed tick and dispatches each due
item's invoke to that project's leader, one dispatch per project, kind and window
(scheduled-curator D5). bee still owns no scheduler.

### Verification upkeep (kind verification)

Read when: `bee upkeep due` names `verification`, a run reads nothing new, or you record or check a repair.

The kind is **off by default**. The switch is `verification_upkeep.enabled` in `.bee/config.json`; `docs/config-reference.md` lists the other keys. While it is off, the row of `bee upkeep due` is not present, and a person can still run `bee upkeep verification run --feature <slug>`. No cap, close, merge or hook starts a run or waits for one (risk-based-verification D8). Why it reads as it does is in [session learning](../workflow-state/session-learning.md).

When it is on, it is due for one of three reasons: a confirmed cause that needs code waits, a fixed cause has a comparable job to compare, or a feature has evidence that no run read. Its invoke text is `bee upkeep verification run`, a command and not a skill.

`run` does the first that applies. A confirmed cause that needs code waits: it prints the cause and the repair order, with no model call, and reads nothing new (D9). There is no unread evidence: it makes no model call and writes nothing. Else it reads one feature in one model turn and saves the accepted causes. It also prints a check order for each fixed cause that has a comparable job. A cause whose evidence is only from leader sessions never gets one, because such evidence names no cell; `checked` with a job id still works for it.

A cause has one of three states. `bee upkeep verification status` shows them.

| State | How a cause enters it |
|---|---|
| `confirmed` | A run accepts a claim. It also returns here from `fixed` or `checked` on `checked --held no`, or when a run accepts new evidence that is dated after the repair landed in main. Older evidence only joins the cause. |
| `fixed` | `bee upkeep verification fixed --cause <id> --commit <sha>`. The commit must touch the source file of the cause. It need not be in main yet. |
| `checked` | `bee upkeep verification checked --cause <id> --job <job> --held yes\|no --note <text>` with `yes`. The repair must be in main, and the job must belong to this repository, have started after the repair landed and have ended. |

bee does not test a repair. `checked` records the judgment of the caller, and bee does not require the job to be one that a check order named.

When something fails:

- The model turn cannot start or gives no valid reply: the command fails, no read mark moves, and a `started` and a `failed` run row stay. A later run reads the same evidence.
- The run is stopped during the model turn: only the `started` row stays, and no read mark moves.
- A claim fails its check: it is counted as refused and dropped. The read marks still move, so a later run does not read that evidence again.
- Another run saved first: this run saves nothing. The lock is not held during the model call, so two runs can both pay for one.
- The state file is not valid: the verbs refuse and leave it as it is. `bee upkeep due` prints a warning and does not report the kind as due.

The state is the file `state.json` in the `verification-upkeep` folder of the bee logs. The prompt of each model turn, with its packet, stays beside it. A run writes nothing to the backlog, a queue, `docs/knowledge/` or a prompt, and it dispatches no repair.

## Actors & Access

- **The migrator** (a scripted, non-shipped tool, D24; removed with the Node runtime in commit
  5c62cad02) — authored new concepts under `areas/<area>/`, carried frontmatter values across per
  D33, wrote the coverage report (D35), and replaced the legacy source with a pointer stub carrying the anchor map (D37, D20).
- **`bee knowledge check`** — grades the bundle; never writes; the sole enforcement surface for
  this profile today.
- **`bee knowledge promote`** — reads the bundle and the capped cell traces; proposes the delivery
  draft, the area bullets and the pitfall candidates a finished work item earned; writes nothing.
  The **human or agent who accepts a proposal** is the actor that turns it into a concept — the
  profile deliberately keeps that step outside the tool (D38).
- **`.bee/bin/bee test`** (the declared `commands.test`) — the CI-equivalent chain `check` and `index --check`
  joins; a profile violation fails the same way any other suite failure does.
- **The human owner** — configures nothing here; the profile has no runtime knobs. Owner-level
  input landed once, at exploring, as the locked decisions this document cites.

## Open Gaps

- Only one legacy area (`advisor-protocol.md`, F1's proof, D29) is migrated end-to-end; the
  remaining ten `docs/specs/*.md` areas, and `workflow-state.md`'s locked nine-concept
  decomposition (D30), are deferred to **F2**.
- `bee knowledge stale`, work-item back-migration, pointer-stub deletion, and skill rewiring
  (scribing writes concepts, compounding promotes them, hive assembles its context packet, grooming
  hunts stale knowledge) are all deferred (F2/F3 — see CONTEXT.md "Deferred Ideas", filed P66-P69).
  `bee knowledge promote` shipped in S7 (B5); what stays deferred there is the *accepting* half —
  no skill yet routes a promote proposal into an authored concept, so today a human or agent reads
  the proposal and authors the file.
- A work item that declares no `bee.areas` gets an **empty** area-updates section from `promote` —
  correct behaviour (the profile never guesses which area a cell touched, D10), but it means the
  section is only as useful as the work item's own `bee.areas` list. `work/okf-foundation/`'s work
  item declares none, so this feature's own promote run proposes area bullets for nothing.
- Host-repo adoption of the migrator stays out of scope by design (D24: the migrator is bee-only,
  never shipped to hosts).

## Pointers (implementation)

- The bundle itself: `docs/knowledge/index.md`, `docs/knowledge/log.md`.
- Locked decisions this profile implements exactly, cited never reinterpreted:
  `docs/history/okf-foundation/CONTEXT.md`.
- Normative OKF v0.1 spec: `https://github.com/GoogleCloudPlatform/knowledge-catalog/blob/main/okf/SPEC.md`.
  Profile-as-open-proposal: `https://github.com/GoogleCloudPlatform/knowledge-catalog/issues/212`.

## Concepts in this area

- [Bee OKF Profile — the bee.critical bar and the selective pool it grades](critical-bar.md) — The three-leg bar a pattern must clear to carry bee.critical (recurrence-prone, cross-feature, costly-when-missed — failing any leg disqualifies it), why the label needed a bar at all, and how the pool is kept selective as new patterns are authored.
- [Bee OKF Profile — the instruction-layer fence](the-instruction-layer-fence.md) — Content guards protect where truth is written; nothing tested the prose that TELLS an agent where truth lives. This fence, which went with the Node runtime, graded every instruction line, on the line, so a migration cannot leave its own instructions teaching the retired model.

## Patterns in this area

- [A derived field that is empty for a whole class of inputs makes its whole output section silently blank](../../patterns/20260805-a-derived-field-empty-for-a-whole-class-of-inputs-makes-its-output-section-silently-blank.md) — A section whose content is keyed on a derived field renders silently empty for every input the field never gets set for, and two independent empty-derivations can stack behind the very same always-empty render.
- [A golden test that byte-compares only one of several copies makes drift invisible](../../patterns/20260805-a-golden-test-that-byte-compares-only-one-of-several-copies-makes-drift-invisible.md) — A golden test that byte-compares only one of several duplicated copies of a function lets the other copies drift underneath it while every run stays green — proven when `build_context_manifest` existed in three places and the only byte golden read one of them.
- [An invitation keyed on the old precondition survives the machinery that removed it](../../patterns/20260805-an-invitation-keyed-on-the-old-precondition-survives-the-machinery-that-removed-it.md) — Widening what a resolver accepts does not widen the invitation built on the resolver's old precondition unless every caller of that precondition is re-checked — the session preamble kept gating its knowledge-context invitation on has_work_item after the resolver stopped requiring one.
