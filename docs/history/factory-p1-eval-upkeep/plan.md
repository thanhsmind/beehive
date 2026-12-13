# factory-p1-eval-upkeep — Plan

Playbook: skills/bee-planning/playbooks/feature.md (situation skills/bee-planning/playbooks/feature/feature.md)

Lane: standard. Class: feature. Decisions: CONTEXT.md D1–D9.

## Summary

Cell ev-1 adds the `eval` upkeep kind, its config block, the L1 bound and the two audit kinds, and the `config set` floor. Cell ev-2 adds `bee eval run`, which writes the eval report and the audit row. Cell ev-3 writes the `bee-eval-upkeep` skill, its registration and the docs. Cell ev-4 is the independent tester. Cells run in series because they build one crate.

Gather skipped: the leader read `upkeep_group.rs`, `audit.rs`, `config.rs` and the P0b reader context before the plan; the anchors are in CONTEXT.md.
architect skipped: the data shape is locked in the factory plan r3 (Gap 3) and CONTEXT.md D2, D4, D6, D7; one shape to build, and it copies the curator model.
formal skipped: no event-order flow; the due check is a pure function of stores and time.
tutorial skipped: no code calls these verbs as a library; the skill is the only caller and ev-3 writes it.

## Data shape

- `EvalConfig { enabled: bool, cadence_hours: u64, l1_min_hours: u64, new_errors: usize, unscored_closed_features: usize, candidate_min_count: usize }`, parsed once from the `eval` block with defaults and floors (D2). One parser, shared by `upkeep due` and `eval run`.
- `L1Bound { min_hours, last_at: Option<String>, allowed: bool, next_at: Option<String> }` (D4).
- `bee-eval-report/1`: `{schema, ts, window: {since, until}, events, fingerprints: [{fingerprint, count, code, surface, source, first, last, features, new, filed}], candidates: [fingerprint], closed_features: [feature], p0b: {cli_refusals, classified_share, feature_share}, l1}` (D6, D7).

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | Upkeep kinds are a closed enum of four. | read | packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs:31 | `const ALL_KINDS: [Kind; 4] = [Kind::Knowledge, Kind::Verify, Kind::FixAt, Kind::Curator];` |
| 2 | Last run is the newest audit row of the kind. | read | packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs:88 | `let row = audit::rows(root, Some(kind.audit_kind()), None).pop()?;` |
| 3 | Audit kinds are a fixed list. | read | packages/bee-rs/crates/bee/src/audit.rs:6 | `pub(crate) const KINDS: [&str; 24] = [` |
| 4 | A closed feature carries closed_at in its usage file. | read | packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs:722 | `if let Some(at) = record.get("closed_at")` |

## Throughput checkpoint

- Blocking first steps: the gate; then ev-1 (the config parser every later cell reads).
- Independent workstreams: n/a: ev-1 to ev-3 touch one crate and its registry; parallel workers break each other's compile.
- Shared mutable state: `.bee/eval/` gets one new file per run with a second-resolution stamp; the audit log is append-only.
- Smallest safe decomposition: kind and config, verb, skill and docs, tester.

## Cells

