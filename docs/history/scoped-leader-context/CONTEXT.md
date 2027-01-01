# CONTEXT: scoped-leader-context

PRD v4.1, part B. A leader session starts with the context of its own task and nothing of old work.

## Owner words (verbatim)

> Anh Thành duyệt TRIỂN KHAI code PRD v4.1 trên Lenovo, task mới sau audit. Làm đúng phần repo mình, sửa tận gốc, commit trên nhánh riêng. Không merge/push/release/deploy/restart, không xóa dữ liệu, không đổi cấu hình máy. Giữ guard và dữ liệu người dùng. Kiểm tra gọn theo rủi ro, tránh stress test hoặc sinh repo lớn. Báo kết quả theo từng mục, SHA, số đo thực và ước lượng tách riêng, giới hạn và phần chưa làm.
> B1. Rút gọn SessionStart ngay cả khi chưa biết task. Giữ guard và chỉ dẫn thiết yếu. Ẩn sáu khối nợ, backlog, quyết định toàn dự án, patterns và handoff cũ ở mặc định. Khi biết scope, chỉ chọn dữ liệu đúng feature/run/file và blocker còn hiệu lực. Cho phép tra cứu đầy đủ theo nhu cầu. Việc hỏi trạng thái đơn giản không bắt đọc cả hai LEADER.md.
> B2. Một nguồn quyết định bước tiếp theo. Đối chiếu đúng phạm vi, trạng thái kết thúc và độ mới. Không nhắc chờ duyệt merge khi cùng việc đã release. Nếu dữ liệu chưa rõ, đánh dấu cần xác minh khi truy vấn, không suy diễn quyền hoặc giấu blocker thật. Không sửa tay state để qua kiểm tra.
> B3. Loại hướng dẫn lặp trên các bề mặt do Bee quản lý, nhất là dispatch prepare. Giữ enforcement và đường dẫn chi tiết. Giữ worker boot gọn. Chuyển việc theo dõi nợ lịch sử sang Upkeep bất đồng bộ hiện có, không tạo thêm ticket hay ép leader xử lý. Rà skill/agent metadata và nhắc lặp, chỉ cắt phần trùng có bằng chứng, giữ khả năng tìm skill và guard.
> B4. So sánh cùng fixture trước/sau ở hook thật với câu hỏi SHA, phiên mới chưa có task, tiếp quản đúng feature có blocker và trạng thái release mâu thuẫn. Báo byte hoặc ký tự từng khối và kiểm tra worker không bị ảnh hưởng.

## Facts, checked on 2027-01-02

- The session-start hook prints the debt, backlog, pattern and decision blocks for every leader session, with or without a task (`packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs`, `build_session_preamble_layered`).
- The feature `paseo-nested-worktree-cwd` has three capped cells. Their commits are in tag v2.136.0 and later. Its record still says `owner decides merge and release`, has a `merge_ready` fact, and its branch is gone. The prompt line repeats that text each time.
- The handoff record of the same feature, written on 2027-01-01, says that 2.146.0 is released.
- `waiting_on` of kind `turn-end` is the every-turn mark of the Stop hook. `bee orient` already does not count it as a block; the preamble prints it as `waiting on human`.
- The dispatch rule stands in the session block, `.bee/LEADER.md`, `CLAUDE.md` and `AGENTS.md`. The model-guard hook refuses a dispatch by hand, and the refusal for an unknown role lists every configured role.
- `curator.enabled` is false in this project, so `bee upkeep due` shows nothing about capture, promote and scribing debt.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | The session preamble is scoped. A session with no task of its own gets the guard facts, the essential directions and one pointer line. Project debt, backlog, recent decisions, critical patterns, discovery maps and a pause handoff are not printed. A session with a task gets only the handoff, blockers and knowledge of that feature. | a372378f-a174-4cb0-bb22-68fae1be332b |
| D2 | One resolver answers the next step for the prompt line, `bee status`, `bee orient`, the preamble and the compact capsule. It checks the feature scope of a handoff and compares a stored merge wait with git. A wait that git proves over is named as settled. A wait that git cannot prove either way is marked as needing a check. It grants no right, writes no state and keeps every open gate, question and blocker. | 05a9e0b4-6f0f-4513-9ed8-920012b2ad21 |
| D3 | The dispatch door prints the command and the role names. The detail stays in the doctrine file and in the refusals. Old project debt is not a blocker in `bee orient`; `bee upkeep due` carries its counts as info rows that never make a kind due. Worker prompts and the thin peer boot do not change. | 4c9bf0e1-2fbb-4fce-adb0-91237b4bea5b |
| D4 | The proof runs the old and the new program through the real hook on one fixture per case and reports bytes per block. | b311620d-e6ea-4cf8-ba53-f746543ee61c |
| D5 | A handed-out branch that was merged and deleted counts as merged when main holds its bee merge commit. The `handoff_check` lines follow the scope of the session. The session block prints the next step only when its standing is settled or unverified, because the prompt line prints each one. | 7ddf6463-3e0d-4700-8dab-d80329b8a6ce |

