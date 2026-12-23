# release-temp-cleanup — CONTEXT

## Problem

`scripts/release.sh 2.136.0` stopped with exit 1 after the authorization and before the suite. Nothing was committed, tagged or pushed.

## Cause

- The script makes temporary files with `mktemp` and removes them with `rm`.
- The agent sandbox puts an `rm` wrapper first on PATH. The wrapper refuses each path outside the workspace, `/tmp` included.
- The script runs under `set -e`. The refused `rm` of a temporary file stopped the release.
- A `TMPDIR` inside the checkout is not a solution: the suite that the script starts needs temporary directories outside a git repository.

## Decisions

- D1. A refused removal of a temporary file of the script gives one warning that names the path. The script continues. Contract `bad895fe`.
- D2. The four removals in the script go through one function. No other behavior changes.

## Read set

| Kind | Path |
|---|---|
| Code | `scripts/release.sh` |
| Code | `scripts/tests/release-confirm-gate.sh` |
