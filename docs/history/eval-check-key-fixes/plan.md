# eval-check-key-fixes — Plan

Playbook: skills/bee-planning/playbooks/bugfix.md (situation skills/bee-planning/playbooks/bugfix/bug-fix.md)

Lane: standard. Class: bugfix. Decisions: CONTEXT.md D1–D5. Test contract: decision `33e557ca-28e5-445a-a3bc-fb89c495d535`.

## Summary

Three independent code cells, one per file group, then one tester.

Gather skipped: the leader read every anchor and reproduced the guard refusals; anchors are in CONTEXT.md.
architect skipped: each change is one rule in one function.
formal skipped: no concurrent state.
tutorial skipped: no new surface beyond one config knob.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | A check rate with no rows is zero. | read | packages/bee-rs/crates/bee/src/verbs/eval_proposals.rs:157 | `let value = if exposure == 0 { 0.0 } else { events as f64 / exposure as f64 };` |
| 2 | Any gate set to false counts as a reopen. | read | packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs:753 | `reopen: note.contains(" set to false"),` |

## Throughput checkpoint

- Blocking first steps: the gate.
- Independent workstreams: eck-1, eck-2, eck-3 touch disjoint files.
- Shared mutable state: none.
- Smallest safe decomposition: three fixes, one tester.

## Cells

```json
[
  {
    "feature": "eval-check-key-fixes",
    "lane": "standard",
    "affects_skills": [],
    "affects_specs": [
      "workflow-state"
    ],
    "read_first": [
      "docs/history/eval-check-key-fixes/CONTEXT.md"
    ],
    "id": "eck-1",
    "title": "Withhold a check-key verdict until enough scored rows exist and skip calibration rows",
    "role": "code",
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/eval_proposals.rs",
      "packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs",
      "docs/config-reference.md"
    ],
    "decisions": [
      "D1",
      "D2",
      "33e557ca-28e5-445a-a3bc-fb89c495d535"
    ],
    "deps": [],
    "must_haves": {
      "truths": [
        "a merged check key with 500 timing rows and fewer than 20 scored rows of its check after the merge has no verdict",
        "a merged check key with enough timing and scored rows gets moved or not_moved by the ratio",
        "failing score rows with calibration true add nothing to window_events or check_rate",
        "eval.thresholds.min_scored_after_merge is read with default 20 and documented"
      ],
      "why": "A check-key verdict with zero exposure reads as moved (PBI p-4534c0ca); calibration rows read as failures (PBI p-f6e1e807).",
      "out_of_scope": [
        "fingerprint key verdicts"
      ],
      "prohibitions": [
        "No code comments"
      ]
    },
    "action": "Tests red-first in the existing eval_proposals test module. Add the scored-row floor to merged_checks for check: keys, read the threshold in the eval config next to after_merge_min_runs, skip calibration rows in window_events and check_rate. Document the knob in docs/config-reference.md. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- proposal",
    "acceptance": "All truths hold with named tests; clippy clean."
  },
  {
    "feature": "eval-check-key-fixes",
    "lane": "standard",
    "affects_skills": [],
    "affects_specs": [
      "workflow-state"
    ],
    "read_first": [
      "docs/history/eval-check-key-fixes/CONTEXT.md"
    ],
    "id": "eck-2",
    "title": "Stop the clean-close check failing a feature on an owner gate rejection",
    "role": "code",
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs",
      "packages/bee-rs/crates/bee/src/verbs/eval_l0.rs"
    ],
    "decisions": [
      "D3",
      "33e557ca-28e5-445a-a3bc-fb89c495d535"
    ],
    "deps": [],
    "must_haves": {
      "truths": [
        "a feature whose only gate reopen is a gate set to false by a human actor passes clean-close and its reason names the owner rejection",
        "a feature with a gate set to false by auto or with no actor still fails clean-close",
        "the outcomes report reopen count is unchanged"
      ],
      "why": "An owner saying no at a gate is not rework by the agent (PBI p-0dd67b79).",
      "out_of_scope": [
        "stalled job and fix-first rules"
      ],
      "prohibitions": [
        "No code comments"
      ]
    },
    "action": "Tests red-first. Carry the human-actor flag on GateRow (reuse human_actor), count owner rejections apart in the clean-close input, keep the existing reopen count for the outcomes report. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- clean_close",
    "acceptance": "All truths hold with named tests; clippy clean."
  },
  {
    "feature": "eval-check-key-fixes",
    "lane": "standard",
    "affects_skills": [],
    "affects_specs": [
      "workflow-state"
    ],
    "read_first": [
      "docs/history/eval-check-key-fixes/CONTEXT.md"
    ],
    "id": "eck-3",
    "title": "Let read-only herded runs use grep and read-only for loops",
    "role": "code",
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/worker_guard.rs"
    ],
    "decisions": [
      "D4",
      "33e557ca-28e5-445a-a3bc-fb89c495d535"
    ],
    "deps": [],
    "must_haves": {
      "truths": [
        "in read-only mode grep -rn \"waiting-on\" src | head is allowed",
        "in read-only mode for k in a b; do rg -c \"$k\" src; done is allowed",
        "in read-only mode a for loop whose body writes a file is still refused",
        "a redirect to a file outside the job mailbox is still refused"
      ],
      "why": "Read-only advisors were refused plain searches, which no-guard-fight counts as guard fights (PBI p-7bbd21dc).",
      "out_of_scope": [
        "mode A rules",
        "write_guard"
      ],
      "prohibitions": [
        "No code comments"
      ]
    },
    "action": "Tests red-first in the worker_guard test module. Add grep to the read-only command set and accept a for loop whose body segments pass the existing read-only check. Keep every existing refusal. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- worker_guard",
    "acceptance": "All truths hold with named tests; clippy clean."
  },
  {
    "feature": "eval-check-key-fixes",
    "lane": "standard",
    "affects_skills": [],
    "affects_specs": [
      "workflow-state"
    ],
    "read_first": [
      "docs/history/eval-check-key-fixes/CONTEXT.md"
    ],
    "id": "eck-4",
    "title": "Pin the check-key verdict floor, calibration skip, owner rejection and read-only search with independent tests",
    "role": "test",
    "tester_rule": true,
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/eval_proposals.rs",
      "packages/bee-rs/crates/bee/src/verbs/eval_l0.rs",
      "packages/bee-rs/crates/bee/src/hooks/worker_guard.rs"
    ],
    "decisions": [
      "D1",
      "D2",
      "D3",
      "D4",
      "33e557ca-28e5-445a-a3bc-fb89c495d535"
    ],
    "deps": [
      "eck-1",
      "eck-2",
      "eck-3"
    ],
    "must_haves": {
      "truths": [
        "the eval run with --dry-run --json on the real store at /mnt/data/Projects/goglbe/beehive exits 0, lists no check:efficiency key, and writes nothing there",
        "each truth of eck-1 to eck-3 has a named test that fails when its change is reverted"
      ],
      "why": "A code cell never certifies itself.",
      "out_of_scope": [
        "production code changes"
      ],
      "prohibitions": [
        "No code comments",
        "Do not change production code",
        "Never write the real store"
      ]
    },
    "action": "You are the independent tester for eck-1 to eck-3. Read their diffs, revert each change locally to see its test fail, restore, and add any missing test. Run the built binary on the real store only with --dry-run. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- eval",
    "acceptance": "Truths hold; reports carry the red runs."
  }
]
```

## Proof

- Cells: the verify line of each cell.
- Feature: `bee test` once in the worktree.
- Live, after merge: the eval run with --dry-run on the real store.
