---
type: bee.delivery
title: own-project-supervisor — delivery
description: "Delivery record for feature own-project-supervisor: the human session of a bee project is its supervisor when Paseo is reachable and opens its own leaders through the bee lead verbs, with no waggledance in the path."
timestamp: 2026-12-17
bee:
  id: own-project-supervisor-delivery
  lifecycle: active
  areas: [bee-herding, doctrine-layer]
  required_context: [docs/history/own-project-supervisor/CONTEXT.md, docs/history/own-project-supervisor/plan.md]
  sources: [docs/history/own-project-supervisor/CONTEXT.md, docs/history/own-project-supervisor/plan.md, cell ops-1, cell ops-2, cell ops-3, cell ops-4, cell ops-5, cell ops-6]
---

# own-project-supervisor — Delivery

## Concepts changed

- **docs/knowledge/areas/bee-herding/own-project-supervisor.md** — New overview: the bee lead verbs, the `.bee/lead/` store, the role order, citing D1-D4 and pointing at the sections that hold each detail.
- **docs/knowledge/areas/bee-herding/the-paseo-channel.md** — Sections for `bee lead dispatch` and `mail`, and for `board` and `task` (D3).
- **docs/knowledge/areas/workflow-state/sessions-lanes-and-identity.md** — The role order and the reachable-daemon rule (D1, D4).
- **docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md** — The supervisor row `agents-project-supervisor-session` (D1-D4).

## What shipped

- **ops-1** — `bee lead dispatch` and `bee lead mail` on the Paseo helpers; pinned by independent tests (ops-1t, commit 17e013ff3).
- **ops-2** — `bee lead board` and `bee lead task`; answer lines and FIX lines start with `.bee/bin/bee`, send temp files are unique, closed leaders raise no permission asks; pinned by ops-2t (commit 128b07623).
- **ops-3** — `resolve_role` makes the human session the supervisor of its project when Paseo is reachable and a leader with a one-line reason when it is not; a waggledance-project session whose board says leader stays a leader; pinned by ops-3t and follow-up tests (commits 6ec237ad7, 8e52ddcdb, 7eb27a6f9).
- **ops-4** — `packages/bee/playbooks/project-supervisor.md` and the role doctrine; parity and pointers checked by ops-4c.
- **ops-1f, ops-2f, ops-3f** — Fix-first cells: the leader prompt names `.bee/bin/bee` and a knowledge path that exists (ops-1f); the board answer prefix, unique send temp files and live-only permission asks (ops-2f); a waggledance-project session keeps its leader row (ops-3f). Each is pinned by its ft cell.
- **ops-5** — The live run showed three gaps: the board summary is now the first line of the dispatched task, stored on the request row at dispatch; an accepted request leaves the board; onboarding and this repo's `.gitignore` list `.bee/lead/` beside `.bee/mailbox/` (commit a829cb8ac).
- **ops-6** — Consolidated the knowledge and wrote this record; reopened after ops-5 and the live proof to add them.

## Live proof

`green:live`, run 20261217-152246-4088919: one real `bee lead dispatch` through Paseo walked the whole loop — dispatch, the leader's question, the supervisor's reply, the leader's result, accept, archive. The SessionStart supervisor preamble and the prompt line were seen in that session. The run found the three gaps ops-5 closed. This cell read the run id from the orchestrator's reopen note; no log of the run is on disk for it to cite.

## Acceptance notes

- A host with no reachable Paseo daemon keeps today's leader session and sees `Supervisor off: the Paseo daemon is not reachable.`
- Tests that boot the real SessionStart hook in a plain project must set `BEE_LEAD_ROLE=leader`.
