# Release 2.126.0 — Context

**Feature slug:** release-2-126-0
**Date:** 2026-12-01
**Scope:** Tiny (release execution)
**Domain types:** RUN

## What was asked

The owner ordered on 2026-12-01 to move every rule in this project's memory into the framework, then release. The release ships current main.

## What will be done

Publish 2.126.0 from `main` through the one sanctioned command, under an authorized deployment dispatch, exactly as `release-2-125-0` did. The release class playbook is `skills/bee-planning/playbooks/release.md`.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | The release runs only through `scripts/release.sh` under an authorized deployment dispatch, with the declared test path (clippy `-D warnings`, then the cargo suite) and the live smoke (no `--no-test`), the CI-pinned opencode 1.18.16 first on PATH and a private CARGO_TARGET_DIR; it is done only when the script prints its final `OK`. | 9c93c1f3 |
| C1 | The published v2.126.0 carries the binaries and SHA256SUMS, the tag is on origin, and both manifests report 2.126.0; a test-role cell checks it read-only. | fb979730 |

## Why 2.126.0

The released version is 2.125.0. Since then main gained memory-guard-set-coverage (session-start snapshot judge for memory notes, the Stop citation fixes) and memory-scan-project-scope (the memory-note scans cover only the session's own project).

## Read set

<!-- bee:no-read-set: release execution; the only reads are scripts/release.sh and the previous release lane -->
