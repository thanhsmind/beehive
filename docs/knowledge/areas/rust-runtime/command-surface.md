---
type: bee.area
title: "Compiled runtime: the command surface — flow verbs, aliases, and the plumbing namespace"
description: "Why the CLI shows a small default surface instead of its whole registry, which verbs earn a place in it, how a flow verb is an alias rather than a second implementation, what every porcelain verb owes its caller at the point of contact, and why drift detection still hashes the full registry the split hides."
tags: [rust-runtime, cli, porcelain, plumbing, help]
timestamp: 2026-08-03
bee:
  id: rust-runtime-command-surface
  lifecycle: active
  areas: [rust-runtime]
  required_context: [areas/rust-runtime/overview.md]
  decisions: [pi-slp-next-ops D1-D4 (orient reads the session record; one runnable next operation; the per-turn run line; no open-your-session text), harness-refocus-P2, 412e9b3a, harness-refocus-P4, tool-call-thrift D2-D4 (brief help card, refusals carry the card, preamble line)]
  sources: [docs/specs/porcelain.md, docs/handbook/register.md, packages/bee-rs/crates/bee/src/router.rs, packages/bee-rs/crates/bee/src/generated/registry_payload.json]
  authoritative_for: "rust-runtime: the porcelain/plumbing command surface and the teach-at-point-of-contact contract"
  anchors: [packages/bee-rs/crates/bee/src/router.rs, packages/bee-rs/crates/bee/src/verbs/config.rs, packages/bee-rs/crates/bee/src/verbs/help.rs, packages/bee-rs/crates/bee/src/hooks/cli_shape.rs, packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs, packages/bee-rs/crates/bee/tests/skill_command_refs.rs]
  verified_at: 2026-11-10
  verified_commit: 471430df16c5b9bc6af2a3f891ee1180729d1916
---

# Compiled runtime — the command surface

The CLI carries far more commands than any one session needs. Showing all of
them by default made the help output too large to hold in a prompt, which in
practice meant agents did not read it and skills grew prose copies of the flow
instead — the exact inversion this surface exists to undo.

## Purpose

Keep the DEFAULT surface small enough that an agent can read it, without
removing or renaming anything. The split is a **presentation contract**: every
command that ever worked still works and is still invocable by its original
name. What changes is only which ones a bare `bee --help` puts in front of you.

## Entry Points & Triggers

- `bee --help` (text or `--json`) — the porcelain surface only.
- `bee --help --all` (text or `--json`) — the full registry, every entry
  carrying its own `surface` value.
- `bee <group> --help` — unchanged: every match in the group, regardless of
  surface. A scoped question deserves a scoped answer, not a filtered one.
- `bee <verb> --help` — when exactly ONE entry renders, the compact flags
  line becomes a detail block: one line per flag — `--name`, `*` when
  required, the type in parens, then the registry parameter description
  (bee-help-verb-detail D1). A flag with no description falls back to its
  compact form; `json` stays filtered under the header note. Multi-entry
  renders keep the compact line — detail only where asked, so token cost
  stays bounded to the verb in question (D3). The read-once rule rides the
  session briefing's command-surface sentence (D2): before a verb's FIRST use
  in a session, read its help — never guess flags; one read per verb, never
  re-read. The always-loaded instruction layer does NOT carry the rule today:
  D2's other half was written into the rendered instruction file instead of
  the managed source it is generated from, and the next regeneration undid
  it — an Open Gap, tracked in the backlog. The preamble half of this rule
  was reversed by a newer decision: see Brief help card (tool-call-thrift D4).
- `bee internal <group> <verb>` — the explicit plumbing namespace.

## Data Dictionary

| Term | Meaning |
|---|---|
| `porcelain` | A registry entry's `surface` value marking it part of the default flow surface — what `bee --help` shows |
| `plumbing` | Everything else. Still shipped, still invocable, listed under `--all`. **An absent `surface` field reads as plumbing** — the safe default, since a new command is unproven until someone decides it belongs in the flow |
| flow verb | A porcelain spelling that is an ALIAS: argv is rewritten and the proven verb runs. One implementation, one test set, two names |
| teach-at-point-of-contact | The contract every porcelain verb owes its caller (Behaviors below) |

