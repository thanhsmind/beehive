# CONTEXT: risk-owned-verification

PRD v4.2, phase 1, Beehive part. The worker reads what the owner said, the risk of the final change decides who checks it, and a disagreement ends within three rounds at the Leader.

## Owner words (verbatim excerpts)

Each quote is complete; `[...]` marks text of the PRD that is left out because it belongs to Waggledance or to a later phase.

> Anh Thành duyệt 3 hướng v4.2. Claude Fable 5.2 đã phản biện riêng hai repo, PRD dưới đã hiệu chỉnh. Nay giao triển khai đợt 1 riêng repo beehive trên Lenovo, nhánh riêng từ main mới, giữ thay đổi có sẵn. Chỉ 1A/B/C mục 3 và phần mục 2 liên quan, giữ Lead chuyển tiếp, chưa mở kênh trực tiếp. Không giao chéo. Kiểm chứng nhỏ đúng rủi ro, báo commit, số đo thật, phần chưa xác minh và cách quay lui. Không tự merge/push/release/cài.

> [...]

> Đợt 1A · Giao việc. Kiểm tra điều kiện session-learning trước khi dùng owner_words. Không bật thu thập rộng để lấy lời gốc. Dùng lại trường lời gốc, phạm vi, tiêu chí và phản đối. Chỉ trích phần liên quan đã loại bí mật, đánh dấu chỗ lược, tách lời chủ và diễn giải, không có bản gốc thì ghi rõ. Cách làm là gợi ý trừ ràng buộc có nguồn. open_choices trống cho phép tự chọn cách làm trong giới hạn. Worker có thể đề nghị cách đơn giản hơn. Không tự mở agent.

> [...]

> Đợt 1B · Kiểm chứng. Giữ high-risk. Chỉ nới standard trong cùng thay đổi với điều kiện kiểm được bằng máy. Xét hợp file khai báo và file thực tế thay đổi với diff cuối từ mốc tin cậy. Bao phủ cả hook, guard, proof, quyền và dữ liệu ngoài vùng migration, schema, release. Mức tối thiểu do rủi ro áp dụng bất kể nhãn. Thiếu dữ liệu, không rõ tác động hoặc không chứng minh được rủi ro thấp thì giữ kiểm độc lập. Không cho tự hạ mức qua sửa cấu hình. Giữ ID test và khả năng đọc cell cũ, kể cả archive. Auditor là tên trách nhiệm trên ghế Tester. Reviewer chỉ đọc vẫn giữ nguyên quyền. Nếu Auditor thay test thì cần người độc lập đọc thay đổi đó trước nghiệm thu.

> [...]

> Đợt 1C · Hội tụ qua Lead. Lead chuyển tiếp trên đường hiện có. Một lượt nghiệm thu gắn với cell sản phẩm và cell kiểm, lưu bền trong trace dưới khóa cập nhật cell. Nối lại, đổi job, đổi người hoặc sửa commit không tạo lượt mới. Chỉ Lead mở lượt mới, phải ghi lý do, không tự mở khi chạm trần. Khử tin lặp theo nội dung và lượt. Chỉ tính vòng khi Auditor đánh giá lại bản sửa mới, không lặp phản đối nếu thiếu bằng chứng mới. Nếu chỉ tranh luận mà không có thay đổi hoặc căn cứ mới thì chuyển Lead ngay. Ghi một trạng thái bất đồng duy nhất, cho phép gửi lại thông báo. Chặn nghiệm thu cho tới khi có phán quyết. Áp dụng quy tắc ba vòng và điều kiện dừng bên dưới.

> [...]

> Đợt 1A bỏ lời mời Advisor trái quyền Worker, bỏ phần lặp trong brief và liên kết tới chi tiết khi cần.

> [...]

> Việc nhỏ, dễ đảo ngược, ít ảnh hưởng được tự kiểm và nêu bằng chứng ngắn. Nhãn standard tự nó không buộc mở Tester. Thay đổi ảnh hưởng đáng kể đến hành vi dùng chung, tương thích hoặc khó hoàn tác phải có kiểm chứng độc lập. Bảo mật, quyền, dữ liệu và cơ chế kiểm soát harness luôn thuộc diện này. Không hạ mức bằng đổi nhãn. Xét lại theo diff cuối, thiếu căn cứ thì giữ yêu cầu độc lập.

