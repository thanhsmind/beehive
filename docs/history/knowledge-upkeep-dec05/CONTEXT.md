# knowledge-upkeep-dec05 — brief

Lane: docs. Class: docs.

## Asked

Run the knowledge upkeep pass (`bee-knowledge-upkeep`) on the bundle.

## Found

`bee upkeep due --kind knowledge` reported a run due: three suspect concepts
were loaded five or more times, and release v2.128.0 is newer than the last
run. No concept had a wrong report and none graded orphan. The pass picked the
three suspect-loaded concepts, plus two loaded-never-used patterns:

- `areas/advisor-protocol/blind-lanes-and-the-convergence-dossier.md`
- `areas/okf-profile/freshness-and-document-homes.md`
- `areas/verify-pipeline/verify-pipeline-skill-trigger-cases.md`
- `patterns/20260723-pinned-readonly-type-vs-execution-dispatch.md`
- `patterns/20260827-a-dead-worker-has-the-code-and-is-missing-the-last-mechanical-step.md`

Five read-only readers ran through the gather door. All five drifted, each in
one place. The leader checked each drift again against the source.

## Will write

Revise in place, inside `docs/knowledge/` only:

- `blind-lanes-and-the-convergence-dossier.md`: the hat wave is three seats by
  default and all five on high-risk work
  (`skills/bee-hive/references/gates-and-delegation.md`, "Seats").
- `freshness-and-document-homes.md`: search, show, context and pack print each
  concept's grade; the session preamble prints one bundle-wide count line
  (`hooks/session_preamble/render.rs`).
- `verify-pipeline-skill-trigger-cases.md`: the subsystem spec brief expects
  `bee-technical-writing` in the fixture, so it is not one of the briefs that
  expect no skill; skill-description-trim D3 names none of the four.
- `20260723-pinned-readonly-type-vs-execution-dispatch.md`: `bee-forager` is
  the gather type and `bee-scout` the extraction type
  (`.claude/agents/bee-scout.md`).
- `20260827-a-dead-worker-has-the-code-and-is-missing-the-last-mechanical-step.md`:
  the registry payload path is
  `packages/bee-rs/crates/bee/src/generated/registry_payload.json`.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/advisor-protocol/blind-lanes-and-the-convergence-dossier.md | suspect | drifted: hat wave seat count |
| docs/knowledge/areas/okf-profile/freshness-and-document-homes.md | suspect | drifted: preamble grade line |
| docs/knowledge/areas/verify-pipeline/verify-pipeline-skill-trigger-cases.md | suspect | drifted: expect-none brief list |
| docs/knowledge/patterns/20260723-pinned-readonly-type-vs-execution-dispatch.md | superseded | drifted: scout tier |
| docs/knowledge/patterns/20260827-a-dead-worker-has-the-code-and-is-missing-the-last-mechanical-step.md | ungraded | drifted: registry payload path |

### Code

| Path | What it decides |
|------|-----------------|
| `skills/bee-hive/references/gates-and-delegation.md` | hat wave seats |
| `packages/bee-rs/crates/bee/src/hooks/session_preamble/render.rs` | preamble knowledge count line |
| `packages/bee-rs/crates/bee/tests/fixtures/skill-triggers.json` | trigger briefs and their expected skills |
| `.claude/agents/bee-scout.md` | scout tier |
| `packages/bee-rs/crates/bee/src/generated/registry_payload.json` | registry declarations |

## Proof

`bee knowledge check --strict` and `bee knowledge index --check`.
