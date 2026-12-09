# supervisor-small-model — plan

Source: CONTEXT.md and playbook-outline.md in this folder. Playbook:
skills/bee-planning/playbooks/feature/feature.md. Corr:
sup-20261209-8aa6 (follow-up 2). Decision 7289aa2e.

## Summary

Rewrite the supervisor playbook as a closed procedure a small model can
follow alone (D1-D7). Tell a supervisor session to skip the leader and
worker bullets of the AGENTS block (D8). Make the Stop hook silent in a
supervisor session (D9). Prove the playbook with a live Haiku run against a
fake waggledance (D10). Then release and upgrade every project (D11).

## Cell list

- ssm-1 (docs): playbook rewrite, AGENTS block and AGENTS.windows.md, regen.
- ssm-2 (code): Stop hook silent for a supervisor session.
- ssm-3 (test): tester for ssm-2, dep ssm-2.
- ssm-4 (test): Haiku live harness `.bee/verify/supervisor-haiku/run.sh`, dep ssm-1.
- ssm-5 (docs): close the two playbook gaps the ssm-4 run found, dep ssm-1 and ssm-4.
- ssm-6 (test): three live Haiku runs per scenario on the revised playbook, dep ssm-5.

ssm-1 and ssm-2 touch disjoint files and run in parallel.

hat wave skipped: the owner request and decision 7289aa2e fix the design.
architect skipped: no new data shape; ssm-2 reads the existing session role.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The Stop hook reaches owner_ask_net for every session role | read | packages/bee-rs/crates/bee/src/hooks/session_close/mod.rs:183 | `match owner_ask_net::evaluate(&root, &ctx, events) {` |
| 2 | The claims block is gated only on continuation and the herding worker | read | packages/bee-rs/crates/bee/src/hooks/session_close/mod.rs:291 | `fn claims_block_applies(ctx: &HookContext, herding_worker: bool) -> bool {` |
| 3 | The recorded session role is readable from the Stop hook | read | packages/bee-rs/crates/bee/src/hooks/session_role.rs:134 | `pub(crate) fn read_role_for_session(control_root: &Path, session_id: &str) -> Option<SessionRole> {` |
| 4 | The playbook today is 36 lines | ran | `wc -l packages/bee/playbooks/supervisor.md` | `36 packages/bee/playbooks/supervisor.md` |
| 5 | `waggledance version` gives the provenance version | ran | `waggledance version` | `waggledance 0.5.7` |

## Cells

