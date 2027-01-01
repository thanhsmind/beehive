# Release 2.147.0 — Context

**Feature slug:** release-2-147-0
**Date:** 2027-01-02
**Scope:** Tiny (release execution)
**Domain types:** RUN

## What was asked

The owner said on 2027-01-02, through the supervisor: «Anh Thành vừa DUYỆT chính thức hoàn tất PRD v4.1 của repo này, MERGE về main, PUSH origin và RELEASE luôn, thay giới hạn cũ [...] push và phát hành bản kế tiếp theo quy trình repo, theo tới CI và tài sản release thành công. Xác minh remote main/tag, SHA, URL release, CI, artifacts và báo giới hạn.» The next version follows the rule of this repository (v4.1 is the PRD).

## What will be done

Publish 2.147.0 from `main` through `scripts/release.sh 2.147.0 --wait-ci` under an authorized deployment dispatch.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | The release runs only through `scripts/release.sh 2.147.0 --wait-ci` under an authorized deployment dispatch, with the affected tests and the live smoke. The tag is made only after CI and Windows are green on the release commit. It is done only when the script prints its final `OK`. | 7b9a183f |
| C1 | The published v2.147.0 is public and Latest, carries the two Linux files, the Windows file and SHA256SUMS, the tag is on origin at the release commit, both manifests report 2.147.0, and CI and Windows end green on that commit; a test-role cell checks it read-only and names each macOS file as it is. | 2277aa68 |

## Why 2.147.0

The released version is 2.146.0. This release changes the text that each session gets at its start and on each prompt, adds the preamble layer `backlog`, and adds fields to `bee orient --json`. Repo precedent gives a change of the visible surface a minor number.

## What this release holds

- `scoped-leader-context`, merged at `d85ab644c` and `a6f8aaaf8`.

## Read set

<!-- bee:no-read-set: release execution; the only reads are scripts/release.sh and the previous release lane -->
