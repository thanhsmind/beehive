# Onboard upgrade safety — Delivery

Feature: onboard-upgrade-safety. Decisions: `docs/history/onboard-upgrade-safety/CONTEXT.md`.

## Concepts changed

- `docs/knowledge/areas/onboarding/skillstation-hub-skills-and-aliases.md`, new failed-read rule: a failed hub read keeps the installed hub layout, because a second upgrade must change nothing (D1).
- Same concept, hub mode rule: "a hub read that skips keeps every local copy" was not true after D1, so that sentence now covers only a hub that answers (D1).
- `docs/knowledge/areas/onboarding/release-identity-and-version-parity.md`, new R31: the marker files are plan items, so the applied list names every file that apply writes (D2).
- Same concept, new R32: a failed write is reported and the version does not move, because an upgrade that cannot write must say so (D3).
- Same concept, new R33: a missing version marker upgrades only proven-unchanged skills, so the project keeps the skills it changed (D4).
- Same concept, R29: the stamp is no longer written on every apply, and a tree with no marker is no longer always refused (D2, D4).
- Same concept, R15: it now points to R33 for a missing skill marker (D4).

## Live proof

One sandbox script ran against the released 2.136.0 binary and against the fix.

| Case | Released 2.136.0 | With the fix |
|------|------------------|--------------|
| Second apply, hub not readable | 52 `sync_skill` | 0 items |
| Next plan, hub readable | 52 `remove_skill`, 14 `skillstation_alias` | `up_to_date` |
| Apply on a read-only project | exit 0, `applied`, recorded version stays 2.135.0 | exit 1, `write_failed`, one `failed` row, recorded version stays 2.135.0 |
| Upgrade from 2.129.0 without marker files, two own skills | exit 1, `blocked_downgrade` | exit 0, `applied`, both own skills unchanged, each with a skipped row |

## Limits

- The patch release is not part of these cells. This record does not show that a release carries the fix.
- A skill root with a kept skill gets the render sidecar but no version marker. Each later upgrade shows the skipped rows again.
