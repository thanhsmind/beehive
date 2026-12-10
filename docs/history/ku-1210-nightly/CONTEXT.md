# ku-1210-nightly — Context

## Feature Boundary

The nightly knowledge upkeep for the window from 2026-12-09 23:30 to 2026-12-10 23:30 (UTC+7) found two settled facts that `docs/knowledge/` does not hold. This feature records them in place. It changes no product code.

## Locked Decisions

- D1: `docs/knowledge/areas/doctrine-layer/prompt-writing-standard.md` records the agent-text ratchet of unhobble-harness D5 (decision 2cb4d79e) as Behavior "No boosters, scaffolds or re-run rituals", Business Rule R7, an anchor and two Pointers. Source: `packages/bee-rs/crates/bee/tests/agent_text_unhobbled.rs`.
- D2: The pending capture stub 60b77c60 (supervisor-steer-leader-flag, decision 1bf9ed69) is flushed into `docs/knowledge/patterns/20260821-instruction-text-is-an-untested-code-path.md` as one paragraph: a text-reading test reads inline spans and fenced example lines, and asserts a minimum count of checked spans. Source: `the_supervisor_playbook_gives_every_steer_command_the_leader_flag` in `packages/bee-rs/crates/bee/src/hooks/session_init.rs`.

### Agent's Discretion

The exact wording, in ASD-STE100.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/doctrine-layer/prompt-writing-standard.md | confirmed 2026-08-06 | Owns the standard for agent instruction text; D5 extends it. |
| docs/knowledge/patterns/20260821-instruction-text-is-an-untested-code-path.md | unverified | Owns text-reading tests over instruction prose; the stub extends it. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/tests/agent_text_unhobbled.rs` | `ROOTS`, `BOOSTER_WORDS`, `PHRASES`, `ALLOWLIST`, the stale-entry test. |
| `packages/bee-rs/crates/bee/src/hooks/session_init.rs` | The steer test that reads fenced `$ ` lines. |

## Outstanding Questions

None.

## Deferred Ideas

- `prompt-writing-standard.md` has no `Read when:` line. Adding it lowers `missing_read_when` and needs a ratchet fixture change (a code cell). Trigger: the next knowledge-upkeep run that `bee upkeep due` schedules.
- The instruction-text pattern has no `bee.anchors`. Trigger: the same upkeep run.
