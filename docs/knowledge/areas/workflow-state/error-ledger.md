---
type: bee.area
title: Workflow State — the error ledger (the bee-error/1 row and its eight sources; the fingerprint and code rules)
description: "What a bee-error/1 row in errors.jsonl holds, which of the eight sources are written and which are rebuilt at read time, how the fingerprint and the refusal code are derived, and what `bee report errors` prints."
tags: [workflow-state, error-ledger, bee-error, fingerprint, refusal, report]
timestamp: 2026-12-13
bee:
  id: workflow-state-error-ledger
  lifecycle: active
  areas: [workflow-state]
  required_context: [areas/workflow-state/overview.md]
  decisions: ["factory-p0b-error-ledger D1, D2, D3, D4, D5, D8, D9, D10 (docs/history/factory-p0b-error-ledger/CONTEXT.md)", "error-ledger-coverage D1, D2, D3, D4 (docs/history/error-ledger-coverage/CONTEXT.md)"]
  sources: [docs/history/factory-p0b-error-ledger/CONTEXT.md, docs/history/factory-p0b-error-ledger/plan.md, packages/bee-rs/crates/bee/src/errors.rs, packages/bee-rs/crates/bee/src/verbs/report_errors.rs, packages/bee-rs/crates/bee/src/verbs/mod.rs, packages/bee-rs/crates/bee/src/session_identity.rs]
  authoritative_for: "workflow-state: the bee-error/1 row shape, the eight error sources, the fingerprint rule, the refusal code extraction rule"
  anchors: [packages/bee-rs/crates/bee/src/errors.rs, packages/bee-rs/crates/bee/src/verbs/report_errors.rs, packages/bee-rs/crates/bee/src/verbs/mod.rs, packages/bee-rs/crates/bee/src/verbs/blind/mod.rs, packages/bee-rs/crates/bee/src/verbs/knowledge/frame.rs, packages/bee-rs/crates/bee/src/verbs/backlog.rs, packages/bee-rs/crates/bee/src/session_identity.rs]
  verified_at: 2026-12-13
---

# Workflow State — the error ledger

Read when: you open `errors.jsonl` in the logs directory of the store and need to know what a row means, why two rows share a fingerprint, where a `code` came from, or why a source you expect is not in the file.

## Purpose

Before the ledger, a failed verb left only a timing row (`ok:false`, no reason), and most guard and hook denials left nothing. The ledger gives every error event one shape so a reader can count failures by cause without an LLM and without parsing prose. The reader side (grouping, `recovered`, feedback) is in [error-ledger-reader.md](error-ledger-reader.md); this concept owns the row and the rules that fill it.

## The row

One JSON object per line, schema `bee-error/1` (factory-p0b-error-ledger D1). The fields are `schema`, `ts`, `source`, `code`, `surface`, `fingerprint`, `feature`, `cell`, `session`, `role`, `job` and `detail`. A field the writer does not know is `null`, never a guess, so a `null` feature means "unknown", not "no feature". The typed struct and the one writer live in the crate-level `errors` module so hooks and verbs share them; find the field list there, not here.

- `detail` keeps at most 200 characters, and each whitespace-separated token that the feedback secret detector flags becomes `[redacted]`. A row never holds tool input or file content (D3).
- The writer is fail-open: a failed append never changes the exit code or output of the caller (D4). A missing row is therefore possible after a disk error; it never means the action was blocked.
- Hook-side writers skip a root that has no `.bee` directory, so a hook fired from a scratch directory creates no store.
- A row written with no `job` takes it from `BEE_HERDING_JOB_ID` when a herded worker's environment sets it (factory-p3-scorers D1). The writer cannot know the cell, so the reader maps a row's `job` to `cell`, `role` and `feature` through the job record in the mailbox when the row lacks them; old rows stay as written, and a job id with no record leaves the row as it is. `cell` on a row therefore means "the cell of the herded job", which is how a check ties ledger rows to a cell.

## The eight sources

`source` is one of eight kebab-case names (D1). Five are written when the event happens (D8, D5); three exist only as rows `bee report errors` builds at read time (D9), so no fact is stored twice.

| Source | Written to `errors.jsonl`? | `surface` | `code` |
|---|---|---|---|
| `cli-refusal` | yes, by the timing writer when a verb ends `ok:false` | the verb | extracted from the refusal text (see below) |
| `guard-deny` | yes for the write guard, worker guard and supply-chain hook; the model guard's deny rows stay in `hooks.jsonl` and are converted at read time | the hook name | the guard rule or deny kind |
| `tool-failure` | yes, from PostToolUseFailure | the tool name | an error class |
| `stop-block` | yes, from a Stop hook block | `Stop` | the block kind |
| `worker-status` | yes, for a herded result that is not done | `herding result` | the status |
| `hook-crash` | no, read from `hooks.jsonl` | the hook | fixed `hook_crash` |
| `job-stall` | no, read from each job record with a stalled status | `herding job` | fixed `stalled` |
| `detector` | no, read from the supervisor's `events.jsonl` | `supervisor` | the detector signal, dashes as underscores |

`guard-deny` is the one source that is both: the same source name covers rows written by three hooks and rows converted from the model guard. A count by `source` mixes them; group by fingerprint to tell them apart.

`worker-status` covers only the results a run actually parses. Subagent return tokens that no code reads (`HANDOFF`, `PARKED`, `NOOP`) have no row of their own; a herded `PARKED` arrives as a `question` result.

