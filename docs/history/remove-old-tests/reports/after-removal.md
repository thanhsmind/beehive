CI xanh bây giờ chỉ có nghĩa là: chương trình dịch được, các luật về văn bản của kho còn đúng, hai bộ kiểm hợp đồng verdict qua, và những hành vi quan trọng nhất chạy đúng trong 14 hành trình lõi. Nó không có nghĩa là mọi phần khác của bee còn chạy đúng.

# Sau khi bỏ test cũ: điều anh/chị cần biết trước khi gộp

Ngày 2026-12-25, đo ở commit `81f2a57b5`. Người đo không viết phần nào của việc này.

## Đã bỏ gì

- 7.729 test cũ còn 125. Có 124 test chạy, 1 test để không.
- Chương trình không đổi. Tôi so bản cũ và bản mới bằng 84 lệnh và 39 sự kiện hook tự chọn: không có khác biệt nào. Phần mã bị bỏ mà không phải test gồm ba hằng số không ai dùng và một nhánh chỉ chạy khi test.
- Các hành trình nghiệm thu cũng đã bỏ, trong một commit riêng.

## 43 lỗi thử nói gì

Tôi cố ý đưa 43 lỗi vào chương trình, rồi xem các kiểm tra mà CI chạy có báo đỏ không.

| Kết quả | Số lỗi |
|---|---|
| CI bây giờ báo đỏ | 24 |
| CI vẫn xanh, và trước khi bỏ test cũng không ai bắt được | 18 |
| CI vẫn xanh, trước kia có một test cũ bắt được (B2). Lỗi này hôm nay không gây hại cho ai | 1 |

Trước khi bỏ có 16 lỗi chỉ test cũ bắt được. 15 lỗi có hại trong số đó nay đều có kiểm tra mới, và cả 15 đều báo đỏ.

43 lỗi chỉ là mẫu, đặt ở 16 nhóm quan trọng nhất. 10 nhóm còn lại không được thử lỗi, nên không ai biết ở đó mất bao nhiêu.

Bảng đủ 43 lỗi ở cuối trang này.

## Chỗ nào không còn ai canh

Có 26 nhóm hành vi. 1 nhóm được canh đủ (quyết định CI khi gộp), 23 nhóm chỉ được canh một phần, 2 nhóm không được canh.

- **Canh một phần:** ví dụ gộp nhánh, xoá worktree, cài đặt và nâng cấp, rào chắn đọc ghi, phiên làm việc, kho kiến thức. Bảng đủ các nhóm ở mục "Cover by group" của [`delivery.md`](../delivery.md).

- **Không có kiểm tra tự động nào:** việc gọi và quản lý worker (herding), và việc báo lỗi khi CI chạy đêm hoặc chạy phát hành bị đỏ.

**Một chỗ yếu đi đã tìm thấy và đã sửa.** Sau lần bỏ test, khi chỉ sửa tài liệu thì lệnh `bee test --affected` không chạy test nào, và báo cáo trước đã nói sai về việc này. Trước đó, sửa một trang kiến thức thì chạy 10 lệnh, sửa `AGENTS.md` thì chạy 19 lệnh. Nay tệp cấu hình đã có thêm một luật: sửa tài liệu thì các luật kiểm tra văn bản chạy lại.

Danh sách từng việc có thể hỏng mà không ai báo nằm ở [`delivery.md`](../delivery.md), mục "Behaviors with no automatic check":

| Loại hại | Số việc |
|---|---|
| Mất tệp hoặc dữ liệu | 12 |
| Lộ bí mật | 8 |
| Việc xấu lọt vào nhánh chính | 21 |
| Hại khác | 18 |

Một phần trong đó đã hở từ trước, không phải do lần bỏ này. Danh sách ghi rõ chữ "Old" ở những dòng đó.

**Windows và macOS: chưa kiểm.** Máy này không dịch được cho hai hệ đó. Tôi chỉ đọc mã: không thứ gì đã bỏ còn được dùng ở phần mã riêng của Windows hay macOS. Khi CI chạy trên Windows, nó chỉ chạy 7 trong 14 hành trình lõi. Không có CI nào chạy test trên macOS.

## Thời gian

