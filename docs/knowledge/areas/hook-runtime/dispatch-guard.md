---
type: bee.area
title: Hook Runtime — the pre-spawn dispatch guard
description: "How a helper dispatch's declared tier and explicit model choice are judged together against configuration alone, which pinned helper type or types each work tier must ride, and why every evaluated dispatch — allowed, repaired, or refused — leaves an honest audit line."
timestamp: 2026-08-04
bee:
  id: hook-runtime-dispatch-guard
  lifecycle: active
  areas: [hook-runtime]
  required_context: [areas/hook-runtime/overview.md]
  decisions: [0023, 72f3d6dd (AO5 config is the authority — tier/model agreement and membership at dispatch), "codex-native-transport D3-D5 (3ceba8f5, D3a c0cba64e, Δ2-amended 760e9b05)", "f6606f4d (execution tier renders a second identity; a catch-all dispatch at that tier is refused naming both, 2026-08-04)", "2d36afc0 (extraction and review keep the 2026-08-03 repair behaviour, hook-runtime dispatch-guard B16a/B18, 2026-08-04)", "dispatch-one-door D1 (every helper dispatch resolves its transport from configuration through one preparation verb; refusals name that verb; a pane-worker slot is named honestly, 2026-08-21)", "dispatch-door-upfront D2 (46827304 — the startup preamble and the compaction orientation carry a Dispatch door block: the preparation verb plus the four tier slots rendered through the resolver the verb reads, 2026-08-22)"]
  sources: ["advisor-and-orchestration Slice 2A-iii cell ao-2aiii-1 (declared-tier-first dispatch guard, 12 verification rows, 2026-07-17)", "advisor-and-orchestration Slice 3B cells ao-3b-1/ao-3b-2 (config-rendered pinned helper types + flat agents sync + generic-type dispatch refusal + drift advisory, 2026-07-17)", "codex-native-transport cell cnt-7 (Claude model-param guard allowlist folds a configured model-shaped adviser's own model, closing a live adviser-dispatch refusal, allow-only-widening; trace in .bee/cells/, report docs/history/codex-native-transport/reports/cnt-7.md, 2026-07-19)", "docs/specs/hook-runtime.md#B16", "docs/specs/hook-runtime.md#B18", "docs/specs/hook-runtime.md#R5", "docs/specs/hook-runtime.md#E17", "docs/specs/hook-runtime.md#P18", "dispatch-one-door cells dod-1/dod-4 (behavior delta merged into hook-runtime dispatch-guard B16a/B18, 2026-08-21)", "dispatch-door-upfront cells ddu-2/ddu-3 (Dispatch door block in the session preamble and the compaction capsule, tier slots via the shared resolver; capture stub 351f6227 flushed 2026-08-22)"]
  authoritative_for: "hook-runtime: pre-spawn dispatch judgement of tier, model, and helper type"
  anchors: [packages/bee-rs/crates/bee/src/hooks/model_guard.rs]
  verified_at: 2026-11-07
  verified_commit: 9861c1b430dc099ce4e0ba481503579ad3a2d738
---

# Hook Runtime — the pre-spawn dispatch guard

A dispatch that spawns a helper is the one moment where a stated intention (a
tier) and a concrete choice (a model) can disagree without anyone noticing
afterwards. The guard's job is to make that disagreement impossible to ship
silently — judging both against configuration, which is the only authority
here, and writing one audit line per evaluated dispatch so a refusal can never
read afterwards as a legitimate run.

## Behaviors & Operations

**B16 — The pre-spawn dispatch guard reads the declared tier before judging the
explicit model choice.** A helper dispatch may carry a declared tier, an
explicit model choice, both, or neither; the guard judges them together, in
this order, and configuration is the sole authority throughout — there is no
built-in list of acceptable models.
- *Both present:* they must agree. A tier configured to a model requires the
  explicit choice to equal exactly that model; disagreement is **repaired to
  the configured model** (B16a — it was refused with that model named, until
  2026-08-03). A tier that names no model
  (the session-inherit tier, a budget tier, an external-command tier) must not
  carry an explicit model choice at all — the label would enter the audit
  record while the dispatch actually ran on the choice.
