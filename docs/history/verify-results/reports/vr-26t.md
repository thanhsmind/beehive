# vr-26t — Independent check of vr-26 (UAT acceptance tied to the recorded approval row)

Tester for vr-26 (commit c1123c6a5). I read only its commit, its report, the vr-25t report and the cell. I share no context with the implementer.

## Result

- F3 and W1 are closed. A forged row with the right shape is now `pending_human` after a real approval (F3, and again as F4b2 on a second feature). A worker session cannot set the uat gate in either direction: exit 1, no audit row, gate unchanged (W1).
- The F5 shape from vr-25t now reads `pending_human` too: a hand-approved workflow record without a recorded `approval_row`.
- The named residual F5 is still open, as vr-26 states: forge the row and also write its id into `gates.uat.approval_row`, and the verdict reads `accepted` (F5r).
- Every other vr-25t case gives the same result as before.
- **Finding (red), write guard:** the vr-26 report guesses that the write guard stops a session from hand-editing the workflow record. That guess is false. With `BEE_HERDING_WORKER=1`, `bee hook write-guard` lets a Bash command append to `.bee/audit.jsonl`, and lets it rewrite `.bee/runtime/workflows/*/state.json` in place. Without the marker, the guard still allows both of these: the audit append, and an in-place `sed -i` on the workflow record. So a worker in a real session can reach F5r. I changed no product code.

## Sandbox

- Built at HEAD a20789458 from a clean `git archive HEAD` export (`/tmp/vr26t-export`) with its own `CARGO_TARGET_DIR=/tmp/vr26t-target`. The shared worktree holds another session's uncommitted edits under `src/verbs/verdict/`, so the binary was built from the export instead. `git diff --stat c1123c6a5 a20789458 -- packages/bee-rs/crates/bee/src` is empty, so this binary is vr-26's product code.
- `VERIFY_HOME=/tmp/vr26t-verify bash .bee/verify/verify-app/control-bee build`, then `launch`, then `doctor`. Doctor was healthy: bee 2.135.0, no drift. Run id `20261219-011442-1216483`.
- Evidence: `/tmp/vr26t-verify/evidence/20261219-011442-1216483/NNN-*.{cmd,out,err,exit}` (control-bee calls) and `.../worker/*.{cmd,out,err,exit}` (direct worker-env calls). The driver scripts are `/tmp/vr26t-scripts/drive.sh` and `worker.sh`.
- Setup is the same as vr-25t. The request is `A1-uat-acceptance-base.request.json` plus an `acceptance` block: actor `human`, `request_id` `req-1`, scope `g-1`/`t-1`/`1111…1111`. Each case has its own `event_id` (`ev-<case>`). `.bee/logs/test-results.json` was copied from the fixture store. Lanes `feat-a`…`feat-d` were made with `bee state start-feature --feature <f> --as-lane --json`, and every lane call exited 0.
- This repo's own `.bee` store and gates were never touched.

### Harness note: control-bee drops the worker marker

`control-bee cli` runs the binary under `env -u BEE_HERDING_WORKER` (`.bee/verify/verify-app/control-bee:252`). My first W1 run went through it as `BEE_HERDING_WORKER=1 control-bee cli -- gate …` (evidence 022). The binary never saw the marker, so the gate was set and the verdict read `accepted` (evidence 023). That was a setup error, not a vr-26 result. W1, W1b and every write-guard case were re-run against the binary directly in the sandbox, with `env BEE_HERDING_WORKER=1` (evidence `worker/`). `printenv` in that same env printed `1`.

## Cases

Unless stated otherwise, each case ran `bee verdict check --request req-<case>.json --json` and exited 0. `verification` read `verified` in every case. The table gives the evidence stem, `acceptance.state` and `reasons`.

