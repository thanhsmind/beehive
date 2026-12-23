# Release 2.136.0 — Context

**Feature slug:** release-2-136-0
**Date:** 2026-12-23
**Scope:** Tiny (release execution)
**Domain types:** RUN

## What was asked

The owner asked on 2026-12-23 (request sup-20261223-4cdb) for a release that carries the fix `paseo-nested-worktree-cwd`, and said to treat OpenCode as not supported at this stage.

## What will be done

Publish 2.136.0 from `main` through `scripts/release.sh`, under an authorized deployment dispatch, as `release-2-135-0` did.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | The release runs only through `scripts/release.sh 2.136.0` under an authorized deployment dispatch, with the declared test path and the live smoke (no `--no-test`). It is done only when the script prints its final `OK`. | 561b87cb |
| C1 | The published v2.136.0 carries the binaries and SHA256SUMS, the tag is on origin, and both manifests report 2.136.0; a test-role cell checks it read-only. | 8c20a952 |

OpenCode support stays parked (decision `8c2fe638`). The 16 OpenCode contract tests stay ignored, so the release needs no pinned OpenCode version.

## Why 2.136.0

The released version is 2.135.0. Main gained the `verify-results` feature, the knowledge upkeep and the `paseo-nested-worktree-cwd` fix. A behavior change moves the minor number.

## Read set

<!-- bee:no-read-set: release execution; the only reads are scripts/release.sh and the previous release lane -->