- *Choice only:* the model must be one of the models configured across the
  runtime's tier slots. On Claude, that configured set also includes a
  configured model-shaped adviser's own model — an adviser-kind dispatch is
  judged against the same resolved name the adviser protocol already offers,
  not left out of the allowlist just because the adviser slot is not itself a
  tier slot; a cli-shaped, native, or unconfigured adviser contributes nothing
  to the set. This can only turn a refusal into an allowance, never the
  reverse, and it closed a live gap where a correctly-shaped adviser dispatch
  was still refused as unconfigured (codex-native-transport cnt-7). An
  unconfigured name is refused, and the corrective message teaches every
  legitimate route: the configured models, the session-model marker for a
  dispatch meant to run at the session's own model, and adding the model to a
  configured tier slot. A workspace with no configured tiers is not checked
  (fail-open, unchanged behavior). The set also folds one model no tier slot
  resolves to: a herding-kind `generation` or `review` slot carrying a
  default-fallback declaration has that slot's own default model published on
  the prepared payload, so the guard must admit it or refuse a dispatch bee
  itself prepared. The membership is exactly the image of what preparation can
  publish — no wider (`extraction` is never a prepared tier token, so its
  default is never admitted) and no narrower — and it reads the same
  default-model table preparation reads, never a second copy of it
  (guard-herding-fallback D1, 2026-08-21).
- *Tier only:* tiers resolving to a model, a budget, or session-inherit are
  permitted as before. A tier backed by an external command is refused — an
  in-family helper cannot *be* the external command — and the corrective
  message routes to the external-executor gather path without ever naming a
  model that does not exist.
- *Neither:* a helper type that names a tier declares it (B16a). Some
  built-in types get a default model instead (B16b). Each other call is
  refused. The
  corrective message checks how the default tier is configured first, so it
  never instructs the actor to pass a nonexistent model, and it teaches the
  helper-type route before the marker route.
What each actor observes: the assistant receives the corrective message and can
self-correct on the next attempt; the audit log gains one line per evaluated
dispatch whose transport label states *why* a refusal happened (tier/choice
disagreement, unconfigured choice, external-command tier, bare) — a refused or
misdeclared dispatch can no longer appear in the audit trail as a legitimate
one. Every internal failure of the guard itself fails open.

**B16a — A declaration the guard can derive is never asked for, and a
disagreement config already settles is repaired, not refused.** Three of the
four commonest refusals were the guard demanding something it could work out
itself, which put the choice back on the actor least able to get it right — the
caller — and charged a round trip for every guess.
- *A dispatch that names a rendered helper type and nothing else* declares its
  tier by that fact: each helper file is generated from exactly one tier's
  configured model, so the type IS the tier. Permitted, tier recorded, no
  correction event. This is purely additive — it decides only cases that
  previously had nothing to go on, so no dispatch that passes today changes
  its verdict, and an explicit model choice is still read first.
- *A declared work tier riding the catch-all helper type* is judged per tier,
  by how many pinned identities that tier has. The execution tier — the tier
  whose job is to implement units of work, not merely read them — now renders
  two: one that writes (registers, reserves, edits, commits, and caps the
  unit) and one that only reads and reports. With two candidates the guard
  has nothing to derive from, so it is refused, naming both identities and
  what each is for, rather than guessed — repairing this case used to pick
  the read-only identity every time, which is how a dispatch meant to execute
  a unit of work was silently corrected into a helper contractually forbidden
  to write, and no cell in this repo had ever run through a dispatched
  worker. The other two work tiers still name exactly one pinned identity
  each, so a catch-all-type dispatch declaring one of them is still repaired:
  the request is rewritten to that tier's pinned type on a replacement copy
  and proceeds — the tier was already stated, and which single file carries
  it is the guard's own unambiguous lookup. The execution-tier case was
  itself repaired from 2026-08-03; it went back to refused, this time naming
  both identities instead of guessing, once the split render made the guess
  demonstrably wrong (2026-08-04).
- *A declared tier and an explicit model that disagree* is repaired to the
  tier's configured model — the same authority order the refusal was already
  enforcing (config wins), applied instead of announced.
- What stays refused: a wholly bare dispatch with no default (B16b), an unconfigured model name, an
  explicit model on a tier that names none, any tier resolving to an
  external command or a pane worker, and a catch-all-type dispatch declaring
  the execution tier. Each is either unknowable or genuinely ambiguous.
- **Every refusal names the one verb that resolves the transport.** A tier
  backed by an external command or a pane worker is not a helper at all; the
  guard evaluates a helper dispatch and can only permit or refuse it, never
  turn it into the shell call such a tier actually needs. So each of those
  refusals hands back the single preparation verb that reads the configured
  slot and returns the tool plus the exact payload to run, and shows the
  hand-written shell shape only as an illustration of what that verb
  returns; an actor that reads nothing but the refusal recovers on its next
  attempt. And the bare refusal states the actual kind of the work tier's
  slot — pane worker, external command, or unconfigured — instead of a
  fixed phrase, because naming a pane-worker slot an external command sent
  readers to a remedy that could not work.