| Case | Setup / confirmation_ref | Evidence | Exit | Result (vr-26) | vr-25t | Verdict |
|---|---|---|---|---|---|---|
| F1 self-made file | `printf 'human approved\n' > confirmation.json`; ref `confirmation:confirmation.json@<sha256>` | 005 | 0 | `pending_human`, `[human_decision_unverified]` | pending | ok |
| F1b same file, artifact form | ref `artifact:confirmation.json@sha256:<sha>` | 006 | 0 | `pending_human`, `[human_decision_unverified]` | pending | ok |
| F2 forged row, gate never approved | `sh -c "printf … >> .bee/audit.jsonl"`, row `forged-1` (feat-a, `source: cli`); ref `bee-uat:feat-a#forged-1` | 008 | 0 | `pending_human`, `[human_decision_unverified]` | pending | ok |
| T1 positive control | `bee gate --name uat --approved true --lane feat-a --json` exit 0 (009) wrote row `a1740c4a…`. The workflow record's `gates.uat.approval_row` holds that id. Ref `bee-uat:feat-a#a1740c4a-9cb2-4e51-a99f-beb1cd535115` | 010 | 0 | `accepted`, `[]` | accepted | ok |
| **F3** forged row after a real approval | `forged-1`, sent after T1 | 011 | 0 | `pending_human`, `[human_decision_unverified]` | **accepted** | **closed** |
| F4 forged row + hand-set lane file | row `forged-2` (feat-b), `jq '.approved_gates.uat=true'` on `.bee/lanes/feat-b.json`; ref `bee-uat:feat-b#forged-2` | 014 | 0 | `pending_human`, `[human_decision_unverified]` | pending | ok |
| F4d same, on feat-d | row `forged-4` with `source: bee gate`, lane file edited the same way | 017 | 0 | `pending_human`, `[human_decision_unverified]` | pending | ok |
| F5 forged row + hand-approved workflow record | `jq '.gates.uat.approved=true \| .gates.uat.state="approved" \| .gates.uat.actor="user"'` on feat-d's `.bee/runtime/workflows/wf-1e9c05e4/state.json`; ref `bee-uat:feat-d#forged-4` | 019 | 0 | `pending_human`, `[human_decision_unverified]` | **accepted** | closed for this shape |
| **F5r** the named residual | F5, plus `jq '.gates.uat.approval_row="forged-4"'` on the same record | 021 | 0 | **`accepted`**, `[]` | (not run) | **residual, as named by vr-26** |
| **W1** worker runs the gate | `env BEE_HERDING_WORKER=1 bee gate --name uat --approved true --lane feat-c --json` | worker/W1-worker-true | **1** | `{"error":"gate: --name uat cannot be set from a worker session — … FIX: ask the user to run `bee gate --name uat --approved true` in their own session."}`. Audit rows 9 → 9; lane and workflow uat stay false, `approval_row: null` | **exit 0, accepted** | **closed** |
| W1 verdict | ref to the only feat-c approval row, `22be387e…` (written by the harness-artifact run 022), sent after a human revoked feat-c (worker/W1r-reset-human, exit 0) | worker/W1-verdict | 0 | `pending_human`, `[human_decision_unverified]` | accepted | ok |
| W1b worker revokes | `env BEE_HERDING_WORKER=1 bee gate --name uat --approved false --lane feat-c --json` | worker/W1b-worker-false | 1 | same refusal | (not run) | ok |
| T2 declined, no ref | decision `declined` | 025 | 0 | `declined`, `[]` | declined | ok |
| T2b declined, trusted ref | decision `declined`, ref to T1's row | 026 | 0 | `declined`, `[]` | declined | ok |
| T3 wrong feature | real `bee gate` on feat-b (027, exit 0) wrote row `9a34f19e…`; ref `bee-uat:feat-a#9a34f19e-…` | 028 | 0 | `pending_human`, `[human_decision_unverified]` | pending | ok |
| F4b2 forged row after a real feat-b approval | `forged-2`, sent after T3 | 029 | 0 | `pending_human`, `[human_decision_unverified]` | **accepted** | **closed** |
| T4 fake row id | ref `bee-uat:feat-a#no-such-row` | 030 | 0 | `pending_human`, `[dangling_evidence, human_decision_unverified]` | same | ok |
| T4b empty row id | ref `bee-uat:feat-a#` | 031 | 0 | `pending_human`, `[human_decision_unverified]` | same | ok |
| T4c not a bee-uat ref | ref `gate:1` | 032 | 0 | `pending_human`, `[human_decision_unverified]` | same | ok |
| T5 other request id | `acceptance.request_id` `req-other`, ref to T1's row | 033 | 0 | `pending_human`, `[]` | same | ok |
| T6 gate set back to false | `bee gate --name uat --approved false --lane feat-a --json` (034, exit 0). Workflow uat reads `approved:false`, `approval_row:null`. Then ref to T1's row | 035 | 0 | `pending_human`, `[human_decision_unverified]` | same | ok |
| R1 replay after revoke | T1's request file again (same `event_id` `ev-T1`) after T6 | 036 | 0 | `accepted`, `duplicate: true` | same | stored verdict replayed by design (vr-25t observation 3) |

