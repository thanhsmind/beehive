# Release 2.146.0 — Context

**Feature slug:** release-2-146-0
**Date:** 2027-01-01
**Scope:** Tiny (release execution)
**Domain types:** RUN

## What was asked

The owner said on 2027-01-01, through the supervisor: «Anh Thành chính thức duyệt triển khai đến cuối, MERGE về main, PUSH origin và RELEASE luôn feature risk-based-verification của PRD v4.0, thay chỉ thị chưa merge/release trước.» The request names the next version by the rule of this repository (v4.0 is the PRD), `scripts/release.sh --wait-ci`, and a check of CI, Windows, the live smoke, the program, the tag, GitHub Latest, the files and their checksums.

## What will be done

Publish 2.146.0 from `main` through `scripts/release.sh 2.146.0 --wait-ci` under an authorized deployment dispatch.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | The release runs only through `scripts/release.sh 2.146.0 --wait-ci` under an authorized deployment dispatch, with the affected tests and the live smoke. The tag is made only after CI and Windows are green on the release commit. It is done only when the script prints its final `OK`. | d8c73fc2 |
| C1 | The published v2.146.0 is public and Latest, carries the two Linux files, the Windows file and SHA256SUMS, the tag is on origin at the release commit, both manifests report 2.146.0, and CI and Windows end green on that commit; a test-role cell checks it read-only and names each macOS file as it is. | c1da0b61 |

## Why 2.146.0

The released version is 2.145.0. This release adds `bee test --cell`, `bee worktree caches` and `bee upkeep verification`, and a cap with `green:unit` now needs a run record. Repo precedent gives a change of the visible surface a minor number.

## What this release holds

- `risk-based-verification`, merged at `7b60808ff`.
- `rbv-windows-fixtures`, merged at `f271065a3`: the unit tests of the first one also pass on Windows.

## Read set

<!-- bee:no-read-set: release execution; the only reads are scripts/release.sh and the previous release lane -->
