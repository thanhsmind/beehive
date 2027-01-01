# Release 2.145.0 — Context

**Feature slug:** release-2-145-0
**Date:** 2027-01-01
**Scope:** Tiny (release execution)
**Domain types:** RUN

## What was asked

The owner said on 2027-01-01: «MERGE TẤT CẢ NHÁNH BEEHIVE VÀO MAIN, PUSH VÀ RELEASE công khai ngay». The request names the merge of each open branch, the push of `main`, the release through `scripts/release.sh`, and a check of the tag, GitHub Latest, the files with their checksums, the manifests and `main`.

## What will be done

Publish 2.145.0 from `main` through `scripts/release.sh 2.145.0 --wait-ci` under an authorized deployment dispatch.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | The release runs only through `scripts/release.sh 2.145.0 --wait-ci` under an authorized deployment dispatch, with the affected tests and the live smoke. The tag is made only after CI and Windows are green on the release commit. It is done only when the script prints its final `OK`. | 320f4e7c |
| C1 | The published v2.145.0 is public and Latest, carries the two Linux files, the Windows file and SHA256SUMS, the tag is on origin at the release commit, both manifests report 2.145.0, and CI and Windows end green on that commit; a test-role cell checks it read-only and names each macOS file as it is. | fd5402a7 |

## Why 2.145.0

The released version is 2.144.0. This release adds the verb `bee cells rounds`, the next-step signal line after a herding run and task names. Repo precedent gives a change of the visible surface a minor number.

## What this release holds

- `upstream-advisor-line`, merged at `6a868b70d`.
- `session-learning-pilot`, merged at `bb4ba6243`.
- `adaptive-execution`, merged at `c2c681790`: the completion row of a Paseo run, the rounds of a cell, the next-step signal and the model trial.
- `task-names`, merged at `af9652959`.
- Not in it: `origin/wt/verify-results`, `origin/dev` and `origin/wt/restore-backlog-auto-commit`. Each is an older line that `main` has replaced; a merge would bring back files the owner removed.

## Read set

<!-- bee:no-read-set: release execution; the only reads are scripts/release.sh and the previous release lane -->
