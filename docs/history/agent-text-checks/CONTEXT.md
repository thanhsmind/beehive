# agent-text-checks — CONTEXT

## Asked
The owner asked for an audit of all agent-facing text, then said "Ok làm đi"
to this scope: (1) fix the stale and conflicting claims the audit found,
(2) add checks for the top enforceable rules (knowledge check in the test
suite, a dead-path lint, a skill command lint), and (3) scan past session
transcripts for which files agents open, before any prose is deleted.

## Found
- Four read-only audit reports, one per slice, in
  `.bee/mailbox/job-1796450827031-2483477-1/report-1.md`,
  `.bee/mailbox/job-1796450827981-2483653-1/report-1.md`,
  `.bee/mailbox/job-1796450828936-2483905-1/report-1.md` and
  `.bee/mailbox/job-1796450829791-2484107-1/report-1.md`.
- `LLM.md` has five claims that conflict with `.bee/LEADER.md`.
- `packages/bee/prompts/reviewer.md:3` asks for a frozen review head that no
  template variable carries.
- `tests/specs_fence.rs:155` reads only the top level of `docs/specs`.
- 11 spec stubs name the deleted `scripts/okf_migrate.mjs` as a live check.
- `bee knowledge check` is warn-only and is not in `commands.test`.
- About 559 session transcripts exist for this project.

## Will do (locked)
- D1: Fix the stale claims in place. Do not trim other prose in this
  feature. Prose deletion waits for the transcript scan.
- D2: New checks are ratchets. A count may fall, never rise, and existing
  offenders sit in a committed baseline or allowlist that only shrinks.
- D3: The five retired `.codex/agents` files are deleted. Rendering that
  directory from templates is a separate change.
- D4: The draft under `docs/specs/slp-supervisor-lead-peer/` moves to
  `docs/history/`, so the fence can walk `docs/specs` recursively.

## Out of scope
- Deleting duplicate or restated prose (needs the scan first).
- The blinded ablation eval.
- A prose style lint.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/workflow-state/gates.md | suspect | how the gate and cells interact for this feature |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/verbs/knowledge/check.rs` | which knowledge findings exist |
| `packages/bee-rs/crates/bee/tests/specs_fence.rs` | which spec files the fence checks |
| `packages/bee-rs/crates/bee/src/verbs/drivers/prompt.rs` | which template variables a brief can carry |
| `packages/bee-rs/crates/bee/tests/verb_doctrine_home.rs` | how tests read the command registry |
