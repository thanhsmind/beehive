# Memory Scan Project Scope — Context

**Feature slug:** memory-scan-project-scope
**Date:** 2026-12-01
**Shaping session:** complete
**Scope:** Standard
**Domain types:** RUN

## Feature Boundary

The memory-note scans after a tool call and at Stop judge only the memory dirs of the session's own project. The feature ends at those scans, the session-start snapshot and the carried named list.

## Locked Decisions

| ID | Decision | Rationale (only if it changes implementation) |
|----|----------|-----------------------------------------------|
| D1 | The PostToolUse scan, the Stop scan, the session-start snapshot and the carried named list cover only `<home>/.claude/projects/<key>/memory/` where `<key>` is the Claude project key of the session cwd, of the main checkout root, or of a worktree root of that repo. A note under another project's memory dir never causes a block. The PreToolUse Write/Edit/MultiEdit guard still covers every project's memory dir. | Decision 938f3b71. A concurrent session in another project changes notes after this session starts; only the project key tells the two apart. |

## Canonical References

- `docs/knowledge/areas/hook-runtime/write-guard-request-shapes.md` — the memory-note arm and its scan scope.
- `docs/history/memory-guard-set-coverage/CONTEXT.md` — the guard this scope narrows.