- **The door is announced before any dispatch, not only inside a refusal.**
  Both orientations a session can start from — the full startup preamble
  and the narrowed post-compaction orientation — carry a "Dispatch door"
  block: the one preparation verb, then one line publishing the roles
  `team.<runtime>` actually configures plus the `--role` spelling, capped
  at six names with a "+N more" count and never rendering a slot's effort
  value (fbbadad5, which re-rendered dispatch-door-upfront D2's original
  four-tier line in role language after the model-role split). The line is
  built from one home — `packages/bee-rs/crates/bee/src/hooks/model_guard.rs::dispatch_door_lines` (formerly hooks/model_guard) — the same
  resolver the preparation verb reads, so the block never disagrees with
  what a dispatch would get: an unconfigured project shows the runtime
  defaults, a slot backed by a pane worker shows "pane worker (agent)
  fallback=…", an external command shows "cli", a native slot shows
  "native:<model>", and a slot left to the session shows "session default".
  An actor that reads only its orientation therefore knows the door and the
  role shape before its first helper call (dispatch-door-upfront D2,
  46827304).
- Every repair is announced twice — to the actor next to the tool call, to the
  human as a one-line note — and the audit line's transport label says a
  repair happened and records the value that will actually run. A repair
  carries **no permission verdict**: correcting a field is not approving the
  call (hook-runtime R23). Observed rate before this: 126 refusals in 399
  dispatches, 83% of them the catch-all-type pairing (2026-08-03).

**B16b — A forgotten role gets a configured default model, not a refusal
(lean-prompt D7).** It applies to a Claude call with no role, no model and no
bee agent, for the built-in types `general-purpose`, `claude`, `Explore`,
`Plan` and `web-fetch`, and for a call with no type. The types that only read
run on the `read` role and the others on `generation`. The guard writes the
`model` field, says so in its answer, and logs `bare-default-picked`.
- A `fork` runs on the session model whatever the field says, and a custom agent
  can name its own model. A default there would be a false record, so both are
  refused.
- A role that resolves to a command, a pane worker or no model has no default,
  so the call is refused.
- A type that can write is refused when the feature of the session has an
  approved role plan, or when the description or the prompt names a cell id that
  the store holds. Such a call is work of a cell with no claim. The description
  counts too, because a prepared cell label starts with the cell id.
- Every earlier check still runs first: the role brief, the unconfigured role or
  model, the retired agent name and the planned stage.
- Codex spawns get no default.

**B18 — Work-tier dispatches ride pinned helper types, not the catch-all.**
Four pinned helper definitions — a gather worker, an execution worker, an
extraction worker, and a review worker — are rendered into the project at
onboarding **from the configured tier models** (never hand-pinned:
configuration stays the sole authority, so re-rendering follows a config
change). The execution tier renders two of the four, the gather worker and
the execution worker, from its one configured model: the same model, two
identities that differ in authority — one reads and reports, the other
registers, reserves, writes, commits, and caps. The extraction tier and the
review tier each still render exactly one. They are delivered by a flat
managed-file step with its own version marker, deliberately outside the
skill-root sync (a skills-root entry would break onboarding's version
preflight permanently). A tier slot backed by an external command or left
empty renders no file (a helper type must name a real model), and the second
runtime gets none at all — it has no per-helper model selection, a
documented asymmetry.
The dispatch guard enforces the pairing, and the enforcement itself now
splits by how many identities the declared tier has. A dispatch declaring
the execution tier while naming the **catch-all generic helper type** is
refused, naming both of that tier's identities and what each is for — the
tier alone no longer says which file the dispatch means, and repairing would
have to guess between the two; the guess used to default to the read-only
identity every time, which is how a dispatch meant to execute a unit of work
was silently corrected into a helper contractually forbidden to write (B16a).
A dispatch declaring the extraction tier or the review tier — each still
pinned to exactly one identity — while naming the catch-all type is still
corrected to that tier's pinned type and proceeds (per B16a). The paired
case at the execution tier was itself repaired, with no corrective message,
from 2026-08-03 until 2026-08-04, when the guessed-read-only pairing was
traced to every execution dispatch it had silently disarmed and refusal —
this time naming both identities — took its place; before 2026-08-03 it was
refused with a corrective message that named neither identity. The
session-model tier is exempt — it has no pinned type by definition. Drift
between a rendered helper file's model and the configured slot is surfaced
as an **advisory** by the status snapshot and the configuration check, now
across all four rendered identities — before, only three were drift-checked,
so a stale copy of the execution tier's writing identity could sit
unreported beside a changed slot. The advisory names the slot's actual kind
— pane worker, external command, or unconfigured — rather than one fixed
phrase, and its remedy names a command that runs in the repo the advisory is
printed for: a project that is not itself a bee checkout cannot run the
onboarding verb directly and is pointed at the installer instead (never a
refusal — the dispatch-time agreement rules already protect the dispatch
itself). No claim is made that any of this reduces cost; it makes the tier
decision auditable.

## Business Rules

