# citation-matcher-scope — Plan

Playbook: skills/bee-planning/playbooks/bugfix.md (situation skills/bee-planning/playbooks/bugfix/bug-fix.md)

Lane: standard. Class: bugfix. Decisions: CONTEXT.md D1–D4.

## Summary

One code cell scopes citation tokens to the marker's sentence; one tester.

Gather skipped: the leader read citations.rs and claims.rs; anchors in CONTEXT.md.
architect skipped: one function.
formal skipped: no state.
tutorial skipped: no new surface.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | Tokens come from every line holding the marker. | read | packages/bee-rs/crates/bee/src/hooks/session_close/citations.rs:192 | `if inline_numbers(line).contains(&n) {` |

## Throughput checkpoint

- Blocking first steps: the gate.
- Independent workstreams: n/a: one function.
- Shared mutable state: none.
- Smallest safe decomposition: fix, tester.

## Cells

```json
[
  {
    "feature": "citation-matcher-scope",
    "lane": "standard",
    "read_first": [
      "docs/history/citation-matcher-scope/CONTEXT.md"
    ],
    "affects_skills": [],
    "affects_specs": [
      "hook-runtime"
    ],
    "id": "cms-1",
    "title": "Take citation tokens from the marker's own sentence",
    "role": "code",
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/session_close/citations.rs",
      "packages/bee-rs/crates/bee/src/hooks/session_close/tests.rs"
    ],
    "decisions": [
      "D1",
      "D2",
      "D3",
      "fc04473b-a892-49d3-93ba-8136051e76f1"
    ],
    "deps": [],
    "must_haves": {
      "truths": [
        "a line 'commit `abc1234` [1]. Eleven of twelve runs went red [2].' checks [2] without the abc1234 token",
        "a sentence holding [n] with a backtick span still needs that span in the cited window",
        "the Sources entry spans still count as tokens",
        "the not-found text quotes its token in backticks"
      ],
      "why": "Spans from a neighbouring claim failed correct citations and caused 59 stop-blocks in a day (proposal b7ed0604a9f5).",
      "out_of_scope": [
        "which markers are required"
      ],
      "prohibitions": [
        "No code comments"
      ]
    },
    "action": "Tests red-first in session_close tests. Split each reply line into sentences per D1 and collect spans only from sentences that hold [n]. Quote the token in the not-found text. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- session_close",
    "acceptance": "Truths hold with named tests; clippy clean."
  },
  {
    "feature": "citation-matcher-scope",
    "lane": "standard",
    "read_first": [
      "docs/history/citation-matcher-scope/CONTEXT.md"
    ],
    "affects_skills": [],
    "affects_specs": [
      "hook-runtime"
    ],
    "id": "cms-2",
    "title": "Pin sentence-scoped citation tokens with independent tests",
    "role": "test",
    "tester_rule": true,
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/session_close/tests.rs"
    ],
    "decisions": [
      "D1",
      "D3",
      "fc04473b-a892-49d3-93ba-8136051e76f1"
    ],
    "deps": [
      "cms-1"
    ],
    "must_haves": {
      "truths": [
        "each cms-1 truth has a named test that fails when its change is reverted",
        "a reply with a wrong citation still blocks"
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
    "action": "You are the independent tester for cms-1. Read its diff, revert it locally to see tests fail, restore, add missing tests. Run reverts in a scratch copy, never leave production files changed. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- session_close",
    "acceptance": "Truths hold; the report carries the red runs."
  }
]
```

## Proof

- Cell verify; `bee test` once in the worktree.
