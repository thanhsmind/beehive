---
type: bee.area
title: "Hook Runtime — the session context scoped to the task, and the one next step"
description: "When a session has a task, what a session with a task and a session with no task get, the preamble layer backlog, the next-step standings current, settled and unverified, the merge wait that git proves over, the 'needs a check' text, the gone merged branch and the handoff_check line, and where old project debt is tracked now."
timestamp: 2027-01-02
bee:
  id: hook-runtime-scoped-session-context-and-the-next-step
  lifecycle: active
  areas: [hook-runtime]
  required_context: [areas/hook-runtime/overview.md]
  decisions: ["a372378f-a174-4cb0-bb22-68fae1be332b (scoped-leader-context D1: the session preamble is scoped to the task)", "05a9e0b4-6f0f-4513-9ed8-920012b2ad21 (scoped-leader-context D2: one resolver answers the next step)", "4c9bf0e1-2fbb-4fce-adb0-91237b4bea5b (scoped-leader-context D3: short dispatch door, old debt in upkeep)", "7ddf6463-3e0d-4700-8dab-d80329b8a6ce (scoped-leader-context D5: gone merged branch, handoff_check scope, the Next line of the session block)"]
  sources: [docs/history/scoped-leader-context/CONTEXT.md, docs/history/scoped-leader-context/plan.md, "cells slc-1, slc-2 (commit 71abfaf42), slc-5 (commit 874e581ab), 2027-01-02"]
  authoritative_for: "hook-runtime: which task a session has, what that task shows, and how the next step is answered"
  anchors: [packages/bee-rs/crates/bee/src/verbs/next_step.rs, packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs, packages/bee-rs/crates/bee/src/hooks/session_preamble/render.rs, packages/bee-rs/crates/bee/src/hooks/prompt_context.rs, packages/bee-rs/crates/bee/src/hooks/compaction.rs, packages/bee-rs/crates/bee/src/hooks/session_init.rs, packages/bee-rs/crates/bee/src/hooks/model_guard.rs, packages/bee-rs/crates/bee/src/verbs/status_full/build.rs, packages/bee-rs/crates/bee/src/verbs/status_full/orient.rs, packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs, packages/bee-rs/crates/bee/src/verbs/handoff_ledger.rs]
  verified_at: 2027-01-02
  verified_commit: 874e581aba5ba248b2535f63b2667bce24f8a522
---

# Hook Runtime — the session context scoped to the task, and the one next step

Read when: a debt, handoff, pattern or decision block is missing at session
start, a next step says "needs a check" or "the merge wait is over", or you want
to add a block to the session preamble.

Before this feature, each leader session got the debt, handoff and decision
blocks of the whole project. Most of that text served no task of the session.
Five surfaces also gave their own next step, and one of them asked for a merge
that was already released.

## Behaviors & Operations

### When a session has a task

`session_scope` in `packages/bee-rs/crates/bee/src/verbs/next_step.rs` gives one of three answers: a task, no
task, or a broken lane binding. The record of the session is:

1. the lane that the session is bound to;
2. else the record of a granted linked worktree;
3. else the default record, but only when the repo has no lane record at all.

The record is a task only when it names a feature and its phase is not `idle`
and not `compounding-complete`.

- A session with no id never takes the lane of the one live session. That gave
  one leader the task of another leader.
- A broken lane binding is not "no task". The session block, the prompt line and
  `bee orient` name the lane, so the fault stays visible.

### What each session gets in the session block

| Part | No task | Task |
|---|---|---|
| state | `no task is bound to this session`, with the default record named as somebody else's | phase, mode, feature, gates |
| live wait of kind `gate` or `question` | shown for the default record, with its feature | shown on the gates line |
| live wait of kind `turn-end` | not shown | not shown |
| `pause` handoff | one line: feature, date, the show command, never auto-resume | the full block for the same feature or for a handoff with no feature, else the one line |
| dispatch door | the command line | the command line and the role names |
| knowledge | one search line | the knowledge context of the feature |
| scribing debt, ceiling-model scarcity | not shown | for this feature only |
| `Next:` line | not shown | only when the standing is `settled` or `unverified` |

