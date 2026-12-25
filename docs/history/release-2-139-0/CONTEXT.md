# Release 2.139.0 — Context

**Feature slug:** release-2-139-0
**Date:** 2026-12-25
**Scope:** Tiny (release execution)
**Domain types:** RUN

## What was asked

The owner wrote on 2026-12-25: "Nghiệm thu push và release". This accepts the feature `harness-v32` and orders the push of `main` and the release of the new bee version.

## What will be done

Publish 2.139.0 from `main` through `scripts/release.sh`, under an authorized deployment dispatch.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | The release runs only through `scripts/release.sh 2.139.0` under an authorized deployment dispatch, with the affected tests and the live smoke (no `--no-test`). It waits for the publish job only. It is done only when the script prints its final `OK`. | 3f7f685a |
| C1 | The published v2.139.0 is public and Latest, carries the two Linux files, the Windows file and SHA256SUMS, the tag is on origin, and both manifests report 2.139.0; a test-role cell checks it read-only and names each macOS file and CI run as it is. | 1e9f1267 |

## Why 2.139.0

The released version is 2.138.0. This release adds `bee verdict` and the harness rules of v3.2. Repo precedent gives a change of the visible surface a minor number.

## What else this release holds

`main` also holds the features `remove-old-tests` and `behavior-acceptance`, which were merged before and not released. The owner has not accepted these two features by name. This release does not record an acceptance for them.

## Read set

<!-- bee:no-read-set: release execution; the only reads are scripts/release.sh and the previous release lane -->
