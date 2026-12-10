---
mode: small
---

# Plan: Correct two drifted knowledge concepts

Playbook: skills/bee-planning/playbooks/docs.md (situation docs.md)

Mode: `small` — 0 risk flags. Two docs-only corrections in docs/knowledge/. A separate tester cell checks them against their sources.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | `KINDS` has 24 entries and the last is `policy` | read | `packages/bee-rs/crates/bee/src/audit.rs:6` | `pub(crate) const KINDS: [&str; 24] = [` |
| 2 | audit-log.md says 23 kinds and omits `policy` | read | `docs/knowledge/areas/decision-memory/audit-log.md:47` | `at 23 kinds (\`KINDS\` in \`audit.rs\`)` |
| 3 | Neither parity test names `PROOF_RESULT_VALUES` | ran | `rg -n "PROOF_RESULT_VALUES" packages/bee-rs/crates/bee/tests/verification_contract_parity.rs packages/bee-rs/crates/bee/tests/agents_block_render_parity.rs` | no output |

## Verify deviation

`bee knowledge check --strict` exits 1 on the base: 923 profile warnings exist before this feature. The verify runs the plain check, the index check, and proves that no strict finding names the two edited concepts.

## Cells

- ku1210-a (docs): the two in-place corrections and the index regen.
- ku1210-b (test): independent check of ku1210-a against its sources.

```json
[
  {"id":"ku1210-a","title":"Correct two drifted knowledge concepts","feature":"ku-1210-drift","role":"docs","lane":"tiny",
   "files":["docs/knowledge/areas/decision-memory/audit-log.md","docs/knowledge/patterns/20260821-instruction-text-is-an-untested-code-path.md"],
   "action":"In audit-log.md B2, change the closed kind set from 23 to 24 and add policy to the list (source: audit.rs KINDS). In the instruction-text pattern, narrow the sentence that says the parity tests own constant claims: they assert a few load-bearing tokens, and no test ties PROOF_RESULT_VALUES (finish_support.rs) to the prose. Also write the full path packages/bee-rs/crates/bee/src/verbs/state_group/set_gate.rs at audit-log.md line 83 (strict dangling_code_path), and run bee knowledge confirm --id decision-memory-audit-log after the edit (strict stale_anchor). Revise in place, regenerate indexes with bee knowledge index.",
   "goal":"audit-log.md names 24 audit kinds including policy (audit.rs KINDS); instruction-text pattern no longer claims the parity tests own PROOF_RESULT_VALUES.",
   "affects_skills":[],"affects_specs":["docs/knowledge/areas/decision-memory/audit-log.md","docs/knowledge/patterns/20260821-instruction-text-is-an-untested-code-path.md"],
   "verify":".bee/bin/bee knowledge check && .bee/bin/bee knowledge index --check && ! .bee/bin/bee knowledge check --strict 2>&1 | rg \"audit-log.md|instruction-text-is-an-untested\"",
   "read_first":["packages/bee-rs/crates/bee/src/audit.rs","packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs"],
   "must_haves":{"why":"A knowledge-upkeep run found two concepts that drifted from their sources.","out_of_scope":["product code","other concepts"],
     "truths":["audit-log.md states 24 kinds and lists policy","the instruction-text pattern does not say the parity tests own PROOF_RESULT_VALUES"],
     "artifacts":[],"key_links":[],"prohibitions":["No code comments","Revise in place; never append a correction","Never hand-edit generated index.md files"]}},
  {"id":"ku1210-b","title":"Check the two corrected concepts against their sources","feature":"ku-1210-drift","role":"test","lane":"tiny","deps":["ku1210-a"],
   "files":["docs/knowledge/areas/decision-memory/audit-log.md","docs/knowledge/patterns/20260821-instruction-text-is-an-untested-code-path.md"],
   "action":"Read the diff of ku1210-a. Check that audit-log.md lists exactly the 24 KINDS in packages/bee-rs/crates/bee/src/audit.rs, and that the instruction-text pattern makes no claim that verification_contract_parity.rs or agents_block_render_parity.rs test PROOF_RESULT_VALUES (rg both test files). Run the verify. Fix nothing in product code.",
   "goal":"Independent proof that both corrected concepts match their sources and the bundle validates.",
   "affects_skills":[],"affects_specs":[],
   "verify":".bee/bin/bee knowledge check && .bee/bin/bee knowledge index --check && ! .bee/bin/bee knowledge check --strict 2>&1 | rg \"audit-log.md|instruction-text-is-an-untested\"",
   "read_first":["packages/bee-rs/crates/bee/src/audit.rs","packages/bee-rs/crates/bee/tests/verification_contract_parity.rs","packages/bee-rs/crates/bee/tests/agents_block_render_parity.rs"],
   "must_haves":{"why":"A docs cell never certifies itself; a separate checker proves the corrections against the sources.","out_of_scope":["product code","rewording beyond the two corrections"],
     "truths":["the audit-log kind list equals KINDS in audit.rs","no claim says the parity tests check PROOF_RESULT_VALUES","bee knowledge check --strict and index --check pass"],
     "artifacts":[],"key_links":[],"prohibitions":["No code comments","Edit nothing unless a correction is wrong"]}}
]
```
