# principles-full-text — Context

**Feature slug:** principles-full-text
**Date:** 2026-12-25
**Scope:** Standard (public contract, cell data shape, behavior that tests assert)
**Request:** sup-20261225-787d

## Owner words (verbatim)

"Làm 1,2,3 tôi cần các principle load đủu khi cần để chất luọng code cao" (2026-12-25)

Items 1, 2 and 3 of the supervisor proposal, approved as a direction:

1. "Đưa thẳng nội dung vào prompt: chèn toàn văn 2–3 nguyên tắc sát nhất thay vì 7 câu tóm tắt."
2. "Gắn skill vào từng cell: leader chọn lúc lập kế hoạch, bee tự chèn cho worker."
3. "Đo thật: ghi lại skill nào đã được đưa vào hoặc tải, và tăng nhóm đối chứng từ 10% lên 50% để sớm đủ mẫu."

The number 2–3 is not an owner limit. "load đủ khi cần" is the goal and wins over it.

## Facts, checked on 2026-12-25

- There are 38 principles in `skills/`, 1137 to 2925 bytes each, 59 KB in total.
- The feature class has 32 principles (49 KB). The first 7 have 12.7 KB, about 3000 tokens. The classes bugfix, refactor, perf and docs have 13, 29, 7 and 8.
- The prompt lists 7 one-line summaries and asks the worker to load each text from the hub. A control arm of 10 percent gets no principle.
- A herded worker may run no bee command except `bee herding notify`, so a load command needs one more allowed name.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | The worker prompt carries the full text of the principles that apply. bee holds each text in its own program, so no hub is needed. | 01c1ff26-bb61-4363-8cd3-912106ab91bd |
| D2 | A cell has an optional field `skills`. The leader chooses the ids at plan time. bee puts each full text in the prompt. A skill that bee cannot read never stops a dispatch. | d03030f3-58ff-40db-bdd3-4dcd7443e71d |
| D3 | Each other principle of the class has one line that says when it applies. The worker opens the full text with `bee principle show`. | e21fed32-858f-4ab7-b6c6-2e622e8ed739 |
| D4 | The record names each skill given in full, listed, missing and loaded. The report counts them. | 86f5f282-05a9-42cd-9ef7-8a7793d2063a |

## Contracts

The two contracts are the store decisions 8e3dd289-f2b5-41fc-b64d-65c000c93d5a (`contract:worker-skills-block`) and 5e3551d9-2e5a-44c7-865f-7ba7d30d0d42 (`contract:principle-load`). Read them with `bee decisions search --feature principles-full-text`.

## Open point

The share of the control arm is with the owner (question of 2026-12-25). Option A: 50 percent of the cells get the one-line summaries. Option B: each cell gets the full text. The code has one constant for the default share. It stays at 10 until the owner answers. In both options no cell loses its principles: the control arm changes from no block to one line for each principle, and a principle that the leader chose stays in full. The merge waits for the answer.

## Out of scope

- Domain skills for other projects (item 4 of the proposal).
- The use count of the hub. The hub is another project.
- The text that `bee orient` and the session preamble print.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---|---|---|
| docs/knowledge/areas/doctrine-layer/per-task-route-tester-pairing-and-proof-floors.md | unverified | the Principles block and the cap answer |
| docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md | suspect | the principle index and its reader |
| docs/knowledge/areas/workflow-state/dispatch.md | suspect | the prepare record and the holdout |

### Code

| Path | What it decides |
|---|---|
| packages/bee-rs/crates/bee/src/principles.rs | the ranking and the summary lines |
| packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs | the arm, the prompt and the record |
| packages/bee-rs/crates/bee/src/verbs/knowledge/report.rs | the outcome report |
| packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs | the cap answer |
| packages/bee-rs/crates/bee/src/herding/mailbox.rs | the brief of a herded worker |
