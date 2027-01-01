# CONTEXT: risk-based-verification

Beehive v4.0. A proof names the content that ran, the smallest check keeps the condition of the fault, and a background run repairs the cause at its source.

## Owner words (verbatim)

> Anh Thành đã duyệt cả 3 hướng, giao Leader Beehive TRIỂN KHAI code PRD bản 1.0 bên dưới đến khi hoàn tất và kiểm chứng trên Lenovo. Thay chỉ thị audit-only trước đây. Giữ phần đang làm khác an toàn, không merge/release. Công việc dọn cache một lần đã giao riêng run-8d72c829e52b53ea, không thực hiện xóa lần hai. Không để giới hạn quyền dọn cache chặn triển khai. Upkeep bắt buộc bất đồng bộ, xử lý nguyên nhân gốc, không tăng backlog. Báo tiến độ, commit và bằng chứng.

> Cho phép unit test có giá trị, đặc biệt với logic thuần trong RAM. Thay phần cấm tuyệt đối của D5 ngày 27/12 trong hướng dẫn đang hiệu lực. Giữ nguyên lịch sử quyết định. Không khôi phục hàng loạt test cũ, quota, stress test, core journeys hoặc storage budget. Không bắt mỗi thay đổi phải thêm test.

> Ưu tiên tính đúng đắn của bằng chứng. Giữ tester độc lập theo lane, P1 và phép kiểm bắt buộc trước merge. Small Scope First áp dụng khi chọn cách kiểm, không hạ tiêu chuẩn nghiệm thu.

> Upkeep phải hoạt động bất đồng bộ ngay trong phạm vi này. Dùng đường thực thi sẵn có, xử lý nguyên nhân gốc, không thêm hàng chờ hay công việc ghi chép cho Dev. Chưa mở rộng sang mọi repo, chưa cho phép tự đổi policy hay xóa cache định kỳ.

## Facts, checked on 2027-01-01 at b86347a91

- The zero-test check covers only the affected scope (`packages/bee-rs/crates/bee/src/verbs/test_runner.rs:618`).
- A test record holds `head` only. The merge door compares that commit with the worktree commit (`packages/bee-rs/crates/bee/src/verbs/worktree/full_suite.rs:148`), so a run on uncommitted content counts for the commit under it. Every `.md` counts as bookkeeping, also the prompts that the program compiles in.
- A cap checks the shape of the proof line (`packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs:474`). No run record backs it.
- The worker prompt forbids a new test unless the user asks (`packages/bee/prompts/worker-cell.md:25`).
- `scripts/own-profile.sh` gives each checkout its own build folder and writes the owner file after the build (line 126). On this machine 45 folders hold 10.96 GB; 7.44 GB in 28 folders belong to checkouts that are gone.
- `bee upkeep due` lists knowledge, fix-at, curator, eval and ci (`packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs:40`). The v3.8 reader keeps offsets, hashes and a lock (`packages/bee-rs/crates/bee/src/verbs/session_learning/store.rs`).
- The waggledance config of this host has no `[upkeep]` section, and none of its 109 runs for beehive is a scheduled upkeep.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | A unit test that protects a behavior worth keeping is allowed, most of all for pure logic in memory. No change must add a test. The mass of old tests, quotas, stress tests, core journeys and storage limits stay removed. | `55ca2f16-a04b-47bc-a00f-88b2f133c594` |
| D2 | A test record names the content that ran. Content that differs, that changed during the run or that cannot be read is not proven. | `ccae2988-d0ae-4b1b-93db-a5fe9d12b3c8` |
| D3 | A cap that claims an automated pass needs a run record that bee wrote for that cell on that content. A live proof names evidence that exists. | `3d698a12-df24-4a7d-9b23-d6be2f006e68` |
| D4 | A test command that ran zero tests is red in each scope. A diff that needs no test is not applicable. | `b2261f97-ad91-4f4f-89bf-52aa868679ce` |
| D5 | The tester names the risks from the request and the diff before it reads the conclusions of the implementer. | `8730817d-786a-4763-92d6-9f17af975168` |
| D6 | The smallest check keeps the condition that causes the fault and grows only by the missing factor. A feature map page is named only when it matches the cell, and the code wins. | `c9d8ecd5-9222-49f6-a4be-7d0d64d6a346` |
| D7 | bee lists build folders as active, gone or unknown and names the one that a closed checkout leaves. It removes none and files no record. | `de263e5c-0a55-4b33-bf65-7ddeffb5b698` |
| D8 | Verification upkeep is one opt-in kind of `bee upkeep due` with its own mark. No cap, close or merge starts it or waits for it. It holds no lock during a model call. | `351835fd-1231-40ce-bce1-219428597eb2` |
| D9 | Repeated signs become one cause at one source, with no ticket, PBI or promote proposal. While a confirmed cause waits, a run reads nothing new. Only evidence after the repair makes a cause checked. | `862cd727-0dde-4031-8285-bce9526186de` |

