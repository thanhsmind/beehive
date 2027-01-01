---
type: bee.area
title: "Bee Herding — the rounds of a cell across runs, and the `signal:` line after a run"
description: "Why a Paseo run closes its wave-ledger row, what `bee cells rounds` counts and never counts, when `signal: enough_evidence`, `progress`, `same_cause` or `stalled` prints, where that signal is wrong or silent, and the keys `adaptive.signal` and `adaptive.model_trial`."
timestamp: 2027-01-01
bee:
  id: bee-herding-cell-rounds-and-the-next-step-signal
  lifecycle: active
  areas: [bee-herding]
  required_context: [areas/bee-herding/overview.md]
  decisions: [adaptive-execution D1 48dc2ce8 (a Paseo and a claude-session run append the completion row), adaptive-execution D2 8694bdaf (the rounds of a cell are a read-time fold), adaptive-execution D3 5cba5d2c (one advisory signal line), adaptive-execution D4 3668e624 (the signal may only raise the lane question), "adaptive-execution D5 8f4d9de2 (the model trial, off by default)", adaptive-execution D6 dcbd3965 (adaptive.signal off removes the signal and the trial)]
  sources: [docs/history/adaptive-execution/CONTEXT.md, docs/history/adaptive-execution/evidence/ax-1-live-ledger.md, docs/history/adaptive-execution/evidence/ax-3-made-folder-runs.md]
  authoritative_for: "bee-herding: the per-cell fold of rounds, the next-step signal, the model trial and the adaptive config keys"
  anchors: [packages/bee-rs/crates/bee/src/herding/rounds.rs, packages/bee-rs/crates/bee/src/verbs/cells/rounds.rs, packages/bee-rs/crates/bee/src/herding/run.rs]
  verified_at: 2027-01-01
  verified_commit: 21fc7394ea76bd9eafa5faf7a074226a512e2479
---

# Bee Herding — the rounds of a cell across runs, and the `signal:` line after a run

Read when: a run ends with a `signal:` or `model trial:` line, `bee cells rounds` shows counts you did not expect, a cell keeps coming back blocked, or a finished Paseo run still looks open in the wave ledger.

## Why a Paseo run closes its ledger row

The Paseo and claude-session paths wrote the opening row and no completion row, so the ledger could not tell a finished run from a live one. Counted on 2027-01-01: 1,255 rows since 2026-12-01 had no outcome, and all 494 jobs of that window ran on Paseo. It was a write fault, not a read fault, so it was fixed where the row is written. The completion row has no config switch (D1, D6). The two-append rule itself belongs to [waves and occupancy](waves-and-occupancy.md).

A release built without the change keeps writing open rows only. A live run on 2027-01-01 showed this with release 2.144.0 beside the fixed build.

## What `bee cells rounds` counts

It folds the job folders and the wave ledger at read time and writes nothing (D2). The question it answers is what the earlier runs of one cell showed.

- A **run** is one job whose `job.json` names the cell. A **round** is one `result-<n>.json` of that job, so `--continue` adds a round and never a run.
- A **blocked** result is not a **hard failure**. A hard failure exists only for a job with no usable result file, whose last ledger row has a label other than `done`, `blocked` or `question`. With no label the run is `open`.
- **Tokens** are summed once per job. When no job of the cell has a figure, tokens is absent, never 0.
- **`ledger_attempts`** is the length of `trace.attempts`, shown beside the counts and never added to them. Only `cells block` and a blocker dissent write that list, so a cell can have many blocked rounds and zero attempts.

It never counts:

- a `--continue` round that ends with no result file, when an earlier round of the job has one. That round gives no row, so its timeout or death is in no count and in no signal.
- a run of another cell, even when both belong to one loop.
- a job folder that is gone from `.bee/mailbox/` of the root it reads.

Rows are ordered by the modification time of each result file (a run with no result uses `created_at` of the job). A copy of the records that does not keep those times can change the order and therefore the signal.

## The five signals

