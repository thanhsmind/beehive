# Release 2.131.0 — Context

**Feature slug:** release-2-131-0
**Date:** 2026-12-10
**Scope:** Tiny (release execution)
**Domain types:** RUN

## What was asked

The owner said on 2026-12-10 (request sup-20261210-33ef): "push code release bản mới rồi báo waggledance update cho toàn bộ project đang dùng". The release ships current main. The supervisor sends the update notice to other projects only after the owner confirms that message.

## What will be done

Prepare 2.131.0 and run the release's own checks first. Stop before the publish step and ask the owner for the release gate. After the owner approves, publish 2.131.0 from `main` through the one sanctioned command, under an authorized deployment dispatch, exactly as `release-2-130-0` did. The release class playbook is `skills/bee-planning/playbooks/release.md`.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | The release runs only through `scripts/release.sh 2.131.0` under an authorized deployment dispatch, with the declared test path (clippy `-D warnings`, then the cargo suite) and the live smoke (no `--no-test`), the CI-pinned opencode 1.18.16 first on PATH and a private CARGO_TARGET_DIR. It starts only after the owner approves the release gate. It is done only when the script prints its final `OK`. | 426a446f |
| C1 | The published v2.131.0 carries the binaries and SHA256SUMS, the tag is on origin, and both manifests report 2.131.0; a test-role cell checks it read-only. | c2030984 |

## Why 2.131.0

The released version is 2.130.0. Since then main gained unhobble-harness (worker time limits in the herding brief, re-run ritual removal, and the agent text ratchet test) and one knowledge upkeep pass. A new feature moves the minor number.

## Read set

<!-- bee:no-read-set: release execution; the only reads are scripts/release.sh and the previous release lane -->