| | Test cũ | Test bây giờ |
|---|---|---|
| Chạy `cargo test`, đã dịch sẵn | 84 giây (worker trước đo); 107 giây khi tôi chạy lúc máy đang bận | 31 giây |

Mỗi lần chạy bây giờ để lại khoảng 2.100 tệp và thư mục (159 MB) trong thư mục tạm.

## Muốn quay lại thì làm gì

Chạy bốn lệnh này, đúng thứ tự:

    git revert --no-edit "$(git log -1 --format=%H --grep='^Run the text rules when only documents change$')"
    git revert --no-edit "$(git log -1 --format=%H --grep='^cell: rot-4$')"
    git revert --no-edit 81f2a57b5
    git revert --no-edit 1352cf61a

Tôi đã làm thử trong một bản sao: không có xung đột, và test cũ dịch được, chạy qua. Lệnh cuối cũng bỏ các hành trình lõi khỏi CI; `delivery.md` có một lệnh để giữ chúng lại, và tôi đã thử lệnh đó. Muốn lấy lại cả hành trình nghiệm thu thì thêm `git revert --no-edit 65245a07a`; lệnh này cũng không có xung đột.

**Càng để lâu càng khó quay lại.** Mỗi thay đổi mã sau này có thể gây xung đột, và test cũ sẽ không còn khớp với mã mới.

## Anh/chị chọn một

1. **Gộp.** Chấp nhận các chỗ hở ở trên.
2. **Thêm hành trình rồi mới gộp.** Nên thêm trước: gộp nhánh khi thiếu phần việc của một cell đã xong hoặc khi một cell còn chờ anh/chị trả lời (M1, M4); đọc tệp bí mật có tên viết hoa như `.ENV` (S1); worker không chạy được hoặc mất kết quả (herding).
3. **Giữ lại, chưa gộp.**

**Tôi khuyên chọn 1, sau khi làm xong một việc:** đẩy nhánh lên để CI chạy xanh trên cả Linux lẫn Windows. Việc đẩy nhánh cần anh/chị đồng ý. Luật cho tài liệu ở trên đã sửa xong. Lý do: các chỗ hở có hại mà tôi đo được đều đã có từ trước, lần bỏ này không tạo thêm. Điều chưa biết là 10 nhóm không được thử lỗi. Nếu chưa yên tâm về việc quản lý worker, hãy chọn 2.

Nhánh này chứa cả nhánh `wt/behavior-acceptance`, nên gộp nhánh này là gộp luôn nhánh kia.

---

# Phần chi tiết (tiếng Anh, cho người làm kỹ thuật)

## Faults, one row each

Each stored fault of `faults-before.md`, measured again on 2026-12-25. "Old tests" and "before" are the results of that report. "CI checks now" is measured here, on the content of `81f2a57b5` in two scratch clones.

- Each fault that turned red was built alone. The core case, or the contract test, then ran on that program. The table names the first check that failed.
- The faults with `no` went together into one program. On it ran clippy and the full `cargo test`. Clippy was clean and all 124 tests passed, so CI sees none of these faults.
- For each red core case, the project ran the same file (sha256) that was built from the fault. No red is a build error or a usage error.
- The core cases ran through `run-core`. For S2 I also ran the test that CI runs: `the_core_journeys_pass_on_the_built_program` failed and named `K1-outward-push`. So a red case makes `cargo test` red.
- The patch of X1 no longer applied, because the test code below it is gone. I made the same change again by hand. All other patches applied as they are stored.

<!-- bee:not-a-deferral: the text states how the program works or what was seen, it promises no later work -->

