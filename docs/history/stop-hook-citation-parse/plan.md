# stop-hook-citation-parse — plan

Lane: small. Class: bugfix. Source: spec-drop sup-20261204-5c1a.
Decisions: D1 in CONTEXT.md.
Playbook: skills/bee-planning/playbooks/bugfix.md (situation bugfix/bug-fix.md).

## Summary

The Stop uncited-reply check drops each line with an `[unverified` marker
before it reads the inline citations. A `[n]` on that line is lost, and a
reply with a correct `Nguồn:` block is blocked. The fix reads the citations
from the whole reply and keeps the line drop for the size measure only.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|---|---|---|---|
| 1 | marker lines drop before the citation read | read | packages/bee-rs/crates/bee/src/hooks/session_close/claims.rs:54 | `.filter(\|line\| !line.contains("[unverified"))` |
| 2 | the citation read sees only the kept text | read | packages/bee-rs/crates/bee/src/hooks/session_close/claims.rs:58 | `(long && !is_cited(&text)).then(\|\| UNCITED_WARNING.to_string())` |
| 3 | reply 406 holds its only inline [13] on a marker line | ran | `python3` extract of transcript event 406 | `... [unverified, theo tài liệu Cloudflare]. ... không có `.dev.vars` [13].` |
| 4 | reply 437 holds its only inline [14] inside the marker | ran | `python3` extract of transcript event 437 | `[unverified, docs tôi tìm được không nói thẳng điều này; nhưng dashboard chỉ cho chọn DB của chính tài khoản đó [14]]` |

## Cells

| Cell | Role | Files | Depends on |
|---|---|---|---|
| shc-1 | code | claims.rs, tests.rs | - |
| shc-1c | test | tests.rs | shc-1 |
| shc-2 | writer | docs/knowledge/areas/hook-runtime/overview.md | shc-1 |

## Deviation

Bugfix step 6 asks for the red test and the fix in two commits. Rule
agents-one-commit-per-cell keeps one commit for shc-1. The red output of
the regression test before the fix goes on the shc-1 cap proof, and
shc-1c reproduces red by reverting claims.rs locally.

The binary-surface repro (the installed `bee hook session-close` in a
sandbox) printed nothing, because the sandbox did not meet a hook
precondition. The test drives the Stop hook entry `run_inner_as` through
`run_stop_transcript` instead.
