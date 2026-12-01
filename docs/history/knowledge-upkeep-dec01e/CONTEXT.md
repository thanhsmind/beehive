# knowledge-upkeep-dec01e — brief

Lane: docs. Class: docs.

## Asked

Run the knowledge upkeep pass (`bee-knowledge-upkeep`) on the bundle.

## Found

`bee upkeep due --kind knowledge` reported a run due: one suspect concept
was loaded five or more times. No concept had a wrong report. No concept
graded orphan. The pass picked three suspect-and-loaded concepts and the two
loaded-never-used concepts with the most loads:

- `areas/decision-memory/audit-log.md`
- `areas/hook-runtime/token-economy-of-injected-context.md`
- `areas/hook-runtime/argv-decidable-refusals-precede-the-stdin-read.md`
- `areas/advisor-protocol/consult-loop.md`
- `patterns/20260723-pinned-readonly-type-vs-execution-dispatch.md`

Five read-only readers ran through the gather door. Three held. Two drifted.
The leader checked each drift claim again against the source. The worker
guard stopped the audit-log reader before it checked B7. The leader checked
B1 to B7 against the source, and they held.

## Will write

Revise in place, inside `docs/knowledge/` only:

- `argv-decidable-refusals-precede-the-stdin-read.md`: under the herding
  marker, `marker_short_circuits` in `hooks/mod.rs` exempts activity,
  worker-guard, write-guard and agy-belt, not only activity. Session-init
  stays open when thin peer boot is on. The stated reason for no timeout is
  the silent caller that never sends EOF, not a large payload. Add a
  `Read when:` line.
- `token-economy-of-injected-context.md`: `DROPPABLE` in
  `hooks/session_preamble/budget.rs` holds five sections, not four. The thin
  pane flags are set in `herding/run.rs`, not `herding/wave.rs`; drop the
  `wave.rs` anchor.
- Confirm the three concepts that held.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/decision-memory/audit-log.md | suspect | held |
| docs/knowledge/areas/hook-runtime/token-economy-of-injected-context.md | suspect | drifted: drop count, wave.rs pointer |
| docs/knowledge/areas/hook-runtime/argv-decidable-refusals-precede-the-stdin-read.md | suspect | drifted: marker exemptions, timeout reason |
| docs/knowledge/areas/advisor-protocol/consult-loop.md | confirmed | held |
| docs/knowledge/patterns/20260723-pinned-readonly-type-vs-execution-dispatch.md | unverified | held, superseded stub |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/hooks/mod.rs` | marker exemptions and the stdin read order |
| `packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs` | the five droppable preamble sections |
| `packages/bee-rs/crates/bee/src/herding/run.rs` | thin pane env and flags |

## Proof

`bee knowledge check --strict` and `bee knowledge index --check`.
