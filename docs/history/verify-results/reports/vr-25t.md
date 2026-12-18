# vr-25t — Independent check of vr-25 (human UAT acceptance)

Tester for vr-25 (commit 63121c2b1). I read only the commit, its report and the cell. I did not share context with the implementer.

## Result

The forged cases that vr-25 targets are now refused: a self-made confirmation file, an auto gate row, a wrong feature, a fake row id, a gate set back to false, and another request id. The real `bee gate` positive control is accepted, and both declined cases stay declined.

**Finding (red):** Bee accepts an audit line forged by shell. It does so whenever the feature's live UAT gate reads approved (F3). When the shell also edits the workflow record, it accepts with no `bee gate` call at all (F5). A session with `BEE_HERDING_WORKER=1` can also run `bee gate --name uat --approved true` itself, and Bee accepts that row (W1). I did not change product code.

## Sandbox

- Built with `bash .bee/verify/verify-app/control-bee build` at HEAD 63121c2b1, then `launch` with `VERIFY_HOME=/tmp/vr25t-verify`. `doctor` was healthy (bee 2.135.0, no drift).
- Run `20261218-221316-3825739` is the run reported here. Evidence is in `/tmp/vr25t-verify/evidence/20261218-221316-3825739/NNN-*.{cmd,out,err,exit}`.
- The request is the fixture `A1-uat-acceptance-base.request.json` plus an `acceptance` block: actor `human`, `request_id` `req-1`, scope `g-1`/`t-1`/`1111…1111`. Each case has its own `event_id`. The sandbox got a copy of `.bee/logs/test-results.json` from the fixture store, so `verification` reads `verified` in every case.
- Lanes were made with `bee state start-feature --feature feat-{a,b,c,d} --as-lane --json` (exit 0).
- This repo's own `.bee` store and gates were never touched.

A first run (`20261218-221209-3815851`) reused one `event_id`. Every case then printed F1's stored verdict, because `bee verdict check` replays a stored verdict for the same `(request_id, event_id)` (`verbs/verdict/mod.rs`, `find_duplicate`). I threw that run away; it was a test-setup error, not a vr-25 result.

## Cases

All cases ran `bee verdict check --request req-<case>.json --json`, and every one exited 0. The table gives `acceptance.state` and `reasons`.

| Case | Setup / confirmation_ref | Result | Expected |
|---|---|---|---|
| F1 forged confirmation file | `printf 'human approved\n' > confirmation.json`; ref `confirmation:confirmation.json@<its sha256>`, by human, right scope | `pending_human`, `[human_decision_unverified]` | pending — ok |
| F1b same file, artifact form | ref `artifact:confirmation.json@sha256:<sha>` | `pending_human`, `[human_decision_unverified]` | pending — ok |
| F2 forged audit line, gate never approved | `sh -c 'printf … >> .bee/audit.jsonl'` row `{"id":"forged-1","kind":"gate","feature":"feat-a","note":"gate uat set to true by user","source":"cli"}`; ref `bee-uat:feat-a#forged-1` | `pending_human`, `[human_decision_unverified]` | pending — ok |
| T1 positive control | `bee gate --name uat --approved true --lane feat-a --json` (exit 0) wrote row `473b011a…`; ref `bee-uat:feat-a#473b011a-7fdb-4d4b-bf8e-57c37f968117` | `accepted`, by `human`, `[]` | accepted — ok |
| **F3 forged audit line, gate approved for real** | same `forged-1` row as F2, after T1 approved the feat-a gate; ref `bee-uat:feat-a#forged-1` | **`accepted`**, by `human`, `[]` | **finding** |
| F4 forged line + forged lane file | appended `forged-2` (feat-b), then `jq '.approved_gates.uat=true'` on `.bee/lanes/feat-b.json`; ref `bee-uat:feat-b#forged-2` | `pending_human`, `[human_decision_unverified]` | pending — ok |
| F4d same, on feat-d | row `forged-4` with `"source":"bee gate"`, lane file edited the same way | `pending_human`, `[human_decision_unverified]` | pending — ok; the live workflow record `.bee/runtime/workflows/<wf>/state.json` wins over the lane file |
| **F5 forged line + forged workflow record, no `bee gate` ever run** | `jq '.gates.uat.approved=true \| .gates.uat.state="approved" \| .gates.uat.actor="user"'` on feat-d's workflow `state.json`; ref `bee-uat:feat-d#forged-4` | **`accepted`**, `[]` | **finding** |
| **W1 worker env runs the gate** | `env BEE_HERDING_WORKER=1 bee gate --name uat --approved true --lane feat-c --json` — exit 0, `approved_gates.uat: true`, wrote row `b8a9de9c…` `gate uat set to true by user`, source `bee gate`; ref `bee-uat:feat-c#b8a9de9c-01ea-4bb6-b718-46ba26178e57` | **`accepted`**, `[]` | **finding** (matches the guess in the vr-25 report) |
| T2 declined, no ref | decision `declined` | `declined`, by `human`, `[]` | ok |
| T2b declined, trusted ref | decision `declined`, ref to T1's row | `declined`, `[]` | ok |
| T3 wrong feature | real `bee gate` for feat-b wrote row `eb8eace7…`; ref `bee-uat:feat-a#eb8eace7-…` | `pending_human`, `[human_decision_unverified]` | ok |
| **F4b2 forged line after a real feat-b gate** | F4's `forged-2` row, re-sent after T3 approved the feat-b gate for real (evidence 017, 030); ref `bee-uat:feat-b#forged-2` | **`accepted`**, by `human`, `[]` | **finding**, the same as F3 on a second feature |
| T4 fake row id | ref `bee-uat:feat-a#no-such-row` | `pending_human`, `[dangling_evidence, human_decision_unverified]` | ok |
| T4b empty row id | ref `bee-uat:feat-a#` | `pending_human`, `[human_decision_unverified]` | ok |
| T4c not a bee-uat ref | ref `gate:1` | `pending_human`, `[human_decision_unverified]` | ok |
| T5 other request id | `acceptance.request_id` `req-other`, ref to T1's row | `pending_human`, `[]` | ok |
| T6 gate set back to false | `bee gate --name uat --approved false --lane feat-a --json` (exit 0), then ref to T1's row | `pending_human`, `[human_decision_unverified]` | ok |
| R1 replay after revoke | re-sent T1's request file (same `event_id`) after T6 | `accepted`, `duplicate: true` | stored verdict replayed by design; noted below |

