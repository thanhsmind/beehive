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
  anchors: [packages/bee-rs/crates/bee/src/verbs/verify/run.rs, packages/bee-rs/crates/bee/src/verbs/verify/judge.rs, packages/bee-rs/crates/bee/src/verbs/verify/snapshot.rs, packages/bee-rs/crates/bee/src/verbs/verify/record.rs, packages/bee-rs/crates/bee/src/verbs/verdict/runner.rs, packages/bee-rs/crates/bee/src/verbs/verdict/scratch.rs, packages/bee-rs/crates/bee/src/verbs/test_runner.rs, packages/bee-rs/crates/bee/src/verbs/verify/mod.rs, packages/bee-rs/crates/bee/src/verbs/verify/map.rs, packages/bee-rs/crates/bee/src/verbs/verify/plan.rs, packages/bee-rs/crates/bee/src/verbs/verify/cost.rs, packages/bee-rs/crates/bee/src/verbs/verify/packages.rs, packages/bee-rs/crates/bee/src/verbs/verify/config.rs, packages/bee-rs/crates/bee/src/verbs/verify/upkeep.rs, packages/bee-rs/crates/bee/src/verbs/drivers/verify_brief.rs, packages/bee-rs/crates/bee/src/verbs/cells/duties.rs, packages/bee-rs/crates/bee/src/verbs/test_impact.rs, packages/bee-rs/crates/bee/src/verbs/verdict/scope.rs]
---

# Verify Pipeline — the plan of a change from the feature map

Read when: `bee verify impact` defers a check you expected, a plan shows `map_weakened`, `cost_contradicted`, `unmapped`, `no_data` or `stale_path`, `upkeep` says `changes_needed` on a project with few blocks, or you build a caller of `plan_for`.

## Why

- One planner over parsed values feeds every caller, so no prompt or cap can hold a second opinion about what a change owes. The planner starts no process and reads no git; the shell gives it both sides of the map, the file lists and the package graph.
- A declared cost is a claim, and a script name proves nothing, so the scan follows what the command calls. A false sign only defers a check in quick; a missed sign starts a stack in a DEV turn. Where the scan can read a line two ways, it takes the expensive one.
- The duties of the base and the candidate map are joined, and a base check is kept beside a changed one as `<check>@base`. Rejected: compare the two maps and report only, because then an edited expected value passes the change that made it.
- A behavior that the candidate removes together with its files owes nothing, but it then covers only its own paths. It does not cover a shared file it merely depended on, or that file would get neither a duty nor a gap.
- A page without a block is a `no_data` gap for every change, so a half-filled map never reads as complete.

- The prompt and the cap are callers, not planners. The prompt block holds only the files of the cell and at most 12 items, because a whole map makes a worker pick the expensive drive. Gaps that are only advice go last, so the cut drops them first.
- A cap stores the duties and says `unverified`, also after a green quick run. It never refuses for a plan it cannot make; the gap is in `trace.verify`. The one refusal is a `green:live` line that names a `bee-verify/1` record that did not pass.
- A quick run is shown at the cap only when its record covers the code files of the cell and is newer than the claim and the last edit of those files, so an old green run is not read as proof of new code.

## Running a check (quick, affected, full)

- A check reuses the process group, scratch folder, owner record, limits and reclaim of the verdict runner, and the tests go through the code of `bee test --affected`. Rejected: a second runner, because a killed run would then need its own reclaim.
- Every way of not passing is its own `State` value, and one function, `conclude`, makes the conclusion. A state that is new cannot read as a pass by default.
- `contains` and `absent` look at stdout and stderr, because many test tools print their summary on stderr. `json` and `same_as` look at stdout only.
- A full suite that is only the fallback stays unstarted also for a change with no code file, so a project with no test map reads `unverified` until `--with-full-tests`.
- `full` runs the checks of the pages and the `control-*` driver, not the declared test commands.
- A conclusion of `verified` can rest on no duty: a code change that hits only behaviors with `full` checks owes affected nothing. This follows the contract and is a known weak spot.
- SIGINT and SIGTERM mark the running and the remaining checks `cancelled` and still write the record. SIGKILL leaves the scratch folder to `bee verdict reclaim`.

## Boundaries

- `impact` and `upkeep` write nothing, also no timing line.
- A base is compared only where the pages are tracked by git. A project that ignores `.bee/verify/` gets no weakening check.
- A required item of `verify` at the base that is absent or different now is kept as a duty and raises `map_weakened`, like a base check.
- The scan sees text. A script whose path comes from a variable, an import of another module, and compiled code are not followed.
- `upkeep` reads the pages of the checkout, so an edit counts before its commit. `affected` and `full` plans read HEAD.
