# ku-1213-drift — Context

## Feature Boundary

A knowledge-upkeep run on 2026-12-13 read five concepts against their sources. Two concepts have drifted claims. This feature corrects them in place. It also confirms the concepts that held. It changes no product code.

## Locked Decisions

- D1: `docs/knowledge/areas/bee-herding/claude-session-transport.md` says that a missing, `failed` or `stopped` session row is `Gone` and that the run then ends as `died`. The poll loop counts absent reads. An `Alive` or `Unknown` read sets the count to zero. The run ends as `died` only after three absent reads in a row (`let liveness_died = if absent_reads >= 3 {` in `packages/bee-rs/crates/bee/src/herding/run.rs`; test `run_poll_loop_reports_died_after_three_consecutive_absent_reads`). The concept says this.
- D2: `docs/knowledge/patterns/20260821-instruction-text-is-an-untested-code-path.md` says that no test ties `PROOF_RESULT_VALUES` to the prose that lists its values. The test `every_site_teaching_the_proof_line_shows_a_qualified_result` in `packages/bee-rs/crates/bee/tests/proof_gate.rs` reads the constant as text and requires each listed teaching site's example proof line to hold one of its values. No test checks prose that lists the values, such as `.bee/verify/verify-app/features/cells-and-proof.md`. The concept says this, and adds `proof_gate.rs` to `bee.sources`.
- D3: The same pattern says the steer-command test asserts that it checked more than zero spans. The test asserts at least four (`assert!(checked.len() >= 4` in `packages/bee-rs/crates/bee/src/hooks/session_init.rs`). The concept says at least four.
- D4: `docs/knowledge/areas/advisor-protocol/blind-lanes-and-the-convergence-dossier.md` and `docs/knowledge/patterns/20260723-pinned-readonly-type-vs-execution-dispatch.md` held. The suspect grade came from commit 4e540d842, which deleted only the handoff-door check in `prepare.rs`. The area concept gets `bee knowledge confirm`. Each corrected area concept also gets `bee knowledge confirm` after the edit.

### Agent's Discretion

The exact wording of the corrected sentences, in ASD-STE100.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/bee-herding/claude-session-transport.md | suspect | The died rule is wrong. |
| docs/knowledge/patterns/20260821-instruction-text-is-an-untested-code-path.md | (pattern) | Two test claims are stale. |
| docs/knowledge/areas/advisor-protocol/blind-lanes-and-the-convergence-dossier.md | suspect | Held; needs confirm. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/herding/run.rs` | The absent-read count and the died decision. |
| `packages/bee-rs/crates/bee/src/herding/claude_session.rs` | Which listing rows are `Gone`. |
| `packages/bee-rs/crates/bee/tests/proof_gate.rs` | The proof-line teaching-site fence. |
| `packages/bee-rs/crates/bee/src/hooks/session_init.rs` | The steer-command span floor. |

## Canonical References

- Upkeep skill: `bee-knowledge-upkeep` (Revise: in place, headline first, grounded in the concept's own sources).

## Outstanding Questions

None.

<!-- bee:not-a-deferral: template heading; this feature defers nothing -->
## Deferred Ideas

None. The upkeep audit row names the concepts that this run did not pick.
<!-- /bee:not-a-deferral -->