The signal reads one cell. The **streak** is the blocked rounds at the end of the list. Open rounds are skipped. A hard failure inside a streak neither counts nor ends it. A **phrase** is three content words in a row from the summary and the findings of a round, with stop words, numbers, paths and words that hold a digit dropped.

| Signal | Condition | Next step it names |
|---|---|---|
| `enough_evidence` | the last finished round is `done` | settle by the settle hint; the guard decides |
| `progress` | streak of 2 or more, and the last round shares no phrase with an earlier round of the streak | earlier findings closed and new ones came; continue |
| `same_cause` | the last round shares a phrase with an earlier round of the streak, and `stalled` does not hold | if the phrases name one cause, have the checker list every place, and repair them in one cell |
| `stalled` | streak of 4 or more, and the last round shares phrases with 2 or more earlier rounds of the streak | change the method, split the cell again or take it to the owner; on a `tiny` or `small` cell also judge the lane again upward |
| `none` | all else: a first blocked round, a last round that is a question or a hard failure | no line after a run; `bee cells rounds` prints `signal: none` |

The line is advice. It changes no exit code, refusal, lane, route or gate (D3, D4). The round numbers in it are positions in the list of `bee cells rounds`, not the round numbers of a job.

## Limits

- **A cell that progressed can repeat phrases.** Target names come back in every round, so a healthy cell can read `same_cause`. In the stored records `cni-2` did. Read the quoted phrases before you follow the next step.
- **A loop across cells is not seen.** `snav-6` ended most rounds `done` while each one rejected a new cell.
- **A done run prints `enough_evidence` each time.** Every run with `--cell-id` prints the line when the last finished round is `done`. The text points at the settle hint, but that hint prints only when a worker claims success and the cell stays uncapped, so the line can name a hint that is not on screen.
- **A finished cell hides its stall.** `caf-2` reads `enough_evidence` because its last stored round is `done`, after 14 blocked rounds.
- **`--inbox-session` shows neither line.** On Unix such a run detaches, and the runner has stdout and stderr set to null. The leader gets neither the settle hint nor the signal. The trial row is still written. Ask with `bee cells rounds --id <cell>`.
- **A replayed receipt and a dry run print no signal.**
- A `stalled` line lists every round of the streak, so it gets long.
- Guess, not exercised: two runs of one cell that end at the same moment could both write a trial row.

## The two config keys

Both are string values under `adaptive`. Only the exact strings below act.

| Key | Default | Turn it off | What off removes |
|---|---|---|---|
| `adaptive.signal` | on | set `"off"` | the `signal:` line after a run, and the trial with its arm line and row |
| `adaptive.model_trial` | off | leave it absent, or set any value but `"on"` | the arm line and the trial row |

**`bee cells rounds` still prints the signal when `adaptive.signal` is `off`.** The key silences the text after a run and the trial, not the verb. D6 says `off` "removes the signal text", which can be read to include the verb; no decision has settled that.

With the trial on, a `stalled` cell whose role is `code` gets an arm fixed by its id: `trial` when the byte sum of the id is even, else `control`. The `trial` arm only tells the leader to send the next round one tier up. No dispatch changes by itself, and no round count raises a model (D5). The arm line prints on each stalled run, and also in `bee cells rounds`, which writes nothing. The run writes one row with `source: adaptive-trial` to the dispatch log (`dispatch.jsonl`) for each cell and streak.

## Pointers

- `packages/bee-rs/crates/bee/src/herding/rounds.rs` — `read_rows`, `fold`, `signal`, `Signal::line`, `Signal::next_step`, `trial_arm`, `record_trial`, `run_lines`.
- `packages/bee-rs/crates/bee/src/verbs/cells/rounds.rs` — `run` and `report`, the verb `bee cells rounds --id <cell> [--json]`.
- `packages/bee-rs/crates/bee/src/herding/run.rs` — `record_dispatch`, `record_outcome`, `outcome_label`, `execute_paseo_steered`, `execute_continue_paseo`, `execute_claude_session`, `should_detach`, `spawn_detached_runner`, `settle_hint`.
- [The Paseo channel](the-paseo-channel.md) — the run path these records come from.
