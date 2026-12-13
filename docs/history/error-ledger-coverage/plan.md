# Plan: error-ledger-coverage

Playbook: skills/bee-planning/playbooks/bugfix.md (situation skills/bee-planning/playbooks/bugfix/bug-fix.md)

Lane: standard. Class: bugfix. Decisions: CONTEXT.md D1–D4.

## Summary

The error log gets more useful numbers. A refused bee command run from a Claude Code shell records which session and which feature it came from. Most refusals get a real cause code instead of `unclassified`. Hook unit tests stop writing fake "activity crash" rows into the real log.

Mode: `standard` — 2 risk flags: changes behavior an existing test asserts (the `code_from_text` cases and the two hook tests), multi-domain (verbs and hooks).
Why this is the least workflow that protects the work: eight product files across two subsystems in one crate, with one locked rule (factory-p0b D5) extended.

## Requirements (from CONTEXT.md)

- D1: the timing writer takes the session from `session_identity::env_session_id()`.
- D2: `code_from_text` gets a third rule, the first clause with a leading label removed, before `unclassified`.
- D3: `blind check`, `knowledge check` and `backlog add` call `note_refusal` on refusal.
- D4: the hook fallback directory becomes an input; the two adversarial tests pass a temp fixture.

## Load-bearing claims

Labels are `read` or `ran`; evidence is a verbatim substring of the anchor.

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The timing writer reads only `BEE_SESSION_ID`. | read | packages/bee-rs/crates/bee/src/verbs/mod.rs:215 | `let session = state_group::store::env_nonempty("BEE_SESSION_ID");` |
| 2 | A resolver for the four session variables exists. | read | packages/bee-rs/crates/bee/src/session_identity.rs:71 | `pub(crate) fn env_session_id() -> Option<String> {` |
| 3 | The code rule is one pure function with two rules before `unclassified`. | read | packages/bee-rs/crates/bee/src/errors.rs:148 | `pub(crate) fn code_from_text(text: &str) -> String {` |
| 4 | The hook context falls back to the process directory. | read | packages/bee-rs/crates/bee/src/hooks/adapter.rs:311 | `let mut cwd = std::env::current_dir().unwrap_or_else(\|_\| PathBuf::from("."));` |
| 5 | The activity test sends cwd-less rows through `run_inner`. | read | packages/bee-rs/crates/bee/src/hooks/activity.rs:1840 | `ok(run_inner(&[], raw));` |
| 6 | The model-guard test sends cwd-less rows through `run_inner`. | read | packages/bee-rs/crates/bee/src/hooks/model_guard.rs:3204 | `let (code, _stdout, stderr) = run_inner(&[], &stdin).expect("must decide natively");` |
| 7 | The hook unit tests write into the main store. | ran | `cargo test --release --bin bee hooks::` with a line count of the main `.bee/logs/hooks.jsonl` before and after | `before 4442` / `after 4454` |
| 8 | The Claude Code shell exports `CLAUDE_CODE_SESSION_ID` and no `BEE_SESSION_ID`. | ran | `echo "BEE_SESSION_ID=${BEE_SESSION_ID:-<unset>}"; env \| rg -i session` | `BEE_SESSION_ID=<unset>` |

## Discovery

- `bee report errors --since 7d` (main checkout, 2026-12-13): 401 events, 74 `unclassified`, 39 of 112 `cli-refusal` rows with a feature, `recovered 0` on every group.
- A scan of `errors.jsonl` found 105 of 112 `cli-refusal` rows with `session: null`. The `unclassified` rows by surface: `cells finish` 15, `cells add` 12, `state gate` 10, `blind check` 8 (empty slot), `state route` 6, `close` 5, `decisions log` 5, `knowledge check` 3 (empty slot), `backlog add` 1 (empty slot).
- Read: docs/knowledge/areas/workflow-state/error-ledger.md, error-ledger-reader.md, docs/history/factory-p0b-error-ledger/CONTEXT.md.

## Approach

Recommended path: fix each value where it is made (bee-principle-crash-site-versus-fault-site). D1 changes the session source in `record_timing`. D2 adds one rule to the pure function. D3 fills the slot at three emitters. D4 moves the fallback directory into a parameter that tests can set.

Rejected:
- Add `[code]` tags at every emitter instead of D2: dozens of sites, and each new emitter starts as `unclassified` again.
- Make the hook log writer skip rows during tests: it hides the wrong root instead of fixing it.
- Change the process directory inside the tests: unit tests run in parallel threads and share one process directory.

