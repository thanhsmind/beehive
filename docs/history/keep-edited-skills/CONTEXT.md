# Keep edited skills — Context

**Feature slug:** keep-edited-skills
**Date:** 2026-12-23
**Shaping session:** complete (owner request sup-20261223-71c4; the leader locked the contracts below)
**Scope:** Standard (bugfix, one area: `bee onboard`)
**Domain types:** RUN

## Feature Boundary

An upgrade keeps each bee skill that the project edited and names it, in the dry run and in the apply. A skill that the project did not edit still upgrades. A second upgrade changes nothing. The rule covers copies, links to the Skillstation hub, and the switch between them.

## Reproduction on the released 2.136.1 binary

One throwaway project, installed from tag v2.135.0, with its version markers in place. Two skills got one more line: `bee-hive` and `bee-fanout`. Then an upgrade from tag v2.136.1:

- Dry run: `sync_skill bee-fanout`, `sync_skill bee-hive`, and `skills.skipped` is empty.
- Apply: `applied`, recheck `up_to_date`, `skills.skipped` is empty. Both added lines are gone.

Cause: `unmarked::protect` filters its targets with `t.unmarked.is_some()`. The proof that a skill is unchanged thus runs only for a root with no version marker.

## Locked Decisions

| ID | Decision | Store id |
|----|----------|----------|
| D1 | In every repo skill root, with or without a marker, onboard syncs or removes only skills proven unchanged. Each other differing skill stays and has one `{skill, target, reason}` row in `skills.skipped`. A design-only sync follows the same rule. | 65cb694b |
| D2 | Proof is the sidecar row, the engine tag of the version that the root records, or a mix of tag files and new source files. A CRLF copy is equal. With a marker and no proof source, differing skills stay and are named. With no marker and no proof source, onboard refuses as before. | c39d1647 |
| D3 | A root with a kept skill also gets its version marker. The sidecar lists only content that bee owns on disk, picked design skills included. | e5b58b05 |
| D4 | A hub link is unchanged when it matches its `links` row in the sidecar, or, with no row, when it equals a known bee alias text. An edited link stays and is named. | 8d5da2fa |
| D5 | An owner takes the bee version by deleting that skill folder and running the upgrade again. The text output and the installer show one kept line for each row. | ec436070 |
| D6 | When two repo skill roots are one real folder, onboard manages it one time, for the last root in target order. The other roots plan nothing. | 54a92784 |
| D7 | An installer clone also fetches the release tag of the bee version that the target project records. A failed fetch changes nothing. | 398567e4 |

## Limits

- The legacy skill home of the user (`~/.claude/skills`) is not in this work.
- A link with no `links` row, in an engine with no tag, cannot show an edit of its description alone.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/onboarding/skillstation-hub-skills-and-aliases.md | confirmed | States hub mode, aliases and the fallback to local copies. |
| docs/knowledge/areas/onboarding/release-identity-and-version-parity.md | suspect | R31 to R33 state the markers and the kept skills. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/onboard/unmarked.rs` | `protect` keeps a skill that is not proven unchanged. |
| `packages/bee-rs/crates/bee/src/onboard/skills.rs` | `compute_skill_sync` and `compute_design_sync` build the targets. |
| `packages/bee-rs/crates/bee/src/onboard/plan.rs` | `compute_plan` joins targets, aliases and kept rows. |
| `packages/bee-rs/crates/bee/src/onboard/apply.rs` | `wanted_skill_stamps` builds the marker files. |
| `packages/bee-rs/crates/bee/src/verbs/skillstation_group.rs` | `render_alias` and `write_alias` make a link. |
