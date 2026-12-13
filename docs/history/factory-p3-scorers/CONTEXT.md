# factory-p3-scorers — Context

## Feature Boundary

This is phase P3 of the factory plan (`docs/history/research/warp-self-improving-factory-plan.md` § "Gap 1 design — scoring in two layers" and § "P3 (r1: P2) — Three small scorers", PBI `p-970b9f17`). bee scores work in two layers: L0 checks from its stores (no LLM, every eval run) and L1 scorers (LLM, sampled, calibrated, at most once in 24 hours). The eval upkeep run of phase P1 (`factory-p1-eval-upkeep`) runs both. Phase P4 (close the loop) is a separate feature.

The owner waived the phase exit-check waits on 2026-12-13 (decision `101d1bac`). P1 merged the same day (`factory-p1-eval-upkeep`).

## What exists today

A read-only gather (job `job-1797138050816-3941019-1`, report in `.bee/mailbox/` of the main checkout) counted the stores on 2026-12-13:

- `.bee/logs/errors.jsonl` has 457 `bee-error/1` rows. `cell` is set on 0 rows, `job` on 8, `session` on 265. No writer sets `cell` (`errors.rs:210-291`). Herded workers run with `BEE_HERDING_JOB_ID` in their environment, and `.bee/mailbox/<job>/job.json` holds `cell_id` on 1124 of 2192 jobs.
- `.bee/logs/tools.jsonl` and `timings.jsonl` hold no command text and no job or cell id, so a green run of a cap proof command cannot be matched to a worker. The cap writes `trace.verify_command`, `verify_output` and `verify_passed` on the cell (`verbs/cells/trace.rs:29-40`).
- Gate reopens are audit `gate` or `gate-bypass` rows whose note holds " set to false" (`report_outcomes.rs:748-756`, 94 rows). Fix-first is `trace.fix_first` on a cell. Job stalls are `stall_reason` in `job.json` (77 jobs).
- The only per-role outlier line is on tokens, not cost: `outliers()` in `report_outcomes.rs:915-947` (ln tokens above mean + 3 sd per role, at least 8 jobs). 257 of 2192 jobs carry `usage.cost_usd`.
- Judge verdicts live in cell `trace.semantic_judge[]` with `PASS` or `NEEDS_REVISION` (archived cells: 55 with a NEEDS_REVISION, 415 with a PASS). Rework is `trace.reopened_for_rework` / `trace.reopened_at`.
- `bee dispatch prepare --kind reviewer --role scorer` is refused today (`role_not_configured`); role models are governed config that only the owner edits. `--kind reviewer --role review` resolves.

## Locked Decisions

- D1: Every error-ledger row that has no `job` takes it from `BEE_HERDING_JOB_ID` when that variable is set. The reader maps a row's `job` to `cell`, `role` and `feature` through `.bee/mailbox/<job>/job.json` when the row lacks them. Old rows stay as written.
- D2: One score row, `bee-score/1`, in `.bee/scores.jsonl`: `schema`, `ts`, `layer` (`L0` or `L1`), `check` (the L0 check or L1 scorer id), `scope` (`cell`, `feature`, `session` or `job`), `subject` (the id), `feature`, `label`, `score` (0..1), `passed`, `reason`, `rubric_sha` and `model` (L1 only, else null), `run` (the eval report stamp, a backfill stamp or a calibration id), `calibration` (bool). One module owns the type and the one append writer. A verb is the only writer.
- D3: Five L0 checks, each a pure function over parsed store data. Each gives `pass`, `fail` or `insufficient_evidence`; `insufficient_evidence` rows never count in a pass rate.
  - `no-flail` (cell): fail when one fingerprint has 3 or more ledger rows tied to the cell (D1). Insufficient when the cell has no herded job.
  - `clean-close` (feature): pass when the feature has 0 gate reopens, 0 cells with `trace.fix_first`, and 0 of its jobs with a `stall_reason`.
  - `proof-recorded` (cell, roles `code` and `test`): pass when `trace.verify_passed` is true, `trace.verify_command` equals the cell `verify`, and `trace.verify_output` is not empty. This replaces the plan name `proof-ran`: the stores cannot show the command running, only the recorded proof.
  - `no-guard-fight` (session): fail when a session has two or more `guard-deny` rows with the same code. Scope is the session because guard rows carry no job.
  - `tokens-in-band` (job): pass when the job's total tokens are at or below its role's outlier line from `outliers()`; insufficient when the role has fewer than 8 jobs with usage or the job has no usage. This replaces the plan name `cost-in-band`: no cost line exists.
