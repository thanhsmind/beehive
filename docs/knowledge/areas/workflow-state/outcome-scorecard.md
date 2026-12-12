---
type: bee.area
title: Workflow State — the per-feature outcome scorecard (`bee report outcomes --by-feature`)
description: "How `bee report outcomes --by-feature [--since]` scores each feature across rework, judge revisions, reaction coverage, cycle time, gate reopens, fix-first cells, and worker cost, where each metric reads its source, and why missing sources print `not recorded` instead of zero."
timestamp: 2026-11-17
bee:
  id: workflow-state-outcome-scorecard
  lifecycle: active
  areas: [workflow-state]
  required_context: [areas/workflow-state/overview.md]
  decisions: ["outcome-scorecard D1 (docs/history/outcome-scorecard/CONTEXT.md, 2026-11-17 — report_from_job carries reaction, skipped, unknowns, found, and stopped onto herded caps)", "outcome-scorecard D2 (docs/history/outcome-scorecard/CONTEXT.md, 2026-11-17 — every gate set appends a gate audit row; gate-bypass stays for auto)", "outcome-scorecard D3 (docs/history/outcome-scorecard/CONTEXT.md, 2026-11-17 — read-only per-feature scorecard with not recorded for missing sources and --since bound)", "outcome-scorecard D4 (docs/history/outcome-scorecard/CONTEXT.md, 2026-11-17 — optional top-level fixes_feature: <slug> on fix-first cells)", "factory-p0-numbers D4-D8 (docs/history/factory-p0-numbers/CONTEXT.md, 2026-12-12 — leader tokens, human interactions, job coverage and token outliers)"]
  sources: [outcome-scorecard cells osc-1/osc-1t/osc-2/osc-2t/osc-3/osc-3t/osc-4/osc-4c (docs/history/outcome-scorecard/plan.md, 2026-11-17), packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs, packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs, packages/bee-rs/crates/bee/src/verbs/state_group/set_gate.rs, packages/bee-rs/crates/bee/src/herding/run.rs, packages/bee-rs/crates/bee/src/verbs/drivers/close.rs]
  authoritative_for: "workflow-state: per-feature outcome scorecard metrics, sources, and missing-data rules"
  anchors: [packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs, packages/bee-rs/crates/bee/src/verbs/state_group/waiting_on.rs, packages/bee-rs/crates/bee/src/herding/run.rs, packages/bee-rs/crates/bee/src/verbs/drivers/close.rs, packages/bee-rs/crates/bee/src/audit.rs, packages/bee-rs/crates/bee/src/verbs/policy.rs, packages/bee-rs/crates/bee/src/verbs/cells/rigor_floor.rs]
  verified_at: 2026-12-12
  verified_commit: a9a4dbdb49c22d0a191bdf608c0ea6e9c6f39a64
---

# Workflow State — the per-feature outcome scorecard (`bee report outcomes --by-feature`)

Read when: reading or extending `bee report outcomes --by-feature`, checking why a scorecard metric prints `not recorded`, or tracing where rework, cycle time, gate reopens, fix-first counts, or worker cost come from.

## Purpose & Boundaries

`bee report outcomes --by-feature [--since <duration|ISO>]` scores each feature from existing store records so an owner can tell whether agent work is improving over time, without changing default `bee report outcomes` output or mutating any store file (outcome-scorecard D3). It is read-only and never refuses on missing or partial data: any metric whose source is absent prints `not recorded` (`null` in `--json`), never `0`, so an unmeasured feature is never mistaken for a zero-defect one.

## Metrics & Sources

