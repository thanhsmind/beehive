# CONTEXT: verify-gap-repair

Make the checks of Beehive catch more real faults before a merge, with what the repository already has.

## Owner words (verbatim)

> Anh Thành đã duyệt triển khai. Dùng flow Beehive 2.148.0 trên Lenovo để cải thiện độ tin cậy của verify trong chính Beehive, tận dụng những gì đã có và tránh overtest. Leader tự quyết cách làm. Khi xong báo kết quả thực tế và chi phí kiểm thử quan sát được để anh đánh giá.

## Facts, checked on 2027-01-02 at beb91b8c7

- v2.148.0 has 220 Rust tests. 70 of them are unit tests of behavior, and no affected selection of `bee test --affected` ran them: the map called the program binary with the filter `devtools::comment_baseline`.
- The worker guard had one test. The rolling wave, the worker limit, the resume of a herding job, the downgrade guard and the merge of host hooks had none.
- Commit `1352cf61a` removed the old tests. Their text is in `1352cf61a~1`. The functions that they called are still in the program.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | The map runs every test of the bee program binary on each selection, in place of the one filter. | `b9fecdad-f26a-421f-9a3f-d0f3462b74e7` |
| D2 | Only a few small in-memory tests return, each proven red against its one broken behavior. No removed file returns whole. No quota, test layer or core journey comes back. | `15df9de8-de4b-4ef8-ae05-3b911fc4631f` |
| D3 | A pages-only cell (all counted files are `.md` under `docs/`) is judged on its own pages: no tester when the lane and route are not high-risk, no rigor floor names a page, and its own change is under 30 lines. Protected words match no such page. All other work keeps the duty. | `dfb7bf44-6e8b-418a-9f47-cad7d5fd6989` |
| D4 | A page under `docs/knowledge/` that a glob of `test_impact` matches is a test input at the merge door. `docs/history/` and `docs/decisions/` stay bookkeeping. This narrows the input rule of rbv-test-record. | `b63ef81e-3a88-401f-bf43-f0056d1a5210` |
| D5 | `bee cells add` takes an added cell with no new gate when the gates are approved, the plan file is unchanged, its dependencies (one or more) are approved cells, and it is (a) role test or review and writes only under `docs/history/<feature>/`, or (b) pages only, each named by an approved cell, outside high-risk work. Bee records it in the audit log; dispatch accepts it. | `4a79ab13-073c-44fe-bfe8-5b848c04fcda` |
| D6 | The worker brief does not send a worker to the whole plan. | `e111fca2-cab1-418b-8cf1-3cf4c51bd216` |
| D7 | When the shape gate is approved and `plan.md` differs from the approved digest or is gone, `dispatch prepare` for a cell, the cap of a cell and `worktree merge` refuse with `PLAN_CHANGED_AFTER_APPROVAL`. Two ways out: restore the file, or take the gate back, edit and approve again. No approved packet, no check. | `028049cb-b484-460f-a7e4-7d753114878b` |

## Part 2: owner words (verbatim)

> Anh Thành nghiệm thu phần verify vừa xong và duyệt cải thiện tiếp ngay trên wt/verify-gap-repair. Triển khai mục tiêu v4.3 từ chính ca vừa rồi: giảm chi phí context và kiểm tra lặp, để leader tự quyết mức kiểm chứng theo rủi ro, nhất là tài liệu nhỏ trong phạm vi đã duyệt không phải thêm tester và duyệt lại kế hoạch vô ích. Giữ độ tin cậy, bảo vệ việc rủi ro và bằng chứng kiểm chứng. Leader tự quyết giải pháp, ưu tiên gọn. Báo kết quả thực tế trước/sau, chi phí, giới hạn. Chưa push/release hay merge vào main.

## Part 2: facts of the first part

- vgr-3 changed 13 lines of pages and owed a tester for two reasons: a page name holds the word guard, and the map file of vgr-1 counted against it.
- vgr-4 then needed two gates taken back, a new plan revision, 20 verdicts and a new approval. A repair of two sentences needed a second run.
- Of about 4.1M worker tokens about 3.5M were cached re-reads. New input was about 0.5M and output about 74k. vgr-4 had about 0.15M of the new input.

## Part 3: owner words (verbatim)

> Sửa nốt lỗ hổng guard plan.md khi khóa mà script đã sửa được, kiểm đúng tình huống và đường sửa hợp lệ. Tự quyết cách làm gọn, tránh overtest.

## Out of scope

In part 1, a change of program behavior. In both parts, the write guard tests that need a linked worktree fixture, the verdict of Waggledance, CI workflows, a merge, a push and a release.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---|---|---|
| docs/knowledge/areas/verify-pipeline/overview.md | suspect | It describes what the affected tests cover. |

### Code

| Path | What it settles |
|---|---|
| .bee/config.json | The map names the program binary with one filter. |
| packages/bee-rs/crates/bee/src/hooks/worker_guard.rs | The worker guard decides in functions that need no process. |
| packages/bee-rs/crates/bee/src/verbs/drivers/wave_run.rs | The rolling wave takes a fake runner. |
| packages/bee-rs/crates/bee/src/herding/wave.rs | The limit check takes the live count as an argument. |
| packages/bee-rs/crates/bee/src/herding/run.rs | Resume takes the pane transport as an argument. |
| packages/bee-rs/crates/bee/src/onboard/skills.rs | The downgrade guard compares two values. |
| packages/bee-rs/crates/bee/src/onboard/hooks_wiring.rs | The hook merge tells a bee entry by its command. |
