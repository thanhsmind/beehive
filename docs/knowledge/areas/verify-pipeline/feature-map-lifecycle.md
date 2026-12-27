---
type: bee.area
title: "Verify Pipeline — the life cycle of the feature map: bee writes it from the approved work"
description: "Why bee writes the verify-app map itself and when it refuses a value: bee verify map, needs_decision, blocked, discovered, stale, feature map pending at a cap, a merge that aborts on a map file, feature_map.write off, upkeep record clean refused, blocked_pending."
timestamp: 2026-12-27
bee:
  id: verify-pipeline-feature-map-lifecycle
  lifecycle: active
  areas: [verify-pipeline]
  required_context: [areas/verify-pipeline/feature-map-plan.md]
  decisions: [auto-feature-map D1, auto-feature-map D2, auto-feature-map D3, auto-feature-map D4, auto-feature-map D5, auto-feature-map D8, auto-feature-map D9, auto-feature-map D10, auto-feature-map D11, auto-feature-map D12, auto-feature-map D13, auto-feature-map D15]
  sources: [docs/history/auto-feature-map/CONTEXT.md, docs/history/auto-feature-map/plan.md]
  authoritative_for: "verify-pipeline: the write path and the life cycle of the feature map"
  anchors: [packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/mod.rs, packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/apply.rs, packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/draft.rs, packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/edit.rs, packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/proposal.rs, packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/state.rs, packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/survey.rs, packages/bee-rs/crates/bee/src/verbs/verify/decided.rs, packages/bee-rs/crates/bee/src/verbs/cells/duties.rs, packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs, packages/bee-rs/crates/bee/src/verbs/cells/handlers_write.rs, packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs, packages/bee-rs/crates/bee/src/verbs/drivers/verify_brief.rs, packages/bee-rs/crates/bee/src/verbs/drivers/close.rs, packages/bee-rs/crates/bee/src/verbs/status_full/orient.rs, packages/bee-rs/crates/bee/src/verbs/worktree/map_merge.rs, packages/bee-rs/crates/bee/src/verbs/worktree/phases.rs, packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs, packages/bee-rs/crates/bee/src/onboard/plan.rs, packages/bee-rs/crates/bee/src/onboard/apply.rs, packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/swap.rs, packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/symbols.rs, packages/bee-rs/crates/bee/src/verbs/verify/map.rs, packages/bee-rs/crates/bee/tests/feature_map_contract.rs]
---

# Verify Pipeline — the life cycle of the feature map

Read when: a cap prints `feature map: pending`, `bee verify map` reports `needs_decision`, `blocked` or `run_refused`, a behavior shows `discovered` or `stale`, a merge aborts on a map file, a symbol of `entry_points` is not written or a plan shows `entry_unresolved`, a write says `held open by another program` or `changed during the write`, a merge refuses `WORKTREE_MERGE_OUTPUT_UNWRITABLE`, `bee upkeep record` refuses `clean`, or you add a caller of the map write path.

## The rule

Bee writes the feature map from the approved work. The person names only the product request. No person starts a skill or edits a page to keep the map current. The exact rules are the contract `verify-v34` in `docs/history/auto-feature-map/CONTEXT.md`.

## One write path

- `bee verify map` holds the write. Onboarding, dispatch, cap, orient, merge and close call the same functions (D1). The reason: a step that waits for an agent to start a skill does not run. The old offer to build a map by hand left the map empty.
- Without `--apply` the command only reads. It takes no lock and writes no log.
- With `--apply` and no `--cell` or `--proposal`, it repairs: it adds the missing index and `SKILL.md`, links each page, renders, and follows a file or a declaration that moved.
- The only source is `.bee/verify/verify-app/`, and the map block keeps its keys (D2), with one exception, `entry_points` (D15). bee 2.140.0 refuses a page with an unknown key, so it can read a page without `entry_points` and no page that has the key. A team can go back to 2.140.0 only while its pages have no `entry_points`. Rejected for each other new value: a new key in the block, for the same reason.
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
6. **Merge.** When each conflict is in the map, its rendered copies or `.bee/onboarding.json`, bee joins the pages by ID and field (D10). A conflict on one business field writes neither side and aborts the merge. An untracked map file in main that the branch also writes goes into the bookkeeping commit first, so the seed of an onboarding stops no merge. The merge writes through the same exchange, only over text that git or bee wrote, and stages the text that it made, not the working file, so a line that a person saved stays in the file and out of the commit. A page with an edit that bee did not write stops the merge.
7. **Close.** `bee close` reports the state of the behaviors of the feature. Open map work goes into the deferred queue as one `scribe` row for one feature. It does not block the close.

## Entry points of a behavior

A behavior can name where it starts: `entry_points`, at most 8 items, each a `file` and an optional `symbol` (D15). The symbol is the full name of a declaration in its scope, with `.`, `::` or `/` between the parts. A line number is not stored.