| Metric | Source(s) | Rule / Missing-source boundary |
|---|---|---|
| `cells`, `rework rate`, `judge revision rate`, `reaction coverage` | `.bee/cells/` and `.bee/cells/archive/` | Rates divide by `cells` or judge records; `0` denominator yields `not recorded`. Herded caps carry `trace.reaction` via `report_from_job` (outcome-scorecard D1). |
| `cycle time` | `.bee/lanes/<feature>.json` `created_at` to `.bee/usage/<feature>.json` `closed_at` | Falls back to newest `trace.capped_at` when no close usage record exists; `not recorded` when `created_at` or both end stamps are absent. |
| `gate reopens` | `.bee/audit.jsonl` rows of kind `gate` or `gate-bypass` whose note contains ` set to false` | Counts `gate` rows (outcome-scorecard D2); reads `gate-bypass` only when a feature has no `gate` rows so auto sets with both rows are not double-counted. |
| `fix-first cells` | Top-level `fixes_feature: <slug>` on cells (outcome-scorecard D4) | Counts cells naming this feature; `not recorded` when no cell in the store carries `fixes_feature`. |
| `cost` (`cost_usd`, `total_tokens`) | `.bee/mailbox/*/job.json` `usage` where `feature` matches | `cost_usd` is summed across matching jobs with a non-null `cost_usd`; it is `not recorded` when no matching job has one. `total_tokens` is summed the same way across jobs with `total_tokens`. `cost_usd` is `null` for Claude jobs and `0` for zero-priced provider rows (factory-p0-numbers D2); what each means is in [job-usage-and-cost-basis.md](../bee-herding/job-usage-and-cost-basis.md). |
| `leader tokens` | `.bee/usage/<feature>.json` `totals.main.total` plus `totals.subagents.total` (factory-p0-numbers D4) | `not recorded` when the close usage record is absent or carries neither total. |
| `human interactions` | `.bee/audit.jsonl`: `gate` rows whose note names an actor other than `auto`, `owner-input` rows, `waiting-on` rows (factory-p0-numbers D5) | Text and JSON name each part. `not recorded` only when the audit file is absent. A waiting-on mark is overwritten and cleared, so `state waiting-on set` appends the `waiting-on` audit row as the only history. |
| `jobs with usage / role / cell` | `.bee/mailbox/*/job.json` `usage`, `role`, `cell_id` where `feature` matches (factory-p0-numbers D7) | Share of the feature's jobs; `not recorded` when the feature has no jobs. `role` is the value of the `--role` flag of `bee herding run`; a run without the flag writes `role: null`. |
| `--outliers` (token outliers) | `.bee/mailbox/*/job.json` `usage.total_tokens` grouped by `role` (factory-p0-numbers D6) | A separate listing, not a scorecard column: names each outlier job, and names roles skipped for fewer than 8 jobs that have a role and a `total_tokens` above zero. Details below. |

- **Token outliers (factory-p0-numbers D6).** `bee report outcomes --outliers [--json] [--feature]` is a flag on this verb, not a verb. Per role, a job is an outlier when ln(total_tokens) is above the role mean plus 3 population standard deviations; roles with fewer than 8 jobs that have a role and a `total_tokens` above zero are named as skipped. Tokens, not dollars, because Claude jobs carry `cost_usd` null. Jobs without a role are not grouped. Guess: with 8 to 10 jobs the 3-deviation bound cannot be exceeded, so a role needs about 11 jobs before it can flag anything.
- **Filtering & ordering (outcome-scorecard D3).** `--since <7d|48h|ISO>` keeps features whose lane `created_at` is at or after the bound (dropping features with no lane `created_at`). Rows sort oldest-first, and the header pairs closed feature count beside the overall rework rate so throughput and rework stay visible together.

## Policy ladder reads the same outcomes

`bee policy report [--json]` (policy-ladder D2-D5, D9) gives each repo `rigor_floor` row a verdict from the outcomes this concept describes: fix-first cells, P1 review findings and `Revert` commits are incidents; closed features whose cells touch the row glob are clean runs. It reads at read time and writes nothing, and an absent source prints `not recorded`. The window and loosen threshold come from the config keys `policy_window_days` and `policy_loosen_after`; find the defaults in the policy module named under Pointers.

The full ladder is in [policy-ladder.md](policy-ladder.md).

`bee policy apply` (D6, D7) is the only writer. `--tighten` is open to the agent because raising a floor is safe, and it writes only rows found in the tracked `.bee/config.json`: a row that lives in another config layer is skipped, never duplicated. It is idempotent because a written row's `since` moves past the incident that caused it. `--loosen` is the owner's gesture (decision 66c4c251): it needs the owner's words, refuses a permanent, owner_first or built-in row and any row whose verdict is not `loosen`, and no `gate_bypass` level skips it. It writes the config row first, then the decision and the audit row, so a refusal never leaves a record of a change that did not happen.

## Rejected Options

- **Git commit dates for cycle time:** rejected because squash merges and rebases rewrite commit timestamps; lane `created_at` and usage `closed_at` stay inside `.bee/`.
- **Stored scorecard at `bee close`:** not built (option B); the owner chose read-time derivation, which writes nothing.
- **Inferring fix-first cells from titles:** rejected as guesswork; explicit `fixes_feature` on the cell (outcome-scorecard D4) keeps the count exact.

## Pointers (implementation)

- Scorecard computation and formatting: `packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs` (`read_inputs`, `scorecard`).
- Policy ladder verdicts: `packages/bee-rs/crates/bee/src/verbs/policy.rs` (`build` is the pure verdict fn; `read_inputs` is the shell); row parsing in `packages/bee-rs/crates/bee/src/verbs/cells/rigor_floor.rs` (`floor_rows`).
- Herded cap reaction carry: `packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs` (`report_from_job`).
- Gate audit row writer: `packages/bee-rs/crates/bee/src/verbs/state_group/set_gate.rs`.
- Job usage stamp: `packages/bee-rs/crates/bee/src/herding/run.rs`; close usage record: `packages/bee-rs/crates/bee/src/verbs/drivers/close.rs`.
