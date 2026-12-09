# knowledge-upkeep-dec09 — brief

Lane: docs. Class: docs.

## Asked

Run the knowledge upkeep pass (`bee-knowledge-upkeep`) on the bundle. The
owner named rule `agents-hold-handed-out-work` as the focus.

## Found

`bee upkeep due --kind knowledge` reported a run due on `suspect_loaded`: four
suspect concepts were loaded five or more times. Commit `25020a444` changed
`packages/bee/LEADER.md`, `packages/bee/AGENTS.block.md` and
`packages/bee/playbooks/`. No concept had a wrong report. The pass picked the
four suspect-and-loaded concepts and the one concept that states the focus
rule:

- `areas/decision-memory/audit-log.md` — held
- `areas/bee-herding/thin-peer-boot.md` — held
- `areas/doctrine-layer/situation-layer-class-index-session-group-and-parity-fence.md` — held
- `areas/hook-runtime/argv-decidable-refusals-precede-the-stdin-read.md` — held
- `areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md` — drift

Five read-only readers ran through the gather door. The worker guard refused
the audit-log reader's checks of B1 and B7. The leader read them against
`verbs/state_group/set_gate.rs:1074-1112`, and both held.

The router concept holds the `agents-hold-handed-out-work` row: its spoken line
matches `packages/bee/LEADER.md:289-296`. One row drifted. The
`agents-human-session-is-supervisor` spoken line lists the task verbs as
`reply|accept|allow|deny`. `packages/bee/playbooks/supervisor.md:25` lists
`reply|redo|accept|allow|deny`.

## Will write

Revise in place, inside `docs/knowledge/` only:

- `areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md`:
  the `agents-human-session-is-supervisor` spoken line names the verbs
  `reply|redo|accept|allow|deny`.
- Confirm the four concepts that held, and the router concept after the fix.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md | suspect | drifted: supervisor task verbs |
| docs/knowledge/areas/decision-memory/audit-log.md | suspect | held |
| docs/knowledge/areas/bee-herding/thin-peer-boot.md | suspect | held |
| docs/knowledge/areas/doctrine-layer/situation-layer-class-index-session-group-and-parity-fence.md | suspect | held |
| docs/knowledge/areas/hook-runtime/argv-decidable-refusals-precede-the-stdin-read.md | suspect | held |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee/playbooks/supervisor.md` | the supervisor's task verbs |
| `packages/bee/LEADER.md` | the hold rule text |
| `packages/bee-rs/crates/bee/src/verbs/state_group/set_gate.rs` | the gate and gate-bypass audit rows |

## Proof

`bee knowledge check` (0 errors) and `bee knowledge index --check`. The
`--strict` form exits 1 on the base: it fails on 922 warnings that were there
before this work. The warning count must not rise above 922.
