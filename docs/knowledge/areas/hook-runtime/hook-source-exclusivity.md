---
type: bee.area
title: Hook Runtime — exactly one active hook source per installation
description: "Why an installation runs the package projection or the project fallback but never both, how each transition proves the other source inactive before removing anything, and what survives every transition untouched."
timestamp: 2026-07-24
bee:
  id: hook-runtime-hook-source-exclusivity
  lifecycle: active
  areas: [hook-runtime]
  required_context: [areas/hook-runtime/overview.md]
  decisions: ["codex-hook-state-parity D1-D3, D8-D13", cf511ff3 (installed plugin package is authoritative; source arbitration and cleanup are proof-gated)]
  sources: ["codex-hook-state-parity cells 2, 3, 5 (paired Codex subagent audit, package authority, exclusive hook-source arbitration, and fresh-host handler delivery; capped traces and reports, 2026-07-16)", "docs/specs/hook-runtime.md#B14", "docs/specs/hook-runtime.md#R15", "docs/specs/hook-runtime.md#R16", "docs/specs/hook-runtime.md#P11", "docs/specs/hook-runtime.md#P12"]
  authoritative_for: "hook-runtime: exclusive arbitration between the package and project hook sources"
  anchors: [packages/bee/hooks/hooks.json, .codex/hooks.json, packages/bee/hooks/claude-hooks.json, packages/bee-rs/crates/bee/src/devtools/plugin_distribution.rs]
  verified_at: 2026-12-11
  verified_commit: 96e990e9c313041ef04ea1baddf59bdbdc95af0b
---

# Hook Runtime — exactly one active hook source per installation

Read when: a change touches Codex plugin delivery, the project hook fallback, or the cleanup of bee hook entries, or a checkpoint fires twice.

Two delivery locations exist, so exactly one of them must be active at a time —
otherwise a checkpoint fires twice, or the one that fires is not the one anybody
inspected. Arbitration between them is proof-gated in both directions, and it is
scoped: only entries the catalog recognises as this workflow's own are ever
removed.

## Behaviors & Operations

**B14 — Exactly one bee hook source is active.** An installation selects the
package projection or the project fallback. Package activation is proved before
recognized fallback entries are removed; fallback activation is proved only
after the package is known inactive. User and foreign hook entries survive.

## Business Rules

- R15 — Codex plugin delivery loads
  the catalog-derived hook projection from the installed package. The checked-in
  project checkpoint file is a development and repo-fallback projection only;
  release/reinstall proof exercises the installed package, and project fallback
  success never substitutes for that package proof (codex-hook-state-parity
  D9/D13; decision cf511ff3).

- R16 — Plugin and project hooks are
  mutually exclusive bee sources. Migration to plugin delivery removes only
  catalog-recognized bee entries after installed-package integrity is proven;
  migration to project fallback first proves the plugin inactive. User hook entries
  survive both transitions unchanged (codex-hook-state-parity D10–D13; decision
  cf511ff3).

## Edge Cases Settled

- **No doctor row arbitrates the two sources.** The Node-era doctor `hook_sources`
  row, which warned when both hook files were present, retired with the Node
  runtime (2026-08-02). The Rust doctor has no dual-source row; its hook rows
  are the Codex trust rows `hook_discovery` and `hook_trust` (`CODEX_TRUST_ROWS`
  in `packages/bee-rs/crates/bee/src/doctor.rs`), reported unknown unless a
  human attests them, and neither compares the two sources. Exclusivity is therefore
  enforced by the distribution transitions, not by a doctor verdict.

## Pointers (implementation)

- Transition proofs and cleanup: `prove_installed_package`, `prove_plugin_inactive`,
  `clean_hook_config` and `build_distribution_plan` in
  `packages/bee-rs/crates/bee/src/devtools/plugin_distribution.rs`; the last
  one's unit tests covered the cleanup until 2026-12-25; no automatic check does now.

- Parity evidence: cell traces codex-hook-state-parity-{2,3} (purged from .bee/cells/) and
  `docs/history/codex-hook-state-parity/reports/`.

- Evidence: `docs/history/codex-runtime-parity/` (red-baseline.md, cell reports);
  commits `d1777ed`, `5458b34`, `cf1ce51`, `a30fb0c`, `f0860ac`, `7499a71`.

## Open Gaps

- Fixture and installed-package proofs are green. Live proof that Codex loads
  the package-delivered projection in a real trusted session remains
  outstanding because this environment cannot write the user Codex home.
