# upkeep-release-decoupled — CONTEXT

PBI: p-489e8498. Lane: small. Owner request, 2026-12-01: knowledge and verify
upkeep ran after every release in every project, took a long time and slowed
development. The owner said: "tách hết ra rồi release" (decouple all of it,
then release).

## Locked decisions

- **D1** (decision 47399e3a): A new release tag never makes the knowledge or
  verify upkeep item due. `bee upkeep due` still reports
  `release_since_last_run`, under `info` only. The waggledance tick therefore
  dispatches no upkeep after a release. `never_run` and the knowledge signals
  (`reported_wrong`, `orphan`, `suspect_loaded`) still set due. The owner
  schedules upkeep runs at a time they choose.

## Out of scope

- The fix-at and curator items. They do not use the release signal.
- A scheduler in bee. bee owns no scheduler.
- The frontmatter `description` of the two upkeep skills.