Risk map:
- D2 changes codes of existing rows read later: MEDIUM / elc-1 / a row with `[code]` or `refused — ` keeps its old code (rules 1 and 2 win first); test cases for both.
- D4 changes the adapter signature: LOW / elc-2 / `read_hook_context` keeps its signature and behavior.

Waves: serial. All cells build one crate in one worktree; parallel builds break each other's compile.

## Shape

| Phase | What Changes | Why Now | Demo | Unlocks |
|---|---|---|---|---|
| 1 | Session, code and slot coverage on CLI refusal rows (D1–D3) | The P0b exit check needs 95 % code and feature | A refused verb in a Claude Code shell writes a row with session, feature and a real code | P1 eval upkeep |
| 2 | Hook test isolation (D4) | Fake crash rows hide real ones | `cargo test --bin bee hooks::` leaves the main hook log unchanged | Clean `hook-crash` counts |

## Cells — current slice (preview)

| id | title | files | deps | you see | proof |
|---|---|---|---|---|---|
| elc-1 | Give CLI refusal rows a session, a code and a filled slot | errors.rs, verbs/mod.rs, verbs/blind/mod.rs, verbs/knowledge/check.rs, verbs/knowledge/frame.rs, verbs/backlog.rs | — | a refused verb row carries session, feature and a non-`unclassified` code | `cargo test --release --bin bee errors` green |
| elc-2 | Make the hook fallback directory an input and isolate the adversarial tests | hooks/adapter.rs, hooks/activity.rs, hooks/model_guard.rs | elc-1 | hook unit tests add no row to any real log | worktree and main `hooks.jsonl` grow before the fix, unchanged after |
| elc-3 | Test the refusal row coverage | errors.rs, verbs/mod.rs (test modules) | elc-1 | new tests pin D1–D3 | `cargo test --release --bin bee errors` green |
| elc-4 | Test the hook root isolation | hooks/adapter.rs, hooks/activity.rs, hooks/model_guard.rs (test modules) | elc-2 | new test pins D4 | `cargo test --release --bin bee hooks::` green, main log unchanged |
| elc-5 | Consolidate knowledge and write delivery | docs/knowledge/**, docs/history/error-ledger-coverage/delivery.md | elc-1..4 | the error-ledger concept states the new rules | `.bee/bin/bee knowledge check` |
| elc-6 | Check the knowledge delivery against the code | error-ledger.md, delivery.md | elc-5 | the concept matches the code | `.bee/bin/bee knowledge check` |

```json
[
  {
    "id": "elc-1",
    "feature": "error-ledger-coverage",
    "title": "Give CLI refusal rows a session, a code and a filled refusal slot",
    "lane": "standard",
    "role": "code",
    "status": "open",
    "deps": [],
    "decisions": [
      "D1",
      "D2",
      "D3"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/errors.rs",
      "packages/bee-rs/crates/bee/src/verbs/mod.rs",
      "packages/bee-rs/crates/bee/src/verbs/blind/mod.rs",
      "packages/bee-rs/crates/bee/src/verbs/knowledge/check.rs",
      "packages/bee-rs/crates/bee/src/verbs/backlog.rs",
      "packages/bee-rs/crates/bee/src/verbs/knowledge/frame.rs"
    ],
    "read_first": [
      "docs/history/error-ledger-coverage/CONTEXT.md",
      "docs/history/error-ledger-coverage/plan.md",
      "docs/knowledge/areas/workflow-state/error-ledger.md",
      "packages/bee-rs/crates/bee/src/session_identity.rs",
      "packages/bee-rs/crates/bee/src/verbs/knowledge/frame.rs"
    ],
    "affects_skills": [],
    "affects_specs": [
      "docs/knowledge/areas/workflow-state/error-ledger.md"
    ],
    "action": "Per D1, make `record_timing` in packages/bee-rs/crates/bee/src/verbs/mod.rs delegate to a sibling that takes the session as a parameter, and make `record_timing` pass `crate::session_identity::env_session_id()` instead of `state_group::store::env_nonempty(\"BEE_SESSION_ID\")`; the timing row and the cli-refusal row get the same value, and feature resolution stays `resolve_feature`. Per D2, give the code rule the surface: `code_from_text` in packages/bee-rs/crates/bee/src/errors.rs gains the surface (the verb `cmd`) as an input (change its signature or add a sibling; the timing row code at verbs/mod.rs and the ledger row code at `errors::cli_refusal` must stay equal), and a third rule after `first_snake_code` and `refused_slug` and before `UNCLASSIFIED`: drop a leading label only when the text before the first `: ` equals the surface or is one identifier token with no space (for example `capCell`); never drop a multi-word lead such as `missing required flag(s)`. Then take the text up to the first sentence or colon boundary, drop quoted spans, keep the words the existing `slug_word` filter keeps but also drop any token that contains a dash (a feature or cell slug must not enter the code), at most `SLUG_MAX_WORDS`, joined by underscores. A text with no kept word stays `unclassified`. Per D3, fill the refusal slot of three verbs: in `emit_refusal` in packages/bee-rs/crates/bee/src/verbs/blind/mod.rs call `crate::errors::note_emitted_refusal` with the refusal value (rule 1 then gives the code); for `knowledge check` find its refusing exit (it may be `Frame::fail` in packages/bee-rs/crates/bee/src/verbs/knowledge/frame.rs; if so put one `note_refusal(message)` there, which covers every knowledge verb; otherwise at the exit in verbs/knowledge/check.rs); for `backlog add` call `note_refusal` at its refusal exit in verbs/backlog.rs. Forced edits to existing tests that D2 flips by design, name each one in the cap: errors.rs `errors_code_is_unclassified_when_nothing_matches` (`something failed` becomes `something_failed`; check the `refused — 12` case), and the test near `run_bee(root, &[\"cells\", \"add\", \"--file\", \"nope.json\"])` that asserts `UNCLASSIFIED`. Change no other existing assertion. One commit.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee errors",
    "must_haves": {
      "why": "105 of 112 refusal rows have no session, so feature and recovered cannot resolve; 74 of 401 events are unclassified.",
      "out_of_scope": [
        "hooks/",
        "report_errors.rs grouping",
        "old ledger rows"
      ],
      "truths": [
        "with only CLAUDE_CODE_SESSION_ID set, a refused verb writes a timing row and a cli-refusal row whose session is that id",
        "code_from_text for the text `cells finish: --report key \"deviations\" must be an array.` on surface `cells finish` is not unclassified",
        "a multi-word lead such as `missing required flag(s): --approved` keeps its lead words in the code",
        "no code contains a dashed token",
        "a text with a [snake_code] tag or a refused — clause keeps the code it had before",
        "a refused blind check, knowledge check or backlog add writes a row whose detail is not empty"
      ],
      "artifacts": [
        {
          "path": "packages/bee-rs/crates/bee/src/errors.rs",
          "substantive": "code_from_text has three rules before unclassified"
        },
        {
          "path": "packages/bee-rs/crates/bee/src/verbs/mod.rs",
          "substantive": "record_timing reads env_session_id"
        }
      ],
      "key_links": [
        "record_timing passes the resolved session to both timing_row and errors::cli_refusal"
      ],
      "prohibitions": [
        "No code comments",
        "No change to the fingerprint rule",
        "No change to the bee-error/1 row fields"
      ],
      "open_choices": [
        "Whether the surface reaches the rule by a new parameter on code_from_text or by a sibling function"
      ]
    },
    "trace": {
      "worker": null,
      "outcome": null,
      "files_changed": [],
      "deviations": [],
      "friction": null,
      "capped_at": null,
      "behavior_change": true
    }
  },
  {
    "id": "elc-2",
    "feature": "error-ledger-coverage",
    "title": "Make the hook fallback directory an input and isolate the adversarial hook tests",
    "lane": "standard",
    "role": "code",
    "status": "open",
    "deps": [
      "elc-1"
    ],
    "decisions": [
      "D4"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/adapter.rs",
      "packages/bee-rs/crates/bee/src/hooks/activity.rs",
      "packages/bee-rs/crates/bee/src/hooks/model_guard.rs"
    ],
    "read_first": [
      "docs/history/error-ledger-coverage/CONTEXT.md",
      "docs/history/error-ledger-coverage/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Per D4, in packages/bee-rs/crates/bee/src/hooks/adapter.rs split `read_hook_context` so a sibling takes the fallback directory as a parameter; `read_hook_context` keeps its signature and passes `std::env::current_dir()` (the line `let mut cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from(\".\"));`). In hooks/activity.rs test `empty_garbage_and_huge_stdin_exit_zero_and_leave_a_log_line` (the loop `ok(run_inner(&[], raw));`) and in hooks/model_guard.rs test `rows11_16_unparseable_and_non_object_stdin_fail_open` (the line `let (code, _stdout, stderr) = run_inner(&[], &stdin).expect(\"must decide natively\");`), send each row through a path that uses the test's own fixture root as the fallback directory, so no row reaches the repository store; add the smallest test-reachable entry in each hook module that does this, built on the sibling. Correct the false test comment that says rows without a cwd resolve no root. The production hook path keeps the process directory fallback. Prove it red then green, counting BOTH stores: the worktree's own `.bee/logs/hooks.jsonl` (in a linked worktree `resolve_roots` gives the worktree as the work root, so the leak lands there) and the main checkout's `/mnt/data/Projects/goglbe/beehive/.bee/logs/hooks.jsonl` (treat a missing file as 0 lines). First, before your edit, count both, run `cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee hooks::`, count again, and record that the sum grows. Then after the fix run the same and record that neither count changes. One commit.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee hooks::",
    "must_haves": {
      "why": "Two unit tests wrote 67 fake activity crash rows in 7 days into the real log, which hides real hook crashes.",
      "out_of_scope": [
        "errors.rs",
        "verbs/",
        "the hook log writer"
      ],
      "truths": [
        "cargo test --bin bee hooks:: grows the worktree or main hooks.jsonl before the fix and changes neither after it",
        "both adversarial tests still assert fail-open on every row",
        "a real hook invocation with no payload cwd still resolves the root from the process directory"
      ],
      "artifacts": [
        {
          "path": "packages/bee-rs/crates/bee/src/hooks/adapter.rs",
          "substantive": "a read_hook_context sibling that takes the fallback directory"
        }
      ],
      "key_links": [
        "read_hook_context delegates to the sibling with the process directory"
      ],
      "prohibitions": [
        "No code comments",
        "No change to resolve_roots",
        "No skip of log writes under cfg(test)"
      ],
      "open_choices": [
        "The name and placement of the test-reachable entry in each hook module"
      ]
    },
    "trace": {
      "worker": null,
      "outcome": null,
      "files_changed": [],
      "deviations": [],
      "friction": null,
      "capped_at": null,
      "behavior_change": false
    }
  },
  {
    "id": "elc-3",
    "feature": "error-ledger-coverage",
    "title": "Test session, code and slot coverage of CLI refusal rows",
    "lane": "standard",
    "role": "test",
    "status": "open",
    "deps": [
      "elc-1"
    ],
    "decisions": [
      "D1",
      "D2",
      "D3"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/errors.rs",
      "packages/bee-rs/crates/bee/src/verbs/mod.rs",
      "packages/bee-rs/crates/bee/src/verbs/blind/mod.rs",
      "packages/bee-rs/crates/bee/src/verbs/knowledge/check.rs",
      "packages/bee-rs/crates/bee/src/verbs/backlog.rs",
      "packages/bee-rs/crates/bee/src/verbs/knowledge/frame.rs"
    ],
    "read_first": [
      "docs/history/error-ledger-coverage/CONTEXT.md",
      "docs/history/error-ledger-coverage/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "As the independent tester of elc-1, judge the existing tests in errors.rs and verbs/mod.rs first (for example `errors_cli_refusal_carries_code_surface_feature_session_and_redacted_detail`, `errors_timing_row_carries_code_and_session`) and author only the gap. D1: through the session-taking sibling of `record_timing`, a session given from CLAUDE_CODE_SESSION_ID resolution lands on both rows; test `session_identity::resolve_env_session_id_from` order with a lookup closure (BEE_SESSION_ID wins when both are set); a session bound to feature A with the cwd in lane B gives feature A. D2: the third rule on real refusal texts (`cells finish: --report key \"deviations\" must be an array.` on surface `cells finish`; `missing required flag(s): --approved. Example: ...` keeps its lead words; `capCell: lane \"small\" cell \"x\" requires non-empty files_changed`); rule-1 and rule-2 texts keep their codes; an empty or symbol-only text stays unclassified; a dashed slug never appears in a code. Then replay: read the `detail` of every `unclassified` row of the main checkout's `/mnt/data/Projects/goglbe/beehive/.bee/logs/errors.jsonl` through the new rule in a test-only run or a scratch binary call, and record in the cap the number of distinct codes per surface; name any surface with more than 3. D3: one refused path of each of the three verbs leaves a non-empty refusal slot. Tests only; one commit.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee errors",
    "must_haves": {
      "why": "A code cell never certifies itself.",
      "out_of_scope": [
        "production code"
      ],
      "truths": [
        "each of D1, D2 and D3 has at least one test that fails on the pre-elc-1 code"
      ],
      "artifacts": [
        {
          "path": "packages/bee-rs/crates/bee/src/errors.rs",
          "substantive": "test cases for the third code rule"
        }
      ],
      "key_links": [
        "tests call code_from_text and record_timing, not copies of them"
      ],
      "prohibitions": [
        "No production code edits",
        "No code comments"
      ],
      "open_choices": []
    },
    "trace": {
      "worker": null,
      "outcome": null,
      "files_changed": [],
      "deviations": [],
      "friction": null,
      "capped_at": null,
      "behavior_change": false
    }
  },
  {
    "id": "elc-4",
    "feature": "error-ledger-coverage",
    "title": "Test hook fallback-directory isolation",
    "lane": "standard",
    "role": "test",
    "status": "open",
    "deps": [
      "elc-2"
    ],
    "decisions": [
      "D4"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/adapter.rs",
      "packages/bee-rs/crates/bee/src/hooks/activity.rs",
      "packages/bee-rs/crates/bee/src/hooks/model_guard.rs"
    ],
    "read_first": [
      "docs/history/error-ledger-coverage/CONTEXT.md",
      "docs/history/error-ledger-coverage/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "As the independent tester of elc-2, judge the existing adapter tests first and author only the gap: a test that sends a cwd-less malformed payload through the read_hook_context sibling with a temp fixture as the fallback directory and asserts the fixture's `.bee/logs/hooks.jsonl` got the malformed-payload gap row. Then re-run the repro: count the lines of both the worktree's `.bee/logs/hooks.jsonl` and the main checkout's `/mnt/data/Projects/goglbe/beehive/.bee/logs/hooks.jsonl` (missing file = 0), run `cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee hooks::`, count both again; record all four numbers in the cap proof. Tests only; one commit.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee hooks::",
    "must_haves": {
      "why": "A code cell never certifies itself.",
      "out_of_scope": [
        "production code"
      ],
      "truths": [
        "neither the worktree nor the main hooks.jsonl line count changes across the hooks:: run",
        "a test pins that the sibling logs into the given fallback root"
      ],
      "artifacts": [
        {
          "path": "packages/bee-rs/crates/bee/src/hooks/adapter.rs",
          "substantive": "a test of the fallback-directory sibling"
        }
      ],
      "key_links": [
        "the test calls the sibling elc-2 added"
      ],
      "prohibitions": [
        "No production code edits",
        "No code comments"
      ],
      "open_choices": []
    },
    "trace": {
      "worker": null,
      "outcome": null,
      "files_changed": [],
      "deviations": [],
      "friction": null,
      "capped_at": null,
      "behavior_change": false
    }
  },
  {
    "id": "elc-5",
    "feature": "error-ledger-coverage",
    "title": "Consolidate this feature's knowledge and write its delivery",
    "lane": "standard",
    "role": "writer",
    "status": "open",
    "deps": [
      "elc-1",
      "elc-2",
      "elc-3",
      "elc-4"
    ],
    "decisions": [
      "D1",
      "D2",
      "D3",
      "D4"
    ],
    "files": [
      "docs/knowledge/**",
      "docs/history/error-ledger-coverage/delivery.md"
    ],
    "read_first": [
      "docs/history/error-ledger-coverage/CONTEXT.md",
      "docs/history/error-ledger-coverage/plan.md",
      "docs/knowledge/areas/workflow-state/error-ledger.md"
    ],
    "affects_skills": [],
    "affects_specs": [
      "docs/knowledge/areas/workflow-state/error-ledger.md"
    ],
    "action": "Run the writer consolidation step on this feature: run `bee knowledge consolidate --feature error-ledger-coverage`. Update docs/knowledge/areas/workflow-state/error-ledger.md for D1 (session source) and D2 (the third code rule), and add the D4 test-root fact where hook tests are described. State that groups split at the merge: old rows keep `unclassified` and a null session, so a report across the merge shows one failure as two groups; measure with `bee report errors --since <merge time>`. Dedupe and trim, anchor each concept to the code it describes, never restate code, and write docs/history/error-ledger-coverage/delivery.md listing the concepts changed and why, one line each. Run `.bee/bin/bee knowledge check` green. One commit.",
    "verify": ".bee/bin/bee knowledge check",
    "must_haves": {
      "why": "docs/knowledge is the state layer; a concept that lags the code misleads the next reader.",
      "out_of_scope": [
        "code",
        "skills/"
      ],
      "truths": [
        "error-ledger.md states the three code rules and the session source",
        "docs/history/error-ledger-coverage/delivery.md lists every concept the feature changed"
      ],
      "artifacts": [
        {
          "path": "docs/history/error-ledger-coverage/delivery.md",
          "substantive": "the feature's delivery record"
        }
      ],
      "key_links": [
        "the delivery lands in the same merge as the code"
      ],
      "prohibitions": [
        "No restating of code in area concepts",
        "No code comments"
      ],
      "open_choices": []
    },
    "trace": {
      "worker": null,
      "outcome": null,
      "files_changed": [],
      "deviations": [],
      "friction": null,
      "capped_at": null,
      "behavior_change": false
    }
  },
  {
    "id": "elc-6",
    "feature": "error-ledger-coverage",
    "title": "Check the knowledge delivery against the code",
    "lane": "standard",
    "role": "test",
    "status": "open",
    "deps": [
      "elc-5"
    ],
    "decisions": [
      "D1",
      "D2",
      "D3",
      "D4"
    ],
    "files": [
      "docs/knowledge/areas/workflow-state/error-ledger.md",
      "docs/history/error-ledger-coverage/delivery.md"
    ],
    "read_first": [
      "docs/history/error-ledger-coverage/CONTEXT.md",
      "docs/history/error-ledger-coverage/delivery.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "As the independent checker of elc-5, run a parity and pointer check: every concept named in docs/history/error-ledger-coverage/delivery.md exists, each anchor path in the changed concepts exists, and docs/knowledge/areas/workflow-state/error-ledger.md states the three code rules in the order code_from_text in packages/bee-rs/crates/bee/src/errors.rs applies them and the session source record_timing in packages/bee-rs/crates/bee/src/verbs/mod.rs uses. Fix only a wrong or missing statement in those two files. Run `.bee/bin/bee knowledge check` green. One commit, or none when nothing needs a fix.",
    "verify": ".bee/bin/bee knowledge check",
    "must_haves": {
      "why": "A docs cell never certifies itself.",
      "out_of_scope": [
        "code"
      ],
      "truths": [
        "error-ledger.md matches code_from_text rule order and the record_timing session source"
      ],
      "artifacts": [
        {
          "path": "docs/knowledge/areas/workflow-state/error-ledger.md",
          "substantive": "concept in parity with the code"
        }
      ],
      "key_links": [
        "delivery.md names the concepts the checker read"
      ],
      "prohibitions": [
        "No code edits",
        "No code comments"
      ],
      "open_choices": []
    },
    "trace": {
      "worker": null,
      "outcome": null,
      "files_changed": [],
      "deviations": [],
      "friction": null,
      "capped_at": null,
      "behavior_change": false
    }
  }
]
```

## Test matrix

- Happy: Claude Code shell, refused verb → row has session and feature. Pass when `session` equals `CLAUDE_CODE_SESSION_ID`.
- Edge: both `BEE_SESSION_ID` and `CLAUDE_CODE_SESSION_ID` set → `BEE_SESSION_ID` wins. Pass when `session` equals the `BEE_SESSION_ID` value.
- Edge: refusal text with `[code]` or `refused — ` → code unchanged from before. Pass when the code equals the pre-change value.
- Error: empty or symbol-only refusal text → `unclassified`. Pass when code is `unclassified`.
- Edge: a session bound to feature A runs a refused verb from lane B's worktree. Pass when the row feature is A (factory-p0b D6 order, now reachable from a Claude Code shell).
- Edge: a refusal text that names a dashed feature slug. Pass when the code holds no dashed token.
- Same scenario on base and head: `cargo test --bin bee hooks::`. Pass when the base grows the worktree or main hook log and head grows neither.
- Live, after merge: `bee report errors --since <merge time>`. Pass when the refused verb row has session, feature and a code that is not `unclassified`.

## Open Questions

(none)

## Out of scope

- The eval upkeep run (P1), clusters (P2) and scorers (P3).
- Rewriting old rows in `errors.jsonl` and `hooks.jsonl`.
- Other tests that may write into the real store outside `hooks::`; the delivery names any found.
