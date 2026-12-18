# Knowledge upkeep confirm 2026-12-18 — Context

**Feature slug:** ku-confirm-20261218
**Date:** 2026-12-18
**Shaping session:** complete
**Scope:** Quick
**Domain types:** ORGANIZE

## Feature Boundary

This feature stamps a fresh confirm on two area concepts that source readers found held. It edits only `docs/knowledge/`.

## Locked Decisions

| ID | Decision | Rationale (only if it changes implementation) |
|----|----------|-----------------------------------------------|
| D1 | `bee knowledge confirm` stamps `workflow-state-prompt-work-record` and `advisor-protocol-consult-loop`; no concept text changes. | A source reader found 19 of 19 checkable claims in prompt-work-record held against `activity.rs` and `work.rs`, and 17 of 17 in consult-loop held against `worker-details.md` and `status_full/store.rs`. |
| D2 | consult-loop stays live. | The reader called it a paraphrase of `worker-details.md`, but `docs/specs/advisor-protocol.md:28-46` links every row to it; retiring it would orphan those rows. |
| D3 | prompt-work-record's Open Gaps states the stub-upgrade gap in the present: no skill line tells an agent when to run `bee work set`, and nothing renders a promoted card on a board. | `bee close` flagged the old Open Gaps bullet as a deferral with no trigger; `rg 'bee work set' skills` finds no line, and only `activity.rs`, `work.rs` and `registry_payload.json` name the work record. |

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/workflow-state/prompt-work-record.md | suspect | The concept D1 confirms. |
| docs/knowledge/areas/advisor-protocol/consult-loop.md | confirmed | The concept D1 confirms and D2 keeps. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/hooks/activity.rs` | The work record capture that prompt-work-record describes. |
| `packages/bee-rs/crates/bee/src/verbs/work.rs` | The `bee work show` and `bee work set` verbs. |
| `skills/bee-swarming/references/worker-details.md` | The advisor consult loop that consult-loop describes. |
