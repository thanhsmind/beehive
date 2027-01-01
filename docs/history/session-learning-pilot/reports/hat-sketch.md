## Constraints
Read-only. One round, no follow-up, no spike, no test run, no edit. Answer in at most 350 words. State only what can change the decision; "nothing to add" is valid. Do not call other agents.

SKETCH. Feature session-learning-pilot (owner approved PRD Beehive v3.8 r1.4, 2027-01-01).
Goal: move learning out of the dev session. A harness in Rust reads finished Claude sessions of this project, packs filtered evidence for one feature, one separate model turn proposes single claims with source id and verbatim quote, Rust checks them and writes one isolated proposal file for the owner. The next task of the same feature gets the owner's confirmed decisions verbatim before its plan.
Settled by the owner:
- Claude only. No global schedule switched on. No merge, push or release. No other project touched. Nothing is published to docs/knowledge by the harness.
- Keep `reflect` and `knowledge_wrong` as they are. `knowledge_used` may go only together with the loaded-never-used grade that is built on it, and missing data never proves a page useless.
- New upkeep kind in `bee upkeep due`, with its own mark, apart from the audit mark of kind knowledge.
- Mark per session id plus transcript path: byte offset and hash of the last line. A session can reopen. On a mismatch the source is compared again before the mark moves. The mark moves only after the result is saved.
- Output is one proposal file per feature, never the capture queue (that queue blocks at 10 rows or 7 days).
- No new data means no model call. Errors never block dev. Secret and personal data filter runs before a model sees a trace.
- "Delivered" comes from capped cells, commits and whether the commit is in the target branch, never from talk.
- Worker and leader records join through the leader session id. Cost is reported for dev and upkeep apart, and as a total.
- The owner removed unit tests and asked for no new check layers: proof is a run of the real command.
Limits: pilot size, smallest honest shape, one worker can build it in one or two cells.
Pass criteria: forged quote refused; other feature refused; same data twice gives no duplicate and no model call; reopened session read from the mark; rewritten transcript detected; secret not in the packet; superseded page not loaded; confirmed decision reaches the next task verbatim with its source; dev commands unchanged when the pilot is off.

## Read diet
S = packages/bee-rs/crates/bee/src
- S/verbs/upkeep_group.rs: Kind list (Deep is opt-in, outside ALL_KINDS), assess, last_run.
- S/verbs/deep_verify.rs: an opt-in kind with its own store.
- S/verbs/report_usage.rs:249 build, :303 herded_transcripts, :342 merge_into; S/hooks/session_close/perf.rs transcript readers.
- S/verbs/feedback.rs has_secret, has_injection; S/errors.rs:99 redact_detail.
- S/verbs/knowledge/context.rs:215 manifest, S/verbs/knowledge/search.rs:208, S/verbs/knowledge/frame.rs:269 is_expired. A page with `lifecycle: superseded` is not filtered in search or context today.
- S/verbs/drivers/prepare.rs:973 bundle_learned_lines feeds a worker prompt from that manifest.
- S/verbs/knowledge/report.rs:664 build_knowledge_used; S/herding/mailbox.rs:489 asks the worker for knowledge_used.
- .bee/decisions.jsonl rows: id, date, decision, rationale, source (2502 rows "user", 1255 "agent", others mixed), scope, feature, supersedes, touches, redacts. The agent writes the row, so "user" is a claim of the agent.
- Transcript user turns: many come from a dispatch tool or a hook, not from the owner's keyboard. Session records: .bee/sessions/<id>.json with transcript_path and activity.feature. Worker jobs: .bee/mailbox/<job>/job.json with feature, leader_session, read_only and activity.json with transcript_path.
- Fact: 108 transcripts of this project, none holds a real popup case.

## Digest contract
Findings that change the decision, each with file:line for what you read and "inferred" for the rest.
