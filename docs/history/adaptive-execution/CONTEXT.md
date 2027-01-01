# CONTEXT: adaptive-execution

Beehive v3.9. The leader sees what the runs of a cell showed, at the moment it chooses the next step.

## Owner words (verbatim)

> Anh Thành đã DUYỆT TRIỂN KHAI Beehive v3.9 Adaptive Execution trên Lenovo theo audit vừa xong. Đây là giao việc viết code, tích hợp và kiểm chứng, không dừng ở PRD. Phạm vi mới thay RFC cũ. Giữ tester độc lập, review theo yêu cầu, guard và v3.8.
> P0 xác minh nguyên nhân outcome rỗng (phân biệt sai cách đọc với sai ghi), sửa tại nguồn. Theo dõi đúng số lượt, blocked và token nếu có theo cell xuyên vòng, tránh đếm đôi resume/cells block. Tách blocked khỏi hard failure, không tự siết attempt.
> P1 dùng tín hiệu ngay ở bước quyết định tiếp của Leader, hơn việc chỉ hiển thị số vòng. Nhận diện tiến triển, lỗi cùng nguyên nhân để gom sửa trong phạm vi, bế tắc để đổi cách làm/chia lại hoặc escalate, đủ bằng chứng để dừng theo guard. Đánh giá lại lane khi bằng chứng thay đổi, không tự hạ bảo vệ. Không mặc định quét thêm, không planner mới hay thêm lượt LLM mỗi vòng.
> P2 thử chuyển model khi bế tắc có đối chứng nếu đủ điều kiện, giới hạn ở thử nghiệm, không bật đại trà hoặc tự nâng theo số vòng.
> Kiểm chứng gọn bằng dữ liệu sẵn có caf-2, snav-6 và ca có tiến triển nếu khả dụng, kiểm tra đúng đích. Không stress test, không nhân repo.

## Facts, checked on 2027-01-01

- The wave ledger has 1,255 rows from 2026-12-01 on and none has an outcome. `record_outcome` runs only on the pane paths (`packages/bee-rs/crates/bee/src/herding/run.rs:2945` and `:5589`). The Paseo path (`execute_paseo_steered`, `run.rs:3690`) and its continue path (`execute_continue_paseo`, `run.rs:4349`) write the dispatch row and no completion row. All 494 jobs of the window ran on Paseo. It is a write fault.
- Each job keeps its own record: `.bee/mailbox/<job>/job.json` holds `cell_id`, `role`, `created_at` and `usage.total_tokens`; `result-<round>.json` holds `status`, `summary` and `found`.
- The attempt budget reads `trace.attempts`, and only `cells block` and a blocker dissent write it (`packages/bee-rs/crates/bee/src/verbs/cells/util.rs:366`). `caf-2` ran 16 jobs with 14 blocked results and 0 attempts.
- A run ends with the settle hint, the text the leader reads next (`run.rs:6556` and `:6563`).
- A phrase check on the stored results: three content words in a row that return in blocked rounds. `caf-2` repeats from round 2 on. `hatonce-3` repeats one time, in round 2, and then shows progress (corrected after the independent check). `cni-2`, which did progress, repeats three times by target names, so the signal shows its phrases and states a condition, never a verdict.
- `snav-6` ended most rounds with status `done` while it rejected a new cell each time. A status fold cannot see that loop.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | A herding run on the Paseo and claude-session transports appends its completion row to the wave ledger with the outcome label, as the pane transport does. The dispatch row stays. | 48dc2ce8-4597-4ecf-a1c3-55b9e952e99b |
| D2 | The history of a cell across runs is a read-time fold over the mailbox job records and the wave ledger, keyed by job id and round. It counts runs, rounds, done, blocked, hard failures and tokens. A blocked result is not a hard failure. `cells block` attempts are shown beside and never added. The fold writes nothing and changes no attempt budget. | 8694bdaf-d8cd-4e82-8ffe-27de412cc763 |
| D3 | After a herding run for a cell, the result text carries one signal from a pure function over that fold: `enough_evidence`, `progress`, `same_cause`, `stalled` or `none`, with the rounds and the repeated phrases it rests on and one conditional next step. It never refuses, writes no state, starts no model call and no scan. | 5cba5d2c-aef5-4176-9fdf-14b4ba25f048 |
| D4 | A signal may tell the leader to judge the lane again upward when a `tiny` or `small` cell stalls. It never names a lower lane and never changes a route, a gate or a guard itself. | 3668e624-a3c9-49a8-aa48-5e2f32219930 |
| D5 | The model trial is off by default under config `adaptive.model_trial`. When on, a stalled code cell gets an arm by a fixed function of its id, `trial` or `control`, recorded in the dispatch log. The trial arm only tells the leader to send the next round one tier up. Nothing raises a model by round count. | 8f4d9de2-29a2-48d4-8272-dfd1ac19f77c |
| D6 | Config `adaptive.signal` set to `off` removes the signal text and the trial. The completion row of D1 has no switch. Independent testers, review on request, every guard and the v3.8 pilot stay as they are. | dcbd3965-be7e-4c2b-ba5f-7aa85ff63195 |

