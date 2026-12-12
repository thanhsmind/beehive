# factory-p0-numbers — Plan

Playbook: skills/bee-planning/playbooks/feature.md (situation skills/bee-planning/playbooks/feature/feature.md)

Lane: standard. Class: feature. Decisions: CONTEXT.md D1–D8.

## Summary

Cell fpn-1 captures usage for every transport and writes the dispatch role on each job. Cell fpn-2 extends `bee report outcomes` with leader tokens, human interactions, coverage and `--outliers`. Cell fpn-4 writes the knowledge concept for the cost number. Cell fpn-3 is the independent tester for all three. The cells run in series because fpn-1 and fpn-2 build the same crate.

architect skipped: the data shape is fixed by the existing job.json and scorecard rows; this feature adds fields, not a new model.
tutorial skipped: no other code calls these verbs as a library.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | Only the paseo path writes usage. | read | packages/bee-rs/crates/bee/src/herding/run.rs:4791 | `record_round_usage` |
| 2 | The scorecard sums job usage per feature. | read | packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs:744 | `job_cost` |
| 3 | The scorecard already reads the close usage records. | read | packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs:685 | `for path in json_files(&bee.join("usage")) {` |

## Throughput checkpoint

- Blocking first steps: the gate.
- Independent workstreams: n/a: all cells build one crate; parallel workers break each other's compile.
- Shared mutable state: `job.json` gains `role` and `usage.cost_basis`; fpn-2 only reads them.
- Smallest safe decomposition: one writer cell, one reader cell, one tester, one docs cell.

## Cells

