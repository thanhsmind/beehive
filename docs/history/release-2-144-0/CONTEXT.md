# Release 2.144.0 — Context

**Feature slug:** release-2-144-0
**Date:** 2027-01-01
**Scope:** Tiny (release execution)
**Domain types:** RUN

## What was asked

The owner said on 2027-01-01: «Release rồi cài trên chính beehive rồi tiếp tục làm cà lấy số liệu đó để cải tiến». The request names the merge of `wt/harness-chores` at `991319ee6`, the push, the release 2.144.0 with `--wait-ci`, and the install of the published program in this checkout only.

## What will be done

Publish 2.144.0 from `main` through `scripts/release.sh 2.144.0 --wait-ci` under an authorized deployment dispatch.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | The release runs only through `scripts/release.sh 2.144.0 --wait-ci` under an authorized deployment dispatch, with the affected tests and the live smoke. The tag is made only after CI and Windows are green on the release commit. It is done only when the script prints its final `OK`. | 143cd911 |
| C1 | The published v2.144.0 is public and Latest, carries the two Linux files, the Windows file and SHA256SUMS, the tag is on origin at the release commit, both manifests report 2.144.0, and CI and Windows end green on that commit; a test-role cell checks it read-only and names each macOS file as it is. | 19e5e967 |

## Why 2.144.0

The released version is 2.143.0. This release changes what a worker prompt shows, how a finish takes its data and what a wave returns. Repo precedent gives a change of the visible surface a minor number.

## What this release holds

- `runtime-drift`: the supply-chain guard runs in the joined Claude hooks, and regen renders all Codex agents.
- `harness-chores`: a dependent cell sees the open items of its dependencies, a worker reports one time, and `orient` and a wave give true states.
- The code of `wt/task-names` is not in it.

## Read set

<!-- bee:no-read-set: release execution; the only reads are scripts/release.sh and the previous release lane -->
