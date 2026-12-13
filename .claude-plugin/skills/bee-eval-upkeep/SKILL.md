---
name: bee-eval-upkeep
description: >-
  File the failures that keep repeating in the error ledger as owned backlog items, in one bounded pass. Use when /bee-eval-upkeep is invoked by a scheduled job or the owner. Not for knowledge debt (bee-curating) or fixing the failure.
disable-model-invocation: true
metadata:
  version: '0.1'
  ecosystem: bee
  dependencies:
    bee-cli:
      kind: command
      command: .bee/bin/bee
      missing_effect: degraded
      reason: The eval report, the filed check against the backlog, the proposed PBIs and the run record all come from the vendored binary. Absent, the error ledger can be read by hand, but nothing says which failure is new, which is already filed, or whether the run was recorded.
---

# Eval upkeep — file what keeps failing

The error ledger records every failure with a fingerprint, and nobody reads it
until something hurts. This skill is the separate pass that reads it on a
cadence, finds the fingerprints that repeat and no one has filed, and files each
one as a proposed backlog item with an owner named. It measures and files. It
fixes nothing.

This phase uses no model-scored judgment. The counts, the grouping and the
filed check are the verb's output; the only judgment here is which surface owns
a candidate.

## Outcomes

Pick one, and say which:

- **clean** — the report has no candidate: nothing repeated enough, or every
  repeat is already filed.
- **filed** — at least one candidate was named to an owner and filed as one
  proposed PBI.
- **blocked** — a step could not finish. Say exactly what blocked it.

## Boundaries

- Change no source, skill or doctrine file. A candidate's fix is the PBI's work,
  later, through the gated flow.
- Approve no gate. Gates belong to the owner.
- Write bee state only through the CLI. Never edit `.bee/` files by hand.
- Add no scoring step. The L1 scorers are a later phase; the `l1` block in the
  report is read, never acted on, here.

## When a run is due

Run `bee upkeep due --kind eval --json`; exit 10 means a run is due. The
reasons are `new_errors` (error events since the last eval run reached
`eval.thresholds.new_errors`) and `unscored_closed_features` (closed features
since that run reached `eval.thresholds.unscored_closed_features`). The cadence
is `eval.cadence_hours`; debt inside the window is not due. The item is present
only when `eval.enabled` is `true`. A run the owner starts by hand needs no due
signal.

## Pass

1. **Measure.** `bee eval run --json`. It reads the error events after the last
   `eval-upkeep` row, groups them by fingerprint, writes one report under
   `.bee/eval/`, and records the run. Read `outcome`, `candidates` and
   `fingerprints` from its output. A candidate is a fingerprint with at least
   `eval.candidate_min_count` events in the window that no proposed PBI names
   yet.

2. **Name the owner.** For each fingerprint in `candidates`, take its `code`,
   `surface` and `source` from the matching `fingerprints` entry and find what
   owns that surface: a verb, a hook, a skill or a doctrine section. Read the
   code or the doc that emits the code; do not guess from the name. When two
   owners fit, name the one whose change would remove the failure and say why in
   one line.

3. **File.** One `bee backlog pbi add` per candidate, status proposed:
   `bee backlog pbi add --title "<owner>: <code> on <surface> (<fingerprint>, <count>×)" --cos "<one line: what stops the failure>"`.
   The title or the condition of satisfaction must hold the fingerprint, the
   count, the code and the surface, because the next run reads a PBI that holds
   the fingerprint as filed. File one PBI per candidate, never a batch and never
   a duplicate of one already filed.

4. **Mail.** Only when step 1 listed a candidate, send one message to the
   waggledance leader with `waggledance mail send --to wd --corr <corr> --kind
   progress --body-file <file>`. The body names each candidate: fingerprint,
   count, code, surface, owner and the PBI id. A clean run sends nothing.

5. **Report.** Say the outcome, the report path from step 1, and what the pass
   left for the next run. The run was already recorded by `bee eval run` in
   step 1: do not write a second `eval-upkeep` audit row.

When `bee eval run` refuses, stop, name the refusal, and file nothing. A report
written but not followed by its PBIs is the one half-done state: the next run
counts only later events, so finish step 3 for the candidates the report lists
before ending.