The `Next:` line is absent for a `current` step because the prompt line prints
that text on each prompt (D5). A `planned-next` handoff prints as before. The
standard commands, the bypass banner and the doc links print as before. A
session that is bound to a lane also sees the names of the other active lanes.

The compact capsule uses the same task answer for its handoff block and its next
action. With no task it names the default record as somebody else's and prints no
pending gate. The thin peer boot and the supervisor preamble do not use it.

The intent anchor after a compaction uses the same task answer. The hook reads
the anchor of the feature of the session, then of the session id, then
`default`. It used the feature of `state.json` before, so a session in a lane
got the request of another feature as its own. `bee intent` picks its key in the
same order and takes the session id from the environment when no flag names it.
An anchor from 2.146.0 stays under the old key: read it one time with
`bee intent show --feature <feature>` and set it again.
The prompt line asks for a missing anchor with that same order, and only in a
session with a task.

A live wait of kind `gate` or `question` ends with a prompt of the session that
wrote it, or of a session whose task is that feature. A prompt of any other
session leaves it. Before, a plain question in a new session removed it. The
expiry for a dead session stays.

### The preamble layer `backlog`

The project-wide blocks are behind the layer `backlog`: project map, orphaned
scribing debt, capture queue, fix-at debt, policy ladder, promote proposals,
reclaimable worktrees, discovery maps with the PBI counts, critical patterns and
recent decisions. The layer is off by default. Add it to `preamble.layers` to get
the blocks back. Their scans do not run while the layer is off, because a scan
costs time at each session start. One pointer line names the command for each
hidden part, or the file when no command prints it (critical patterns, project
map). Put a new project-wide block under `backlog`, never in a default
layer.

### The one next step

`resolve` in `packages/bee-rs/crates/bee/src/verbs/next_step.rs` gives the text, the source, the standing and
the command that checks it. It reads only. It grants no right and clears no gate,
question, parked cell or handoff. The prompt line, `bee status`, `bee orient`,
the session block and the compact capsule all call it.

| Standing | Condition | Text |
|---|---|---|
| `settled` | the record has `merge_ready`, the evidence is whole, and each commit is in HEAD | the merge wait is over, the commits are in the first `v*` tag that holds all of them, or in the checked-out branch, by its name, when no tag does; the record is not closed |
| `unverified` | the record has `merge_ready`, the evidence is not whole, and the branch of `merge_ready` does not exist | `needs a check:` with the stored text and the reason |
| `unverified` | the record and a handoff of the same feature (or with no feature) both hold a text, the texts differ, and the step is not `settled` | both texts, with the date of the handoff |
| `current` | all other cases | the stored text |

The evidence is whole only when the feature has one or more capped cells, no
open, claimed, blocked or parked cell, no unmerged granted worktree, and a commit
in `trace.report.commit` of each capped cell. Archived cells count too.

Limits of the standings:

- A commit that is not in HEAD keeps the step `current`.
- Missing evidence while the branch still exists also keeps it `current`.
- A git failure, or a repo with no git, never gives `settled`.
- "In HEAD" means the HEAD of the control checkout.
- When the branch of `merge_ready` still exists, its tip must be in HEAD too. A
  commit after the last capped cell keeps the step `current`.
- The resolver runs no git command for a record with no `merge_ready`.
- When the step is `settled` or `unverified`, `bee orient` keeps the stored text
  in `next.stored`, so a query can still read what the text left out.

### How each surface uses the step

- The prompt line of a session with no task is one line: no task is bound, the
  default record by name, and `bee route` for new work. It holds no next action
  and no gate of that record. A due-trigger line stays.
- The prompt line of a session with a task adds the handoff WAIT line when the
  step is `settled` and a handoff is in scope.
