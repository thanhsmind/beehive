# ku-1212-drift — Context

## Feature Boundary

A knowledge-upkeep run on 2026-12-12 found drift in one concept and missing facts in a second concept. This feature corrects those two concepts in place. It also confirms three concepts that held. It changes no product code.

## Locked Decisions

- D1: `docs/knowledge/areas/workflow-state/outcome-scorecard.md` says that `cost` sums `cost_usd` only across matching jobs with a non-null `cost_usd`, and prints `not recorded` when no such job exists. It says that `tokens` sums `total_tokens` the same way. Source: `job_cost` and `job_tokens` in `packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs`.
- D2: The same concept says that `--outliers` counts only jobs that have a `role` and a `total_tokens` above zero, and that a role with fewer than 8 such jobs is skipped. Source: `outliers` and `OUTLIER_MIN_JOBS` in `packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs`.
- D3: The same concept says that `role` in job.json is the value of the `--role` flag of `bee herding run`, and that a run without the flag writes `role: null`. Source: `packages/bee-rs/crates/bee/src/herding/run.rs`.
- D4: `docs/knowledge/areas/bee-herding/claude-session-transport.md` says that the door command carries `--role "<role>"` after `--feature` and before `--session-model`. Source: `claude_session_command` in `packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs`.
- D5: The same concept says that a claude-session run writes the token totals of its transcript into `usage` in its job.json when the round ends, and writes `usage_unavailable` when the transcript is missing. It links to `job-usage-and-cost-basis.md` for the meaning of the values. Source: `write_job_usage` and `claude_session_usage` in `packages/bee-rs/crates/bee/src/herding/run.rs`.
- D6: `areas/project/overview.md`, `areas/workflow-state/workspace-protocol.md` and `areas/bee-herding/thin-peer-boot.md` held against their sources. Each one gets `bee knowledge confirm`. The two corrected concepts also get `bee knowledge confirm` after the edit.

### Agent's Discretion

The exact wording of each corrected sentence, in ASD-STE100.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/workflow-state/outcome-scorecard.md | suspect | Two rules drifted; the role source is missing. |
| docs/knowledge/areas/bee-herding/claude-session-transport.md | suspect | The door command and the job usage write are missing. |
| docs/knowledge/areas/bee-herding/job-usage-and-cost-basis.md | suspect | The home of the cost_basis meaning; the two edits link to it. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs` | `job_cost`, `job_tokens`, `outliers`, `OUTLIER_MIN_JOBS`. |
| `packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs` | `claude_session_command`, the door command. |
| `packages/bee-rs/crates/bee/src/herding/run.rs` | `write_job_usage`, `claude_session_usage`, the `role` field. |

## Canonical References

- Upkeep skill: `bee-knowledge-upkeep` (Revise: in place, headline first, grounded in the concept's own sources).

## Outstanding Questions

None.

## Deferred Ideas

- `blind-lanes-and-the-convergence-dossier.md` and `freshness-and-document-homes.md` are suspect and loaded 5 or more times. Trigger: the next upkeep run.
