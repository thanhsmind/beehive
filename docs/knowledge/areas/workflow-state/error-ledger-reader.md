---
type: bee.area
title: Workflow State — the error ledger reader (`bee report errors` and the errors.jsonl source of `bee feedback collect`)
description: "Why `bee report errors` rebuilds hook crashes, model-guard denies, detector events and stalled jobs as bee-error/1 rows at read time instead of writing them twice, how a refusal counts as recovered, and how `bee feedback collect` turns each fingerprint into one candidate."
tags: [workflow-state, error-ledger, report, feedback]
timestamp: 2026-12-12
bee:
  id: workflow-state-error-ledger-reader
  lifecycle: active
  areas: [workflow-state]
  decisions: ["factory-p0b-error-ledger D9, D10, D11 (docs/history/factory-p0b-error-ledger/CONTEXT.md)", "factory-p1-eval-upkeep D6, D7 (docs/history/factory-p1-eval-upkeep/CONTEXT.md)", verify-results D11 (docs/history/verify-results/CONTEXT.md)]
  sources: [docs/history/factory-p0b-error-ledger/CONTEXT.md, docs/history/factory-p0b-error-ledger/plan.md]
  authoritative_for: "workflow-state: how the error ledger is read, grouped and fed to feedback"
  anchors: [packages/bee-rs/crates/bee/src/verbs/report_errors.rs, packages/bee-rs/crates/bee/src/verbs/backlog.rs, packages/bee-rs/crates/bee/src/verbs/fix_at.rs, packages/bee-rs/crates/bee/src/verbs/eval_group.rs, packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs, packages/bee-rs/crates/bee/src/verbs/config.rs, packages/bee-rs/crates/bee/src/verbs/feedback.rs, packages/bee-rs/crates/bee/src/errors.rs, packages/bee-rs/crates/bee/src/verbs/knowledge/report.rs, packages/bee-rs/crates/bee/tests/critical_signatures.rs]
  verified_at: 2026-12-12
---

# Workflow State — the error ledger reader

Read when: `bee report errors` shows a count you cannot place, a hook crash or stalled job is missing from the ledger file, or `bee feedback collect` lists an `errors.jsonl#<fingerprint>` candidate.

## Boundaries

- The ledger file `errors.jsonl` (in the logs directory of the store) holds only what the writers in `errors.rs` record. Hook crashes and model-guard denies already live in `hooks.jsonl`, detector events in the supervisor's `events.jsonl`, stalls in each job's `job.json` (`last_status` is `stalled`). `bee report errors` converts those to `bee-error/1` rows at read time, so no fact is stored twice and the verb writes only its timing row. A guess: a stalled job carries no stall time, so its row uses the job's `created_at`.
- Rows built at read time use fixed codes (`hook_crash`, `model_guard_deny`, the detector signal, `stalled`) and a surface of the hook or source name. Grouping by fingerprint therefore separates hooks, not crash messages.
<!-- bee:not-a-deferral: this line states how bee report errors counts a recovered refusal now; it promises no later work -->
- `recovered` needs the same verb and the same non-null session in a later `ok:true` timing row inside ten minutes. A refusal with no session never counts as recovered, because matching two unknown sessions would credit another person's success.
<!-- /bee:not-a-deferral -->
- The `unclassified` share and the share of `cli-refusal` rows carrying a feature are printed so the reader sees how much of the ledger it cannot explain; they are coverage numbers, not a verdict.
- `--by pattern` tags each row whose `detail` text matches a critical pattern's `bee.signature` regex with that pattern's id, and counts one event once by its event id (`id` on a ledger or detector row). Real `bee-error/1` ledger rows carry no id, so `bee report errors` (every grouping, not only `--by pattern`) drops a no-id ledger row only when it is byte-equal to an earlier one (an exact replay) and drops an id row only when its id repeats. `error_rows`, which eval and upkeep read, keeps every row: their fixtures write identical rows as separate events. A row with no id is otherwise never merged with another: merging on (ts, source, code, surface, detail) once dropped 2600 distinct detector and hook-crash rows from `--by origin`. Rows with no `detail`, or no match, group under `(none)`. A pattern whose signature does not compile is skipped, not an error; `critical_signatures.rs` is what proves every critical pattern compiles, matches its `signature_sample` and matches no other pattern's sample. A critical pattern is one of three things, and `critical_signatures.rs` checks which: a `signature` regex whose `signature_sample` is verbatim text at `signature_source`; `signature_kind: behavioral` naming an existing cargo test in `regression_test`; or a row marked unguarded in `docs/history/verify-results/reports/vr-6-review.md`. A `behavioral` pattern may also carry `signature`, `signature_sample` and `signature_source` (all three or none) when the product prints a stable line on a recurrence and the named test exercises that path; each kind keeps its own checks, so the signature is held to the same sample and source rules. Every signature, of any kind, must match text in non-test product source (`packages/bee-rs/crates/*/src` outside `#[cfg(test)]` modules and `tests.rs`, plus `scripts/*.sh`, with a format placeholder read as filled in), so text that only a test helper prints can never count as a signature; the sample's `signature_source` may still be a test file that captures real product output. Never invent a slug or a template sample for a lesson with no printed text; the recurrence measure in `knowledge report` still matches by substring, so a regex signature is read there only by the error reader.
- `--by origin` answers who should fix a row, not what failed: guard denials form their own `guard_denied` group so a correct refusal is never read as a crash, `hook-crash` and `detector` rows stay framework, and a code that names a missing input or spec is requirement whatever its source. A `tool-failure` is framework only when its surface is `bee`-prefixed, otherwise environment: a guess that the surface names the tool that failed, wrong for a tool that wraps a bee call. Groups also list the critical pattern ids their rows matched.
- `bee backlog fix-at close` replays the group's recorded `guard_cmd` (the one on its latest close row) and refuses a different `--guard-cmd`; the close row records `replay_exit`. A group that never had a close has no recorded command, so the first close still takes `--guard-cmd` from the caller and runs it green: a rejected option was a finding-row field, which needs a new `backlog add` flag and registry entry. `--kept` on a rejudge group closes with no replay.

