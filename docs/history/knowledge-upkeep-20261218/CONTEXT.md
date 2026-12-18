# Knowledge upkeep 2026-12-18 — Context

**Feature slug:** knowledge-upkeep-20261218
**Date:** 2026-12-18
**Shaping session:** complete
**Scope:** Quick
**Domain types:** ORGANIZE

## Feature Boundary

This feature corrects drift that source readers proved in knowledge concepts. It edits only `docs/knowledge/`.

## Locked Decisions

| ID | Decision | Rationale (only if it changes implementation) |
|----|----------|-----------------------------------------------|
| D1 | The audit log concept says that the closed kind set has 27 kinds, and names `cap-proof-would-refuse` as the 27th kind. | `audit.rs:6` declares `KINDS: [&str; 27]`; `audit.rs:33` adds the kind; `handlers_close.rs:977` writes it. |
| D2 | The audit log concept says that `bee upkeep due` has six kinds, and that `ci` is the sixth, with audit kind `ci-upkeep`. | `upkeep_group.rs:36` `ALL_KINDS: [Kind; 6]`; `upkeep_group.rs:75` maps `Kind::Ci` to `ci-upkeep`. |
| D3 | The audit log concept and the CI check concept state as a fact that `ci-upkeep` is not in `KINDS`, so `bee audit log --kind ci-upkeep` refuses. | `audit.rs:6-34` has no `ci-upkeep`; `verbs/audit.rs:40` refuses a kind that is not in `KINDS`. |
| D4 | The freshness concept says that a pattern has no grade and is never seeded, but a pattern can carry `bee.anchors`, and `bee knowledge confirm` stamps it. | `freshness.rs:599` loads `areas/` and `patterns/` for confirm; `freshness.rs:471` seeds areas only. |

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/decision-memory/audit-log.md | suspect | The concept that D1, D2 and D3 correct. |
| docs/knowledge/areas/okf-profile/freshness-and-document-homes.md | suspect | The concept that D4 corrects. |
| docs/knowledge/areas/verify-pipeline/ci-check-release-and-merge-gate.md | unverified | The concept that D3 changes from a guess to a fact. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/audit.rs` | The closed audit kind set. |
| `packages/bee-rs/crates/bee/src/verbs/audit.rs` | The refusal of an unknown audit kind. |
| `packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs` | The upkeep kinds and their audit kinds. |
| `packages/bee-rs/crates/bee/src/verbs/knowledge/freshness.rs` | The concepts that seed and confirm can touch. |
