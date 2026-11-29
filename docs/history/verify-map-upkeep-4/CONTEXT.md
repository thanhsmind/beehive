# verify-map-upkeep-4 — context

The 2026-11-29 `bee-verify-upkeep` pass over `.bee/verify/verify-app/`. The
pass was due with reason `release_since_last_run` (tag v2.124.0 is newer than
the 2026-11-25 run). Scope is the verification skill's own source tree and its
rendered runtime copies. No product code changes.

## Locked Decisions

| # | Decision | Why |
|---|---|---|
| D1 | `fixtures/role-plan-v2.md` carries a role `test` cell `demo-note-3` that depends on `demo-note-2`, and its `test-and-live-proof` stage is `required`. | Since commit 4409bd0c6 `gate --preview` refuses a code cell with no dependent test cell, so `drive --full` failed `semantic-role-routing` before it reached `role_plan_roster_stale`. The fixed fixture was driven live: stale refusal, digest copy, preview with 19 stages, Gate 2 approve. |
| D2 | Map corrections fix only claims proven wrong by a live drive or a cited source line. Omitted sub-behaviours stay out unless a recipe needs them. | Same rule as verify-map-upkeep-3 D5: the unit of rigor is the feature, not every bullet. |
| D3 | A stale `file:line` anchor in a feature file is replaced by the file name alone, without a line number. | The feature entry contract keeps implementation detail out of the map; line numbers drift on every refactor. |

## Product gaps found (reported, not fixed here)

- The herded read-only worker guard refuses an `rg` pattern that holds a `|` alternation and reads the next word as a command. Three of thirteen source-wave digests stopped blocked. Filed as thanhsmind/beehive#181. The 2026-11-25 pass saw the same refusal.
- `bee worktree merge`'s `WORKTREE_MERGE_UAT_CONFIG_INVALID` FIX text says removing both uat keys gives the default `"merge"`, but `uat_stop_config` returns `Close` when both keys are absent.
- The Pi `herding_transport` doctor row never reports an invalid `herding.transport` while every `team.pi` slot is a Pi agent on `--no-pane`; the unknown outcome needs a non-Pi slot, which this pass did not reach because the config guard refuses a Bash edit of a sandbox `.bee/team.json`.

<!-- bee:no-read-set: harness and doc upkeep; the read set is the feature map itself -->