- **What bee checks.** The file is one path with no glob and no `#`, and it stays inside the project: bee checks that before it opens the file. A path that leads out refuses a proposal as `invalid_proposal`. In a page that has it already it is the open gap `entry_unresolved`.
- **A symbol never makes a check smaller.** The whole file of an entry is a path of its behavior, so each change in the file plans the checks. When bee is not sure, the whole file counts.
- **A symbol that is not found.** Bee writes a symbol only when the file has exactly one declaration with that full name. With none, with two, or with a file that it cannot read (another language, above 1 MiB, brackets that do not balance, a declaration inside a macro), it writes the item without the symbol and the result names why, with the candidates. When the behavior already has a symbol in that file, the new item is `needs_review` and bee does not add it, so a guess never stands beside a name that somebody gave. Only that item waits: the other values of the same proposal are written.
- **A declaration that moves.** Bee follows it only with one proof: the renamed file holds the name exactly once, or exactly one new declaration has the same body. An entry with no symbol follows the rename of its file. Without a proof the entry stays, the gap `entry_unresolved` names the candidates, and the checks of the file run.
- **The draft.** When a cap adds a behavior and nobody gave an entry, bee adds at most 3 changed code files, each with a symbol only when all changed lines of the file are inside one declaration. So a page that a cap writes can be unreadable for bee 2.140.0.
- **No language server.** The scanner is part of bee and starts no program. It reads TypeScript, JavaScript, Python and Rust.
- **The hint to keep a present id.** `bee cells update` refuses a claimed cell, and `dispatch prepare` reads only a claimed one, so for a claimed cell the hint names unclaim, update, claim and prepare. Rejected: print only the update, because in a live run the leader followed it and was refused. Also rejected: let `cells update` take a claimed cell, because a running worker would then hold an old plan.
- `verify::entry_points(root, feature, behavior)` gives the entries of one behavior to another verb. No code in this tree calls it.

## How a map file is written

Why not a plain rename: a line that a person saves after bee compared the file, or through a handle that the program of the person opened before, is then lost with no sign.

- Bee puts the new text in a file in `.bee/tmp`, exchanges it with the map file in one step, and keeps the old file. Where the system gives a write lease, bee reads the old file under it, and gets the lease only when no other program has the file open.
- The old file still holds the text that bee expected: bee removes it. It holds other text: bee puts the old file back, or merges the two texts by line, and then plans the write again. Bee tries a write at most 3 times, and only while the new plan asks for the same actions; then it fails with `changed during the write`.
- Bee waits 2 seconds for a program that holds the file open. Then it writes nothing and names the file. When it already exchanged the files and cannot go back, the text of the person stays in `.bee/tmp`, the error names it, and the next `bee verify map --apply` merges it in.
- Before the exchange bee writes a record beside the file in `.bee/tmp` (`map-*.swap`) with the old and the new text. A killed process leaves it. The next map write, onboard render or merge completes it: text that a person added to the old file goes into the map file.
- A system with no exchange gets a plain rename, and a system with no lease gets a read without it. Both add a line to `limits`: a line that a program writes to the old file after bee looked at it is lost.
- A rendered copy goes through the same exchange, over exactly the text that the render judged. A copy that changed since then is left and reported as an edit that bee did not write.

## A killed cap and a stopped merge

- A killed cap: see `trace.map.pending: started` under "At the cap". `bee verify map --cell <id> --apply` writes the page.
- `git merge` writes its output to files in the git folder, not to pipes. With pipes, a killed bee ended git by `SIGPIPE` before `MERGE_HEAD`, and product files stayed dirty with no way out. When bee cannot make those files or its record of the merge, it starts no merge and refuses with `WORKTREE_MERGE_OUTPUT_UNWRITABLE`, so the cause does not read as a textual conflict.
- A merge in progress in main that bee cannot prove dead is refused, and bee does not abort it, because it can hold work of a person. It first copies each map file of that merge with text that bee did not write into `.bee/tmp`.
- That refusal, and a refusal for dirt in map files only, name the way out: `git merge --abort` when a merge is in progress, `bee verify map --apply`, a commit of the map files that stay changed, then the same merge.
- A merge that was killed before its commit can be undone by the next merge, with no command of a person. The proofs that it needs are in `docs/knowledge/areas/worktree-parallelism/returning-and-the-merge-gate.md`.
- A dead merge request does not block the queue: the process that holds the kernel lock beside the record owns it, and a record of an older bee leaves after one hour. The same concept holds the rule and the rejected ways.

## Who sets which value

