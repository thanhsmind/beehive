# handoff-reading-and-followup — plan

Lane: standard. Class: bugfix. Source: spec-drop sup-20261202-c3a0.
Decisions: D1-D4 in CONTEXT.md.
Playbook: skills/bee-planning/playbooks/bugfix.md (situation bugfix/bug-fix.md).

## Summary

Fix two defects in the leader handoff. A missing or 0 context reading no longer
counts as past the mark, and `bee state handoff send` labels a handoff with its
real reason. The handoff follow-up does not order a merge that the owner holds,
and a lost follow-up of a lost run stops the chain and goes to the owner.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|---|---|---|---|
| 1 | handoff send uses 0 when no reading exists | read | packages/bee-rs/crates/bee/src/verbs/state_group/sessions.rs:904 | `.unwrap_or(0);` |
| 2 | handoff send always labels the task as a context-mark handoff | read | packages/bee-rs/crates/bee/src/verbs/state_group/sessions.rs:923 | `&crate::verbs::handoff_door::HandoffReason::ContextMark { tokens, mark },` |
| 3 | the "past the mark" first line comes from compose_task_text | read | packages/bee-rs/crates/bee/src/verbs/handoff_door.rs:227 | `"Handoff from previous leader session (context {n_k}k tokens past {m_k}k mark).\n"` |
| 4 | the follow-up text is written by bee, not the waggledance daemon | read | packages/bee-rs/crates/bee/src/verbs/handoff_ledger.rs:317 | `"Follow-up of handoff run {old_run}: it ended {run_status} but these deliverables are unmet: {deliverables}.` |
| 5 | decide sends a follow-up for a done or lost run with no owner-hold check | read | packages/bee-rs/crates/bee/src/verbs/handoff_ledger.rs:148 | `if norm != "done" && norm != "lost" {` |
| 6 | the 0k handoffs came in chains of handoff runs | ran | `waggledance runs --limit 2000 --full` | `2026-11-28T04:54:57.592365123Z jarvis run-6a3a689f51a59a76 done fu=run-99acbfbdfc721cf6` |
| 7 | the session merge record is readable per session | read | packages/bee-rs/crates/bee/src/integration_queue.rs:657 | `pub(crate) fn merged_feature_of(control_root: &Path, session_id: &str) -> Option<String> {` |


## Cells

| Cell | Role | Files | Depends on |
|---|---|---|---|
| hrf-1 | code | handoff_door.rs, state_group/sessions.rs, write_guard/main.rs | - |
| hrf-1c | test | handoff_door.rs, feature_group.rs (tests), write_guard/main.rs (tests) | hrf-1 |
| hrf-2 | code | handoff_ledger.rs | - |
| hrf-2c | test | handoff_ledger.rs (tests) | hrf-2 |
| hrf-1d | test | tests/handoff_self_drive.rs | hrf-1 |
| hrf-3 | code | handoff_ledger.rs | hrf-2c |
| hrf-3c | test | handoff_ledger.rs (tests) | hrf-3 |
| hrf-4 | writer | sessions-lanes-and-identity.md | all |
| hrf-4c | test | sessions-lanes-and-identity.md | hrf-4 |

hrf-1 and hrf-2 touch different files and run in parallel. Each code cell
commits its failing tests first, then the fix. A separate tester checks
each code cell.

