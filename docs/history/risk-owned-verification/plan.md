---
artifact_contract: bee-plan/v2
mode: high-risk
---

# Plan: risk-owned-verification

## Summary

A worker reads the words of the owner apart from the reading of the Leader, in a shorter brief. The risk of the final change, not the label, decides if an independent Auditor must check it. Each check belongs to one pass that counts its rounds, drops a repeat and stops at the Leader after three rounds or at once when nothing new is said.

Mode: `high-risk` — 4 risk flags: audit-security, public-contracts, covered-contract-change, multi-domain
Playbook: skills/bee-planning/playbooks/feature/feature.md
Why this is the least workflow that protects the work: the change decides who must check a change, so one independent Auditor attacks it; no second critique wave runs (decision H1).

## Requirements (from CONTEXT.md)

- D1 (`9aa21578-d0fc-41ee-9dba-20ffb396117a`): see CONTEXT.md.
- D2 (`177a0e88-d530-41b5-9fae-28c25ebc1e0e`): see CONTEXT.md.
- D3 (`ab6cbcba-bb14-4774-8774-cafe8b67fe91`): see CONTEXT.md.
- D4 (`662e7f99-8e27-49bc-b9fa-9297fafa7ca5`): see CONTEXT.md.
- D5 (`83f78c17-5b1f-4a12-853b-aeae3a2e5cd8`): see CONTEXT.md.
- D6 (`b552cb90-fc67-41c5-8441-ec050b286cf4`): see CONTEXT.md.
- D7 (`53a51af9-4dc0-44b0-9c6b-20fb02d6c05a`): see CONTEXT.md.
- D8 (`d7b8d169-e474-4fd3-b76d-20c9a5402597`): see CONTEXT.md.

## Load-bearing claims

Each label is `read`: the file was open at that line.

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The lane label alone decides the tester duty | read | packages/bee-rs/crates/bee/src/verbs/cells/proof.rs:87 | `pub(crate) fn lane_owes_tester(lane: &str) -> bool {` |
| 2 | The built-in floor rows name no hook, guard or proof path | read | packages/bee-rs/crates/bee/src/verbs/cells/rigor_floor.rs:15 | `const BUILT_IN_ROWS: [(&str, &str, &[&str], bool); 8] = [` |
| 3 | New cells get a stamp, so old cells can keep the old rule | read | packages/bee-rs/crates/bee/src/verbs/cells/validate.rs:606 | `out.insert("tester_rule".into(), Value::Bool(true));` |
| 4 | Close and merge read one shared proof check | read | packages/bee-rs/crates/bee/src/verbs/worktree/phases.rs:422 | `crate::verbs::cells::feature_proof_check(main_root, feature)` |
| 5 | A judge record is written under the lock of the cell | read | packages/bee-rs/crates/bee/src/verbs/cells/handlers_meta.rs:187 | `let mut guard = acquire_named_lock(root, &format!("cells:{id}"))?;` |
| 6 | A judge record is appended with no check for a repeat | read | packages/bee-rs/crates/bee/src/verbs/cells/handlers_meta.rs:238 | `trace.insert("semantic_judge".into(), Value::Array(next));` |
| 7 | The stored request reaches a prompt whole, with no mark and no filter | read | packages/bee-rs/crates/bee/src/verbs/intent_group.rs:347 | `return Some(request.to_string());` |
| 8 | The worker prompt carries the cell with its whole trace | read | packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs:1931 | `let cell_json = jsjson::stringify_pretty(cell);` |
| 9 | The worker prompt tells a worker to consult an advisor | read | packages/bee/prompts/worker-cell.md:78 | `Advisor: {{advisor}}` |
| 10 | The owner words of sessions need the opt-in and the feature | read | packages/bee-rs/crates/bee/src/verbs/session_learning/mod.rs:64 | `fn delivered_words(root: &Path, feature: &str) -> Vec<recall::Confirmed> {` |

## Discovery

The two read-only audits of 2027-01-02 and this reading of the code. The facts are in CONTEXT.md. No outside library is added.

## Approach

architect skipped: the two contracts of CONTEXT.md fix the shapes, and the repo has each pattern (the stamp of the tester rule, the judge record under the cell lock, the shared proof check). tutorial skipped: the callers are `cells judge-record`, `close` and `worktree merge`.