## Behaviors & Operations

**Every porcelain verb ends by naming the next action.** Its text output — and
its refusals — close with what to run next, or what decision the caller now
owes, in plain language. Blocked-when: never; a verb that has nothing to say
next says so rather than trailing off. What the caller observes: an agent can
complete a tiny task from `bee orient` plus the outputs of the verbs it is led
through, with **no skill preloaded**. That is the acceptance test for this
contract, and it is why the surface exists at all: the flow lives in the
outputs, so prose does not have to sequence the machine.

**A flow verb is an alias, never a second implementation.** `bee route`,
`bee shape`, `bee gate` and `bee finish` rewrite argv and dispatch into
`state route`, `intent set`, `state gate` and `cells finish` respectively. What
changes: nothing but the spelling — flags pass through untouched. Why it
matters: two implementations of one operation is how two callers come to
disagree about what the operation does, and the alias table exists precisely so
that can never happen here.

**The flow spelling is the one to write down.** Where a flow verb exists, docs
and skills use it (`bee gate`, not `bee state gate`). Both work forever; the
convention is about what a reader learns from the page. This is checked by the
maintainer checklist in `docs/handbook/writing-skills.md`, not by a guard —
prose-ruled, and worth a friction entry when it drifts.

**The plumbing namespace is real in both directions.** `bee internal <group>
<verb>` dispatches identically once the prefix is stripped, and it **refuses a
flow verb** — "call it as `bee gate`, without `internal`". A boundary that only
guards one direction teaches the wrong shape.

**Drift detection still hashes the FULL registry.** The manifest check never
narrows to the porcelain subset. Stated as a rule because the failure it
prevents is silent: a presentation split that also narrowed what drift-checking
compares would let a plumbing change land unnoticed, and the split would have
bought a smaller help output at the price of a blind guard.

## Actors & Access

| Actor | May |
|---|---|
| An agent session | Call every verb on both surfaces; the split is presentation, never permission |
| A dispatched worker | Same — it reads the porcelain surface because that is what its prompt points at, not because plumbing is closed to it |
| The registry | Declare each command's `surface`; a missing value reads as plumbing |

## Business Rules

- R1 — Nothing is renamed or removed by the split. Every existing command name
  keeps working.
- R2 — A registry entry with no `surface` field is plumbing.
- R3 — Group-scoped help ignores the surface split entirely.
- R4 — Manifest drift detection hashes the full registry, never the porcelain
  subset.
- R5 — A flow verb rewrites argv into an existing verb. Adding one never adds
  an implementation or a test set.
- R6 — `bee internal` refuses a flow verb by name, pointing at the flow
  spelling.
- R7 — A new verb is not shipped until the registry names it: it enters
  the registry record (so the full help surface lists it) in the same change. The pinned
  flag-count assertion that moved with it was removed on 2026-12-25 (wayfinding-flow
  wayf-6, 2026-08-17: discovery list/stub registered, count 156→158).
- R8 — **A verb that accepts a call owns its refusal.** Declining to answer
  hands the call to the dispatcher's last-resort diagnosis, which can only
  guess from the shape of the arguments — so a verb that declines a call it
  actually understands makes that guess the caller's whole answer. Each
  validation problem is refused by the verb itself, naming the flag, the
  value or the limit, and saying that nothing was written. The generic
  argument-shape message stays honest only where it belongs: a call no verb
  claims at all.
- R9 — **A command's declared required arguments are exactly what its
  handler demands.** A handler that requires more than the registry declares
  costs twice: the help surface prints no required marker for those
  arguments, and the dispatcher's own missing-argument branch can never fire
  for them. The contract test that held the declaration to the
  handler's own list was removed on 2026-12-25, so compare the two by hand
  (backlog-add-honest-refusal D1, 2026-08-21).