> [...]

> Auditor chặn khi có lỗi tái hiện, vi phạm yêu cầu có căn cứ, vi phạm quyền hoặc an toàn dữ liệu. Nêu bằng chứng và tác động. Sở thích code, refactor tùy chọn, giả thuyết hiếm chưa có căn cứ chỉ góp ý.

> [...]

> Một vòng là một nhóm phát hiện có căn cứ, phản hồi hoặc bản sửa của Implementer và lần Auditor đánh giá lại. Bee đếm tối đa ba vòng mỗi cặp trong cùng lượt nghiệm thu, không đặt lại khi sửa commit hoặc nối phiên. Tin lặp không tăng vòng. Dừng sớm khi bế tắc, vượt phạm vi, mất phiên không khôi phục được hoặc hết ngân sách. Sau vòng ba chưa thống nhất thì dừng và gửi Lead hai lập luận, bằng chứng và quyết định cần đưa ra. Không tự duyệt khi im lặng.

## Facts, checked on 2027-01-02 at 074ac4c56

- In 25 stored cell briefs the mean was about 27,760 characters. The Advisor line stood in 25 of 25 with no use. Zero of 534 briefs held the words of the owner. Zero of 27 cells filled `open_choices`.
- The testers of v4.0 and v4.1 found real faults (one and two). An independent check has value where the risk is real.
- Claude Fable 5.2 read this repo against the PRD in run-5ed007a976cd03a9. Section 6 of the PRD records five points: the condition that frees a change from the Tester, the channel, the counter, recovery and the compatibility of the role. All five are in the approved text. This is a critique of the design, not proof of the code.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | The worker prompt carries the stored request of the owner as marked excerpts next to the scope, the criteria and the limits that the owner gave. A part that is left out is marked, a part that looks like a secret is left out, and a feature with no stored request says so. The cell is named as the reading of the Leader. | `9aa21578-d0fc-41ee-9dba-20ffb396117a` |
| D2 | The action of a cell is a suggestion, except a limit that names its source. Empty open_choices mean that the worker chooses the method inside the limits. The worker opens no agent, and the worker prompt names no advisor. Text that repeats another part of the prompt goes. | `177a0e88-d530-41b5-9fae-28c25ebc1e0e` |
| D3 | The duty of an independent check comes from the risk of the final change, not from the lane label. High-risk work always owes it. A change of hooks, guards, gates, proof, permissions, secrets, stored data, schema, release or harness control owes it in every lane. Other standard work is free of it only when bee proves low risk from the final diff; missing data keeps the duty. | `ab6cbcba-bb14-4774-8774-cafe8b67fe91` |
| D4 | No configuration lowers the duty. The built-in list of protected paths is in the program, a config row can only add to it, and a change of the config is itself protected. | `662e7f99-8e27-49bc-b9fa-9297fafa7ca5` |
| D5 | Auditor is the name of the responsibility on the seat of the Tester. The role id test stays, a reviewer stays read-only, and old cells and the archive keep the rule they were made with. A check cell that changes a test needs another independent reader before acceptance. | `83f78c17-5b1f-4a12-853b-aeae3a2e5cd8` |
| D6 | One acceptance pass belongs to one product cell and one check cell. It lives in the trace of the product cell and changes only under the lock of that cell. A new job, a new worker, a resumed session or a new commit does not start a pass. Only the Leader starts the next pass, with a reason. | `b552cb90-fc67-41c5-8441-ec050b286cf4` |
| D7 | A round counts only when the Auditor judges a new repair. The same message in the same pass changes nothing. An objection with no new repair and no new evidence goes to the Leader at once. After round three with no agreement the pass stops as disputed. Acceptance stays blocked until the Leader rules, and a ruling does not replace the independent evidence. | `53a51af9-4dc0-44b0-9c6b-20fb02d6c05a` |
| D8 | The Leader stays the relay. No direct channel between the implementer and the Auditor opens in this phase, and the fixed hat seats, the sync answer and the plan copies of cells stay as they are. | `d7b8d169-e474-4fd3-b76d-20c9a5402597` |
| H1 | No second critique wave runs for this feature. Claude Fable 5.2 read the repo against PRD v4.2 in run-5ed007a976cd03a9 and its five points are in the approved text. The seats problem, user, architecture, simplify and risk did not run. | `23e5eaff-faf5-4496-b46c-d06eabe0eac8` |