Choices made:
- The evaluation rides on `cells judge-record`. The Auditor already returns that form and the Leader already records it, so a repeat of the relay needs no new message. A separate message store was dropped.
- A new stamp separates new cells from old ones. A date limit was dropped, because a cell can be older than the program that reads it.
- The protected paths match words of the path. A list of exact files was dropped, because other projects have other names. The price is some checks too many.
- A ruling of the Leader does not accept a cell. It opens the next pass, because the PRD asks for independent evidence in each case.

Throughput checkpoint:
- Blocking first steps: none; each anchor is read.
- Independent workstreams: rov-1 and rov-2 run together. rov-3 reads the duty of rov-2. rov-4 writes what the three built. rov-5 checks the committed result.
- Shared mutable state: the trace of one cell, under its present lock. rov-1 and rov-3 both touch `prepare.rs`, one after the other.
- Smallest safe decomposition: three code cells, one writer, one Auditor.

Waves: rov-1 with rov-2; rov-3; rov-4; rov-5.

## Role assignments

```json
{
 "schema_version": "1.0",
 "runtime": "claude",
 "roster_sha256": "d4e696dbde7989d6388dacce3fd7057cb3a6935b46024b79698596a46f6f41d3",
 "stages": [
  {
   "stage": "implementation",
   "classification": "required",
   "role": "code",
   "reason": "rov-1 to rov-3 change the program and the worker prompt."
  },
  {
   "stage": "independent-test",
   "classification": "required",
   "role": "test",
   "reason": "rov-5 is the Auditor with no shared context."
  },
  {
   "stage": "documentation",
   "classification": "required",
   "role": "writer",
   "reason": "rov-4 records the guidance and the knowledge."
  },
  {
   "stage": "no-read",
   "classification": "not-applicable",
   "role": "read",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-docs",
   "classification": "not-applicable",
   "role": "docs",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-deploy",
   "classification": "not-applicable",
   "role": "deploy",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-plan",
   "classification": "not-applicable",
   "role": "plan",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-extraction",
   "classification": "not-applicable",
   "role": "extraction",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-generation",
   "classification": "not-applicable",
   "role": "generation",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-review",
   "classification": "not-applicable",
   "role": "review",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-advisor",
   "classification": "not-applicable",
   "role": "advisor",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-supervisor",
   "classification": "not-applicable",
   "role": "supervisor",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-lane-1",
   "classification": "not-applicable",
   "role": "lane-1",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-lane-2",
   "classification": "not-applicable",
   "role": "lane-2",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-lane-3",
   "classification": "not-applicable",
   "role": "lane-3",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-facts-gaps",
   "classification": "not-applicable",
   "role": "hat-facts-gaps",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-risks",
   "classification": "not-applicable",
   "role": "hat-risks",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-value",
   "classification": "not-applicable",
   "role": "hat-value",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-alternatives",
   "classification": "not-applicable",
   "role": "hat-alternatives",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-user-impact",
   "classification": "not-applicable",
   "role": "hat-user-impact",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-design",
   "classification": "not-applicable",
   "role": "design",
   "reason": "No job of this feature needs this role."
  }
 ]
}
```

## Risk map

| Component | Risk | Reason | Lands in | Proof |
|---|---|---|---|---|
| A risky change gets no check | HIGH | the one fact: the files come from the final diff, and a git error keeps the duty | rov-2, rov-5 | a guard file that only the diff shows |
| Small work pays for a check it does not need | MEDIUM | the one fact: a false hit of a path word only adds a check | rov-2, rov-5 | a plain standard change passes the door |
| Old features cannot close | HIGH | the one fact: a cell without the stamp takes the old path | rov-2, rov-5 | an archive cell gives the same answer |
| A cell is stuck in a disputed pass | MEDIUM | the one fact: the Leader has one command that opens the next pass | rov-3, rov-5 | a dispute, a ruling and a PASS |
| A repeat or a restart moves the count | HIGH | the one fact: the decision and the write are in one lock | rov-3, rov-5 | two processes with the same record |
| A worker loses a fact it needs from the trace | MEDIUM | the one fact: prior rounds and answers have their own block | rov-1, rov-5 | a prepared brief of a reopened cell |

## Shape

| Phase | What changes | Why now | Demo | Unlocks |
|---|---|---|---|---|
| 1 | The brief and the duty | they do not depend on each other | two prepared briefs, one refused merge | phase 2 |
| 2 | The pass | it reads the duty | a dispute and its ruling | phase 3 |
| 3 | The guidance, then the check | the Auditor sees the final version | the report | — |

One slice.

## Test matrix

