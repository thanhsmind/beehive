# Xia temp clone route for every bee host — Context

**Feature slug:** xia-temp-rollout
**Date:** 2026-12-14
**Shaping session:** complete (owner request, decision ef615872)
**Scope:** Quick (one skill reference, one shared playbook, one refusal sentence)
**Domain types:** RUN

## Feature Boundary

Feature xia-temp-clone made the guard allow a plain git clone under the temp dir. The bee binary ships that rule to every host. The skill, the shared playbook and the refusal text still tell the agent to ask the user for a hand edit. After this feature, all three teach the temp clone route, so a xia in any project that deploys bee works with no config edit. Release stays the owner's call.

## Locked Decisions

| ID | Decision | Rationale (only if it changes implementation) |
|----|----------|-----------------------------------------------|
| D1 | `skills/bee-researching/references/port-protocol.md` step 2 Source recon: clone the external repo into a fresh dir made by `mktemp -d` (never under the project and never under `.bee/tmp/`), record the SHA, and read the clone there. (ef615872) | The guard allows a `.git`-only root under temp (xia-temp-clone D1). |
| D2 | `packages/bee/playbooks/cross-project.md`: the research sentence names the temp clone route first; `guards.cross_project_allow` stays only for a repo that must be read in place. (ef615872) | |
| D3 | The guard refusal research sentence says the same as D2, per contract dd5fe2a7. The prefix, the root and the waggledance remedy stay unchanged. | |

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/hook-runtime/write-guard-request-shapes.md | suspect | Its cross-project section states the refusal text and the temp clone exemption. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/hooks/write_guard/cross_project.rs` | `fn refusal` builds the refusal text. |
| `packages/bee-rs/crates/bee/src/hooks/write_guard/tests.rs` | Line 8087 pins the current research sentence. |
