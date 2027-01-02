# Release 2.149.0 — Context

**Feature slug:** release-2-149-0
**Date:** 2027-01-02
**Scope:** Tiny (release execution)
**Domain types:** RUN

## What was asked

The owner said on 2027-01-02, through the supervisor: «Hoàn tất tới cùng: merge cả nhánh vào main, push, theo CI và xử lý lỗi liên quan, release chính thức, cài dùng luôn Beehive trên Lenovo. Xác minh commit remote/tag, release assets, binary và harness thực sự dùng trong phiên mới. Báo bằng chứng, phạm vi cài và giới hạn còn lại. Không đụng thay đổi ngoài phạm vi.»

## What will be done

Publish 2.149.0 from `main` through `scripts/release.sh 2.149.0 --wait-ci` under an authorized deployment dispatch, then install the published program in this checkout.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | The release runs only through `scripts/release.sh 2.149.0 --wait-ci` under an authorized deployment dispatch, with the affected tests and the live smoke. The tag is made only after CI and Windows are green on the release commit. It is done only when the script prints its final `OK`. | da3571f9 |
| C1 | The published v2.149.0 is public and Latest, carries the two Linux files, the Windows file and SHA256SUMS, the tag is on origin at the release commit, both manifests report 2.149.0, and CI and Windows end green on that commit; a test-role cell checks it read-only and names each macOS file as it is. | 3b033be7 |

## Why 2.149.0

The released version is 2.148.0. This release changes which page work owes the independent check, lets `bee cells add` take two kinds of cell with no new gate, and adds the refusal `PLAN_CHANGED_AFTER_APPROVAL`. Repo precedent gives a change of the visible surface a minor number.

## What this release holds

- `verify-gap-repair`, merged at `5c0c5c5b8`.

## Read set

<!-- bee:no-read-set: release execution; the only reads are scripts/release.sh and the previous release lane -->