- R10 — **A flag a handler accepts is declared on BOTH registry entries the
  verb answers to.** A flow verb is an alias, so one handler is reachable under
  two names; a flag declared on only one of them makes `bee --help --json`
  understate the command from exactly one spelling — and the flow spelling is
  the one docs and skills write down. The source-derived drift net therefore
  asserts the handler's own accepted-flag list against every entry the verb
  has, never the first one alone: hard-wiring that net to a single handler is
  how one verb shipped a flag with no net at all while its sibling had one
  (store-reach-gaps D2, 2026-08-21).
- R11 — **An agent changes `.bee/config.json` through `bee config`, never by
  hand.** `get`, `set`, `unset`, `explain` and `validate` are built in Rust;
  `--local` targets `.bee/config.local.json`. `set` and `unset` refuse, with
  zero mutation, any key that is, sits inside, or holds a key the config
  write guard governs (`team`, `herding.agents`, `herding.agent_command`,
  `hooks`). The refusal calls the guard's own check in both directions over
  the merged config of every layer, so the governed list has one home; it
  also refuses an add inside `team` or `herding.agents`. A field the guard's
  view ignores (for example a role description) can still be set. A
  target file that is not a JSON object is never overwritten. `explain`
  names the layer that wins: `local`, `team`, `tracked`, `global` or `unset`
  (built-in default), with each layer's value beside it. The user guide is
  `docs/config-reference.md`, "Setting values" (bee-config-verbs, cfg-1,
  2026-11-06).
- R11a — **`bee config` reads the user-global file and never writes it.**
  `get --global` reads only that file; `set` and `unset` take no `--global`
  (only waggledance writes it), and `--global` with `--local` is refused.
  `--global` and `--drop-global` are stripped from argv before the shared
  flag parser because that parser would otherwise take the next token as
  their value; adding those two flags bumped the pinned distinct-flag count
  in `catalog.rs` from `250` to `252`. `validate` checks all four files and
  reports a team.json key outside the team table, a key set in both
  config.json and team.json, and a forbidden global key, each with file and
  key. `split-team` writes team.json before config.json so a crash between
  them leaves equal values that a rerun finishes, and tells the user to
  commit both files together; it refuses when the merged view would change
  or team.json holds a different value for a moved key. `--drop-global`
  compares against the global layer and nothing else does. Where the moved
  keys live and the layer order: `config_layers.rs`
  (team-global-config D7, D8, D11, D12, D13, tgc-4, 2026-11-16).
- R11b — **Team profile verbs sit beside `team show` in `packages/bee-rs/crates/bee/src/generated/registry_payload.json`.**
  `bee team show` inspects the resolved role table and reports which shipped
  profile matches it; `bee team profiles` is read-only and open to agents;
  `bee team use <profile> [--global]` is owner-only (refuses inside an agent
  session) and writes `.bee/team.json` or the user-global `config.json`
  (see [shipped team profiles](../onboarding/team-profiles.md); team-profiles
  D2–D7).
<!-- bee:not-a-deferral: names the deferred-queue verb, a command name, not a promise to act -->

- R12 — **The work-queue verbs are declared commands.** `deferred-queue add`,
  `list`, `claim`, `release` and `complete` (`verbs/deferred_queue.rs`) sit in
  `registry_payload.json`, so `bee deferred-queue complete --help --brief`
  prints its flags and the CLI-shape guard checks them. The five names grew
  the preamble command surface to 2947 characters, and
  `COMMAND_SURFACE_BUDGET_CHARS` moved from 2900 to 3000 in the same feature
  (scheduled-curator D4, scur-2, scur-5, 2026-11-22). That constant was removed
  on 2026-12-25.

<!-- /bee:not-a-deferral -->

## Edge Cases Settled

- **A failed `bee finish` is always completable stepwise.** `cells cap` and
  `reservations release` stay available as plumbing, so a verb that bundles
  several steps never becomes the only road through them.
- **`bee orient` never computes state a second way.** It reuses the status
  builder. A second derivation of "where am I" is a second answer waiting to
  disagree with the first.
