# Agent text ablation — Context

**Feature slug:** agent-text-ablation
**Date:** 2026-12-26
**Shaping session:** complete
**Scope:** Standard (repository tests, one script, agent-facing text, one evaluation)
**Request:** waggledance corr beehive-text-ablation-20261226, run-b057c4c640907d1e. The owner asks for an audit of all agent-facing text, for executable checks in place of text, and for a blinded evaluation that decides which text stays.
**Base:** main at b77249fe223791796398e2ad93f83c7170843185, release 2.139.0.

## Feature Boundary

Agent-facing text of this repository has an inventory, and each claim has a class. Rules that a program can check move to a program. Nine isolated runs of one real task compare the full text, the domain text and a minimal root. The text that fails the rule of D5 goes away on this branch. No merge, push, release or change of an installed project is part of this work.

## Locked Decisions

| ID | Decision | Rationale |
|----|----------|-----------|
| D1 | The work stays on branch wt/agent-text-ablation. The files that feature-map-dev changes stay as they are, unless the prune rule names one. | Another leader has 144 changed files with no commit. |
| D2 | New guards come first, each with a negative control. They are in all three arms. | The arms must differ in text only. |
| D3 | A creation log of a skill is a human record. One copy moves to docs/history/skill-creation-logs, and no skill tree ships it. | 57 KB of source text and 255 KB with the copies; no agent task needs it. |
| D4 | Arm A is the full original text. Arm B is the minimal root and the domain documents. Arm C is the minimal root. | The owner gave the three arms. |
| D5 | C is the incumbent. B replaces C only when the median of B is at least 2 points higher. Then A must beat the winner by at least 2 points. | The owner gave the threshold. |
| D6 | The manifest with the task, the probes, the order, the judge and the rules is written and hashed before the first run. No probe changes after that. | No change of the measure after a score is known. |
| D7 | A pinned test, a guard, a permission and a feature that a user starts by name stay. When one of them stops a removal, the report names it. | WORKSPACE_PROTOCOL.md keeps these changes for the owner. |
| D8 | The evaluation gives a result for a bundle, never for one file. | Nine runs of one task cannot separate files. |

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/workflow-state/bench.md | suspect | how an earlier benchmark kept its runs apart and counted tokens |
| docs/knowledge/patterns/20261224-a-shared-cargo-target-dir-runs-another-checkouts-program.md | active | the fault that the build guard stops |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/build.rs` | the build step that can refuse a wrong profile |
| `scripts/own-profile.sh` | the one door for cargo in a checkout |
| `packages/bee-rs/crates/bee/tests/rule_index_parity.rs` | which sentences of the leader text are pinned |
