# opencode-parked — Context

## Feature Boundary

The owner parked opencode support on 2026-12-13: "drop opencode support for now, do it later" (decision `8c2fe638`). The resume work is PBI `p-f892c9f4`.

## What exists today

- `packages/bee-rs/crates/bee/tests/opencode_plugin_contracts.rs` holds 22 tests. One of them, `every_registered_write_or_read_capable_opencode_tool_is_mapped_or_named_as_a_gap`, reads the installed opencode binary and is red with opencode v2.5.x, which lacks the `browser_files_upload` anchor. It was the only red target in the full suites of factory P1, P3 and P4.
- 39 source files mention opencode; projections live under `.opencode/`.

## Locked Decisions

- D1: Every test in `tests/opencode_plugin_contracts.rs` gets `#[ignore = "opencode support parked: decision 8c2fe638, resume with PBI p-f892c9f4"]`. No test body changes.
- D2: opencode source, projections, onboarding and the regen chain stay unchanged.

## Read set

### Knowledge

| Concept | Why it matters |
|---------|----------------|
| `docs/knowledge/areas/hook-runtime/catalog-projections-and-activation.md` | Where the opencode projection sits. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/tests/opencode_plugin_contracts.rs` | The 22 opencode contract tests. |

## Outstanding Questions

None.
