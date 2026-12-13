# factory-p1-eval-upkeep — Context

## Feature Boundary

This is phase P1 of the factory plan (`docs/history/research/warp-self-improving-factory-plan.md` § "Gap 3 design — P1 eval upkeep", PBI `p-f0d95798`). bee gets a fifth upkeep kind, `eval`, a verb that makes one eval report, and a dedicated skill, `bee-eval-upkeep`, that a scheduler starts. P1 uses no LLM. The L0 checks and the L1 scorers are phase P3 (`p-970b9f17`), a separate feature.

The owner waived the P0b 7-day exit-check wait on 2026-12-13 (decision log, tag `factory-plan`). The eval reports of this phase measure the P0b exit numbers from now on.

## What exists today

- `bee upkeep due` has four kinds: `knowledge`, `verify`, `fix-at`, `curator` (`verbs/upkeep_group.rs:23-66`). `curator` is the model to copy: a config block with `enabled` (default off), `cadence_hours` (1..720, default 24) and thresholds; debt inside the cadence window shows under `info` as `cadence_not_elapsed` (`verbs/upkeep_group.rs:253-363`).
- The last run of a kind is the newest audit row of its audit kind (`last_run`, `verbs/upkeep_group.rs:86`). Audit kinds are a fixed list (`audit.rs:6`).
- `bee report errors` reads `.bee/logs/errors.jsonl` and turns the read-time sources (hook crashes, model-guard denies, detector events, job stalls) into `bee-error/1` rows (`verbs/report_errors.rs`, factory-p0b D9, D10).
- A closed feature has `.bee/usage/<feature>.json` with `closed_at` (`verbs/report_outcomes.rs:722`).
- `bee config set` already refuses some values with `refused, nothing changed.` (`verbs/config.rs:141`).
- `waggledance upkeep daily --dry-run` on 2026-12-13 dispatches `knowledge` and `verify` only and prints "not run daily: fix-at". The config reference says the waggledance daemon tick dispatches the `curator` item. Whether the tick reads every due kind is not known here; it is waggledance code.

## Locked Decisions

- D1: A fifth kind, `eval`. Skill `bee-eval-upkeep`, invoke `/bee-eval-upkeep`, audit kind `eval-upkeep`. A bad `--kind` refusal names all five kinds.
- D2: Config block `eval`: `enabled` (boolean, default `false`), `cadence_hours` (whole number 1..720, default 24), `l1_min_hours` (whole number, default 24; a value below 24 reads as 24), `thresholds.new_errors` (default 25), `thresholds.unscored_closed_features` (default 3), `candidate_min_count` (default 10). A threshold or count below 1 or not a whole number falls back to its default. The item is present only when `enabled` is `true`.
- D3: The `eval` reasons: `new_errors` when the error events (the same merged set `bee report errors` reads) with `ts` after the last `eval-upkeep` row reach the threshold; `unscored_closed_features` when the `.bee/usage/*.json` files with `closed_at` after that row reach the threshold. With no `eval-upkeep` row, every event and every closed feature counts. Inside `cadence_hours` after the last row the reasons move to `info` with `cadence_not_elapsed`, as for `curator`.
- D4: The L1 bound. The `eval` item JSON carries `l1: {min_hours, last_at, allowed, next_at}`. The last L1 step is the newest audit row of a new audit kind `eval-l1`. `allowed` is true when there is no such row or it is `min_hours` or more old. This replaces the r3 text "one `eval-upkeep` row with `l1: true`": an audit row holds a note, not typed fields, so a separate kind is the typed home. P1 writes no `eval-l1` row; P3 does.
- D5: `bee config set` refuses `eval.l1_min_hours` below 24 or not a whole number, and refuses an `eval` object whose `l1_min_hours` is below 24, with `refused, nothing changed.` and the floor in the text.
- D6: A new verb `bee eval run [--json] [--dry-run]`. It uses no LLM. It reads the error events after the last `eval-upkeep` row (all when none), groups them by fingerprint (count, code, surface, source, first and last seen, features), and marks each fingerprint `new` when no earlier `.bee/eval/*.json` report lists it and `filed` when a PBI title or condition of satisfaction in the backlog contains it. A candidate is a fingerprint in the window with count at least `candidate_min_count` and not filed. It lists the closed features since the last row. It also prints the P0b exit numbers for the window: the share of `cli-refusal` rows with a code that is not `unclassified` and the share with a feature.
- D7: Without `--dry-run`, `bee eval run` writes one report, `.bee/eval/<UTC stamp>.json` (stamp `YYYYMMDDTHHMMSSZ`, so three runs in one day do not collide), schema `bee-eval-report/1`, and appends one `eval-upkeep` audit row whose note starts with the outcome word (`candidates` or `clean`), then the counts and the report path. With `--dry-run` it writes nothing. It works when `eval.enabled` is `false`; the flag gates the schedule only.
- D8: The skill `skills/bee-eval-upkeep/SKILL.md` is the dedicated role. One run: (1) `bee eval run --json`; (2) for each candidate, name the surface owner (verb, hook, skill or doctrine section) from the code and surface; (3) file one proposed PBI per candidate with `bee backlog pbi add`, the fingerprint, count, code and surface in the title or condition of satisfaction, so the next run reads it as filed; (4) send waggledance mail only when a candidate exists. Boundaries: it changes no source, skill or doctrine file, approves no gate and writes bee state only through the CLI. It ships through the same registration as `bee-curating` (registry payload, trigger fixtures).
- D9: Docs: `docs/config-reference.md` gains the `eval.*` rows; a knowledge concept `docs/knowledge/areas/workflow-state/eval-upkeep.md` states the kind, the reasons, the L1 bound, the verb and the report.

### Agent's Discretion

Module and helper names, the report field layout inside `bee-eval-report/1`, the text layout of `bee eval run`, and test helper names.

## Read set

### Knowledge

| Concept | Why it matters |
|---------|----------------|
| `docs/knowledge/areas/workflow-state/error-ledger.md` | The row, the sources and the fingerprint. |
| `docs/knowledge/areas/workflow-state/error-ledger-reader.md` | The merged read set and the shares. |
| `docs/knowledge/areas/decision-memory/audit-log.md` | Audit kinds and upkeep last-run rows. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs` | Kinds, the curator config model, due and info. |
| `packages/bee-rs/crates/bee/src/verbs/report_errors.rs` | The merged error read set. |
| `packages/bee-rs/crates/bee/src/audit.rs` | The audit kind list. |
| `packages/bee-rs/crates/bee/src/verbs/config.rs` | `config set` refusals. |
| `skills/bee-curating/SKILL.md` | The model for a scheduled upkeep skill. |

## Outstanding Questions

None. The scheduler fact (does the waggledance tick dispatch every due kind) goes to the waggledance leader after merge; it decides how the P1 exit check runs, not what bee builds.

## Deferred Ideas — trigger `factory-p4-close-the-loop-pbi-p-c59488e3__101d1bac`

- Clusters at threshold and after-merge checks as `eval` reasons: phase P4 (`p-c59488e3`), trigger `factory-p4-close-the-loop-pbi-p-c59488e3__101d1bac`.
