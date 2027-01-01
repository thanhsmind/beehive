---
artifact_contract: bee-plan/v2
mode: standard
---

# Plan: scoped-leader-context

## Summary

A new leader session starts with a short block: the guard facts, how to start, and where to look things up. Old debt, old handoffs and other features no longer show. A session that takes over a feature sees the handoff and the blockers of that feature. Bee stops asking for a merge that is already released, and says so when it cannot tell.

Mode: `standard` — 2 risk flags: public-contracts, covered-contract-change
Playbook: skills/bee-planning/playbooks/feature/feature.md
Why this is the least workflow that protects the work: two code cells change what is printed and no guard, and one independent tester compares the old and the new program.

## Requirements (from CONTEXT.md)

- D1 (`a372378f-a174-4cb0-bb22-68fae1be332b`): scoped session block.
- D2 (`05a9e0b4-6f0f-4513-9ed8-920012b2ad21`): one next-step resolver.
- D3 (`4c9bf0e1-2fbb-4fce-adb0-91237b4bea5b`): short dispatch door, old debt in upkeep.
- D4 (`b311620d-e6ea-4cf8-ba53-f746543ee61c`): comparison through the real hook.
- D5 (`7ddf6463-3e0d-4700-8dab-d80329b8a6ce`): the four gaps of the leader review.

## Load-bearing claims

Each label is `read`: the file was open at that line.

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | One function builds the session block | read | packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs:645 | `pub(crate) fn build_session_preamble_layered(` |
| 2 | The task layers are on by default | read | packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs:177 | `[PreambleLayer::Core, PreambleLayer::Project, PreambleLayer::Task];` |
| 3 | The prompt line prints the stored text with no check | read | packages/bee-rs/crates/bee/src/hooks/prompt_context.rs:1094 | `lines.push(format!("next: {}", jsjson::js_to_string(&next_action)));` |
| 4 | Status falls back to the same stored text | read | packages/bee-rs/crates/bee/src/verbs/status_full/build.rs:257 | `match state.get("next_action") {` |
| 5 | merge_ready is a stored fact that a reopened cell removes | read | packages/bee-rs/crates/bee/src/verbs/workflow_store/merge_ready.rs:212 | `record.remove(KEY).is_some()` |
| 6 | A route already has an owned test for a session | read | packages/bee-rs/crates/bee/src/principles.rs:245 | `pub(crate) fn route_is_session_owned(` |
| 7 | The worker boot returns before the preamble | read | packages/bee-rs/crates/bee/src/hooks/session_init.rs:108 | `if crate::hooks::thin_peer_boot(&root) {` |
| 8 | An info row does not make a kind due | read | packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs:591 | `self.present && !self.reasons.is_empty()` |

## Discovery

The facts of CONTEXT.md come from the audit of 2027-01-02 and from git: `git tag --contains 7b1c4a123 --list 'v*'` starts at v2.136.0. Skill and agent metadata: 50 skill files hold 13,574 description characters; the only text that repeats across more than three is the phrase that says when to use a skill, which finds the skill. The agent descriptions repeat `Only via bee dispatch prepare`, about 55 characters in six files; it stays, because it stops a pick by hand before the guard has to refuse it.

## Approach

Move the choice of what to print to one scope function and the choice of the next step to one resolver (D1, D2). Rejected: an edit of the stored state (the owner forbids it, and the next feature goes stale again); a switch by the words of the question (the hook does not see the question at session start); a smaller byte budget (it cuts by size and not by need).

architect skipped: both functions read present records and the repo has the pattern (`next_operation`).

Waves: slc-1; slc-2 uses its functions; slc-3; slc-4 reads the page of slc-3.

## Role assignments

