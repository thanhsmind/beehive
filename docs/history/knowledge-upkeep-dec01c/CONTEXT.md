# knowledge-upkeep-dec01c — brief

Lane: docs. Class: docs.

## Asked

Run the knowledge upkeep pass (`bee-knowledge-upkeep`) on the bundle.

## Found

`bee upkeep due --kind knowledge` reported a run due: five suspect concepts
were loaded five or more times. No concept had a wrong report. No loaded
concept graded orphan. The pass picked the five suspect-and-loaded concepts:

- `areas/decision-memory/audit-log.md`
- `areas/bee-herding/thin-peer-boot.md`
- `areas/doctrine-layer/situation-layer-class-index-session-group-and-parity-fence.md`
- `areas/workflow-state/close-usage-record.md`
- `areas/workflow-state/prompt-work-record.md`

Five read-only readers ran through the gather door. Four held. One drifted:
`prompt-work-record.md`. The leader checked each drift claim again against
the source.

## Will write

Revise in place, inside `docs/knowledge/` only:

- `prompt-work-record.md`: a long title is cut to 200 characters with a
  trailing ellipsis (`hooks/activity.rs` `cap_head`). The kept text marks
  the cut with a leading ellipsis (`keep_tail`). `bee work show` reads the
  current record in any status (`verbs/work.rs`). The herded-mailbox writer
  sets `work.status` to `done` when the job mailbox holds the round's result
  file (`hooks/activity.rs`).
- Confirm the four concepts that held.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/decision-memory/audit-log.md | suspect | held |
| docs/knowledge/areas/bee-herding/thin-peer-boot.md | suspect | held |
| docs/knowledge/areas/doctrine-layer/situation-layer-class-index-session-group-and-parity-fence.md | suspect | held |
| docs/knowledge/areas/workflow-state/close-usage-record.md | suspect | held |
| docs/knowledge/areas/workflow-state/prompt-work-record.md | suspect | drifted: caps, show scope, herded done |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/hooks/activity.rs` | title and text caps, herded done status |
| `packages/bee-rs/crates/bee/src/verbs/work.rs` | `bee work show` reads any status |

## Proof

`bee knowledge check --strict` and `bee knowledge index --check`.
