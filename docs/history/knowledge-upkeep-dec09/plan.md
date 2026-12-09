# knowledge-upkeep-dec09 — plan

Source: CONTEXT.md in this folder. Playbook:
`skills/bee-planning/playbooks/docs.md`.

## Summary

Add the missing `redo` verb to one rule row in the router concept.

## Shape (docs lane, 2 cells, 2 waves)

- **ku09-1 — correct the router concept.** Revise one rule row in place, as
  CONTEXT.md § Will write says.
- **ku09-2 — check the row.** A read-only source check by a separate worker.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The supervisor's task verbs include redo | read | packages/bee/playbooks/supervisor.md:25 | the answer with `waggledance task <corr> reply|redo|accept|allow|deny`. |
| 2 | The concept row omits redo | read | docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md:259 | `waggledance task <corr> reply|accept|allow|deny` |

## Cells — current slice (preview)

```json
[
  {
    "id": "ku09-1",
    "feature": "knowledge-upkeep-dec09",
    "title": "Add the redo verb to the supervisor rule row in the router concept",
    "lane": "small",
    "role": "docs",
    "deps": [],
    "decisions": [],
    "files": [
      "docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md",
      "docs/knowledge/index.md",
      "docs/knowledge/areas/doctrine-layer/index.md"
    ],
    "read_first": ["docs/history/knowledge-upkeep-dec09/CONTEXT.md", "packages/bee/playbooks/supervisor.md"],
    "affects_skills": [],
    "affects_specs": [
      "docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md"
    ],
    "action": "In the router concept, in the agents-human-session-is-supervisor spoken line, change `waggledance task <corr> reply|accept|allow|deny` to `waggledance task <corr> reply|redo|accept|allow|deny` to match packages/bee/playbooks/supervisor.md:25. Keep the rest of the line. Then run bee knowledge index. Edit docs/knowledge only.",
    "verify": ".bee/bin/bee knowledge check && .bee/bin/bee knowledge index --check",
    "must_haves": {
      "truths": [
        "the agents-human-session-is-supervisor spoken line names reply|redo|accept|allow|deny"
      ],
      "artifacts": [],
      "key_links": [],
      "prohibitions": ["No edit outside docs/knowledge"]
    }
  },
  {
    "id": "ku09-2",
    "feature": "knowledge-upkeep-dec09",
    "title": "Check the revised supervisor rule row against supervisor.md",
    "lane": "small",
    "role": "test",
    "deps": ["ku09-1"],
    "decisions": [],
    "files": [
      "docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md"
    ],
    "read_first": ["docs/history/knowledge-upkeep-dec09/CONTEXT.md"],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Read-only check: open the agents-human-session-is-supervisor row in the router concept and packages/bee/playbooks/supervisor.md:8-30; report any claim the source does not support. Run the verify.",
    "verify": ".bee/bin/bee knowledge check && .bee/bin/bee knowledge index --check",
    "must_haves": {
      "truths": ["the revised row matches the supervisor.md lines it cites"],
      "artifacts": [],
      "key_links": [],
      "prohibitions": ["No edits"]
    }
  }
]
```
