---
type: bee.area
title: "Workflow State — bee verdict check, the bee-verdict/1 protocol and its criteria lock"
description: "How bee decides one bee-verify-request/1 into bee-verdict/1 without running any command from the request: evidence_ref resolvers, the locked criteria that decide, self-reported never trusted, duplicate and late results, and why CI cancelled is unverified (dangling_evidence, criteria_changed_since_lock, identity_mismatch, ci_requirement_lowered, unknown_schema_version)."
timestamp: 2026-12-18
bee:
  id: workflow-state-verdict-protocol
  lifecycle: active
  areas: [workflow-state]
  required_context: [areas/verify-pipeline/ci-check-release-and-merge-gate.md]
  decisions: [verify-results D5, verify-results D6]
  sources: [docs/history/verify-results/protocol-r3.md (supersedes protocol-r2.md where they differ), docs/history/verify-results/CONTEXT.md]
  authoritative_for: "workflow-state: the bee-verdict/1 verdict, the request evidence shape, .bee/verdict-criteria.jsonl and .bee/verdicts.jsonl"
  anchors: [packages/bee-rs/crates/bee/src/verbs/verdict/mod.rs, packages/bee-rs/crates/bee/src/verbs/verdict/decide.rs, packages/bee-rs/crates/bee/src/verbs/verdict/evidence.rs, packages/bee-rs/crates/bee/src/verbs/verdict/uat_ref.rs, packages/bee-rs/crates/bee/src/verbs/verdict/store.rs, packages/bee-rs/crates/bee/src/verbs/verdict/request.rs, packages/bee-rs/crates/bee/src/verbs/verdict/review.rs, packages/bee-rs/crates/bee/src/verbs/verdict/fields.rs, packages/bee-rs/crates/bee/tests/verdict_protocol.rs, packages/bee-rs/crates/bee/tests/verdict_acceptance_trust.rs, packages/bee-rs/crates/bee/src/uat.rs, packages/bee-rs/crates/bee/src/verbs/state_group/set_gate.rs, packages/bee-rs/crates/bee/src/hooks/write_guard/guards.rs, packages/bee-rs/crates/bee/src/hooks/write_guard/worker_tree.rs]
  verified_at: 2026-12-19
---

# Workflow State — bee verdict check and the bee-verdict/1 protocol

Read when: a waggledance verify request gets `unverified` and you need the reason, you add an evidence kind or profile, or you rename a protocol field.

## Why

The caller must not be able to talk its way to `verified`. Bee reads evidence it can resolve itself and decides in one pure function; a request only names where evidence lives. Nothing in a request is ever run: `rerun:<cell-id>` names a cell in the cell store, and bee runs that cell's own `verify` in a detached temporary worktree at `expected_revision`.

## Shape

- `bee verdict check --request <file>` prints `bee-verdict/1` and appends it to the store file .bee/verdicts.jsonl. Exit 0 for any computed verdict, 2 for an unreadable request or an unknown schema major (verdict `unverified`, reason `unknown_schema_version`, nothing stored).
- `bee verdict criteria lock --request <file>` appends to the store file .bee/verdict-criteria.jsonl: changed content gets revision+1 and the old row stays; an identical lock writes nothing.
- `bee verdict show --request-id <id> [--task-id <id>]` prints the newest non-stale stored verdict, exit 1 when none.
- The request carries `evidence: [{criterion_id, evidence_ref, executor, runs_file?}]` and an optional `acceptance` approval relayed by the caller. This evidence and approval shape is bee's own choice inside r3, which names the refs but not where they sit in the request; the caller should confirm it. Two more optional pieces are bee's own too: `ci.runs_file` (an offline runs list, as `evidence.runs_file`) and the approval's `scope` and `confirmation_ref` keys. Field names live in `packages/bee-rs/crates/bee/src/verbs/verdict/fields.rs`; one edit renames one.

## Rules that surprise