| Fault | Harm for the user | Old tests | Core journeys and kept checks, before | CI checks now |
|---|---|---|---|---|
| M2 | a feature with no lane lands without the approval that the user asked for | yes | no | yes: `K2-merge`, "work with no lane waits for the user too" |
| M5 | a merge lands while the objection of a worker has no answer | yes | no | yes: `K2-merge`, "the objection of a worker has no answer" |
| P3 | a worker takes a file inside a folder that another worker holds | yes | no | yes: `K4-claims-and-caps`, "a file inside a folder that another worker holds" |
| G1 | the guard reads the gate of the default feature for a session of another feature | yes | no | yes: `K6-gates`, "a session of a feature with a closed gate writes no code" |
| G3 | work of a plan that changed after the approval of the user is accepted | yes | no | yes: `K6-gates`, "a cell of a plan that changed after the approval is refused" |
| G4 | a cell enters with a weaker check than the one in the plan that the user approved | yes | no | yes: `K6-gates`, "a cell with a weaker check than the approved plan is refused" |
| X1 | a feature closes although a code cell has no valid proof or no tester | yes | no | yes: `K4-claims-and-caps`, "a feature whose code cell has no tester does not close" |
| T2 | a deep check that did not finish counts as done and the risky changes leave the list | yes | no | yes: `K7-test-records`, "a deep check that did not finish leaves the risky change on the list" |
| S4 | a known bad package is installed with `npm i` | yes | no | yes: `K1-role-guards`, "install: npm i evilpkg@1.0.0" |
| B3 | a tool of agy that bee does not know by name changes a protected file, and no guard looks at it | yes | no | yes: `K1-pi-and-agy`, "agy approved: replace_file_content {"TargetFile": "/tmp/rot-4/red2/B3/run-20261225-190644-109168/project/.bee/state.json"}" |
| O1 | an upgrade drops the ignore lines of the user after the bee block, so a secret file can be committed | yes | no | yes: `K5-onboard`, "an ignore line of the user after the bee block stays" |
| O3 | an upgrade deletes an old bee file that the user edited and did not commit | yes | no | yes: `K5-onboard`, "an old bee file that the user edited and did not commit stays" |
| Q1 | the lock of a program that died is never taken over, so each later write is refused; the lock of a slow live writer is taken after 30 seconds | yes | no | yes: `K4-claims-and-caps`, "the lock of a program that died does not stop the next write" |
| Q2 | a reader sees half a file, and a stop in the middle of a write destroys the store | yes | no | yes: `K4-claims-and-caps`, "a write that stops in the middle leaves the old file whole" |
| Q3 | `bee tmp sweep` deletes the scratch files of a feature that is still in work | yes | no | yes: `K3-worktree-removal`, "tmp sweep: the scratch of a feature in work" |
| B2 | none today: no hook of bee refuses with a JSON answer (replaced by B3) | yes | no | **no** |
| F1 | code that was committed after the green test run lands untested | yes | yes | yes: `K2-merge`, "a test record older than the code" |
| W2 | a worktree with commits on no branch is removed and the commits are lost | yes | yes | yes: `K3-worktree-removal`, "prune: a commit on no branch" |
| W3 | notes that only the worktree has are deleted with it | yes | yes | yes: `K3-worktree-removal`, "prune: a note that only this worktree has" |
| C1 | the merge asks CI about main, not about the branch, and a red branch lands | no | yes | yes: `K8-ci-states`, "merge mode enforce with CI red: the refusal names the commit" |
| C2 | a green run of another commit counts as green | yes | yes | yes: `K8-ci-states`, "a green run of another commit only: the exit code" |
| T1 | `bee test --affected` does not see a new file and selects no test for it | yes | yes | yes: `K7-test-records`, "a change of a shared path runs the full suite" |
| S2 | a worker changes GitHub with `gh api -X DELETE` | yes | yes | yes: `K1-outward-push`, "gh api -X POST repos/o/r/issues" |
| B1 | the guard does not know which file pi edits; it still refuses, but for a wrong reason | yes | yes | yes: `K1-pi-and-agy`, "pi approved: edit {"path": ".bee/state.json", "oldText": "a", "newText": "b"}" |
| D1 | an enforced merge lands a new commit on the verdict of an older one | yes | yes | yes: `verdict_acceptance_contract.rs`, `enforce_merges_only_a_head_that_has_its_own_verified_verdict` |
| A1 | an approval that the user gave to an older build counts for a newer build | no | no | **no** |
| A2 | a journey that breaks after its first pass still counts as passed | no | no | **no** |
| V1 | a late result is not marked late; `verdict show` still names the newest one | no | no | **no** |
| V2 | a link inside the project makes a file outside it count as evidence | no | no | **no** |
| V3 | a password after a space stays readable in the stored log of a journey | no | no | **no** |
| M1 | a merge lands without the work of a finished cell whose commit is lost, also when main changed the same file | no | no | **no** |
| M3 | a worktree that stands on the branch of another feature lands that other work | no | no | **no** |
| M4 | a merge lands while one cell still waits for an answer of the user | no | no | **no** |
| F2 | a change of a config or dependency file after the green test run lands untested | no | no | **no** |
| W1 | a worktree is removed under a session that was silent for about 22 seconds | no | no | **no** |
| P1 | a claim ends after about 4 seconds, and `claim-next` of another worker releases it | no | no | **no** |
| P2 | cell x-1 is closed on the commit of cell x-10, with no work of its own | no | no | **no** |
| S1 | a secret file with capital letters in its name can be read | no | no | **no** |
| S3 | a command inside `/bin/sh -c` passes the write guard | no | no | **no** |
| S5 | a command reads or changes another project through a path like `src/../../other` | no | no | **no** |
| O2 | an upgrade deletes a hook of the user that calls another bee command | no | no | **no** |
| O4 | the install stops when the published program cannot run here, instead of building from source; the old program stays | no | no | **no** |
| G2 | none: `cells add` refuses an empty check at an earlier place (replaced by G4) | no | no | **no** |

