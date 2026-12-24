# Release 2.138.0 — Context

**Feature slug:** release-2-138-0
**Date:** 2026-12-24
**Scope:** Tiny (release execution)
**Domain types:** RUN

## What was asked

The owner wrote on 2026-12-24: "3 phát hành rồi báo waggledance upgrade toàn bộ project". Item 3 is the push of `main` and the release of the new bee version (request sup-20261224-2892). The approval also accepts the feature `deep-verify-stage`, which this release holds.

## What will be done

Publish 2.138.0 from `main` through `scripts/release.sh`, under an authorized deployment dispatch. This is the first real run of the new flow: affected tests, no CI wait, no macOS wait. The supervisor asks waggledance for the upgrade of all projects after the report.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | The release runs only through `scripts/release.sh 2.138.0` under an authorized deployment dispatch, with the affected tests and the live smoke (no `--no-test`). It waits for the publish job only. It is done only when the script prints its final `OK`. | eddbaa8e |
| C1 | The published v2.138.0 is public and Latest, carries the two Linux files, the Windows file and SHA256SUMS, the tag is on origin, and both manifests report 2.138.0; a test-role cell checks it read-only and names each macOS file and CI run as it is. | 9bd98675 |

## Why 2.138.0

The released version is 2.137.0. This release adds `bee test --affected`, `bee deep-verify` and the skill `bee-deep-verify`. Repo precedent gives a change of the visible surface a minor number.

## Deep verify baseline

The baseline was written before the tag, with the build of the branch. So the risk mark is at v2.137.0, and the risky code of this release waits for the first deep run. A baseline after the tag would skip it.

## Read set

<!-- bee:no-read-set: release execution; the only reads are scripts/release.sh and the previous release lane -->
