# Undo the storage budget and the heavy journeys: context

Feature: `undo-storage-budget`. Branch: `wt/undo-storage-budget`. Base: `e57d72f8a`.

## Request

Owner, 2026-12-27, verbatim: «Dọn bỏ tất cả từ 1-5». The five points are the chain of causes in a report: unit tests removed, heavy end-to-end journeys in their place, a full disk, limit rules, and rules that block work.

## Decisions

- **D1 No storage limits.** The storage-budget feature goes in full: the command group `bee storage`, the managed run, the limits, the cache, the log turn, the growth check of the write guard, the reclaim at a session start, their tests, their config and their rule texts. No release holds them.
- **D2 Nothing else changes.** Each guard that is not a storage guard keeps its behavior. `bee test` starts its commands as release 2.140.0 does. Work that main got after the storage merge stays.
- **D3 Heavy journeys go.** `K10-storage` and `K5-code-nav-full` go, with the `--extended` part of the runner that only the second one used. The empty Git template of a run stays, because it makes each sample repository small.
- **D4 History stays.** `docs/history/storage-budget/` stays as the record. The data on disk stays, because the machine policy forbids an agent to remove it.

## Open with the owner

Asked in mail 001 of request sup-20261227-3acd: whether the unit tests come back, how far the journeys go, and which old data the owner removes. No cell here acts on an answer that did not come.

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
| .bee/verify/core/lib.sh | The runner parts of the managed run and of the extended case. |