```json
{
 "schema_version": "1.0",
 "runtime": "claude",
 "roster_sha256": "d4e696dbde7989d6388dacce3fd7057cb3a6935b46024b79698596a46f6f41d3",
 "stages": [
  {
   "stage": "implementation",
   "classification": "required",
   "role": "code",
   "reason": "slc-1 and slc-2 change the program."
  },
  {
   "stage": "no-read",
   "classification": "not-applicable",
   "role": "read",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "independent-test",
   "classification": "required",
   "role": "test",
   "reason": "slc-4 checks the feature with no shared context."
  },
  {
   "stage": "no-docs",
   "classification": "not-applicable",
   "role": "docs",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-deploy",
   "classification": "not-applicable",
   "role": "deploy",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-plan",
   "classification": "not-applicable",
   "role": "plan",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-extraction",
   "classification": "not-applicable",
   "role": "extraction",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-generation",
   "classification": "not-applicable",
   "role": "generation",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-review",
   "classification": "not-applicable",
   "role": "review",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-advisor",
   "classification": "not-applicable",
   "role": "advisor",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-supervisor",
   "classification": "not-applicable",
   "role": "supervisor",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-lane-1",
   "classification": "not-applicable",
   "role": "lane-1",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-lane-2",
   "classification": "not-applicable",
   "role": "lane-2",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-lane-3",
   "classification": "not-applicable",
   "role": "lane-3",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-facts-gaps",
   "classification": "not-applicable",
   "role": "hat-facts-gaps",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-risks",
   "classification": "not-applicable",
   "role": "hat-risks",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-value",
   "classification": "not-applicable",
   "role": "hat-value",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-alternatives",
   "classification": "not-applicable",
   "role": "hat-alternatives",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-user-impact",
   "classification": "not-applicable",
   "role": "hat-user-impact",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-design",
   "classification": "not-applicable",
   "role": "design",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "documentation",
   "classification": "required",
   "role": "writer",
   "reason": "slc-3 records the behavior."
  }
 ]
}
```

## Risk map

| Component | Risk | Reason | Lands in | Proof |
|---|---|---|---|---|
| A real blocker is hidden | MEDIUM | the one fact: a gate, a question, a parked cell and a handoff in scope are read apart from the next step | slc-1, slc-4 | a case with a blocker and a settled wait together |
| A wait is called settled by mistake | MEDIUM | the one fact: each capped cell holds its own commit, and git answers for each | slc-1, slc-4 | a case with one commit not in HEAD and one with no commit |
| A leader misses a rule | LOW | the doctrine line and every guard stay | slc-2 | the text of the block in the report |
| The worker boot changes | LOW | it returns before the preamble | slc-4 | sha256 before and after |

## Shape

| Phase | What changes | Why now | Demo | Unlocks |
|---|---|---|---|---|
| 1 | The resolver, the prompt line, orient, upkeep | the block needs it | `bee orient` on a released feature | phase 2 |
| 2 | The session block and the capsule | the goal of the owner | a new session | phase 3 |
| 3 | The page and the comparison | the record and the proof | the report | — |

One slice.

Repair round after the leader review (decision `7ddf6463-3e0d-4700-8dab-d80329b8a6ce`): slc-5.

## Cells — current slice (preview)