## The fingerprint rule

`fingerprint` is the first 12 hex characters of sha256 over `source`, `code` and `surface`, joined with a NUL byte (D2). Events with one fingerprint are one failure: the same cause on the same surface. Time, session, feature and detail are left out on purpose so a failure that spreads across features still groups together. The cost is that two different causes that fall into one `code` on one `surface` share a fingerprint; the `unclassified` code makes that worst, which is why its share is printed.

## The refusal code rule

A refusal emitter stores its text in a process-wide slot, and the timing writer takes the slot when the verb ends `ok:false` and writes one `cli-refusal` row (D5). The code comes from that text by one pure function, in this order:

1. The first bracketed snake-case code in the text, such as a `handoff_check` style tag. An upper-case bracketed code is lowercased.
2. Else the clause after `refused — `, cut at the first sentence or colon boundary, with quoted spans removed and only alphabetic words kept (so ids, numbers and paths drop out; a dashed word stays, its dashes turned to underscores), at most six words, joined by underscores.
3. Else, unless the text holds a `refused — ` mark, the text after a leading `<label>: ` (D2 of error-ledger-coverage). The label is dropped only when it equals the verb (with or without a `bee ` prefix) or is one identifier token; a multi-word lead such as `missing required flag(s)` stays as part of the clause. The clause cut, quote removal and six-word limit of rule 2 apply, and any token with a dash is dropped so a feature or cell slug never enters a code. The surface is an input to the function for this rule.
4. Else `unclassified`: the slot is empty or holds no plain word.

The timing row and the ledger row take the session from the shared session resolver (all four session variables, not `BEE_SESSION_ID` alone), so a Claude Code shell gets a session on both (D1). Before this, a Claude Code shell exported no `BEE_SESSION_ID`, so nearly every refusal row had a null session, no bound feature, and could never count as `recovered`. `blind check`, `backlog add` and every failing knowledge verb fill the slot at their refusal exit (D3). A failing verb with an empty slot still writes a row coded `unclassified`. This is deliberate: it lets the reader measure how many refusals no emitter has described yet, instead of hiding them. An emitter that returns a JSON result with a `reason` is folded into the bracketed form so rule 1 catches it. Feature for the row comes from the bound session first, then from the worktree lane that holds the current directory, else `null` (D6).

**Groups split at the merge.** Rows written before error-ledger-coverage keep `unclassified` and a null session; rows after it carry a real code and a session. The fingerprint hashes the code, so one failure appears as two groups in a report that spans the merge. Do not read that as a new failure or as a drop in volume: measure with `bee report errors --since <merge time>`. Old rows are not rewritten.

Guard denials use a sibling rule: an upper-case token in the text, else a bracketed code, else the leading words of the denial; a hook may pass its own code when its text names none.

## `bee report errors`

`bee report errors [--since <7d|48h|ISO>] [--by fingerprint|feature|role|source] [--limit N] [--json]` reads the written file plus the three read-time sources and prints one line per group (D10). Defaults: `--by fingerprint`, `--limit 10`. Each group shows count, first and last seen, features touched, code and surface, and a `recovered` count. The report also prints the `unclassified` share and the share of `cli-refusal` rows that carry a feature. It is read-only apart from its own timing row. How `recovered` is decided and why a refusal with no session never counts is in [error-ledger-reader.md](error-ledger-reader.md).

## Test builds and a real ledger

Until 2026-12-25 a `cfg(test)` build of the writer appended only when the root lies under the canonical `std::env::temp_dir()` (error-ledger-test-isolation D1). Before this, unit tests that ran the worker guard with no payload `cwd` resolved the root to the checkout running `cargo test` and wrote guard-deny rows into its real ledger; the eval loop then read them as worker friction (proposal `f614d2cac829`). A test that asserts on ledger rows therefore needs a temporary root; a row under any other root is dropped silently in test builds only. That test-only code went with the unit tests. The release binary writes for any root. Existing polluted rows are not cleaned (D3).

## Rejected options

- **Keep reading timing rows only.** Rejected because a timing row has no refusal text and, before D6, most failing rows had no feature.
- **Copy hook crashes, model-guard denies, detector events and stalls into `errors.jsonl` as well.** Rejected (D9): two copies would disagree the first time one writer changed, so those rows are derived at read time.
- **Fix it in `worker_guard` only.** Rejected: any hook or verb test that resolves the checkout as root would still write; the gate sits at the single writer.
- **Hash the whole message for the fingerprint.** Rejected because refusal text carries ids and paths, so every occurrence would be its own group.

## Pointers (implementation)

- Row type, the eight sources, fingerprint, redaction, code extraction and the writers: `packages/bee-rs/crates/bee/src/errors.rs` (`ErrorEvent`, `fingerprint`, `code_from_text`, `record`).
- Where a failed verb becomes a `cli-refusal` row and where the refusal slot is filled and taken: `packages/bee-rs/crates/bee/src/verbs/mod.rs` (`record_timing`, `record_timing_for`, `timing_feature`); `record_timing` takes the session from `packages/bee-rs/crates/bee/src/session_identity.rs` (`env_session_id`).
- Read-time sources, grouping and output: `packages/bee-rs/crates/bee/src/verbs/report_errors.rs`.
- Rows written by hooks, and the guard-side rules: [hook-runtime-the-worker-outward-guard.md](../hook-runtime/hook-runtime-the-worker-outward-guard.md).
