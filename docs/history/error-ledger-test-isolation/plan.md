# error-ledger-test-isolation — Plan

Playbook: skills/bee-planning/playbooks/feature.md (situation skills/bee-planning/playbooks/feature/feature.md)

Lane: small. Class: bugfix. Decisions: CONTEXT.md D1–D4. Test contract: decision `fdb66d45`.

## Summary

Cell elti-1 makes the error ledger writer refuse non-temporary roots in a test build, red-first. Cell elti-2 is the independent tester.

Gather skipped: the leader reproduced the row growth and read errors.rs and worker_guard.rs; anchors are in CONTEXT.md.
architect skipped: one guard in one writer function.
formal skipped: no concurrent state.
tutorial skipped: no new surface.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | Every ledger write goes through one function. | read | packages/bee-rs/crates/bee/src/errors.rs:216 | `let _ = append_jsonl(&root.join(".bee").join("logs").join("errors.jsonl"), &row);` |
| 2 | A guard denial with no payload cwd falls back to the process directory. | read | packages/bee-rs/crates/bee/src/hooks/worker_guard.rs:114 | `.or_else(\|\| std::env::current_dir().ok())` |

## Throughput checkpoint

- Blocking first steps: the gate; then elti-1.
- Independent workstreams: n/a: one function and its tests.
- Shared mutable state: the checkout ledger, which the fix stops tests from touching.
- Smallest safe decomposition: fix, tester.

## Cells

```json
[
  {
    "id": "elti-1",
    "title": "Keep test builds from writing the error ledger of a real store",
    "feature": "error-ledger-test-isolation",
    "lane": "small",
    "role": "code",
    "files": [
      "packages/bee-rs/crates/bee/src/errors.rs"
    ],
    "read_first": ["docs/history/error-ledger-test-isolation/CONTEXT.md", "packages/bee-rs/crates/bee/src/errors.rs", "packages/bee-rs/crates/bee/src/hooks/worker_guard.rs"],
    "decisions": ["D1", "D2", "fdb66d45-bead-4915-8ef6-728e6aede888"],
    "affects_skills": [],
    "affects_specs": ["rust-runtime"],
    "deps": [],
    "must_haves": {
      "truths": [
        "in a cfg(test) build the error ledger writer appends nothing when the root is not under std::env::temp_dir()",
        "in a cfg(test) build the writer still appends a row under a temporary root, so the existing ledger tests stay green",
        "the release build writes the ledger for any root, unchanged"
      ],
      "why": "Unit tests wrote guard-deny rows into the main ledger and the eval loop read them as worker friction (eval proposal f614d2cac829).",
      "out_of_scope": ["cleaning existing ledger rows", "worker_guard mode A rules"],
      "prohibitions": ["No code comments", "Never edit .bee/*.jsonl by hand"]
    },
    "action": "Write the failing test first: a test that records an event under a root outside temp_dir (for example a tempdir path rebased under the crate's CARGO_MANIFEST_DIR target folder, cleaned after) and asserts no errors.jsonl appears. Watch it fail. Then gate record_with_job with cfg!(test) and a temp_dir prefix check on the canonical root. Run every errors and hook test. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- errors",
    "acceptance": "All truths hold with named tests; errors and hooks tests green; clippy clean."
  },
  {
    "id": "elti-2",
    "title": "Prove the worker_guard and errors tests leave the checkout ledger untouched",
    "feature": "error-ledger-test-isolation",
    "lane": "small",
    "role": "test",
    "files": [
      "packages/bee-rs/crates/bee/src/errors.rs"
    ],
    "read_first": ["docs/history/error-ledger-test-isolation/CONTEXT.md"],
    "decisions": ["D1", "fdb66d45-bead-4915-8ef6-728e6aede888"],
    "affects_skills": [],
    "affects_specs": ["rust-runtime"],
    "deps": ["elti-1"],
    "must_haves": {
      "truths": [
        "running the worker_guard, write_guard and errors unit tests in this worktree adds zero rows to the ledger of the control checkout at /mnt/data/Projects/goglbe/beehive, measured as a line count before and after",
        "a named test pins that a non-temporary root gets no ledger row in a test build"
      ],
      "why": "A code cell never certifies itself.",
      "out_of_scope": ["production code changes"],
      "prohibitions": ["No code comments", "Do not change production code", "Never write the real store"]
    },
    "action": "You are the independent tester for elti-1. Read its diff. Count lines of /mnt/data/Projects/goglbe/beehive/.bee/logs/errors.jsonl, run the worker_guard, write_guard and errors unit tests, count again, and report both numbers. Add any missing named test. If a truth fails, stop and report [BLOCKED] with the output. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- errors",
    "acceptance": "Both truths hold; the counts are in the report.",
    "tester_rule": true
  }
]
```

## Proof

- Cells: the verify line of each cell.
- Feature: `bee test` once in the worktree with a private `CARGO_TARGET_DIR`, with the control ledger line count before and after.
- Live, after merge: `bee eval proposal merged --key f614d2cac829 --commit <sha>`.
