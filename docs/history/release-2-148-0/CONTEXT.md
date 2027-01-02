# Release 2.148.0 — Context

**Feature slug:** release-2-148-0
**Date:** 2027-01-02
**Scope:** Tiny (release execution)
**Domain types:** RUN

## What was asked

The owner said on 2027-01-02, through the supervisor: «Anh Thành vừa duyệt thay thế giới hạn trước: hoàn tất PRD 4.2 đợt 1 trong repo beehive trên Lenovo, theo sát tự xử lý tới xong, so context trước/sau rồi merge về main, push, release và cài dùng luôn. CHỈ đợt 1. [...] xác minh remote main, tag, CI, assets, checksum, đường dẫn và phiên bản thực dùng, smoke nhẹ. Cài cả binary và cập nhật harness theo quy trình, xác minh phiên mới.» The next version follows the rule of this repository (v4.2 is the PRD).

## What will be done

Publish 2.148.0 from `main` through `scripts/release.sh 2.148.0 --wait-ci` under an authorized deployment dispatch.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | The release runs only through `scripts/release.sh 2.148.0 --wait-ci` under an authorized deployment dispatch, with the affected tests and the live smoke. The tag is made only after CI and Windows are green on the release commit. It is done only when the script prints its final `OK`. | ece25bd4 |
| C1 | The published v2.148.0 is public and Latest, carries the two Linux files, the Windows file and SHA256SUMS, the tag is on origin at the release commit, both manifests report 2.148.0, and CI and Windows end green on that commit; a test-role cell checks it read-only and names each macOS file as it is. | 8b1c7785 |

## Why 2.148.0

The released version is 2.147.0. This release changes which work owes the independent check, adds the verb `bee cells acceptance` and four flags of `bee cells judge-record`, and changes the brief of each worker. Repo precedent gives a change of the visible surface a minor number.

## What this release holds

- `risk-owned-verification`, merged at `ea1fb1e3d`.

## Read set

<!-- bee:no-read-set: release execution; the only reads are scripts/release.sh and the previous release lane -->
