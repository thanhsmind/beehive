# factory-p5-bench-runner — Plan

Playbook: skills/bee-planning/playbooks/feature.md (situation skills/bee-planning/playbooks/feature/feature.md)

Lane: standard. Class: feature. Decisions: CONTEXT.md D1–D7; bounds decision `40f1da30`.

## Summary

Run verb with caps, report verb, docs, tester.

Gather skipped: the leader ran the trial and read the herding flags; anchors in CONTEXT.md.
architect skipped: one verb group in the eval family shape.
formal skipped: the run loop is sequential.
tutorial skipped: the concept page in fp5-3 is the reader doc.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The trial overstated tokens by summing every usage line. | read | .bee/mailbox/job-1797167296960-3388629-1/report-1.md:7 | `A transcript repeats one message's usage on several lines.` |

## Throughput checkpoint

- Blocking first steps: the gate; then fp5-1.
- Independent workstreams: n/a: one module.
- Shared mutable state: `.bee/bench/runs.jsonl`, append-only.
- Smallest safe decomposition: run verb, report, docs, tester.

## Cells

```json
[
  {
    "feature": "factory-p5-bench-runner",
    "lane": "standard",
    "read_first": [
      "docs/history/factory-p5-bench-runner/CONTEXT.md"
    ],
    "affects_skills": [],
    "affects_specs": [
      "workflow-state"
    ],
    "id": "fp5-1",
    "title": "Add the bench task file, token meter and run verb with the owner's caps",
    "role": "code",
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/bench_group.rs",
      "packages/bee-rs/crates/bee/src/verbs/mod.rs",
      "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
      "docs/config-reference.md"
    ],
    "decisions": [
      "D1",
      "D2",
      "D3",
      "D4",
      "D5",
      "D7",
      "a304a063-aa3a-42c3-89f4-b0177ad05657"
    ],
    "deps": [],
    "must_haves": {
      "truths": [
        "the task file parser reads id, base, check, forbid and the body and refuses a file missing base or check",
        "the token meter counts one usage per message id from a transcript fixture",
        "a run crossing a per-run cap is cancelled and recorded with outcome capped and the cap name",
        "the batch stops before a launch when the remaining budget is below one run's cap, and after max_capped capped runs",
        "a transcript naming a forbid entry gives outcome contaminated",
        "each run appends one bee-bench-run/1 row to .bee/bench/runs.jsonl",
        "the bench config block is read with the owner's defaults and documented"
      ],
      "why": "P5 needs a runner that holds the owner's bounds (decision 40f1da30).",
      "out_of_scope": [
        "choosing tasks",
        "the report"
      ],
      "prohibitions": [
        "No code comments",
        "No live model call in tests"
      ]
    },
    "action": "Tests red-first on fixtures; inject the herding launcher and cancel behind a trait so tests never start a model. Build verbs/bench_group.rs with the task parser, meter, caps, run loop and row writer; register bench run in the registry; document the bench config block. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- bench",
    "acceptance": "All truths hold with named tests; clippy clean."
  },
  {
    "feature": "factory-p5-bench-runner",
    "lane": "standard",
    "read_first": [
      "docs/history/factory-p5-bench-runner/CONTEXT.md"
    ],
    "affects_skills": [],
    "affects_specs": [
      "workflow-state"
    ],
    "id": "fp5-2",
    "title": "Add the bench report with spread",
    "role": "code",
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/bench_group.rs",
      "packages/bee-rs/crates/bee/src/generated/registry_payload.json"
    ],
    "decisions": [
      "D6",
      "a304a063-aa3a-42c3-89f4-b0177ad05657"
    ],
    "deps": [
      "fp5-1"
    ],
    "must_haves": {
      "truths": [
        "the bench report prints one row per task and setup with runs, correct, capped, contaminated, and mean and min-max of output, cache-read and seconds",
        "the report footer names what the numbers cannot show",
        "--json gives the same rows"
      ],
      "why": "P5 asks for a correctness-by-cost table with spread.",
      "out_of_scope": [
        "the run loop"
      ],
      "prohibitions": [
        "No code comments"
      ]
    },
    "action": "Tests red-first on a runs.jsonl fixture. Add bench report to bench_group.rs and the registry. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- bench",
    "acceptance": "Truths hold with named tests."
  },
  {
    "feature": "factory-p5-bench-runner",
    "lane": "standard",
    "read_first": [
      "docs/history/factory-p5-bench-runner/CONTEXT.md"
    ],
    "affects_skills": [],
    "affects_specs": [
      "workflow-state"
    ],
    "id": "fp5-3",
    "title": "Document the bench verbs and the benchmark procedure",
    "role": "docs",
    "files": [
      "docs/knowledge/areas/workflow-state/bench.md",
      "docs/knowledge/index.md"
    ],
    "decisions": [
      "D1",
      "D2",
      "D4",
      "D6"
    ],
    "deps": [
      "fp5-2"
    ],
    "must_haves": {
      "truths": [
        "a concept page explains the task file, the run verb, the caps and the report, citing D1-D7",
        "the knowledge index lists it"
      ],
      "why": "The next leader picks the 5 tasks from this page.",
      "out_of_scope": [
        "code"
      ],
      "prohibitions": [
        "No code comments"
      ]
    },
    "action": "Write the concept page through the house style and run bee knowledge index.",
    "verify": "/mnt/data/Projects/goglbe/beehive/.bee/bin/bee knowledge lint",
    "acceptance": "Lint clean."
  },
  {
    "feature": "factory-p5-bench-runner",
    "lane": "standard",
    "read_first": [
      "docs/history/factory-p5-bench-runner/CONTEXT.md"
    ],
    "affects_skills": [],
    "affects_specs": [
      "workflow-state"
    ],
    "id": "fp5-4",
    "title": "Pin the bench caps, meter, contamination and report with independent tests",
    "role": "test",
    "tester_rule": true,
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/bench_group.rs"
    ],
    "decisions": [
      "D3",
      "D4",
      "D5",
      "D6",
      "a304a063-aa3a-42c3-89f4-b0177ad05657"
    ],
    "deps": [
      "fp5-1",
      "fp5-2",
      "fp5-3"
    ],
    "must_haves": {
      "truths": [
        "each fp5-1 and fp5-2 truth has a named test that fails when its change is reverted",
        "bench run --dry-run on a fixture task lists the planned runs and writes nothing"
      ],
      "why": "A code cell never certifies itself.",
      "out_of_scope": [
        "production code changes"
      ],
      "prohibitions": [
        "No code comments",
        "Do not change production code",
        "No live model call"
      ]
    },
    "action": "You are the independent tester for fp5-1 and fp5-2. Revert each change in a scratch copy to see its test fail; never leave production files changed. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- bench",
    "acceptance": "Truths hold; the report carries the red runs."
  }
]
```

## Proof

- Cells: their verify lines.
- Feature: `bee test` once in the worktree.
- Live, after merge: `bee bench run --dry-run` on a real task file.
