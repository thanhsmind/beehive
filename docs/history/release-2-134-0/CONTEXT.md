# Release 2.134.0 — Context

**Feature slug:** release-2-134-0
**Date:** 2026-12-13
**Scope:** Tiny (release execution)
**Domain types:** RUN

## What was asked

The owner said on 2026-12-13: use waggledance this one time to finish the platform work, then release a new version; the new version runs fully by the new rules. The platform work is the `own-project-handoff` feature, merged at `c2202df32` and closed.

## What will be done

Publish 2.134.0 from `main` through the one sanctioned command, under an authorized deployment dispatch, exactly as `release-2-132-1` did. The release class playbook is `skills/bee-planning/playbooks/release.md`.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | The release runs only through `scripts/release.sh 2.134.0` under an authorized deployment dispatch, with the declared test path (clippy `-D warnings`, then the cargo suite) and the live smoke (no `--no-test`), the CI-pinned opencode 1.18.16 first on PATH and a private CARGO_TARGET_DIR. It is done only when the script prints its final `OK`. | 11d050b7 |
| C1 | The published v2.134.0 carries the binaries and SHA256SUMS, the tag is on origin, and both manifests report 2.134.0; a test-role cell checks it read-only. | c818da39 |

## Why 2.134.0

The released version is 2.133.0. Since then main gained two merges: xia-temp-clone and xia-temp-rollout. The cross-project guard now allows a plain git clone under the system temp dir, and the xia skill, the shared playbook and the guard refusal teach that route. A behavior change moves the minor number.

## Read set

<!-- bee:no-read-set: release execution; the only reads are scripts/release.sh and the previous release lane -->
