---
name: bee-eval-upkeep
description: >-
  File repeating ledger failures as owned backlog items, score closed features, start proposal drafting and read after-merge verdicts in one bounded pass. Use when /bee-eval-upkeep is invoked by a scheduled job or the owner. Not for knowledge debt (bee-curating) or fixing the failure.
disable-model-invocation: true
metadata:
  version: '0.1'
  ecosystem: bee
  dependencies:
    bee-cli:
      kind: command
      command: .bee/bin/bee
      missing_effect: degraded
      reason: The eval report, the filed check against the backlog, the proposed PBIs, the score rows and the run record all come from the vendored binary. Absent, the error ledger can be read by hand, but nothing says which failure is new, which is already filed, or whether the run was recorded.
---

# Eval upkeep — file what keeps failing

The error ledger records every failure with a fingerprint, and nobody reads it
until something hurts. This skill is the separate pass that reads it on a
cadence, finds the fingerprints that repeat and no one has filed, and files each
one as a proposed backlog item with an owner named. It measures and files. It
fixes nothing.

The counts, the grouping, the filed check and the L0 scores are the verb's
output. The only model-scored judgment is the L1 step: a reviewer grades a
sample of cells against a scorer file, at most once in 24 hours. The only other
judgment here is which surface owns a candidate.

## Outcomes

Pick one, and say which:

- **clean** — the report has no candidate: nothing repeated enough, or every
  repeat is already filed.
- **filed** — at least one candidate was named to an owner and filed as one
  proposed PBI.
- **blocked** — a step could not finish. Say exactly what blocked it.

## Boundaries

- Change no source, skill or doctrine file. A candidate's fix is the PBI's work,
  later, through the gated flow. The drafting entry of `bee-evolving` is the
  only step that writes a proposal, and it writes no source either.
- Approve no gate. Gates belong to the owner.
- Write bee state only through the CLI. Never edit `.bee/` files by hand.
- Score only through the CLI. L0 rows come from `bee eval run`. L1 rows come from
  a reviewer dispatched with `bee dispatch prepare` and recorded with
  `bee scores record`. Write no score row by hand and no `scores.jsonl` line.
- Run L1 only when `l1.allowed` is true. Pick the model from the dispatch
  payload, never from a scorer file or from this skill.
- A scorer file is source. Change none: a rubric edit is a PBI's work, and it
  restarts that scorer's calibration. A score files no PBI by itself.

## When a run is due

Run `bee upkeep due --kind eval --json`; exit 10 means a run is due. The
reasons are `new_errors` (error events since the last eval run reached
`eval.thresholds.new_errors`), `unscored_closed_features` (closed features
since that run reached `eval.thresholds.unscored_closed_features`),
`clusters_at_threshold` (keys in `proposals_due` reached
`eval.thresholds.clusters_at_threshold`) and `after_merge_checks_due` (merged
keys with the runs for a verdict reached `eval.thresholds.after_merge_checks_due`).
The cadence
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

2. **Score.** `bee eval run` already appended the L0 rows for the closed
   features of the window; the `scores` block of its output counts them. L1
   runs only when `l1.allowed` is true. For each entry of `l1.scorers`:
   - status `invalid` or `uncalibrated`, or an empty `sample`: skip it and say
     why in the report. Calibrate an `uncalibrated` scorer as in
     "Calibrate a scorer" below.
   - a non-empty `sample`: send one reviewer for this scorer, as
     `bee dispatch prepare --runtime claude --kind reviewer --role review --json`.
     Use the payload exactly as it returns. The prompt names the scorer file
     `.bee/scorers/<id>.md` as the rubric, and for each cell of the `sample`
     these evidence paths: the cell record under `.bee/cells/`, the worker
     report in the `.bee/mailbox/<job>/` whose `job.json` holds that
     `cell_id`, and the commit in the cell trace. The reviewer reads and does
     not edit.
   - Save the reply to a temporary file outside `.bee/`, then record it:
     `bee scores record --from-text <file> --model <model the payload names> --run <report stamp>`.
     The report stamp is the report file name under `.bee/eval/` without
     `.json`. One call records every `json score` block of the reply. When the
     verb refuses, it wrote nothing: name the refusal, skip that scorer and
     go on.
   - Send one reviewer per scorer, never one per cell and never a second one
     for the same scorer in the same step.

   After the last scorer, when at least one reviewer was sent, write one row:
   `bee audit log --kind eval-l1 --feature upkeep --note "scored <scorer ids>: <rows recorded> rows"`.
   One step writes one row, not one per scorer. It writes the row even when a
   reply was refused, so a bad reply does not start a second step inside 24
   hours. When no reviewer was sent, write no row.

