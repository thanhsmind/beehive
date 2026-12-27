# bee as light as pstack: context

Feature: `lean-like-pstack`. Branch: `wt/lean-like-pstack`. Base: `d35992183`. Request: sup-20261227-2fac.

## Request

Owner, 2026-12-27, verbatim: «Tôi chỉ muốn gọn gàng như bộ pstack không nặng nề như hiện tại thế mới dùng beehive tăng tốc hệ thống đuọc». Mail 001 named four parts to remove, what stays and what users lose. The owner answered «A»: all four parts go.

## Decisions

- **D1 `bee verify` goes.** The command group, the map as machine data (`json bee-map`), the automatic writing of the map at onboard, dispatch, cap and merge, the duty of a check for each behavior, the plan and the proof records, and the upkeep kind `verify` go.
- **D2 `bee verdict` goes.** The command group, the locked criteria and plans, the runner, the trusted base and the acceptance mode of the merge door go.
- **D3 `bee nav` goes.** The command group, its hook, its session text, its config, its installer step and its tests go. No release holds it.
- **D4 The tests of these parts and each order to run them go.** No new test, limit or check layer comes in, and no unit test or core journey comes back.
- **D5 The feature map stays as prose.** The pages of `.bee/verify/verify-app/features/` and the control script stay. An agent reads a page and drives the product when it needs to see the behavior. One drive uses one throwaway repo.
- **D6 Everything else stays.** `bee test --affected` and its record at the merge door, CI, `bee deep-verify`, the semantic judge of a cell, the guards and the acceptance of the owner keep their behavior. A fix that main got since 2.140.0 and that protects a file, a merge queue or a lock stays when it is not a part of the removed features.
- **D7 Old data does not break.** A host config with `acceptance`, `verify`, `feature_map` or `code_nav`, a cell with `map`, and a page with a `json bee-map` block still load; bee ignores these keys and never edits a page of a host for them.
- **D8 Waggledance first.** Waggledance reads the verdict. No release of bee holds this change before the owner settles the change of Waggledance. Its leader answered in run-7a16a9d79871c8cf: the commit 456e6f3 on feat/runs-without-a-verdict is ready for review and not merged. It needs the kind `unknown_command` for a removed command and the cell field `trace.tests`. The joint release v3.4/v3.5 ends on the bee side.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/verify-pipeline/overview.md | suspect | The page that names the test record of the merge door, which stays. |

### Code

| Path | What it settles |
|------|-----------------|
| packages/bee-rs/crates/bee/src/verbs/worktree/acceptance_door.rs | The acceptance door wraps the older doors and can go without them. |
| packages/bee-rs/crates/bee/src/verbs/worktree/full_suite.rs | The merge door reads only the record of bee test. |
