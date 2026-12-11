---
type: bee.area
title: Doctrine Layer — the delegation threshold
description: "When mechanical gathering is handed to a lower-cost helper, what decide-altitude work never delegates, and why the threshold holds in every lane and every turn."
timestamp: 2026-07-21
bee:
  id: doctrine-layer-delegation-threshold
  lifecycle: active
  areas: [doctrine-layer]
  required_context: [areas/doctrine-layer/overview.md]
  decisions: [D1/D2/D3 delegation contract]
  sources: ["fanout-doctrine (cell fanout-doctrine-1, 2026-07-13, flushed capture stub 2f796f40)", "advisor-and-orchestration Slice 2A-iii (cells ao-2aiii-1/ao-2aiii-2 — dispatch-boundary enforcement + gather-purpose routing prose, 2026-07-17)", "docs/specs/doctrine-layer.md#B3", "docs/specs/doctrine-layer.md#R3", "docs/specs/doctrine-layer.md#R4", "docs/specs/doctrine-layer.md#R5", "docs/specs/doctrine-layer.md#E2", "docs/specs/doctrine-layer.md#P3", "docs/specs/doctrine-layer.md#P5"]
  authoritative_for: "doctrine-layer: the delegation threshold"
  applied_at: [skills/bee-hive/references/gates-and-delegation.md]
  anchors: [skills/bee-hive/references/routing-and-contracts.md, packages/bee-rs/crates/bee/src/hooks/model_guard.rs]
  verified_at: 2026-11-15
  verified_commit: a963c71a41249647b5aa15a64118f007f39c4c67
---

# Doctrine Layer — The Delegation Threshold

The resource being protected is the orchestrator's own limited attention, and it
is consumed in every turn. This concept owns the line between gather-altitude
and decide-altitude, the threshold that decides when a mechanical step is handed
off, and the fact that the smallest lanes never suspend it.

## Behaviors & Operations

