# Release 2.124.0 — Context

**Feature slug:** release-2-124-0
**Date:** 2026-11-29
**Scope:** Tiny (release execution)
**Domain types:** RUN

## What was asked

The owner asked to package everything as the shipped bee standard so it
can roll out everywhere, with nothing kept only in private notes, and
approved a broad rollout.

## What will be done

Publish 2.124.0 from `main` through the one sanctioned command, under an
authorized deployment dispatch, exactly as `release-2-123-0` did. The
release class playbook is `skills/bee-planning/playbooks/release.md`.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | The release runs only through `scripts/release.sh` under an authorized deployment dispatch, with the declared test path (clippy `-D warnings`, then the cargo suite) and the live smoke (no `--no-test`), the CI-pinned opencode 1.18.16 first on PATH and a private CARGO_TARGET_DIR; it is done only when the script prints its final `OK`. | cc7cce4c |
| C1 | The published v2.124.0 carries the binaries and SHA256SUMS, the tag is on origin, and both manifests report 2.124.0; a test-role cell checks it read-only. | f251ea77 |

## Why 2.124.0

The released version is 2.123.0. Since then main gained
ship-host-standard (generic leader rules, verb know-how in refusal FIX
lines, the shipped verb-shapes playbook, the host CLAUDE.md dispatch
section), plan-tester-pairing, windows-runtime-tests,
windows-test-build-2 and knowledge-upkeep-nov26c.

## Read set

<!-- bee:no-read-set: release execution; the only reads are scripts/release.sh and the previous release lane -->