## Contracts

### contract:session-scope (D1)

A session has a task when one of these holds: it is bound to a lane; it runs in a granted linked worktree whose record names a feature; the repo has no lane record at all. In each case the record must name a feature and its phase must not be `idle` or `compounding-complete`. All surfaces use one function for this.

| Part | No task | Task |
|---|---|---|
| version, onboarding, bypass banner, ship visibility, doc links | as today | as today |
| doctrine line | read `.bee/LEADER.md`, then `LEADER.md`, before work that writes, dispatches, routes or answers a gate; a plain question (a SHA, a version, a state) needs neither file, only one lookup that the answer cites | the same line |
| state line | `no task is bound to this session`, plus the default record by feature and phase as somebody else's | phase, mode, feature, gates |
| live wait of kind `gate` or `question` | shown, with the feature it belongs to | shown |
| live wait of kind `turn-end` | not shown | not shown |
| handoff of kind `pause` | one line: that a record exists, its feature, its date, `bee state handoff show`, never auto-resume | the full block when the feature is the same; else the one line |
| handoff of kind `planned-next`, adopted or refused | as today | as today |
| standard commands | as today | as today |
| dispatch door | the command line | the command line and the role names |
| knowledge | one search line | the knowledge context of the feature |
| scribing debt | not shown | the count for this feature only |
| ceiling-model scarcity | not shown | for this feature |
| orphaned scribing debt, capture queue, fix-at debt, policy ladder, promote proposals, reclaimable worktrees, discovery maps, project map, PBI counts, patterns, recent decisions | not shown | not shown |
| one pointer line that names what is not shown and the command for each part | yes | yes |

Config `preamble.layers` still works. The project-wide blocks come back with a new layer `backlog`, off by default. So a user can turn the full view on, and `bee status --json` has it on demand.

### contract:next-step (D2)

`resolve(root, record, handoff)` returns the text, its source, its standing and the check to run. It reads only.

1. A handoff counts only when it names the same feature as the record, or no feature.
2. Merge evidence counts only when the feature has one or more capped cells, no open, claimed, blocked or parked cell, no unmerged granted worktree, and a commit in `trace.report.commit` of every capped cell. Cells in the archive count too.
3. Standing:

| Standing | Condition | Text |
|---|---|---|
| `settled` | the record has `merge_ready`, the evidence is whole, and every commit is an ancestor of HEAD | names the feature and the first release tag that holds all commits, or `main` when there is none; says the merge wait is over and the record is not closed; does not repeat the stored wait |
| `unverified` | the record has `merge_ready`, the evidence is not whole, and the branch of `merge_ready` no longer exists | the stored text, marked `needs a check`, with the reason |
| `unverified` | a handoff in scope and the record both hold a text, they differ, and the record is not `settled` | both sources named, the handoff with its date |
| `current` | all else | the stored text, as today |

4. A handoff in scope keeps its rule: present it and WAIT, never auto-resume. `settled` never clears it and never clears a gate, a question, a parked cell or a debt of the feature.
5. Any git failure, or a repo with no git, gives no evidence. It never gives `settled`.
6. The prompt line of a session with no task is one line: no task is bound, the default record by name, `bee route` for new work. It holds no next action and no gate of that record. A due trigger line stays.

### contract:debt-tracking (D3)

`bee orient` moves the project-wide debt lines (promote proposals, fix-at, capture queue, awaiting triggers that are not due, reclaimable worktrees) out of `work.blockers` into `work.upkeep`; the text view prints one short line. The scribing debt of the active feature, a due trigger, parked cells, waits, leases and sweep lines stay blockers.

`bee upkeep due` adds the counts as `info` rows: open fix-at groups on `fix-at`; capture, promote, orphaned scribing and policy ladder on `curator`, also when the curator is not enabled. An info row never makes a kind due, never changes the exit code and starts no job.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---|---|---|
| docs/knowledge/areas/hook-runtime/token-economy-of-injected-context.md | suspect | the budget and the blocks of the preamble |

### Code

| Path | What it decides |
|---|---|
| packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs | the block order and the layers |
| packages/bee-rs/crates/bee/src/hooks/session_preamble/render.rs | the gates line and the handoff block |
| packages/bee-rs/crates/bee/src/hooks/prompt_context.rs | the line of each prompt |
| packages/bee-rs/crates/bee/src/hooks/compaction.rs | the compact capsule |
| packages/bee-rs/crates/bee/src/hooks/model_guard.rs | the dispatch door lines and the guard |
| packages/bee-rs/crates/bee/src/verbs/status_full/orient.rs | the blockers and the next operation |
| packages/bee-rs/crates/bee/src/verbs/status_full/build.rs | the recommended next step |
| packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs | the upkeep kinds |
