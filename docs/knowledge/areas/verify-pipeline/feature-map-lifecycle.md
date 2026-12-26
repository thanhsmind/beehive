---
type: bee.area
title: "Verify Pipeline — the life cycle of the feature map: bee writes it from the approved work"
description: "Why bee writes the verify-app map itself and when it refuses a value: bee verify map, needs_decision, blocked, discovered, stale, feature map pending at a cap, a merge that aborts on a map file, feature_map.write off, upkeep record clean refused, blocked_pending."
timestamp: 2026-12-26
bee:
  id: verify-pipeline-feature-map-lifecycle
  lifecycle: active
  areas: [verify-pipeline]
  required_context: [areas/verify-pipeline/feature-map-plan.md]
  decisions: [auto-feature-map D1, auto-feature-map D2, auto-feature-map D3, auto-feature-map D4, auto-feature-map D5, auto-feature-map D8, auto-feature-map D9, auto-feature-map D10, auto-feature-map D11, auto-feature-map D12, auto-feature-map D13]
  sources: [docs/history/auto-feature-map/CONTEXT.md, docs/history/auto-feature-map/plan.md]
  authoritative_for: "verify-pipeline: the write path and the life cycle of the feature map"
  anchors: [packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/mod.rs, packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/apply.rs, packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/draft.rs, packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/edit.rs, packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/proposal.rs, packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/state.rs, packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/survey.rs, packages/bee-rs/crates/bee/src/verbs/verify/decided.rs, packages/bee-rs/crates/bee/src/verbs/cells/duties.rs, packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs, packages/bee-rs/crates/bee/src/verbs/cells/handlers_write.rs, packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs, packages/bee-rs/crates/bee/src/verbs/drivers/verify_brief.rs, packages/bee-rs/crates/bee/src/verbs/drivers/close.rs, packages/bee-rs/crates/bee/src/verbs/status_full/orient.rs, packages/bee-rs/crates/bee/src/verbs/worktree/map_merge.rs, packages/bee-rs/crates/bee/src/verbs/worktree/phases.rs, packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs, packages/bee-rs/crates/bee/src/onboard/plan.rs, packages/bee-rs/crates/bee/tests/feature_map_contract.rs]
---

# Verify Pipeline — the life cycle of the feature map

Read when: a cap prints `feature map: pending`, `bee verify map` reports `needs_decision`, `blocked` or `run_refused`, a behavior shows `discovered` or `stale`, a merge aborts on a map file, `bee upkeep record` refuses `clean`, or you add a caller of the map write path.

## The rule

Bee writes the feature map from the approved work. The person names only the product request. No person starts a skill or edits a page to keep the map current. The exact rules are the contract `verify-v34` in `docs/history/auto-feature-map/CONTEXT.md`.

## One write path

- `bee verify map` holds the write. Onboarding, dispatch, cap, orient, merge and close call the same functions (D1). The reason: a step that waits for an agent to start a skill does not run. The old offer to build a map by hand left the map empty.
- Without `--apply` the command only reads. It takes no lock and writes no log.
- With `--apply` and no `--cell` or `--proposal`, it repairs: it adds the missing index and `SKILL.md`, links each page and renders.
- The only source is `.bee/verify/verify-app/`, and the map block keeps its keys (D2). Then bee 2.140.0 can still read a page, and a team can go back. Rejected: new keys in the block, because bee 2.140.0 refuses a page with an unknown key.
- Bee changes only the bytes of the changed values. A page that bee cannot read is not touched (D8).
- A write holds a lock of the kernel, so the lock ends with the process and a killed write stops no later one. A failed write puts back each file of that run. Bee writes no file through a link.
- A map lock that cannot be taken, busy or in a project only for reading, is a failed write and not a refused command, because the caller still needs the actions that wait. Rejected: the bare `{error, kind: write_failed}`, which named none of them.
- A linked worktree does not render. The merge renders in main.

## The steps of the life

