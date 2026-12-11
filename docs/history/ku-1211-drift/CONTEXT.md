# ku-1211-drift — Context

## Feature Boundary

A knowledge-upkeep run on 2026-12-11 found drift in two concepts. This feature corrects those two concepts in place. It also confirms three concepts that held. It changes no product code. It lowers one knowledge ratchet ceiling that the corrections lower.

## Locked Decisions

- D1: `docs/knowledge/areas/hook-runtime/argv-decidable-refusals-precede-the-stdin-read.md` names `supply-chain` in the list of hooks that do not short-circuit under `BEE_HERDING_WORKER=1`. Source: `marker_short_circuits` in `packages/bee-rs/crates/bee/src/hooks/mod.rs`.
- D2: `docs/knowledge/areas/hook-runtime/hook-source-exclusivity.md` does not describe a doctor `hook_sources` row, a `doctorHookSourcesCodex` symbol, a live both-present test, or a capability matrix row B1 about plugin hooks. The Rust doctor has no dual-source row. Its only hook row is `hook_discovery` in `packages/bee-rs/crates/bee/src/doctor.rs`. The implementation pointers name the arbitration functions in `packages/bee-rs/crates/bee/src/devtools/plugin_distribution.rs`.
- D3: The concept `hook-source-exclusivity.md` gets a `Read when:` line. That lowers the `missing_read_when` count from 294 to 293, so the ratchet ceiling in `packages/bee-rs/crates/bee/tests/fixtures/knowledge_ratchet.json` goes to 293 (decision bb681cc2).
- D4: `thin-peer-boot.md`, `20260723-pinned-readonly-type-vs-execution-dispatch.md` and `20260827-a-dead-worker-has-the-code-and-is-missing-the-last-mechanical-step.md` held against their sources. Each one gets `bee knowledge confirm`.

### Agent's Discretion

The exact wording of each corrected sentence, in ASD-STE100.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/hook-runtime/argv-decidable-refusals-precede-the-stdin-read.md | suspect | Its exemption list omits `supply-chain`. |
| docs/knowledge/areas/hook-runtime/hook-source-exclusivity.md | suspect | It names a doctor row and symbol that do not exist. |
| docs/knowledge/areas/bee-herding/thin-peer-boot.md | suspect | It held; it needs a confirm. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/hooks/mod.rs` | `marker_short_circuits`, the five hooks that do not short-circuit. |
| `packages/bee-rs/crates/bee/src/doctor.rs` | The `hook_discovery` row, the only hook row. |
| `packages/bee-rs/crates/bee/src/devtools/plugin_distribution.rs` | `prove_installed_package`, `prove_plugin_inactive`, `clean_hook_config`, `build_distribution_plan`. |
| `packages/bee-rs/crates/bee/tests/fixtures/knowledge_ratchet.json` | The ratchet ceilings. |

## Canonical References

- Upkeep skill: `bee-knowledge-upkeep` (Revise: in place, headline first, grounded in the concept's own sources).

## Outstanding Questions

None.

## Deferred Ideas

- `thin-peer-boot.md` names `.bee/config.local.json`, a file that is not on disk in this checkout (strict `dangling_code_path`). The file is local by design. Trigger: the next upkeep run that picks `thin-peer-boot.md`.
