# Release 2.136.2 — Context

**Feature slug:** release-2-136-2
**Date:** 2026-12-23
**Scope:** Tiny (release execution)
**Domain types:** RUN

## What was asked

The owner approved the release of bee 2.136.2 on 2026-12-23 (request sup-20261223-71c4). The release holds `keep-edited-skills`, `paseo-live-count` and `paseo-0224-support`.

## What will be done

Publish 2.136.2 from `main` through `scripts/release.sh`, under an authorized deployment dispatch, as `release-2-136-1` did.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | The release runs only through `scripts/release.sh 2.136.2` under an authorized deployment dispatch, with the declared test path and the live smoke (no `--no-test`). It is done only when the script prints its final `OK`. | fcfe27c0 |
| C1 | The published v2.136.2 carries the binaries and SHA256SUMS, the tag is on origin, and both manifests report 2.136.2; a test-role cell checks it read-only. | 4a5e4ce1 |

OpenCode support stays parked (decision `8c2fe638`). The 16 OpenCode contract tests stay ignored, so the release needs no pinned OpenCode version.

## Why 2.136.2

The released version is 2.136.1. Main gained one upgrade fix and two Paseo fixes. A set of fixes moves the patch number.

## Read set

<!-- bee:no-read-set: release execution; the only reads are scripts/release.sh and the previous release lane -->
