# Release 2.137.0 — Context

**Feature slug:** release-2-137-0
**Date:** 2026-12-24
**Scope:** Tiny (release execution)
**Domain types:** RUN

## What was asked

The owner approved the push of `main` and the release of the version without OpenCode on 2026-12-24 (request sup-20261224-71bf). The release waits for green CI and green Windows on `main`. The approval also accepts the removal of OpenCode. The release holds `remove-opencode`, `install-link-safe` and `release-regen-build`.

## What will be done

Publish 2.137.0 from `main` through `scripts/release.sh`, under an authorized deployment dispatch, as `release-2-136-2` did.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | The release runs only through `scripts/release.sh 2.137.0` under an authorized deployment dispatch, with the declared test path and the live smoke (no `--no-test`). It is done only when the script prints its final `OK`. | 7211271a |
| C1 | The published v2.137.0 carries the binaries and SHA256SUMS, the tag is on origin, and both manifests report 2.137.0; a test-role cell checks it read-only. | 27445d1c |

## Why 2.137.0

The released version is 2.136.2. Main lost one runtime, OpenCode. A project sees this change: the runtime option is gone, and an upgrade removes the unchanged OpenCode files. Repo precedent gives a change of the visible surface a minor number. A patch number would hide the removal.

## Read set

<!-- bee:no-read-set: release execution; the only reads are scripts/release.sh and the previous release lane -->