- D4: L0 rows are unique per (`check`, `subject`). `bee eval run` scores the features closed in its window (cells, jobs and sessions of those features; sessions from ledger rows in the window) and appends only pairs not yet scored. `bee eval backfill --since <ts> [--dry-run] [--json]` does the same for features closed since `<ts>`, with run `backfill-<stamp>`. Both are idempotent. `--dry-run` writes nothing.
- D5: An L1 scorer is a file `.bee/scorers/<id>.md` with frontmatter `id`, `scope` (cell roles), `labels` (each `value`, `description`, `score`), `passing_score`, `sampling_rate`, `self_improvement` (false), and a rubric body that asks for a 1-3 sentence reason naming the dominant waste, a rough count and the fixable cause. Every scorer has the label `insufficient_evidence` at the passing score. `rubric_sha` is the first 12 hex of sha256 over the file bytes. Two scorers ship: `test-quality` (scope `test`, sampling 0.5) and `efficiency` (scope `code`, `test`, `docs`, sampling 0.2).
- D6: `bee scores record --scorer <id> --subject <cell> --label <value> --reason <text> --model <name> [--run <id>] [--calibration]` appends one L1 row. It refuses an unknown scorer, an unknown label or an empty reason; it takes `score` from the label, sets `passed` from `passing_score`, and computes `rubric_sha` now. `bee scores record --from-text <path>` records every fenced `json score` block in a reviewer reply in one call.
- D7: Calibration. `.bee/scorers/<id>/calibration.jsonl` holds rows `{cell, label, by, ts}` (`by` is `leader` or `owner`), written by `bee scores calibration add --scorer <id> --cell <id> --label <value> [--by owner]`. `bee scores calibration status --scorer <id> [--json]` compares the newest `calibration: true` L1 row per labeled cell for the current `rubric_sha` with the labels. The scorer is `calibrated` when 20 labeled cells have a current row, at least 16 agree, and at most 2 cells labeled passing are scored failing. Else it is `uncalibrated` with the numbers. A rubric edit changes `rubric_sha`, so old rows stop counting. The status also prints how many labels have `by: owner`.
- D8: One L1 step. `bee eval run` reports `l1: {allowed, scorers: [{id, rubric_sha, status, sample}]}`. `sample` lists cells of the window's closed features whose role is in the scorer scope, picked when the first 8 hex of sha256(cell id, scorer id) read as a fraction fall below `sampling_rate`; it is empty when the step is not allowed or the scorer is not calibrated. The skill sends one reviewer dispatch per scorer per step (`bee dispatch prepare --kind reviewer --role review`), with the rubric and the evidence paths of every sample cell, records the reply with `bee scores record --from-text`, then writes one `bee audit log --kind eval-l1` row. A calibration run is an L1 step and obeys the same bound. `--role review` replaces the plan's `--role scorer`, which is not configured; review runs on a different tier than the code workers.
- D9: `bee report scores [--window 7d] [--json]`: per check and scorer, the layer, runs, passed, failed, insufficient, the pass rate (or `too few runs` under 10 runs), and the pass rate in each of the last 4 windows. It also prints, for the cell-scope checks and scorers, the agreement with known rework: a cell is known bad when it has a `NEEDS_REVISION` judge entry or `trace.reopened_for_rework`; agreement counts known-bad cells scored failing and other cells scored passing.
- D10: The `bee-eval-upkeep` skill gains the score step (L0 through `bee eval run`; L1 when `l1.allowed` and a sample exists) and the calibration procedure. A knowledge concept `docs/knowledge/areas/workflow-state/eval-scores.md` states D1-D9.

### Agent's Discretion

Module and helper names, the text layout of the verbs, the reviewer prompt wording inside the skill, and test helper names.

## Read set

### Knowledge

| Concept | Why it matters |
|---------|----------------|
| `docs/knowledge/areas/workflow-state/error-ledger.md` | The ledger row and its writers. |
| `docs/knowledge/areas/workflow-state/outcome-scorecard.md` | The token outlier line and the report member model. |
| `docs/knowledge/areas/workflow-state/eval-upkeep.md` | The eval kind, the L1 bound and `bee eval run`. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/errors.rs` | Ledger writers. |
| `packages/bee-rs/crates/bee/src/verbs/eval_group.rs` | The eval run and its report. |
| `packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs` | `outliers()`, gate reopens, job records. |
| `packages/bee-rs/crates/bee/src/verbs/cells/trace.rs` | Cell trace fields. |

## Outstanding Questions

None.

## Deferred Ideas — triggers `a-host-project-other-than-beehive-sets-e__101d1bac`, `the-owner-adds-a-scorer-role-to-the-gove__101d1bac`

- Shipping scorer files to host projects through onboarding. Trigger `a-host-project-other-than-beehive-sets-e__101d1bac`.
- A `scorer` role in team config. Trigger `the-owner-adds-a-scorer-role-to-the-gove__101d1bac`.
