# merge-guard-live-count — Context

## Feature Boundary

The concurrent-worker git guard refuses `git merge` when it counts more than one live worker in the checkout. On 2026-12-11 (spec-drop sup-20261211-b3e1) it refused `git merge origin/main` three times in a main checkout with "2 workers are live in this checkout". No worker was working. One counted session was the human supervisor session. The other was a session idle since 05:24:52Z with signal `no_signal`. This feature changes only how the guard counts live workers for `git merge`. Every other whole-tree verb, the file write guards, reservations and holds stay as they are.

## Root Cause

`resolve_live_worker_count` (`packages/bee-rs/crates/bee/src/hooks/write_guard/paths.rs`) adds every session from `active_worker_session_ids` (`store.rs`). That function counts each session record that is not `closed`/`dead` and has a heartbeat younger than `HEARTBEAT_STALE_SECONDS` (900 s). It does not read the record `role`, and it does not read `activity.state`. So a supervisor session and a session that ended its turn count as live workers for 15 minutes after their last heartbeat.

## Locked Decisions

- D1: For `git merge` only, the live-worker count skips a session record whose `role` is `supervisor`. A supervisor session routes work and writes no file outside `.bee/tmp/` (`supervisor_session.rs`), so it cannot hold work that a merge can damage.
- D2: For `git merge` only, the live-worker count skips a session record whose turn ended and whose signal is `no_signal`: `activity.state` is `idle` or `exited`, and `activity.at` is at least `SESSION_SIGNAL_WINDOW_SECONDS` (90 s) old (`session_signal` in `verbs/state_group/sessions.rs`). A session with no `activity` object, or with `activity.state` `working`, `waiting_input` or `blocked`, still counts by the heartbeat rule. Reason: a worker in a long tool call keeps `activity.state` `working` with an old `activity.at`; it must still count.
- D3: D1 and D2 apply to `git merge` only. `git stash`, `reset`, `checkout`, `clean`, `restore`, `revert`, `rebase`, `cherry-pick`, `apply`, `add` and `commit` keep the current count. Reason: those verbs can destroy uncommitted edits of an idle session; `git merge` refuses to overwrite a dirty file that it would change.
- D4: The refusal names each counted worker: the session id (or the `agent` and session of a reservation), its role, its activity state and its last heartbeat. The user can then see which session to close.
- D5: Both refusal sites use the same count: `evaluate_git_invocation` in `checks.rs` and `whole_tree_denial` in `worker_tree.rs`.

### Agent's Discretion

The type that carries the counted workers, the exact refusal wording, and the test helper names.

## Findings Outside Scope

- The Edit refusal "this is a supervisor session" reads the `role` of the session record that the payload `session_id` names (`read_role_for_session`, `hooks/session_role.rs`). It is a different guard from the merge count. It is correct for an Edit by the supervisor session itself. It is wrong only when a different agent reports the supervisor's `session_id`, for example a subagent started inside the supervisor session. This feature does not change it.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/hook-runtime/hook-runtime-the-worker-outward-guard.md | suspect | Owns the write-guard family that holds the concurrent-worker git guard. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/hooks/write_guard/paths.rs` | `resolve_live_worker_count`, `classify_concurrent_tree_verb`, `concurrent_tree_refusal`. |
| `packages/bee-rs/crates/bee/src/hooks/write_guard/store.rs` | `active_worker_session_ids`, `heartbeat_stale`. |
| `packages/bee-rs/crates/bee/src/hooks/write_guard/checks.rs` | `evaluate_git_invocation`, the main-session refusal site. |
| `packages/bee-rs/crates/bee/src/hooks/write_guard/worker_tree.rs` | `whole_tree_denial`, the herded refusal site. |
| `packages/bee-rs/crates/bee/src/verbs/state_group/sessions.rs` | `session_signal`, `SESSION_SIGNAL_WINDOW_SECONDS`. |

## Outstanding Questions

None.

## Deferred Ideas

- A supervisor session also counts for the other whole-tree verbs. Trigger: a refusal of a non-merge verb that names a supervisor session.
