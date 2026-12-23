# Release 2.136.1 — Context

**Feature slug:** release-2-136-1
**Date:** 2026-12-23
**Scope:** Tiny (release execution)
**Domain types:** RUN

## What was asked

The owner agreed on 2026-12-23 (request sup-20261223-e94d) to fix three upgrade defects and to release a patch when all three are proven.

## What will be done

Publish 2.136.1 from `main` through `scripts/release.sh`, under an authorized deployment dispatch, as `release-2-136-0` did.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | The release runs only through `scripts/release.sh 2.136.1` under an authorized deployment dispatch, with the declared test path and the live smoke (no `--no-test`). It is done only when the script prints its final `OK`. | cc4328ed |
| C1 | The published v2.136.1 carries the binaries and SHA256SUMS, the tag is on origin, and both manifests report 2.136.1; a test-role cell checks it read-only. | 60638881 |

OpenCode support stays parked (decision `8c2fe638`). The 16 OpenCode contract tests stay ignored, so the release needs no pinned OpenCode version.

## Why 2.136.1

The released version is 2.136.0. Main gained the `onboard-upgrade-safety` fixes only. A set of fixes moves the patch number.

## Read set

<!-- bee:no-read-set: release execution; the only reads are scripts/release.sh and the previous release lane -->
