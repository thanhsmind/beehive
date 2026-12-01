# knowledge-upkeep-dec01b — brief

Lane: docs. Class: docs.

## Asked

Run the knowledge upkeep pass (`bee-knowledge-upkeep`) on the bundle.

## Found

`bee upkeep due --kind knowledge` reported a run due: release v2.125.0 is
newer than the last run. No concept had a wrong report and none graded
orphan. Three suspect concepts were loaded for work. The pass picked them,
plus the two loaded-never-used concepts with the most loads:

- `areas/onboarding/host-project-artifacts.md`
- `areas/hook-runtime/hook-runtime-the-worker-outward-guard.md`
- `areas/workflow-state/merge-readiness.md`
- `areas/advisor-protocol/consult-loop.md`
- `patterns/20260723-pinned-readonly-type-vs-execution-dispatch.md`

Five read-only readers ran through the gather door. All five drifted. The
leader checked the main citations again against the source.

## Will write

Revise in place, inside `docs/knowledge/` only:

- `host-project-artifacts.md`: the retire pass also removes stale helpers and
  lib modules that the previous ledger recorded (`onboard/plan.rs` passes 3b
  and 3c). Apply admits any `*.mjs` directly under `.bee/bin`
  (`onboard/apply.rs` `remove_helper_admissible`).
- `hook-runtime-the-worker-outward-guard.md`: 13 `worker_outward_*` tests, not
  nine. A read-only job judges every tool, not only `Bash`
  (`hooks/worker_guard.rs`). `gh api` with no method and no field flag is a
  read. Bare `gh status` is a read. The worker-only case still runs the
  full-suite check.
- `merge-readiness.md`: only an emitted close outcome carries the dead-pointer
  list (`verbs/drivers/close.rs`). The tokenizer rejects a `*` glob only.
- `consult-loop.md`: the configuration check is a blocklist of known
  write-granting tokens on cli-shaped advisor and review slots
  (`verbs/status_full/store.rs`). It is not a read-only guarantee.
- `20260723-pinned-readonly-type-vs-execution-dispatch.md`: the model guard
  mostly rewrites a hand-picked type or model and refuses only some cases.
  The dispatch command carries `--runtime` and an optional `--role`.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/onboarding/host-project-artifacts.md | suspect | drifted: retire-pass scope |
| docs/knowledge/areas/hook-runtime/hook-runtime-the-worker-outward-guard.md | suspect | drifted: test count, read-only scope, gh reads |
| docs/knowledge/areas/workflow-state/merge-readiness.md | suspect | drifted: dead-pointer attachment |
| docs/knowledge/areas/advisor-protocol/consult-loop.md | confirmed | drifted: advice-slot write check |
| docs/knowledge/patterns/20260723-pinned-readonly-type-vs-execution-dispatch.md | superseded | drifted: refuse versus rewrite |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/onboard/plan.rs` | retire passes 3a, 3b, 3c |
| `packages/bee-rs/crates/bee/src/hooks/worker_guard.rs` | read-only job check before the Bash-only gate |
| `packages/bee-rs/crates/bee/src/verbs/drivers/close.rs` | dead-pointer list on the emitted outcome |
| `packages/bee-rs/crates/bee/src/verbs/status_full/store.rs` | advice-slot write-token blocklist |
| `packages/bee-rs/crates/bee/src/hooks/model_guard.rs` | rewrite or refuse a hand-picked dispatch |

## Proof

`bee knowledge check --strict` and `bee knowledge index --check`.