## Contracts

### rbv-test-record (D2, D4)

- **Input path.** One function decides if a path is a test input. Yes: each path that is not under `.bee/` or `docs/` and does not end in `.md`; `.bee/config.json`; each path under `.bee/verify/`; each `.md` outside `.bee/` and `docs/` that a `shared` or `rules` glob of `test_impact` matches. All else is bookkeeping.
- **Content.** At the start `bee test` makes a git tree of the working content: a copy of the index file, `git add -A` on that copy through `GIT_INDEX_FILE`, then `git write-tree`. The real index does not change and the copy is removed. Git reads only the files that its index calls changed.
- **Ignored files.** An ignored file under `.bee/verify/` is scratch and no input. When git ignores `.bee/config.json`, it stays out of the tree and the record holds its blob hash in `ignored_config`; a different hash at the end of the run is a changed input, and a different hash at the merge door or the cap asks for a new run. A project that ignores its bee config can so still prove its content.
- **Record.** `.bee/logs/test-results.json` keeps its fields and gains `checkout` (canonical path), `inputs_tree` (the tree at the start) and `inputs_changed` (the input paths of the start tree that differ or are gone at the end; a new file does not count). `inputs_changed` with an entry makes the record not green, and the text names the paths. When the tree cannot be made, `inputs_tree` is null. `target_dir` is the value of `CARGO_TARGET_DIR` or null. A `wt-<8 hex>` owner file below it that names another checkout is the work of `own-profile.sh`, which gives each checkout its own folder, so the record only shows the folder and does not judge it.
- **Zero tests.** A command whose output reports test counts that add up to zero fails in each scope, full, affected and declared. Output with no test count, such as clippy, is not a zero-test run.
- **Merge door.** A record proves a worktree only when `checkout` is that worktree and the input paths of `inputs_tree` equal those of the commit that merges. A missing field, an unreadable tree, or a diff or HEAD that cannot be read asks for a new run. `--full-suite-waiver` stays. Uncommitted content that was tested and then committed without a change stays proven.
- `bee worktree merge` still finds the base from the HEAD of main. `--base` of the caller never makes the demand smaller.

### rbv-cell-run (D3)

- `bee test --cell <id>` runs the `verify` of the cell in the current checkout, one time, and writes `.bee/logs/cell-runs/<id>.json` of the control root. A new run replaces it. Fields: `cell`, `command`, `green`, `exit`, `ran_at`, `duration_ms`, `checkout`, `head`, `inputs_tree`, `inputs_changed`, `target_dir`, `tests_run` (null when the output has no count), `failure_excerpt`. It never touches `test-results.json`.
- For a cell run `inputs_changed` looks only at the `files` of the cell, because other workers edit the same worktree.
- `bee cells finish` and `bee cells cap` with the result `green:unit` or `green:red-first` need that record: green, the same command as the `verify`, the checkout of the feature, and the files that the cap lists equal in `inputs_tree` and in the commit of the cell (the trailer commit, else HEAD). `--from-job` has the same rule. The input paths of every trailer commit of the cell are compared too, each against the newest of them, so a short or empty file list hides nothing. The refusal names `bee test --cell <id>`.
- The cap keeps `trace.proof_run` with `ran_at`, `checkout`, `inputs_tree` and `tests_run`.
- `green:static` needs no record and is never shown as a test. `green:live` with an `evidence/` or repository path needs that file to exist and not be empty.
- A cell that was capped before stays as it is.
- The worker guard permits `bee test --cell` for the cell of the job. It still refuses the full suite inside a cell.

### rbv-build-caches (D7)

- `bee worktree caches [--json]` reads `CARGO_TARGET_DIR`, or `target_directory` of cargo metadata when the variable is absent, and lists each `wt-<8 hex>` folder there: owner, state, files, bytes (`st_blocks`, each inode one time), and a total for each state. It writes nothing and follows no link.
- This host gives each worker a target folder of its own beside the one of the main checkout. So, when the target comes from `CARGO_TARGET_DIR`, the verb also reads the direct siblings of that folder and takes each `wt-<8 hex>` folder whose owner file names a path inside this repository. A sibling folder without such an owner is not listed, and a `note` counts the siblings that hold an unowned `wt-` folder, with no path. Each row has its `target`. The name that a cleanup gives for a closed checkout uses the same places and can be more than one folder.
- `active`: the owner path exists. `gone`: the owner path is absolute, the hash of the folder name fits it, it is absent, its nearest `.claude/worktrees` or repository parent can be read, and it is inside this repository. `unknown`: all else, also an owner outside the repository, no owner file, a hash that does not fit, a link or an open lock. Only `gone` counts as reclaimable.
- When `bee worktree merge` or `bee worktree prune` removes a checkout that has such a folder, its output names the folder and its bytes in one line and one JSON field. Nothing is deleted or recorded.
- `scripts/own-profile.sh` writes `checkout-path` before the build starts, so a build that fails or stops leaves a folder with an owner.

