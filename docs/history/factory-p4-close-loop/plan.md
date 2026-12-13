# factory-p4-close-loop — Plan

Playbook: skills/bee-planning/playbooks/feature.md (situation skills/bee-planning/playbooks/feature/feature.md)

Lane: standard. Class: feature. Decisions: CONTEXT.md D1–D8. Test contract: decision `e99dd370`.

## Summary

Cell fp4-1 builds the proposal store and its three verbs. Cell fp4-2 wires proposals into the eval run (retire and recur, check keys, proposals_due, baseline verdicts) and adds the two eval reasons. Cell fp4-3 writes the bee-evolving drafting entry, the eval-upkeep check step and the concept. Cell fp4-4 is the independent tester. Cells run in series because they build one crate.

Gather skipped: the leader built P1 and P3 in this session and read eval_group.rs, upkeep_group.rs, scores.rs and bee-evolving SKILL.md; anchors are in CONTEXT.md.
architect skipped: the event shape is locked in CONTEXT.md D1; one append-only event log with a fold, the same shape as the backlog store.
formal skipped: the proposal states form a small linear fold (drafted or retired, merged, verdict); the refusals in D2 are unit-tested.
tutorial skipped: the skills are the only callers, and fp4-3 writes them.

## Data shape

- `ProposalEvent` (`bee-proposal/1`): `ts`, `key`, `kind: Draft | NoChange | Merged | Verdict`, and per kind: `problem`, `change`, `reason`, `evidence: Vec<String>`, `pbi`, `branch`, `commit`, `baseline: f64`, `after: f64`, `runs`, `verdict: Moved | NotMoved`.
- `ProposalState { Drafted, Retired { at }, Merged { at, baseline }, Moved, NotMoved }`, the fold of the events of one key.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The P1 candidate threshold already exists in the eval config. | read | packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs:400 | `candidate_min_count: count(field("candidate_min_count"), 10),` |
| 2 | The eval report already lists candidates. | read | packages/bee-rs/crates/bee/src/verbs/eval_group.rs:115 | `"candidates": candidates,` |

## Throughput checkpoint

- Blocking first steps: the gate; then fp4-1 (the store fp4-2 reads).
- Independent workstreams: n/a: fp4-1 and fp4-2 build one crate; fp4-3 needs the verbs to name them.
- Shared mutable state: `.bee/eval/proposals.jsonl` is append-only; state is a fold at read time.
- Smallest safe decomposition: store and verbs, eval wiring, skills and docs, tester.

## Cells

