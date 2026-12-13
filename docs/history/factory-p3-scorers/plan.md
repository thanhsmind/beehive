# factory-p3-scorers — Plan

Playbook: skills/bee-planning/playbooks/feature.md (situation skills/bee-planning/playbooks/feature/feature.md)

Lane: standard. Class: feature. Decisions: CONTEXT.md D1–D10. Test contract: decision `12b4630f`.

## Summary

Cell fs3-1 builds the score store and the L1 scorer verbs: the job id on ledger rows, the `bee-score/1` row, the scorer file parser, `bee scores record` and the calibration verbs. Cell fs3-2 adds the five L0 checks, runs them from `bee eval run` and `bee eval backfill`, and adds the L1 sample to the eval report. Cell fs3-3 adds `bee report scores`. Cell fs3-4 writes the two scorer files, updates the `bee-eval-upkeep` skill and writes the knowledge concept. Cell fs3-5 is the independent tester. Cells run in series because they build one crate.

Gather done: job `job-1797138050816-3941019-1` inventoried the stores each check needs; CONTEXT.md "What exists today" holds its findings.
architect skipped: the row shape is locked in CONTEXT.md D2 and the factory plan Gap 1; the checks are pure functions over that shape.
formal skipped: no event-order flow; L0 rows are idempotent per (check, subject) and the L1 bound is a time comparison P1 already built.
tutorial skipped: the skill is the only caller of these verbs, and fs3-4 writes it.

## Data shape

- `ScoreRow` (`bee-score/1`): `layer: Layer { L0, L1 }`, `check`, `scope: Scope { Cell, Feature, Session, Job }`, `subject`, `feature: Option`, `label`, `score: f64`, `passed: bool`, `reason`, `rubric_sha: Option`, `model: Option`, `run`, `calibration: bool`, `ts`.
- `Verdict { Pass, Fail, Insufficient }` for L0; the label is `pass`, `fail` or `insufficient_evidence`.
- `Scorer { id, scope: Vec<role>, labels: Vec<Label { value, description, score }>, passing_score, sampling_rate, self_improvement, rubric_sha }`, parsed once from `.bee/scorers/<id>.md`.
- `CalibrationStatus { scorer, rubric_sha, labeled, scored, agree, false_fail, owner_labels, calibrated }`.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The per-role outlier line is a private function over token usage. | read | packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs:915 | `fn outliers(jobs: &[JobUsage], feature_filter: Option<&str>) -> Outliers {` |
| 2 | Ledger rows already have a job field. | read | packages/bee-rs/crates/bee/src/errors.rs:54 | `pub job: Option<String>,` |
| 3 | The eval report already carries the l1 block. | read | packages/bee-rs/crates/bee/src/verbs/eval_group.rs:118 | `"l1": inputs.l1,` |

## Throughput checkpoint

- Blocking first steps: the gate; then fs3-1 (the row type every later cell writes or reads).
- Independent workstreams: n/a: fs3-1 to fs3-3 build one crate and share the registry; parallel workers break each other's compile.
- Shared mutable state: `.bee/scores.jsonl` is append-only, one line per row; L0 dedupe reads it before append, so a second writer at worst adds a duplicate row that the reader collapses by (check, subject).
- Smallest safe decomposition: store and L1 verbs, L0 and eval wiring, report, scorer files and docs, tester.

## Cells

