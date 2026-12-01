# knowledge-upkeep-dec01e — plan

Source: CONTEXT.md in this folder.

## Shape (docs lane, 1 cell, 1 wave)

- **ku1e-1 — correct two hook-runtime concepts.** Revise
  `argv-decidable-refusals-precede-the-stdin-read.md` and
  `token-economy-of-injected-context.md` in place, as CONTEXT.md § Will
  write says. Confirm the three concepts that held.

## Cells — current slice (preview)

| id | title | files | deps | you see | proof |
|---|---|---|---|---|---|
| ku1e-1 | Correct two hook-runtime concepts against their sources | two hook-runtime concepts | — | both concepts match hooks/mod.rs, budget.rs and run.rs | knowledge check --strict; index --check |
| ku1e-2 | Check the two revised concepts against their sources | — | ku1e-1 | a read-only verdict per revised claim | knowledge check --strict; index --check |

```json
[
  {
    "id": "ku1e-1",
    "feature": "knowledge-upkeep-dec01e",
    "title": "Correct two hook-runtime concepts against their sources",
    "lane": "small",
    "role": "docs",
    "deps": [],
    "decisions": [],
    "files": [
      "docs/knowledge/areas/hook-runtime/argv-decidable-refusals-precede-the-stdin-read.md",
      "docs/knowledge/areas/hook-runtime/token-economy-of-injected-context.md"
    ],
    "read_first": ["docs/history/knowledge-upkeep-dec01e/CONTEXT.md"],
    "affects_skills": [],
    "affects_specs": [
      "docs/knowledge/areas/hook-runtime/argv-decidable-refusals-precede-the-stdin-read.md",
      "docs/knowledge/areas/hook-runtime/token-economy-of-injected-context.md"
    ],
    "action": "Revise both concepts in place as CONTEXT.md Will write says: the argv concept decisions line names the four marker exemptions and the thin peer session-init case, the no-timeout reason is the silent caller, and a Read when line is added; the token-economy concept says five droppable sections and points the thin pane flags at herding/run.rs, with the wave.rs anchor dropped. Edit docs/knowledge only.",
    "verify": ".bee/bin/bee knowledge check --strict && .bee/bin/bee knowledge index --check",
    "must_haves": {
      "truths": [
        "the argv concept names activity, worker-guard, write-guard and agy-belt as marker exemptions",
        "the token-economy concept says five droppable sections"
      ],
      "artifacts": [],
      "key_links": [],
      "prohibitions": ["No edit outside docs/knowledge"]
    }
  },
  {
    "id": "ku1e-2",
    "feature": "knowledge-upkeep-dec01e",
    "title": "Check the two revised concepts against their sources",
    "lane": "small",
    "role": "test",
    "deps": ["ku1e-1"],
    "decisions": [],
    "files": [
      "docs/knowledge/areas/hook-runtime/argv-decidable-refusals-precede-the-stdin-read.md",
      "docs/knowledge/areas/hook-runtime/token-economy-of-injected-context.md"
    ],
    "read_first": ["docs/history/knowledge-upkeep-dec01e/CONTEXT.md"],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Read-only check: open each revised line in the two concepts and the source line it cites (hooks/mod.rs, session_preamble/budget.rs, herding/run.rs, herding/claude_session.rs); report any claim the source does not support. Run the verify.",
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

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | Under the herding marker four hooks skip the early exit | read | packages/bee-rs/crates/bee/src/hooks/mod.rs:126 | `name != "activity" && name != "worker-guard" && name != "write-guard" && name != "agy-belt"` |
| 2 | The no-timeout reason is a silent caller, not a large payload | read | packages/bee-rs/crates/bee/src/hooks/mod.rs:359 | BEFORE the blocking stdin read below — `read_stdin_once` waits for |
| 3 | The preamble can drop five sections | read | packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs:523 | `const DROPPABLE: [(&str, &str); 5] = [` |
| 4 | The thin pane env is set in run.rs | read | packages/bee-rs/crates/bee/src/herding/run.rs:2746 | `let mut pane_env = thin_peer_env(&cfg, is_claude_command(&kind), &env);` |

## Verify

`bee knowledge check --strict` and `bee knowledge index --check`.
