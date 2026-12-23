---
artifact_contract: bee-plan/v2
mode: high-risk
---

# Plan: Deep verify stage (draft, not ready for the gate)

## Summary

A normal change is tested only where it has an effect. Heavy checks become a separate job for a scheduled bot. The bot knows which commits it did not check yet.

Playbook: `skills/bee-planning/playbooks/feature/feature.md`.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The merge refuses a record whose commands are not the declared suite. | read | packages/bee-rs/crates/bee/src/verbs/worktree/full_suite.rs:58 | if recorded != declared.iter().map(String::as_str).collect::<Vec<_>>() { |
| 2 | Each code cell needs its own capped tester at close and merge. | read | packages/bee-rs/crates/bee/src/verbs/cells/proof.rs:121 | if !has_dependent_with_role_test(&all, id, true) { |
| 3 | The upkeep signal has one fixed list of kinds. | read | packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs:36 | const ALL_KINDS: [Kind; 6] = |

## Discovery

- `scripts/release.sh` runs the full local suite before the release commit, then waits for CI on that commit. Q3 covers CI.
- An old impacted run read the diff after the commit, selected 0 suites and capped false green. See `docs/knowledge/patterns/20260727-an-impacted-run-computed-after-the-commit-selects-nothing.md`. P1 and P4 answer it.
- bee had a generated impact registry and retired it with the Node runtime. The first choice is thus a short map in the config.
- `bee upkeep due` is read-only and exits 10 when a kind is due. A scheduler can use it as it is.
- `waggledance upkeep daily` names only knowledge and verify in its help.
- `rigor_floor` already raises the lane by path. It can carry the Q1 groups.

## Approach

1. **Data first.** A `test_impact` map in the config: path patterns to commands, and a list of shared paths. A `bee test` record with `scope`, `base`, `head`, `files`, `commands` and `full_reason`.
2. **Selection.** `bee test --affected --base <ref>` uses the map or falls back to the full suite. `--dry-run` prints the choice and runs nothing.
3. **Doors.** The merge computes the selection again for its own diff. It accepts a record only when the record covers that selection. `scripts/release.sh` uses the last release tag as the base.
4. **Tester.** One tester for each feature. Close and merge accept one capped tester that depends on every code cell.
5. **Deep job.** The skill `bee-deep-verify`, the upkeep kind `deep`, the audit kind `deep-verify`, and the mark of P7.
6. **Rules.** `packages/bee/LEADER.md`, `leader-detail.md`, bee-swarming, bee-planning, bee-hive and the knowledge concepts.

Rejected: a stage that runs at once after each release, because the owner wants a schedule. A mark in time, because it can skip or repeat code.

| Risk | Level | Answer |
|---|---|---|
| The map misses a test | HIGH | An unmatched file runs the full suite. CI is the last net if Q3 is yes. |
| No bot is set up, so nobody runs the deep job | MEDIUM | `bee upkeep due` and the session start show the unchecked range. |
| A project has no map | LOW | It keeps the full suite, as today. |

## Slices

| Slice | Result | Depends on |
|---|---|---|
| 1 | `bee test --affected` with a dry run and the fallback | — |
| 2 | Merge and release doors accept the affected record | 1, Q3 |
| 3 | One tester for each feature, and the deep-first groups | Q1 |
| 4 | Deep job: skill, due signal, mark, report, fault items | Q2 |
| 5 | Rule text, knowledge, a map for this repo, live proof | 1 to 4 |

## Open Questions

- Q1, Q2 and Q3 of CONTEXT.md.
- Does `waggledance upkeep run` dispatch a kind that it does not know? Ask the waggledance leader.
- How much time does the affected run save here? Measure it after 2.136.2 is out, so the build does not slow that release.
- Role assignments, cells and the test matrix come after the answers.

## Out of scope

- The Windows CI time.
- The sandbox write to `.bee/mailbox`.
- A release of this job.
