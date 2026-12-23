# pi-stub-stdin-drain — CONTEXT

## Problem

The scheduled CI runs 50964998760 (2026-12-22) and 51233763384 (2026-12-23) failed in the test `test_quiet_heartbeat_settle_with_block_verdict_injects_no_nudge`. The release script waits for green CI, so this test can stop a release.

## Cause

- The test writes a stub `bee` shell script. The stub does not read stdin.
- `runAdvisoryHook` (`.pi/extensions/bee-guard/hooks.ts`) sends the payload on stdin through `execFileSync`.
- When the stub exits before Node writes, Node throws `EPIPE`, although the exit status is 0. The hook then returns null, and the test sees no nudge.
- Measured under CPU contention: the stub without a stdin read failed 6933 times in 36000 runs. The stub with a stdin read failed 0 times in 36000 runs.
- The failure is not related to the OpenCode version. It occurred in the job `verify (opencode-ai@1.18.16)` by chance.

## Decisions

- D1. The stub reads stdin to the end in its `hook` branch, as the stubs in `pi_worker_guard_contracts.rs` do. The `herding` branch does not read stdin, because that call leaves stdin open.
- D2. The product code does not change. The real `bee hook` reads stdin.

## Read set

| Kind | Path |
|---|---|
| Code | `packages/bee-rs/crates/bee/tests/pi_paseo_heartbeat_contracts.rs` |
| Code | `.pi/extensions/bee-guard/hooks.ts` |