```json
[
  {
    "id": "fpn-1",
    "title": "Capture usage for every herding transport and record the dispatch role on each job",
    "feature": "factory-p0-numbers",
    "lane": "standard",
    "role": "code",
    "files": [
      "packages/bee-rs/crates/bee/src/herding/run.rs",
      "packages/bee-rs/crates/bee/src/verbs/report_usage.rs",
      "packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs"
    ],
    "read_first": [
      "docs/history/factory-p0-numbers/CONTEXT.md",
      "docs/history/factory-p0-numbers/plan.md"
    ],
    "decisions": [
      "D1",
      "D2",
      "D3"
    ],
    "affects_skills": [],
    "affects_specs": [
      "bee-herding"
    ],
    "deps": [],
    "must_haves": {
      "truths": [
        "a paseo round whose provider is claude and whose inspect LastUsage has no numbers records usage summed from the worker's Claude transcript, with source claude-transcript, cost_usd null and cost_basis subscription",
        "a claude-session transport job records usage from its Claude transcript after each round, or usage_unavailable with the exact reason when no transcript resolves",
        "the pane path records usage or an explicit usage_unavailable reason; no job ends a round with neither key",
        "a provider row with a billed cost gets cost_basis provider, and a row with cost_usd 0 and more than zero tokens gets cost_basis zero-priced",
        "bee dispatch prepare puts --role <logical_tier> on the herding command it returns, and bee herding run writes role into job.json; a run without --role writes role null"
      ],
      "why": "257 of 2092 jobs carry cost and none after 2026-11-17, so no per-role or per-cell cost is credible (factory plan P0).",
      "out_of_scope": [
        "bee report outcomes",
        "a price table for Claude models"
      ],
      "prohibitions": [
        "No code comments",
        "Never invent a dollar figure"
      ]
    },
    "action": "Read CONTEXT.md root cause. In run.rs round_usage, add a claude provider branch: resolve the worker's Claude transcript (paseo inspect nativeHandle is the likely Claude session id; find <id>.jsonl under the claude projects root with the report_usage.rs discovery fn, made pub(crate) and shared, not copied) and sum input, output, cache_read, cache_write into the usage row with source claude-transcript, cost_usd null, cost_basis subscription. Add cost_basis to the pi and inspect rows per D2. Call the usage capture after each round on the claude-session transport (it knows session_id) and on the pane path (Claude agent: transcript; else usage_unavailable naming the agent). Add a --role flag to herding run parse_options; write role into every job.json writer (execute_new, paseo, claude-session). In prepare.rs put --role <economics.logical_tier> on every herding command it builds (claude_session_command and the paseo command). Write tests red-first for each truth with the existing run.rs test fixtures. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- herding",
    "acceptance": "All truths hold with named tests; herding tests green; clippy clean."
  },
  {
    "id": "fpn-2",
    "title": "Show leader tokens, human interactions, job coverage and token outliers in bee report outcomes",
    "feature": "factory-p0-numbers",
    "lane": "standard",
    "role": "code",
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs",
      "packages/bee-rs/crates/bee/src/verbs/state_group/waiting_on.rs",
      "packages/bee-rs/crates/bee/src/generated/registry_payload.json"
    ],
    "read_first": [
      "docs/history/factory-p0-numbers/CONTEXT.md",
      "docs/knowledge/areas/workflow-state/outcome-scorecard.md"
    ],
    "decisions": [
      "D4",
      "D5",
      "D6",
      "D7"
    ],
    "affects_skills": [],
    "affects_specs": [
      "workflow-state"
    ],
    "deps": [
      "fpn-1"
    ],
    "must_haves": {
      "truths": [
        "bee report outcomes --by-feature shows leader tokens from .bee/usage/<feature>.json totals, and not recorded when the file is absent",
        "bee report outcomes --by-feature shows human interactions per feature with its parts (human gate rows, owner-input audit rows, waiting-on marks) in text and JSON",
        "bee state waiting-on set appends one audit row of kind waiting-on with the feature and subject, unless waiting-on history already exists in a store the scorecard can read",
        "bee report outcomes --by-feature shows the share of jobs with usage, with role and with cell per feature",
        "bee report outcomes --outliers lists, per role, jobs whose ln(total_tokens) is above mean plus 3 standard deviations, names roles skipped for fewer than 8 jobs with usage, and supports --json",
        "the registry entry for bee report outcomes declares by-feature, since and outliers"
      ],
      "why": "The owner cannot see leader cost, human load or waste per feature (factory plan P0 steps 4 to 6).",
      "out_of_scope": [
        "usage capture in herding run",
        "new verbs"
      ],
      "prohibitions": [
        "No code comments",
        "Print not recorded, never 0, for a missing source"
      ]
    },
    "action": "Extend read_inputs, FeatureRow and scorecard in report_outcomes.rs per D4, D5, D7 and add the --outliers flag per D6 (pure fn over job rows, thin shell). Read the waiting-on writer first; if marks leave no history, add the audit row in waiting_on.rs. Declare the flags in the registry the way other verbs declare theirs (find the generator; regenerate rather than hand-edit if one exists). Tests red-first in the existing report_outcomes tests module with scorecard_write helpers. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- report_outcomes",
    "acceptance": "All truths hold with named tests; report_outcomes tests green; clippy clean."
  },
  {
    "id": "fpn-4",
    "title": "Explain the herded job cost number in a knowledge concept",
    "feature": "factory-p0-numbers",
    "lane": "standard",
    "role": "docs",
    "files": [
      "docs/knowledge/areas/bee-herding/job-usage-and-cost-basis.md",
      "docs/knowledge/areas/workflow-state/outcome-scorecard.md"
    ],
    "read_first": [
      "docs/history/factory-p0-numbers/CONTEXT.md",
      "docs/knowledge/areas/workflow-state/outcome-scorecard.md"
    ],
    "decisions": [
      "D2",
      "D8"
    ],
    "affects_skills": [],
    "affects_specs": [
      "bee-herding",
      "workflow-state"
    ],
    "deps": [
      "fpn-2"
    ],
    "must_haves": {
      "truths": [
        "docs/knowledge/areas/bee-herding/job-usage-and-cost-basis.md explains the 1.76 billion tokens for $19.51 split by model and the cost_basis values, citing factory-p0-numbers D2 on one line",
        "outcome-scorecard.md lists the new metrics (leader tokens, human interactions, coverage, --outliers) with their sources"
      ],
      "why": "A number nobody can explain is not used (factory plan P0 step 2).",
      "out_of_scope": [
        "code"
      ],
      "prohibitions": [
        "ASD-STE100 prose"
      ]
    },
    "action": "Write the concept with the same frontmatter shape as outcome-scorecard.md (type bee.area, bee.id, areas, decisions, sources, anchors). Update outcome-scorecard.md Metrics table. Run bee knowledge check on the two files.",
    "verify": ".bee/bin/bee knowledge check",
    "acceptance": "Both truths hold; knowledge check reports no new error for these files."
  },
  {
    "id": "fpn-3",
    "title": "Pin usage capture, job role and the new scorecard columns with independent tests",
    "feature": "factory-p0-numbers",
    "lane": "standard",
    "role": "test",
    "files": [
      "packages/bee-rs/crates/bee/src/herding/run.rs",
      "packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs"
    ],
    "read_first": [
      "docs/history/factory-p0-numbers/CONTEXT.md",
      "docs/history/factory-p0-numbers/plan.md"
    ],
    "decisions": [
      "D1",
      "D2",
      "D3",
      "D5",
      "D6"
    ],
    "affects_skills": [],
    "affects_specs": [
      "bee-herding",
      "workflow-state"
    ],
    "deps": [
      "fpn-1",
      "fpn-2",
      "fpn-4"
    ],
    "must_haves": {
      "truths": [
        "a Claude transcript with known token rows sums to the expected usage and cost_usd stays null",
        "a job without --role writes role null",
        "a role with 7 jobs with usage is skipped by --outliers and a role with one 3-sigma job lists exactly that job",
        "human interactions do not count a gate row with actor auto",
        "running bee report outcomes --by-feature --json and --outliers --json on the real store at /mnt/data/Projects/goglbe/beehive exits 0",
        "bee knowledge check reports no error for docs/knowledge/areas/bee-herding/job-usage-and-cost-basis.md"
      ],
      "why": "A code cell never certifies itself.",
      "out_of_scope": [
        "production code changes"
      ],
      "prohibitions": [
        "No code comments",
        "Do not change production code"
      ]
    },
    "action": "You are the independent tester for fpn-1, fpn-2 and fpn-4. Read their diffs (git log -p on this branch). Add tests in the existing test modules for each truth. Run the built binary from this worktree against the real store read-only (--root /mnt/data/Projects/goglbe/beehive). If a truth fails, stop and report [BLOCKED] with the failing output. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- report_outcomes",
    "acceptance": "All truths hold with named tests; report_outcomes and herding tests green."
  }
]
```

## Proof

- Cells: the verify line of each cell.
- Feature: `bee test` once in the worktree with a private `CARGO_TARGET_DIR`.
- Live: the built binary runs `bee report outcomes --by-feature` and `--outliers` on the real store.