```json
[
 {
  "id": "slc-1",
  "feature": "scoped-leader-context",
  "title": "Answer the next step from one resolver and keep old debt out of the blockers",
  "lane": "standard",
  "role": "code",
  "deps": [],
  "decisions": [
   "05a9e0b4-6f0f-4513-9ed8-920012b2ad21",
   "4c9bf0e1-2fbb-4fce-adb0-91237b4bea5b"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/next_step.rs",
   "packages/bee-rs/crates/bee/src/verbs/mod.rs",
   "packages/bee-rs/crates/bee/src/hooks/prompt_context.rs",
   "packages/bee-rs/crates/bee/src/verbs/status_full/build.rs",
   "packages/bee-rs/crates/bee/src/verbs/status_full/orient.rs",
   "packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs"
  ],
  "read_first": [
   "docs/history/scoped-leader-context/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/hooks/prompt_context.rs",
   "packages/bee-rs/crates/bee/src/verbs/status_full/orient.rs",
   "packages/bee-rs/crates/bee/src/verbs/status_full/build.rs",
   "packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_preamble/state.rs",
   "packages/bee-rs/crates/bee/src/principles.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Implement contract:next-step and contract:debt-tracking of CONTEXT.md exactly. (1) New module verbs/next_step.rs with two pure-read functions: task_scope (contract:session-scope: which record is this session's task, or none; reuse hooks::session_preamble::resolve_pipeline, active_record logic, verbs::state_group::session_binding and principles::route_is_session_owned, never a second notion of binding) and resolve (text, source, standing current|settled|unverified, reason, check). Reuse list_cells_including_archive, find_unmerged_granted_worktree_for_feature and verbs::worktree::run_git. Validate each commit as 7 to 40 hex characters before it goes to git. Run git only when the record has merge_ready and the cells qualify, so an ordinary prompt starts no git process. (2) hooks/prompt_context.rs build_prompt_reminder: use both functions; no task gives the one line of rule 6; the hash must cover the printed text, so a changed standing prints again; the `run:` line of next_operation stays only for a session with a task. The StateRecord struct drops merge_ready, so read the raw record through the preamble readers. Keep the plan/execute split and the supervisor arm. (3) verbs/status_full/build.rs recommended_next and orient.rs next.action and the handoff blocker: take the answer from resolve. A handoff in scope still gives the WAIT text. For a session with no task the text also says that a new request starts its own task and that the handoff is for a takeover of that feature. A handoff of another feature is not a blocker and not next.command. Add `next.standing`, `next.source` and `next.check` to the orient packet; keep every present key. (4) orient.rs: work.upkeep as the contract says, one short text line. (5) upkeep_group.rs: the info rows. Put unit tests for resolve, scope and the info rows beside the code only for the rows of the two contract tables; small temp git repos, no large data.",
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- next_step upkeep prompt_context",
  "must_haves": {
   "why": "Five surfaces each gave their own next step, and one of them asked for a merge that was released.",
   "truths": [
    "A merge wait whose commits are all in HEAD is printed as settled and its stored text is not printed on the prompt line",
    "A gate, a question, a parked cell or a handoff in scope still shows when the merge wait is settled",
    "No git, a git failure or a cell with no commit never gives settled",
    "A session with no task gets no next action of another feature on its prompt line",
    "bee upkeep due shows the debt counts as info and its due answer and exit code do not change for them"
   ],
   "out_of_scope": [
    "The session preamble and the compact capsule (slc-2)"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "No change to a guard decision, a gate or a right",
    "Never run the full suite",
    "No merge, push or release"
   ]
  },
  "behavior_change": true
 },
 {
  "id": "slc-2",
  "feature": "scoped-leader-context",
  "title": "Scope the session block and the compact capsule to the task of the session",
  "lane": "standard",
  "role": "code",
  "deps": [
   "slc-1"
  ],
  "decisions": [
   "a372378f-a174-4cb0-bb22-68fae1be332b",
   "05a9e0b4-6f0f-4513-9ed8-920012b2ad21",
   "4c9bf0e1-2fbb-4fce-adb0-91237b4bea5b"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_preamble/render.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_preamble/store.rs",
   "packages/bee-rs/crates/bee/src/hooks/compaction.rs",
   "packages/bee-rs/crates/bee/src/hooks/model_guard.rs",
   "packages/bee-rs/crates/bee/src/verbs/next_step.rs",
   "packages/bee-rs/crates/bee/src/verbs/status_full/orient.rs",
   "packages/bee-rs/crates/bee/src/hooks/prompt_context.rs"
  ],
  "read_first": [
   "docs/history/scoped-leader-context/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_preamble/render.rs",
   "packages/bee-rs/crates/bee/src/hooks/compaction.rs",
   "packages/bee-rs/crates/bee/src/hooks/model_guard.rs",
   "packages/bee-rs/crates/bee/src/verbs/next_step.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Implement contract:session-scope of CONTEXT.md exactly, with task_scope and resolve of verbs/next_step.rs. (1) budget.rs build_session_preamble_layered: the rows of the table. The project-wide blocks move behind a new PreambleLayer named backlog, absent from DEFAULT; do not run their scans when the layer is off (global_scribing_debt, fix_at::debt, policy::ladder, promote proposals, discovery, patterns, decisions, freshness), because the scan costs time at each start. With a task, print the next step of resolve in one line when it has text. Scribing debt and ceiling scarcity are for the feature of the session: scribing_debt and ceiling_scarcity_warning read the default record now, so give them the feature. Write the doctrine line, the pointer line and the trailer so that the block says each thing one time. The pointer line names real commands only; run each one. (2) gates_line: a turn-end wait is not printed (crate::verbs::workflow_store::WAITING_ON_KIND_TURN_END); gate and question waits stay. (3) The handoff block: full only for the same feature; planned-next stays as it is, adopted or refused, with its reason. (4) compaction.rs: the same handoff rule, the same turn-end rule, and the next action from resolve. (5) model_guard.rs dispatch_door_lines: the command with the words that it is the one door and to run exactly what it returns, then one line with all role names in order; drop the model per role and the sentence the guard already enforces. A session with no task prints the command line only. Do not change a guard verdict, the thin peer boot, the supervisor preamble or a worker prompt. Edit an existing test only where this contract changes its assertion, and name it. Show in your report the block of the real repo for no task: printf a payload with no session_id into the built program `hook session-init` with cwd at the main checkout (a payload without session_id writes no session record). (6) Two repairs from the leader review of slc-1, each with a unit test. verbs/next_step.rs unbound_record: a session with no id must not take the lane of the one live session, and a session with an id must read only its own record; session_binding(None) adopts, so do not use it there. NextStep gets a field stored: the stored text whenever the printed text is settled or unverified; verbs/status_full/orient.rs puts it in the packet as next.stored (null else), so that a query can still read what was withheld. (7) A broken lane binding (resolve_pipeline not ok) is not `no task`: the session block and the prompt line say that the binding is broken and name the lane, as bee orient does.",
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- session_preamble compaction model_guard session_init",
  "must_haves": {
   "why": "The block is in every leader session, and most of it served no task of that session.",
   "truths": [
    "A session with no task prints none of the debt, backlog, pattern, decision, map and pause-handoff blocks, and one pointer line names how to get them",
    "A session with a task prints the handoff, the wait and the scribing debt of that feature",
    "The bypass banner, the standard commands, the dispatch command and planned-next adoption print as before",
    "With layer backlog on, the project-wide blocks come back",
    "The thin peer boot bytes do not change"
   ],
   "out_of_scope": [
    "Skill and agent descriptions",
    "Worker prompts"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "No change to a guard decision, a gate or a right",
    "Never run the full suite",
    "No merge, push or release"
   ]
  },
  "behavior_change": true
 },
 {
  "feature": "scoped-leader-context",
  "lane": "standard",
  "role": "code",
  "affects_skills": [],
  "affects_specs": [],
  "id": "slc-5",
  "title": "Close the four gaps the leader review found in the session block",
  "deps": [
   "slc-2"
  ],
  "decisions": [
   "7ddf6463-3e0d-4700-8dab-d80329b8a6ce"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/handoff_ledger.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_init.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs",
   "packages/bee-rs/crates/bee/src/verbs/report_context.rs",
   "packages/bee-rs/crates/bee/src/verbs/status_full/orient.rs"
  ],
  "read_first": [
   "docs/history/scoped-leader-context/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/handoff_ledger.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_init.rs",
   "packages/bee-rs/crates/bee/src/verbs/next_step.rs"
  ],
  "action": "(1) verbs/handoff_ledger.rs branch_merged: a branch that no longer exists gives None, and an expectation branch-merged then shows as unmet for ever. When the branch is gone, search the first-parent merges of main for the subject that bee worktree merge writes, `(branch <b>) via bee worktree merge` (fixed string, whole branch name inside the parentheses); a hit gives Some(true), no hit stays None. Real case to check read-only: wt/own-project-handoff is gone and c2202df32 merged it. Write no ledger row. (2) hooks/session_init.rs handoff_check_lines: with a task (verbs::next_step::task_scope with the session id) print the full line only for rows of that feature; the other unmet rows, and every unmet row in a session with no task, fold into one line with their count and where the rows are (.bee/handoffs/). No unmet row, no line. (3) budget.rs: with a task, one line `- Next: <text>` from next_step::resolve only when its standing is settled or unverified, with the check command when there is one. The prompt line prints the current text on each prompt, so do not repeat it here. (4) verbs/report_context.rs preamble_report_with: the full text is the last render, not renders[3]; the layered text stays the default layers. (5) verbs/status_full/orient.rs: route ownership for principles must not adopt the one live session; use verbs::next_step::task_scope or session_scope. Unit tests only for (1) and (2), small temp git repo. At the end run the built program with a payload without session_id on the main checkout with WAGGLEDANCE_ROLE=leader and show that the two handoff_check lines are gone.",
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- handoff_ledger session_init session_preamble next_step",
  "must_haves": {
   "why": "A handed-out branch that was merged and deleted was called unmet in each new session.",
   "truths": [
    "A merged and deleted branch counts as merged when main holds its bee merge commit",
    "A gone branch with no such commit still shows as unmet",
    "A session with no task prints at most one handoff check line"
   ],
   "out_of_scope": [
    "Ledger rows"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "No change to a guard decision, a gate or a right",
    "Never run the full suite",
    "No merge, push or release"
   ]
  },
  "behavior_change": true
 },
 {
  "id": "slc-3",
  "feature": "scoped-leader-context",
  "title": "Record the scoped session block and the next-step resolver in the knowledge bundle",
  "lane": "standard",
  "role": "writer",
  "deps": [
   "slc-2",
   "slc-5"
  ],
  "decisions": [
   "a372378f-a174-4cb0-bb22-68fae1be332b",
   "05a9e0b4-6f0f-4513-9ed8-920012b2ad21",
   "4c9bf0e1-2fbb-4fce-adb0-91237b4bea5b"
  ],
  "files": [
   "docs/knowledge/areas/hook-runtime/token-economy-of-injected-context.md",
   "docs/knowledge/areas/hook-runtime/scoped-session-context-and-the-next-step.md",
   "docs/knowledge/index.md",
   "docs/knowledge/areas/index.md",
   "docs/history/scoped-leader-context/delivery.md"
  ],
  "read_first": [
   "docs/history/scoped-leader-context/CONTEXT.md",
   "docs/knowledge/areas/hook-runtime/token-economy-of-injected-context.md",
   "packages/bee-rs/crates/bee/src/verbs/next_step.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Write one concept page for the hook-runtime area: when a session has a task, what each kind of session gets, the layer backlog, the next-step standings with their conditions and limits, and where old debt is tracked. Correct each sentence of token-economy-of-injected-context.md that this feature made false (blocks, drop order, dispatch door, orient blocker); do not restate the new page there. Add the page to the index as its neighbours are listed. Write delivery.md: each concept changed and why, one line each. Cite code by path and symbol of this checkout. Write in Simplified Technical English.",
  "verify": ".bee/bin/bee knowledge check",
  "must_haves": {
   "why": "Behavior that is not in the bundle is lost at the next session.",
   "truths": [
    "The page names the layer, the standings and the limits",
    "Each cited symbol exists in the code"
   ],
   "out_of_scope": [
    "Other knowledge pages"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "No change to a guard decision, a gate or a right",
    "Never run the full suite",
    "No merge, push or release"
   ]
  },
  "behavior_change": false
 },
 {
  "id": "slc-4",
  "feature": "scoped-leader-context",
  "title": "Compare the old and the new program on the same fixtures through the real hook",
  "lane": "standard",
  "role": "test",
  "deps": [
   "slc-1",
   "slc-2",
   "slc-3",
   "slc-5"
  ],
  "decisions": [
   "a372378f-a174-4cb0-bb22-68fae1be332b",
   "05a9e0b4-6f0f-4513-9ed8-920012b2ad21",
   "4c9bf0e1-2fbb-4fce-adb0-91237b4bea5b",
   "b311620d-e6ea-4cf8-ba53-f746543ee61c"
  ],
  "files": [
   "docs/history/scoped-leader-context/reports/slc-4.md",
   "docs/history/scoped-leader-context/reports/compare.py",
   "packages/bee-rs/crates/bee/tests/scoped_session_context.rs"
  ],
  "read_first": [
   "docs/history/scoped-leader-context/CONTEXT.md",
   "docs/history/scoped-leader-context/plan.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "You did not write the code. Write your cases from CONTEXT.md and the Test matrix of plan.md before you read the implementation. Old program: /srv/ai-workspaces/goglbe/beehive/.bee/bin/bee (release 2.146.0; check `version`). New program: build this checkout one time. Write compare.py (standard library only): it makes one small git repo per case in a temp folder, with a few cells, lanes, one tag and one or two rows for each debt block, and runs both programs on byte-equal copies of that fixture, with a real JSON payload on stdin of `hook session-init` and `hook prompt-context`. Clear CLAUDE_CODE_SESSION_ID, BEE_SESSION_ID, PASEO_* in the child environment and set WAGGLEDANCE_ROLE=leader (without it the hook prints a supervisor board and not the leader block). Cases: the six of the Test matrix. For each, give bytes and characters per block (split at the blank line and the heading), before and after, and the full text in the report for the two smallest cases. For the worker case set BEE_HERDING_WORKER=1 and compare the bytes with sha256. Also run both on the real main checkout with a payload that has NO session_id (this writes no session record) and give the bytes per block; check that git status of main is the same before and after. Measure wall time of each hook as the median of 5 runs, no load test. Keep measured numbers and estimates in separate tables. Then one contract test file that runs the built program on tiny fixtures for the truths that no existing test holds: settled, no evidence, real blocker stays, no task hides, task shows, worker bytes. No size limit, quota or timing assertion in a test. Name each sentence of the new concept page that is not true, and each place where the code and a contract table differ. Run the named existing tests, then `bee test --affected --base main` of the built program one time and paste the result. The old program lets a session with no id adopt the lane of the one live session; check that a new session with its own id and no lane never prints another session's task, with one other live bound session in the fixture.",
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test scoped_session_context",
  "must_haves": {
   "why": "The writer of the code must not be the one who says it works.",
   "truths": [
    "The report holds bytes per block before and after for each case",
    "The worker boot has the same sha256 before and after",
    "Each truth of slc-1 and slc-2 has a run with its output",
    "Measured numbers and estimates are in separate tables"
   ],
   "out_of_scope": [
    "A repair of the code"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "No change to a guard decision, a gate or a right",
    "Never run the full suite",
    "No merge, push or release"
   ]
  },
  "behavior_change": false
 }
]
```

## Test matrix

| Case | Input | Pass when |
|---|---|---|
| SHA question | no task, debt of each kind, a pause handoff of feature A, prompt `which SHA is released?` | the block has no debt, pattern, decision or handoff body; the prompt line has no next action of A |
| New session, no task | the same fixture with a live `question` wait on A | the wait is printed with the name A |
| Takeover with a blocker | session bound to A, pause handoff of A, a parked cell, scribing debt of A, debt of B | handoff and debt of A printed, B not; `bee orient` lists the parked cell |
| Release contradiction | bound to A, `merge_ready`, all commits in tag v1.0.0, stored text `owner decides merge` | the text says v1.0.0 and settled, and the stored text is not on the prompt line |
| No proof | as above with one cell with no commit and the branch gone | marked as needing a check, never settled |
| Worker | BEE_HERDING_WORKER=1 | same sha256 before and after |

## Open Questions

(none)

## Out of scope

Skill and agent descriptions, worker prompts, the waggledance part of PRD v4.1, a change of config, merge, push and release.
