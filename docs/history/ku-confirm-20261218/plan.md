# ku-confirm-20261218 — plan

## Why

The knowledge upkeep run of 2026-12-18 (second pass) sent one read-only source reader to each of five picked concepts. All five held. Two of them are area concepts whose confirm stamp clears the suspect grade that keeps upkeep due.

## Scope

One tiny docs cell, `kuc1218-1`. It edits only the frontmatter stamps of two concepts in `docs/knowledge/`.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The work record title is capped at 200 characters. | read | packages/bee-rs/crates/bee/src/hooks/activity.rs:77 | `WORK_TITLE_CAP` |
| 2 | The work status set is closed over four values. | read | packages/bee-rs/crates/bee/src/verbs/work.rs:52 | `WORK_STATUSES` |
| 3 | A worker consults at most twice per claim. | read | skills/bee-swarming/references/worker-details.md:245-253 | `[BLOCKED]` |

## Cells — current slice (preview)

| id | title | files | deps | you see | proof |
|---|---|---|---|---|---|
| kuc1218-1 | Confirm the prompt work record and consult loop concepts | the two concepts | — | fresh verified_at and verified_commit stamps | knowledge index --check |

```json
[
  {
    "id": "kuc1218-1",
    "feature": "ku-confirm-20261218",
    "lane": "tiny",
    "title": "Confirm the prompt work record and consult loop concepts",
    "action": "Run bee knowledge confirm --id workflow-state-prompt-work-record --id advisor-protocol-consult-loop. Change no concept text. Run bee knowledge index, then bee knowledge index --check and bee knowledge check --strict.",
    "must_haves": {
      "truths": [
        "prompt-work-record.md carries bee.verified_at 2026-12-18",
        "consult-loop.md carries bee.verified_at 2026-12-18",
        "bee knowledge index --check passes"
      ]
    },
    "files": [
      "docs/knowledge/areas/workflow-state/prompt-work-record.md",
      "docs/knowledge/areas/advisor-protocol/consult-loop.md"
    ],
    "verify": ".bee/bin/bee knowledge index --check",
    "slice": 1,
    "deps": [],
    "decisions": [],
    "read_first": [],
    "role": "docs",
    "affects_skills": [],
    "affects_specs": [
      "docs/knowledge/areas/workflow-state/prompt-work-record.md",
      "docs/knowledge/areas/advisor-protocol/consult-loop.md"
    ]
  }
]
```

## Proof

`bee knowledge check --strict` and `bee knowledge index --check` pass, and both concepts carry today's confirm stamp.
