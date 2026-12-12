---
mode: standard
---

# Plan: Accept every common cited-reply shape in the Stop citation check

Playbook: skills/bee-planning/playbooks/bugfix/bug-fix.md (situation bug-fix)

Mode: `standard` — 0 risk flags. One code cell in the session_close hook and one independent test cell.

## Summary

Parse Sources entries in four list shapes and on the heading line, share the parser between the two citation checks, and name the real defect in the block text (CONTEXT.md D1-D5).

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | A heading with text after it is not a heading | read | `packages/bee-rs/crates/bee/src/hooks/session_close/claims.rs` `is_sources_heading` | `word.eq_ignore_ascii_case("sources") \|\| word.to_lowercase() == "nguồn"` |
| 2 | An entry must start with `[` | read | `claims.rs` `leading_number` | `let rest = line.trim().strip_prefix('[')?;` |
| 3 | citations.rs slices the rest after `[n]` by byte count | read | `citations.rs` `citation_source_warning` | `let rest = trimmed[n.len() + 2..].trim();` |
| 4 | 29 of 44 cited-and-blocked replies used shapes B, C, D | ran | local transcript scan, 2026-12-12 | `Counter({'A:heading-then-[n]': 15, 'D:heading-then-1.': 14, 'B:inline-sources-line': 10, 'C:heading-then-bullet-[n]': 5})` |

## Cells

- cshp-1 (code): failing regression tests first, then the parser and message fix.
- cshp-2 (test): independent check of cshp-1 against CONTEXT.md D1-D5.

```json
[
 {
  "id": "cshp-1",
  "title": "Accept bullet, numbered and same-line Sources entries in the Stop citation check",
  "feature": "cite-shapes",
  "role": "code",
  "lane": "standard",
  "files": [
   "packages/bee-rs/crates/bee/src/hooks/session_close/claims.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_close/citations.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_close/tests.rs",
   "docs/knowledge/areas/hook-runtime/overview.md"
  ],
  "action": "Follow docs/history/cite-shapes/CONTEXT.md D1-D5. Commit 1 (red): add tests in tests.rs next to a_vietnamese_nguon_sources_block_cites_a_checked_reply using tool_turn and long_reply: (B) `Sources: [1] `a.rs:1` · [2] `b.rs:2`` on one line with body markers [1] [2] passes; `**Nguồn:** [1] x` passes; (C) heading then `- [1] x` and `* [1] x` passes; (D) heading then `1. x` and `1) x` passes; true positives stay flagged: no markers and no Sources; a body `[2]` with entries only for 1 in each new shape; `[1] src/x.rs` with no heading; a numbered list `1. step` in the body with no Sources heading and no markers. Add message tests: Sources entries but no matching inline marker gives a warning that says to put the [n] next to the claim; inline markers but no Sources entries gives a warning that says to add a Sources block; neither gives the existing UNCITED_WARNING text. Add a citation_source_warning test that a `- [1] missing/file.rs:3` and a `1. missing/file.rs:3` entry each report `file not found`, and a same-line `Sources: [1] `cmdnotrun --x`` reports `command not run`. Run the filter and see them fail; commit. Commit 2 (green): in claims.rs replace leading_number-based parsing with one pub(crate) parser (for example `parse_sources(text) -> (Vec<&str> reply_lines, Vec<(String, String)> entries)`) that implements D1 and D2; is_sources_heading must also detect a heading word followed by `:` and more text (`Sources: …`, `**Nguồn:** …`), keeping plain `Sources`/`Nguồn` headings. Make is_cited use it. Make citation_source_warning in citations.rs use it instead of its own loop (no byte slicing by n.len()+2). Split the uncited warning per D4 into three texts; all keep the rule id agents-verify-before-agreeing. Keep unverified_agreement_warning behavior except that it uses the new parser through is_cited. No code comments. Then update docs/knowledge/areas/hook-runtime/overview.md B2 and B2c sentences that describe the accepted Sources shape and the block text, in ASD-STE100, citing cite-shapes D1-D4.",
  "goal": "A reply cited in any of the four common shapes passes the Stop hook, and an uncited checked reply still blocks with a message that names what is missing.",
  "affects_skills": [],
  "affects_specs": ["docs/knowledge/areas/hook-runtime/overview.md"],
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- hooks::session_close",
  "read_first": [
   "docs/history/cite-shapes/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/hooks/session_close/claims.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_close/citations.rs"
  ],
  "must_haves": {
   "why": "Supervisor drop sup-20261212-1ea9: the owner sees correctly cited replies blocked again and again.",
   "out_of_scope": ["the supervisor exemption", "the 400-character floor", ".claude/settings.json", "the two unexplained blocks in CONTEXT.md Deferred Ideas"],
   "truths": ["An uncited checked reply still blocks", "A cited reply in shapes B, C and D passes"]
  }
 },
 {
  "id": "cshp-2",
  "title": "Check the Stop citation shapes against the locked decisions",
  "feature": "cite-shapes",
  "role": "test",
  "lane": "standard",
  "deps": ["cshp-1"],
  "files": ["packages/bee-rs/crates/bee/src/hooks/session_close/tests.rs"],
  "action": "Without reading cshp-1's reasoning, check CONTEXT.md D1-D5 against the code in claims.rs and citations.rs. Add any missing tests: a `+ [3]: x` entry; `Nguồn: [1] a; [2] b` with markers [1] [2]; uppercase `SOURCES:` with entries; a mid-reply Sources heading followed by more prose that carries the [n] marker; a reply that is cited for one claim with D5 cases still flagged. Drive the hook end to end once through the existing Stop-hook test helpers (the pattern of the_stop_hook_passes_short_toolless_and_nguon_cited_replies_without_a_finding) with a shape-B reply: no block. Run the session_close filter. Clippy runs once in the feature suite.",
  "goal": "An independent tester confirms D1-D5 hold and adds the tests cshp-1 missed.",
  "affects_skills": [],
  "affects_specs": [],
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- hooks::session_close",
  "read_first": ["docs/history/cite-shapes/CONTEXT.md"],
  "must_haves": {
   "why": "A code cell never certifies itself.",
   "out_of_scope": ["changing claims.rs or citations.rs unless a test exposes a D1-D5 defect"],
   "truths": ["D1-D5 hold as written"]
  }
 }
]
```
