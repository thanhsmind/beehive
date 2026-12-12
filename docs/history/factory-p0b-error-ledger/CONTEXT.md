# factory-p0b-error-ledger — Context

## Feature Boundary

This is phase P0b of the factory plan (`docs/history/research/warp-self-improving-factory-plan.md` § "Gap 2 design — P0b error ledger", PBI `p-2840f04f`, spec-drop sup-20261212-098d:r5). bee records each error event during work in one row shape, `bee-error/1`, in `.bee/logs/errors.jsonl`, and `bee report errors` reads it. It uses no LLM. Phase P0 (cost numbers) is a separate feature, `factory-p0-numbers`.

## What exists today

- `record_timing` (`verbs/mod.rs:205`) writes `{ts, cmd, ms, ok, feature}` to `.bee/logs/timings.jsonl`. It has no refusal code and no text. `feature` resolves only through a bound session (`timing_feature`, `verbs/mod.rs:214`), so 5805 of 5817 `ok:false` rows have no feature. On 2026-12-12 the top failing verbs were `cells finish` 1127, `cells add` 528, `dispatch prepare` 485, `state gate` 408, `close` 372, `worktree merge` 316, `state route` 264, `dispatch authorize` 255, `cells leader-check` 217, `decisions log` 213, `gate preview` 177, `state set` 175.
- Refusal text is printed at many sites. There is no single refusal emitter. Some refusals carry a bracketed code (`[handoff_due]`, `verbs/handoff_door.rs:87`); cells refusals use `capCell: cell "<id>" refused — ` (`verbs/cells/handlers_close.rs:261`) and `Fail::Thrown`.
- Hook denials of the worker guard (`hooks/worker_guard.rs:501-514`) and the supply-chain hook (`hooks/supply_chain/mod.rs:187,221`) write no row. The model guard writes a `deny` row to `.bee/logs/hooks.jsonl` (`hooks/model_guard.rs:1920`). Hook crashes write `{ts, hook, source?, error}` there (`hooks/adapter.rs:230`).
- `hooks/activity.rs` maps PostToolUseFailure to a working state and stores no error.
- Stop hook blocks go out through `encode_block` (`hooks/session_close/mod.rs:194,243,254`) with no row.
- `verbs/feedback.rs:544` `has_secret` detects secret-shaped text. There is no redactor.

## Locked Decisions

- D1: One module, `errors` (crate level, so hooks and verbs share it), owns the row type and the one writer. The row is a typed struct `ErrorEvent` with a `Source` enum: `cli-refusal`, `guard-deny`, `hook-crash`, `tool-failure`, `worker-status`, `job-stall`, `detector`, `stop-block`. Fields: `schema` (`bee-error/1`), `ts`, `source`, `code`, `surface`, `fingerprint`, `feature`, `cell`, `session`, `role`, `job`, `detail`. A field that is not known is `null`, never a guess.
- D2: `fingerprint` is the first 12 hex characters of sha256 over `source`, `code` and `surface`, joined with a NUL byte. Events with one fingerprint are one failure.
- D3: `detail` holds at most 200 characters. The writer replaces each whitespace-separated token that `has_secret` flags with `[redacted]`. A row never holds tool input or file content.
- D4: The writer `errors::record(root, &ErrorEvent)` appends one line to `.bee/logs/errors.jsonl`. It is fail-open: a write error never changes the exit code or output of the caller.
- D5: CLI refusals. A refusal emitter calls `errors::note_refusal(text)`, which stores the text in a process-wide slot. `record_timing` with `ok:false` takes the slot and writes one `cli-refusal` row: `surface` is the verb (`cmd`), `code` comes from the text by one pure function: the first `[snake_code]` in the text; else the first `refused — <words>` clause reduced to a slug of at most 6 words with ids, numbers, quotes and paths removed; else `unclassified`. A failing verb with an empty slot still writes a row with code `unclassified`, so the reader can measure coverage. The timing row gains `code` and `session`.
- D6: Feature resolution for timing and error rows: the bound session first; else the lane of the granted worktree that holds the current directory; else `null`.
- D7: The refusal emitters of the 12 top failing verbs (list above) call `note_refusal`. Other emitters may call it; the `unclassified` share in `bee report errors` shows what is left.
- D8: Hook sites with no store today write rows: write-guard deny, worker-guard deny, supply-chain deny (`guard-deny`, `code` = the guard rule or the deny kind, `surface` = the hook name); PostToolUseFailure (`tool-failure`, `code` = an error class, `surface` = the tool name, `detail` = the first 200 redacted characters of the error string only); Stop hook blocks (`stop-block`, `code` = the block kind). Herded worker results other than done (`worker-status`: blocked, question, handoff, parked, noop) write a row with `job`, `cell`, `feature` and `role` when known.
- D9: No store is written twice. `bee report errors` reads `.bee/logs/hooks.jsonl` crash rows (`hook-crash`) and model-guard deny rows (`guard-deny`), `.bee/supervisor/events.jsonl` (`detector`) and job records with a stall status (`job-stall`), and turns them into `bee-error/1` rows at read time.
- D10: `bee report errors [--since <7d|48h|ISO>] [--by fingerprint|feature|role|source] [--limit N] [--json]` is a new member of the `report` group. Per group it shows count, first seen, last seen, features touched, the code and surface, and a `recovered` count: a `cli-refusal` followed by an `ok:true` timing row of the same verb in the same session inside 10 minutes. It also prints the `unclassified` share and the share of `cli-refusal` rows that carry a feature. Default: `--by fingerprint`, `--limit 10`.
- D11: `bee feedback collect` reads `.bee/logs/errors.jsonl` as one more source. Each fingerprint becomes one candidate; its frequency is the row count; `source` is `errors.jsonl#<fingerprint>`.

### Agent's Discretion

Module and helper names, the slot type, the exact text layout of `bee report errors`, and test helper names.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/hook-runtime/hook-runtime-the-worker-outward-guard.md | suspect | Owns the guard family that gains deny rows. |
| docs/knowledge/areas/workflow-state/outcome-scorecard.md | confirmed | The sibling report verb and its "not recorded" rule. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/verbs/mod.rs` | `record_timing`, `timing_row`, `timing_feature`. |
| `packages/bee-rs/crates/bee/src/hooks/adapter.rs` | `append_hook_log`, `log_crash`, `encode_block`. |
| `packages/bee-rs/crates/bee/src/hooks/worker_guard.rs` | Worker guard denials. |
| `packages/bee-rs/crates/bee/src/hooks/supply_chain/mod.rs` | Supply-chain denials. |
| `packages/bee-rs/crates/bee/src/hooks/activity.rs` | PostToolUseFailure handling. |
| `packages/bee-rs/crates/bee/src/verbs/feedback.rs` | `has_secret`, feedback sources. |
| `packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs` | The model for one `report` member: its own `try_native`, parse and run. |

## Outstanding Questions

None.

## Deferred Ideas — trigger `errors-jsonl-passes-50-mb-then-add-a-rot__fe8f9d56`

- A rotation or size cap for `errors.jsonl`. Trigger: the file passes 50 MB (`errors-jsonl-passes-50-mb-then-add-a-rot__fe8f9d56`).