### rbv-verification-upkeep (D8, D9)

- **Config** `verification_upkeep`: `{"enabled": false, "features": [], "since": "<ISO time>", "max_packet_bytes": 60000}`. An empty `features` means each feature with a job after `since`. Without `enabled`, `bee upkeep due` shows the kind as not present, and a verb that a person starts with `--feature` still works.
- **Due.** The kind `verification` is in the plain list of `bee upkeep due`. It is due when a confirmed cause waits, when a fixed cause has a comparable job to compare, or when a feature has evidence that no run read. Its invoke text is `bee upkeep verification run`.
- **Run.** `bee upkeep verification run [--feature <f>] [--role generation]` takes the first that holds: a confirmed cause waits, then it prints that cause and the repair order, with no model call; no new evidence, then `model_calls: 0` and no write; else one packet of one feature, one model turn, the check of the claims, one atomic save.
- **Packet.** The v3.8 reader with its filter, offsets and hashes, against a store of its own; plus one source for each cell with two or more blocked rounds (counts, signal, filtered summaries), the totals of `bee worktree caches`, the open fix-at titles and the causes that are already known. No tool input or output. A number that bee does not have is `null`.
- **Claim.** An item names `title`, `locus` (`path` and `symbol`), `kind` (`helper`, `fixture`, `prompt`, `runner`, `cap`, `other`), `behavior_kept`, `refuter`, `evidence` (source id and exact quote), `same_as` (a known cause or null), `fix_at` (an open title or null) and `needs` (`code` or `owner`, with one `question` for `owner`). The check refuses a quote that is not exact, a path or symbol that main does not have, or evidence from one source only, unless it is an escaped defect. A claim with the same locus as a known cause joins it.
- **Store.** `.bee/logs/verification-upkeep/state.json` holds the marks for each feature, the causes and the runs. One atomic replace saves all, under the lock and revision rule of v3.8, and the lock is not held during the model call. A failed run moves no mark and leaves one `started` and one `failed` run row. A repeated run on the same evidence adds nothing.
- **States.** `confirmed` -> `fixed` by `bee upkeep verification fixed --cause <id> --commit <sha>`; the commit must touch the locus path. `fixed` -> `checked` by `bee upkeep verification checked --cause <id> --job <job> --held yes|no --note <text>`; the repair must be in main, and the job must have started after it landed and have ended. `--held no` opens the cause again. A new accepted claim on a fixed or checked cause, with evidence dated after its fix commit landed in main, opens it again too; older evidence only joins it. While a cause is fixed and a comparable job has ended, a run also prints the check order with that job, and still reads new evidence. `owner` causes do not hold the reading. `bee upkeep verification status [--json]` shows each cause and its state.
- **Never.** No write to the backlog, the capture queue, the deferred queue, `docs/knowledge/` or a prompt. No dispatch of a repair. No call from a cap, a close, a merge or a hook.

## Out of scope

- A merge, a release, a change in another repository, and the waggledance schedule or its config.
- Deletion of a build folder. The one-time cleanup is run-8d72c829e52b53ea.
- New test frameworks, quotas, core journeys, storage limits and restored old tests.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---|---|---|
| docs/knowledge/areas/verify-pipeline/overview.md | suspect | the record that the merge door reads and the text on removed tests |
| docs/knowledge/areas/okf-profile/overview.md | suspect | how waggledance starts a due item |
| docs/knowledge/patterns/20261224-a-shared-cargo-target-dir-runs-another-checkouts-program.md | not read | why each checkout has its own build folder |

### Code

| Path | What it decides |
|---|---|
| packages/bee-rs/crates/bee/src/verbs/test_runner.rs | the run, the record and the zero-test check |
| packages/bee-rs/crates/bee/src/verbs/worktree/full_suite.rs | the merge door |
| packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs | the proof line of a cap |
| packages/bee-rs/crates/bee/src/verbs/session_learning/sources.rs | the reader with marks and filter |
| packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs | the due list |
