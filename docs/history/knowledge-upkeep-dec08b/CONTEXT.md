# knowledge-upkeep-dec08b — brief

Lane: docs. Class: docs.

## Asked

Run the knowledge upkeep pass (`bee-knowledge-upkeep`) on the bundle. The
owner named rule `agents-hold-handed-out-work` as the focus.

## Found

`bee upkeep due --kind knowledge` reported a run due on `suspect_loaded`: four
suspect concepts were loaded five or more times. Two are suspect because commit
`b2233048a` added rule `agents-hold-handed-out-work` to `packages/bee/LEADER.md`.
No concept had a wrong report. The pass picked the four suspect-and-loaded
concepts and the one concept that states the new rule:

- `areas/workflow-state/workspace-protocol.md` — held
- `areas/decision-memory/audit-log.md` — held
- `areas/doctrine-layer/situation-layer-class-index-session-group-and-parity-fence.md` — held
- `areas/onboarding/hook-vendoring-import-closure-completeness-for-repo-local-gu.md` — held
- `areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md` — drift

Five read-only readers ran through the gather door. The reader for the router
concept reported three drift items. The leader checked each item again:

- D1 is real. The spoken line of `agents-hold-handed-out-work` drops the
  condition "when the `waggledance` CLI is on PATH", the list of handed-out
  work, and `waggledance mail send` (`packages/bee/LEADER.md:287-294`).
- D2 is real. The marker of `agents-knowledge-before-code` sits under
  `## Trigger index` (`packages/bee/LEADER.md:129`, marker at `:137`), not
  under `## Start a session`.
- D3 is noise. The Stop hook blocks once: `claims_block_applies` applies when
  `stop_hook_active` is false and not when it is true
  (`hooks/session_close/tests.rs:2510-2511`).

## Will write

Revise in place, inside `docs/knowledge/` only:

- `areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md`:
  the `agents-hold-handed-out-work` spoken line states the PATH condition, the
  three kinds of handed-out work, and `waggledance mail send`; the
  `agents-knowledge-before-code` row names `§ Trigger index`.
- Confirm the four concepts that held, and the router concept after the fix.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md | ungraded | drifted: hold rule row, knowledge-before-code section home |
| docs/knowledge/areas/workflow-state/workspace-protocol.md | suspect | held |
| docs/knowledge/areas/decision-memory/audit-log.md | suspect | held |
| docs/knowledge/areas/doctrine-layer/situation-layer-class-index-session-group-and-parity-fence.md | suspect | held |
| docs/knowledge/areas/onboarding/hook-vendoring-import-closure-completeness-for-repo-local-gu.md | suspect | held |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee/LEADER.md` | rule text and section home of each rule marker |
| `packages/bee-rs/crates/bee/src/hooks/session_close/tests.rs` | the Stop hook blocks once |

## Proof

`bee knowledge check` (0 errors) and `bee knowledge index --check`. The
`--strict` form exits 1 on the base: it fails on 922 warnings that were there
before this work. The warning count must not rise above 922.
