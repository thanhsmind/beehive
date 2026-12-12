# ku-1212-spill — Context

## Feature Boundary

A knowledge-upkeep run on 2026-12-12 found one missing condition in one concept. This feature corrects that concept in place. It also confirms four concepts that held. It changes no product code.

## Locked Decisions

- D1: `docs/knowledge/areas/rust-runtime/output-spill.md` lists every condition that must be true for a run to spill. The list adds one condition: the current directory resolves to a bee work root, which is the main checkout or a valid linked worktree. The threshold and the spill file come from that work root. Source: `engage` in `packages/bee-rs/crates/bee/src/output_spill.rs`.
- D2: `areas/workflow-state/close-usage-record.md`, `areas/advisor-protocol/blind-lanes-and-the-convergence-dossier.md`, `areas/okf-profile/freshness-and-document-homes.md` and `areas/workflow-state/prompt-work-record.md` held against their sources. Each one gets `bee knowledge confirm`. The corrected concept also gets `bee knowledge confirm` after the edit.

### Agent's Discretion

The exact wording of the new condition, in ASD-STE100.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/rust-runtime/output-spill.md | suspect | The spill condition list misses the work-root condition. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/output_spill.rs` | `engage`, the conditions for a spill. |
| `packages/bee-rs/crates/bee/src/roots.rs` | `resolve_roots_core`, the work-root resolution. |

## Canonical References

- Upkeep skill: `bee-knowledge-upkeep` (Revise: in place, headline first, grounded in the concept's own sources).

## Outstanding Questions

None.

## Deferred Ideas

None. The upkeep audit row names the concepts that this run did not pick.
