# Remove the old tests — Context

**Feature slug:** remove-old-tests
**Date:** 2026-12-25
**Scope:** Deep (whole test tree of packages/bee-rs)
**Request (owner, verbatim):** "Tôi muốn xoá toàn bộ unit test và integration test đi". Recorded as decision 3c8f8828.
**Base:** branch `wt/behavior-acceptance`, commit `b37470f1d`. This branch lands only after that one.

## Feature Boundary

After this change the repository holds no unit test and no ordinary integration test. A core set of user journeys through the real `bee` program is the proof. The product acts the same.

## Locked Decisions

| ID | Decision | Rationale |
|----|----------|-----------|
| D1 | Remove each unit test: each `#[cfg(test)]` item in `crates/*/src`, each file that only such an item loads, and each test helper. | The order of the owner. |
| D2 | Remove each integration test in `crates/*/tests`, except the files of D3 and D4. | The order of the owner. |
| D3 | Contract tests stay: `verdict_protocol.rs`, `verdict_acceptance_contract.rs` and their fixtures. | PRD Beehive v2 sections 1 and 3.2 keep a contract test that meets the three conditions. |
| D4 | Static repository rules stay. They read text and structure of the repository and test no function: `agents_block_render_parity`, `agent_text_unhobbled`, `class_playbook_parity`, `instruction_laws`, `knowledge_ratchet`, `pointer_integrity`, `principle_index_parity`, `route_class_parity`, `rule_index_parity`, `skill_command_refs`, `skill_triggers`, `specs_fence`, `verb_doctrine_home`, `verification_contract_parity`, `test_impact_map`, `critical_signatures`, `manifest_boundary` of fleet, and the inline check of the comment baseline, which is the one inline test that stays. | PRD section 1 keeps architecture and safety rules. A rule whose subject is only a removed test goes with it. |
| D5 | Before the removal, core journeys through the real program exist and pass for the behaviors whose failure loses files, leaks a secret or lands bad work. Each one fails on a seeded fault. | PRD P0-04: important behavior with no replacement proof keeps its old check. |
| D6 | Product behavior does not change. Code that exists only for a removed test goes too; code that the product uses stays. | A removal must not hide a change. |
| D7 | No CI workflow file changes. `cargo test` stays in CI and runs what remains. One kept test file, `core_journeys.rs`, runs the core journeys, so CI runs them too. | The owner has not approved the CI switch. |
| D8 | The merge into main waits for the owner. The report lists each group of behavior that has no automatic check after the removal. | The removal cannot be judged from a green run, because the red ones are gone. |
| D9 | The removal is one commit of its own. `git revert` of that commit brings all old tests back. | PRD section 7, step 5. |
| D10 | The acceptance journeys in `.bee/verify/acceptance` leave the repository, in one commit of its own. No check runs them. The light core journeys stay. | Owner, 2026-12-25: "Tại sao lượng file quá nhiều tôi muốn bỏ lớp e2e dạng này vì nó sẽ không phù hợp khi develop". One run made 26,898 files and folders. The supervisor reads these words as the acceptance journeys and asks the owner about the core journeys. |

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/workflow-state/deep-verify.md | suspect | The `test_impact` map lives in the config, and a change of the map runs the full suite. |
| docs/knowledge/areas/verify-pipeline/overview.md | suspect | A map command that runs zero tests is red, so no removed test name may stay in the map. Each drive uses an empty global config folder. |
| docs/knowledge/areas/workflow-state/verdict-protocol.md | unverified | It describes the acceptance runner that stays as proof. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/main.rs` | The test helpers load behind a test flag. |
| `packages/bee-rs/crates/bee/src/verbs/report_context.rs` | One fixture is product data and stays. |
| `.github/workflows/ci.yml` | CI runs the whole cargo test set. |
| `scripts/release.sh` | A release runs the affected tests of the config map. |
