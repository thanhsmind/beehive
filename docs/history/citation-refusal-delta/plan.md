# citation-refusal-delta — Plan

Playbook: skills/bee-planning/playbooks/bugfix.md (situation skills/bee-planning/playbooks/bugfix/bug-fix.md)

Lane: small. Class: bugfix. Decisions: CONTEXT.md D1–D2. Test contract: decision `3c45515f`.

## Summary

One cell appends one shared sentence to four refusal texts.

Gather skipped: four constants, anchors in CONTEXT.md.
architect skipped: one constant.
formal skipped: no state.
tutorial skipped: no new surface.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The uncited refusal names no reply shape. | read | packages/bee-rs/crates/bee/src/hooks/session_close/claims.rs:42 | `cite each checked fact as [n] with a matching Sources line, or mark it [unverified].` |

## Throughput checkpoint

- Blocking first steps: the gate.
- Independent workstreams: n/a: one cell.
- Shared mutable state: none.
- Smallest safe decomposition: one cell.

## Cells

```json
[
  {
    "id": "crd-1",
    "title": "End every citation refusal with a reply-with-only-the-fix sentence",
    "feature": "citation-refusal-delta",
    "lane": "small",
    "role": "code",
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/session_close/claims.rs",
      "packages/bee-rs/crates/bee/src/hooks/session_close/citations.rs",
      "packages/bee-rs/crates/bee/src/hooks/session_close/tests.rs"
    ],
    "read_first": [
      "docs/history/citation-refusal-delta/CONTEXT.md"
    ],
    "decisions": [
      "D1",
      "D2",
      "3c45515f-13e1-4ebd-8dc0-16ecdeb240bf"
    ],
    "affects_skills": [],
    "affects_specs": [
      "hook-runtime"
    ],
    "deps": [],
    "must_haves": {
      "truths": [
        "the four citation refusal texts each end with the one shared reply-with-only-the-fix sentence from a single constant",
        "the checks and their triggers are unchanged: every existing session_close test stays green"
      ],
      "why": "The owner saw every reply twice because the agent re-sent the whole answer after a refusal.",
      "out_of_scope": [
        "citation check logic"
      ],
      "prohibitions": [
        "No code comments"
      ]
    },
    "action": "Test red-first: assert each of the four refusal texts ends with the shared sentence. Add the constant and append it. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- session_close",
    "acceptance": "Truths hold with named tests; clippy clean."
  }
]
```

## Proof

- Cell verify; `bee test` once in the worktree.