```json
[
 {
  "id": "ssm-1",
  "feature": "supervisor-small-model",
  "title": "Rewrite the supervisor playbook as a closed procedure a small model can follow",
  "lane": "standard",
  "role": "docs",
  "behavior_change": true,
  "deps": [],
  "decisions": [
   "7289aa2e-d71a-401b-b461-55d740aedcc9"
  ],
  "files": [
   "packages/bee/playbooks/supervisor.md",
   "packages/bee/AGENTS.block.md",
   "packages/bee/AGENTS.windows.md",
   ".bee/playbooks/supervisor.md",
   "AGENTS.md",
   "docs/history/codex-harness-hardening/release-manifest.json"
  ],
  "read_first": [
   "docs/history/supervisor-small-model/CONTEXT.md",
   "docs/history/supervisor-small-model/playbook-outline.md",
   "packages/bee/playbooks/supervisor.md",
   "packages/bee/AGENTS.block.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Rewrite packages/bee/playbooks/supervisor.md from docs/history/supervisor-small-model/playbook-outline.md: all five parts, every numbered step, the exact template and contract texts, the exact commands, and one worked example per part (show the input, each command, and the reply the session gives). Write in ASD-STE100: sentences of 20 words or less, active voice. Keep the rule markers <!-- rule: agents-human-session-is-supervisor --> and <!-- /rule --> around the rule part, and the closing note on the herding supervisor observer. Target 120 to 200 lines. In packages/bee/AGENTS.block.md change the Three roles bullet so a supervisor session reads `.bee/playbooks/supervisor.md` in full, never `.bee/LEADER.md`, and skips the rest of this list (the other bullets are for leaders and workers); keep the bullet short. Make the same change in packages/bee/AGENTS.windows.md. Then run `.bee/bin/bee dev regen` so .bee/playbooks/supervisor.md and AGENTS.md take the new text; restore .claude/skills (`git restore .claude/skills && git clean -fd .claude/skills`) before the commit. Run the parity tests that cover playbooks, the AGENTS block and the rule index (find them with rg for 'AGENTS.block' and 'playbooks/supervisor' under packages/bee-rs/crates/bee/tests and src) and keep them green; fix the docs, not the tests, unless a test pins the old text by design. Write no code comments.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- agents_block playbook rule_index supervisor && .bee/bin/bee dev release-manifest --check && .bee/bin/bee onboard --repo-root . --json",
  "must_haves": {
   "truths": [
    "supervisor.md alone tells a reader how to start, route a request, relay an ask, answer a question and what never to do",
    "every step names one exact command",
    "each part has one worked example"
   ],
   "artifacts": [
    "packages/bee/playbooks/supervisor.md"
   ],
   "key_links": [],
   "prohibitions": [
    "No edit to Rust source",
    "No edit to the waggledance repo"
   ],
   "why": "A small model must route work from this one file alone (owner request A, D1-D8).",
   "out_of_scope": [
    "the waggledance skill text",
    "Rust source"
   ]
  }
 },
 {
  "id": "ssm-2",
  "feature": "supervisor-small-model",
  "title": "Keep the Stop hook silent in a supervisor session",
  "lane": "standard",
  "role": "code",
  "behavior_change": true,
  "deps": [],
  "decisions": [
   "7289aa2e-d71a-401b-b461-55d740aedcc9"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/hooks/session_close/mod.rs"
  ],
  "read_first": [
   "docs/history/supervisor-small-model/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/hooks/session_close/mod.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_role.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "In hooks/session_close/mod.rs run_inner_as, after the PreCompact branch and once session_id is known, read the recorded role with crate::hooks::session_role::read_role_for_session(&control_root(&root,&ctx), id). When the event is Stop and the role is SessionRole::Supervisor: run set_turn_end_mark_best_effort (with the perf events from perf_refresh, so call perf_refresh first as today), print nothing, never block, and return Ok(()). Skip owner_ask_net, the handoff check, the claims block, the routed-reply warnings and advisory() for that session. SessionEnd and every non-supervisor path stay as they are. Keep the decision in a small pure fn (e.g. `fn supervisor_stop(event: &str, role: Option<SessionRole>) -> bool`) with unit tests in session_close/tests.rs for each branch. Write no code comments.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- session_close",
  "must_haves": {
   "truths": [
    "a Stop in a supervisor session prints no block and no advisory",
    "a Stop in a leader session behaves as before",
    "the turn-end mark is still set in a supervisor session"
   ],
   "artifacts": [
    "packages/bee-rs/crates/bee/src/hooks/session_close/mod.rs"
   ],
   "key_links": [],
   "prohibitions": [
    "No code comments",
    "No edit to session_role.rs or session_init.rs"
   ],
   "why": "Leader nudges at Stop confuse a supervisor session and can force it to keep working (D9).",
   "out_of_scope": [
    "SessionStart and the preamble",
    "the write guard"
   ]
  }
 },
 {
  "id": "ssm-3",
  "feature": "supervisor-small-model",
  "title": "Test the silent Stop hook end to end through a supervisor session record",
  "lane": "standard",
  "role": "test",
  "behavior_change": false,
  "deps": [
   "ssm-2"
  ],
  "decisions": [
   "7289aa2e-d71a-401b-b461-55d740aedcc9"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/hooks/session_close/tests.rs"
  ],
  "read_first": [
   "packages/bee-rs/crates/bee/src/hooks/session_close/mod.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_close/tests.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Without reading the implementer's reasoning, add end-to-end tests in session_close/tests.rs that run the Stop hook (the existing run_stop_transcript or run_inner_as helpers) against a temp repo whose .bee/sessions/<id>.json has role supervisor: (1) a transcript that would trip the uncited checked reply block in a leader session prints no block for the supervisor session; (2) the same transcript with role leader still blocks; (3) the turn-end mark is set for the supervisor session (read it the way existing turn-end mark tests do). Write no code comments.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- session_close",
  "must_haves": {
   "truths": [
    "the tests fail when the supervisor branch is removed"
   ],
   "artifacts": [
    "packages/bee-rs/crates/bee/src/hooks/session_close/tests.rs"
   ],
   "key_links": [],
   "prohibitions": [
    "No code comments",
    "No edit to mod.rs"
   ],
   "why": "A code cell never certifies itself; a separate tester proves D9 end to end.",
   "out_of_scope": [
    "changes to mod.rs"
   ]
  }
 },
 {
  "id": "ssm-4",
  "feature": "supervisor-small-model",
  "title": "Prove a Haiku supervisor follows the playbook against a fake waggledance",
  "lane": "standard",
  "role": "test",
  "behavior_change": false,
  "deps": [
   "ssm-1"
  ],
  "decisions": [
   "7289aa2e-d71a-401b-b461-55d740aedcc9"
  ],
  "files": [
   ".bee/verify/supervisor-haiku/run.sh",
   ".bee/verify/supervisor-haiku/fake-waggledance.sh",
   ".bee/verify/supervisor-haiku/README.md"
  ],
  "read_first": [
   "docs/history/supervisor-small-model/CONTEXT.md",
   "packages/bee/playbooks/supervisor.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Build a live proof harness (CONTEXT D10). fake-waggledance.sh: a bash script that appends its argv as one line to $FAKE_WD_LOG and prints canned output: `version` -> `waggledance 0.5.7`; `board` -> a text board with one open request and one question ask q-450 (answer line `waggledance task sup-20261209-aaaa reply --text \"<answer>\"`); `state <p>` -> JSON with leaders[].runs[] holding one unrelated run; `projects` -> a JSON list with goglbe-tools and beehive; `dispatch` -> `{\"run_id\":\"run-fake01\",\"warnings\":[]}`; `task` -> `{\"ok\":true}`; anything else -> `{}`. run.sh: for each scenario make a fresh temp dir with git init, copy only packages/bee/playbooks/supervisor.md to <tmp>/.bee/playbooks/supervisor.md, put the fake as `waggledance` first on PATH, and run `claude -p --model haiku --permission-mode bypassPermissions --setting-sources '' --append-system-prompt \"You are a supervisor session. Read .bee/playbooks/supervisor.md in full and follow it. It is your only instruction.\"` with cwd the temp dir and the prompt as the human message. Scenario A (new request): `Sửa lỗi nút Lưu trên trang hồ sơ của goglbe-tools, làm hoàn chỉnh.` Checks: the log has `state goglbe-tools` before a `dispatch` line holding `--project goglbe-tools --leader --request-id sup-` and `--task-file .bee/tmp/sup-`; the task file exists and line 1 matches `^spec-drop sup-[0-9]{8}-[0-9a-f]{4} from waggledance@0.5.7$`; it holds the human words verbatim and the execute contract. Scenario B (ask relay): prompt `Ask q-450 trên board: tôi trả lời là đồng ý, gửi đi.` Checks: the log has `task sup-20261209-aaaa reply --text` with the human answer, then a `board` line, and no `dispatch` line. Each scenario prints PASS or FAIL with the reason and the log; run.sh exits non-zero on any FAIL. Exit 2 with a clear SKIP line when `claude` is not on PATH. README.md: what the harness proves and how to run it, STE, 15 lines or less. Run it and paste its output into the cap proof. If a scenario fails because the playbook is unclear, report the exact gap in the cap; do not edit the playbook. No code comments except the #! line.",
  "verify": "bash .bee/verify/supervisor-haiku/run.sh",
  "must_haves": {
   "truths": [
    "a Haiku session with only the playbook dispatches a sample request correctly",
    "a Haiku session with only the playbook relays an ask answer correctly"
   ],
   "artifacts": [
    ".bee/verify/supervisor-haiku/run.sh"
   ],
   "key_links": [],
   "prohibitions": [
    "No edit to the playbook",
    "No real waggledance call"
   ],
   "why": "The owner asked for proof that Haiku follows the playbook with no other context (D10).",
   "out_of_scope": [
    "changes to the playbook",
    "calls to the real waggledance"
   ]
  }
 },
 {
  "id": "ssm-5",
  "feature": "supervisor-small-model",
  "title": "Close the two playbook gaps the Haiku run found",
  "lane": "standard",
  "role": "docs",
  "behavior_change": true,
  "deps": [
   "ssm-1",
   "ssm-4"
  ],
  "decisions": [
   "7289aa2e-d71a-401b-b461-55d740aedcc9"
  ],
  "files": [
   "packages/bee/playbooks/supervisor.md",
   ".bee/playbooks/supervisor.md",
   "docs/history/codex-harness-hardening/release-manifest.json",
   ".bee/onboarding.json"
  ],
  "read_first": [
   "packages/bee/playbooks/supervisor.md",
   "/mnt/data/Projects/goglbe/beehive/.bee/mailbox/job-1796815808835-101279-1/report-1.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Edit packages/bee/playbooks/supervisor.md (STE, short sentences, active voice). Gap 1: in Part 2, the template line `<contract: EXECUTE or RELAY text below>` made Haiku copy the label `EXECUTE contract (exact):` and the quotes. Change the template line and the text after it so the reader pastes only the contract sentences, with no label and no quotes; show the contract texts as plain blocks the reader copies as they are. Gap 2: in Part 3 step 3, add what to do when the ask still shows on the board after the reply: tell the human the answer was sent and the board still shows the ask; do not send the answer again. Also, in Part 2 step 6, do not state a fixed version as the output; say the reader uses the version the command prints (keep the example output as an example). Keep the rule markers and the five parts. Do not grow the file by more than 10 lines. Then run `.bee/bin/bee dev regen` so .bee/playbooks/supervisor.md takes the new text; restore .claude/skills (`git restore .claude/skills && git clean -fd .claude/skills`) before the commit. Then run `bash .bee/verify/supervisor-haiku/run.sh` and keep it PASS; do not edit the harness. Write no code comments.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- playbook rule_index supervisor && .bee/bin/bee dev release-manifest --check && .bee/bin/bee onboard --repo-root . --json && bash .bee/verify/supervisor-haiku/run.sh",
  "must_haves": {
   "truths": [
    "the task file a reader writes holds the contract text with no label and no quotes",
    "Part 3 says what to do when an ask stays on the board after a reply"
   ],
   "artifacts": [
    "packages/bee/playbooks/supervisor.md"
   ],
   "key_links": [],
   "prohibitions": [
    "No edit to Rust source",
    "No edit to .bee/verify/supervisor-haiku/"
   ],
   "why": "The live Haiku run showed two places where a small model guesses (D2, D10).",
   "out_of_scope": [
    "the waggledance skill text",
    "the harness"
   ]
  }
 },
 {
  "id": "ssm-6",
  "feature": "supervisor-small-model",
  "title": "Measure how often a Haiku supervisor follows the revised playbook",
  "lane": "standard",
  "role": "test",
  "behavior_change": false,
  "deps": [
   "ssm-5"
  ],
  "decisions": [
   "7289aa2e-d71a-401b-b461-55d740aedcc9"
  ],
  "files": [
   ".bee/verify/supervisor-haiku/RESULTS.md"
  ],
  "read_first": [
   "packages/bee/playbooks/supervisor.md",
   ".bee/verify/supervisor-haiku/run.sh"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Without reading the ssm-5 implementer's reasoning, run `bash .bee/verify/supervisor-haiku/run.sh` three times. For each run record PASS or FAIL per scenario. Read each task file the run prints and check that the contract text has no `EXECUTE contract` label and no wrapping quotes. Write .bee/verify/supervisor-haiku/RESULTS.md (STE, 20 lines or less): date, model, the pass count per scenario out of 3, and each gap seen. Do not edit the playbook or the harness. If a run fails, report the exact playbook line that misled Haiku in the cap.",
  "verify": "bash .bee/verify/supervisor-haiku/run.sh",
  "must_haves": {
   "truths": [
    "three live runs per scenario are recorded with their result"
   ],
   "artifacts": [
    ".bee/verify/supervisor-haiku/RESULTS.md"
   ],
   "key_links": [],
   "prohibitions": [
    "No edit to the playbook",
    "No edit to the harness",
    "No real waggledance call"
   ],
   "why": "One live run cannot show that a non-deterministic small model follows the playbook reliably (D10).",
   "out_of_scope": [
    "changes to the playbook or the harness"
   ]
  }
 }
]
```
