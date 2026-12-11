---
mode: small
---

# Plan: Correct two drifted knowledge concepts and lower two ratchet ceilings

Playbook: skills/bee-planning/playbooks/docs.md (situation docs.md)

Mode: `small` — 0 risk flags. One docs-only cell in docs/knowledge/. One code cell lowers two ratchet ceilings in a test fixture. A separate tester cell checks both cells.

## Summary

Correct two knowledge concepts that drifted from their sources, confirm three that held, and lower the two ratchet ceilings that the corrections lower.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | `supply-chain` does not short-circuit under the herding marker | read | `packages/bee-rs/crates/bee/src/hooks/mod.rs:134` | `&& name != "supply-chain"` |
| 2 | The argv concept omits `supply-chain` from the exemption list | read | `docs/knowledge/areas/hook-runtime/argv-decidable-refusals-precede-the-stdin-read.md:11` | `except activity, worker-guard, write-guard and agy-belt (marker_short_circuits)` |
| 3 | The only doctor hook row is `hook_discovery` | read | `packages/bee-rs/crates/bee/src/doctor.rs:1482` | `("hook_discovery", "whether Codex discovered .codex/hooks.json"),` |
| 4 | No `hook_sources` row or `HookSources` symbol exists | ran | `rg -n 'hook_sources\|HookSources' packages/bee-rs/crates` | no output |
| 5 | Spec row B1 is about hostile input, not plugin hooks | read | `docs/specs/hook-runtime.md:64` | `hostile input never crashes a turn; fail-open is visible` |
| 6 | The pinned-readonly pattern names a relative path that strict reports as dangling | read | `docs/knowledge/patterns/20260723-pinned-readonly-type-vs-execution-dispatch.md:42` | `patterns/20260831-prose-that-recommends-a-shape-drifts-from-the-resolver-that-computes-it.md` |
| 7 | The ratchet ceiling for missing_read_when is 294 | read | `packages/bee-rs/crates/bee/tests/fixtures/knowledge_ratchet.json:7` | `"missing_read_when": 294,` |

## Verify deviation

`bee knowledge check --strict` exits 1 on the base: about 920 profile warnings exist before this feature. The docs verify runs the plain check, the index check, and proves that no strict finding names the edited or confirmed concepts, except the `.bee/config.local.json` dangling path in `thin-peer-boot.md` (CONTEXT.md, Deferred Ideas).

## Cells

- ku1211-a (docs): the two in-place corrections, one dangling path fix, three confirms, and the index regen.
- ku1211-b (code): lower the dangling_code_path ceiling from 350 to 349 and the missing_read_when ceiling from 294 to 293 (decision bb681cc2).
- ku1211-c (test): independent check of ku1211-a and ku1211-b.