**B3 — Mechanical gathering is delegated to helpers; deciding is not.** Trigger:
the assistant faces a mechanical step during any turn. What decides delegation:
the step is handed to a lower-cost helper whenever its content is needed only as
a digest rather than word for word — that is the judgment criterion itself, not
a proxy for it. "More than three sources" is kept only as an illustrative
heuristic from the rule's history; since judgement-rules D1 it is no longer a
pinned threshold on the standing sheet, and a one-source step that only needs a
digest still delegates. What each actor observes: the helper returns the sources it read, the
facts with precise anchors, and quoted material only where it was asked for; the
orchestrator never re-reads what a summary already answered, and never delegates
decide-altitude work. Why the rule exists as doctrine rather than stage
procedure: the resource being protected is the orchestrator's own limited
attention, and it is consumed in *every* turn — most damagingly in conversation
turns, where no stage is running to remind it (B2's failure mode, observed).

## Business Rules

<!-- rule: doctrine-layer-delegation-threshold -->
- **R3** — Mechanical gathering delegates to a lower-cost helper whenever its
  content is wanted only as a digest, not verbatim — that is the standing-sheet
  criterion (critical rule 12). "More than three sources" is a historical
  heuristic, not a pinned threshold, since judgement-rules D1. The orchestrator
  may override in either direction; the criterion is judgment, not a mechanism.
<!-- /rule -->
- **R4** — Decide-altitude work never delegates: gates, the mode decision,
  synthesis, accept/reject of a helper's result, state writes, and conversation
  with the human (D1).
- **R5** — The delegation threshold applies in every lane and every phase,
  including the smallest ones. The lanes' "no helpers" rule for small work means
  no *ceremony* helpers — reviewers, checkers, panels — never no gathering
  helpers (D3).

- **R6** — A dispatch begins at the preparation command, never at a
  hand-picked helper identity, model, or `[bee-tier:]` marker: the actor runs
  preparation first and then runs exactly the call it returns. Those three
  fields are what preparation answers, so choosing them by hand is choosing
  before asking; the standing sheet states the door up front, and the guard
  behind it refuses or rewrites anything chosen by hand (dispatch-one-door D1;
  dispatch-door-upfront D1, cell ddu-1, 2026-08-22).

## Edge Cases Settled

- **The lanes' "zero helpers" rule is not zero helpers.** Small-work lanes
  suppress ceremony helpers, not gathering helpers. A one-file fix simply never
  crosses the delegation threshold on its own, so it stays in-session naturally —
  the suppression and the threshold never actually conflict.


## Why workers do not activate — three causes, none of them the model config

When a session runs a whole feature inline and dispatches nobody, the model
slots are almost never the reason. Three causes account for the observed cases:

1. **The host's standing instruction is read as a ban.** Many harnesses ship a
   line like "do not use the Agent tool unless the user, a CLAUDE.md file, or a
   skill asks for it". Cells pwr-1 and pwr-2 record that line verbatim as the
   reason no execution worker was ever dispatched. The remedy is for the repo's
   own `CLAUDE.md` to ask for bee dispatch **outright**, so the host line cannot
   be read as a prohibition; a repo that only implies it will be read as banned.
2. **Nothing bounds a worker that reads without writing.** `--idle-timeout`
   watches a heartbeat, and a reading worker keeps its heartbeat alive, so it is
   never stopped. One worker read for ~50 minutes while the leader gave up
   waiting and took three following cells inline. A wall-clock `--ceiling` is
   the only bound that catches this.
3. **The door reports a transport verdict the transport does not honour.**
   `bee dispatch prepare` decides `transport_ready` from environment variables
   alone. It reported `false` outside a herdr pane although the same
   `bee herding run` still succeeded, so sessions skipped dispatches that would
   have worked; the mirror-image failure is a `true` verdict while no
   multiplexer server is running at all. Either way the one dispatch door hands
   back a verdict a session then acts on, so a session that finds the returned
   transport dead names the gap and falls through rather than abandoning the
   dispatch.

## Role briefs only through prepare (talos-guards D12-D14)

Read when: an Agent call was refused as `role-brief-without-prepare`, or you are deciding whether to paste a bee role brief into a hand-picked dispatch.

The model guard also refuses an Agent call whose prompt opens a line with a bee role brief and that has no anchored `[bee-tier:]` marker. Before this, a generic type with a `model` param passed, so a pasted brief skipped the tier the delegation contract routes by. The remedy is to run `bee dispatch prepare` and run the payload it returns: every prepared payload carries the marker. `guards.role_brief_guard` set to `"off"` disables the check.

This is a misuse guard, not a security control. A caller that types the marker by hand passes. A nonce that prepare issues and the guard checks would close that, and it is deferred until a hand-typed marker is seen. The Codex spawn path is not covered. The detail is in [the pre-spawn dispatch guard](../hook-runtime/dispatch-guard.md).

## Pointers (implementation)

- The delegation contract in full (roles, digest contract):
  `skills/bee-hive/references/routing-and-contracts.md` § Delegation contract —
  the *detail* legitimately lives there; the rule itself, and the transport it
  requires (a `model` param or an anchored `[bee-tier:]` marker, B3a), are
  critical rule 12 on the standing sheet. The guard that rejects a bare,
  config-disagreeing, or cli-declared dispatch (the declared role read before
  the model param, 2A-iii): `packages/bee-rs/crates/bee/src/hooks/model_guard.rs`
  (the Node-era `bee-model-guard.mjs` is retired; pointer corrected 2026-08-22).
- Model roles behind R3: `.bee/config.json` `models` is a role→model map, keyed
  by runtime and then by the JOB a dispatch asks for — `code` and `read` beside
  the historical `extraction`/`generation` tail, plus the `review` and `advisor`
  slots — resolved per dispatch by `bee-swarming`. Any name the map carries is
  legal; bee validates a role's presence and shape, never its membership, and an
  unconfigured name falls through to the next in the list and warns. This is the
  helper's JOB, and it is a different axis from R3's own "lower-cost helper":
  delegating a mechanical step down-tier is altitude, not a role name.
