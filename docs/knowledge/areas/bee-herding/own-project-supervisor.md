---
type: bee.area
title: "Bee Herding — the own-project supervisor, the bee lead verbs, the .bee/lead store and the role order"
description: "How the human session of a bee project becomes its supervisor when Paseo is reachable: the four bee lead verbs, the request, mail and answered store, the resolve_role order and the Supervisor off fallback, and where each detail is kept."
timestamp: 2026-12-17
bee:
  id: bee-herding-own-project-supervisor
  lifecycle: active
  areas: [bee-herding, doctrine-layer]
  required_context: [areas/bee-herding/overview.md]
  decisions: ["own-project-supervisor D1 (the human session is its project's supervisor when Paseo is reachable and never builds; supersedes own-project-leader D1 and D4)", own-project-supervisor D2 (waggledance keeps the waggledance project and the cross-project route only), own-project-supervisor D3 9fb819e6 (the waggledance communication shape over bee verbs and the Paseo daemon), "own-project-supervisor D4 (a leader by bee, by WAGGLEDANCE_ROLE or by config; no Paseo keeps the human session a leader with a one-line reason)"]
  sources: [docs/history/own-project-supervisor/CONTEXT.md, docs/history/own-project-supervisor/plan.md]
  anchors: [packages/bee-rs/crates/bee/src/verbs/lead_group.rs, packages/bee-rs/crates/bee/src/hooks/session_role.rs, packages/bee-rs/crates/bee/src/herding/paseo.rs, packages/bee/playbooks/project-supervisor.md]
  verified_at: 2026-12-17
  verified_commit: bef7ca77337caae631132dd9c1bbb6a6a2fdb2cd
---

# Bee Herding — the own-project supervisor

Read when: you need the whole picture of how a human session in a bee project hands work to its own leader through Paseo, or you are deciding which concept holds a detail of it.

## The idea

The session a human opens in any bee project is that project's supervisor when the Paseo daemon is reachable (D1). It routes each request that writes anything to a leader that bee opens through Paseo, relays each leader ask to the human and each answer back, and never builds. waggledance is not in this path: it keeps the supervisor of the waggledance project and the route to another project's leader (D2), and a bee supervisor sends other-project work through `waggledance dispatch`.

## The four verbs (D3)

`bee lead` copies the waggledance shape, with the Paseo daemon as the only daemon:

- `dispatch` opens a leader or feeds a running one, keyed by a request id so one task never runs twice.
- `mail` is the leader's way to reach the supervisor, kind question or result.
- `board` is the supervisor's one read of requests and open asks; it trusts nothing else.
- `task` answers an ask: reply, redo, accept, allow, deny, dismiss.

The verb behaviour, the rejected label family and the answered-mark rule live in `the-paseo-channel.md`, sections "bee lead dispatch and mail open a leader on this channel" and "bee lead board and task close the loop to the owner".

## The store

Everything sits under the control root `.bee/lead/`, with one writer per file kind: requests by the supervisor verbs, mail by the leader, answered marks by the supervisor. The board merges them at read time, so there is no second source of truth beside Paseo's agent state. The reason a bee daemon with its own delivery loop was rejected is the same: Paseo already queues sends and owns agent state. The store is runtime data: onboarding lists `.bee/lead/` in the host gitignore beside `.bee/mailbox/`, because a leader writes into it at every mail and a committed store dirties each checkout. Find file names and fields in `lead_group.rs`, never here.

## The role order (D1, D4)

`resolve_role` stops at the first match: worker marker, `WAGGLEDANCE_ROLE=leader`, `BEE_LEAD_ROLE=leader`, config `human_session_role=leader`, the waggledance board for the waggledance project, then for any other project the Paseo probe. Daemon up gives the supervisor; daemon down gives a leader and the one reason line `Supervisor off: the Paseo daemon is not reachable.` The reasoning, the lazy probe and the resume and compact rule live in `sessions-lanes-and-identity.md`, section "A project's own supervisor needs a reachable Paseo daemon".

## Doctrine

The procedure a supervisor follows is `packages/bee/playbooks/project-supervisor.md`, kept apart from `supervisor.md` because one file with two verb sets breaks the one-procedure rule a small model needs. The rule row and its spoken line are `agents-project-supervisor-session` in `router-triage-and-the-agents-md-duplication-boundary.md`.

## Pointers

- Plan and decisions: `docs/history/own-project-supervisor/plan.md`, `docs/history/own-project-supervisor/CONTEXT.md`.
- Verbs: `packages/bee-rs/crates/bee/src/verbs/lead_group.rs`; role: `packages/bee-rs/crates/bee/src/hooks/session_role.rs`; Paseo argv: `packages/bee-rs/crates/bee/src/herding/paseo.rs`.
- Live proof: run 20261217-152246-4088919, recorded in the delivery record.
- Delivery record: `docs/history/own-project-supervisor/delivery.md`.
