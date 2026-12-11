---
type: bee.area
title: Hook Runtime — argv-decidable refusals run before the blocking stdin read
description: "Why a hook's dispatch order refuses what argv alone can decide before it ever reads stdin: read_stdin_once has no timeout by design, so nothing argv-decidable may sit behind it."
timestamp: 2026-08-30
bee:
  id: hook-runtime-argv-decidable-refusals-precede-stdin-read
  lifecycle: active
  areas: [hook-runtime]
  required_context: [areas/hook-runtime/overview.md]
  decisions: ["herding-activity-hook D1 (09f16084): under BEE_HERDING_WORKER=1 a hook exits 0 before it reads stdin, except activity, worker-guard, write-guard, agy-belt and supply-chain (marker_short_circuits), and session-init when thin peer boot is on; write-guard reads stdin first, then runs run_herded"]
  sources: [packages/bee-rs/crates/bee/src/hooks/mod.rs — try_native dispatch order]
  authoritative_for: "hook-runtime: the fixed order between argv-decidable refusals and the stdin read"
  anchors: [packages/bee-rs/crates/bee/src/hooks/mod.rs]
  verified_at: 2026-12-11
  verified_commit: 96e990e9c313041ef04ea1baddf59bdbdc95af0b
---

# Hook Runtime — argv-decidable refusals run before the blocking stdin read

Read when: a change to `try_native` adds a hook check, or a hook hangs on
stdin, or a hook under `BEE_HERDING_WORKER=1` behaves differently from one
outside it.

`try_native`'s dispatch order is fixed on purpose: any refusal decidable from
argv alone — an unknown hook name, for instance — runs **before** the
blocking stdin read. `read_stdin_once` has no timeout: it reads stdin until
EOF. A caller that keeps stdin open and sends nothing (an in-process test
under a live pane socket, or a miswired hook entry) makes that read wait
forever. Thus no check that argv alone can decide may sit behind that read.

## Business Rules

- An argv-decidable refusal is checked and, if it fires, returned before any
  stdin read is attempted. A check that needs stdin content runs only after
  argv-only checks are exhausted.

## Pointers (implementation)

- `try_native` and `read_stdin_once`:
  `packages/bee-rs/crates/bee/src/hooks/mod.rs`.