1. **Seed.** An install or upgrade adds the index and a scaffold `SKILL.md` when they are absent, and no page. The details are in `docs/knowledge/areas/onboarding/host-project-artifacts.md`.
2. **Plan.** `bee cells add` and `bee cells update` check the `map` of a cell, and `cells add` prints the map action. A planner sees the action before the gate.
3. **Dispatch.** Bee makes the draft again from the cell and lays it over the pages in memory. It writes nothing (D3). Then a dispatch that nobody runs leaves nothing, and a resume or a second agent gets the same duties. Rejected: dispatch writes the page, because an abandoned dispatch leaves files.
4. **Cap.** Bee writes the page and the index in the tree of the cell and commits only the files that it wrote (D4).
5. **Affected.** The planner reads the new page. Its rules are in `feature-map-plan.md`.
6. **Merge.** When each conflict is in the map, its rendered copies or `.bee/onboarding.json`, bee joins the pages by ID and field (D10). A conflict on one business field writes neither side and aborts the merge. An untracked map file in main that the branch also writes goes into the bookkeeping commit first, so the seed of an onboarding stops no merge.
7. **Close.** `bee close` reports the state of the behaviors of the feature. Open map work goes into the deferred queue as one `scribe` row for one feature. It does not block the close.

## Who sets which value

- Business values (`criteria`, `result`, `risk`, `e2e`, `expect`) come from an approved cell or a decision. Technical values can come from the report of a worker or a verifier (D5).
- A `--proposal` file without `--cell` is a report. A new behavior from it gets no `criteria`, `result`, `risk` or `e2e`, and the gap names the token that a decision must hold. Such a behavior shows `discovered`. A new check of a report keeps its `expect`; a change of a present `expect` needs a decision.
- A cell with the role `test` or `docs`, with no code file, or with `behavior_change: false` and no `map`, gives no draft. So `--cell` of such a cell adds nothing. A cleanup that got a draft added a second behavior with no check and turned a proven file `unverified`. Only the field of the cell counts: the cap writes `false` into the trace of a cell that left it out, so a rule on the trace would drop the draft of real feature work.
- A changed or removed business value without a covering decision is `needs_decision`: the page stays, and the result shows the two values and the token.
- A removed or weaker behavior keeps its duty. The rules are in `feature-map-plan.md`.

## The state of a behavior

Bee computes the state at each read from the page, the files and the run records, and stores none of it (D9). So a page changes only when its content changes. `verified` needs a passed affected or full record for the present content, so a check that passed only in `quick` does not give it.

Whether an expectation can give a pass is one rule, shared by the state and the judge (`can_give_pass`). The state once had its own looser rule: a check with only an exit code showed `verifiable`, affected then left it `unjudged: no_expectation`, and nothing had told the tester. A new check of that kind is written with a gap, not refused. A `static` check is the exception, because its exit code is its contract.

## At the cap

- The commit holds only files that bee wrote and that were clean before. A dirty file or a failed commit puts the bytes back, and `trace.map.pending` names the cause, because the map never refuses a cap. Read `pending` when a capped cell has no page.
- The write that caps a cell with a draft already stores `trace.map.pending: started`. A kill between that write and the page left a capped cell with no `trace.map`, and `affected` said `verified` with the criterion on no page. The page decides if the work is open, not the mark, so the repair command writes only the page. Each surface takes the open ones from `unproven_requests`, so only a covering decision closes a criterion that a page once held. Rejected: skip each criterion that a page once held, which hid a removal with no decision.
- The cap holds a kernel lock of its own around write and commit. Its name is not the map lock, which the write inside it takes again. With a store lock, a killed cap made the next one wait and left its map pending.
- With no git, or when the work of the cell is not committed, bee writes the files and leaves them beside that work.
- A report map that cannot be read is dropped alone and named in `pending`. Refused as a whole, one text in `expect` also lost the draft of the cell.
- After a write the line about proof plans on the working tree, not on HEAD: a page that was written and not committed is not in HEAD, and the line said `map_missing` beside it.
- The cap of a test cell names each behavior of the feature with no passed record. A leader can write its own short prompt, so the plan in the prompt does not always reach the tester; the cap output does.
- A cell with the role `test` does not write at its cap, because its result fits one commit. Its `map` goes to `pending`, and the tester applies it with `bee verify map --proposal <file> --apply`.
- The `decided` list of a cell with an approved execution gate becomes one decision for each token.
- The store reads each JSON number as a float, so a proposal with `"secs": 2` arrived as `2.0` and was `invalid_proposal: expected u64`. Bee makes whole numbers integers where it reads a proposal and where it digests an expectation, or two tokens would exist for one value.