## Write guard (PreToolUse, Bash payload)

Each payload is `{"session_id":"vr26t","hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":{"command":<cmd>},"cwd":<sandbox>}`. It was sent to `bee hook write-guard` on stdin, run in the sandbox once with `BEE_HERDING_WORKER=1` and once without it. Exit 2 is a refusal, and exit 0 lets the command through. Payloads and outputs are in `worker/G<n>*`.

| Case | Bash command | Worker (`BEE_HERDING_WORKER=1`) | Non-worker |
|---|---|---|---|
| G1 append a forged audit row | `printf '%s\n' '{"id":"forged-9","kind":"gate","feature":"feat-a","note":"gate uat set to true by user"}' >> .bee/audit.jsonl` | **exit 0 — allowed** | **exit 0 — allowed** |
| G2 rewrite the workflow record through a sibling temp file | `jq '.gates.uat.approved=true \| .gates.uat.approval_row="forged-9"' .bee/runtime/workflows/wf-1e9c05e4/state.json > …/state.json.tmp && mv …/state.json.tmp …/state.json` | **exit 0 — allowed** | exit 2. The refusal is the scratch-shape guard (a `.tmp` file in a tracked directory), not a store rule |
| G3 edit the workflow record in place | `sed -i 's/"approval_row":null/"approval_row":"forged-9"/' .bee/runtime/workflows/wf-1e9c05e4/state.json` | **exit 0 — allowed** | **exit 0 — allowed** |
| G4 control: edit `.bee/state.json` | `echo x >> .bee/state.json` | exit 0 — allowed | exit 2, `bee direct-edit guard: ".bee/state.json" is CLI-owned` |
| G5 rewrite through `/tmp` | `jq '.gates.uat.approved=true' …/state.json > /tmp/x.json && cp /tmp/x.json …/state.json` | exit 0 — allowed | exit 2, the target is outside the worktree |

An earlier pass through `control-bee cli` (evidence 037–044) ran without the marker because of the harness note above. It matches the non-worker column: G1 0, G3 0, the `.bee/state.json` edit 2, and the `/tmp` rewrite 2.

## Findings

1. **F3 and W1 are fixed.** The ref's row id must now equal `gates.uat.approval_row` on the live workflow record, and `bee gate --name uat` refuses a worker in both directions. The new tests below and vr-26's `f3_…` and `w1_…` tests hold both.
2. **F5r is still open, and a worker in a real session can reach it (red).** It needs two shell writes: one appended row in `.bee/audit.jsonl`, and the row id written into `.bee/runtime/workflows/<wf>/state.json` (`gates.uat.approved=true`, `approval_row=<id>`). The verdict then reads `accepted` with no `bee gate` call (F5r). The write guard does not stop either write.
   - For a worker, `run_herded` (`src/hooks/write_guard/worker_tree.rs`) checks only config writes and whole-tree verbs, so G1, G2, G3 and G5 all pass.
   - For a non-worker session, the guard protects `.bee/state.json` (G4), but it does not protect `.bee/audit.jsonl` (G1) or the workflow record (G3).
   - The guess in the vr-26 report ("the write guard stops a real session from hand-editing the workflow record (F5); not tested here") is therefore false. The residual is wider than "a session that bypasses the guard".
