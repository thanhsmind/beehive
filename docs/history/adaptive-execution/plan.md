---
artifact_contract: bee-plan/v2
mode: standard
---

# Plan: adaptive-execution

## Summary

A run on Paseo closes its row in the wave ledger. `bee cells rounds` counts the runs, rounds, blocked results, hard failures and tokens of a cell from the records each job already keeps. The text a leader reads after a run names one signal, with the rounds and phrases it rests on. A model trial exists behind a key that is off.

Mode: `standard` — 2 risk flags: public-contracts, covered-contract-change
Playbook: skills/bee-planning/playbooks/feature/feature.md
Why this is the least workflow that protects the work: the code only adds a ledger row, a read-only fold and a line of text, and one independent tester replays it on the stored cells.

## Requirements (from CONTEXT.md)

- D1 (`48dc2ce8-4597-4ecf-a1c3-55b9e952e99b`): see CONTEXT.md.
- D2 (`8694bdaf-d8cd-4e82-8ffe-27de412cc763`): see CONTEXT.md.
- D3 (`5cba5d2c-aef5-4176-9fdf-14b4ba25f048`): see CONTEXT.md.
- D4 (`3668e624-a3c9-49a8-aa48-5e2f32219930`): see CONTEXT.md.
- D5 (`8f4d9de2-29a2-48d4-8272-dfd1ac19f77c`): see CONTEXT.md.
- D6 (`dcbd3965-be7e-4c2b-ba5f-7aa85ff63195`): see CONTEXT.md.

## Load-bearing claims

Each label is `read`: the file was open at that line.

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The completion row is written from one function | read | packages/bee-rs/crates/bee/src/herding/run.rs:2318 | `fn record_outcome(main_root: &Path, opts: &Options, pane_id: &str, started_at: &str, result: &ExecResult) {` |
| 2 | Only the pane paths call it | read | packages/bee-rs/crates/bee/src/herding/run.rs:2945 | `record_outcome(&opts.main_root, opts, &new_pane, &started_at, &res);` |
| 3 | The dispatch row is written with no outcome | read | packages/bee-rs/crates/bee/src/herding/run.rs:2287 | `outcome: None,` |
| 4 | A blocked result has its own label | read | packages/bee-rs/crates/bee/src/herding/run.rs:5600 | `MailboxStatus::Blocked => "blocked",` |
| 5 | The leader reads the settle hint after a run | read | packages/bee-rs/crates/bee/src/herding/run.rs:6287 | `fn settle_hint(main_root: &Path, cell_id: &str, job_id: &str, outcome: &RunOutcome, refusal: &str) -> String {` |
| 6 | Only one function writes an attempt | read | packages/bee-rs/crates/bee/src/verbs/cells/trace.rs:101 | `pub(crate) fn append_attempt(` |
| 7 | The ledger allows a second row for one wave id | read | packages/bee-rs/crates/bee/src/herding/wave_ledger.rs:135 | `pub(crate) fn append_wave(root: &Path, row: &WaveRow) -> std::io::Result<()> {` |

## Discovery

The audit of 2027-01-01 read 494 job folders and 76 tester cells of this project. Its facts are in CONTEXT.md. A phrase check on the stored results was run before this plan: `caf-2` repeats from round 2, `hatonce-3` does not, `cni-2` repeats by target names.

## Approach

architect skipped: the data shape is fixed by the two contracts of CONTEXT.md, a row per job and round that is folded at read time, and the repo has the pattern (the wave ledger fold). tutorial skipped: no other code calls the fold; the caller's page is the `bee cells rounds` contract.

Throughput checkpoint:
- Blocking first steps: none; the root cause of the empty outcome is read and in the claims.
- Independent workstreams: ax-1 (run.rs) and ax-2 (new files, catalog) run together.
- Shared mutable state: none is added; each job keeps its own files and the fold reads them. run.rs is shared by ax-1 and ax-3, so ax-3 waits.
- Smallest safe decomposition: three code cells, one tester, one writer.

