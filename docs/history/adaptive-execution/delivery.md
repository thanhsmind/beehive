# Delivery: adaptive-execution

Branch `wt/adaptive-execution`, not merged. The installed program of main stays 2.144.0 until a merge and a release.

## What changed

- A herding run on Paseo, on its continue path and on claude-session appends its completion row to the wave ledger (`record_outcome` in `packages/bee-rs/crates/bee/src/herding/run.rs`).
- `bee cells rounds --id <cell> [--json]` folds the job records and the ledger of a cell at read time: runs, rounds, done, blocked, hard failures, open, tokens with the count of jobs that carry them, and `ledger_attempts` apart (`packages/bee-rs/crates/bee/src/herding/rounds.rs`, `packages/bee-rs/crates/bee/src/verbs/cells/rounds.rs`). It writes nothing.
- After a herding run with a cell id, stderr carries one signal line: `progress`, `same_cause`, `stalled`, or `enough_evidence` for a done round of role `test`. A stalled `tiny` or `small` cell also gets the order to judge the lane again upward.
- A model trial behind `adaptive.model_trial`, off by default: a stalled code cell gets an arm and one `adaptive-trial` row in `.bee/logs/dispatch.jsonl`.

## Measured

Replay on the stored records, by two independent testers (`reports/ax-4.md`, `reports/ax-8.md`): the counts of `caf-2`, `snav-6`, `cni-2`, `hatonce-3` and `slp-3` equal the testers' own counts; the replay changed no file of the control root. Cut to each round, `caf-2` gives `same_cause` at rounds 2 and 3 and `stalled` from round 4.

Real runs:

- One real Paseo worker on the built program: ledger rows open, then `done` (`evidence/ax-1-live-ledger.md`).
- The built program against a fake Paseo command: done, blocked, continue, timeout and dry run close their rows as the contract says; after the repair a continue round that times out is one hard failure and prints no `enough_evidence`.
- `bee test --affected --base main` on the branch: clippy and the full suite passed (the scope was full because `router.rs` changed).

## Limits

- The signal reads the status word and the report wording. It is wrong or silent on `snav-6` (done rounds that reject a cell), on `cni-2` rounds 2 and 3, and on `caf-2` rounds 12 and 15.
- A run with `--inbox-session` detaches and prints neither the settle hint nor the signal.
- A test cell run with no `--role` prints no `enough_evidence`.
- The pairing of a result with its round rests on file times.
- The claude-session path, the pane paths and a continue round on a real Paseo daemon were read in the code, not run.
- The model trial was shown on made folders only; no real trial ran.
- `docs/knowledge/areas/bee-herding/waves-and-occupancy.md` holds six older untrue points that `reports/ax-8.md` names.

## Turn it off

- `adaptive.signal: "off"` in `.bee/config.json`: no signal line after a run and no trial. `bee cells rounds` still prints its signal.
- `adaptive.model_trial` absent or not `"on"`: no trial.
- The completion row has no switch.
