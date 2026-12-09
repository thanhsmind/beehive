# Release 2.130.0 — Context

**Feature slug:** release-2-130-0
**Date:** 2026-12-09
**Scope:** Tiny (release execution)
**Domain types:** RUN

## What was asked

The owner said on 2026-12-09 (request sup-20261209-8aa6, follow-up 2): "release bản mới rồi báo waggledance upgrade toàn bộ project khác". The release ships current main. The upgrade of the other projects runs after the release, through `waggledance bee upgrade`.

## What will be done

Publish 2.130.0 from `main` through the one sanctioned command, under an authorized deployment dispatch, exactly as `release-2-125-0` did. The release class playbook is `skills/bee-planning/playbooks/release.md`.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | The release runs only through `scripts/release.sh` under an authorized deployment dispatch, with the declared test path (clippy `-D warnings`, then the cargo suite) and the live smoke (no `--no-test`), the CI-pinned opencode 1.18.16 first on PATH and a private CARGO_TARGET_DIR; it is done only when the script prints its final `OK`. | 9358d256 |
| C1 | The published v2.130.0 carries the binaries and SHA256SUMS, the tag is on origin, and both manifests report 2.130.0; a test-role cell checks it read-only. | be40cb0f |

## Why 2.130.0

The released version is 2.129.0. Since then main gained supervisor-session-role and supervisor-small-model (the supervisor role and its short playbook `.bee/playbooks/supervisor.md`), opencode-250-registry (the opencode 2.5.0 guard map and resolver), leader-waggledance-hold, nightly-product-drive, handoff-done-follow-up and four knowledge upkeep passes.

## Read set

<!-- bee:no-read-set: release execution; the only reads are scripts/release.sh and the previous release lane -->