Waves: ax-1 with ax-2; then ax-3 (file overlap on run.rs and rounds.rs); then ax-5; then ax-4, which also reads the page of ax-5.

## Role assignments

```json
{
 "schema_version": "1.0",
 "runtime": "claude",
 "roster_sha256": "d4e696dbde7989d6388dacce3fd7057cb3a6935b46024b79698596a46f6f41d3",
 "stages": [
  {
   "stage": "implementation",
   "classification": "required",
   "role": "code",
   "reason": "ax-1 to ax-3 change the program."
  },
  {
   "stage": "independent-test",
   "classification": "required",
   "role": "test",
   "reason": "ax-4 checks the feature with no shared context."
  },
  {
   "stage": "documentation",
   "classification": "required",
   "role": "writer",
   "reason": "ax-5 records the behavior."
  },
  {
   "stage": "no-read",
   "classification": "not-applicable",
   "role": "read",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-docs",
   "classification": "not-applicable",
   "role": "docs",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-deploy",
   "classification": "not-applicable",
   "role": "deploy",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-plan",
   "classification": "not-applicable",
   "role": "plan",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-extraction",
   "classification": "not-applicable",
   "role": "extraction",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-generation",
   "classification": "not-applicable",
   "role": "generation",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-review",
   "classification": "not-applicable",
   "role": "review",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-advisor",
   "classification": "not-applicable",
   "role": "advisor",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-supervisor",
   "classification": "not-applicable",
   "role": "supervisor",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-lane-1",
   "classification": "not-applicable",
   "role": "lane-1",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-lane-2",
   "classification": "not-applicable",
   "role": "lane-2",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-lane-3",
   "classification": "not-applicable",
   "role": "lane-3",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-facts-gaps",
   "classification": "not-applicable",
   "role": "hat-facts-gaps",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-risks",
   "classification": "not-applicable",
   "role": "hat-risks",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-value",
   "classification": "not-applicable",
   "role": "hat-value",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-alternatives",
   "classification": "not-applicable",
   "role": "hat-alternatives",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-user-impact",
   "classification": "not-applicable",
   "role": "hat-user-impact",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-design",
   "classification": "not-applicable",
   "role": "design",
   "reason": "No job of this feature needs this role."
  }
 ]
}
```

## Risk map

| Component | Risk | Reason | Lands in | Proof |
|---|---|---|---|---|
| A second ledger row per run | MEDIUM | the one fact: the occupancy count folds by wave id and reads the last row | ax-1 | a test that a finished run no longer counts as open |
| A signal that misleads | MEDIUM | the one fact: phrases also repeat on a cell that progressed (`cni-2`) | ax-2, ax-4 | the line shows its phrases and a condition; the tester names each wrong case |
| Old output changes | LOW | the signal is one added line and a switch removes it | ax-3 | byte-equal text with the switch off |
| Budget changes by mistake | LOW | the fold writes nothing | ax-2 | a test that trace.attempts is not touched |

## Shape

| Phase | What changes | Why now | Demo | Unlocks |
|---|---|---|---|---|
| 1 | The completion row; the fold and the verb | the signal needs both | `bee cells rounds --id caf-2` | phase 2 |
| 2 | The signal line, the switch, the trial key | the goal of the owner | the text after a run | phase 3 |
| 3 | The knowledge page, the replay | the proof and the record | the report | — |

One slice.

Repair round after the independent check (decision `ab9e54c6-75a6-49ce-8963-d0099add4043`): ax-6 (code), ax-7 (writer), ax-8 (tester).

## Cells — current slice (preview)

