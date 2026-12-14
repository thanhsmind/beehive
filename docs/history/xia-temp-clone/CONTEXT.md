# Xia can read its temp clone — Context

**Feature slug:** xia-temp-clone
**Date:** 2026-12-14
**Shaping session:** complete (owner request, decision 03c0d662)
**Scope:** Quick (one guard predicate, its tests and one knowledge bullet)
**Domain types:** RUN

## Feature Boundary

A xia session cloned a public repo into the system temp dir to read it.
The cross-project guard refused every read of that clone, and the owner
had to edit `guards.cross_project_allow` by hand. After this feature, the
guard allows reads of a plain git clone under the temp dir. A bee project
under the temp dir stays guarded. Nothing else in the guard changes.

## Locked Decisions

| ID | Decision | Rationale (only if it changes implementation) |
|----|----------|-----------------------------------------------|
| D1 | A root strictly below the canonical system temp dir that holds `.git`, does not hold `.bee/onboarding.json`, and is not a waggledance-registered root is not another project. Read, Glob, Grep and Bash reads of it are allowed with no `guards.cross_project_allow` entry. (03c0d662) | Narrows cross-project-guard D1 (cc1d4957); a fresh clone is not a live project that another leader owns. |
| D2 | A root under the temp dir that holds `.bee/onboarding.json` stays refused, and a `.git`-only root outside the temp dir stays refused. The refusal text, HOME and `/` boundaries, and the D4 exemptions of cross-project-guard stay unchanged. (03c0d662) | Keeps bee sandboxes and live projects in temp guarded. |
| D3 | The guard spawns no new process for a path outside the temp dir. The registry check runs only for a candidate that already passed the temp and marker tests. (03c0d662) | The guard runs on every Read and Bash call. |

Supersession notes (after the lock, decisions in the log):

- D1 and D3 registry clause dropped (decision f6c0dcb7): the predicate does not read the waggledance registry. A registered project holds `.bee`, so the `.bee` limit below refuses it.
- D1 marker widened (decision 03b05d7d): the exemption needs a `.git` directory and no `.bee` directory of any content. A `.git` file (linked worktree) is also refused.

### Agent's Discretion

- The name and shape of the predicate, provided it is one pure function on `Scope` used at both return sites of `other_root`.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/hook-runtime/write-guard-request-shapes.md | suspect | Its "Cross-project refusal" section states ownership D1, the temp boundary and the D4 exemptions that this feature narrows. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/hooks/write_guard/cross_project.rs` | `Scope::other_root` finds the other-project root; `is_boundary` already skips the temp dir itself. |
| `packages/bee-rs/crates/bee/src/hooks/write_guard/tests.rs` | The `cross_project_*` cases pin the guard behavior. |
