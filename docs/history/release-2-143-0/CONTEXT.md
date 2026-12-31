# Release 2.143.0 — Context

**Feature slug:** release-2-143-0
**Date:** 2026-12-31
**Scope:** Tiny (release execution)
**Domain types:** RUN

## What was asked

The owner accepted `wt/prompt-shrink` at `515acf41a` on 2026-12-31 and said: «Merge push rồi releas». The request also asks to wait for CI, to check main, the tag, the GitHub release and the standard channel, to reuse valid proof, and to add no other work.

## What will be done

Push `main`, wait until CI and Windows are green on it, then publish 2.143.0 from `main` through `scripts/release.sh` under an authorized deployment dispatch.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | The release runs only through `scripts/release.sh 2.143.0` under an authorized deployment dispatch, with the affected tests and the live smoke (no `--no-test`). `main` is pushed first, and the run starts only after CI and Windows are green on that commit. It is done only when the script prints its final `OK`. | f16d9e65 |
| C1 | The published v2.143.0 is public and Latest, carries the two Linux files, the Windows file and SHA256SUMS, the tag is on origin at the release commit, both manifests report 2.143.0, and CI and Windows end green on that commit; a test-role cell checks it read-only and names each macOS file as it is. | 6124cdf3 |

## Why 2.143.0

The released version is 2.142.0. This release changes the text of most shipped skills, prompts, playbooks and guides. Repo precedent gives a change of the visible surface a minor number.

## What this release holds

- `prompt-shrink`: 234 instruction files go from 244,779 to 214,062 words. No duty, gate or limit left, and no runtime logic changed.
- `main` also holds bookkeeping commits of the bee store that were not pushed, with the lane record of `task-names`. The code of `wt/task-names` is not in it.

## Read set

<!-- bee:no-read-set: release execution; the only reads are scripts/release.sh and the previous release lane -->
