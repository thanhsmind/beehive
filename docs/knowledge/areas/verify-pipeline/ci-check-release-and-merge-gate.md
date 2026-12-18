---
type: bee.area
title: "Verify Pipeline — bee ci check, the release tag gate and the merge door"
description: "One CI reader decides whether the required workflows are green on an exact commit; scripts/release.sh tags only after it passes, and bee worktree merge consults it per ci.merge_mode (off, observe, enforce). Why a red, cancelled, missing or other-sha run refuses."
timestamp: 2026-12-18
bee:
  id: verify-pipeline-ci-check-release-and-merge-gate
  lifecycle: active
  areas: [verify-pipeline]
  required_context: [areas/verify-pipeline/overview.md]
  decisions: [verify-results D3, verify-results D4, verify-results D9]
  sources: ["docs/history/verify-results/CONTEXT.md (baseline: four releases tagged while CI or Windows was red on the same sha)"]
  authoritative_for: "verify-pipeline: CI verdict per commit, release tag gate, merge door ci.merge_mode"
  anchors: [packages/bee-rs/crates/bee/src/verbs/ci_group.rs, packages/bee-rs/crates/bee/src/catalog.rs, packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs, packages/bee-rs/crates/bee/src/verbs/worktree/ci_door.rs, scripts/release.sh]
  verified_at: 2026-12-18
---

# Verify Pipeline — bee ci check, the release tag gate and the merge door

Read when: a release tagged on a red build, `bee ci check` exits non-zero, a merge refuses with WORKTREE_MERGE_CI, or you change which workflows gate a release.

## Why

Four releases were tagged while CI or Windows was red on the same commit. The tag is the one step a release cannot take back, and the old order tagged and pushed before any CI read. `bee ci check` is the single reader of required workflow runs; the release script and the merge door both call its pure decision function instead of parsing `gh` output themselves.

## Boundaries

- The decision (`evaluate`) takes parsed runs and never calls `gh`; the `gh run list --commit` read and the `--runs-file` replay feed it the same shape. `BEE_CI_RUNS_FILE` swaps the read for tests.
- A workflow counts only on the exact sha. Several runs on the sha: the highest run id wins, so a green rerun repairs a red run and a late red run beats an older green. A green run on another sha never rescues the verdict (`wrong_sha`).
- Missing, red, cancelled and wrong_sha all fail. Pending is not a pass. Exit codes: 0 pass, 1 fail, 3 pending, 2 usage or read error. An empty required list never passes.
- Required workflows come from config `ci.required_workflows` (default CI and Windows); `--required` overrides.

## Release order

`scripts/release.sh` pushes main, polls `bee ci check` (45 minutes by default, `BEE_RELEASE_CI_WAIT_SECS`), and only then runs `git tag` and pushes the tag. A red, cancelled or wrong_sha verdict stops at once; missing and pending keep polling because a run takes a few seconds to appear after a push. The idempotent resume is kept: a rerun repeats the check, then finds the tag already at HEAD. A test reads the script and pins the order push main, ci check, tag, push tag.

## Merge door

`ci.merge_mode` is `off` (default, no read), `observe` (writes a `merge` audit row with the verdict for the branch head and always merges, even when `gh` is unreadable) or `enforce` (refuses on anything but pass, and on an unreadable verdict, naming the FIX). An unknown mode value refuses rather than guessing. The door sits in the main-checkout path of `worktree merge`, beside the full-suite check.

## Upkeep sees red CI (kind ci)

`bee upkeep due` kind `ci` is due on a red or cancelled required workflow on main HEAD whatever its schedule, so a fresh last run never hides a red build. It reuses `check_sha`, so `BEE_CI_RUNS_FILE` is its test seam. An unreadable `gh`, a missing run or a pending run is not a red signal: only red and cancelled are. Other signals count only rows after the last `ci-upkeep` audit row: hook crash rows, a fingerprint seen three or more times, and (in a source checkout) an installed binary older than `.claude-plugin/plugin.json`. A red row carries `verify_request` with the sha and the red workflow names. Every item now reports `due` and `last_ran` apart. Guess: the `ci-upkeep` audit kind is not yet in the audit allowlist, so no row can clear the since-last-run signals until it is added.

## Rejected

Deciding missing as pending inside the verb: it would let a release read as not-yet-red forever. The script handles the post-push settling window instead.

## Flag vocabulary

D4 locks the spellings `--sha`, `--required` and `--runs-file`. No existing flag name means the same thing (`--commit` and `--file` name other concepts), so the catalog's distinct-flag pin in catalog.rs rose by these three, on purpose.