3. **Name the owner.** For each fingerprint in `candidates`, take its `code`,
   `surface` and `source` from the matching `fingerprints` entry and find what
   owns that surface: a verb, a hook, a skill or a doctrine section. Read the
   code or the doc that emits the code; do not guess from the name. When two
   owners fit, name the one whose change would remove the failure and say why in
   one line.

4. **File.** One `bee backlog pbi add` per candidate, status proposed:
   `bee backlog pbi add --title "<owner>: <code> on <surface> (<fingerprint>, <count>×)" --cos "<one line: what stops the failure>"`.
   The title or the condition of satisfaction must hold the fingerprint, the
   count, the code and the surface, because the next run reads a PBI that holds
   the fingerprint as filed. File one PBI per candidate, never a batch and never
   a duplicate of one already filed.

5. **Check proposals.** `bee eval run` also wrote `proposals_due` (keys that
   need a proposal) and `verdicts` (merged keys, each `moved`, `not_moved` or
   `too_few_runs` with the numbers). A verdict `moved` or `too_few_runs` needs
   no action. When `proposals_due` is not empty, read
   `bee-evolving/SKILL.md` by its path (its folder is next to the folder of this
   skill; the Skill tool refuses it). Run its step 7, the drafting entry, for
   those keys with the report and the
   PBI ids of step 4, so each record can carry `--pbi`. Start it once per pass.
   It drafts one proposal or one `no_change` per key through
   `bee eval proposal add` and stops there. Never pick a draft, never start its
   fix, never record `merged`: Gate A and Gate B are the owner's, and the
   leader records `merged` after a fix lands.

6. **Mail.** Send one message to the waggledance leader with
   `waggledance mail send --to wd --corr <corr> --kind progress --body-file <file>`
   when step 1 listed a candidate or a verdict of step 5 is `not_moved`. The
   body names each candidate: fingerprint, count, code, surface, owner and the
   PBI id. For each `not_moved` verdict it names the key, the baseline, the
   after rate and the runs, and says the key is due for a new proposal. A run
   with no candidate and no `not_moved` verdict sends nothing.

7. **Report.** Say the outcome, the report path from step 1, what step 2
   scored (rows per scorer, or why a scorer was skipped), the keys step 5 sent
   to drafting and the verdicts of the run, and what the pass left
   for the next run. The run was already recorded by `bee eval run` in step 1:
   do not write a second `eval-upkeep` audit row. Read `bee report scores` for
   the pass rates; it prints `too few runs` under 10 counted runs, and that is
   not a failure.

When `bee eval run` refuses, stop, name the refusal, and file nothing. A report
written but not followed by its PBIs is the one half-done state: the next run
counts only later events, so finish step 4 for the candidates the report lists
before ending.

## Calibrate a scorer

A scorer samples only when it is `calibrated`. A new scorer, and a scorer whose
rubric changed, is `uncalibrated`: its `rubric_sha` changed, so old rows no
longer count.

1. **Label 20 cells.** Pick 20 closed cells whose role is in the scorer scope.
   Include cells known bad and cells known good. Read each with
   `bee cells show --id <cell>`. A cell is known bad when `trace.semantic_judge`
   holds a `NEEDS_REVISION`, or when `trace.reopened_for_rework` is set. A cell
   is known good when its judge entries are `PASS` and it was not reopened.
   Label each one:
   `bee scores calibration add --scorer <id> --cell <cell> --label <value>`.
   The owner re-labels about 5 of them with `--by owner`.
2. **Run one calibration step.** It is an L1 step and obeys the same bound: only
   when `l1.allowed` is true, one reviewer per scorer, and one `eval-l1` audit
   row at the end. The reviewer gets the 20 labeled cells instead of a `sample`,
   with the same rubric and evidence paths as step 2 of the pass. Record the
   reply with `--calibration --run cal-<stamp>` added to the
   `bee scores record --from-text` call. A step may hold the calibration
   dispatch of one scorer and the sample dispatches of the others; it still
   writes one row.
3. **Read the status.** `bee scores calibration status --scorer <id>`. The
   scorer is `calibrated` when 20 labeled cells have a current row, at least 16
   agree with their label, and at most 2 cells labeled passing are scored
   failing. Otherwise it is `uncalibrated` and the output gives the numbers.
   Report the numbers and the cells that disagree. Do not edit the rubric in
   this pass.

Calibration rows are left out of the pass rates of `bee report scores`. They
grade hand-picked cells.
