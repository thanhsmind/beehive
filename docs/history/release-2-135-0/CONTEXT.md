# Release 2.135.0 — Context

**Feature slug:** release-2-135-0
**Date:** 2026-12-17
**Scope:** Tiny (release execution)
**Domain types:** RUN

## What was asked

The owner said on 2026-12-17: approve uat, merge, push, then release. The platform work is the `own-project-supervisor` feature, merged at `6caaa9625` and closed.

## What will be done

Publish 2.135.0 from `main` through the one sanctioned command, under an authorized deployment dispatch, exactly as `release-2-134-0` did. The release class playbook is `skills/bee-planning/playbooks/release.md`.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | The release runs only through `scripts/release.sh 2.135.0` under an authorized deployment dispatch, with the declared test path (clippy `-D warnings`, then the cargo suite) and the live smoke (no `--no-test`), the CI-pinned opencode 1.18.16 first on PATH and a private CARGO_TARGET_DIR. It is done only when the script prints its final `OK`. | be4f3b18 |
| C1 | The published v2.135.0 carries the binaries and SHA256SUMS, the tag is on origin, and both manifests report 2.135.0; a test-role cell checks it read-only. | b3b69802 |

## Why 2.135.0

The released version is 2.134.0. Since then main gained one merge: own-project-supervisor. A session the human opens in a project other than waggledance is that project's supervisor when Paseo is reachable, and the new `bee lead` verbs open and talk to the project's leaders. A behavior change moves the minor number.

## Read set

<!-- bee:no-read-set: release execution; the only reads are scripts/release.sh and the previous release lane -->
