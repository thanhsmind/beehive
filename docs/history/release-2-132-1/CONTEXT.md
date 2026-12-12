# Release 2.132.1 — Context

**Feature slug:** release-2-132-1
**Date:** 2026-12-13
**Scope:** Tiny (release execution)
**Domain types:** RUN

## What was asked

The owner said on 2026-12-13 (request sup-20261213-49fe): "Push code rồi release". The leader pushed main to origin (bbf80fb78..47eb775e6), and now releases current main.

## What will be done

Publish 2.132.1 from `main` through the one sanctioned command, under an authorized deployment dispatch, exactly as `release-2-132-0` did. The release class playbook is `skills/bee-planning/playbooks/release.md`.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | The release runs only through `scripts/release.sh 2.132.1` under an authorized deployment dispatch, with the declared test path (clippy `-D warnings`, then the cargo suite) and the live smoke (no `--no-test`), the CI-pinned opencode 1.18.16 first on PATH and a private CARGO_TARGET_DIR. It is done only when the script prints its final `OK`. | e7e55ee4 |
| C1 | The published v2.132.1 carries the binaries and SHA256SUMS, the tag is on origin, and both manifests report 2.132.1; a test-role cell checks it read-only. | 92e22715 |

## Why 2.132.1

The released version is 2.132.0. Since then main gained one merge: cite-shapes, a fix to the Stop citation check. A fix moves the patch number.

## Read set

<!-- bee:no-read-set: release execution; the only reads are scripts/release.sh and the previous release lane -->
