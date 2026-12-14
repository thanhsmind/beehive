# knowledge-upkeep-20261214 — plan

## Why

The knowledge upkeep run of 2026-12-14 sent one read-only source reader to each of five picked concepts. Two concepts drifted from their sources. CONTEXT.md D1 to D3 lock the corrections.

## Scope

One tiny docs cell, `kup1214-1`. It edits only `docs/knowledge/`.

- `docs/knowledge/areas/project/overview.md`: apply D1 and D2.
- `docs/knowledge/patterns/20260827-a-dead-worker-has-the-code-and-is-missing-the-last-mechanical-step.md`: apply D3.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The skill tree render writes the two plugin skill trees. | read | packages/bee-rs/crates/bee/src/devtools/skill_trees.rs:16-17 | `.claude-plugin/skills/ = render(canonical skills/, "claude")` |
| 2 | Onboarding installs each skill under `.claude/skills/`. | read | packages/bee-rs/crates/bee/src/onboard/plan.rs:155 | `let rel = format!(".claude/skills/{id}/SKILL.md");` |
| 3 | The rendered skills have a drift test and no `--check` flag. | ran | packages/bee-rs/crates/bee/src/devtools/skill_trees.rs:1107 | `projection drifted at {rel} — run `bee dev render-skill-trees`` ; `rg -c -- '--check' skill_trees.rs` exit 1 |
| 4 | The dead worker wrote the implementation and its tests. | read | .bee/cells/archive/slp-supervisor-heartbeat/sup-11.json:61 | `after writing the implementation and its tests but before committing` |

## Cells — current slice (preview)

| id | title | files | deps | you see | proof |
|---|---|---|---|---|---|
| kup1214-1 | Correct drift in the project overview and the dead-worker pattern | docs/knowledge/areas/project/overview.md, docs/knowledge/patterns/20260827-a-dead-worker-has-the-code-and-is-missing-the-last-mechanical-step.md | — | the overview names the plugin skill trees and the drift test; the pattern says "its tests" | knowledge check --strict; index --check |
| kup1214-2 | Check the corrected concepts against their sources | — | kup1214-1 | a held or drift verdict per concept | knowledge check --strict; index --check |

```json
[
  {
    "id": "kup1214-1",
    "feature": "knowledge-upkeep-20261214",
    "lane": "tiny",
    "title": "Correct drift in the project overview and the dead-worker pattern",
    "action": "In docs/knowledge/areas/project/overview.md, state that bee dev render-skill-trees writes the plugin skill trees .claude-plugin/skills and .codex-plugin/skills, and onboarding installs .claude/skills. State that the rendered skills have a drift test, not a --check form. In the dead-worker pattern, say its tests, not its whole test file. Regenerate the knowledge index.",
    "must_haves": {
      "truths": [
        "overview.md names .claude-plugin/skills and .codex-plugin/skills as render targets (skill_trees.rs:16-17)",
        "overview.md no longer says the rendered skills have a --check form",
        "bee knowledge check --strict and bee knowledge index --check pass"
      ]
    },
    "files": [
      "docs/knowledge/areas/project/overview.md",
      "docs/knowledge/patterns/20260827-a-dead-worker-has-the-code-and-is-missing-the-last-mechanical-step.md"
    ],
    "verify": ".bee/bin/bee knowledge index --check",
    "slice": 1,
    "deps": [],
    "decisions": [],
    "read_first": [],
    "role": "docs",
    "affects_skills": [],
    "affects_specs": ["docs/knowledge/areas/project/overview.md"]
  },
  {
    "id": "kup1214-2",
    "feature": "knowledge-upkeep-20261214",
    "lane": "tiny",
    "title": "Check the corrected concepts against their sources",
    "action": "Read the two edited concepts against skill_trees.rs:16-17 and 1107, onboard/plan.rs:155 and sup-11.json:61. Run bee knowledge check --strict and bee knowledge index --check. Report held or drift per concept.",
    "must_haves": {
      "truths": [
        "each edited claim matches its cited source line",
        "bee knowledge check --strict and bee knowledge index --check pass"
      ]
    },
    "files": [
      "docs/knowledge/areas/project/overview.md",
      "docs/knowledge/patterns/20260827-a-dead-worker-has-the-code-and-is-missing-the-last-mechanical-step.md"
    ],
    "verify": ".bee/bin/bee knowledge index --check",
    "slice": 1,
    "deps": ["kup1214-1"],
    "decisions": [],
    "read_first": [],
    "role": "test",
    "affects_skills": [],
    "affects_specs": []
  }
]
```

## Proof

`bee knowledge check --strict` and `bee knowledge index --check` pass. A docs cell has no tester.