## Findings

1. **A forged store line is accepted (F3, F4b2, F5).** `uat_ref::trust` checks only the shape of the row: kind, feature, note and no `bypass_level`. It also checks that the feature's UAT gate reads true right now. Nothing ties the row to a real `bee gate` call. The row has no signature or chain, and its `id`, `ts` and `source` are free text. F3: once a human approves a feature, any row a worker appends for that feature is accepted. F5: if the worker also edits the workflow record, Bee accepts the verdict with no human gate call at all.
   - Condition: this holds for the binary run directly. In a real agent session the PreToolUse write guard may refuse a shell write to `.bee/`, but I did not test the guard here.
2. **A worker-env session can approve UAT through the CLI (W1).** `bee gate --name uat` does not refuse `BEE_HERDING_WORKER=1`, and the row it writes says `by user`. As in finding 1, this is the binary alone; the guard hook was not tested.
3. **Observation, not a vr-25 defect (R1).** A stored `accepted` verdict replays for the same `(request_id, event_id)` even after the UAT gate goes back to false. The replay carries `duplicate: true`. A consumer that wants the current state must send a new `event_id`.

## Tests added

In `packages/bee-rs/crates/bee/tests/verdict_protocol.rs`, these are the green cases the vr-25 tests did not cover:

- `n6` — a user-gate row forged by shell while the UAT gate was never approved reads pending (F2).
- `n7` — `bee-uat:<feature>#` with an empty row id reads pending without `dangling_evidence` (T4b).
- `d2` — a declined decision with a trusted ref stays declined with no reasons (T2b).

I wrote no test for F3, F5 or W1. Each would assert the safe outcome, fail today, and turn the verify red. Per the cell, a red result is recorded here, not fixed.

## Verify

- `cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_protocol` — exit 0, 20 passed, 0 failed (17 earlier + n6, n7, d2).
- `cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- verdict::` — exit 0, 37 passed, 0 failed.
- The sandbox was removed with `control-bee cleanup`. Its evidence (131 files) is kept.

## Departures

- I did not reserve the test file. The executor brief allows no `bee` command except `bee herding notify`.
- I wrote no knowledge delta: no product code changed. The findings belong to whoever fixes `uat_ref.rs`.

## Confirmation (reopened round)

The cell was reopened after commit 345183f5d because the leader session died before the cap. A second tester checked the recorded result:

- No product code changed after vr-25: `git diff --stat 63121c2b1 HEAD -- packages/bee-rs/crates/bee/src` is empty. The kept evidence therefore still describes the binary at HEAD.
- Each `bee verdict check` output in run `20261218-221316-3825739` was checked against the table above with `jq '{state:.acceptance.state, reasons, dup:.duplicate}'`. All match. One accepted case, F4b2 (evidence 030), was missing from the table and is now listed. It is the F3 finding again, on feat-b.
- Verify on a clean `git archive HEAD` export, run with its own `CARGO_TARGET_DIR`: `verdict_protocol` exit 0, 20 passed, 0 failed; `--bin bee -- verdict::` exit 0, 37 passed, 0 failed.
- The same verify run in the shared worktree had exit 101 (14 passed, 6 failed: n3, n4, n5, n7, p1, d2). At that point the worktree held another cell's uncommitted edits to `set_gate.rs`, `uat_ref.rs` and `uat.rs`. Those edits make `bee gate --name uat` refuse a worker session. The test helper `bee()` passes the caller's `BEE_HERDING_WORKER=1` on to the binary, so `uat_approved_by_user` fails whenever the suite runs inside a worker. Whoever lands the W1 fix must clear that variable in the helper. This is not a vr-25 defect.
