# Undo the storage budget and the heavy journeys: context

Feature: `undo-storage-budget`. Branch: `wt/undo-storage-budget`. Base: `e57d72f8a`.

## Request

Owner, 2026-12-27, verbatim: «Dọn bỏ tất cả từ 1-5». The five points are the chain of causes in a report: unit tests removed, heavy end-to-end journeys in their place, a full disk, limit rules, and rules that block work.

## Decisions

- **D1 No storage limits.** The storage-budget feature goes in full: the command group `bee storage`, the managed run, the limits, the cache, the log turn, the growth check of the write guard, the reclaim at a session start, their tests, their config and their rule texts. No release holds them.
- **D2 Nothing else changes.** Each guard that is not a storage guard keeps its behavior. `bee test` starts its commands as release 2.140.0 does. Work that main got after the storage merge stays.
- **D3 All core journeys go.** Owner, 2026-12-27: «Bỏ hêt». The folder `.bee/verify/core`, the test `core_journeys` and each order to run them go. The contract tests stay. No end-to-end run then checks the guards against data loss, a leaked secret and a wrong merge; the question to the owner named this loss. `.bee/verify/acceptance-web` stays: it is a separate web trial that no test run starts, and the question did not name it.
- **D5 No unit tests.** Owner, 2026-12-27: «Không unittest luôn». They do not come back.
- **D4 History stays.** `docs/history/storage-budget/` stays as the record. The data on disk stays, because the machine policy forbids an agent to remove it.

## Data on disk

Owner, 2026-12-27: «Dọn toàn bộ 96 gb cũ». The owner removes the folders of `delete-list-20261227.tsv` on the host.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/doctrine-layer/lane-and-working-discipline.md | suspect | Rules R17c and R17d are the rule texts to remove. |

### Code

| Path | What it settles |
|------|-----------------|
| packages/bee-rs/crates/bee/src/verbs/test_runner.rs | Where bee test uses the managed run. |
| packages/bee-rs/crates/bee/src/hooks/write_guard/main.rs | Where the growth check blocks a command. |
| packages/bee-rs/crates/bee/tests/critical_signatures.rs | Patterns that name a core case as their regression test. |
