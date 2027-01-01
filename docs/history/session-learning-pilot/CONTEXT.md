# Session learning pilot — Context

**Feature slug:** session-learning-pilot
**Date:** 2027-01-01
**Status:** locked. The owner approved the PRD Beehive v3.8 revision 1.4 for a pilot on 2027-01-01.
**Scope:** Standard, with a trade-off on authority and private data

## Owner words (verbatim)

1. "Anh Thành đã DUYỆT triển khai pilot PRD Beehive v3.8 bản 1.4. Giữ reflect và knowledge_wrong."
2. "Chỉ pilot Claude, không bật lịch toàn cục, không merge/push/release, không thay đổi dự án khác, không tự công bố knowledge."
3. "Nếu thiếu ca popup thật trong dữ liệu được phép dùng thì vẫn hoàn thành phần harness có thể kiểm tra, báo thiếu cụ thể và không nhận đã chứng minh học."

These words came through the waggledance supervisor.

## Feature boundary

Learning moves out of the dev session. A harness reads finished Claude sessions of one feature, one separate model turn proposes claims, and the harness checks them into one isolated file. The next task of the same feature gets the owner's confirmed words.

## Locked Decisions

| ID | Decision |
|----|----------|
| D1 | `bee session-learning pack`, `run`, `save` and `recall` are the only new verbs. `run` is pack, one model turn, then save. |
| D2 | `bee upkeep due --kind sessions` is an opt-in kind outside the plain list, off by default, with its own mark. It never reads or writes an audit row of kind `knowledge-upkeep`. |
| D3 | One file per feature, `.bee/logs/session-learning/<feature>.json`, holds the marks, the proposals and the runs. One atomic replace saves all three, so a mark never moves before its result is saved. The folder is git-ignored, because the file quotes private transcripts. |
| D4 | A mark is the session id, the transcript path, the byte offset at the last complete line, the hash of that line and the hash of all bytes before the offset. A mismatch reads the transcript from the start and marks each older proposal stale when its quote is gone. |
| D5 | Evidence binds through the job record (`feature`, `leader_session`). A leader session with jobs of one feature binds whole. A leader session with jobs of more features binds only the turns whose timed activity row names the feature. The other turns are dropped and counted. |
| D6 | The packet holds the text of turns, active decision rows, capped cells, delivered diffs and the knowledge pages that name the feature. It never holds tool input or tool output. Each whole text block passes the filter, and a hit drops the block. |
| D7 | The `source` field of a decision row proves nothing, because `bee decisions log` writes `user` when the flag is omitted. Words count as confirmed only when an active decision row of the feature quotes them and the same text stands in a user turn of a bound leader session. The line names the origin: `typed` or `relayed`. |
| D8 | Confirmed words reach the next task verbatim, in `bee knowledge context` and in the worker prompt, in their own block, outside the knowledge holdout. This needs the feature in `session_learning.features`. |
| D9 | `knowledge_used`, `knowledge_wrong` and `reflect` stay as they are. |
| D10 | `bee knowledge search`, `bee knowledge context` and the worker prompt no longer load a page with `lifecycle: superseded`. This holds with the pilot off too. `bee knowledge show` and `list` still show it. |
| D11 | The harness publishes nothing to `docs/knowledge/` and never writes to the capture queue. Each accepted proposal has the status `pending_owner`. |
| D12 | The cost report gives dev and upkeep apart and a total. What bee does not measure is `null` with a reason, never zero. |

## Hat synthesis (one round, four seats, none on Fable)

| Finding | Seat | Ruling |
|---|---|---|
| `source: user` and a matching quote do not prove that the owner spoke | facts, risks, user | Accepted: D7. A row needs the quote and the matching user turn. |
| Session-level feature falls back to the shared default | facts, risks | Accepted: D5. |
| The token-wise filter passes `password: value`; no rule for personal data | facts, risks, user | Accepted: D6, whole-block check plus quoted-key, email and phone rules. |
| Marks inside the proposal file; key by feature | alternatives, risks | Accepted: D3. |
| A half-written last line can be skipped | risks | Accepted: D4 ends at the last complete line. |
| Worker learned-context lines are cut, and a holdout cell gets none | user | Accepted: D8 uses a separate block. |
| The plan comes before the worker prompt | user, facts | Accepted: D8 also prints in `bee knowledge context`, which the leader runs before the plan. |
| Delivery needs an unknown state | facts | Accepted: `yes`, `no` or `unknown`. |
| Leave `knowledge_used` out | alternatives, user | Accepted: D9. The answer is optional today and its removal serves no pass criterion. |
| Gate the superseded filter behind the pilot | alternatives | Rejected: PRD section D asks for a correct retrieval before any result counts. D10 declares the exception. |
| One planning step that runs `decisions active --tag` | alternatives | Rejected: it relies on the agent, and the row text can be a paraphrase. |
| A named answer step for the owner | user | Kept small: `save` prints each pending claim with its quote and source. The owner answers in the chat and the leader logs the words with `bee decisions log`, which D7 then checks. |

`hat-risks` runs on Fable, and the owner asked for no more Fable. The risk question went to the configured role `review`.

## Contracts

**Config `session_learning`** (absent: off): `{"enabled": true, "features": ["<slug>"], "max_packet_bytes": 60000}`. It governs only the automatic surfaces: the upkeep kind and the delivery of D8. A verb with an explicit `--feature` works without it.

**Exit codes**: 0 done, also for nothing new; 1 refused or failed. `run` and `pack` with nothing new print `model_calls: 0` and write nothing.

**Claim rules of `save`**: feature and kind (`functional_spec`, `business_rule`, `lesson`) match; each evidence id is in the packet and each quote is an exact part of that source. `functional_spec` needs a delivered code source. `business_rule` needs confirmed words. `lesson` needs a cell or code source and a turn. `conflict` needs two sources. `supersede` needs confirmed words and a page whose hash still matches. A claim that states a reason needs a quote that states one. `unknown` goes to the run record and never becomes a proposal.

## Limits

No popup case exists in the 108 transcripts of this project, so the pilot cannot show that learning works. Dev waiting time has no source in bee. Codex sessions are out of scope.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/workflow-state/recovery.md | unverified | how bee reads a transcript of an older session today |
| docs/knowledge/areas/workflow-state/deep-verify.md | suspect | the pattern of an opt-in upkeep kind |
| docs/knowledge/areas/workflow-state/capture-queue-and-the-blocker-threshold.md | suspect | why proposals stay out of the queue |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs` | which kinds the plain list shows, and the last run |
| `packages/bee-rs/crates/bee/src/verbs/report_usage.rs` | how a leader and its workers join |
| `packages/bee-rs/crates/bee/src/verbs/knowledge/context.rs` | which pages a plan and a worker get |
| `packages/bee-rs/crates/bee/src/verbs/decisions/verbs_read.rs` | what the source field of a decision means |
