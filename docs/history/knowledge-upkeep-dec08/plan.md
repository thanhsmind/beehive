# knowledge-upkeep-dec08 — plan

Source: CONTEXT.md in this folder.

## Shape (docs lane, 1 cell, 1 wave)

- **ku08-1 — correct four concepts.** Revise the project map and three
  patterns in place, as CONTEXT.md § Will write says. A docs-only cell needs
  no code tester; ku08-2 is the read-only source check the gate asks for.

## Cells — current slice (preview)

```json
[
  {
    "id": "ku08-1",
    "feature": "knowledge-upkeep-dec08",
    "title": "Correct the project map and three patterns against their sources",
    "lane": "small",
    "role": "docs",
    "deps": [],
    "decisions": [],
    "files": [
      "docs/knowledge/areas/project/overview.md",
      "docs/knowledge/patterns/20260710-a-boundary-that-lists-field-names-will-leak.md",
      "docs/knowledge/patterns/20260821-instruction-text-is-an-untested-code-path.md",
      "docs/knowledge/patterns/20260713-a-guard-that-tests-one-state-is-a.md",
      "docs/knowledge/index.md",
      "docs/knowledge/patterns/index.md",
      "docs/knowledge/areas/project/index.md"
    ],
    "read_first": ["docs/history/knowledge-upkeep-dec08/CONTEXT.md"],
    "affects_skills": [],
    "affects_specs": [
      "docs/knowledge/areas/project/overview.md",
      "docs/knowledge/patterns/20260710-a-boundary-that-lists-field-names-will-leak.md",
      "docs/knowledge/patterns/20260821-instruction-text-is-an-untested-code-path.md",
      "docs/knowledge/patterns/20260713-a-guard-that-tests-one-state-is-a.md"
    ],
    "action": "Revise the four concepts in place as CONTEXT.md Will write says, then run bee knowledge index. Edit docs/knowledge only.",
    "verify": ".bee/bin/bee knowledge check --strict && .bee/bin/bee knowledge index --check",
    "must_haves": {
      "truths": [
        "the project map header names commit ed537f060 and release 2.129.0",
        "each of the three patterns has a description that is not its title and a Read when line"
      ],
      "artifacts": [],
      "key_links": [],
      "prohibitions": ["No edit outside docs/knowledge"]
    }
  },
  {
    "id": "ku08-2",
    "feature": "knowledge-upkeep-dec08",
    "title": "Check the four revised concepts against their sources",
    "lane": "small",
    "role": "test",
    "deps": ["ku08-1"],
    "decisions": [],
    "files": [
      "docs/knowledge/areas/project/overview.md",
      "docs/knowledge/patterns/20260710-a-boundary-that-lists-field-names-will-leak.md",
      "docs/knowledge/patterns/20260821-instruction-text-is-an-untested-code-path.md",
      "docs/knowledge/patterns/20260713-a-guard-that-tests-one-state-is-a.md"
    ],
    "read_first": ["docs/history/knowledge-upkeep-dec08/CONTEXT.md"],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Read-only check: open each revised line in the four concepts and the source line it cites (router.rs, verbs/mod.rs, scripts/release.sh, verbs/feedback.rs, verbs/cells/finish_support.rs, hooks/write_guard/paths.rs); report any claim the source does not support. Run the verify.",
    "verify": ".bee/bin/bee knowledge check --strict && .bee/bin/bee knowledge index --check",
    "must_haves": {
      "truths": ["each revised claim matches the source line it cites"],
      "artifacts": [],
      "key_links": [],
      "prohibitions": ["No edits"]
    }
  }
]
```

## Verify

`bee knowledge check --strict` and `bee knowledge index --check`.
