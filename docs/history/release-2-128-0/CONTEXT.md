# Release 2.128.0 — Context

**Feature slug:** release-2-128-0
**Date:** 2026-12-05
**Scope:** Tiny (release execution)
**Domain types:** RUN

## What was asked

The owner said on 2026-12-05, after accepting agent-text-checks: "Ok rồi push code rồi release". The release ships current main.

## What will be done

Publish 2.128.0 from `main` through the one sanctioned command, under an authorized deployment dispatch, exactly as `release-2-125-0` did. The release class playbook is `skills/bee-planning/playbooks/release.md`.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | The release runs only through `scripts/release.sh` under an authorized deployment dispatch, with the declared test path (clippy `-D warnings`, then the cargo suite) and the live smoke (no `--no-test`), the CI-pinned opencode 1.18.16 first on PATH and a private CARGO_TARGET_DIR; it is done only when the script prints its final `OK`. | b78c02a4 |
| C1 | The published v2.128.0 carries the binaries and SHA256SUMS, the tag is on origin, and both manifests report 2.128.0; a test-role cell checks it read-only. | 1878ed10 |

## Why 2.128.0

The released version is 2.127.0. Since then main gained stop-hook-citation-parse, stop-source-path-token and agent-text-checks (stale doctrine claims fixed; knowledge check ratchet, dead code path and unknown area findings, a skill command reference check, a recursive spec fence, and the review head in reviewer briefs).

## Read set

<!-- bee:no-read-set: release execution; the only reads are scripts/release.sh and the previous release lane -->