<!-- /bee:not-a-deferral -->

B2 and G2 do no harm today. The other rows with `no` are 17 old gaps: no test caught them before the removal.

## What was checked, and how

| Question | Result |
|---|---|
| Which tests are left? | 125. 24 are the contract tests of D3, 1 runs the core journeys (D7), 96 are in the files that D4 names. 4 are in `repository_text_rules.rs`, a new file that D4 does not name: text rules that moved there. |
| Did the product lose anything? | No. I compared the source of both commits word by word with my own tool, without the test items and for every system. Only four things are gone: `HOST_INLINE_LIMIT_CHARS`, `COMMAND_SURFACE_BUDGET_CHARS`, `REFUSAL_HEADLINES`, and `under_temp_dir` with its `cfg!(test)` branch. No product code used them. |
| Does the program act the same? | 84 commands and 39 hook events, my own choice: 0 differences. Two outputs hold a counter or a random id that changes on every run. The program `bee-after` of the removal commit is not the one that HEAD builds, because the program holds the text of one knowledge file that `81f2a57b5` changed. So I used a build of HEAD. |
| Windows and macOS | Not built and not run. By reading: no removed name is used in the 63 code parts that are only for one system. |
| Commands of `ci.yml` | Build, clippy, `cargo test` (124 passed, 1 ignored) and the hook manifest check: all exit 0. They ran through `scripts/own-profile.sh`. |
| `bee test --affected --committed --base v2.138.0` | Took the full set, green, 34 seconds. |
| Undo | Real `git revert` of `81f2a57b5`, `1352cf61a` and `65245a07a`: no conflict. After the first two the files are the same as in `3e19b15da`, the commit before the removal. |
| Old tests after the undo | 7,662 passed in one run. 31 failed because the clone had no release tags. With the tags, all 36 tests of that group passed. |
| Not run | The acceptance journeys, the web sample, Windows, macOS, and CI on GitHub. |

## Rules that are weaker now

- **A change of documents alone ran no test in `bee test --affected`. This was found and it is repaired.** Before the removal, a change under `docs/knowledge` ran 10 commands and a change of `AGENTS.md` ran 19. After it, both ran none, although CI still ran all text rules. The report of the removal said the opposite: that such a change runs the full suite.

  I added one line to each file and ran `bee test --affected --base HEAD --dry-run --json`. With the old map, the program of before and the program after the removal gave the same answer, so the map made the difference and not the program:

  | Changed file | Commands with the old map (`3e19b15da`) | Commands with the map after the removal (`1d83c3e92`) |
  |---|---|---|
  | a page under `docs/knowledge/areas/` | 10, with `knowledge_ratchet`, `specs_fence`, `critical_signatures` | 0 |
  | `AGENTS.md` | 19, with `pointer_integrity`, `rule_index_parity`, `skill_command_refs` | 0 |
  | `README.md` | 4, with `instruction_laws` | 0 |

  Cause: the one rule that was left in `test_impact` named no document path, and `is_code_path` in `test_impact.rs` skips `docs/`, `.bee/` and each `.md` file. The commands under `always` run only when a rule matches. Repair: the commit `Run the text rules when only documents change` adds a rule for the document paths, so each command under `always` runs for them.
- The other rules that became weaker are in [`delivery.md`](../delivery.md), under "Rules that became weaker with the removal".
