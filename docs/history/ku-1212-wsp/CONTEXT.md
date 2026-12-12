# ku-1212-wsp — Context

## Feature Boundary

A knowledge-upkeep run on 2026-12-12 found one drifted claim in one concept. This feature corrects that concept in place. It also confirms four concepts that held. It changes no product code.

## Locked Decisions

- D1: `docs/knowledge/areas/workflow-state/workspace-protocol.md` says that `bee dispatch verify` exits 0 whenever it finds the record (the D8 paragraph) and exits 0 for every record it finds (R7). The code has a second refusal after the record is found: when `--prompt-file` is given, the record has a `prompt_sha256`, and the file cannot be read, verify returns the typed refusal `prompt_file_unreadable` and exits 1. Its fix tells the leader to save the carried prompt field byte-exact and run again. The D8 paragraph and R7 name this refusal. Source: `verify_dispatch` in `packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs`.
- D2: `areas/bee-herding/claude-session-transport.md`, `areas/bee-herding/thin-peer-boot.md`, `areas/project/overview.md` and `areas/workflow-state/outcome-scorecard.md` held against their sources after the error-ledger commits (c7775307b, 79390c833, 08b2a61c3). Each one gets `bee knowledge confirm`. The corrected concept also gets `bee knowledge confirm` after the edit.

### Agent's Discretion

The exact wording of the corrected sentences, in ASD-STE100.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/workflow-state/workspace-protocol.md | suspect | The verify exit rule misses the `prompt_file_unreadable` refusal. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs` | `verify_dispatch`, the verify refusals and exit codes. |

## Canonical References

- Upkeep skill: `bee-knowledge-upkeep` (Revise: in place, headline first, grounded in the concept's own sources).

## Outstanding Questions

None.

## Deferred Ideas

None. The upkeep audit row names the concepts that this run did not pick. The output-spill race found during this run is a product bug, filed as a P1 harness-issue backlog row; it is out of scope here.