## Contracts

### rov-duty (`33195ba6-2330-4bd4-88c0-651646fa3b19`)

`verbs/cells/check_duty.rs` is the one home of the duty.

- `protected_path(path) -> bool` is pure and built in. It splits the path into words (path parts, `_`, `-`, `.`, camel case) and matches a closed word list: hook, guard, gate, proof, verdict, permission, auth, authn, authz, authentication, authorization, security, secret, credential, password, crypto, acl, rbac, policy, sandbox, lock, lease, store, storage, database, db, sql, schema, migration, migrate, backup, release, publish, deploy, and the plural of each. It also matches a closed glob list for harness control: `.bee/config.json`, `.bee/verify/**`, `.githooks/**`, `.husky/**`, `.claude/settings*.json`, `.codex/config.toml`, `.github/workflows/**`, and in this repo the folders `verbs/cells`, `verbs/state_group`, `verbs/worktree`, `verbs/drivers`, `hooks`, `herding` under `packages/bee-rs`, and `packages/bee/**`. A word that gives false hits on ordinary text files is allowed: a false hit only keeps a check.
- A `rigor_floor` hit with `min_lane` high-risk also counts. A config row can add, never remove.
- The files of a cell are the union of its `files`, its `trace.files_changed`, the files of its trailer commits and, when the feature has a granted worktree, the final diff of that worktree from its merge base with the HEAD of the main checkout (`test_impact::changed_files`, committed form). Bee bookkeeping under `.bee/` (not the config and not `.bee/verify`) and `docs/history/` do not count.
- A protected path in the final diff that no capped product cell names blocks the whole feature, also when no cell is capped or no cell names a file (repair of fault F2). A file that a capped check cell itself changed counts as named when that cell has its capped independent reader, as D5 asks (repair of fault F5). A feature with only cells without the stamp keeps the old answer.

Order of the answer for a cell with `check_rule: 1`, role not `test`, and at least one file in the union:

1. lane or feature lane is high-risk, missing or unknown: owed.
2. a route flag of any kind on the feature, or no readable route: owed for standard; a hard-gate flag: owed in every lane.
3. a protected path in the union: owed in every lane.
4. standard: free only when the final diff is readable, its added plus removed lines are under the 30 lines that the judge tier already uses for a small diff, and the merge door holds a test record (the present `merge_door_holds`). Anything else, and any git error: owed.
5. an unreadable worktree diff or commit history (an error, not an empty result): owed in every lane, before point 4.
6. tiny, small, docs, spike with a readable diff: as today (`needs_merge_door` and `merge_door_holds`).

The point "at least one file" reads the files of the cell only, so a review cell with no file owes no further check.

After a merge the worktree can be gone. Then the trailer commits are the final diff; no readable commit means owed for standard.

A `role: test` cell with `check_rule: 1` whose recorded or committed files hold a path that is not documentation needs a capped dependent cell with role `test` or `review` that changed no such file.

Cells without `check_rule` keep today's rule exactly. `cells add` writes the stamp over any value of the author, and `cells update` cannot change it. `plan check` refuses a code cell with no test cell only when the plan shows a duty it can already know (high-risk lane, a protected declared path, a hard-gate flag); other standard cells get a note that the door decides on the final diff.

### rov-acceptance (`f930aa18-7c03-44da-856a-996f9d8dfd16`)

`trace.acceptance` of the product cell:

```json
{"schema": "acceptance/1", "passes": [{"pass": 1, "check_cell": "x-4", "opened_at": "…", "reason": null, "state": "open|agreed|disputed", "rounds": 0, "evaluations": [{"key": "<sha256>", "commit": "<sha>", "verdict": "PASS|NEEDS_REVISION", "counted": false, "new_evidence": null, "reply": null, "recorded_at": "…"}], "dispute": null, "ruling": null}]}
```