- **`bee orient` answers for the calling session, and its next step runs**
  (pi-slp-next-ops D1-D4). A session bound to a lane reads that lane's record
  (`env_session_id()` into `session_preamble::resolve_pipeline`); a broken
  binding is a blocker with a null command, never the default record. `bee
  status` stays the repo-wide view. `next.command` comes from one function,
  `next_operation` in `verbs/status_full/orient.rs`, over plain facts, in this
  order: discovery resume (`bee discovery list --json`), a granted worktree
  seen from main whose branch is not yet merged (`bee worktree enter --id <id>`; a branch that reached main through a merge commit gives no enter step, orient-merged-worktree D1), a handoff (`bee state
  handoff show --json`), ready cells under an approved execution gate (`bee
  dispatch wave --runtime <caller runtime> --feature <f> --json`), else null —
  never a literal placeholder, never "open your session at". `next.run_from`
  is the control root, because every command it can name is a control-plane
  verb. The per-turn `prompt-context` hint calls the same function and prints
  `run: <command> (from <run_from>)`; its cap is five lines and the command
  joins its dedup hash only when non-null. The worktree-first denies and route
  notices name the same `bee worktree enter --id` step.
- **Per-command text help renders the FULL flag surface.** `bee <command>
  --help` prints a `--flag*:type` line for every flag the registry declares —
  optional ones included — never only the required set; the always-accepted
  json/help pair is stated once in the header instead (harness-audit-hardening
  hah-4, verbs/help.rs, 2026-08-07).
- **A returned "not mine" from a ported handler is a refusal in disguise.**
  Before the port, a handler that declined a call meant "the other runtime
  answers this one". With that runtime deleted, the same signal means "let
  the dispatcher guess", and the guess is written as fact: one verb told
  callers its required arguments were all present when the caller had simply
  omitted one, and pointed at a help page that was already correct. The
  decline path is now a per-problem refusal; the verb resolves its store root
  first so it can speak for itself, and a caller outside a repo still hears
  about the missing root before anything else
  (backlog-add-honest-refusal D1, 2026-08-21).
- **A hook entry point without a hook name is usage, never a panic.** Bare
  `bee hook` and `bee hook --help` print the usage line and exit cleanly; the
  hook dispatcher never panics on a missing subcommand (harness-audit-hardening
  hah-5, hooks/mod.rs, 2026-08-07).


**`--no-mistakes` is spelled two different ways at two doors, and one of them
writes nothing.** Both `bee cells cap --no-mistakes` and `bee mailbox reflect
--no-mistakes` declare a boolean in `--help`, but the accepted forms disagree:
`mailbox reflect` takes the flag **bare**, `cells cap` refuses the bare form as
`unsupported_argument_shape` and accepts `--no-mistakes true`. Proven
2026-09-01 by driving the real binary against a throwaway onboarded sandbox.
The cause is a list, not a parser: `no-mistakes` is absent from the
alone-boolean allowlist, so the bare form is rejected before it is read.

**A cap cannot record the clean-run answer at all (open).** The asymmetry above
has a second half: `--no-mistakes true` is *accepted* and the cap exits `0`, but
`bool_flag` maps the string `"true"` to `false` on purpose — JS parity, because
`"true" !== true` — so `trace.no_mistakes` is never written and `bee close`'s
mistakes door still blocks. Both spellings therefore fail, one loudly and one
silently. The unit tests, removed on 2026-12-25, stayed green because they set the flag in
Rust and never crossed the CLI parser, which is this bundle's own *a guard and its tests are one
model* pattern seen from the inside. Both source facts re-checked 2026-09-08 and
unchanged. The fix is one list entry, not a parser change.

## Open Gaps

- The porcelain set is a judgement about what a session needs, re-made when the
  flow changes. There is no mechanical test that a given verb *belongs* in it —
  only that whatever is declared is presented consistently.
- R8's decline-as-refusal repair landed on `backlog add` alone. Sibling handlers
  in the same file still return the bare "not mine" for problems they fully
  understand — a missing title, an out-of-enum status, a duplicate row — so each
  still answers its caller with the dispatcher's guess instead of the real
  problem (backlog-add-honest-refusal bah-1, 2026-08-21).

## Brief help card