```json
[
  {
    "id": "ev-1",
    "title": "Add the eval upkeep kind with its config block, L1 bound and audit kinds",
    "feature": "factory-p1-eval-upkeep",
    "lane": "standard",
    "role": "code",
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs",
      "packages/bee-rs/crates/bee/src/audit.rs",
      "packages/bee-rs/crates/bee/src/verbs/config.rs",
      "packages/bee-rs/crates/bee/src/verbs/report_errors.rs"
    ],
    "read_first": [
      "docs/history/factory-p1-eval-upkeep/CONTEXT.md",
      "docs/history/factory-p1-eval-upkeep/plan.md"
    ],
    "decisions": ["D1", "D2", "D3", "D4", "D5"],
    "affects_skills": [],
    "affects_specs": ["workflow-state", "decision-memory"],
    "deps": [],
    "must_haves": {
      "truths": [
        "bee upkeep due lists a fifth item eval with skill bee-eval-upkeep and invoke /bee-eval-upkeep; it is not present unless eval.enabled is true",
        "EvalConfig parses the eval block once with the D2 defaults; cadence_hours outside 1..720, a threshold below 1 and an l1_min_hours below 24 fall back to the default or floor",
        "with eval enabled and no eval-upkeep row, 25 error events make eval due with reason new_errors, and 3 usage files with closed_at make it due with reason unscored_closed_features",
        "an eval-upkeep row inside cadence_hours moves the reasons to info with cadence_not_elapsed; an older row makes the item due again and only events and closed features after that row count",
        "the eval item JSON carries l1 {min_hours, last_at, allowed, next_at}; allowed is true with no eval-l1 row and false when the newest eval-l1 row is younger than min_hours",
        "the audit log verb accepts the kinds eval-upkeep and eval-l1",
        "bee config set eval.l1_min_hours 12 refuses with 'refused, nothing changed.' and names the floor 24; 24 and 48 are accepted",
        "a bad --kind refusal names all five kinds"
      ],
      "why": "The scheduler needs one place that says when the eval run is due and whether the L1 step may spend tokens (factory plan P1, owner bound r3).",
      "out_of_scope": ["bee eval run", "the skill", "docs"],
      "prohibitions": ["No code comments", "Write no store from bee upkeep due"]
    },
    "action": "Copy the curator model in upkeep_group.rs: Kind::Eval, an EvalConfig struct with from_value (pub(crate), so ev-2 reuses it), eval_signals with the two reasons and the cadence window, and the l1 object on the item JSON. Count error events through the same merged read set bee report errors uses: expose one pub(crate) function from report_errors.rs that returns the merged rows (or their timestamps) for a root, and do not duplicate the source readers. Count .bee/usage/*.json files with closed_at after the last eval-upkeep row. Add eval-upkeep and eval-l1 to audit::KINDS. Add the l1_min_hours floor to the config set refusal path in config.rs (a dotted key and a whole eval object). Tests red-first in the existing test modules. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- upkeep",
    "acceptance": "All truths hold with named tests; upkeep, audit and config tests green; clippy clean."
  },
  {
    "id": "ev-2",
    "title": "Add bee eval run to write one eval report and its audit row",
    "feature": "factory-p1-eval-upkeep",
    "lane": "standard",
    "role": "code",
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/eval_group.rs",
      "packages/bee-rs/crates/bee/src/verbs/mod.rs",
      "packages/bee-rs/crates/bee/src/verbs/report_errors.rs",
      "packages/bee-rs/crates/bee/src/generated/registry_payload.json"
    ],
    "read_first": [
      "docs/history/factory-p1-eval-upkeep/CONTEXT.md",
      "docs/history/factory-p1-eval-upkeep/plan.md",
      "packages/bee-rs/crates/bee/src/verbs/report_errors.rs"
    ],
    "decisions": ["D6", "D7"],
    "affects_skills": [],
    "affects_specs": ["workflow-state"],
    "deps": ["ev-1"],
    "must_haves": {
      "truths": [
        "bee eval run --json prints a bee-eval-report/1 object with window, events, fingerprints (count, code, surface, source, first, last, features, new, filed), candidates, closed_features, p0b shares and l1",
        "a fingerprint listed in an earlier .bee/eval/*.json report has new false; one listed nowhere has new true",
        "a fingerprint that appears in a backlog PBI title or condition of satisfaction has filed true and is never a candidate",
        "a candidate is a fingerprint with count at least eval.candidate_min_count in the window and not filed",
        "without --dry-run the verb writes .bee/eval/<YYYYMMDDTHHMMSSZ>.json and one eval-upkeep audit row whose note starts with candidates or clean and names the report path; a second run counts only events after that row",
        "with --dry-run the verb writes no file and no audit row",
        "bee eval run works with eval.enabled false, and with no error source and no usage file it exits 0 with outcome clean",
        "bee eval run is in the command registry and its help lists its flags"
      ],
      "why": "The eval run needs one deterministic step that collects, groups and reports, so the skill spends judgment only on owners and filing (factory plan P1 steps 1, 2, 5, 6).",
      "out_of_scope": ["L0 checks and L1 scorers (P3)", "filing PBIs (the skill files them)"],
      "prohibitions": ["No code comments", "No LLM call", "Write only the report file and the audit row"]
    },
    "action": "Create verbs/eval_group.rs modeled on report_errors.rs (own try_native for 'eval run', hand flag parser, a pure build function over parsed inputs, a thin shell that writes). Reuse EvalConfig and the l1 bound from upkeep_group (ev-1) and the merged error rows from report_errors. Read the backlog through the existing PBI reader (rg pbi list). Write the audit row through crate::audit, not by hand. Register the verb in verbs/mod.rs and in the command registry the way report errors was added (find the generator; regenerate when one exists; run the registry and command-count tests and update counts). Tests red-first. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- eval",
    "acceptance": "All truths hold with named tests; eval and registry tests green; clippy clean."
  },
  {
    "id": "ev-3",
    "title": "Write the bee-eval-upkeep skill and document the eval kind",
    "feature": "factory-p1-eval-upkeep",
    "lane": "standard",
    "role": "docs",
    "files": [
      "skills/bee-eval-upkeep/SKILL.md",
      "docs/config-reference.md",
      "docs/knowledge/areas/workflow-state/eval-upkeep.md",
      "packages/bee-rs/crates/bee/tests/fixtures/skill-triggers.json",
      "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
      "docs/history/codex-harness-hardening/release-manifest.json"
    ],
    "read_first": [
      "docs/history/factory-p1-eval-upkeep/CONTEXT.md",
      "skills/bee-curating/SKILL.md",
      "docs/knowledge/areas/workflow-state/error-ledger.md"
    ],
    "decisions": ["D8", "D9"],
    "affects_skills": ["skills/bee-eval-upkeep/SKILL.md"],
    "affects_specs": ["workflow-state"],
    "deps": ["ev-2"],
    "must_haves": {
      "truths": [
        "skills/bee-eval-upkeep/SKILL.md states the run in order: bee eval run --json, name a surface owner per candidate, file one proposed PBI per candidate with the fingerprint, count, code and surface in its title or condition of satisfaction, send waggledance mail only when a candidate exists",
        "the skill states its boundaries: no source, skill or doctrine edit, no gate approval, bee state through the CLI only, no LLM scoring step in this phase",
        "bee-eval-upkeep is registered everywhere bee-curating is (registry payload, skill trigger fixtures) and bee dev regen plus the skill tree tests pass",
        "docs/config-reference.md lists eval.enabled, eval.cadence_hours, eval.l1_min_hours, eval.thresholds.new_errors, eval.thresholds.unscored_closed_features and eval.candidate_min_count with defaults and fallbacks",
        "docs/knowledge/areas/workflow-state/eval-upkeep.md states the kind, its reasons, the L1 bound and the eval-l1 audit kind, bee eval run and the report, citing factory-p1-eval-upkeep D-numbers one per line, and bee knowledge check reports no error for it"
      ],
      "why": "The scheduler starts the skill, and the next reader needs the rules without the code (factory plan P1 step 2).",
      "out_of_scope": ["code beyond registration"],
      "prohibitions": ["ASD-STE100 prose", "No code comments"]
    },
    "action": "Write the skill with the frontmatter shape of skills/bee-curating/SKILL.md and pass the bee-writing-skills checks the repo runs in tests. Find every place bee-curating is registered (rg bee-curating outside docs/history) and add bee-eval-upkeep the same way; run the full regen chain inside this cell (bee dev regen: render-skill-trees, onboard --repo-root . --apply, release-manifest --write) and restore .claude/skills after it per the beehive build notes. Write the concept with the frontmatter shape of error-ledger.md; anchors list upkeep_group.rs and eval_group.rs. Run bee knowledge check.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- skill && .bee/bin/bee dev release-manifest --check",
    "acceptance": "All truths hold; skill and registry tests green; knowledge check reports no new error for the concept."
  },
  {
    "id": "ev-4",
    "title": "Pin the eval kind, the L1 bound and bee eval run with independent tests",
    "feature": "factory-p1-eval-upkeep",
    "lane": "standard",
    "role": "test",
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs",
      "packages/bee-rs/crates/bee/src/verbs/eval_group.rs"
    ],
    "read_first": [
      "docs/history/factory-p1-eval-upkeep/CONTEXT.md",
      "docs/history/factory-p1-eval-upkeep/plan.md"
    ],
    "decisions": ["D2", "D3", "D4", "D6", "D7"],
    "affects_skills": [],
    "affects_specs": ["workflow-state"],
    "deps": ["ev-1", "ev-2", "ev-3"],
    "must_haves": {
      "truths": [
        "an eval-l1 row 23 hours old gives l1.allowed false and next_at one hour ahead; one 25 hours old gives allowed true",
        "l1_min_hours 1 in the config file reads as 24",
        "two bee eval run calls in one second either write two distinct report files or the second refuses with a named reason; no report is overwritten",
        "the built binary in a temp onboarded repo: with eval enabled and 25 errors.jsonl rows, bee upkeep due --kind eval is due with new_errors, bee eval run writes the report and the audit row, and bee upkeep due --kind eval is then not due with cadence_not_elapsed",
        "bee eval run --dry-run --json on the real store at /mnt/data/Projects/goglbe/beehive exits 0 and lists the hook-crash activity fingerprint 519bf131820d or none, and writes nothing there"
      ],
      "why": "A code cell never certifies itself.",
      "out_of_scope": ["production code changes"],
      "prohibitions": ["No code comments", "Do not change production code", "Never write the real store"]
    },
    "action": "You are the independent tester for ev-1 to ev-3. Read their diffs (git log -p on this branch). Add tests for each truth in the existing test modules. Run the built binary against the real store only with --dry-run. If a truth fails, stop and report [BLOCKED] with the failing output. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- eval",
    "acceptance": "All truths hold with named tests; upkeep and eval tests green."
  }
]
```

## Proof

- Cells: the verify line of each cell.
- Feature: `bee test` once in the worktree with a private `CARGO_TARGET_DIR`.
- Live: the built binary, `bee upkeep due --kind eval` and `bee eval run --dry-run` on the real store.