```json
[
  {
    "id": "fs3-1",
    "title": "Add the score store, the scorer file parser, bee scores record and the calibration verbs",
    "feature": "factory-p3-scorers",
    "lane": "standard",
    "role": "code",
    "files": [
      "packages/bee-rs/crates/bee/src/errors.rs",
      "packages/bee-rs/crates/bee/src/scores.rs",
      "packages/bee-rs/crates/bee/src/main.rs",
      "packages/bee-rs/crates/bee/src/verbs/scores_group.rs",
      "packages/bee-rs/crates/bee/src/verbs/mod.rs",
      "packages/bee-rs/crates/bee/src/verbs/report_errors.rs",
      "packages/bee-rs/crates/bee/src/generated/registry_payload.json"
    ],
    "read_first": [
      "docs/history/factory-p3-scorers/CONTEXT.md",
      "docs/history/factory-p3-scorers/plan.md",
      "packages/bee-rs/crates/bee/src/verbs/eval_group.rs"
    ],
    "decisions": ["D1", "D2", "D5", "D6", "D7", "12b4630f-9b58-45fc-ae99-2badbc3209f1"],
    "affects_skills": [],
    "affects_specs": ["workflow-state"],
    "deps": [],
    "must_haves": {
      "truths": [
        "an error-ledger row written with no job while BEE_HERDING_JOB_ID is set carries that job id; with the variable unset the job stays null",
        "the merged error rows read by report errors and eval run fill cell, role and feature from .bee/mailbox/<job>/job.json when a row has a job and lacks them",
        "one module owns the bee-score/1 row type with typed Layer and Scope enums and the one append writer to .bee/scores.jsonl",
        "a scorer file .bee/scorers/<id>.md parses into id, scope roles, labels with scores, passing_score, sampling_rate and self_improvement, and rubric_sha is the first 12 hex of sha256 over the file bytes; a file with no insufficient_evidence label at the passing score is refused by name",
        "bee scores record appends one L1 row with score from the label, passed from passing_score and the current rubric_sha, and refuses an unknown scorer, an unknown label or an empty reason with nothing written",
        "bee scores record --from-text records every fenced json score block in a reviewer reply in one call and refuses the whole call when one block is invalid",
        "bee scores calibration add writes {cell, label, by, ts} to .bee/scorers/<id>/calibration.jsonl; bee scores calibration status reports labeled, scored, agree, false_fail, owner_labels and calibrated, and calibrated is true only with 20 current-sha rows, at least 16 agreeing and at most 2 false fails",
        "a rubric edit changes rubric_sha and the calibration status stops counting rows with the old sha",
        "bee scores record, calibration add and calibration status are in the command registry and their help lists their flags"
      ],
      "why": "L1 scores need one typed store and a calibrated trust gate before any sample runs (factory plan Gap 1 items 1 to 4).",
      "out_of_scope": ["L0 checks", "bee report scores", "the scorer files themselves (fs3-4)"],
      "prohibitions": ["No code comments", "No LLM call", "Write only .bee/scores.jsonl and calibration.jsonl"]
    },
    "action": "Fill the job in the one ledger writer (errors::record or the ErrorEvent constructor) from BEE_HERDING_JOB_ID; map job to cell, role and feature in report_errors read_rows through the job record reader report_outcomes already uses. Create crate-level scores.rs with ScoreRow, Layer, Scope, the scorer file parser (frontmatter YAML via the crate's existing frontmatter parser; rg serde_yaml or frontmatter), rubric_sha (reuse the crate sha256 helper) and the append writer. Create verbs/scores_group.rs for 'scores record' (including --from-text with fenced ```json score blocks) and 'scores calibration add|status', modeled on eval_group.rs (own try_native, hand parser, pure fns, thin shell). Register in verbs/mod.rs and the registry by hand as eval run was added; run the registry and command-count tests. Use temp scorer fixtures in tests. Tests red-first. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- scores",
    "acceptance": "All truths hold with named tests; scores, errors and registry tests green; clippy clean."
  },
  {
    "id": "fs3-2",
    "title": "Score the five L0 checks from bee eval run and bee eval backfill and add the L1 sample to the eval report",
    "feature": "factory-p3-scorers",
    "lane": "standard",
    "role": "code",
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/eval_l0.rs",
      "packages/bee-rs/crates/bee/src/verbs/eval_group.rs",
      "packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs",
      "packages/bee-rs/crates/bee/src/verbs/mod.rs",
      "packages/bee-rs/crates/bee/src/generated/registry_payload.json"
    ],
    "read_first": [
      "docs/history/factory-p3-scorers/CONTEXT.md",
      "docs/history/factory-p3-scorers/plan.md",
      "packages/bee-rs/crates/bee/src/scores.rs"
    ],
    "decisions": ["D3", "D4", "D8", "12b4630f-9b58-45fc-ae99-2badbc3209f1"],
    "affects_skills": [],
    "affects_specs": ["workflow-state"],
    "deps": ["fs3-1"],
    "must_haves": {
      "truths": [
        "no-flail fails a cell with one fingerprint at 3 or more ledger rows tied to it, passes one below, and gives insufficient_evidence for a cell with no herded job",
        "clean-close passes a feature with 0 gate reopens, 0 fix_first cells and 0 stalled jobs, and fails it on any one of them",
        "proof-recorded passes a code or test cell whose trace has verify_passed true, verify_command equal to the cell verify and a non-empty verify_output, and fails it otherwise; other roles are not scored",
        "no-guard-fight fails a session with two guard-deny rows of one code and passes a session whose codes all differ",
        "tokens-in-band passes a job at or below its role's outlier line, fails one above, and gives insufficient_evidence when the role has fewer than 8 jobs with usage or the job has no usage; the line comes from the outlier code in report_outcomes, not a copy",
        "bee eval run appends L0 rows for the window's closed features, never a second row for a (check, subject) pair, writes nothing with --dry-run, and its report carries a scores summary",
        "bee eval backfill --since <ts> scores features closed since ts with run backfill-<stamp>; a second call adds no row; --dry-run writes nothing",
        "the report l1 block lists per scorer id, rubric_sha, status and sample; sample picks cells by sha256(cell id, scorer id) below sampling_rate from the window's closed features with a role in scope, and is empty when l1.allowed is false or the scorer is not calibrated",
        "bee eval backfill is in the command registry and its help lists its flags"
      ],
      "why": "L0 rates give a baseline every run without tokens, and the sample makes the L1 step bounded and repeatable (factory plan Gap 1, P3).",
      "out_of_scope": ["bee report scores", "dispatching L1 reviewers (the skill does it)"],
      "prohibitions": ["No code comments", "No LLM call", "Never copy the outlier math; expose and call it"]
    },
    "action": "Create verbs/eval_l0.rs with one pure function per check over parsed inputs (cells of a feature from .bee/cells and .bee/cells/archive, audit gate rows, job records, ledger rows from report_errors), returning Verdict with a one-line reason. Expose the outlier line from report_outcomes as a pub(crate) function returning the per-role token threshold. Wire L0 into eval_group's gather and shell (dedupe by reading scores.jsonl), add 'eval backfill', and add the l1 scorer list and sample using scores.rs (scorer files, calibration status). Register the verb. Tests red-first with temp stores. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- eval",
    "acceptance": "All truths hold with named tests; eval and report_outcomes tests green; clippy clean."
  },
  {
    "id": "fs3-3",
    "title": "Add bee report scores with pass rates, spread and agreement with known rework",
    "feature": "factory-p3-scorers",
    "lane": "standard",
    "role": "code",
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/report_scores.rs",
      "packages/bee-rs/crates/bee/src/verbs/mod.rs",
      "packages/bee-rs/crates/bee/src/generated/registry_payload.json"
    ],
    "read_first": [
      "docs/history/factory-p3-scorers/CONTEXT.md",
      "packages/bee-rs/crates/bee/src/scores.rs",
      "packages/bee-rs/crates/bee/src/verbs/report_errors.rs"
    ],
    "decisions": ["D9", "12b4630f-9b58-45fc-ae99-2badbc3209f1"],
    "affects_skills": [],
    "affects_specs": ["workflow-state"],
    "deps": ["fs3-2"],
    "must_haves": {
      "truths": [
        "bee report scores prints per check and scorer the layer, runs, passed, failed, insufficient and the pass rate in text and --json, with insufficient rows out of the rate",
        "a check with fewer than 10 counted runs prints too few runs and no percentage",
        "the report prints the pass rate in each of the last 4 windows of --window (default 7d)",
        "for cell-scope checks and scorers the report prints agreement: known-bad cells (a NEEDS_REVISION judge entry or trace.reopened_for_rework) scored failing and other cells scored passing, as counts and a share",
        "with no scores.jsonl the verb exits 0 and says no scores recorded",
        "bee report scores is in the command registry and its help lists its flags"
      ],
      "why": "A fix can show it moved a number only when the number has a reader (factory plan Gap 1 Report, P3 exit check).",
      "out_of_scope": ["writing scores"],
      "prohibitions": ["No code comments", "Read-only: the verb writes only timings"]
    },
    "action": "Model report_scores.rs on report_errors.rs (own try_native for 'report scores', hand parser, pure build over parsed rows, thin shell). Read cells live and archived for the agreement labels. Register the verb. Tests red-first. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- report_scores",
    "acceptance": "All truths hold with named tests; report_scores and registry tests green; clippy clean."
  },
  {
    "id": "fs3-4",
    "title": "Write the test-quality and efficiency scorer files, the eval-upkeep score step and the scores concept",
    "feature": "factory-p3-scorers",
    "lane": "standard",
    "role": "docs",
    "files": [
      ".bee/scorers/test-quality.md",
      ".bee/scorers/efficiency.md",
      "skills/bee-eval-upkeep/SKILL.md",
      "docs/knowledge/areas/workflow-state/eval-scores.md",
      "docs/knowledge/areas/workflow-state/eval-upkeep.md",
      "docs/history/codex-harness-hardening/release-manifest.json"
    ],
    "read_first": [
      "docs/history/factory-p3-scorers/CONTEXT.md",
      "docs/history/research/warp-self-improving-factory-plan.md",
      "skills/bee-eval-upkeep/SKILL.md",
      "packages/bee-rs/crates/bee/src/scores.rs"
    ],
    "decisions": ["D5", "D8", "D10"],
    "affects_skills": ["skills/bee-eval-upkeep/SKILL.md"],
    "affects_specs": ["workflow-state"],
    "deps": ["fs3-3"],
    "must_haves": {
      "truths": [
        ".bee/scorers/test-quality.md (scope test, sampling 0.5) and .bee/scorers/efficiency.md (scope code, test, docs, sampling 0.2) parse with the fs3-1 parser, carry insufficient_evidence at the passing score, and their rubrics ask for a 1-3 sentence reason naming the dominant waste, a rough count and the fixable cause",
        "the test-quality rubric asks, per new test, which production change makes it fail and whether another test catches it; the efficiency rubric grades against a competent engineer with the same tools and counts a mistake a skill or check would have prevented",
        "skills/bee-eval-upkeep/SKILL.md gains the score step: L0 through bee eval run; L1 only when l1.allowed and a scorer sample exists, one reviewer dispatch per scorer through bee dispatch prepare --runtime claude --kind reviewer --role review with the rubric and each sample cell's evidence paths, the reply recorded with bee scores record --from-text, then one eval-l1 audit row",
        "the skill states the calibration procedure: label 20 cells per scorer with bee scores calibration add, using judge NEEDS_REVISION and rework as evidence, run one calibration L1 step under the same bound, and read bee scores calibration status",
        "docs/knowledge/areas/workflow-state/eval-scores.md states D1 to D9, citing factory-p3-scorers D-numbers one per line, and bee knowledge check reports no error for it; eval-upkeep.md links to it",
        "the regen chain ran and bee dev release-manifest --check passes"
      ],
      "why": "The scorers and the skill are the runtime half of P3; the concept lets the next reader use the scores without the code.",
      "out_of_scope": ["code"],
      "prohibitions": ["ASD-STE100 prose", "No code comments"]
    },
    "action": "Write the two scorer files in the frontmatter shape fs3-1 parses (read scores.rs and its test fixtures). Validate them with bee scores calibration status --scorer <id> (it parses the file). Update the skill: replace the 'no scoring step' boundary with the score step and the calibration procedure; keep the boundaries on source, gates and CLI-only state. Write the concept with the frontmatter shape of eval-upkeep.md. Run the full regen chain (bee dev regen: render-skill-trees, onboard --repo-root . --apply, release-manifest --write), restore .claude/skills per the beehive build notes, then bee knowledge check.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- skill && .bee/bin/bee dev release-manifest --check",
    "acceptance": "All truths hold; skill tests green; manifest check passes; knowledge check reports no new error for the concept."
  },
  {
    "id": "fs3-5",
    "title": "Pin the L0 checks, the score store, calibration and the scores report with independent tests",
    "feature": "factory-p3-scorers",
    "lane": "standard",
    "role": "test",
    "files": [
      "packages/bee-rs/crates/bee/src/scores.rs",
      "packages/bee-rs/crates/bee/src/verbs/eval_l0.rs",
      "packages/bee-rs/crates/bee/src/verbs/report_scores.rs"
    ],
    "read_first": [
      "docs/history/factory-p3-scorers/CONTEXT.md",
      "docs/history/factory-p3-scorers/plan.md"
    ],
    "decisions": ["D1", "D3", "D4", "D7", "D8", "D9", "12b4630f-9b58-45fc-ae99-2badbc3209f1"],
    "affects_skills": [],
    "affects_specs": ["workflow-state"],
    "deps": ["fs3-1", "fs3-2", "fs3-3", "fs3-4"],
    "must_haves": {
      "truths": [
        "the built binary in a temp onboarded repo with a closed feature, two cells and job records: bee eval run writes L0 rows, a second bee eval run adds none, and bee report scores --json lists the five checks",
        "a calibration set of 20 labels with 16 agreeing rows and 2 false fails is calibrated; 15 agreeing or 3 false fails is not; editing the scorer file makes it uncalibrated",
        "the L1 sample is identical across two runs for the same window and empty when an eval-l1 row is younger than l1_min_hours",
        "bee scores record --from-text with one invalid block writes no row",
        "bee eval backfill --dry-run --json and bee report scores --json on the real store at /mnt/data/Projects/goglbe/beehive exit 0 and write nothing there",
        "the two shipped scorer files parse and bee scores calibration status reports both uncalibrated before any label"
      ],
      "why": "A code cell never certifies itself.",
      "out_of_scope": ["production code changes"],
      "prohibitions": ["No code comments", "Do not change production code", "Never write the real store"]
    },
    "action": "You are the independent tester for fs3-1 to fs3-4. Read their diffs (git log -p on this branch). Add tests for each truth in the existing test modules. Run the built binary against the real store only with --dry-run or read-only verbs. If a truth fails, stop and report [BLOCKED] with the failing output. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- scores",
    "acceptance": "All truths hold with named tests; scores, eval and report_scores tests green."
  }
]
```

## Proof

- Cells: the verify line of each cell.
- Feature: `bee test` once in the worktree with a private `CARGO_TARGET_DIR`.
- Live, after merge: `bee eval backfill` on the real store, `bee report scores`, the calibration labels, and one calibration L1 step under the bound.
