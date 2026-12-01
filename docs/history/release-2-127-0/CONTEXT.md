# Release 2.127.0 — Context

**Feature slug:** release-2-127-0
**Date:** 2026-12-01
**Scope:** Tiny (release execution)
**Domain types:** RUN

## What was asked

The owner ordered on 2026-12-01 to decouple knowledge and verify upkeep from release, then release. The release ships current main.

## What will be done

Publish 2.127.0 from `main` through the one sanctioned command, under an authorized deployment dispatch, exactly as `release-2-125-0` did. The release class playbook is `skills/bee-planning/playbooks/release.md`.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | The release runs only through `scripts/release.sh` under an authorized deployment dispatch, with the declared test path (clippy `-D warnings`, then the cargo suite) and the live smoke (no `--no-test`), the CI-pinned opencode 1.18.16 first on PATH and a private CARGO_TARGET_DIR; it is done only when the script prints its final `OK`. | b78c02a4 |
| C1 | The published v2.127.0 carries the binaries and SHA256SUMS, the tag is on origin, and both manifests report 2.127.0; a test-role cell checks it read-only. | 1878ed10 |

## Why 2.127.0

The released version is 2.126.0. Since then main gained upkeep-release-decoupled (a new release tag no longer makes the knowledge or verify upkeep item due; `bee upkeep due` reports `release_since_last_run` under info only) and three knowledge-upkeep corrections to herding and hook concepts.

## Read set

<!-- bee:no-read-set: release execution; the only reads are scripts/release.sh and the previous release lane -->
