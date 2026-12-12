# Release 2.132.0 — Context

**Feature slug:** release-2-132-0
**Date:** 2026-12-12
**Scope:** Tiny (release execution)
**Domain types:** RUN

## What was asked

The owner said on 2026-12-12 (request sup-20261212-2f0b): "Ok đóng feature push code lên release". The leader closed own-project-leader, pushed main to origin, and now releases current main. The owner approved the gates for this request.

## What will be done

Publish 2.132.0 from `main` through the one sanctioned command, under an authorized deployment dispatch, exactly as `release-2-131-0` did. The release class playbook is `skills/bee-planning/playbooks/release.md`.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | The release runs only through `scripts/release.sh 2.132.0` under an authorized deployment dispatch, with the declared test path (clippy `-D warnings`, then the cargo suite) and the live smoke (no `--no-test`), the CI-pinned opencode 1.18.16 first on PATH and a private CARGO_TARGET_DIR. It is done only when the script prints its final `OK`. | 31261e9b |
| C1 | The published v2.132.0 carries the binaries and SHA256SUMS, the tag is on origin, and both manifests report 2.132.0; a test-role cell checks it read-only. | 9b7686dc |

## Why 2.132.0

The released version is 2.131.0. Since then main gained 20 merged features, among them own-project-leader, team-profiles, policy-ladder, talos-guards and the factory plan rounds. A new feature moves the minor number.

## Read set

<!-- bee:no-read-set: release execution; the only reads are scripts/release.sh and the previous release lane -->
