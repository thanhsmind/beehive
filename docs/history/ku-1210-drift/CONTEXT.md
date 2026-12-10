# ku-1210-drift — Context

## Feature Boundary

A knowledge-upkeep run on 2026-12-10 found drift in two concepts. This feature corrects those two concepts in place. It changes no product code.

## Locked Decisions

- D1: `docs/knowledge/areas/decision-memory/audit-log.md` B2 names the closed audit kind set as 24 kinds and lists `policy`. Source: `KINDS` in `packages/bee-rs/crates/bee/src/audit.rs`.
- D2: `docs/knowledge/patterns/20260821-instruction-text-is-an-untested-code-path.md` does not say that the parity tests own a constant claim. The parity tests assert a few load-bearing tokens. No test ties `PROOF_RESULT_VALUES` in `finish_support.rs` to the prose.

### Agent's Discretion

The exact wording of each corrected sentence, in ASD-STE100.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/decision-memory/audit-log.md | suspect | Its kind count and list drifted from `KINDS`. |
| docs/knowledge/patterns/20260821-instruction-text-is-an-untested-code-path.md | unverified | One sentence overstates what the parity tests check. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/audit.rs` | The closed `KINDS` array, 24 entries. |
| `packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs` | `PROOF_RESULT_VALUES`, the four proof results. |
| `packages/bee-rs/crates/bee/tests/verification_contract_parity.rs` | Asserts load-bearing tokens, not `PROOF_RESULT_VALUES`. |
| `packages/bee-rs/crates/bee/tests/agents_block_render_parity.rs` | Asserts the rendered AGENTS block, not `PROOF_RESULT_VALUES`. |

## Canonical References

- Upkeep skill: `bee-knowledge-upkeep` (Revise: in place, headline first, grounded in the concept's own sources).

## Outstanding Questions

None.

## Deferred Ideas

- The instruction-text pattern has no `bee.anchors` and two non-path sources. A later upkeep run can add anchors.

## Handoff Note

Two docs-only cells: ku1210-a writes the corrections, ku1210-b checks them against the sources.
