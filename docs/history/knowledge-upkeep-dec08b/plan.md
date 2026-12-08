# knowledge-upkeep-dec08b — plan

Source: CONTEXT.md in this folder. Playbook:
`skills/bee-planning/playbooks/docs.md`.

## Summary

Fix two rule rows in the router concept that drifted from
`packages/bee/LEADER.md`, then have a separate worker check them.

## Shape (docs lane, 2 cells, 2 waves)

- **ku08b-1 — correct the router concept.** Revise two rule rows in place, as
  CONTEXT.md § Will write says.
- **ku08b-2 — check the two rows.** A read-only source check by a separate
  worker.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The hold rule applies only when the waggledance CLI is on PATH | read | packages/bee/LEADER.md:290 | wait before it ends when the `waggledance` CLI is on PATH: |
| 2 | The release path names waggledance mail send | read | packages/bee/LEADER.md:292 | reports, mail the result (`waggledance mail send`) or run |
| 3 | The knowledge-before-code marker sits under Trigger index | read | packages/bee/LEADER.md:137 | rule: agents-knowledge-before-code |
| 4 | The concept row names Start a session | read | docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md:322 | (packages/bee/LEADER.md § Start a session): |

## Cells — current slice (preview)

```json
[
  {
    "id": "ku08b-1",
    "feature": "knowledge-upkeep-dec08b",
    "title": "Correct two rule rows in the router concept against LEADER.md",
    "lane": "small",
    "role": "docs",
    "deps": [],
    "decisions": [],
    "files": [
      "docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md",
      "docs/knowledge/index.md",
      "docs/knowledge/areas/doctrine-layer/index.md"
    ],
    "read_first": ["docs/history/knowledge-upkeep-dec08b/CONTEXT.md", "packages/bee/LEADER.md"],
    "affects_skills": [],
    "affects_specs": [
      "docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md"
    ],
    "action": "In the router concept, rewrite the agents-hold-handed-out-work spoken line to match packages/bee/LEADER.md:287-294 (PATH condition; a dispatched worker, a background job or a waggledance run; mail the result with waggledance mail send or run waggledance hold --release), and keep its decision refs. Change the agents-knowledge-before-code section home from Start a session to Trigger index. Then run bee knowledge index. Edit docs/knowledge only.",
    "verify": ".bee/bin/bee knowledge check --strict && .bee/bin/bee knowledge index --check",
    "must_haves": {
      "truths": [
        "the agents-hold-handed-out-work spoken line names the waggledance-on-PATH condition and waggledance mail send",
        "the agents-knowledge-before-code row names packages/bee/LEADER.md § Trigger index"
      ],
      "artifacts": [],
      "key_links": [],
      "prohibitions": ["No edit outside docs/knowledge"]
    }
  },
  {
    "id": "ku08b-2",
    "feature": "knowledge-upkeep-dec08b",
    "title": "Check the two revised rule rows against LEADER.md",
    "lane": "small",
    "role": "test",
    "deps": ["ku08b-1"],
    "decisions": [],
    "files": [
      "docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md"
    ],
    "read_first": ["docs/history/knowledge-upkeep-dec08b/CONTEXT.md"],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Read-only check: open the two revised rows in the router concept and packages/bee/LEADER.md:129-137 and :287-294; report any claim the source does not support. Run the verify.",
    "verify": ".bee/bin/bee knowledge check --strict && .bee/bin/bee knowledge index --check",
    "must_haves": {
      "truths": ["each revised row matches the LEADER.md lines it cites"],
      "artifacts": [],
      "key_links": [],
      "prohibitions": ["No edits"]
    }
  }
]
```