```json
[
 {
  "id": "ku1211-a",
  "title": "Correct two drifted knowledge concepts and confirm three that held",
  "feature": "ku-1211-drift",
  "role": "docs",
  "lane": "tiny",
  "files": [
   "docs/knowledge/areas/hook-runtime/argv-decidable-refusals-precede-the-stdin-read.md",
   "docs/knowledge/areas/hook-runtime/hook-source-exclusivity.md",
   "docs/knowledge/areas/bee-herding/thin-peer-boot.md",
   "docs/knowledge/patterns/20260723-pinned-readonly-type-vs-execution-dispatch.md",
   "docs/knowledge/patterns/20260827-a-dead-worker-has-the-code-and-is-missing-the-last-mechanical-step.md",
   "docs/knowledge/index.md",
   "docs/knowledge/areas/hook-runtime/index.md",
   "docs/knowledge/areas/bee-herding/index.md",
   "docs/knowledge/patterns/index.md"
  ],
  "action": "In argv-decidable-refusals-precede-the-stdin-read.md frontmatter bee.decisions, add supply-chain to the hooks that do not short-circuit (source: marker_short_circuits, packages/bee-rs/crates/bee/src/hooks/mod.rs:129-135). In hook-source-exclusivity.md: add a 'Read when:' line as the first body line under the H1; replace the Edge Cases block so it says the Node-era doctor hook_sources row retired with the Node runtime (2026-08-02), the Rust doctor has no dual-source row, and its only hook row is hook_discovery (packages/bee-rs/crates/bee/src/doctor.rs:1482); drop the capability matrix row B1 premise (docs/specs/hook-runtime.md:64 is about hostile input); replace the doctor and test pointers with prove_installed_package, prove_plugin_inactive, clean_hook_config and build_distribution_plan in packages/bee-rs/crates/bee/src/devtools/plugin_distribution.rs. In the pinned-readonly pattern, write the full path docs/knowledge/patterns/20260831-prose-that-recommends-a-shape-drifts-from-the-resolver-that-computes-it.md at line 42. Revise in place, never append a correction. Then run bee knowledge confirm for ids hook-runtime-argv-decidable-refusals-precede-stdin-read, hook-runtime-hook-source-exclusivity, bee-herding-thin-peer-boot, pattern-20260723-pinned-readonly-type-vs-execution-dispatch, pattern-20260827-a-dead-worker-has-the-code-and-is-missing-the-last-mechanical-step. Regenerate indexes with bee knowledge index.",
  "goal": "The argv concept lists supply-chain; hook-source-exclusivity names only code that exists and opens with a Read when line; the pinned-readonly pattern has no dangling path; all five concepts are confirmed.",
  "affects_skills": [],
  "affects_specs": [
   "docs/knowledge/areas/hook-runtime/argv-decidable-refusals-precede-the-stdin-read.md",
   "docs/knowledge/areas/hook-runtime/hook-source-exclusivity.md"
  ],
  "verify": ".bee/bin/bee knowledge check && .bee/bin/bee knowledge index --check && ! .bee/bin/bee knowledge check --strict 2>&1 | rg \"argv-decidable-refusals|hook-source-exclusivity|pinned-readonly-type|a-dead-worker-has-the-code|stale_anchor\\] areas/bee-herding/thin-peer-boot\"",
  "read_first": [
   "packages/bee-rs/crates/bee/src/hooks/mod.rs",
   "packages/bee-rs/crates/bee/src/doctor.rs",
   "packages/bee-rs/crates/bee/src/devtools/plugin_distribution.rs"
  ],
  "must_haves": {
   "why": "A knowledge-upkeep run found two concepts that drifted from their sources and three that held.",
   "out_of_scope": [
    "product code",
    "other concepts"
   ],
   "truths": [
    "the argv concept lists supply-chain among the hooks that do not short-circuit",
    "hook-source-exclusivity names no hook_sources row, no doctorHookSourcesCodex symbol and no capability matrix row B1",
    "hook-source-exclusivity opens with a Read when line",
    "no strict finding names the five concepts except the thin-peer-boot config.local.json dangling path"
   ],
   "artifacts": [],
   "key_links": [],
   "prohibitions": [
    "No code comments",
    "Revise in place; never append a correction",
    "Never hand-edit generated index.md files"
   ]
  }
 },
 {
  "id": "ku1211-b",
  "title": "Lower the dangling_code_path and missing_read_when ratchet ceilings",
  "feature": "ku-1211-drift",
  "role": "code",
  "lane": "small",
  "deps": [
   "ku1211-a"
  ],
  "files": [
   "packages/bee-rs/crates/bee/tests/fixtures/knowledge_ratchet.json"
  ],
  "action": "ku1211-a removed one dangling code path and one missing Read when line. Change dangling_code_path from 350 to 349 and missing_read_when from 294 to 293 in packages/bee-rs/crates/bee/tests/fixtures/knowledge_ratchet.json, as decision bb681cc2 requires. First confirm the live counts with .bee/bin/bee knowledge check --strict --json; set each value to the live count. Change no other key. Run the verify with a private CARGO_TARGET_DIR (for example ~/.cache/cargo-target-vct).",
  "goal": "The knowledge ratchet test passes with the ceilings equal to the live counts.",
  "affects_skills": [],
  "affects_specs": [],
  "decisions": [
   "bb681cc2-468b-434c-8cf3-66ba6c2f31a4"
  ],
  "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test knowledge_ratchet",
  "read_first": [
   "packages/bee-rs/crates/bee/tests/fixtures/knowledge_ratchet.json",
   "packages/bee-rs/crates/bee/tests/knowledge_ratchet.rs"
  ],
  "must_haves": {
   "why": "The ratchet only tightens; a lower count lowers its ceiling in the same feature (bb681cc2).",
   "out_of_scope": [
    "any other ratchet key",
    "docs/knowledge edits"
   ],
   "truths": [
    "dangling_code_path and missing_read_when equal the live strict counts in the fixture",
    "cargo test --test knowledge_ratchet passes"
   ],
   "artifacts": [],
   "key_links": [],
   "prohibitions": [
    "No code comments",
    "Never raise a ceiling"
   ]
  }
 },
 {
  "id": "ku1211-c",
  "title": "Check the corrected concepts and the lowered ratchet ceilings",
  "feature": "ku-1211-drift",
  "role": "test",
  "lane": "small",
  "deps": [
   "ku1211-a",
   "ku1211-b"
  ],
  "files": [
   "docs/knowledge/areas/hook-runtime/argv-decidable-refusals-precede-the-stdin-read.md",
   "docs/knowledge/areas/hook-runtime/hook-source-exclusivity.md",
   "packages/bee-rs/crates/bee/tests/fixtures/knowledge_ratchet.json"
  ],
  "action": "Read the ku1211-a diff. Check that the argv concept lists supply-chain as marker_short_circuits does (packages/bee-rs/crates/bee/src/hooks/mod.rs:129-135), and that every function and row hook-source-exclusivity.md names exists (rg in packages/bee-rs/crates/bee/src/doctor.rs and packages/bee-rs/crates/bee/src/devtools/plugin_distribution.rs). Read the ku1211-b diff. Check that only dangling_code_path and missing_read_when changed, and that each equals the live count from .bee/bin/bee knowledge check --strict --json. Run the verify with a private CARGO_TARGET_DIR. Edit nothing unless a value is wrong.",
  "goal": "Independent proof that the ratchet fixture equals the current finding counts and the test passes.",
  "affects_skills": [],
  "affects_specs": [],
  "decisions": [
   "bb681cc2-468b-434c-8cf3-66ba6c2f31a4"
  ],
  "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test knowledge_ratchet",
  "read_first": [
   "packages/bee-rs/crates/bee/tests/fixtures/knowledge_ratchet.json",
   "packages/bee-rs/crates/bee/tests/knowledge_ratchet.rs"
  ],
  "must_haves": {
   "why": "A code cell never certifies itself.",
   "out_of_scope": [
    "other ratchet keys"
   ],
   "truths": [
    "only dangling_code_path and missing_read_when changed",
    "the fixture values equal the live counts",
    "the ratchet test passes"
   ],
   "artifacts": [],
   "key_links": [],
   "prohibitions": [
    "No code comments"
   ]
  }
 }
]
```