```json
[
  {
    "id": "fp4-1",
    "title": "Add the proposal store and the eval proposal add, merged and list verbs",
    "feature": "factory-p4-close-loop",
    "lane": "standard",
    "role": "code",
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/eval_proposals.rs",
      "packages/bee-rs/crates/bee/src/verbs/eval_group.rs",
      "packages/bee-rs/crates/bee/src/verbs/mod.rs",
      "packages/bee-rs/crates/bee/src/generated/registry_payload.json"
    ],
    "read_first": ["docs/history/factory-p4-close-loop/CONTEXT.md", "docs/history/factory-p4-close-loop/plan.md", "packages/bee-rs/crates/bee/src/verbs/eval_group.rs"],
    "decisions": ["D1", "D2", "e99dd370-5593-4845-be0e-19ffbb152881"],
    "affects_skills": [],
    "affects_specs": ["workflow-state"],
    "deps": [],
    "must_haves": {
      "truths": [
        "one module owns ProposalEvent with typed kind and verdict enums, the append writer to .bee/eval/proposals.jsonl and the fold to one ProposalState per key",
        "the eval proposal add verb records a draft or a no_change event and refuses an empty reason, a key with an open draft, and a key merged without a verdict, writing nothing on refusal",
        "the eval proposal merged verb records the commit and the baseline rate (events per 1000 timing rows over the 7 days before the commit time, or failed per scored row for a check: key) and refuses a key with no draft",
        "the eval proposal list verb prints each key with its state, in text and --json",
        "the three proposal verbs are in the command registry and their help lists their flags"
      ],
      "why": "A repeated failure needs one durable proposal record before Gate A, and a baseline before any after-merge claim (factory plan P4 steps 2 and 4).",
      "out_of_scope": ["eval run wiring", "skills"],
      "prohibitions": ["No code comments", "No LLM call"]
    },
    "action": "Create verbs/eval_proposals.rs with the event type, the fold, the rate helpers (reuse report_errors error_rows and the timings reader; reuse scores.rs for check keys) and the three verbs under 'eval proposal'. Hook its try_native from eval_group or verbs/mod.rs. Register in the registry by hand as eval backfill was added; run the registry and command-count tests. Tests red-first. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- proposal",
    "acceptance": "All truths hold with named tests; proposal and registry tests green; clippy clean."
  },
  {
    "id": "fp4-2",
    "title": "Wire proposals into the eval run and add the two eval upkeep reasons",
    "feature": "factory-p4-close-loop",
    "lane": "standard",
    "role": "code",
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/eval_group.rs",
      "packages/bee-rs/crates/bee/src/verbs/eval_proposals.rs",
      "packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs",
      "packages/bee-rs/crates/bee/src/generated/registry_payload.json"
    ],
    "read_first": ["docs/history/factory-p4-close-loop/CONTEXT.md", "packages/bee-rs/crates/bee/src/verbs/eval_proposals.rs"],
    "decisions": ["D3", "D4", "D5", "D6", "e99dd370-5593-4845-be0e-19ffbb152881"],
    "affects_skills": [],
    "affects_specs": ["workflow-state"],
    "deps": ["fp4-1"],
    "must_haves": {
      "truths": [
        "a key retired by no_change is not a candidate until its window count after the no_change event reaches eval.candidate_min_count, then it is a candidate again",
        "an L0 check with failed rows in the window at the threshold is a candidate keyed check:<id>",
        "the eval report lists proposals_due: candidates and filed fingerprints with no proposal record, and keys whose state is not_moved with the verdict numbers",
        "with at least eval.after_merge_min_runs timing rows after a merged key, the eval run appends one verdict event, moved when the after rate is at most eval.moved_ratio times the baseline and not_moved otherwise; with fewer rows the report shows too_few_runs and writes no event; dry-run writes nothing",
        "the eval upkeep item is due with clusters_at_threshold when proposals_due reaches eval.thresholds.clusters_at_threshold and with after_merge_checks_due when merged keys awaiting a verdict reach eval.thresholds.after_merge_checks_due; the new config keys fall back to their defaults on bad values"
      ],
      "why": "The loop turns only when the scheduled run surfaces what needs a proposal and judges each merged fix (factory plan P4 steps 1, 4 and 5).",
      "out_of_scope": ["skills"],
      "prohibitions": ["No code comments", "No LLM call"]
    },
    "action": "Extend EvalConfig with after_merge_min_runs, moved_ratio and the two thresholds. In eval_group gather the proposal fold, apply D3 in the candidate filter, add check: candidates from scores.jsonl, add proposals_due and the verdict pass (append verdict events only without --dry-run). In upkeep_group add the two reasons through the same pure eval_debt path. Update the registry text of upkeep due if it lists reasons. Tests red-first. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- eval",
    "acceptance": "All truths hold with named tests; eval and upkeep tests green; clippy clean."
  },
  {
    "id": "fp4-3",
    "title": "Write the bee-evolving drafting entry, the eval upkeep check step and the proposals concept",
    "feature": "factory-p4-close-loop",
    "lane": "standard",
    "role": "docs",
    "files": [
      "skills/bee-evolving/SKILL.md",
      "skills/bee-eval-upkeep/SKILL.md",
      "docs/knowledge/areas/workflow-state/eval-proposals.md",
      "docs/knowledge/areas/workflow-state/eval-upkeep.md",
      "docs/config-reference.md",
      "docs/history/codex-harness-hardening/release-manifest.json"
    ],
    "read_first": ["docs/history/factory-p4-close-loop/CONTEXT.md", "skills/bee-evolving/SKILL.md", "skills/bee-eval-upkeep/SKILL.md"],
    "decisions": ["D7", "D8"],
    "affects_skills": ["skills/bee-evolving/SKILL.md", "skills/bee-eval-upkeep/SKILL.md"],
    "affects_specs": ["workflow-state"],
    "deps": ["fp4-2"],
    "must_haves": {
      "truths": [
        "skills/bee-evolving/SKILL.md has a drafting entry that reads proposals_due, drafts one proposal per key (problem, proposed change, evidence run ids, owner surface) or records no_change with a reason through the eval proposal add verb, writes no source, and leaves Gate A and Gate B manual and unchanged",
        "the bee-evolving description names the one entry that may run unattended and keeps the rest human-invoked; after a fix merges the leader records it with the eval proposal merged verb",
        "skills/bee-eval-upkeep/SKILL.md gains the check step: read proposals_due and verdicts, start the bee-evolving drafting entry for proposals_due, and mail waggledance on a not_moved verdict",
        "docs/knowledge/areas/workflow-state/eval-proposals.md states D1 to D6 citing factory-p4-close-loop D-numbers one per line, eval-upkeep.md links to it, and docs/config-reference.md lists the new eval keys",
        "the regen chain ran, the skill trigger and skill tests pass, and the release manifest check passes"
      ],
      "why": "The drafting entry and the check step are the runtime half of P4.",
      "out_of_scope": ["code"],
      "prohibitions": ["ASD-STE100 prose", "No code comments", "Do not weaken Gate A or Gate B"]
    },
    "action": "Edit both skills with the bee-writing-skills discipline the repo tests enforce. Write the concept with the frontmatter shape of eval-scores.md. Run the full regen chain (bee dev regen), restore .claude/skills per the beehive build notes, run bee knowledge index and bee knowledge check, and commit the regenerated indexes.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- skill && .bee/bin/bee dev release-manifest --check",
    "acceptance": "All truths hold; skill tests green; manifest check passes; knowledge check reports no new error."
  },
  {
    "id": "fp4-4",
    "title": "Pin the proposal fold, the retire and recur rule and the after-merge verdicts with independent tests",
    "feature": "factory-p4-close-loop",
    "lane": "standard",
    "role": "test",
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/eval_proposals.rs",
      "packages/bee-rs/crates/bee/src/verbs/eval_group.rs"
    ],
    "read_first": ["docs/history/factory-p4-close-loop/CONTEXT.md", "docs/history/factory-p4-close-loop/plan.md"],
    "decisions": ["D1", "D2", "D3", "D5", "D6", "e99dd370-5593-4845-be0e-19ffbb152881"],
    "affects_skills": [],
    "affects_specs": ["workflow-state"],
    "deps": ["fp4-1", "fp4-2", "fp4-3"],
    "must_haves": {
      "truths": [
        "the built binary in a temp onboarded repo runs one full cycle: errors at the threshold give a candidate and proposals_due, a draft removes it from proposals_due, merged records a baseline, too few timing rows give too_few_runs, enough rows with fewer events give moved, and a second case with the same rate gives not_moved and puts the key back in proposals_due",
        "a no_change key stays out of candidates with 9 later events and returns with 10",
        "the eval proposal add verb refuses a second draft for one key and writes nothing",
        "the eval run with --dry-run --json on the real store at /mnt/data/Projects/goglbe/beehive exits 0, lists proposals_due, and writes nothing there"
      ],
      "why": "A code cell never certifies itself.",
      "out_of_scope": ["production code changes"],
      "prohibitions": ["No code comments", "Do not change production code", "Never write the real store"]
    },
    "action": "You are the independent tester for fp4-1 to fp4-3. Read their diffs. Add tests for each truth in the existing test modules. Run the built binary against the real store only with --dry-run. If a truth fails, stop and report [BLOCKED] with the failing output. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- proposal",
    "acceptance": "All truths hold with named tests; proposal and eval tests green."
  }
]
```

## Proof

- Cells: the verify line of each cell.
- Feature: `bee test` once in the worktree with a private `CARGO_TARGET_DIR`.
- Live, after merge: the eval run with --dry-run on the real store lists proposals_due.