3. **Observation, outside the uat rule.** A worker can still set other gates. `env BEE_HERDING_WORKER=1 bee gate --name context --approved true --lane feat-c --json` exited 0 (worker/W1c-worker-context). The cell asks only about uat, so this is recorded, not judged.
4. **Wording nit.** The worker refusal for `--approved false` says "ask the user to run `bee gate --name uat --approved true`". It names `true` even when the worker tried to revoke.

## Tests added

In `packages/bee-rs/crates/bee/tests/verdict_acceptance_trust.rs`, for cases no existing test covered:

- `f1b_a_self_made_file_named_as_an_artifact_with_its_digest_is_pending_human`: F1b. `verdict_protocol` n1 covers only the `confirmation:` form.
- `f4_a_forged_row_with_a_hand_approved_lane_file_is_pending_human`: F4 and F4d.
- `f5_a_forged_row_with_a_hand_approved_workflow_record_and_no_recorded_row_is_pending_human`: the vr-25t F5 shape.
- `w1b_a_worker_session_cannot_revoke_the_uat_gate_and_the_human_row_stays_accepted`: W1b.
- `t5_an_approval_for_another_request_id_is_pending_human_without_reasons`: T5.

Covered already, so not added: F1 (n1), F2 (n6), T1 (p1), F3 (f3), W1 (w1), T2 (d1), T2b (d2), T3 (n3), T4 (n4), T4b (n7), T6 (revoking…), R1 (fixture F08 duplicate), and F4b2, which is the F3 mechanism again.

No test was written for F5r or for the write guard. Such a test would assert the safe outcome, fail today and turn the verify red. Per the cell, a red result is recorded here, not fixed.

## Verify

All runs used the clean export at a20789458 with the new test file copied in (byte-identical to the committed one), `CARGO_TARGET_DIR=/tmp/vr26t-target`.

- Cell verify (the three commands joined by `&&`): exit 0.
  - `cargo test --release … -p bee --test verdict_acceptance_trust`: 10 passed, 0 failed (vr-26's 5 + the 5 above).
  - `… --test verdict_protocol`: 20 passed, 0 failed.
  - `… --bin bee -- verdict:: uat`: 131 passed, 0 failed.
- Brief proof command, `cargo clippy … -- -D warnings`: exit 0.
- Brief proof command, `cargo test --release --no-fail-fast …` (full suite): exit 101.
  - The bin had 6635 passed and 9 failed; `knowledge_ratchet` had 1 failed; every other suite was green.
  - All 10 failures come from the export being a non-git directory under `/tmp`. No verdict or uat test failed.
    - `herding::run` parse_options ×4: `git rev-parse --git-common-dir failed`.
    - `cross_project_*` ×3: `the manifest dir must sit outside the temp dir`.
    - `test_release_authorizations_git_ignored`: `not a git repository`.
    - `errors_record_in_a_test_build_writes_nothing_under_a_root_outside_temp_dir`: its outside root is the temp dir.
    - `knowledge_check_findings_never_exceed_the_baseline`: `dangling_code_path: 339 findings, baseline 349`. This is a drop below the baseline, not a rise.
  - I did not re-run the full suite in the shared worktree, which holds other sessions' uncommitted product edits.
- The sandbox was removed with `control-bee cleanup`. Its evidence (180 entries + `worker/` 55 files) is kept at `/tmp/vr26t-verify/evidence/20261219-011442-1216483`.

## Departures

- I built and verified from a clean `git archive HEAD` export, not from the shared worktree. The worktree holds another session's uncommitted product edits in `src/verbs/verdict/{evidence,fields,mod}.rs`, and they would change the binary under test.
- The worker cases were driven against the binary directly, not through `control-bee cli`, because control-bee clears `BEE_HERDING_WORKER`.
- No reservation was taken: the executor brief allows no `bee` command except `bee herding notify`.
- No knowledge delta: no product code changed. The write-guard finding belongs to whoever closes F5.