## The write switch

`feature_map.write` in `.bee/config.json` is `auto` or `off` (D11). With `off` bee computes and shows the same actions and writes nothing, also at onboarding. The switch does not depend on `acceptance.mode`, and no write is not a proof. The key is in `docs/config-reference.md`.

## Upkeep

- Verify upkeep is due on open work: no pass yet for a behavior with a check, a map gap, a stale behavior or a failure in the newest full record. A new release tag alone is only information (D12). So a project that runs `full` and passes needs no skill to close it.
- A page with no `bee-map` block is `map_no_data` information and no open gap, so an upgrade forces no owner to edit an old page. `bee verify map` still lists it.
- `bee upkeep record --kind verify` separates a try from a success. It refuses `clean` while its scope has an open point. A run with a scope is no success of the whole project.
- After `blocked`, the kind is not due while the condition is the same. The condition also digests the content of the files that the open behaviors name, because the repair of a driver or of product code changes no map file. Files of other behaviors stay out, or each commit would make upkeep due again.

## Prompts

The prompts changed at their source, with one short text for each role (D13). No skill starts itself.

## Limits

- Bee sees a change that was made outside bee only when bee runs again.
- Bee and the agent are one system user. An agent can write a decision or edit a page by hand. The comparison with the base shows a weaker page.
- The draft takes the words of the cell. Bee cannot tell if they are the words of the owner; the gate does that.
- Bee cannot tell that a check does not show its criterion. The verifier finds that.
- `orient` computes the map beside the rest of its packet, because the map step alone took about 125 ms on this repository (14 pages), over the 100 ms of the contract when it ran in line.

## Pointers (implementation)

- Command, write switch and the entry of a cell draft: `packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/mod.rs` (`try_native`, `apply_for_cell`, `closing`, `overview`, `seed_for`).
- Lock, write, restore, render and moved files: `packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/apply.rs` (`hold`, `write`, `restore`, `moved`).
- Draft rules: `packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/draft.rs`.
- Merge of a proposal and the three-way page merge: `packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/edit.rs`.
- Proposal shape: `packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/proposal.rs`.
- State and baseline: `packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/state.rs`.
- Discovered areas: `packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/survey.rs`.
- Tokens of a decision: `packages/bee-rs/crates/bee/src/verbs/verify/decided.rs`.
- Cap: `cap_map` in `packages/bee-rs/crates/bee/src/verbs/cells/duties.rs`, called from `packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs`.
- `map_action` of `cells add`: `packages/bee-rs/crates/bee/src/verbs/cells/handlers_write.rs`.
- Dispatch: `packages/bee-rs/crates/bee/src/verbs/drivers/verify_brief.rs` and `packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs`.
- Orient: `packages/bee-rs/crates/bee/src/verbs/status_full/orient.rs`.
- Close: `close_feature_map` in `packages/bee-rs/crates/bee/src/verbs/drivers/close.rs`.
- Merge: `packages/bee-rs/crates/bee/src/verbs/worktree/map_merge.rs`, called from `packages/bee-rs/crates/bee/src/verbs/worktree/phases.rs`.
- Upkeep: `verify_state` and `record` in `packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs`.
- Seed item: `seed_feature_map_item` in `packages/bee-rs/crates/bee/src/onboard/plan.rs`.
- Cases: `packages/bee-rs/crates/bee/tests/feature_map_contract.rs`.
