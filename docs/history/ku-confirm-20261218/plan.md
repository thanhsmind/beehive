# ku-confirm-20261218 — plan

## Summary

Confirm stamps for two held concepts (D1); consult-loop stays live (D2). Slice 2 rewrites one deferral line in prompt-work-record as a present gap (D3). Situation: skills/bee-planning/playbooks/docs/docs.md.

## Why

The knowledge upkeep run of 2026-12-18 (second pass) sent one read-only source reader to each of five picked concepts. All five held. Two of them are area concepts whose confirm stamp clears the suspect grade that keeps upkeep due.

## Scope

Slice 1: docs cell `kuc1218-1` and checker `kuc1218-2` stamp two concepts. Slice 2: docs cell `kuc1218-3` and checker `kuc1218-4` rewrite one Open Gaps bullet. Every edit stays in `docs/knowledge/`.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The work record title is capped at 200 characters. | read | packages/bee-rs/crates/bee/src/hooks/activity.rs:77 | `WORK_TITLE_CAP` |
| 2 | The work status set is closed over four values. | read | packages/bee-rs/crates/bee/src/verbs/work.rs:52 | `WORK_STATUSES` |
| 3 | A worker consults at most twice per claim. | read | skills/bee-swarming/references/worker-details.md:245-253 | `[BLOCKED]` |

## Cells — current slice (preview)

| id | title | files | deps | you see | proof |
|---|---|---|---|---|---|
| kuc1218-3 | State the stub-upgrade gap in the present in the prompt work record | prompt-work-record.md | — | one present-tense Open Gaps bullet, no 'later slice' | knowledge index --check |
| kuc1218-4 | Check the rewritten gap against the tree | prompt-work-record.md | kuc1218-3 | a held or drift verdict | knowledge index --check |

```json
[
  {
    "id": "kuc1218-3",
    "feature": "ku-confirm-20261218",
    "lane": "tiny",
    "title": "State the stub-upgrade gap in the present in the prompt work record",
    "action": "In docs/knowledge/areas/workflow-state/prompt-work-record.md, Open Gaps, replace the bullet that begins 'The board rendering of a promoted card is a later slice' with one bullet: 'No skill line tells an agent when to upgrade a stub with `bee work set`, and nothing renders a promoted card on a board.' Change nothing else. Run bee knowledge index, then bee knowledge index --check.",
    "must_haves": {
      "truths": [
        "prompt-work-record.md no longer contains the words 'later slice'",
        "prompt-work-record.md Open Gaps says no skill line tells an agent when to upgrade a stub with bee work set",
        "bee knowledge index --check passes"
      ]
    },
    "files": [
      "docs/knowledge/areas/workflow-state/prompt-work-record.md"
    ],
    "verify": ".bee/bin/bee knowledge index --check",
    "slice": 2,
    "deps": [],
    "decisions": [],
    "read_first": [],
    "role": "docs",
    "affects_skills": [],
    "affects_specs": [
      "docs/knowledge/areas/workflow-state/prompt-work-record.md"
    ]
  },
  {
    "id": "kuc1218-4",
    "feature": "ku-confirm-20261218",
    "lane": "tiny",
    "title": "Check the rewritten gap against the tree",
    "action": "Read the kuc1218-3 diff. Run rg -n 'bee work set' skills and confirm no match. Confirm the diff changes only the one Open Gaps bullet. Run bee knowledge index --check. Report held or drift.",
    "must_haves": {
      "truths": [
        "the kuc1218-3 diff changes only the one Open Gaps bullet",
        "rg 'bee work set' skills finds no match",
        "bee knowledge index --check passes"
      ]
    },
    "files": [
      "docs/knowledge/areas/workflow-state/prompt-work-record.md"
    ],
    "verify": ".bee/bin/bee knowledge index --check",
    "slice": 2,
    "deps": [
      "kuc1218-3"
    ],
    "decisions": [
      "0af0f2f6-8ac3-4199-9b0d-ac914d1a2205"
    ],
    "read_first": [],
    "role": "test",
    "affects_skills": [],
    "affects_specs": []
  }
]
```

## Slice 1 (capped)

kuc1218-1 stamped both concepts at 94a19f7cb; kuc1218-2 checked the diff touches only the stamps.

## Proof

`bee knowledge check --strict` and `bee knowledge index --check` pass, and both concepts carry today's confirm stamp.
