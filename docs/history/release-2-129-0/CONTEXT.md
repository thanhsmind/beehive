# Release 2.129.0 — Context

**Feature slug:** release-2-129-0
**Date:** 2026-12-05
**Scope:** Tiny (release execution)
**Domain types:** RUN

## What was asked

The owner said on 2026-12-05, after the paseo-019-leverage merge: "Push code rồi release". The release ships current main.

## What will be done

Publish 2.129.0 from `main` through the one sanctioned command, under an authorized deployment dispatch, exactly as `release-2-125-0` did. The release class playbook is `skills/bee-planning/playbooks/release.md`.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | The release runs only through `scripts/release.sh` under an authorized deployment dispatch, with the declared test path (clippy `-D warnings`, then the cargo suite) and the live smoke (no `--no-test`), the CI-pinned opencode 1.18.16 first on PATH and a private CARGO_TARGET_DIR; it is done only when the script prints its final `OK`. | 77c9b6e4 |
| C1 | The published v2.129.0 carries the binaries and SHA256SUMS, the tag is on origin, and both manifests report 2.129.0; a test-role cell checks it read-only. | 4e92afe7 |

## Why 2.129.0

The released version is 2.128.0. Since then main gained knowledge-upkeep-dec05 and paseo-019-leverage (the Paseo 0.19 facts in the-paseo-channel.md, and the Paseo worker tool rules).

## Read set

<!-- bee:no-read-set: release execution; the only reads are scripts/release.sh and the previous release lane -->