- Evidence resolves by prefix: `bee-test-record:<path>#<sha>`, `ci:<run_id>@<sha>`, `artifact:<path>@<sha256>`, `rerun:<cell-id>`. Paths are confined to the store root. An unresolved ref is `dangling_evidence`; a resolved ref at another revision is `stale`, never pass.
- The executor must match the ref kind (`bee-test`, `ci:github`, `rerun:isolated-worktree`, `reviewer` for artifacts). `self-reported`, `human` and any mismatch never pass.
- CI uses the `bee ci check` decision: failure or timed_out is `fail` (rejected); cancelled and pending are `missing` (unverified), because a cancelled run says nothing about the sha. A release still refuses on it through `bee ci check`.
- Once criteria are locked for a `request_id`, the locked criteria decide. A changed project, goal, task or expected revision gives `identity_mismatch`; a dropped or lowered required criterion gives `criteria_changed_since_lock`; a `ci` block that drops or lowers a locked required ci block (required off, a locked check no longer named) gives `ci_requirement_lowered`. The lock stores the ci block, so a changed block is a new lock revision. Criteria added after the lock are ignored.
- A request `ci: {required, checks}` with required true adds one required criterion `ci` that passes only when every named check has a success run on `expected_revision`, decided by the `bee ci check` function: failure is `ci_failed` (rejected), cancelled `ci_cancelled`, no run `ci_missing`, a run on another sha `wrong_revision` (unverified). The verdict never carries a field that lowers it.
- `accepted` needs `actor: human`, decision approved, the same request, an approval `scope` equal to the request's goal_id, task_id and expected_revision, and a `confirmation_ref` shaped `bee-uat:<feature>#<audit_row_id>` that the Bee store vouches for: the row with that id is in the verdict's own project `.bee/audit.jsonl`, has kind `gate`, the same feature, the note `gate uat set to true by user` and no `bypass_level`, the feature's uat gate reads approved now (the `uat::uat_gate_approved` resolver, not a copy), and the row's id equals the approval row id that `bee gate --name uat --approved true` recorded on the live workflow record's uat gate entry (`gates.uat.approval_row`, read by `uat::uat_approval_row`; cleared when the gate goes false). A row with the right shape but another id, and a gate approved before the id was recorded, read `pending_human`. The payload alone never decides: a hash proves content, not who decided, so a self-made `confirmation:<path>@<sha256>` file is `pending_human`. Every other approved-by-human case is `pending_human` with `human_decision_unverified`; a `bee-uat` ref whose row is missing adds `dangling_evidence`. The verdict echoes the scope and the ref under `acceptance`; an approval with the old bare `revision` key no longer counts. A declined human stays `declined`; `gate_bypass` never counts. Profiles code, bug and deploy report `pending_human` until then. `bee gate --name uat` refuses a worker session (`BEE_HERDING_WORKER` set, the same marker the hooks read), so a worker cannot mint the approval row.
- A repeated `(request_id, event_id)` returns the stored verdict with `duplicate: true`. A result issued earlier than a stored one is stored with `stale: true`, reported unverified with `stale_result`, and `show` skips it.
- An open P1 review finding gives `fail` (rejected, reason `open_p1_review`) on every criterion when the request's `task_id` is a cell with an open P1, or on the criterion whose ref is `review:<session-id>` for a session holding one. It reads the review store through the same functions the cap door uses, so closed status and `p1_resolutions` count the same in both places; do not write a second reader.
- The verdict echoes project, goal_id, task_id, request_id, event_id, profile and expected_revision from the request at the top level; the request sets them, so `revision.matches_expected` is a courtesy and the caller compares the sha itself. Exit codes are in the r3 table; one test asserts them.
- X1 and X2 fixtures hold `__MARKER_DIR__`, which the test swaps for its temp dir, so a command that ran would leave a `PWNED*` file the test finds.

## Not done, and guesses

- F5 is closed for agent tool calls (vr-32): the PreToolUse write guard refuses any Bash, Write, Edit or MultiEdit target that writes the audit file, anything under the workflow records directory or the lane records, for every session role (worker, leader, supervisor), through the same direct-edit rule that already owned the state file; the refusal names the bee verb. A herded worker (`BEE_HERDING_WORKER=1`) never reaches the full guard: `bee hook write-guard` sends it to `run_herded`, so the store rule runs there as its own first check (vr-35), and a test that calls the in-process guard instead of the hook dispatch proves nothing about workers (vr-32t found that). `perl -i`, `dd of=`, `truncate`, `install`, `rsync` and `ln` onto a store path are refused too. Reads stay allowed, and the bee binary writes these files itself, outside any tool call. An inline interpreter program (python, node, ruby, perl, awk ...) that names a store path next to a write marker is refused too. What is left: a process outside any agent hook (a human shell, a script run from a file the guard cannot read, a path an interpreter builds at run time, a program that is not a Bash call) can still forge a row and the record, and the verdict then reads `accepted` (F5r); the record stays the trust anchor, and a stronger anchor (signed row, chain) is not built here. WD treats `accepted` as the Bee store's word and does not re-verify it. The guard's scope was proved by running worker and leader payloads through the real hook dispatch, not guessed (vr-26t found the earlier guess false; vr-32t found the in-process proof false for workers).
- A lane with no live workflow record carries no `approval_row`, so its approval reads `pending_human`.

- "Ran 0 tests when tests were expected" is covered only for a test record with no commands, not from a per-criterion expected count. Guess: the caller's expectation belongs in the criterion if it is needed.
- The `rerun:` run has no timeout. Find the fixtures with `ls packages/bee-rs/crates/bee/tests/fixtures/verdict`.