| Case | Expected | Cells |
|---|---|---|
| A small change and a guard change, tiny and standard | the small change needs no Auditor; the guard change is refused without one | rov-2, rov-5 |
| The Auditor agrees at once | agreed, zero rounds | rov-3, rov-5 |
| A fault, then a repair | the repair needs a new PASS on the final content | rov-3, rov-5 |
| A long disagreement, a repeat, a restart | at most three rounds, one record of the dispute | rov-3, rov-5 |
| Old evidence | refused, nothing changes | rov-3, rov-5 |
| The brief before and after | the same cell gives a shorter brief | rov-1, Leader |

## Rollback

The branch stays apart from main, so dropping it returns everything. After a merge, `git revert` of the cell commits in reverse order returns the old rule. New cells keep two unknown fields that the old program ignores.

## Cells — current slice (preview)

```json
[
 {
  "id": "rov-1",
  "feature": "risk-owned-verification",
  "title": "Show the worker the words of the owner and cut the repeated text of the brief",
  "lane": "high-risk",
  "role": "code",
  "deps": [],
  "decisions": [
   "9aa21578-d0fc-41ee-9dba-20ffb396117a",
   "177a0e88-d530-41b5-9fae-28c25ebc1e0e",
   "83f78c17-5b1f-4a12-853b-aeae3a2e5cd8"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/prompt.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/owner_request.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/intent_group.rs",
   "packages/bee-rs/crates/bee/src/verbs/session_learning/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/session_learning/filter.rs",
   "packages/bee/prompts/worker-cell.md",
   "packages/bee/prompts/gather.md",
   "packages/bee/prompts/reviewer.md",
   "packages/bee/prompts/advisor.md",
   "docs/history/codex-harness-hardening/release-manifest.json"
  ],
  "read_first": [
   "docs/history/risk-owned-verification/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/prompt.rs",
   "packages/bee/prompts/worker-cell.md",
   "packages/bee/prompts/peer-boot.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Suggested method. Build the owner request block in the new owner_request.rs as a pure function over the stored intent anchor and the optional cell field must_haves.owner_words (an array of quotes that the Leader chose). Quotes that are in the stored request go in, in the order of the request, with [...] between parts that do not touch; a quote that is not in the stored request is left out and named as such. With no quotes, show the request whole up to 1500 characters, else its first whole paragraphs up to that size and then a mark with the number of characters left out and the path of the full text. Pass each line through the secret filter of session_learning and put [left out: <kind>] in its place. Below the request print the acceptance, do_not_reverse and stop_conditions of the anchor, each under its own label as owner terms. With no stored request print one line that says so and that the cell is the reading of the Leader. Label the cell JSON as the reading of the Leader. Keep the owner_words of session_learning with its present conditions, and do not enable it. In the cell JSON of the prompt leave out the trace, the stamps, the status and empty fields; the prior rounds block still shows what the next worker needs, so check that nothing a worker needs from the trace is lost. Take the Advisor block out of worker-cell.md and out of the supplied variables; the Leader can still prepare an advisor by its own verb. Say one time that the worker opens no agent. Reword the open choices: an action is a suggestion unless it names its source, empty open_choices mean free choice of method inside the limits, and a simpler way is welcome as a departure. Cut sentences of worker-cell.md that say the same thing twice, and give a path instead of text that the worker can open, such as the knowledge rules list (bee knowledge consolidate prints it). Keep each duty: the proof grammar, the commit trailer, the status tokens, the report form, the location check, the risk list before the implementer report. Name the responsibility Auditor in the role_test block; it lists risks first, checks by goal, rereads the final version, names the commit it checked in its judge blocks, blocks only on a reproduced fault, a broken requirement with its source, or a breach of permission or data safety, gives taste and rare guesses as advice only, and does not repeat an objection with no new evidence. It may change a test inside its files, and then it says that another reader must read that change. Run the existing prompt tests and dev release-manifest when a pinned file changes.",
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- prompt owner_request && bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- dev release-manifest --check",
  "must_haves": {
   "why": "The worker could not tell the owner from the Leader, and one line told it to do what its boot text forbids.",
   "truths": [
    "A brief of a feature with a stored request shows the chosen quotes with a mark at each part left out",
    "A line with a secret never reaches a brief",
    "A brief of a feature with no stored request says that none is stored",
    "No worker brief names an advisor or tells the worker to open an agent",
    "A prior round, a parked answer and an upstream report still reach the worker",
    "The brief of the same cell is shorter than before, without the owner block"
   ],
   "out_of_scope": [
    "The choice of principles in the brief",
    "The herding result form in mailbox.rs",
    "The tester duty and the acceptance pass"
   ],
   "prohibitions": [
    "No code comments in any language",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run the full suite",
    "No change of .bee/config.json, no merge, push, release or install",
    "No new quota, stress test, test layer or direct channel between workers"
   ],
   "owner_words": [
    "Đợt 1A · Giao việc. Kiểm tra điều kiện session-learning trước khi dùng owner_words. Không bật thu thập rộng để lấy lời gốc. Dùng lại trường lời gốc, phạm vi, tiêu chí và phản đối. Chỉ trích phần liên quan đã loại bí mật, đánh dấu chỗ lược, tách lời chủ và diễn giải, không có bản gốc thì ghi rõ. Cách làm là gợi ý trừ ràng buộc có nguồn. open_choices trống cho phép tự chọn cách làm trong giới hạn. Worker có thể đề nghị cách đơn giản hơn. Không tự mở agent.",
    "Đợt 1A bỏ lời mời Advisor trái quyền Worker, bỏ phần lặp trong brief và liên kết tới chi tiết khi cần."
   ]
  },
  "behavior_change": true,
  "regen_obligation_ack": "The verify runs the same check with the program of this worktree, because .bee/bin/bee is absent there."
 },
 {
  "id": "rov-2",
  "feature": "risk-owned-verification",
  "title": "Derive the independent check from the risk of the final change",
  "lane": "high-risk",
  "role": "code",
  "deps": [],
  "decisions": [
   "ab6cbcba-bb14-4774-8774-cafe8b67fe91",
   "662e7f99-8e27-49bc-b9fa-9297fafa7ca5",
   "83f78c17-5b1f-4a12-853b-aeae3a2e5cd8",
   "95186de3-be40-4016-a25d-ab970a37fc5a"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/cells/check_duty.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/proof.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/validate.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/handlers_write.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/rigor_floor.rs",
   "packages/bee-rs/crates/bee/src/verbs/state_group/plan_packets.rs",
   "packages/bee-rs/crates/bee/src/verbs/state_group/scope_stop.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/close.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/full_suite.rs",
   "packages/bee-rs/crates/bee/src/verbs/test_impact.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/phases.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/mod.rs"
  ],
  "read_first": [
   "docs/history/risk-owned-verification/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/cells/proof.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/rigor_floor.rs",
   "packages/bee-rs/crates/bee/src/verbs/state_group/plan_packets.rs",
   "packages/bee-rs/crates/bee/src/verbs/state_group/scope_stop.rs",
   "packages/bee-rs/crates/bee/src/verbs/test_impact.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Build contract:rov-duty of CONTEXT.md. Keep the decision pure: collect the facts (lanes, flags, files, line count, git errors) in one step and decide in a second function with no I/O, so that unit tests need no repository. The refusal at the doors names the cell, the reason (for example the protected path) and the remedy: add a role test cell that depends on it. scope_stop.rs keeps the owner stop for standard work, so lane_owes_tester stays for that use. First show one red on the present code for the two owner cases: a tiny cell that changes a guard passes today, and a standard cell with a small plain change is asked for a tester today. Small unit tests in the changed files are allowed; write only those that protect a listed truth. Run clippy one time at the end with -- -D warnings.",
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- check_duty",
  "must_haves": {
   "why": "The label decided who checks a change, so a guard change with a small label passed and a small plain change with a standard label paid for a tester.",
   "truths": [
    "A change of a guard, hook, proof, permission, secret, stored data, schema, release or config file owes the check in each lane, also when only the final diff shows it",
    "A standard change with no route flag, no protected path, a readable small final diff and a test record at the merge door owes no check cell",
    "A git error, a missing route, a missing lane or a diff that is not small keeps the duty for standard work",
    "High-risk work always owes the check",
    "No config row and no label removes the duty",
    "A cell without the new stamp, live or in the archive, gets the same answer as before",
    "A check cell that changed a test is not enough until another test or review cell that changed none depends on it"
   ],
   "out_of_scope": [
    "The acceptance pass",
    "The owner stop on the scope",
    "The judge tier"
   ],
   "prohibitions": [
    "No code comments in any language",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run the full suite",
    "No change of .bee/config.json, no merge, push, release or install",
    "No new quota, stress test, test layer or direct channel between workers"
   ],
   "owner_words": [
    "Đợt 1B · Kiểm chứng. Giữ high-risk. Chỉ nới standard trong cùng thay đổi với điều kiện kiểm được bằng máy. Xét hợp file khai báo và file thực tế thay đổi với diff cuối từ mốc tin cậy. Bao phủ cả hook, guard, proof, quyền và dữ liệu ngoài vùng migration, schema, release. Mức tối thiểu do rủi ro áp dụng bất kể nhãn. Thiếu dữ liệu, không rõ tác động hoặc không chứng minh được rủi ro thấp thì giữ kiểm độc lập. Không cho tự hạ mức qua sửa cấu hình. Giữ ID test và khả năng đọc cell cũ, kể cả archive. Auditor là tên trách nhiệm trên ghế Tester. Reviewer chỉ đọc vẫn giữ nguyên quyền. Nếu Auditor thay test thì cần người độc lập đọc thay đổi đó trước nghiệm thu.",
    "Việc nhỏ, dễ đảo ngược, ít ảnh hưởng được tự kiểm và nêu bằng chứng ngắn. Nhãn standard tự nó không buộc mở Tester. Thay đổi ảnh hưởng đáng kể đến hành vi dùng chung, tương thích hoặc khó hoàn tác phải có kiểm chứng độc lập. Bảo mật, quyền, dữ liệu và cơ chế kiểm soát harness luôn thuộc diện này. Không hạ mức bằng đổi nhãn. Xét lại theo diff cuối, thiếu căn cứ thì giữ yêu cầu độc lập."
   ]
  },
  "behavior_change": true
 },
 {
  "id": "rov-3",
  "feature": "risk-owned-verification",
  "title": "Bind an acceptance pass to the product cell and stop a disagreement at the Leader",
  "lane": "high-risk",
  "role": "code",
  "deps": [
   "rov-2"
  ],
  "decisions": [
   "b552cb90-fc67-41c5-8441-ec050b286cf4",
   "53a51af9-4dc0-44b0-9c6b-20fb02d6c05a",
   "d7b8d169-e474-4fd3-b76d-20c9a5402597",
   "f930aa18-7c03-44da-856a-996f9d8dfd16"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/cells/acceptance.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/handlers_meta.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/proof.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/check_duty.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/util.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/trace.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/close.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/phases.rs",
   "packages/bee-rs/crates/bee/src/router.rs",
   "packages/bee-rs/crates/bee/src/catalog.rs",
   "packages/bee-rs/crates/bee/src/registry.rs",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "packages/bee-rs/crates/bee/tests/verb_doctrine_home_allowlist.txt",
   "docs/history/codex-harness-hardening/release-manifest.json"
  ],
  "read_first": [
   "docs/history/risk-owned-verification/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/cells/handlers_meta.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/judge.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/proof.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/dissent.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/leader_check.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Build contract:rov-acceptance of CONTEXT.md. Put the rules in a pure function step(pass, evaluation, same_content) -> outcome in acceptance.rs and keep the verb thin. record_one of handlers_meta.rs already holds the lock cells:<id>; do the read, the decision and the write inside that one lock, and write nothing on a duplicate or a refusal, also no reopen and no decision log entry. cells judge-record --from-text can carry several cells: check each block first, so that one stale block does not leave half of the blocks recorded without a clear report. Reuse the reopen on NEEDS_REVISION as it is. Look at how capCell refuses after NEEDS_REVISION: a repaired cell must still have a way to cap with the next PASS. Register the new verb and flags in the same way as the verb cells leader-check. First show one red: today the same NEEDS_REVISION recorded two times gives two entries. Small unit tests in the changed files are allowed; write only those that protect a listed truth. Run clippy one time at the end with -- -D warnings.",
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- acceptance",
  "must_haves": {
   "why": "The Leader relays each finding by hand, and nothing counts the rounds, drops a repeat or ties a verdict to the content that was checked.",
   "truths": [
    "A PASS at the first evaluation gives an agreed pass with zero rounds",
    "The same record sent two times, also by two processes at the same time, leaves one evaluation",
    "A new commit, job, worker, claim or reopen keeps the pass and its count",
    "The third counted round without agreement makes the pass disputed, and no fourth round is recorded",
    "An objection with no new content and no new evidence makes the pass disputed at once",
    "A disputed pass is written one time; asking again prints the packet and changes no byte of the cell",
    "Close and merge refuse while the newest pass is missing, open, disputed or agreed on other content",
    "Only acceptance --open with a reason starts a pass, and a ruling alone does not accept the cell",
    "A stale commit or a different check cell is refused with no write"
   ],
   "out_of_scope": [
    "A direct channel, a mailbox message to a worker, sender authentication",
    "The dissent verbs",
    "The herding round signal"
   ],
   "prohibitions": [
    "No code comments in any language",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run the full suite",
    "No change of .bee/config.json, no merge, push, release or install",
    "No new quota, stress test, test layer or direct channel between workers"
   ],
   "owner_words": [
    "Đợt 1C · Hội tụ qua Lead. Lead chuyển tiếp trên đường hiện có. Một lượt nghiệm thu gắn với cell sản phẩm và cell kiểm, lưu bền trong trace dưới khóa cập nhật cell. Nối lại, đổi job, đổi người hoặc sửa commit không tạo lượt mới. Chỉ Lead mở lượt mới, phải ghi lý do, không tự mở khi chạm trần. Khử tin lặp theo nội dung và lượt. Chỉ tính vòng khi Auditor đánh giá lại bản sửa mới, không lặp phản đối nếu thiếu bằng chứng mới. Nếu chỉ tranh luận mà không có thay đổi hoặc căn cứ mới thì chuyển Lead ngay. Ghi một trạng thái bất đồng duy nhất, cho phép gửi lại thông báo. Chặn nghiệm thu cho tới khi có phán quyết. Áp dụng quy tắc ba vòng và điều kiện dừng bên dưới.",
    "Một vòng là một nhóm phát hiện có căn cứ, phản hồi hoặc bản sửa của Implementer và lần Auditor đánh giá lại. Bee đếm tối đa ba vòng mỗi cặp trong cùng lượt nghiệm thu, không đặt lại khi sửa commit hoặc nối phiên. Tin lặp không tăng vòng. Dừng sớm khi bế tắc, vượt phạm vi, mất phiên không khôi phục được hoặc hết ngân sách. Sau vòng ba chưa thống nhất thì dừng và gửi Lead hai lập luận, bằng chứng và quyết định cần đưa ra. Không tự duyệt khi im lặng."
   ]
  },
  "behavior_change": true
 },
 {
  "id": "rov-4",
  "feature": "risk-owned-verification",
  "title": "Write the guidance and the knowledge of the three parts",
  "lane": "high-risk",
  "role": "writer",
  "deps": [
   "rov-1",
   "rov-2",
   "rov-3"
  ],
  "decisions": [
   "9aa21578-d0fc-41ee-9dba-20ffb396117a",
   "177a0e88-d530-41b5-9fae-28c25ebc1e0e",
   "ab6cbcba-bb14-4774-8774-cafe8b67fe91",
   "83f78c17-5b1f-4a12-853b-aeae3a2e5cd8",
   "b552cb90-fc67-41c5-8441-ec050b286cf4",
   "53a51af9-4dc0-44b0-9c6b-20fb02d6c05a",
   "d7b8d169-e474-4fd3-b76d-20c9a5402597"
  ],
  "files": [
   "packages/bee/LEADER.md",
   ".bee/LEADER.md",
   "packages/bee/playbooks/verb-shapes.md",
   ".bee/playbooks/verb-shapes.md",
   "skills/**",
   ".claude/skills/**",
   ".agents/skills/**",
   ".claude-plugin/skills/**",
   ".codex-plugin/skills/**",
   "docs/knowledge/**",
   "docs/history/risk-owned-verification/delivery.md",
   "docs/history/codex-harness-hardening/release-manifest.json"
  ],
  "read_first": [
   "docs/history/risk-owned-verification/CONTEXT.md",
   "packages/bee/LEADER.md",
   "skills/bee-swarming/references/execute.md",
   "skills/bee-swarming/references/worker-details.md",
   "skills/bee-planning/SKILL.md",
   "skills/bee-hive/references/gates-and-delegation.md",
   "docs/knowledge/areas/doctrine-layer/per-task-route-tester-pairing-and-proof-floors.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Change the sentences that are now wrong, in place, and add as little as possible. Places: the tester rule in packages/bee/LEADER.md (rule agents-never-zero-execution-workers: the risk of the final change owes the check, not the label), the Tester contract in execute.md, the tester paragraph of bee-planning SKILL.md, the advisor consult steps for a worker in worker-details.md (the worker asks the Leader, the Leader prepares the advisor), the judge-record row of verb-shapes.md with the new flags and cells acceptance, and one short text in execute.md on the pass: who relays, when a round counts, what the Leader owes on a dispute. Say that the Leader can split the check in two cells, test and review, when the risk is high. Update the knowledge pages per-task-route-tester-pairing-and-proof-floors, cells-completion-judge-and-archive and prompt-files-and-learned-context; change the description lines that say the lane decides. Render the copies with the repo command (bee dev regen from the program of this worktree, and dev release-manifest --write); change only files of this worktree. Write delivery.md in docs/history for this feature: what changed, the commits, how to go back (git revert of the commits in reverse order, or drop the branch; old cells are not changed), and what is not proven. Leave the measured numbers to the Leader, who adds them.",
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test repository_text_rules --test rule_index_parity --test skill_command_refs --test pointer_integrity && bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- dev release-manifest --check",
  "must_haves": {
   "why": "Guidance that still says the lane decides would make each Leader open a tester by label.",
   "truths": [
    "No guidance text says that the standard label alone asks for a tester",
    "No guidance text tells a worker to open an advisor agent",
    "Each new flag in the text exists in the help of the program",
    "The copies equal their source"
   ],
   "out_of_scope": [
    "A change of program code",
    "Parts of PRD v4.2 that belong to a later phase"
   ],
   "prohibitions": [
    "No code comments in any language",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run the full suite",
    "No change of .bee/config.json, no merge, push, release or install",
    "No new quota, stress test, test layer or direct channel between workers"
   ],
   "owner_words": [
    "Đợt 1A · Giao việc. Kiểm tra điều kiện session-learning trước khi dùng owner_words. Không bật thu thập rộng để lấy lời gốc. Dùng lại trường lời gốc, phạm vi, tiêu chí và phản đối. Chỉ trích phần liên quan đã loại bí mật, đánh dấu chỗ lược, tách lời chủ và diễn giải, không có bản gốc thì ghi rõ. Cách làm là gợi ý trừ ràng buộc có nguồn. open_choices trống cho phép tự chọn cách làm trong giới hạn. Worker có thể đề nghị cách đơn giản hơn. Không tự mở agent.",
    "Đợt 1B · Kiểm chứng. Giữ high-risk. Chỉ nới standard trong cùng thay đổi với điều kiện kiểm được bằng máy. Xét hợp file khai báo và file thực tế thay đổi với diff cuối từ mốc tin cậy. Bao phủ cả hook, guard, proof, quyền và dữ liệu ngoài vùng migration, schema, release. Mức tối thiểu do rủi ro áp dụng bất kể nhãn. Thiếu dữ liệu, không rõ tác động hoặc không chứng minh được rủi ro thấp thì giữ kiểm độc lập. Không cho tự hạ mức qua sửa cấu hình. Giữ ID test và khả năng đọc cell cũ, kể cả archive. Auditor là tên trách nhiệm trên ghế Tester. Reviewer chỉ đọc vẫn giữ nguyên quyền. Nếu Auditor thay test thì cần người độc lập đọc thay đổi đó trước nghiệm thu.",
    "Đợt 1C · Hội tụ qua Lead. Lead chuyển tiếp trên đường hiện có. Một lượt nghiệm thu gắn với cell sản phẩm và cell kiểm, lưu bền trong trace dưới khóa cập nhật cell. Nối lại, đổi job, đổi người hoặc sửa commit không tạo lượt mới. Chỉ Lead mở lượt mới, phải ghi lý do, không tự mở khi chạm trần. Khử tin lặp theo nội dung và lượt. Chỉ tính vòng khi Auditor đánh giá lại bản sửa mới, không lặp phản đối nếu thiếu bằng chứng mới. Nếu chỉ tranh luận mà không có thay đổi hoặc căn cứ mới thì chuyển Lead ngay. Ghi một trạng thái bất đồng duy nhất, cho phép gửi lại thông báo. Chặn nghiệm thu cho tới khi có phán quyết. Áp dụng quy tắc ba vòng và điều kiện dừng bên dưới."
   ]
  },
  "behavior_change": false,
  "regen_obligation_ack": "The verify runs the same check with the program of this worktree, because .bee/bin/bee is absent there."
 },
 {
  "id": "rov-5",
  "feature": "risk-owned-verification",
  "title": "Check the three parts on the committed candidate through the real program",
  "lane": "high-risk",
  "role": "test",
  "deps": [
   "rov-1",
   "rov-2",
   "rov-3",
   "rov-4"
  ],
  "decisions": [
   "9aa21578-d0fc-41ee-9dba-20ffb396117a",
   "177a0e88-d530-41b5-9fae-28c25ebc1e0e",
   "ab6cbcba-bb14-4774-8774-cafe8b67fe91",
   "662e7f99-8e27-49bc-b9fa-9297fafa7ca5",
   "83f78c17-5b1f-4a12-853b-aeae3a2e5cd8",
   "b552cb90-fc67-41c5-8441-ec050b286cf4",
   "53a51af9-4dc0-44b0-9c6b-20fb02d6c05a",
   "d7b8d169-e474-4fd3-b76d-20c9a5402597"
  ],
  "files": [
   "docs/history/risk-owned-verification/reports/rov-5.md",
   "docs/history/risk-owned-verification/evidence/rov-5.txt"
  ],
  "read_first": [
   "docs/history/risk-owned-verification/CONTEXT.md",
   "packages/bee/prompts/worker-cell.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Write the risk list from CONTEXT.md and the diff before you read a report of an implementer. Then drive the program built from this worktree on a small made repository in .bee/tmp, never on the live store of this project, and never answer a gate of this project. Cases that the owner asks for: a small change and a guard change with the same tiny label, and the same pair as standard; an Auditor that agrees at once; a fault, a repair and a new check; a disagreement up to round three; the same record twice and from two processes at once; a restart (a new process and a new claim) in the middle of a pass; old evidence after a new commit; a secret in the owner request; a cell of the archive without the new stamp. Look also for a way around: a label change, a config change, a protected file that only the final diff shows, a second check cell that would start a new count, --override-judge. Save the output of the runs in the evidence file and your findings in the report. Change no product code and no test; describe a test that is missing instead. Return one judge-verdict/1 block for each of rov-1, rov-2 and rov-3.",
  "verify": "bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- cells acceptance --help",
  "must_haves": {
   "why": "The change decides who must check a change, so a person who did not write it must attack it.",
   "truths": [
    "Each case of the owner has an observed result with its command and output",
    "Each way around that was tried is named with its result",
    "A confirmed fault has a reproduction, the expected and the real result"
   ],
   "out_of_scope": [
    "The full suite",
    "A change of product code or tests"
   ],
   "prohibitions": [
    "No code comments in any language",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run the full suite",
    "No change of .bee/config.json, no merge, push, release or install",
    "No new quota, stress test, test layer or direct channel between workers"
   ],
   "owner_words": [
    "Đợt 1B · Kiểm chứng. Giữ high-risk. Chỉ nới standard trong cùng thay đổi với điều kiện kiểm được bằng máy. Xét hợp file khai báo và file thực tế thay đổi với diff cuối từ mốc tin cậy. Bao phủ cả hook, guard, proof, quyền và dữ liệu ngoài vùng migration, schema, release. Mức tối thiểu do rủi ro áp dụng bất kể nhãn. Thiếu dữ liệu, không rõ tác động hoặc không chứng minh được rủi ro thấp thì giữ kiểm độc lập. Không cho tự hạ mức qua sửa cấu hình. Giữ ID test và khả năng đọc cell cũ, kể cả archive. Auditor là tên trách nhiệm trên ghế Tester. Reviewer chỉ đọc vẫn giữ nguyên quyền. Nếu Auditor thay test thì cần người độc lập đọc thay đổi đó trước nghiệm thu.",
    "Đợt 1C · Hội tụ qua Lead. Lead chuyển tiếp trên đường hiện có. Một lượt nghiệm thu gắn với cell sản phẩm và cell kiểm, lưu bền trong trace dưới khóa cập nhật cell. Nối lại, đổi job, đổi người hoặc sửa commit không tạo lượt mới. Chỉ Lead mở lượt mới, phải ghi lý do, không tự mở khi chạm trần. Khử tin lặp theo nội dung và lượt. Chỉ tính vòng khi Auditor đánh giá lại bản sửa mới, không lặp phản đối nếu thiếu bằng chứng mới. Nếu chỉ tranh luận mà không có thay đổi hoặc căn cứ mới thì chuyển Lead ngay. Ghi một trạng thái bất đồng duy nhất, cho phép gửi lại thông báo. Chặn nghiệm thu cho tới khi có phán quyết. Áp dụng quy tắc ba vòng và điều kiện dừng bên dưới.",
    "Auditor chặn khi có lỗi tái hiện, vi phạm yêu cầu có căn cứ, vi phạm quyền hoặc an toàn dữ liệu. Nêu bằng chứng và tác động. Sở thích code, refactor tùy chọn, giả thuyết hiếm chưa có căn cứ chỉ góp ý."
   ]
  },
  "behavior_change": false
 }
]
```