## Contracts

### contract:cell-rounds (D2)

One row per `(job_id, round)` of a cell, in time order.

- A job with `cell_id` equal to the cell is one run. Each `result-<n>.json` of it is one round. A `--continue` of a job adds a round, never a run.
- Round status: `done`, `blocked` or `question` from the result file. A run with no result file takes the outcome label of its last wave-ledger row: a label other than `done`, `blocked` and `question` counts as a hard failure; no label counts as `open`.
- Tokens: `usage.total_tokens` of each job, summed once per job. When no job of the cell has it, tokens is absent, never 0.
- `ledger_attempts` is the length of `trace.attempts` of the cell, printed as its own number.
- `bee cells rounds --id <cell> [--json]` prints the counts, the rows and the signal. It reads from the control root and writes nothing. An unknown cell with no job exits non-zero.

### contract:next-step-signal (D3, D4)

The input is the rows of one cell. The blocked streak is the run of blocked rounds at the end. A phrase is three content words in a row from the summary and the findings of a round, after lower case and after commit ids, numbers and paths are dropped.

| Signal | Condition | Next step it names |
|---|---|---|
| `enough_evidence` | the last round is `done` | settle by the hint that is already printed; the guard decides |
| `progress` | streak of 2 or more, and the last round shares no phrase with an earlier round of the streak | earlier findings closed and new ones came; continue |
| `same_cause` | the last round shares a phrase with 1 or more earlier rounds of the streak, and `stalled` does not hold | if the phrases name one cause, ask the checker for every place and the search that finds them, and repair them in one cell inside its files |
| `stalled` | streak of 4 or more, and the last round shares a phrase with 2 or more earlier rounds of the streak | change the method, split the cell again or take it to the owner; on a `tiny` or `small` cell also judge the lane again upward |
| `none` | all else, also a first blocked round, a hard failure or a question | no line |

The line names the rounds and up to three shared phrases. A hard failure never counts in the streak and never ends it.

### contract:model-trial (D5)

With `adaptive.model_trial` set to `on`, a `stalled` signal on a cell of role `code` adds one line with the arm and appends one row to `.bee/logs/dispatch.jsonl` with `source` `adaptive-trial`, the cell, the arm and the round count, one time per cell and streak. The arm is `trial` when the sum of the bytes of the cell id is even, else `control`. No dispatch changes by itself.

## Amendments after the independent check (2027-01-01)

- contract:next-step-signal-r2, store id `ab9e54c6-75a6-49ce-8963-d0099add4043`, replaces two points above: `enough_evidence` holds only when the last finished round is `done` and its role is `test`; a round with no result file, also a continue round, is a row with its ledger label.
- `bee cells rounds` names how many jobs carry tokens.
- Corrected facts: 494 of the 495 jobs of the window ran on Paseo; 8 of the 15 done rounds of `snav-6` rejected a cell; the repeat of `cni-2` came from a phrase of a passed check.

## Out of scope

- Any change to the attempt budget, to a guard, to a gate, to a lane floor or to the tester rule.
- A signal across the cells of one feature, such as the `snav-6` loop.
- New fields in the worker result.
- The v3.8 session-learning pilot.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---|---|---|
| docs/knowledge/areas/bee-herding/the-paseo-channel.md | suspect | the Paseo run path and its records |
| docs/knowledge/areas/bee-herding/waves-and-occupancy.md | not read | the wave ledger fold that counts live workers |

### Code

| Path | What it decides |
|---|---|
| packages/bee-rs/crates/bee/src/herding/run.rs | the run paths, `record_dispatch`, `record_outcome`, `outcome_label`, `settle_hint` |
| packages/bee-rs/crates/bee/src/herding/wave_ledger.rs | the ledger rows and the fold by wave id |
| packages/bee-rs/crates/bee/src/herding/mailbox.rs | the job folder and the result file |
| packages/bee-rs/crates/bee/src/verbs/cells/validate.rs | the attempt budget that must not change |
| packages/bee-rs/crates/bee/src/verbs/cells/trace.rs | the text scrub helpers of the failure signature |
