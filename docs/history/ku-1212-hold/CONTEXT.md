# ku-1212-hold — Context

## Feature Boundary

A knowledge-upkeep run on 2026-12-12 read five suspect concepts against their sources. Four concepts have drifted claims. This feature corrects them in place. It also confirms the concept that held. It changes no product code.

## Locked Decisions

- D1: `docs/knowledge/areas/hook-runtime/token-economy-of-injected-context.md` says five optional sections drop when the preamble is over budget, and that `DROPPABLE` holds five. The code has six: `const DROPPABLE: [(&str, &str); 6]` in `packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs`. The concept says six.
- D2: `docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md` says the LEADER.md `## Trigger index` is a pointer list of at most ten lines. `packages/bee/LEADER.md` now holds one sentence there: pick the skill whose `Use when` matches, and `bee-figure-it-out` when no skill fits. It also holds the WORKSPACE_PROTOCOL.md pointer and the `agents-knowledge-before-code` rule. `## Route each task` seeds the session todo list from the numbered steps of the matched situation. The concept says this. The `agents-hold-handed-out-work` spoken line held.
- D3: `docs/knowledge/areas/workflow-state/sessions-lanes-and-identity.md` points `active_workers` at `verbs/cells/claims.rs`. It lives in `verbs/state_group/feature.rs`, with a status variant in `verbs/status_full/cells.rs`. The re-lane validation pointer names `workflows.rs:311-413` and `workflows.rs:405-412`. `HARD_GATE_ROUTE_FLAGS` and `triage_ladder_rank` are near line 388-413, `validate_route_lane_transition` starts near line 430, and the `demoted_at` carry-forward is inside that function. The concept names the files and functions, not stale line ranges.
- D4: `docs/knowledge/areas/onboarding/host-project-artifacts.md` puts `NO_TEST_VERIFICATION_OFFER` in `onboard/notices.rs`. It is defined in `onboard/templates.rs`; `declares_test` is in `onboard/notices.rs`. The concept says the nightly script reads the `drive --full` exit code contract. `skills/bee-deploying/references/nightly-drive.sh.template` writes FAIL for every non-zero exit and exits with the same code; it does not branch on exit 2. The concept says this.
- D5: `docs/knowledge/areas/bee-herding/thin-peer-boot.md` held. It gets `bee knowledge confirm`. Each corrected concept also gets `bee knowledge confirm` after the edit.

### Agent's Discretion

The exact wording of the corrected sentences, in ASD-STE100.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/hook-runtime/token-economy-of-injected-context.md | suspect | The DROPPABLE count is wrong. |
| docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md | suspect | The Trigger index shape is stale. |
| docs/knowledge/areas/workflow-state/sessions-lanes-and-identity.md | suspect | Two pointers are stale. |
| docs/knowledge/areas/onboarding/host-project-artifacts.md | suspect | A constant location and the nightly exit claim are wrong. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs` | The DROPPABLE section list. |
| `packages/bee/LEADER.md` | The Trigger index and Route each task text. |
| `packages/bee-rs/crates/bee/src/verbs/state_group/feature.rs` | `active_workers`. |
| `packages/bee-rs/crates/bee/src/verbs/state_group/workflows.rs` | Re-lane validation. |
| `packages/bee-rs/crates/bee/src/onboard/templates.rs` | `NO_TEST_VERIFICATION_OFFER`. |
| `skills/bee-deploying/references/nightly-drive.sh.template` | The nightly exit handling. |

## Canonical References

- Upkeep skill: `bee-knowledge-upkeep` (Revise: in place, headline first, grounded in the concept's own sources).

## Outstanding Questions

None.

## Deferred Ideas

None. The upkeep audit row names the concepts that this run did not pick.