Read when: you want the flags of one verb without paying for the full help
(about 2.9k chars each, 109 reads in six leader sessions).

`bee <verb|group> --help --brief` prints per entry the usage line, a clause
summary and one line per flag, each description cut at 80 chars. No details
paragraph, no header note. Without `--brief` the help bytes are unchanged and
`--json` wins over `--brief`. Only the group-scoped path takes `--brief`; the
top-level `--help` still refuses it. The card is `brief_card` in
`verbs/help.rs` so refusals can reuse it. The summary stops at the first
` — ` because the first sentence alone pushed `cells finish` past the 2500
byte budget. The CLI-shape guard needs no change: a parsed `help` key already
ends validation, so `--brief` rides through like `--json`.

The card is the help surface's answer to a wrong call (tool-call-thrift D2 to
D4). The flag card is D2; the full help of a verb and a group stays
byte-identical. No automatic check pins that since 2026-12-25.

- Refusals carry the card (D3). The router's missing-required and unknown-flag
  refusals and the CLI-shape guard denial append the verb's card from
  `brief_card_text`, the same renderer `--brief` uses, and the correction line
  points at `--help --brief`, no longer at `--help --json`. A caller reads the
  flags in the refusal and needs no second call. Both doors call one function,
  so the card cannot differ between them.
- The preamble stops asking for a help read (D4). The Command surface line
  tells the agent to run the verb: a wrong shape is refused before it runs,
  with the flags listed, and `bee <verb> --help --brief` shows them up front.
  The first-use read-help instruction is gone, which replaces the read-once
  rule in Entry Points above. A skill that says to read help before use
  follows the same line. The line stays in `budget.rs` and inside the
  preamble byte budget.
- Why a refusal and not a pre-read: 109 help reads cost 313.7k chars in six
  leader sessions. A refusal with the card charges only the wrong call. That
  this is cheaper than a read before every first use assumes most calls are
  right the first time; it was not measured.

## Pointers

- The alias table and the per-register detail: `docs/handbook/register.md`.
- The dispatcher and its alias rewriting: `packages/bee-rs/crates/bee/src/router.rs`.
- The card, the refusals and the preamble line: `brief_card` and `brief_card_text` in
  `verbs/help.rs`, `flag_card` in `router.rs`, `render_denial` in `hooks/cli_shape.rs`,
  and the Command surface line in `hooks/session_preamble/budget.rs`.
- Locked decisions: `docs/history/tool-call-thrift/CONTEXT.md` (D2 to D4).
- Per-command contracts: `bee --help --all --json`.

## Sources and provenance

- `docs/specs/porcelain.md` — the migrated source; it survives as a pointer stub
  and is superseded by this concept (2026-08-03).
- `docs/handbook/register.md` — the flow-verb alias table, human-facing.
- `packages/bee-rs/crates/bee/src/router.rs` — where argv rewriting actually happens.
- `packages/bee-rs/crates/bee/src/generated/registry_payload.json` — the `surface`
  value per command.
- Decisions: harness-refocus P2 (the porcelain surface itself — flow belongs in
  CLI verbs whose outputs name the next action, not in prose that sequences the
  machine); `412e9b3a` with test-simple (the proof-tier parameters `bee finish`
  inherited from `cells cap` are deleted); harness-refocus P4 (`bee orient` is
  the router's own entry point, and the hive skill is a thin router around it).

## Skills quote commands the registry must still resolve

Read when: you rename a verb or flag and a skill still teaches the old spelling.

`tests/skill_command_refs.rs` reads the registry from `bee --help --all --json`
and checks every `bee <verb path> --flag` quoted in `skills/**` and
`packages/bee/**` markdown. Only a `bee` that opens a command (line start, or
after `&&`, `||`, `;`, `|`, `$(`, env assignments) counts; a `bee` inside prose
or a quoted string is skipped, because matching every `bee <word>` flagged
sentences. Existing offenders live in `tests/fixtures/skill_command_refs_allow.txt`;
a stale row fails the test, so the list only shrinks. The same test pins
`SKILL.md` frontmatter `name` to its directory and to the `bee-` prefix.
