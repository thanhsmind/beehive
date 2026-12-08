# knowledge-upkeep-dec08 — brief

Lane: docs. Class: docs.

## Asked

Run the knowledge upkeep pass (`bee-knowledge-upkeep`) on the bundle.

## Found

`bee upkeep due --kind knowledge` reported a run due: one suspect concept was
loaded five or more times (`consult-loop.md`). Release v2.129.0 is newer than
the last run. No concept had a wrong report. No concept graded orphan. The pass
picked the suspect-and-loaded concept and the four loaded-never-used concepts
with the most loads that the dec05 run did not pick:

- `areas/advisor-protocol/consult-loop.md`
- `areas/project/overview.md`
- `patterns/20260710-a-boundary-that-lists-field-names-will-leak.md`
- `patterns/20260821-instruction-text-is-an-untested-code-path.md`
- `patterns/20260713-a-guard-that-tests-one-state-is-a.md`

Five read-only readers ran through the gather door. `consult-loop.md` held. The
project map drifted in three places. The three patterns held on their facts, but
each had a description equal to its title and no `Read when:` line, and two
stated a past fact as present. The leader checked each drift claim again against
the source. No pattern is retired: each still names a live pitfall.

## Will write

Revise in place, inside `docs/knowledge/` only:

- `areas/project/overview.md`: the map header names commit `ed537f060`
  (release 2.129.0), not `cdefa6559` (2.99.0). `verbs/mod.rs` holds one
  `pub mod` line per verb group and `verbs::try_native`; the full probe order is
  `router::try_native` (`router.rs:218`). `scripts/release.sh` also runs with
  no argument (`scripts/release.sh:33`).
- `patterns/20260710-a-boundary-that-lists-field-names-will-leak.md`: a real
  description and a `Read when:` line. The Rust port has no field-spec map:
  `build_entry` (`verbs/feedback.rs:1341`) inserts fields by hand.
- `patterns/20260821-instruction-text-is-an-untested-code-path.md`: a real
  description and a `Read when:` line. `PROOF_RESULT_VALUES`
  (`verbs/cells/finish_support.rs:100`) now holds four values, `green:red-first`
  included.
- `patterns/20260713-a-guard-that-tests-one-state-is-a.md`: a real description
  and a `Read when:` line. The `phase === 'idle'` guard and `state.mjs` are the
  JavaScript runtime of July 2026; the Rust `is_terminal_phase`
  (`hooks/write_guard/paths.rs:630`) tests the set.
- Confirm `consult-loop.md` and `project/overview.md`.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/advisor-protocol/consult-loop.md | suspect | held |
| docs/knowledge/areas/project/overview.md | ungraded | drifted: header, verbs/mod.rs row, release row |
| docs/knowledge/patterns/20260710-a-boundary-that-lists-field-names-will-leak.md | ungraded | no Read-when; Rust port has no field map |
| docs/knowledge/patterns/20260821-instruction-text-is-an-untested-code-path.md | ungraded | no Read-when; four proof values |
| docs/knowledge/patterns/20260713-a-guard-that-tests-one-state-is-a.md | ungraded | no Read-when; past fact read as present |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/router.rs` | the probe order |
| `packages/bee-rs/crates/bee/src/verbs/mod.rs` | verb modules and the last probe |
| `scripts/release.sh` | release argument forms |
| `packages/bee-rs/crates/bee/src/verbs/feedback.rs` | feedback entry fields |
| `packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs` | proof result values |
| `packages/bee-rs/crates/bee/src/hooks/write_guard/paths.rs` | terminal phase set |

## Proof

`bee knowledge check --strict` and `bee knowledge index --check`.
