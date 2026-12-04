# stop-source-path-token — plan

Lane: small. Class: bugfix. Source: spec-drop sup-20261204-5c1a.
Decisions: D1 in CONTEXT.md (decision 53477318).
Playbook: skills/bee-planning/playbooks/bugfix.md (situation bugfix/bug-fix.md).

## Summary

The Stop source check reads `` `path:36-47`: `` as one path, because the
trailing `:` blocks the trim of the closing backtick. The fix strips the
trailing punctuation set and the backtick until the word is stable.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|---|---|---|---|
| 1 | the trim set has no `:` | read | packages/bee-rs/crates/bee/src/hooks/session_close/citations.rs:89 | `.trim_end_matches([',', '.', ';', ')'])` |
| 2 | the live hook refuses the shape | ran | `.bee/bin/bee hook session-close` on a repro transcript | `citations.rs:79-90`:: file not found` |

## Cells

| Cell | Role | Files | Depends on |
|---|---|---|---|
| sspt-1 | code | citations.rs, tests.rs | - |
| sspt-1c | test | tests.rs | sspt-1 |
| sspt-2 | writer | docs/knowledge/areas/hook-runtime/overview.md | sspt-1 |

## Deviation

Bugfix step 6 asks for the red test and the fix in two commits. Rule
agents-one-commit-per-cell keeps one commit for sspt-1. The red output of
the regression test before the fix goes on the sspt-1 cap proof, and
sspt-1c reproduces red by reverting citations.rs locally.
