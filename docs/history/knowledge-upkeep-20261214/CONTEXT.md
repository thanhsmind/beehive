# Knowledge upkeep 2026-12-14 — Context

**Feature slug:** knowledge-upkeep-20261214
**Date:** 2026-12-14
**Shaping session:** complete
**Scope:** Quick
**Domain types:** ORGANIZE

## Feature Boundary

This feature corrects drift that a source reader proved in two knowledge concepts. It edits only `docs/knowledge/`.

## Locked Decisions

| ID | Decision | Rationale (only if it changes implementation) |
|----|----------|-----------------------------------------------|
| D1 | The project overview names `.claude-plugin/skills/` and `.codex-plugin/skills/` as the render targets of `bee dev render-skill-trees`, and `.claude/skills/` as the onboarding install target. | `skill_trees.rs:16-17`, `onboard/plan.rs:155` |
| D2 | The project overview says that the rendered skills have a drift test, not a `--check` form. | `skill_trees.rs:1107` holds the drift assertion; the file has no `--check` flag. |
| D3 | The dead-worker pattern says "its tests", not "its whole test file". | The trace `sup-11.json:61` says "its tests". |

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/project/overview.md | suspect | The concept that D1 and D2 correct. |
| docs/knowledge/patterns/20260827-a-dead-worker-has-the-code-and-is-missing-the-last-mechanical-step.md | unverified | The concept that D3 corrects. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/devtools/skill_trees.rs` | The render targets and the drift test of the plugin skill trees. |
| `packages/bee-rs/crates/bee/src/onboard/plan.rs` | The onboarding install path of each skill. |
