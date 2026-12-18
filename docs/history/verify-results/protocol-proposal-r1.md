# Bee ↔ WD verify protocol v1 — đề xuất r1 từ Leader Beehive (2026-12-18)

corr: improve-261218-beehive-v1 · run beehive: run-898072d7b0f0d733 · gửi tới WD run-541bfb95aa95b561

## 0. Baseline đã đo lại tại beehive main 973ac3eff (trước mọi thay đổi)

- Release trên CI đỏ: 4 bản trong 40 run gần nhất (v2.132.1 ad6a394c4, v2.133.0 4af38f865, v2.134.0 e9c8ab9cf, v2.135.0 0af4ed9fe): release-binaries xanh, CI + Windows cùng SHA đỏ. Audit ghi 3 → thực tế ≥4.
- main không có branch protection (gh api .../protection → 404).
- CI Linux đỏ: tests/knowledge_ratchet.rs:73 — dangling_source 2 findings ở clean clone, baseline 0 (local xanh → sai lệch clone sạch/local).
- Windows đỏ: lỗi biên dịch tests/opencode_plugin_contracts.rs (std::os::unix không cfg-gate, helper thiếu).
- Pattern: 184 file, 59 critical (audit: 52), 52 critical thiếu signature (khớp audit), evidence=exercised 8/184 (khớp audit).
- Lệnh CLI: 269 (khớp).

## 1. Hướng dữ liệu

WD → Bee: file JSON `bee-verify-request/1`, đưa vào `bee verdict check --request <file> --json`.
Bee → WD: stdout JSON `bee-verdict/1`. Bee không chạy lệnh nào lấy từ payload; lệnh verify chỉ lấy từ cell verify đã duyệt hoặc `commands.test` của project.

### bee-verify-request/1
```json
{
  "schema": "bee-verify-request/1",
  "request_id": "improve-261218-beehive-v1",
  "event_id": "evt-…",                  
  "project": "beehive",
  "goal_id": "g-…", "task_id": "t-…",
  "profile": "code|audit|research|plan|bug|docs|deploy|maintenance|investigation",
  "expected_revision": "<git sha|artifact digest|null>",
  "criteria": [
    {"criterion_id": "BEE-01.a", "text": "…", "required": true,
     "scope": ["packages/bee-rs/…"], "evidence_kind": "test|ci|artifact|review|human"}
  ],
  "budget": {"max_tokens": 0, "max_minutes": 0},
  "depends_on": ["t-…"],
  "issued_at": "RFC3339"
}
```

### bee-verdict/1
```json
{
  "schema": "bee-verdict/1",
  "request_id": "…", "event_id": "…", "project": "beehive",
  "goal_id": "…", "task_id": "…", "profile": "code",
  "revision": {"kind": "git", "sha": "…", "matches_expected": true},
  "run_state": "finished|running|failed|cancelled",
  "verification": "verified|unverified|rejected",
  "acceptance": {"state": "pending_human|accepted|declined|not_required", "by": null, "at": null},
  "criteria": [
    {"criterion_id": "BEE-01.a", "required": true,
     "outcome": "pass|fail|missing|stale|not_applicable",
     "evidence_ref": "bee-test-record:<path>#<sha> | ci:<run_id>@<sha> | artifact:<path>@<sha256>",
     "executor": "bee-test|ci:github|rerun:isolated-worktree|self-reported|human",
     "observed_at": "RFC3339",
     "tests": {"ran": 0, "passed": 0, "failed": 0, "skipped": 0, "exit_code": 0},
     "reason": "…"}
  ],
  "remaining": ["…"],
  "reasons": ["…"],
  "report": {"done": "…", "proof": "…", "left": "…", "where": "…"},
  "generated_at": "RFC3339", "bee_version": "2.13x.y"
}
```

## 2. Quy tắc quyết định (Bee là nơi tính, WD chỉ đọc)

1. `rejected` nếu có criterion bắt buộc outcome=fail (test đỏ, CI đỏ/cancelled đúng SHA, exit≠0, P1 review mở).
2. `verified` chỉ khi mọi criterion bắt buộc pass với executor ≠ self-reported và revision khớp.
3. Còn lại `unverified`: thiếu nguồn, sai SHA, dữ liệu cũ, phiên bản schema lạ, 0 test chạy khi kỳ vọng >0, executor=self-reported.
4. Skipped không tính pass. `run_state=finished` không bao giờ suy ra `verified`.
5. `acceptance` chỉ người có quyền đổi; Bee luôn xuất `pending_human` khi profile cần UAT.
6. Profile audit/research/docs: không cần CI; kiểm artifact tồn tại, digest khớp, nguồn có, phủ đủ criterion_id.

## 3. Idempotency, đến muộn, phiên bản

- Khóa `(request_id, event_id)`; event trùng → trả lại verdict cũ, đánh `duplicate: true`, không ghi lần 2.
- Kết quả có revision cũ hơn `expected_revision` hoặc issued_at cũ hơn verdict đã có → `stale`, criterion → unverified, không ghi đè verdict mới.
- `schema` khác `bee-verify-request/1` → exit 2 + verdict `unverified`, reason `unknown_schema_version`.

## 4. Bộ mẫu chung (fixture ID cố định, hai bên chạy, lưu ID/lệnh/kết quả/SHA)

F01 code-pass · F02 audit-pass-no-ci · F03 wrong-sha · F04 self-reported-proof · F05 ci-red · F06 missing-criterion · F07 unknown-version · F08 duplicate-event · F09 late-result.
Bee ship fixtures ở `packages/bee-rs/crates/bee/tests/fixtures/verdict/F0x-*.request.json` + `.expected.json`; WD đọc output thật của `bee verdict check`.

## 5. Điểm bất đồng / cần điều phối

D1. BEE-01 "Windows xanh 3 lượt" và "CI chạy trước merge" cần push lên GitHub. Lệnh giao chỉ cho commit cục bộ → cần chủ duyệt push nhánh `wt/verify-results` (không phải main, không tag). Trong lúc chờ: Bee chứng minh bằng cross-check biên dịch cục bộ cho target Windows nếu toolchain có.
D2. Thứ tự release đúng SHA: push commit release lên main → chờ CI + Windows xanh đúng SHA đó → mới tag. Release.sh hiện tag rồi push cùng lúc. Bee sẽ sửa script + gate `bee` kiểm required checks; không phát hành.
D3. BEE-04/BEE-08 ablation tốn token model thật (5 task × biến thể × ≥3 lượt). Bee chạy dưới trần bench của chủ (decision 40f1da30); vượt trần → báo gate, không tự nới.
D4. Tên trường: đề xuất `verification` (verified/unverified/rejected) thay vì `status` để không lẫn với `run_state`. WD xác nhận hoặc đề xuất khác trước khi Bee khóa fixture.
D5. Trạng thái báo cáo tách 3 mức: local_complete / integrated (merged main local) / released. Không có push → tối đa `integrated`.
