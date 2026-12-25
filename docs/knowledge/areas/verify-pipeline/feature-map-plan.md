---
type: bee.area
title: "Verify Pipeline — the plan of a change from the feature map: bee verify impact and upkeep"
description: "Why bee verify selects, defers or refuses a check: the json bee-map block, map_weakened, cost_contradicted, unmapped, map_missing, and what the cost scan cannot see."
timestamp: 2026-12-26
bee:
  id: verify-pipeline-feature-map-plan
  lifecycle: active
  areas: [verify-pipeline]
  required_context: [areas/verify-pipeline/overview.md]
  decisions: [feature-map-dev D1, feature-map-dev D2, feature-map-dev D5, feature-map-dev D8, feature-map-dev D10]
  sources: [docs/history/feature-map-dev/CONTEXT.md]
  authoritative_for: "verify-pipeline: the feature map plan, its gaps and the cost scan"
  anchors: [packages/bee-rs/crates/bee/src/verbs/verify/mod.rs, packages/bee-rs/crates/bee/src/verbs/verify/map.rs, packages/bee-rs/crates/bee/src/verbs/verify/plan.rs, packages/bee-rs/crates/bee/src/verbs/verify/cost.rs, packages/bee-rs/crates/bee/src/verbs/verify/packages.rs, packages/bee-rs/crates/bee/src/verbs/verify/config.rs, packages/bee-rs/crates/bee/src/verbs/verify/upkeep.rs, packages/bee-rs/crates/bee/src/verbs/test_impact.rs, packages/bee-rs/crates/bee/src/verbs/verdict/scope.rs]
---

# Verify Pipeline — the plan of a change from the feature map

Read when: `bee verify impact` defers a check you expected, a plan shows `map_weakened`, `cost_contradicted`, `unmapped`, `no_data` or `stale_path`, `upkeep` says `changes_needed` on a project with few blocks, or you build a caller of `plan_for`.

## Why

- One planner over parsed values feeds every caller, so no prompt or cap can hold a second opinion about what a change owes. The planner starts no process and reads no git; the shell gives it both sides of the map, the file lists and the package graph.
- A declared cost is a claim, and a script name proves nothing, so the scan follows what the command calls. A false sign only defers a check in quick; a missed sign starts a stack in a DEV turn. Where the scan can read a line two ways, it takes the expensive one.
- The duties of the base and the candidate map are joined, and a base check is kept beside a changed one as `<check>@base`. Rejected: compare the two maps and report only, because then an edited expected value passes the change that made it.
- A behavior that the candidate removes together with its files owes nothing, but it then covers only its own paths. It does not cover a shared file it merely depended on, or that file would get neither a duty nor a gap.
- A page without a block is a `no_data` gap for every change, so a half-filled map never reads as complete.

## Boundaries

- `impact` and `upkeep` write nothing, also no timing line.
- A base is compared only where the pages are tracked by git. A project that ignores `.bee/verify/` gets no weakening check.
- `verify` in the config is read from the checkout only. A change that drops a required item raises no gap.
- The scan sees text. A script whose path comes from a variable, an import of another module, and compiled code are not followed.
- `upkeep` reads the pages of the checkout, so an edit counts before its commit. `affected` and `full` plans read HEAD.