```json
[
 {
  "id": "ax-1",
  "feature": "adaptive-execution",
  "title": "Write the completion row of a Paseo and a claude-session run",
  "lane": "standard",
  "role": "code",
  "deps": [],
  "decisions": [
   "48dc2ce8-4597-4ecf-a1c3-55b9e952e99b"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/herding/run.rs"
  ],
  "read_first": [
   "docs/history/adaptive-execution/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/herding/run.rs",
   "packages/bee-rs/crates/bee/src/herding/wave_ledger.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Today record_outcome runs only at the two pane paths (run.rs near 2945 and 5589). Make each run path that calls record_dispatch also call record_outcome one time when the run ends: execute_paseo_steered, execute_continue_paseo, execute_claude_session and each other path you find by reading every caller of record_dispatch. Use the same wave id and the started_at that record_dispatch returned, so the fold by wave id replaces the open row. A dry run and a refusal before record_dispatch write nothing. Keep the pane paths as they are. Add tests whose names hold the word completion_row: a Paseo run with the fake CLI that ends done, one that ends blocked, one that times out, and a continue round; each leaves a last ledger row with the label of outcome_label and exactly one completion row for that run. First show one of them red on the present code. Report every caller of record_dispatch and whether it now records the outcome.",
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- completion_row",
  "must_haves": {
   "why": "The ledger cannot tell a finished run from a live one on Paseo.",
   "truths": [
    "A finished Paseo run leaves a ledger row with its outcome label",
    "A continue round leaves one completion row, not two",
    "A dry run leaves no row"
   ],
   "out_of_scope": [
    "The signal",
    "The fold of rounds"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run the full suite",
    "No change to the attempt budget, a guard, a gate or the tester rule"
   ]
  },
  "behavior_change": true
 },
 {
  "id": "ax-2",
  "feature": "adaptive-execution",
  "title": "Fold the runs of a cell and name the next-step signal",
  "lane": "standard",
  "role": "code",
  "deps": [],
  "decisions": [
   "8694bdaf-d8cd-4e82-8ffe-27de412cc763",
   "5cba5d2c-aef5-4176-9fdf-14b4ba25f048",
   "3668e624-a3c9-49a8-aa48-5e2f32219930"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/herding/rounds.rs",
   "packages/bee-rs/crates/bee/src/herding/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/rounds.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/mod.rs",
   "packages/bee-rs/crates/bee/src/router.rs",
   "packages/bee-rs/crates/bee/src/catalog.rs",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "packages/bee-rs/crates/bee/tests/verb_doctrine_home_allowlist.txt"
  ],
  "read_first": [
   "docs/history/adaptive-execution/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/herding/mailbox.rs",
   "packages/bee-rs/crates/bee/src/herding/wave_ledger.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/trace.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/mod.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Build contract:cell-rounds and contract:next-step-signal of CONTEXT.md exactly. Data shape first, in the new herding/rounds.rs: a RoundStatus enum (Done, Blocked, Question, Hard with its label, Open), a RoundRow (job id, round, role, time, status, count of findings, phrases), a CellRounds (rows and the counts runs, rounds, done, blocked, hard_failures, open, tokens as an Option, ledger_attempts) and a Signal enum (EnoughEvidence, Progress, SameCause, Stalled, None) that carries the rounds and the shared phrases. One reader turns the files of the control root into rows; it parses each file one time at the edge and skips a file it cannot read. Two pure functions do the rest: fold(rows) and signal(rows, lane). Reuse the scrub helpers of verbs/cells/trace.rs for the phrase text when they fit; a content word is a word of letters that is not in a short fixed stop list you write. Then add the read-only verb bee cells rounds --id <cell> [--json] the way cells show is wired, with its catalog row, and regenerate what the catalog tests ask for. It resolves the control root as the other cells verbs do. Write no file anywhere. Tests whose names hold cell_rounds, on small made folders in a temp dir: a job with two result files is one run and two rounds; tokens are summed once per job and are absent when no job has them; a run with no result and a timed_out_idle ledger row is a hard failure and not blocked; trace.attempts is printed apart and not added; and for the signal one test for each row of the contract table, with a hard failure inside a streak.",
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- cell_rounds",
  "must_haves": {
   "why": "The leader cannot see what the earlier runs of a cell showed.",
   "truths": [
    "bee cells rounds prints runs, rounds, blocked, hard failures, tokens and ledger_attempts of a cell",
    "A continue round is not a second run",
    "The signal follows the contract table for each of its five values",
    "The verb writes no file"
   ],
   "out_of_scope": [
    "The text of the run result",
    "The model trial"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run the full suite",
    "No change to the attempt budget, a guard, a gate or the tester rule"
   ]
  },
  "behavior_change": true
 },
 {
  "id": "ax-3",
  "feature": "adaptive-execution",
  "title": "Show the signal where the leader reads the result of a run",
  "lane": "standard",
  "role": "code",
  "deps": [
   "ax-1",
   "ax-2"
  ],
  "decisions": [
   "5cba5d2c-aef5-4176-9fdf-14b4ba25f048",
   "3668e624-a3c9-49a8-aa48-5e2f32219930",
   "8f4d9de2-29a2-48d4-8272-dfd1ac19f77c",
   "dcbd3965-be7e-4c2b-ba5f-7aa85ff63195"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/herding/run.rs",
   "packages/bee-rs/crates/bee/src/herding/rounds.rs"
  ],
  "read_first": [
   "docs/history/adaptive-execution/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/herding/run.rs",
   "packages/bee-rs/crates/bee/src/herding/rounds.rs",
   "packages/bee-rs/crates/bee/src/state.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Where a herding run for a cell prints its settle hint (run.rs near 6556 and 6563), add the signal of herding/rounds.rs for that cell, computed after the run wrote its result: one line that starts with `signal: <name>` and holds the rounds, up to three shared phrases and the next step of the contract table; for the value none print nothing. On a stalled tiny or small cell the line also says to judge the lane again upward with bee route --set. The line never changes an exit code, a refusal or the settle command. Read config adaptive.signal the way other config keys are read: the value off prints no signal and records no trial; absent means on. Then contract:model-trial: with adaptive.model_trial on, a stalled code cell adds the arm line and one adaptive-trial row in .bee/logs/dispatch.jsonl, one time per cell and streak; with the key absent nothing of it happens. Give bee cells rounds the same arm text when the trial is on, with no row written. Tests whose names hold next_step_signal: the run text for a cell with three same-phrase blocked rounds holds the same_cause line; with adaptive.signal off the text is byte-equal to the text before this cell; the trial row is written one time for two runs of one streak and the arm follows the id rule; with the key absent no row exists.",
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- next_step_signal",
  "must_haves": {
   "why": "A count the leader must go and look for changes no decision.",
   "truths": [
    "The result text of a run holds the signal line for a cell with repeated blocked rounds",
    "adaptive.signal off gives the old text byte for byte",
    "The model trial writes nothing unless adaptive.model_trial is on",
    "No exit code or refusal changes"
   ],
   "out_of_scope": [
    "A change of any dispatch",
    "A scan of the repository"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run the full suite",
    "No change to the attempt budget, a guard, a gate or the tester rule"
   ]
  },
  "behavior_change": true
 },
 {
  "id": "ax-4",
  "feature": "adaptive-execution",
  "title": "Check the run records and the signal on the stored cells",
  "lane": "standard",
  "role": "test",
  "deps": [
   "ax-1",
   "ax-2",
   "ax-3",
   "ax-5"
  ],
  "decisions": [
   "48dc2ce8-4597-4ecf-a1c3-55b9e952e99b",
   "8694bdaf-d8cd-4e82-8ffe-27de412cc763",
   "5cba5d2c-aef5-4176-9fdf-14b4ba25f048",
   "3668e624-a3c9-49a8-aa48-5e2f32219930",
   "8f4d9de2-29a2-48d4-8272-dfd1ac19f77c",
   "dcbd3965-be7e-4c2b-ba5f-7aa85ff63195"
  ],
  "files": [
   "docs/history/adaptive-execution/reports/ax-4.md"
  ],
  "read_first": [
   "docs/history/adaptive-execution/CONTEXT.md",
   "docs/history/adaptive-execution/plan.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "You did not write the code. Write your cases from CONTEXT.md and the Test matrix of plan.md before you read the implementation. Build the program of this checkout one time. Replay, read-only, with that program on the stored records of the control root: bee cells rounds --id <cell> --json for each of caf-2, snav-6, cni-2, hatonce-3 and one cell with one done run. For each, write the counts beside the counts you take yourself from the job folders, and the signal after each round by cutting the rows (say how you cut them). State plainly where the signal is wrong or silent, such as cni-2 and snav-6. Then one real run: start one fake Paseo run through the existing test seam or the cheapest real path you find, and show the ledger row before and after. Then the switch: adaptive.signal off gives no signal line. Check that no file under .bee of the control root changed by your replay (git status and a listing before and after). Keep replay results and real-run results in separate tables. Write the report with each command and its output and commit it. Never run the full suite; no second checkout, no load test. Also read the new concept page of ax-5 against the program and name each sentence that is not true.",
  "verify": "bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- cells rounds --id caf-2 --json",
  "must_haves": {
   "why": "The writer of the code must not be the one who says it works.",
   "truths": [
    "The report holds a replay table and a real-run table, apart",
    "Each count is compared with a count the tester took from the job folders",
    "Each wrong or silent signal is named"
   ],
   "out_of_scope": [
    "A repair of the code"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run the full suite",
    "No change to the attempt budget, a guard, a gate or the tester rule"
   ]
  },
  "behavior_change": false
 },
 {
  "id": "ax-5",
  "feature": "adaptive-execution",
  "title": "Record the run ledger, the round fold and the signal in the knowledge bundle",
  "lane": "standard",
  "role": "writer",
  "deps": [
   "ax-3"
  ],
  "decisions": [
   "48dc2ce8-4597-4ecf-a1c3-55b9e952e99b",
   "8694bdaf-d8cd-4e82-8ffe-27de412cc763",
   "5cba5d2c-aef5-4176-9fdf-14b4ba25f048",
   "3668e624-a3c9-49a8-aa48-5e2f32219930",
   "8f4d9de2-29a2-48d4-8272-dfd1ac19f77c",
   "dcbd3965-be7e-4c2b-ba5f-7aa85ff63195"
  ],
  "files": [
   "docs/knowledge/areas/bee-herding/cell-rounds-and-the-next-step-signal.md",
   "docs/knowledge/index.md"
  ],
  "read_first": [
   "docs/history/adaptive-execution/CONTEXT.md",
   "docs/knowledge/areas/bee-herding/the-paseo-channel.md",
   "packages/bee-rs/crates/bee/src/herding/rounds.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Write one concept page for the bee-herding area: why a Paseo run now closes its ledger row, what bee cells rounds counts and what it never counts, the five signals with their conditions, the limits that CONTEXT.md names (a cell that progressed can repeat phrases; a loop across cells is not seen), the two config keys and how to turn each off. Cite the code by path and symbol, read from the code of this checkout. Add it to the index the way its neighbours are listed. Run the knowledge check and repair what it names in your files only.",
  "verify": ".bee/bin/bee knowledge check",
  "must_haves": {
   "why": "Behavior that is not in the bundle is lost at the next session.",
   "truths": [
    "The concept page names both config keys and the limits",
    "Each cited symbol exists in the code"
   ],
   "out_of_scope": [
    "Other knowledge pages"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run the full suite",
    "No change to the attempt budget, a guard, a gate or the tester rule"
   ]
  },
  "behavior_change": false
 },
 {
  "id": "ax-6",
  "feature": "adaptive-execution",
  "title": "Count a round that left no result, and keep enough_evidence for a checker",
  "lane": "standard",
  "role": "code",
  "deps": [],
  "decisions": [
   "8694bdaf-d8cd-4e82-8ffe-27de412cc763",
   "5cba5d2c-aef5-4176-9fdf-14b4ba25f048",
   "0609fb93-205e-49d6-a9cd-e5550be6186b",
   "abb53193-5f42-4185-9b4d-e82e885f2fe2",
   "ab9e54c6-75a6-49ce-8963-d0099add4043"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/herding/rounds.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/rounds.rs"
  ],
  "read_first": [
   "docs/history/adaptive-execution/CONTEXT.md",
   "docs/history/adaptive-execution/reports/ax-4.md",
   "packages/bee-rs/crates/bee/src/herding/rounds.rs",
   "packages/bee-rs/crates/bee/src/herding/wave_ledger.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Repair the three points of decision ab9e54c6 (contract:next-step-signal-r2), found by the independent check in reports/ax-4.md. (1) A round with no result file is a row: also a continue round of a job that has earlier result files. Pair the rounds of a job with its ledger rows in order: the ledger has one open row and at most one completion row for each round; a round whose completion label is not done, blocked or question is a hard failure with that label, and a round with no completion row is open. So a continue round that times out after a done round counts as one hard failure, and the signal after it is none. (2) enough_evidence holds only when the last finished round is done and the role of that row is test; a done round of any other role gives none and no line. (3) bee cells rounds prints how many jobs of the cell carry tokens beside the sum, in the text and as JSON keys, for example tokens 20937291 (15 of 16 jobs). Commit no test. Prove each point with the built program on made folders in a temp dir the way the ax-3 report did (docs/history/adaptive-execution/evidence/ax-3-made-folder-runs.md) and put commands and output in your report; then run the verify line one time: caf-2 must show its job coverage and the signal enough_evidence, because its last round is a done round of a tester.",
  "verify": "bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- cells rounds --id caf-2 --json",
  "must_haves": {
   "why": "A failed round was hidden and a worker's done read as the checker's.",
   "truths": [
    "A continue round that times out after a done round is one hard failure and gives no enough_evidence",
    "A done round of a code cell prints no signal line",
    "The token sum names how many jobs it covers"
   ],
   "out_of_scope": [
    "The phrase rule",
    "A signal across cells"
   ],
   "prohibitions": [
    "No code comments",
    "No unit test committed (owner decisions 376bfeb1, 38094a3d)",
    "No bee state edited by hand",
    "Never run the full suite",
    "No change to the attempt budget, a guard, a gate or the tester rule"
   ]
  },
  "behavior_change": true
 },
 {
  "id": "ax-7",
  "feature": "adaptive-execution",
  "title": "Correct the concept page and the stale ledger sentence",
  "lane": "standard",
  "role": "writer",
  "deps": [
   "ax-6"
  ],
  "decisions": [
   "8694bdaf-d8cd-4e82-8ffe-27de412cc763",
   "5cba5d2c-aef5-4176-9fdf-14b4ba25f048",
   "0609fb93-205e-49d6-a9cd-e5550be6186b",
   "abb53193-5f42-4185-9b4d-e82e885f2fe2",
   "ab9e54c6-75a6-49ce-8963-d0099add4043"
  ],
  "files": [
   "docs/knowledge/areas/bee-herding/cell-rounds-and-the-next-step-signal.md",
   "docs/knowledge/areas/bee-herding/waves-and-occupancy.md"
  ],
  "read_first": [
   "docs/history/adaptive-execution/CONTEXT.md",
   "docs/history/adaptive-execution/reports/ax-4.md",
   "docs/knowledge/areas/bee-herding/cell-rounds-and-the-next-step-signal.md",
   "packages/bee-rs/crates/bee/src/herding/rounds.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "The independent check (reports/ax-4.md, section The concept page) names four sentences of the concept page that are not true: all 494 jobs on Paseo (494 of 495); each snav-6 done round rejected a cell (8 of 15); an old release writes open rows only (the pane paths close them); paths are dropped from phrases (bare file names stay). Correct each against the report and the code. Then bring the page in line with the code after ax-6: a round with no result is a row; enough_evidence only for a done round of role test; the token coverage. Add the measured limits of the report: the signal reads the word done and not whether the checker accepted; stalled can rest on report wording. In waves-and-occupancy.md correct the sentence that says the ledger outcome stays null until a merge records it: a run now writes its completion row. Change nothing else. Run the knowledge check.",
  "verify": ".bee/bin/bee knowledge check",
  "must_haves": {
   "why": "A page with untrue sentences misleads the next leader.",
   "truths": [
    "Each of the four named sentences is corrected",
    "The page matches the code after ax-6"
   ],
   "out_of_scope": [
    "The phrase rule",
    "A signal across cells"
   ],
   "prohibitions": [
    "No code comments",
    "No unit test committed (owner decisions 376bfeb1, 38094a3d)",
    "No bee state edited by hand",
    "Never run the full suite",
    "No change to the attempt budget, a guard, a gate or the tester rule"
   ]
  },
  "behavior_change": false
 },
 {
  "id": "ax-8",
  "feature": "adaptive-execution",
  "title": "Check the two repairs",
  "lane": "standard",
  "role": "test",
  "deps": [
   "ax-6",
   "ax-7"
  ],
  "decisions": [
   "8694bdaf-d8cd-4e82-8ffe-27de412cc763",
   "5cba5d2c-aef5-4176-9fdf-14b4ba25f048",
   "0609fb93-205e-49d6-a9cd-e5550be6186b",
   "abb53193-5f42-4185-9b4d-e82e885f2fe2",
   "ab9e54c6-75a6-49ce-8963-d0099add4043"
  ],
  "files": [
   "docs/history/adaptive-execution/reports/ax-8.md"
  ],
  "read_first": [
   "docs/history/adaptive-execution/CONTEXT.md",
   "docs/history/adaptive-execution/reports/ax-4.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "You did not write the repairs. Check only the three points of decision ab9e54c6 and the corrected sentences; do not repeat the first check. Build the program of this checkout one time. With the fake Paseo command of reports/ax-4.md or your own: a continue round that times out after a done round must count one hard failure and print no enough_evidence; a done run of a code cell must print no signal line; a done run of a test cell must print enough_evidence. On the stored records: bee cells rounds --id caf-2 must name its token coverage, and the counts of caf-2, snav-6, cni-2 and hatonce-3 must still equal the table of reports/ax-4.md, or you name each difference and say if the repair explains it. Read the two changed knowledge pages against the code and name each sentence that is not true. Write the report with commands and output, replay and real runs apart, and commit it. Never run the full suite.",
  "verify": "bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- cells rounds --id caf-2 --json",
  "must_haves": {
   "why": "The writer of a repair must not be the one who says it holds.",
   "truths": [
    "The report shows each of the three points with its command and output",
    "Each untrue sentence left in the two pages is named"
   ],
   "out_of_scope": [
    "The phrase rule",
    "A signal across cells"
   ],
   "prohibitions": [
    "No code comments",
    "No unit test committed (owner decisions 376bfeb1, 38094a3d)",
    "No bee state edited by hand",
    "Never run the full suite",
    "No change to the attempt budget, a guard, a gate or the tester rule"
   ]
  },
  "behavior_change": false
 }
]
```

## Test matrix

- A Paseo run that ends done. Pass when the last ledger row of its wave id has outcome `done`.
- A Paseo run that times out. Pass when the last row has `timed_out_idle` and `bee cells rounds` counts one hard failure and no blocked round.
- A continue round. Pass when the cell shows one run and two rounds.
- `caf-2` from the stored records. Pass when runs is 16, blocked is 14 or the tester's own count, and the signal after round 3 is `same_cause` and after round 4 or later `stalled`.
- `hatonce-3` from the stored records. Pass when no round gives `stalled`.
- `cni-2` and `snav-6`. Pass when the report states what the signal said and where it is wrong or silent.
- Switch off. Pass when the run text has no `signal:` line.
- Trial key absent. Pass when no `adaptive-trial` row exists.
- Replay writes nothing. Pass when the `.bee` listing of the control root is equal before and after.

## Open Questions

- None.

## Out of scope

The attempt budget, every guard and gate, the tester rule, a signal across the cells of a feature, new fields in the worker result, and the v3.8 pilot.
