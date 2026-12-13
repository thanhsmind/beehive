---
mode: tiny
---

# Plan: Correct two drifted knowledge concepts and confirm the three that held

Playbook: skills/bee-planning/playbooks/docs/docs.md (situation docs.md)

Mode: `tiny` — 0 risk flags. One docs-only cell in docs/knowledge/. A docs-only cell needs no tester.

## Summary

Correct one wrong claim in each of two concepts in place, then confirm all five picked concepts.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | Only the no-`--id` view names an unknown language | read | `packages/bee-rs/crates/bee/src/verbs/backlog.rs:1430` | `if let Some(unknown) = view["unknown_language"].as_str() {` |
| 2 | The `--id` view builds its value without the language | read | `packages/bee-rs/crates/bee/src/verbs/backlog.rs:1414` | `Some(id) => {` |
| 3 | The concept says the check names the unknown value | read | `docs/knowledge/areas/decision-memory/owner-brief-contract.md:53` | `An unknown value validates with the vi labels, and the check names the` |
| 4 | The overview body names an old commit and date | read | `docs/knowledge/areas/project/overview.md:27` | ``**What this is a map of.** The tree at commit `ed537f060` (release 2.129.0),`` |

## Verify deviation

`bee knowledge check --strict` exits 1 on the base: about 920 profile warnings exist before this feature. The docs verify runs the plain check, the index check, and proves that no `stale_anchor` finding names the five concepts.

## Cells

- ku1213c-a (docs): the in-place corrections, the confirms, and the index regen.

```json
[
 {
  "id": "ku1213c-a",
  "title": "Correct two drifted knowledge concepts and confirm the five picked concepts",
  "feature": "ku-1213c-drift",
  "role": "docs",
  "lane": "tiny",
  "files": [
   "docs/knowledge/areas/decision-memory/owner-brief-contract.md",
   "docs/knowledge/areas/project/overview.md",
   "docs/knowledge/areas/workflow-state/close-usage-record.md",
   "docs/knowledge/areas/onboarding/skillstation-hub-skills-and-aliases.md",
   "docs/knowledge/areas/advisor-protocol/blind-lanes-and-the-convergence-dossier.md",
   "docs/knowledge/index.md",
   "docs/knowledge/areas/decision-memory/index.md",
   "docs/knowledge/areas/project/index.md",
   "docs/knowledge/areas/workflow-state/index.md",
   "docs/knowledge/areas/onboarding/index.md",
   "docs/knowledge/areas/advisor-protocol/index.md"
  ],
  "action": "Revise in place in ASD-STE100; never append a correction. (1) owner-brief-contract.md lines 52-54, the Owner language bullet: keep vi as the default and en as the other value; an unknown value validates with the vi labels; only `bee backlog briefs` without `--id` names the unknown value, in a warning line (backlog.rs:1430-1431); with `--id` the verb names no unknown value (backlog.rs:1414-1425). (2) overview.md lines 27-28: replace 'The tree at commit `ed537f060` (release 2.129.0), read on 2026-12-08.' with a sentence that says the map holds for the commit in `bee.verified_commit`, read on the date in `bee.verified_at`; name no commit or date in the body. Keep the rest of the paragraph. Check each description frontmatter and 'Read when:' line; change them only if they state a corrected fact. Then run .bee/bin/bee knowledge confirm --id decision-memory-owner-brief-contract --id area-project-overview --id workflow-state-close-usage-record --id onboarding-skillstation-hub-skills-and-aliases --id advisor-protocol-blind-lanes-and-the-convergence-dossier. Regenerate the indexes with .bee/bin/bee knowledge index.",
  "goal": "The two concepts state their facts as the code and frontmatter have them, and the five picked concepts are confirmed at HEAD.",
  "affects_skills": [],
  "affects_specs": [
   "docs/knowledge/areas/decision-memory/owner-brief-contract.md",
   "docs/knowledge/areas/project/overview.md"
  ],
  "verify": ".bee/bin/bee knowledge check && .bee/bin/bee knowledge index --check && ! .bee/bin/bee knowledge check --strict 2>&1 | rg \"stale_anchor\\] areas/(decision-memory/owner-brief-contract|project/overview|workflow-state/close-usage-record|onboarding/skillstation-hub-skills-and-aliases|advisor-protocol/blind-lanes-and-the-convergence-dossier)\"",
  "read_first": [
   "packages/bee-rs/crates/bee/src/verbs/backlog.rs"
  ],
  "must_haves": {
   "why": "A knowledge-upkeep run found one wrong claim in each of two concepts and three concepts that held.",
   "out_of_scope": [
    "product code",
    "other concepts",
    "the pre-existing profile warnings"
   ],
   "truths": [
    "owner-brief-contract says only the no---id briefs view names an unknown language",
    "the project overview body names no commit or date of its own",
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
 }
]
```