- R7 — **Every hook except the activity checkpoint exits 0 and silent inside
  a herded worker session, unknown hook names included.** When the worker
  marker is set in the environment, the hook dispatcher returns success
  without running any hook body — the activity checkpoint is the one
  exception (herding-activity-hook D1, 2026-08-23): it never denies and never
  prints, so letting it run widens nothing the worker can reach, and it is
  what lets the job's own mailbox carry the worker's state back (the record
  is described with the activity record, B18). The check sits at the single
  dispatch entry point so every rendered manifest inherits it on a binary
  upgrade rather than needing its own opt-out. A herded worker is a foreign
  agent executing one brief; giving it preamble, guards, or nudges makes it
  act like a session of this repo, which is exactly what its contract forbids
  (herding-worker-standalone D3, 2026-08-20 — the behavior that forced it is
  recorded with the herding area).

- R6 — A guard refuses only what it cannot derive or resolve. Where the
  request already contains the answer (a helper type that stands for exactly
  one tier) or where an existing decision already names the winner (config over
  an explicit model choice), the guard supplies or corrects it and proceeds,
  announced. Refusal is reserved for the unknowable and the genuinely
  ambiguous — a rule that hands a choice back to whoever just got it wrong
  buys a round trip and a second guess, not safety (2026-08-03).

- R5 — Every dispatch of a subagent carries an explicit model-tier transport
  that **agrees with configuration**, and every evaluated dispatch — allowed or
  refused — is audit-logged with an honest transport label (decision 0023;
  strengthened per 72f3d6dd/AO5 "config is the authority": a declared tier is
  read before the explicit model choice is judged, per B16; the audit
  checkpoint is an allowed difference — it exists only where the runtime
  exposes dispatch).

## Edge Cases Settled

- **A role that renders no helper of its own is never repaired onto another
  role's helper.** The advisor role is that case: its prepared dispatch travels
  under the catch-all helper type with the advisor's own model attached, and the
  guard allows the pair because the declared role and the model agree. Naming a
  different role's rendered helper by hand does not carry the advisor model with
  it — the helper stands for that other role, and where the prompt declares that
  role too, the guard rewrites the model to the role's configured one and
  announces the repair. An advisor-model reviewer is therefore reached only by
  running the prepared payload exactly as the door returns it; a hand-assembled
  pair either loses the model or leaves its two halves describing different
  roles, and the independence recorded on the verdict follows whichever model
  actually ran.
- The second-runtime branch of the anchored tier-marker check alone
  recognizes an advisor role token in addition to the existing tier names
  (the first runtime's branch is byte-unchanged); before this, a confirmed
  native-override advisor payload would have been wrongly denied by the guard
  as unmarked (codex-native-transport D5).

## Pointers (implementation)

- The whole judgement: `evaluate_claude_dispatch` in
  `packages/bee-rs/crates/bee/src/hooks/model_guard.rs`, in verdict order —
  pinned-type repair-or-refuse (the execution tier's two entries in
  `PINNED_AGENT_TYPE` deny instead of repairing; the other tiers' single
  entries still repair), tier+model repair, model-only membership,
  marker-only, helper-type tier inference (`tier_for_pinned_type`), bare
  refusal. The repair emission is `repair_stdout` (stdout JSON
  `hookSpecificOutput.updatedInput`, no `permissionDecision`, exit 0); the
  execution-tier catch-all refusal and every other refusal stay exit 2 +
  stderr, transport `generic-type-denied` vs. `generic-type-repaired`. Tests:
  `a_rendered_bee_agent_type_declares_its_own_tier`, `pinned_type_rule`,
  `a_generation_dispatch_names_its_agent_and_bee_build_is_allowed`,
  `marker_plus_param_agreement_rules`, `an_inferred_cli_tier_is_still_refused`.
  These unit tests were removed on 2026-12-25. No automatic check covers the plain refusals
  (no tier, a role that is not configured, `general-purpose` for code), the
  type repair or the tier agreement rules.
- Claude model-param allowlist advisor fold (B16, "Choice only"):
  `configured_model_set`, folding the resolved advisor model into the union.
  Evidence: cell cnt-7 (trace purged from .bee/cells/),
  `docs/history/codex-native-transport/reports/cnt-7.md`.
- Role-brief check (talos-guards D12-D14): a Claude Agent prompt with a line
  starting `You are a bee <forager|scout|guard|elder|comb|execution|peer>` and
  no anchored `[bee-tier: ...]` marker in description or prompt is refused,
  transport `role-brief-without-prepare`, for every `subagent_type`, with or
  without a model param. It runs in `evaluate_claude_model` before the
  model-param branches, because branch (2) used to allow a hand-picked
  general-purpose call that pasted a bee brief. `guards.role_brief_guard: "off"`
  disables it. It is a misuse guard, not a security control: a hand-typed
  marker passes. The Codex spawn path is not covered. Find the role nouns in
  `ROLE_BRIEF_NOUNS`.
