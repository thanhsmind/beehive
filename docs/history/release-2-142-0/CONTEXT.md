# Release 2.142.0 — Context

**Feature slug:** release-2-142-0
**Date:** 2026-12-31
**Scope:** Tiny (release execution)
**Domain types:** RUN

## What was asked

The owner said on 2026-12-31: «Báo leader Beehive cho tester độc lập kiểm tra nốt, nếu ổn thì merge về main, push lên release luôn rồi dọn sạch worktree.» The request also asks to merge, to push main, to tag and to publish under the usual rule, and says that no second approval is necessary.

## What will be done

Publish 2.142.0 from `main` through `scripts/release.sh --wait-ci`, under an authorized deployment dispatch.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | The release runs only through `scripts/release.sh 2.142.0 --wait-ci` under an authorized deployment dispatch, with the affected tests and the live smoke (no `--no-test`). The tag is made only after CI and Windows are green on the release commit. It is done only when the script prints its final `OK`. | 2d236275 |
| C1 | The published v2.142.0 is public and Latest, carries the two Linux files, the Windows file and SHA256SUMS, the tag is on origin at the release commit, both manifests report 2.142.0, and CI and Windows ended green on that commit before the tag; a test-role cell checks it read-only and names each macOS file as it is. | fed83f80 |

## Why 2.142.0

The released version is 2.141.0. This release changes how a cell closes and when the hats answer. Repo precedent gives a change of the visible surface a minor number.

## What this release holds

- `hat-once` part A: a cell closes on its proof, also when it is silent about principles.
- `hat-once` part B: the hats answer one time, after the sketch and before the solution. No other round opens by itself.
- `main` also holds the bookkeeping commits of the 2.141.0 release that were not pushed.

## Read set

<!-- bee:no-read-set: release execution; the only reads are scripts/release.sh and the previous release lane -->