`bee cells judge-record` writes the evaluation in the same locked write as `semantic_judge`, when the cell has `check_rule: 1` and a dependent `role: test` cell. New flags: `--commit <sha>` (the commit that the Auditor checked; needed for such a cell), `--check-cell <id>` (needed only when more than one test cell depends on it), `--new-evidence <text>`, `--reply <text>` (the answer of the implementer that the Leader relays). Other cells work as today.

1. Key: sha256 of the pass number, the audited commit, the verdict, the checks and `new_evidence`. A key that the pass already holds writes nothing at all, answers `duplicate` and exits 0. A `reply` alone is not new.
2. An audited commit that git cannot read, or whose content of the cell files differs from the HEAD of the feature checkout, is stale: refused, nothing written.
3. An evaluation by a different check cell than the one of the open pass is refused.
4. The first evaluation counts no round. PASS makes the pass `agreed` with zero rounds.
5. A later evaluation counts a round only when the content of the cell files differs from the evaluation before it.
6. NEEDS_REVISION on the same content with no `--new-evidence` makes the pass `disputed` at once, with the cause `no new repair or evidence`.
7. NEEDS_REVISION that completes round 3 makes the pass `disputed`, with the cause `three rounds`.
8. A disputed pass takes no more evaluation. The refusal prints the same packet again and writes nothing.
9. The packet has the finding and evidence of the Auditor, the newest answer of the implementer (`reply`, else the newest dissent, else the report outcome, else `no answer stored`), the two commits and the one decision that the Leader owes.
10. PASS after `agreed` on new content stays `agreed` for that content. NEEDS_REVISION after `agreed` sets the pass `open` and the count goes on.

`bee cells acceptance --id <cell>` is read only: state, rounds, number of evaluations (each is one relay of the Leader) and the packet when disputed. `--open --reason <text> [--check-cell <id>] [--ruling uphold|overrule]` starts the next pass: `--ruling` is needed on a disputed pass and is stored on that pass with the reason and a decision log entry in the same write. It is refused in a herding worker. A ruling does not accept the cell: the new pass still needs a PASS. After `uphold`, a PASS on the content of the upheld finding is refused until the files of the cell change or a later ruling overrules it, whatever passes lie between (repair of faults F3 and F4).

Only a capped cell counts as naming a path that changed after the PASS (repair of fault F1).

`feature_proof_check` adds one blocking list, read by `bee close` and `bee worktree merge`: a capped cell with `check_rule: 1` that owes the check, whose newest pass is missing, not `agreed`, or agreed on other content than the HEAD of its granted worktree. With no granted worktree the content is compared with the newest trailer commit of the cell. `--override-judge` at the cap does not change this list. `cells reopen`, `unclaim`, a new claim, `update` and the archive keep `trace.acceptance`.

## Out of scope

- A direct channel between the implementer and the Auditor, sender authentication, job resume.
- The number of hat seats, the sync answer, the plan copies of cells, the choice of principles in the brief, the verdicts on old decisions.
- Waggledance, a config change, merge, push, release, install.
- Collection of sessions: `session_learning` stays as configured.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---|---|---|
| docs/knowledge/areas/doctrine-layer/per-task-route-tester-pairing-and-proof-floors.md | suspect | the present tester rule and its reasons |
| docs/knowledge/areas/workflow-state/cells-completion-judge-and-archive.md | suspect | the judge record, the cap and the archive |
| docs/knowledge/areas/workflow-state/dissent-and-the-verdict-duty.md | suspect | the one present form of a disagreement |
| docs/knowledge/areas/rust-runtime/prompt-files-and-learned-context.md | suspect | how a prompt file gets its parts |

### Code

| Path | What it decides |
|---|---|
| packages/bee-rs/crates/bee/src/verbs/cells/proof.rs | who owes a tester, and the check that both doors read |
| packages/bee-rs/crates/bee/src/verbs/cells/handlers_meta.rs | the locked write of a judge record |
| packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs | the parts of a brief |
| packages/bee-rs/crates/bee/src/verbs/intent_group.rs | the stored request of the owner |

## Open Questions

(none)
