# ci-result-run-name — Context

**Feature slug:** ci-result-run-name
**Date:** 2026-12-24
**Scope:** Small (one script, one workflow file, one test file)
**Domain types:** RUN

## What was asked

Request sup-20261224-c1f7. The owner approved the fix, the change of `.github/workflows/ci-result.yml`, the merge and the push of `main`. A release is not approved.

## Cause

`release-binaries.yml` sets a `run-name` that contains the tag. GitHub puts that text in `workflow_run.name`. `ci-result.yml` gives this value to `scripts/ci-result.sh`, which accepts only the bare name. CI result run 51491727422 stopped with exit 1. The old test used the bare name, so it stayed green.

The GitHub API gave these values on 2026-12-24:

| Workflow | name | display_title | path |
|---|---|---|---|
| CI, run 51489225352 | CI | Release 2.138.0 | .github/workflows/ci.yml |
| Windows, run 51489225683 | Windows | Release 2.138.0 | .github/workflows/windows.yml |
| Release binaries, run 51489225368 | Release binaries v2.138.0 | Release binaries v2.138.0 | .github/workflows/release-binaries.yml |

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | The CI result workflow identifies a watched run by the path of its workflow file, with an optional `@ref` suffix removed, never by its name. The script maps the three paths to the fixed names CI, Windows and Release binaries. The bug and the release line use the fixed names. Any other path stops the script with an error. | 68557f33 |

## Read set

<!-- bee:no-read-set: three files; the cells name them -->
