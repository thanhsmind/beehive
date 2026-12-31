# Release 2.141.0 — Context

**Feature slug:** release-2-141-0
**Date:** 2026-12-28
**Scope:** Tiny (release execution)
**Domain types:** RUN

## What was asked

The owner answered «5A» to question 005 on 2026-12-28: accept both features, push main and publish 2.141.0. The question named the 42 commits of main that were not pushed.

The owner answered «8 xong» and «9a» on 2026-12-31. «8 xong» says that the new Waggledance is installed. «9a» accepts the third feature, `lean-prompt`, and puts all three features in 2.141.0. On that day `main` had 59 commits that were not pushed.

## What will be done

Publish 2.141.0 from `main` through `scripts/release.sh --wait-ci`, under an authorized deployment dispatch.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | The release runs only through `scripts/release.sh 2.141.0 --wait-ci` under an authorized deployment dispatch, with the affected tests and the live smoke (no `--no-test`). The tag is made only after CI and Windows are green on the release commit. It is done only when the script prints its final `OK`. | bd605a12 |
| C1 | The published v2.141.0 is public and Latest, carries the two Linux files, the Windows file and SHA256SUMS, the tag is on origin at the release commit, both manifests report 2.141.0, and CI and Windows ended green on that commit before the tag; a test-role cell checks it read-only and names each macOS file as it is. | aff6f945 |

## Why 2.141.0

The released version is 2.140.0. This release changes how the gates and the hard reminders behave. Repo precedent gives a change of the visible surface a minor number.

## What this release holds

- `better-hard-reminders`: each hard reminder is more exact, and secret files have deny rules.
- `two-stops`: the owner stops at the scope and at the acceptance; small work needs no separate tester when the merge door holds a green test record.
- `lean-prompt`: a shorter `LEADER.md`, one hook process before a tool and one after it, a default model for a bare Agent call, and four skills that only the user starts.
- `main` also holds the 12 commits that waited for a push before this request.

The owner accepted the first two features with «5A» and the third with «9a».

D1 and C1 do not depend on the number of features, so they stay as they are.

## Read set

<!-- bee:no-read-set: release execution; the only reads are scripts/release.sh and the previous release lane -->
