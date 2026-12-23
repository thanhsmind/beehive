# Onboard upgrade safety — Context

**Feature slug:** onboard-upgrade-safety
**Date:** 2026-12-23
**Shaping session:** complete (owner request sup-20261223-e94d; the leader locked the contracts below)
**Scope:** Standard (bugfix, one area: `bee onboard`)
**Domain types:** RUN

## Feature Boundary

Three upgrade defects of 2.136.0 end. A second upgrade changes nothing. An upgrade that cannot write says so. A project with a missing skill marker file can upgrade, and keeps the skills it changed itself. A patch release carries the fix.

## Reproduction on the released 2.136.0 binary

One throwaway repo with `skillstation.principles: hub`:

- Hub readable, second plan: 0 items. Hub not readable, same repo: 52 `sync_skill`. Hub readable again: 52 `remove_skill` and 14 `skillstation_alias`.
- Read-only repo, apply: exit 0, status `applied`, and `.bee/onboarding.json` still says 2.135.0.
- Marker files removed: status `blocked_downgrade`, "never forceable".

`skillstation` reads the hub only when `SKILLSTATION_WORKSPACE` is set or the folder is connected. Without it each read fails with "This folder is not a hub or a connected project."

## Locked Decisions

| ID | Decision | Store id |
|----|----------|----------|
| D1 | A failed hub read keeps the hub layout that is already installed: no sync, removal or alias for a hub-served skill in `.claude/skills`. With no bee alias on disk, local copies install as before. | a4aca40f |
| D2 | The two marker files of each repo skill root are plan items (`write_skill_stamp`), so the applied list names every file that apply writes. | 124c7b36 |
| D3 | A write that fails in the project gives exit 1, status `write_failed`, a reason and `failed` rows. The recorded version does not move. A user-home failure is a skipped row. | 00cb9fd8 |
| D4 | A missing version marker uses the version in `.bee/onboarding.json`. Only skills proven unchanged are synced or removed. Other skills stay, each with a skipped row. With no proof source, onboard refuses and names the remedy. | 3a6a894a |

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/onboarding/skillstation-hub-skills-and-aliases.md | confirmed | States hub mode, aliases and the fallback to local copies. |
| docs/knowledge/areas/onboarding/release-identity-and-version-parity.md | suspect | States the downgrade guard and the version markers. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/onboard/plan.rs` | `compute_plan` picks hub or local sources and builds the plan. |
| `packages/bee-rs/crates/bee/src/onboard/skills.rs` | `compute_skill_sync_target` reads the marker; `apply_sync_skill` and `apply_remove_skill` write. |
| `packages/bee-rs/crates/bee/src/onboard/apply.rs` | `apply_plan` runs each item and writes the marker files. |
| `packages/bee-rs/crates/bee/src/onboard/mod.rs` | `run_inner` builds the payload and the exit code. |
| `packages/bee-rs/crates/bee/src/onboard/migration.rs` | `apply_worktree_migration` moves coordination records. |
