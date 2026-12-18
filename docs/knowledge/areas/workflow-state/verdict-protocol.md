---
type: bee.area
title: "Workflow State — bee verdict check, the bee-verdict/1 protocol and its criteria lock"
description: "How bee decides one bee-verify-request/1 into bee-verdict/1 without running any command from the request: evidence_ref resolvers, the locked criteria that decide, self-reported never trusted, duplicate and late results, and why CI cancelled is unverified (evidence_not_found, criteria_changed_since_lock, task_mismatch, unknown_schema_version)."
timestamp: 2026-12-18
bee:
  id: workflow-state-verdict-protocol
  lifecycle: active
  areas: [workflow-state]
  required_context: [areas/verify-pipeline/ci-check-release-and-merge-gate.md]
  decisions: [verify-results D5, verify-results D6]
  sources: [docs/history/verify-results/protocol-r2.md (supersedes protocol-proposal-r1.md where they differ), docs/history/verify-results/CONTEXT.md]
  authoritative_for: "workflow-state: the bee-verdict/1 verdict, the request evidence shape, .bee/verdict-criteria.jsonl and .bee/verdicts.jsonl"
  anchors: [packages/bee-rs/crates/bee/src/verbs/verdict/mod.rs, packages/bee-rs/crates/bee/src/verbs/verdict/decide.rs, packages/bee-rs/crates/bee/src/verbs/verdict/evidence.rs, packages/bee-rs/crates/bee/src/verbs/verdict/store.rs, packages/bee-rs/crates/bee/src/verbs/verdict/request.rs, packages/bee-rs/crates/bee/src/verbs/verdict/review.rs, packages/bee-rs/crates/bee/src/verbs/verdict/fields.rs, packages/bee-rs/crates/bee/tests/verdict_protocol.rs]
  verified_at: 2026-12-18
---

# Workflow State — bee verdict check and the bee-verdict/1 protocol

Read when: a waggledance verify request gets `unverified` and you need the reason, you add an evidence kind or profile, or you rename a protocol field.

## Why

The caller must not be able to talk its way to `verified`. Bee reads evidence it can resolve itself and decides in one pure function; a request only names where evidence lives. Nothing in a request is ever run: `rerun:<cell-id>` names a cell in the cell store, and bee runs that cell's own `verify` in a detached temporary worktree at `expected_revision`.

## Shape

- `bee verdict check --request <file>` prints `bee-verdict/1` and appends it to the store file .bee/verdicts.jsonl. Exit 0 for any computed verdict, 2 for an unreadable request or an unknown schema major (verdict `unverified`, reason `unknown_schema_version`, nothing stored).
- `bee verdict criteria lock --request <file>` appends to the store file .bee/verdict-criteria.jsonl: changed content gets revision+1 and the old row stays; an identical lock writes nothing.
- `bee verdict show --request-id <id> [--task-id <id>]` prints the newest non-stale stored verdict, exit 1 when none.
- The request carries `evidence: [{criterion_id, evidence_ref, executor, runs_file?}]` and an optional `acceptance` approval relayed by the caller. This evidence and approval shape is bee's own choice inside r2, which names the refs but not where they sit in the request; the caller should confirm it. Field names live in `packages/bee-rs/crates/bee/src/verbs/verdict/fields.rs`; one edit renames one.

## Rules that surprise

- Evidence resolves by prefix: `bee-test-record:<path>#<sha>`, `ci:<run_id>@<sha>`, `artifact:<path>@<sha256>`, `rerun:<cell-id>`. Paths are confined to the store root. An unresolved ref is `evidence_not_found`; a resolved ref at another revision is `stale`, never pass.
- The executor must match the ref kind (`bee-test`, `ci:github`, `rerun:isolated-worktree`, `reviewer` for artifacts). `self-reported`, `human` and any mismatch never pass.
- CI uses the `bee ci check` decision: failure or timed_out is `fail` (rejected); cancelled and pending are `missing` (unverified), because a cancelled run says nothing about the sha. A release still refuses on it through `bee ci check`.
- Once criteria are locked for a `request_id`, the locked criteria decide. A changed task gives `task_mismatch`; a changed project, goal, revision, a dropped or lowered required criterion gives `criteria_changed_since_lock`. Criteria added after the lock are ignored.
- `accepted` needs `actor: human`, decision approved, the same request and the same revision. A declined human stays `declined`; `gate_bypass` never counts. Profiles code, bug and deploy report `pending_human` until then.
- A repeated `(request_id, event_id)` returns the stored verdict with `duplicate: true`. A result issued earlier than a stored one is stored with `stale: true`, reported unverified with `stale_result`, and `show` skips it.
- An open P1 review finding gives `fail` (rejected, reason `open_p1_finding`) on every criterion when the request's `task_id` is a cell with an open P1, or on the criterion whose ref is `review:<session-id>` for a session holding one. It reads the review store through the same functions the cap door uses, so closed status and `p1_resolutions` count the same in both places; do not write a second reader.
- X1 and X2 fixtures hold `__MARKER_DIR__`, which the test swaps for its temp dir, so a command that ran would leave a `PWNED*` file the test finds.

## Not done, and guesses

- "Ran 0 tests when tests were expected" is covered only for a test record with no commands, not from a per-criterion expected count. Guess: the caller's expectation belongs in the criterion if it is needed.
- The `rerun:` run has no timeout. Find the fixtures with `ls packages/bee-rs/crates/bee/tests/fixtures/verdict`.
