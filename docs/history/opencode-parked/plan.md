# opencode-parked — Plan

Playbook: skills/bee-planning/playbooks/bugfix.md (situation skills/bee-planning/playbooks/bugfix/bug-fix.md)

Lane: small. Class: bugfix. Decisions: CONTEXT.md D1–D2.

## Summary

One test-role cell adds an ignore reason to the 22 opencode contract tests.

Gather skipped: one file.
architect skipped: attributes only.
formal skipped: no state.
tutorial skipped: no new surface.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The target holds 22 tests. | read | packages/bee-rs/crates/bee/tests/opencode_plugin_contracts.rs | `#[test]` |

## Throughput checkpoint

- Blocking first steps: the gate.
- Independent workstreams: n/a: one cell.
- Shared mutable state: none.
- Smallest safe decomposition: one cell.

## Cells

```json
[
  {
    "id": "ocp-1",
    "title": "Ignore the opencode plugin contract tests while opencode support is parked",
    "feature": "opencode-parked",
    "lane": "small",
    "role": "test",
    "files": [
      "packages/bee-rs/crates/bee/tests/opencode_plugin_contracts.rs"
    ],
    "read_first": [
      "docs/history/opencode-parked/CONTEXT.md"
    ],
    "decisions": [
      "D1",
      "D2",
      "8c2fe638-dd97-4102-a3c4-946ab4daf289"
    ],
    "affects_skills": [],
    "affects_specs": [
      "hook-runtime"
    ],
    "deps": [],
    "must_haves": {
      "truths": [
        "every test in tests/opencode_plugin_contracts.rs carries the ignore reason naming decision 8c2fe638 and PBI p-f892c9f4",
        "the opencode_plugin_contracts target runs 0 tests and 22 ignored, and exits 0",
        "no test body and no file outside that test file changes"
      ],
      "why": "The owner parked opencode support; its contract target was the only red target in every full suite.",
      "out_of_scope": [
        "opencode source, projections, onboarding"
      ],
      "prohibitions": [
        "No code comments",
        "Do not change test bodies"
      ]
    },
    "action": "Add the D1 ignore attribute above every #[test] in tests/opencode_plugin_contracts.rs. Run the cell verify and report the passed/ignored counts. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test opencode_plugin_contracts",
    "acceptance": "0 run, 22 ignored, exit 0."
  }
]
```

## Proof

- Cell verify; `bee test` once in the worktree.
