# Memory Guard Set Coverage — Context

**Feature slug:** memory-guard-set-coverage
**Date:** 2026-12-01
**Shaping session:** complete
**Scope:** Standard
**Domain types:** RUN

## Feature Boundary

The memory-note write guard and the Stop citation checks test the whole set of states they exist to catch; the feature ends at those two hooks.

## Locked Decisions

| ID | Decision | Rationale (only if it changes implementation) |
|----|----------|-----------------------------------------------|
| D1 | The write guard refuses any write that leaves a memory note under `<home>/.claude/projects/<dir>/memory/` (except `MEMORY.md`) with no line that starts `Home:`. The `type:` frontmatter does not change the result. | Decision 818ada0c; pattern 20260729. |
| D2 | The guard checks every write tool: Write, Edit, MultiEdit, apply_patch and Bash/exec. A shell heredoc or redirect with a literal body is checked on its result. Any other shell write into a memory note is refused, and the FIX names the Write tool. | Decision 818ada0c; pattern 20260713. Over-flagging is accepted. |
| D3 | An `[unverified]` marker covers only the line it is on. The other lines of a long uncited reply that ran tools still need a citation. | Decision e0b43ca2; pattern 20260729. |
| D4 | A backticked JSON fragment in a Sources or Nguồn line is not a command source. | Decision e0b43ca2; recorded mailbox reflect. |

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/hook-runtime/write-guard-request-shapes.md | suspect | The request shapes the write guard reads, Bash included. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/hooks/write_guard/memory_note.rs` | The memory-note path test, the trigger, and the refusal text. |
| `packages/bee-rs/crates/bee/src/hooks/write_guard/main.rs` | Where a write target reaches `memory_note_denial`; the shell write-target extraction. |
| `packages/bee-rs/crates/bee/src/hooks/session_close/claims.rs` | `uncited_checked_reply_warning` and its `[unverified]` skip. |
| `packages/bee-rs/crates/bee/src/hooks/session_close/citations.rs` | `find_command_source`, which reads a backticked span as a command. |

## Canonical References

- `docs/knowledge/patterns/20260713-a-guard-that-tests-one-state-is-a*.md` — the guard must test the whole set.
- `docs/knowledge/patterns/20260729-a-gate-keyed-on-an-annotation-misses-exactly-what-it-exists-to-catch.md` — derive the trigger from the artifact.
