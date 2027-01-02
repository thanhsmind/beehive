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

## Out of scope

A change of program behavior, the write guard tests that need a linked worktree fixture, the verdict of Waggledance, CI workflows, a merge, a push and a release.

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