```json
[
 {
  "id": "hrf-1",
  "feature": "handoff-reading-and-followup",
  "title": "Treat a 0 context reading as no reading and label handoff send by its real reason",
  "lane": "standard",
  "role": "code",
  "deps": [],
  "decisions": [
   "d7dd4043-d1df-48ad-ba08-73d5c91be63a",
   "63211c56-a32b-40b3-a5de-5db10a9f317d"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/handoff_door.rs",
   "packages/bee-rs/crates/bee/src/verbs/state_group/sessions.rs",
   "packages/bee-rs/crates/bee/src/hooks/write_guard/main.rs"
  ],
  "read_first": [
   "docs/history/handoff-reading-and-followup/CONTEXT.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Implement D1 and D2 of docs/history/handoff-reading-and-followup/CONTEXT.md, test first. Step 1: add failing unit tests in handoff_door.rs tests: (a) session_context_tokens returns None for a record with context.tokens 0; (b) context_mark_due returns None for tokens 0 with mark 120000; (c) compose_task_text for the new non-mark reasons never contains the word 'past' and names the reason ('after merging feature <x>', 'requested below the 120k mark; context 45k', 'requested; no context reading'). Run them and see them fail; commit the failing tests alone first (subject 'Add failing tests for zero context readings and handoff send labels'). Step 2: fix. In handoff_door.rs, session_context_tokens filters out 0. Add HandoffReason variants (for example AfterMerge { merged: String, tokens: Option<u64>, mark: u64 } and Requested { tokens: Option<u64>, mark: u64 }) whose first line is 'Handoff from previous leader session (after merging feature <x>).' and 'Handoff from previous leader session (requested below the <m>k mark; context <n>k).' or '(requested; no context reading).'; keep the ContextMark body layout (Current feature / Open or claimed cells, or the Requested feature route block) for these variants; extend the request-id attempt mapping near handoff_door.rs:396. In state_group/sessions.rs run_handoff_send (near lines 898-925): drop .unwrap_or(0); choose ContextMark only when the reading is present, above 0, the mark is not 0, and tokens >= mark; else AfterMerge when crate::integration_queue::merged_feature_of(control root, sid) is Some; else Requested. In hooks/write_guard/main.rs record_session_context_if_bee_verb: do not write a 0 reading. No code comments. Keep handoff_context_tokens default and advisory behavior unchanged. Commit the fix (imperative subject, trailer 'cell: hrf-1'). Bee commands you may run: bee cells cap, bee herding notify; never bee dispatch.",
  "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- handoff",
  "must_haves": {
   "truths": [
    "a session record with context.tokens 0 makes context_mark_due return None",
    "a handoff send below the mark or with no reading writes no 'past' in its first line",
    "the failing tests commit lands before the fix commit"
   ],
   "prohibitions": [
    "No change to DEFAULT_HANDOFF_MARK or the 120000 value",
    "No code comments",
    "No edit outside the listed files"
   ],
   "why": "9 of 96 handoffs read 'context 0k tokens past 120k mark' and 11 more fired below the mark with the same label (spec-drop sup-20261202-c3a0).",
   "out_of_scope": [
    "The 120000 handoff_context_tokens value",
    "Turning the advisory mark into a hard stop",
    "The waggledance daemon"
   ]
  },
  "behavior_change": true
 },
 {
  "id": "hrf-1c",
  "feature": "handoff-reading-and-followup",
  "title": "Check the zero-reading and send-label fix independently",
  "lane": "standard",
  "role": "test",
  "deps": [
   "hrf-1"
  ],
  "decisions": [
   "d7dd4043-d1df-48ad-ba08-73d5c91be63a",
   "63211c56-a32b-40b3-a5de-5db10a9f317d"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/handoff_door.rs",
   "packages/bee-rs/crates/bee/src/verbs/feature_group.rs",
   "packages/bee-rs/crates/bee/src/hooks/write_guard/main.rs"
  ],
  "read_first": [
   "docs/history/handoff-reading-and-followup/CONTEXT.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Independently verify hrf-1 against D1 and D2 of docs/history/handoff-reading-and-followup/CONTEXT.md. Read the hrf-1 diff (git log --oneline -4; git show). Confirm the failing-test commit precedes the fix commit. Add any missing test: context_mark_refusal must not refuse for a session record with tokens 0 (follow the test style near feature_group.rs:1904); the write guard must not record a 0 reading when the transcript's last usage row sums to 0. Run the scoped tests and record the output. Commit new tests with trailer 'cell: hrf-1c'. No code comments. Bee commands you may run: bee cells cap, bee herding notify; never bee dispatch.",
  "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- handoff",
  "must_haves": {
   "truths": [
    "a test proves a 0 reading never refuses a verb for the mark"
   ],
   "prohibitions": [
    "No change to production code; when a test proves a defect, report BLOCKED instead"
   ],
   "why": "A code cell never certifies itself; a separate tester proves the zero-reading path end to end.",
   "out_of_scope": [
    "The 120000 handoff_context_tokens value",
    "Turning the advisory mark into a hard stop",
    "The waggledance daemon"
   ]
  },
  "behavior_change": false
 },
 {
  "id": "hrf-2",
  "feature": "handoff-reading-and-followup",
  "title": "Hold the handoff follow-up for owner-held merges and stop after a lost chain",
  "lane": "standard",
  "role": "code",
  "deps": [],
  "decisions": [
   "0d69d183-0abf-448f-a6af-f31627346c3b",
   "c3e67d31-500f-4890-b409-8db56d1c1841"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/handoff_ledger.rs"
  ],
  "read_first": [
   "docs/history/handoff-reading-and-followup/CONTEXT.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Implement D3 and D4 of docs/history/handoff-reading-and-followup/CONTEXT.md in verbs/handoff_ledger.rs, test first. Step 1: add failing tests: (a) decide on a done run with an unmet branch and a task_text holding the merge for the owner ('Standing orders: merge the worktree on the owner's ok.') returns a WaitingOnOwner verdict, not FollowUp; (b) the same with uat_stop 'merge' (pass the config fact into decide as a parameter, for example a held flag computed by the caller, or a small facts struct) returns WaitingOnOwner; (c) decide on a lost run whose row's last follow-up has parent_status Some(\"lost\") returns NeedsOwner, while a lost first run still returns FollowUp; (d) old ledger JSON without parent_status still parses. See them fail; commit the failing tests alone first. Step 2: fix. Add FollowUp.parent_status: Option<String> with #[serde(default)] and set it to run_status in dispatch_followup. Add CheckVerdict::WaitingOnOwner { unmet } and CheckOutcome::WaitingOnOwner { unmet } (row.status = NeedsOwner, written, no dispatch) with report line 'waiting on owner: branch <b> waits for the owner's merge approval'. Name the lost chain in the report line, for example 'needs-owner: follow-up run <id> of a lost run also ended lost; unmet: <b>'. Owner-held detection: crate::uat::uat_stop_config(main_root) == Some(UatStop::Merge), or the task text has a sentence (split on . ; newline) that contains 'merge' and one of: owner's ok, owner's okay, owner's approval, owner's go, owner's say-so, owner approves, owner approval, owner ok (case-insensitive, normalize the typographic apostrophe). Keep the 3-follow-up cap. No code comments. Commit the fix with trailer 'cell: hrf-2'. Bee commands you may run: bee cells cap, bee herding notify; never bee dispatch.",
  "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- handoff_ledger",
  "must_haves": {
   "truths": [
    "an owner-held merge produces no follow-up dispatch and a waiting-on-owner report",
    "a lost follow-up of a lost run produces no further follow-up",
    "the failing tests commit lands before the fix commit"
   ],
   "prohibitions": [
    "No code comments",
    "No edit outside handoff_ledger.rs"
   ],
   "why": "The follow-up ordered a merge the owner held (run-4fb5992f1ae76206) and chained four lost runs (run-0c0414f539ee45de to run-465d97972df5f8e0).",
   "out_of_scope": [
    "The 120000 handoff_context_tokens value",
    "Turning the advisory mark into a hard stop",
    "The waggledance daemon"
   ]
  },
  "behavior_change": true
 },
 {
  "id": "hrf-2c",
  "feature": "handoff-reading-and-followup",
  "title": "Check the owner-held and lost-chain follow-up fix independently",
  "lane": "standard",
  "role": "test",
  "deps": [
   "hrf-2"
  ],
  "decisions": [
   "0d69d183-0abf-448f-a6af-f31627346c3b",
   "c3e67d31-500f-4890-b409-8db56d1c1841"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/handoff_ledger.rs"
  ],
  "read_first": [
   "docs/history/handoff-reading-and-followup/CONTEXT.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Independently verify hrf-2 against D3 and D4 of docs/history/handoff-reading-and-followup/CONTEXT.md. Read the hrf-2 diff. Add any missing test: check_all with uat_stop 'merge' in a temp repo .bee/config.json writes the row status needs-owner and dispatches nothing (use a fake waggledance script in a tempdir that prints a runs show JSON with status done, and records any 'dispatch' call so the test can assert none happened); format_report_line wording for the waiting-on-owner and lost-chain outcomes; a task text that mentions merge with no owner approval phrase still gets a follow-up verdict. Run the scoped tests and record the output. Commit new tests with trailer 'cell: hrf-2c'. No code comments. Bee commands you may run: bee cells cap, bee herding notify; never bee dispatch.",
  "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- handoff_ledger",
  "must_haves": {
   "truths": [
    "a test drives check_all end to end for the owner-held case and proves no dispatch"
   ],
   "prohibitions": [
    "No change to production code; when a test proves a defect, report BLOCKED instead"
   ],
   "why": "A code cell never certifies itself; a separate tester proves no dispatch happens for an owner-held merge.",
   "out_of_scope": [
    "The 120000 handoff_context_tokens value",
    "Turning the advisory mark into a hard stop",
    "The waggledance daemon"
   ]
  },
  "behavior_change": false
 },
 {
  "id": "hrf-1d",
  "feature": "handoff-reading-and-followup",
  "title": "Test the handoff send reason end to end for zero, missing, below-mark and past-mark readings",
  "lane": "standard",
  "role": "test",
  "deps": [
   "hrf-1"
  ],
  "decisions": [
   "d7dd4043-d1df-48ad-ba08-73d5c91be63a",
   "63211c56-a32b-40b3-a5de-5db10a9f317d"
  ],
  "files": [
   "packages/bee-rs/crates/bee/tests/handoff_self_drive.rs"
  ],
  "read_first": [
   "docs/history/handoff-reading-and-followup/CONTEXT.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Add integration tests in packages/bee-rs/crates/bee/tests/handoff_self_drive.rs that drive the real bee state handoff send through the existing fixture and read the task text it dispatches. Cases: (a) the session record has context.tokens 0: the first line has no word 'past' and reads 'requested; no context reading'; (b) no context reading at all: same; (c) 45000 tokens with mark 120000: the first line reads 'requested below the 120k mark; context 45k'; (d) 130000 tokens: the first line reads 'context 130k tokens past 120k mark'; (e) this session merged a feature (use the fixture merge helper) and the reading is below the mark: the first line reads 'after merging feature <x>'. Prove each new test checks the claim: revert the reason selection in src/verbs/state_group/sessions.rs to the base 95cc1b147 behavior locally, see (a) and (c) fail, then restore the file from HEAD and confirm git status shows only the test file. No code comments. Commit with an imperative subject and trailer 'cell: hrf-1d'. Bee commands you may run: bee herding notify; never bee dispatch.",
  "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test handoff_self_drive",
  "must_haves": {
   "truths": [
    "a send with a 0 or missing reading never writes 'past' in its first line",
    "a send after a merge names the merged feature"
   ],
   "prohibitions": [
    "No edit outside the listed file",
    "No code comments"
   ],
   "why": "hrf-1c found no end-to-end test of the reason selection in run_handoff_send.",
   "out_of_scope": [
    "The 120000 mark value",
    "handoff_ledger follow-up behavior"
   ]
  },
  "behavior_change": false
 },
 {
  "id": "hrf-3",
  "feature": "handoff-reading-and-followup",
  "title": "Name the lost chain in the needs-owner report line only when the parent run was lost",
  "lane": "standard",
  "role": "code",
  "deps": [
   "hrf-2c"
  ],
  "decisions": [
   "c3e67d31-500f-4890-b409-8db56d1c1841"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/handoff_ledger.rs"
  ],
  "read_first": [
   "docs/history/handoff-reading-and-followup/CONTEXT.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Fix a wrong label in packages/bee-rs/crates/bee/src/verbs/handoff_ledger.rs, test first. Today decide returns CheckVerdict::NeedsOwner for two causes: a lost follow-up of a lost run (lost_chain), and the 3-follow-up limit. format_report_line picks the lost-chain wording from the run status only, so a lost run at the 3-follow-up limit whose parent was not lost reads 'follow-up run <id> of a lost run also ended lost'. Step 1: add a failing unit test: a CheckReport for a lost run that hit the 3-follow-up limit with a parent that was not lost gets a line that does not contain 'of a lost run' and names the limit (for example 'needs-owner: 3 follow-ups did not merge; unmet: <branches>'). Keep the existing lost-chain test green. Commit the failing test alone (subject 'Add a failing test for the follow-up limit report line'). Step 2: carry the cause in the verdict and outcome (for example NeedsOwner { unmet, lost_chain: bool }) and pick the wording from it. No code comments. Commit the fix with an imperative subject and trailer 'cell: hrf-3'. Bee commands you may run: bee cells cap, bee herding notify; never bee dispatch.",
  "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- handoff_ledger",
  "must_haves": {
   "truths": [
    "the lost-chain wording appears only when the follow-up's parent run was lost",
    "the failing test commit lands before the fix commit"
   ],
   "prohibitions": [
    "No edit outside the listed file",
    "No code comments",
    "No change to when a row goes to needs-owner"
   ],
   "why": "The hrf-2c tester found that format_report_line says 'of a lost run' for any lost needs-owner row, including the 3-follow-up limit.",
   "out_of_scope": [
    "The 3-follow-up limit value",
    "The waggledance daemon"
   ]
  },
  "behavior_change": true
 },
 {
  "id": "hrf-3c",
  "feature": "handoff-reading-and-followup",
  "title": "Check the needs-owner report wording fix independently",
  "lane": "standard",
  "role": "test",
  "deps": [
   "hrf-3"
  ],
  "decisions": [
   "c3e67d31-500f-4890-b409-8db56d1c1841"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/handoff_ledger.rs"
  ],
  "read_first": [
   "docs/history/handoff-reading-and-followup/CONTEXT.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Independently verify hrf-3 against D4 of docs/history/handoff-reading-and-followup/CONTEXT.md. Read the hrf-3 diff. Add any missing test: drive check_all end to end for a row with 3 follow-ups whose last run ends lost and whose parent was done, and assert the ledger row is needs-owner, nothing is dispatched, and the report line has no 'of a lost run'; and a lost follow-up of a lost run still gets the lost-chain wording. Run the scoped tests and record the output. Commit new tests with trailer 'cell: hrf-3c'. No code comments. Bee commands you may run: bee cells cap, bee herding notify; never bee dispatch.",
  "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- handoff_ledger",
  "must_haves": {
   "truths": [
    "a test drives check_all for the 3-follow-up limit case and checks the report wording"
   ],
   "prohibitions": [
    "No change to production code; when a test proves a defect, report BLOCKED instead"
   ],
   "why": "A code cell never certifies itself.",
   "out_of_scope": [
    "The waggledance daemon"
   ]
  },
  "behavior_change": false
 },
 {
  "id": "hrf-4",
  "feature": "handoff-reading-and-followup",
  "title": "Record the handoff reading, reason labels and follow-up limits in the sessions concept",
  "lane": "standard",
  "role": "writer",
  "deps": [
   "hrf-3c",
   "hrf-1d",
   "hrf-2c",
   "hrf-1c"
  ],
  "decisions": [
   "d7dd4043-d1df-48ad-ba08-73d5c91be63a",
   "63211c56-a32b-40b3-a5de-5db10a9f317d",
   "0d69d183-0abf-448f-a6af-f31627346c3b",
   "c3e67d31-500f-4890-b409-8db56d1c1841"
  ],
  "files": [
   "docs/knowledge/areas/workflow-state/sessions-lanes-and-identity.md"
  ],
  "read_first": [
   "docs/history/handoff-reading-and-followup/CONTEXT.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "In docs/knowledge/areas/workflow-state/sessions-lanes-and-identity.md, directly after the paragraph that starts '**Context-mark `handoff_due`', add one paragraph in ASD-STE100 English, present tense, titled '**Handoff reading, reason, and follow-up limits (`handoff-reading-and-followup` D1-D4).**'. State: a context reading of 0 is not a reading, the hook never records it, and a recorded 0 never counts as past the mark (D1). bee state handoff send labels the task with its real reason (D2): at or past the mark the first line reads 'context <n>k tokens past <m>k mark' with request-id suffix 'mark'; below the mark when this session merged a feature it reads 'after merging feature <x>' with suffix 'merge'; else 'requested below the <m>k mark; context <n>k' or 'requested; no context reading' with suffix 'requested'. The follow-up never orders a merge the owner holds (D3): when uat_stop is merge or the carried task holds the merge for the owner's approval, bee state handoff check dispatches nothing, sets the row to needs-owner, and reports 'waiting on owner: branch <b> waits for the owner's merge approval'. A follow-up of a lost run that also ends lost spawns no further follow-up; the row goes to needs-owner and the report reads 'follow-up run <id> of a lost run also ended lost' (D4). At the 3-follow-up limit without a lost parent the report reads '3 follow-ups did not merge'. Check every quoted string against the code in packages/bee-rs/crates/bee/src/verbs/handoff_door.rs and handoff_ledger.rs before you write it. Append the entry 'handoff-reading-and-followup D1-D4 (docs/history/handoff-reading-and-followup/CONTEXT.md, 2026-12-02 — a 0 reading is no reading; handoff send labels its real reason; the follow-up holds owner-held merges and stops after a lost chain)' to the frontmatter decisions list. Run bee knowledge check and confirm it reports no new error for this file. Commit with an imperative subject and trailer 'cell: hrf-4'. Bee commands you may run: bee knowledge check, bee cells cap, bee herding notify; never bee dispatch.",
  "verify": "bee knowledge check",
  "must_haves": {
   "truths": [
    "the concept states each of D1-D4 with the exact report strings the code prints"
   ],
   "prohibitions": [
    "No edit outside the listed file",
    "No code change"
   ],
   "why": "Feature close needs the behavior deltas of hrf-1, hrf-2 and hrf-3 in the area concept.",
   "out_of_scope": [
    "Other concepts"
   ]
  },
  "behavior_change": false
 },
 {
  "id": "hrf-4c",
  "feature": "handoff-reading-and-followup",
  "title": "Check the handoff concept text against the code",
  "lane": "standard",
  "role": "test",
  "deps": [
   "hrf-4"
  ],
  "decisions": [
   "d7dd4043-d1df-48ad-ba08-73d5c91be63a",
   "63211c56-a32b-40b3-a5de-5db10a9f317d",
   "0d69d183-0abf-448f-a6af-f31627346c3b",
   "c3e67d31-500f-4890-b409-8db56d1c1841"
  ],
  "files": [
   "docs/knowledge/areas/workflow-state/sessions-lanes-and-identity.md"
  ],
  "read_first": [
   "docs/history/handoff-reading-and-followup/CONTEXT.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Independently check the paragraph hrf-4 added to docs/knowledge/areas/workflow-state/sessions-lanes-and-identity.md. For each quoted report string and request-id suffix, find the string in packages/bee-rs/crates/bee/src/verbs/handoff_door.rs or handoff_ledger.rs and record file:line. Run bee knowledge check. When a string does not match the code, fix the concept text only and commit with trailer 'cell: hrf-4c'; when all match, make no commit and report the file:line list. No code change. Bee commands you may run: bee knowledge check, bee cells cap, bee herding notify; never bee dispatch.",
  "verify": "bee knowledge check",
  "must_haves": {
   "truths": [
    "each quoted string in the new paragraph has a file:line match in the code"
   ],
   "prohibitions": [
    "No code change",
    "No edit outside the listed file"
   ],
   "why": "The plan validator needs a test cell behind every non-test cell; this checks the concept against the code.",
   "out_of_scope": [
    "Other concepts"
   ]
  },
  "behavior_change": false
 }
]
```

## Proof

- Each cell: `cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- handoff`.
- Feature end: `bee test` once in the worktree, with a private
  `CARGO_TARGET_DIR`.

## Deviation

Revision 2 adds hrf-1d. The hrf-1c tester found no end-to-end test of
the reason that handoff send selects.

Revision 3 adds hrf-3 and hrf-3c. The hrf-2c tester found that the
needs-owner report line names a lost chain for the 3-follow-up limit too.

Revision 4 adds hrf-4, the docs cell that records D1-D4 in the sessions
concept before merge, and hrf-4c, which checks its strings against the code.


No hat wave. The spec gives the expected behavior, the four decisions
have no open question, and the change stays in three handoff files.
