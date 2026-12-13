# citation-refusal-delta — Context

## Feature Boundary

The owner reported that every reply arrived twice (2026-12-13). Cause: when the session-close hook refuses a reply for a citation, the agent re-sends the whole answer, so the human reads the first version and then a near copy. The refusal texts tell the agent what to fix but not how to answer.

## What exists today

- Four refusal texts end the agent's turn with a fix request: `WARNING`, `UNCITED_WARNING` and `NO_MARKER_WARNING` in `hooks/session_close/claims.rs:32-44`, and the "cited source(s) did not check out" text in `hooks/session_close/citations.rs:50-53`.
- None of them says what the next reply should contain.

## Locked Decisions

- D1: Each of the four refusal texts ends with one shared sentence: "Reply with only the corrected [n] markers and the Sources list; the human already has the answer, so do not repeat it." The sentence lives in one constant that all four use.
- D2: Nothing else changes: the checks, their triggers and the rule name stay as they are.

## Read set

### Knowledge

| Concept | Why it matters |
|---------|----------------|
| `docs/knowledge/areas/hook-runtime/hook-runtime-the-worker-outward-guard.md` | Hook output conventions. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/hooks/session_close/claims.rs` | Three refusal texts. |
| `packages/bee-rs/crates/bee/src/hooks/session_close/citations.rs` | The failed-citation text. |

## Outstanding Questions

None.
