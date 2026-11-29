# CONTEXT: plan-tester-pairing

## Ask

The owner wants the plan checked against the standard right after it is
drafted: every step carries its verification, and a missing step is found
before the plan is approved, never after the work is done. Seen on
2026-11-29 in anphabe-goglbe: plan v2 had no tester cell, the work ran,
`bee worktree merge` refused, and the fix cost plan v3 plus a second
approval.

## Red

The pairing rule (a non-test cell needs a capped `role: test` cell that
depends on it) refuses only at the end: `feature_proof_check` in
`verbs/cells/proof.rs` feeds the merge and close doors. `bee cells add`
prints a stderr WARNING after approval (`emit_tester_pairing_warnings`).
`bee gate --preview` parses the cell packet (`parse_plan_packets`) and
requires `verify` on every cell, but never checks pairing. `bee plan
check` never reads the cell packet.

## Locked decisions

- **D1** (19473953): `bee gate --preview` refuses a cell packet in which
  any non-test cell has no `role: test` cell in the same packet whose
  `deps` name it. The refusal lists each unpaired cell id and a FIX line.
- **D2** (843b3424): `bee plan check` validates the cell packet with the
  same parser the preview uses, pairing included, and reports each
  problem as a `cells` finding.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/workflow-state/cells-authoring-and-revision.md | suspect | the cell packet fields the preview validates |
| docs/knowledge/areas/workflow-state/gates.md | suspect | what plan check and the preview report today |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/verbs/state_group/plan_packets.rs` | how the preview parses and validates the cell packet |
| `packages/bee-rs/crates/bee/src/verbs/plan_group.rs` | which findings plan check reports |
| `packages/bee-rs/crates/bee/src/verbs/cells/proof.rs` | the pairing rule the merge and close doors enforce |

## Proof

The related unit tests in `plan_packets.rs`, `plan_group.rs` and
`tests/gate_preview.rs`, then `bee test` once in the worktree before
merge.

## Out of scope

Tiny and small lanes write no plan.md and run no preview; for them the
`cells add` warning and the merge door stay the only pairing checks.
