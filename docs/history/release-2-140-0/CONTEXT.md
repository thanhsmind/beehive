# Release 2.140.0 — Context

**Feature slug:** release-2-140-0
**Date:** 2026-12-26
**Scope:** Tiny (release execution)
**Domain types:** RUN

## What was asked

The owner wrote on 2026-12-26: "Đồng ý giữ lại câu đó, báo leader Beehive merge với nhánh Feature Map, kiểm tra lại rồi push và release luôn." The order also asks that CI and Windows are confirmed on the release commit before the publish.

## What will be done

Publish 2.140.0 from `main` through `scripts/release.sh --wait-ci`, under an authorized deployment dispatch.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | The release runs only through `scripts/release.sh 2.140.0 --wait-ci` under an authorized deployment dispatch, with the affected tests and the live smoke (no `--no-test`). The tag is made only after CI and Windows are green on the release commit. It is done only when the script prints its final `OK`. | bab5a37a |
| C1 | The published v2.140.0 is public and Latest, carries the two Linux files, the Windows file and SHA256SUMS, the tag is on origin at the release commit, both manifests report 2.140.0, and CI and Windows ended green on that commit before the tag; a test-role cell checks it read-only and names each macOS file as it is. | da1a0026 |

## Why 2.140.0

The released version is 2.139.0. This release adds `bee verify` and the proof order of v3.3. Repo precedent gives a change of the visible surface a minor number.

## What else this release holds

- `feature-map-dev`: the feature map as the source of verification.
- `agent-text-ablation`: shorter agent text, guards against stray text, release blocks, and `--wait-ci`.
- `main` also holds the merged features `close-accepted-features` and `ci-red-2-139`.

The owner ordered the merge and the release of the first two. This release does not record an acceptance for them.

## Read set

<!-- bee:no-read-set: release execution; the only reads are scripts/release.sh and the previous release lane -->
