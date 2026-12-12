---
mode: tiny
---

# Plan: Add the work-root condition to the output-spill concept and confirm four concepts that held

Playbook: skills/bee-planning/playbooks/docs.md (situation docs.md)

Mode: `tiny` — 0 risk flags. One docs-only cell in docs/knowledge/ and one test cell that checks it.

## Summary

Add the missing work-root condition to the output-spill concept, then confirm that concept and four concepts that held.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | A spill needs the cwd to resolve to a work root | read | `packages/bee-rs/crates/bee/src/output_spill.rs:103-107` | `Resolution::Ordinary { work_root, .. } \| Resolution::LinkedValid { work_root, .. } => {` |
| 2 | Any other resolution turns the spill off | read | `packages/bee-rs/crates/bee/src/output_spill.rs:107` | `_ => return None,` |
| 3 | The threshold comes from that work root | read | `packages/bee-rs/crates/bee/src/output_spill.rs:109` | `let threshold = threshold(&work_root)?;` |
| 4 | The concept says all listed conditions must be true | read | `docs/knowledge/areas/rust-runtime/output-spill.md:31` | `All of these must be true (cli-output-spill D1, D2):` |

## Verify deviation

`bee knowledge check --strict` exits 1 on the base: about 920 profile warnings exist before this feature. The docs verify runs the plain check, the index check, and proves that no `stale_anchor` finding names the five concepts.

## Cells

- kus1212-a (docs): the in-place correction, five confirms, and the index regen.
- kus1212-b (test): independent check of kus1212-a.

```json
[
 {
  "id": "kus1212-a",
  "title": "Add the work-root condition to the output-spill concept and confirm four concepts that held",
  "feature": "ku-1212-spill",
  "role": "docs",
  "lane": "tiny",
  "files": [
   "docs/knowledge/areas/rust-runtime/output-spill.md",
   "docs/knowledge/areas/workflow-state/close-usage-record.md",
   "docs/knowledge/areas/advisor-protocol/blind-lanes-and-the-convergence-dossier.md",
   "docs/knowledge/areas/okf-profile/freshness-and-document-homes.md",
   "docs/knowledge/areas/workflow-state/prompt-work-record.md",
   "docs/knowledge/index.md",
   "docs/knowledge/areas/rust-runtime/index.md",
   "docs/knowledge/areas/workflow-state/index.md",
   "docs/knowledge/areas/advisor-protocol/index.md",
   "docs/knowledge/areas/okf-profile/index.md"
  ],
  "action": "Revise in place in ASD-STE100; never append a correction. In docs/knowledge/areas/rust-runtime/output-spill.md, in the list under '## When a run spills' (line 31 says 'All of these must be true'), add one bullet after the 'stdout is not a terminal' bullet: the current directory resolves to a bee work root, which is the main checkout or a valid linked worktree; the threshold and the spill file come from that work root; any other directory never spills (source: engage, packages/bee-rs/crates/bee/src/output_spill.rs:102-109, and resolve_roots_core in packages/bee-rs/crates/bee/src/roots.rs:376). Then run .bee/bin/bee knowledge confirm --id for each of rust-runtime-output-spill, workflow-state-close-usage-record, advisor-protocol-blind-lanes-and-the-convergence-dossier, okf-profile-freshness-and-document-homes, workflow-state-prompt-work-record. Regenerate the indexes with .bee/bin/bee knowledge index.",
  "goal": "The output-spill concept lists every spill condition and all five concepts are confirmed at HEAD.",
  "affects_skills": [],
  "affects_specs": [
   "docs/knowledge/areas/rust-runtime/output-spill.md"
  ],
  "verify": ".bee/bin/bee knowledge check && .bee/bin/bee knowledge index --check && ! .bee/bin/bee knowledge check --strict 2>&1 | rg \"stale_anchor\\] areas/(rust-runtime/output-spill|workflow-state/close-usage-record|advisor-protocol/blind-lanes-and-the-convergence-dossier|okf-profile/freshness-and-document-homes|workflow-state/prompt-work-record)\"",
  "read_first": [
   "packages/bee-rs/crates/bee/src/output_spill.rs",
   "packages/bee-rs/crates/bee/src/roots.rs"
  ],
  "must_haves": {
   "why": "A knowledge-upkeep run found one concept that misses a spill condition and four that held.",
   "out_of_scope": [
    "product code",
    "other concepts",
    "the pre-existing dangling_code_path findings"
   ],
   "truths": [
    "the output-spill condition list names the work-root condition",
    "no stale_anchor finding names the five concepts"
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
  "id": "kus1212-b",
  "title": "Check the corrected output-spill concept against its source",
  "feature": "ku-1212-spill",
  "role": "test",
  "lane": "tiny",
  "deps": [
   "kus1212-a"
  ],
  "files": [
   "docs/knowledge/areas/rust-runtime/output-spill.md"
  ],
  "action": "Read the kus1212-a diff. Check the new sentence against engage in packages/bee-rs/crates/bee/src/output_spill.rs:85-120 and resolve_roots_core in packages/bee-rs/crates/bee/src/roots.rs:376. Check that the five concepts carry a verified_commit at the kus1212-a commit or later. Run the verify. Edit nothing unless a sentence is wrong.",
  "goal": "Independent proof that the new sentence matches the code and the five concepts are confirmed.",
  "affects_skills": [],
  "affects_specs": [],
  "verify": ".bee/bin/bee knowledge check && .bee/bin/bee knowledge index --check && ! .bee/bin/bee knowledge check --strict 2>&1 | rg \"stale_anchor\\] areas/(rust-runtime/output-spill|workflow-state/close-usage-record|advisor-protocol/blind-lanes-and-the-convergence-dossier|okf-profile/freshness-and-document-homes|workflow-state/prompt-work-record)\"",
  "read_first": [
   "packages/bee-rs/crates/bee/src/output_spill.rs",
   "packages/bee-rs/crates/bee/src/roots.rs"
  ],
  "must_haves": {
   "why": "A docs cell never certifies itself.",
   "out_of_scope": [
    "other concepts",
    "product code"
   ],
   "truths": [
    "the new sentence matches its cited source",
    "no stale_anchor finding names the five concepts"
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

## Cells — current slice (preview)

```json
[
 {
  "id": "kus1212-a",
  "role": "docs",
  "lane": "tiny"
 },
 {
  "id": "kus1212-b",
  "role": "test",
  "lane": "tiny"
 }
]
```