## Feedback

`feedback collect` reads only `errors.jsonl` (the read-time sources stay in `report errors`). Each fingerprint becomes one `friction` candidate whose `source` is `errors.jsonl#<fingerprint>` and whose `count` is the row count, so ranking frequency equals the row count. A ledger line that is not JSON adds to `skipped`.

`bee upkeep due --kind eval` counts error events through `report_errors::error_event_times`, which returns the timestamps of the same merged row set `report errors` prints. A second reader of the sources would let the eval threshold and the report disagree, so the sources stay read in one place.

## Eval run

`bee eval run` (`eval_group.rs`) is the one deterministic step of the eval upkeep: it takes the merged rows from `report_errors::error_rows`, so it never reads the four sources itself, and groups the window after the newest `eval-upkeep` audit row by fingerprint. `new` means no earlier `.bee/eval/*.json` report lists the fingerprint; `filed` means a backlog PBI title or condition of satisfaction contains it, which is how a candidate stops being a candidate once the skill files it. It writes only the report and the audit row; `--dry-run` writes neither. It runs with `eval.enabled` false because the flag gates the schedule, not the measurement. The report stamp has second resolution and the file is created with create-new, so two runs in one second refuse instead of overwriting; the second run's window would otherwise start at the audit row of a report it could not write. The kind, its reasons and the L1 bound are in [eval-upkeep.md](eval-upkeep.md).

## Pitfalls

- Adding a flag to `report errors` changes the distinct flag-name count pinned in `catalog.rs`; `--by` was the only new name, so the pin moved once.
- A new command name lengthens the session preamble's command-surface section; it sat 6 characters over its budget when `report errors` landed, so the budget constant was raised once, as an earlier verb did.
- The registry payload has no generator in this tree; the entry is edited in `registry_payload.json` and checked by the registry tests.
- `eval run` added no new flag name (`--json` and `--dry-run` already existed), so the `catalog.rs` pin did not move; the entry did need hand edits in `registry_payload.json` for `eval.run`, and the `audit.log` and `upkeep.due` enums there list kinds by hand.
- `bee upkeep due` counts error events for the `eval` item through `error_event_times` in `report_errors.rs`, the same merged read set; a second reader of the four sources would drift from this verb's count. `bee config set` refuses `eval.l1_min_hours` below 24 (`eval_refusal` in `config.rs`), so the L1 token bound cannot be loosened by a config write.
- A pattern counts toward the 52-pattern BEE-03 figure only with a signature that matches printed product text, a named regression test and passing positive and negative replays; the per-pattern ledger is `docs/history/verify-results/reports/bee03-table.json`, pinned against the frontmatter by `critical_signatures.rs`. An unclosable pattern keeps its place in the denominator with a status and reason, and a signature that matches only test text is never written for it.
- The hand-written test-module cut in `critical_signatures.rs` is a guess at rustc's token rules, so a new literal form can move a cut and the failure is silent: a cut that ends too early lets test-only text satisfy a signature, one that runs on hides product text. Two forms did this and are fixed: a char literal after an escaped quote char (`'\'','}'`), and a C raw string (`cr#"a"}"#`). To check a change to the scan, run the module-end oracle (a `proc-macro2` token read of every `.rs` file under `packages/bee-rs/crates`) in a scratch crate outside the repo; the repo keeps no `proc-macro2` dependency for it. The per-run counts are in `docs/history/verify-results/reports/vr-56.md`.
