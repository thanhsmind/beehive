# merge-guard-live-count — Plan

Playbook: skills/bee-planning/playbooks/bugfix.md (situation bug-fix.md)

Lane: standard. Class: bugfix. Decisions: CONTEXT.md D1–D5.

## Summary

The concurrent-worker git guard counts a supervisor session and a turn-ended no_signal session as live workers, so it refuses `git merge` when no worker works. Cell mgl-1 adds a merge-only count that skips both and names each counted session in the refusal. Cell mgl-2 is the independent tester: it pins the merge-only boundary and the edges of D2.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The merge refusal clause is built from the resolved count in the main-session site. | read | packages/bee-rs/crates/bee/src/hooks/write_guard/checks.rs:838 | `&format!("{} workers are live in this checkout", count),` |
| 2 | The herded site builds the same clause from the same resolver. | read | packages/bee-rs/crates/bee/src/hooks/write_guard/worker_tree.rs:155 | `&format!("{n} workers are live in this checkout"),` |
| 3 | The session half of the count reads only status and heartbeat, never role or activity. | read | packages/bee-rs/crates/bee/src/hooks/write_guard/store.rs:554-558 | `if id != exclude && !heartbeat_stale(control_root, &session, now) {` |
| 4 | A heartbeat counts as live for 900 seconds. | read | packages/bee-rs/crates/bee/src/hooks/write_guard/store.rs:430 | `pub(crate) const HEARTBEAT_STALE_SECONDS: f64 = 900.0;` |
| 5 | no_signal means activity.at is at least 90 seconds old. | read | packages/bee-rs/crates/bee/src/verbs/state_group/sessions.rs:117 | `pub(crate) const SESSION_SIGNAL_WINDOW_SECONDS: f64 = 90.0;` |
| 6 | merge is one of the classified whole-tree verbs. | read | packages/bee-rs/crates/bee/src/hooks/write_guard/paths.rs:380 | `if matches!(sub, "reset" \| "clean" \| "checkout" \| "restore" \| "revert" \| "rebase" \| "cherry-pick" \| "merge") {` |

## Cells

```json
[
  {
    "id": "mgl-1",
    "title": "Stop counting supervisor and idle no_signal sessions as live workers for git merge",
    "feature": "merge-guard-live-count",
    "lane": "standard",
    "role": "code",
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/write_guard/paths.rs",
      "packages/bee-rs/crates/bee/src/hooks/write_guard/store.rs",
      "packages/bee-rs/crates/bee/src/hooks/write_guard/checks.rs",
      "packages/bee-rs/crates/bee/src/hooks/write_guard/worker_tree.rs",
      "packages/bee-rs/crates/bee/src/hooks/write_guard/tests.rs"
    ],
    "read_first": [
      "docs/history/merge-guard-live-count/CONTEXT.md",
      "docs/history/merge-guard-live-count/plan.md"
    ],
    "decisions": [
      "D1",
      "D2",
      "D3",
      "D4",
      "D5"
    ],
    "affects_skills": [],
    "affects_specs": [
      "hook-runtime"
    ],
    "deps": [],
    "must_haves": {
      "truths": [
        "git merge in a main checkout with one live leader session record plus one live session record whose role is supervisor is allowed (exit 0)",
        "git merge with one live leader plus one session whose activity.state is idle and activity.at is older than SESSION_SIGNAL_WINDOW_SECONDS is allowed (exit 0)",
        "git merge with two live leader sessions is still refused, and the refusal names each counted session id with its role, activity state and last heartbeat",
        "every verb other than merge keeps the old count: a supervisor plus a leader still refuse git stash",
        "evaluate_git_invocation in checks.rs and whole_tree_denial in worker_tree.rs use the same merge-aware count"
      ],
      "why": "A supervisor session and an idle no_signal session blocked git merge in a checkout where no worker worked (spec-drop sup-20261211-b3e1).",
      "out_of_scope": [
        "file write guards",
        "reservation and hold guards",
        "whole-tree verbs other than git merge",
        "the supervisor Edit refusal in supervisor_session.rs"
      ],
      "prohibitions": [
        "No code comments"
      ]
    },
    "action": "Root cause is in CONTEXT.md. In paths.rs make the live-worker resolver return the counted workers (not only a number), each with a label: session id or agent::session, role (record `role`, or `unknown`), activity state (record `activity.state`, or `none`) and last heartbeat (record `last_heartbeat`, or `none`). Add a merge flag (or a verb argument): when the classified verb is `merge`, skip a session record whose `role` is `supervisor` (D1), and skip one whose `activity.state` is `idle` or `exited` and whose `activity.at` is at least `crate::verbs::state_group::sessions::SESSION_SIGNAL_WINDOW_SECONDS` old (D2; reuse `session_signal` when it fits). A record with no activity object, or state working/waiting_input/blocked, still counts. Apply the same filter to a reservation whose session is such a record only for merge. All other verbs keep the current count byte for byte (D3). Change the `{n} workers are live in this checkout` clause to keep that text and append the list, e.g. `2 workers are live in this checkout (session s-1: role leader, state working, last heartbeat <ts>; session s-2: ...)`. Update both call sites (checks.rs evaluate_git_invocation, worker_tree.rs whole_tree_denial). Write the two regression tests red-first in tests.rs using the existing fixture helpers (search `2 workers are live in this checkout` and `add_live_session` for the patterns), run them and see them fail before the fix. Commit the failing tests first, then the fix, as two commits. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- write_guard",
    "acceptance": "All truths hold with named tests; the two new regression tests were red before the fix; write_guard tests green; clippy clean on the touched files."
  },
  {
    "id": "mgl-2",
    "title": "Pin the merge-only live count boundary with independent tests",
    "feature": "merge-guard-live-count",
    "lane": "standard",
    "role": "test",
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/write_guard/tests.rs"
    ],
    "read_first": [
      "docs/history/merge-guard-live-count/CONTEXT.md",
      "docs/history/merge-guard-live-count/plan.md"
    ],
    "decisions": [
      "D2",
      "D3",
      "D4",
      "D5"
    ],
    "affects_skills": [],
    "affects_specs": [
      "hook-runtime"
    ],
    "deps": [
      "mgl-1"
    ],
    "must_haves": {
      "truths": [
        "a session with activity.state working and an activity.at older than the signal window still counts for git merge",
        "a session with no activity object and a fresh heartbeat still counts for git merge",
        "an idle no_signal session plus a leader still refuse git reset --hard and git stash",
        "the herded worker_tree.rs site allows git merge with a supervisor plus a leader and refuses it with two live leaders",
        "the refusal text names session id, role, state and last heartbeat"
      ],
      "why": "A supervisor session and an idle no_signal session blocked git merge in a checkout where no worker worked (spec-drop sup-20261211-b3e1).",
      "out_of_scope": [
        "file write guards",
        "reservation and hold guards",
        "whole-tree verbs other than git merge",
        "the supervisor Edit refusal in supervisor_session.rs"
      ],
      "prohibitions": [
        "No code comments"
      ]
    },
    "action": "You are the independent tester for mgl-1. Do not change production code. Read the mgl-1 diff (git log -p on this branch), then add tests in tests.rs for each truth above using the existing fixtures. If a truth fails, stop and report it as [BLOCKED] with the failing output. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- write_guard",
    "acceptance": "All truths hold with named tests; write_guard tests green."
  }
]
```

## Proof

- Cell: `cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- write_guard`.
- Feature: `bee test` once, in the worktree, with a private `CARGO_TARGET_DIR`.
- Live repro: drive the installed hook on a sandbox repo (verify-app) with a supervisor record plus an idle record, before and after.