- A row of the decision log is a note and no approval (snav-21, contract:trusted-target point 2). An agent can write one, and the cap writes one by itself, so a row that closed a gap let an agent end a duty of main. The planner and the open requests get no confirmed token until a channel exists that an agent cannot write. The row still lets bee write the changed page, because the page proves nothing while the duty of main stays. Only a base that already holds a behavior as `deprecated:` ends it, and a criterion of a capped cell is no longer asked for once the default branch held it and dropped it (`feature-map-plan.md`). Rejected: a switch or a config key for the old rule. Consequence: with `enforce` the merge door of bee takes no weaker map until a channel exists, and after main itself holds the change nothing is open for a weaker map.
- An end mark `deprecated:` that only the candidate has is a weaker map of its own: `map_weakened` stays open and the base checks stay planned, also when the page is the only changed file, until the base holds the mark. It failed before on a branch that added only that criterion line: nothing was gone, so the build was `verified`, main took the mark and the next change that broke the behavior planned no check.
- Business values (`criteria`, `result`, `risk`, `e2e`, `expect`) come from an approved cell or a decision. Technical values can come from the report of a worker or a verifier (D5).
- A `--proposal` file without `--cell` is a report. A new behavior from it gets no `criteria`, `result`, `risk` or `e2e`, and the gap names the token that a logged note must hold before bee writes the page. Such a behavior shows `discovered`. A new check of a report keeps its `expect`; a change of a present `expect` is written only after such a note.
- A cell with the role `test` or `docs`, with no code file, or with `behavior_change: false` and no `map`, gives no draft. So `--cell` of such a cell adds nothing. A cleanup that got a draft added a second behavior with no check and turned a proven file `unverified`. Only the field of the cell counts: the cap writes `false` into the trace of a cell that left it out, so a rule on the trace would drop the draft of real feature work.
- A changed or removed business value without a covering decision is `needs_decision`: the page stays, and the result shows the two values and the token.
- A removed or weaker behavior keeps its duty. The rules are in `feature-map-plan.md`.

## The state of a behavior

Bee computes the state at each read from the page, the files and the run records, and stores none of it (D9). So a page changes only when its content changes. `verified` needs a passed affected or full record for the present content, so a check that passed only in `quick` does not give it.

Whether an expectation can give a pass is one rule, shared by the state and the judge (`can_give_pass`). The state once had its own looser rule: a check with only an exit code showed `verifiable`, affected then left it `unjudged: no_expectation`, and nothing had told the tester. A new check of that kind is written with a gap, not refused. A `static` check is the exception, because its exit code is its contract.

## At the cap

- The commit holds only files that bee wrote and that were clean before. A dirty file or a failed commit puts the bytes back, and `trace.map.pending` names the cause, because the map never refuses a cap. Read `pending` when a capped cell has no page.
- The write that caps a cell with a draft already stores `trace.map.pending: started`. A kill between that write and the page left a capped cell with no `trace.map`, and `affected` said `verified` with the criterion on no page. The page decides if the work is open, not the mark, so the repair command writes only the page. Each surface takes the open ones from `unproven_requests`, so a criterion that a page once held closes only when the page holds it again, or when the base already holds its behavior as `deprecated:`. Rejected: skip each criterion that a page once held, which hid a removal with no decision.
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

- Bee looks at the newest 5000 commits only, so a read does not get slower with the age of the project. A page or a record that is older has no baseline, `limit` says so, and its behaviors are not called unchanged.
- Before bee calls a rendered copy an edit of the owner, it looks at the newest 50 committed versions of its source. An older copy, or one that git stored through a filter, stays and is named. A shallow clone and a source that git does not track get no look.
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
- Stopped merge: `way_out` and `save_edits` in `map_merge.rs`; `merge_log`, `refuse_merge_output` and the `MERGE_HEAD` refusal in `phases.rs`; the undo of a dead merge in `packages/bee-rs/crates/bee/src/verbs/worktree/dead_merge.rs` (`recover`).
- Merge queue: `owner_of`, `abandon_dead_requests` and `UNOWNED_RECORD_ABANDONED_AFTER_MS` in `packages/bee-rs/crates/bee/src/integration_queue.rs`.
- Exchange, lease, wait, record and line merge: `packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/swap.rs` (`put`, `settle`, `give_up`, `HELD_WAIT`, `recover`, `merge`, `over_the_top`); the retry in `write` of `packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/apply.rs`.
- Rendered copies: `apply_copy_verify_skill` in `packages/bee-rs/crates/bee/src/onboard/apply.rs`.
- Old rendered copies: `committed_versions` and `COMMITTED_VERSIONS` in `packages/bee-rs/crates/bee/src/onboard/plan.rs`.
- History bound: `WINDOW` in `packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/state.rs`.
- Entry points: the shape in `entry_shape` and `Block::touched_by` of `packages/bee-rs/crates/bee/src/verbs/verify/map.rs` (`RawBehavior` refuses an unknown key); the scanner, `one` and `follow` in `packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/symbols.rs`; the write in `entries` of `packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/edit.rs`; the draft in `draft_entries` of `packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/draft.rs`; the repair in `follow_entries` of `packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/apply.rs`; `verify::entry_points` in `packages/bee-rs/crates/bee/src/verbs/verify/mod.rs`.
- Upkeep: `verify_state` and `record` in `packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs`.
- Seed item: `seed_feature_map_item` in `packages/bee-rs/crates/bee/src/onboard/plan.rs`.
- Cases: `packages/bee-rs/crates/bee/tests/feature_map_contract.rs`.
