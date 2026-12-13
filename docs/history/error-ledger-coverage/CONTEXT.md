# error-ledger-coverage — CONTEXT

Class: bugfix. Lane: standard. Source: owner request 2026-12-13 ("làm"), after a read of `bee report errors --since 7d`.

## Problem

The error ledger (factory-p0b-error-ledger) runs, but three gaps make its numbers weak. The P0b exit check needs at least 95 % of `cli-refusal` rows with `code` and `feature`.

Evidence from `bee report errors --since 7d` on 2026-12-13 in the main checkout:

- 74 of 401 events (18.5 %) have code `unclassified`.
- 39 of 112 `cli-refusal` rows (34.8 %) carry a feature.
- Every group shows `recovered 0`.
- Fingerprint `519bf131820d` (source `hook-crash`, surface `activity`) has 67 rows. Each row says "unusable payload — no session_id (hook_event_name \"\")".

## Root causes found

- G1 (session): `record_timing` in `verbs/mod.rs` reads only `BEE_SESSION_ID`. A Claude Code shell exports `CLAUDE_CODE_SESSION_ID` and no `BEE_SESSION_ID`. Thus 105 of 112 `cli-refusal` rows have `session: null`. With no session, `timing_feature` finds no bound feature, and `recovered` can never count (it needs the same non-null session). `session_identity::env_session_id()` already resolves the four session variables in order.
- G2 (code): `code_from_text` knows two shapes: a `[snake_code]` tag and a `refused — ` clause. Most refusal texts in the 7-day window use a third shape, `<verb>: <reason>` or `<reason>` (for example `cells finish: --report key "deviations" must be an array.`). The emitter calls `note_refusal`, but the text matches no rule, so the code is `unclassified`. Some verbs (`blind check`, `knowledge check`, `backlog add`) fail with an empty slot.
- G3 (activity crash): no host sends these payloads. Two unit tests send them: `empty_garbage_and_huge_stdin_exit_zero_and_leave_a_log_line` in `hooks/activity.rs` and `rows11_16_unparseable_and_non_object_stdin_fail_open` in `hooks/model_guard.rs`. Each calls `run_inner` with stdin that has no usable `cwd`. `read_hook_context` in `hooks/adapter.rs` then falls back to the process current directory. In a test run that directory is the crate directory, so `resolve_roots` finds the repository and the hooks write to its `.bee/logs`. Repro: `cargo test --release --bin bee hooks::` moved the main `.bee/logs/hooks.jsonl` from 4442 to 4454 lines (4 activity crash rows, 3 activity gap rows, 5 model-guard gap rows). The test comment "the rows without a cwd resolve no root" is false. The process-directory fallback is correct for a real host, which starts the hook in the project directory.

## Read set

- docs/knowledge/areas/workflow-state/error-ledger.md — the row, the eight sources, the code rule.
- docs/knowledge/areas/workflow-state/error-ledger-reader.md — `recovered`, the report and the feedback source.
- docs/history/factory-p0b-error-ledger/CONTEXT.md — the locked D1–D11 this feature touches.
- packages/bee-rs/crates/bee/src/errors.rs — `code_from_text`, `note_refusal`, `cli_refusal`.
- packages/bee-rs/crates/bee/src/verbs/mod.rs — `record_timing`, `resolve_feature`.
- packages/bee-rs/crates/bee/src/session_identity.rs — `env_session_id`.
- packages/bee-rs/crates/bee/src/hooks/adapter.rs — `read_hook_context`, `resolve_roots`.

## Decisions

- D1: The timing writer takes the session from `session_identity::env_session_id()`, not from `BEE_SESSION_ID` alone. The timing row and the `cli-refusal` row get the same value. Feature resolution (factory-p0b D6) does not change; it now gets a session to resolve.
- D2: `code_from_text` gets the surface as an input and a third rule before `unclassified`: drop a leading `<label>: ` only when the label equals the surface or is one identifier token; take the first clause; apply the same word filter and six-word limit as the `refused — ` rule, and also drop dashed tokens so a feature or cell slug never enters a code. `unclassified` then means "the slot is empty or holds no plain word". This touches factory-p0b D5 (the rule list) and keeps its order: rules 1 and 2 win first. The timing row code and the ledger row code stay equal.
- D3: The verbs that fail with an empty slot in the 7-day window (`blind check`, `knowledge check`, `backlog add`) fill the refusal slot: `blind check` through `note_emitted_refusal` (its typed refusal gives a rule-1 code), the others through `note_refusal` at their refusal exit.
- D4: The fallback directory becomes an input. `read_hook_context` keeps its behavior and calls a sibling that takes the fallback directory as a parameter. The two tests send their rows through that sibling with a temp fixture as the fallback, so a test run adds no row to the repository `.bee/logs`. The production fallback (process current directory) does not change. The hook log writer does not change.

## Out of scope

- New error sources, the eval upkeep run (P1) and the scorers (P3).
- Old rows in `errors.jsonl` and `hooks.jsonl`. They stay as written.

## Proof

- Unit tests for D1 and D2 in `errors.rs` and `verbs/mod.rs`, red before the fix.
- D4: run the leaking test and show that the main `.bee/logs/hooks.jsonl` line count does not change.
- Live check after merge: one refused verb from a Claude Code shell writes a row with a session, a feature and a code that is not `unclassified`.