- `bee status` and `bee orient` answer some cases before the resolver: missing
  onboarding, a handoff in scope (the WAIT text), a swarming phase with no
  execution approval, ready cells, and review candidates when the step is
  `current`.
- With no task, `bee status` and `bee orient` still resolve the default record.
  The "no next action of another feature" rule holds for the prompt line only. A
  handoff text then also says that a new request starts its own task.

### Where old debt is tracked

- `bee orient` puts these lines in `work.upkeep`, not in `work.blockers`: capture
  queue, promote proposals, fix-at debt, reclaimable worktrees, and triggers that
  await a person and are not due. The text view prints one line with their count.
- The blockers stay: sweep, broken lane binding, handoff in scope, live wait
  (not `turn-end`), parked cells, scribing debt of the active feature, and due
  triggers.
- `bee upkeep due` adds the counts as `info` rows: open fix-at groups on `fix-at`;
  capture queue, promote proposals, orphaned scribing debt and policy ladder on
  `curator`, also when the curator is not enabled. An `info` row never makes a
  kind due. Reclaimable worktrees are not there; use
  `bee worktree prune --dry-run`.

### The handoff_check lines and a branch that is gone

A branch that bee merged and deleted gave no answer, so a `branch-merged`
expectation stayed unmet in each new session (D5).

- When the branch does not exist, `branch_merged` searches the first-parent
  merges of `main` for the subject `(branch <name>) via bee worktree merge`. A hit
  counts as merged. The rule reads the subject of the bee merge commit, so a
  merge by hand of a deleted branch stays unmet. It writes no ledger row.
- With a task, the session start prints the full `[handoff_check]` line only for
  rows of that feature. All other unmet rows fold into one line with their count
  and `.bee/handoffs/`. With no task, each unmet row is in that one line.

## Business Rules

- R1 — A session shows the project debt only on request or with the layer
  `backlog` (D1).
- R2 — One function answers "what is the task" and one answers "what is the next
  step". Do not add a second answer in a surface (D2).
- R3 — An uncertain merge wait is marked. It is never guessed as over (D2).

## Edge Cases Settled

- Rejected: an edit of the stored state to remove a stale wait. The owner forbids
  it, and the next feature goes stale in the same way.
- Rejected: a switch on the words of the question. The session start hook does
  not see the question.
- Rejected: a smaller byte budget. It cuts by size and not by need.

## Open Gaps

- A session with no task sees the live wait of the default record only. A wait
  that is only in a lane record is not shown to it; `bee status` lists the lanes.

## Pointers (implementation)

- Task and next step: `session_scope`, `task_scope`, `handoff_in_scope`,
  `resolve`, `Standing`, `merge_wait`, `capped_commits`, `release_holding` in
  `packages/bee-rs/crates/bee/src/verbs/next_step.rs`.
- Session block and layers: `build_session_preamble_layered`, `PreambleLayer`,
  `pointer_line`, `next_line` in `packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs`;
  `handoff_section`, `waiting_on_note` in `packages/bee-rs/crates/bee/src/hooks/session_preamble/render.rs`.
- Prompt line: `prompt_reminder`, `no_task_line`, `task_lines` in
  `packages/bee-rs/crates/bee/src/hooks/prompt_context.rs`.
- Compact capsule: `build_compact_capsule_with_runtime` in `packages/bee-rs/crates/bee/src/hooks/compaction.rs`.
- Dispatch door: `dispatch_door_lines` in `packages/bee-rs/crates/bee/src/hooks/model_guard.rs`.
- Status and orient: `NO_TASK_HANDOFF` in `packages/bee-rs/crates/bee/src/verbs/status_full/build.rs`;
  `build_orient` in `packages/bee-rs/crates/bee/src/verbs/status_full/orient.rs`.
- Info rows: `debt_info` in `packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs`.
- Handoff check: `unmet_handoff_lines` in `packages/bee-rs/crates/bee/src/hooks/session_init.rs`;
  `branch_merged`, `bee_merged` in `packages/bee-rs/crates/bee/src/verbs/handoff_ledger.rs`.
