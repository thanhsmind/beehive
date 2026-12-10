---
mode: tiny
---

# Plan: Record the agent-text ratchet and the fenced-span test lesson

Playbook: skills/bee-planning/playbooks/docs.md (situation docs.md)

Mode: `tiny` — 0 risk flags. One docs-only cell in docs/knowledge/. A docs-only cell needs no tester.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The ratchet fails on a stale allowlist entry | read | `packages/bee-rs/crates/bee/tests/agent_text_unhobbled.rs:176` | `fn allowlist_has_no_stale_entries() {` |
| 2 | The ratchet scans five roots plus skill markdown | read | `packages/bee-rs/crates/bee/tests/agent_text_unhobbled.rs:64` | `const ROOTS: &[&str] = &[` |
| 3 | The steer test reads fenced `$ ` lines and needs at least 4 spans | read | `packages/bee-rs/crates/bee/src/hooks/session_init.rs:1645` | `.filter(\|l\| l.starts_with("$ "))` |

## Cells

```json
[
 {
  "id": "kn1210-a",
  "title": "Record the agent-text ratchet and the fenced-span test lesson",
  "feature": "ku-1210-nightly",
  "role": "docs",
  "lane": "tiny",
  "files": [
   "docs/knowledge/areas/doctrine-layer/prompt-writing-standard.md",
   "docs/knowledge/patterns/20260821-instruction-text-is-an-untested-code-path.md"
  ],
  "action": "Apply .bee/tmp/ku-1210-nightly-knowledge.patch with git apply. Check each added sentence against agent_text_unhobbled.rs and session_init.rs; fix any wrong sentence in place. Run bee knowledge confirm --id doctrine-layer-prompt-writing-standard. Regenerate indexes with bee knowledge index only if the index check asks.",
  "goal": "prompt-writing-standard.md carries R7 and the ratchet behavior; the instruction-text pattern carries the fenced-span lesson; the knowledge check finding counts do not change.",
  "affects_skills": [],
  "affects_specs": [
   "docs/knowledge/areas/doctrine-layer/prompt-writing-standard.md",
   "docs/knowledge/patterns/20260821-instruction-text-is-an-untested-code-path.md"
  ],
  "decisions": [
   "2cb4d79e-4980-47b6-9dc5-460a64eeb16f",
   "1bf9ed69-dbcc-4835-b343-7fb02ea417ae"
  ],
  "verify": ".bee/bin/bee knowledge check && .bee/bin/bee knowledge index --check",
  "read_first": [
   "packages/bee-rs/crates/bee/tests/agent_text_unhobbled.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_init.rs"
  ],
  "must_haves": {
   "why": "Nightly upkeep found two settled facts missing from docs/knowledge.",
   "out_of_scope": ["product code", "other concepts", "the knowledge ratchet fixture"],
   "truths": [
    "prompt-writing-standard.md names R7 and agent_text_unhobbled.rs",
    "the instruction-text pattern names the fenced $ line scan and the minimum span count"
   ],
   "artifacts": [],
   "key_links": [],
   "prohibitions": ["No code comments", "Revise in place", "Never hand-edit generated index.md files"]
  }
 }
]
```
