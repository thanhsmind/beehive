---
type: bee.area
title: "Verify Pipeline — bee ci check, the release with no CI wait by default, the red-CI bug and the merge door"
description: "One CI reader decides whether the required workflows are green on an exact commit. scripts/release.sh tags with no CI wait unless --wait-ci is given, and waits for the publish job; a red tag, nightly or manual run files one verify-red issue per set of failures; bee worktree merge consults the reader per ci.merge_mode."
timestamp: 2027-01-01
bee:
  id: verify-pipeline-ci-check-release-and-merge-gate
  lifecycle: active
  areas: [verify-pipeline]
  required_context: [areas/verify-pipeline/overview.md]
  decisions: [verify-results D4, verify-results D9, deep-verify-stage D8, deep-verify-stage D10, deep-verify-stage D11, deep-verify-stage D12, ci-result-run-name D1]
  sources: ["docs/history/verify-results/CONTEXT.md (baseline: four releases tagged while CI or Windows was red on the same sha)", docs/history/deep-verify-stage/CONTEXT.md]
  authoritative_for: "verify-pipeline: CI verdict per commit, release publish and CI result, merge door ci.merge_mode"
  anchors: [scripts/tests/release-wait-ci.sh, packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs, packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs, packages/bee-rs/crates/bee/src/verbs/report_cap_proof.rs, packages/bee-rs/crates/bee/src/verbs/ci_group.rs, packages/bee-rs/crates/bee/src/catalog.rs, packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs, packages/bee-rs/crates/bee/src/verbs/worktree/ci_door.rs, packages/bee-rs/crates/bee/src/verbs/worktree/full_suite.rs, scripts/release.sh, scripts/publish-assets.sh, scripts/ci-result.sh, .github/workflows/ci-result.yml, .github/workflows/release-binaries.yml, packages/bee-rs/crates/bee/src/scores.rs, packages/bee-rs/crates/bee/src/verbs/report_context.rs, packages/bee-rs/crates/bee/src/verbs/supervisor.rs, packages/bee-rs/crates/bee/src/verbs/report_scores.rs, packages/bee-rs/crates/bee/src/verbs/test_inputs.rs, packages/bee-rs/crates/bee/src/verbs/test_runner.rs]
  verified_at: 2026-12-26
  verified_commit: 8fd23cd852967d056c252c055e3ca92c67184f80
---

# Verify Pipeline — bee ci check, the release with no CI wait by default, the red-CI bug and the merge door

Read when: a release is red or shows CI as not finished, a macOS file is missing, a `verify-red` issue appeared or did not, `bee ci check` exits non-zero, a merge refuses with WORKTREE_MERGE_CI, or you change a release or CI workflow.

## Why

Four releases were tagged while CI or Windows was red on the same commit, so the release once waited for CI before the tag. That wait was most of the release time, and the owner chose a bug after the fact over a wait before the tag (deep-verify-stage D8). `bee ci check` stays the single reader of required workflow runs; the release script prints its answer and the merge door decides on it, and neither parses `gh` output itself.

## Boundaries

- The decision (`evaluate`) takes parsed runs and never calls `gh`; the `gh run list --commit` read and the `--runs-file` replay feed it the same shape. `BEE_CI_RUNS_FILE` swaps the read for a recorded file; the test that set it was removed on 2026-12-25.
- A workflow counts only on the exact sha. Several runs on the sha: the highest run id wins, so a green rerun repairs a red run and a late red run beats an older green. A green run on another sha never rescues the verdict (`wrong_sha`).
- Missing, red, cancelled and wrong_sha all fail. Pending is not a pass. Exit codes: 0 pass, 1 fail, 3 pending, 2 usage or read error. An empty required list never passes.
- Required workflows come from config `ci.required_workflows` (default CI and Windows); `--required` overrides.
- `ci.yml` has one `verify` job and files no issue. The bug comes from the separate `ci-result` workflow, because one step inside a job cannot see a build, setup or timeout failure of its own run.

## Release order

The order is: local checks (affected tests, lint, live smoke), release commit, push of main, tag, push of the tag, wait for the publish job, check of the files, `OK`. By default no CI wait is between the push and the tag. `--wait-ci` adds one (see the next list). The test in `ci_group.rs` that refused one was removed on 2026-12-25; no automatic check refuses it now.

- CI and Windows still run the full `commands.test` on the release commit. For the beehive repo they do not block the release (deep-verify-stage D8). CI is read one time, after the files are there. The state is printed and never changes the exit code. A run that did not finish shows as `not finished`, never as passed.
- A red tag run or nightly run files a bug by itself, and a red run never pulls a release back (D10).
- The release still waits for the Linux and Windows files. It does not wait for the macOS files (D11): a Mac runner can make a job wait a long time, and the installer on a Mac says that the file is missing and builds from source.
- An upgrade of all projects does not wait for green CI (D12).
- The wait is for one job and not for the run, because the same run holds the macOS jobs. A public release with the Linux and Windows files needs no poll, so a resume ends green even after a manual rerun that the tag filter of the poll cannot see.

### The opt-in wait (`--wait-ci`)

The owner added the flag after v2.139.0 went out while its CI was red. The default stays with no wait.

- The wait stands between the push of main and the tag, because a tag never moves. A stop leaves main pushed and no tag, so a repair on main and a second run with the same version resume the release. A tag that exists already is not waited for.
- `bee ci check` exits 1 both for a red run and for a run that GitHub has not listed yet. The script therefore stops only on a `red` or `cancelled` row and polls again on `missing` and `wrong_sha`. A required workflow that never starts ends at the time limit.
- An error of the check is polled again, because one failed `gh` read says nothing about CI. Ten errors in a row stop the release.

## Publishing the files

- The release is a draft until the three files and `SHA256SUMS` are checked, so a half upload leaves the older release as Latest.
- A rerun rebuilds, and a rebuilt binary has a new hash. A public release therefore gets only missing files; replacing one file breaks the checksum of every installer that reads the old list. A missing binary added next to an existing `SHA256SUMS` can fail that check, and the installer then builds from source.
- `--latest` goes only to the highest `v*` tag, because a manual run accepts any tag.
- Each macOS file has its own checksum file, uploaded before the binary, so a half run leaves a missing file and never a wrong pair. `SHA256SUMS` has one writer.
- A manual run of an older tag takes the publish script from the branch of the workflow and the sources from the tag, because old tags have no publish script.

## A red run files a bug

Read when: a `verify-red` issue is missing, doubled, or names no test.

`ci-result` runs on `workflow_run`, so it has write rights and runs the workflow file of the default branch. It checks out only that branch and passes each event value through the environment. Log text is data: names are cut, stripped of backticks and put in a code block, so a test name cannot mention a person or reach a shell.

`ci-result` knows a watched run by the path of its workflow file, never by its name (ci-result-run-name D1). GitHub puts the `run-name` of a workflow in `workflow_run.name`, so the name of a Release binaries run holds the tag, and a match on the name stopped with `RUN_WORKFLOW is not a watched workflow` while the test fed the bare name and stayed green. The test therefore builds the environment from the `env` lines of `ci-result.yml` and a payload shaped as GitHub sends it.

For a Release binaries run the version tag that ends `display_title` comes before the branch. A manual run can start on one tag and name another in its input; `head_branch` then holds the start tag, and reading it first put the result on the wrong release. The branch still counts when the title ends in no version tag, as on a run older than the `run-name`. CI and Windows never read the title, because theirs is free text. This holds only while the `run-name` of `release-binaries.yml` ends with the tag.

Its concurrency group is per head branch with `queue: max`. The default queue keeps one pending run, so the three workflows of one tag would drop one of them and its bug. A wait for a release that is not there yet holds the group for up to 30 minutes.

The wait limit is counted in whole clock seconds, so a limit of N seconds can end after little more than N-1. A test that expects the release to appear therefore sets a limit far above its run time; only the test of a release that never comes sets one second. With one second in every run, `a_release_that_is_not_there_yet_is_waited_for` failed now and then, when the clock changed second right after the start. That test was removed on 2026-12-25; no automatic check covers the wait.

A run that is not a `v*` tag run, a nightly or a manual run files nothing. A `v*` push is taken as a tag run by the form of the name.

GitHub gives `cancelled` to a run whose job passed its time limit, the same word as for a run that a newer run replaced. Only the annotations of the job tell them apart. So `ci-result` reads them: a time limit counts as red and files a bug, and a replaced run stays `no result`. When the annotations cannot be read, the script says so in its log. Not verified on GitHub: the text of the annotation that the script looks for.

## Merge door

`ci.merge_mode` is `off` (default, no read), `observe` (writes a `merge` audit row with the verdict for the branch head and always merges, even when `gh` is unreadable) or `enforce` (refuses on anything but pass, and on an unreadable verdict, naming the FIX). An unknown mode value refuses rather than guessing. The door sits in the main-checkout path of `worktree merge`, beside the full-suite check.

## Merge door test record

Read when: a merge refuses with WORKTREE_MERGE_FULL_SUITE_MISSING, _RED or _STALE, or an affected test record does not pass the door.

The door computes its own selection from the committed diff and the config of the main checkout. It never reads the files or the base that the record names, because the record is written in the worktree that asks to merge. For the same reason the map of the worktree does not decide what is needed. It only decides which command the FIX line names: when the worktree map would select too little, the FIX names `bee test`, so the printed command cannot lead back to the same refusal.

An affected record never satisfies a selection that needs the full suite. A diff or a HEAD that cannot be read asks for a new run, with or without a map, and only a project with no test command stays exempt (risk-based-verification D2). A change to a shared path needs a full record even when every changed path is bookkeeping.

A record proves content, not a commit: `bee test` names a git tree of the working content, and the door compares its input paths with the commit that merges (risk-based-verification D2). So a run on uncommitted content proves a later commit of the same content, and no other diff on the same HEAD. A `.md` file is an input only when a `test_impact` glob of the main checkout or of the worktree names it, because the program compiles some prompts in. Rejected: the commit id of the run, which counted uncommitted content for the commit under it.

A page under `docs/knowledge/` that such a glob names is an input too (verify-gap-repair D4): checks read those pages, so a page changed after the last green run must not ride on that run. Pages under `docs/history/` and `docs/decisions/` stay bookkeeping.

The tree is made through a copy of the index that keeps the modified time of the real index. With a newer time git takes a file that was written in the same instant as the index for unchanged, and the tree names old content. Not in the tree: content inside a submodule or a nested repository, and ignored files; an ignored `.bee/config.json` is held beside the tree by its blob hash, and a different hash asks for a new run; an ignored file under `.bee/verify/` is scratch and counts for nothing.

## Upkeep sees red CI (kind ci)

`bee upkeep due` kind `ci` is due on a red or cancelled required workflow on main HEAD whatever its schedule, so a fresh last run never hides a red build. It reuses `check_sha`, so `BEE_CI_RUNS_FILE` is its test seam. An unreadable `gh`, a missing run or a pending run is not a red signal: only red and cancelled are. Other signals count only rows after the last `ci-upkeep` audit row: hook crash rows, a fingerprint seen three or more times, and (in a source checkout) an installed binary older than `.claude-plugin/plugin.json`. A red row carries `verify_request` with the sha and the red workflow names. Every item now reports `due` and `last_ran` apart. The `ci-upkeep` audit kind is not in `KINDS`, so `bee audit log --kind ci-upkeep` refuses it and no row can clear the since-last-run signals until the kind is added.

## CI red on clippy that passes locally

CI's clippy can be newer than the one on a developer machine, so a local clippy pass does not prove that the CI clippy job passes (seen 2026-12-25: CI Rust 1.101, local 1.100). Read the findings from the red run's log, and expect that a local run cannot confirm the fix until the toolchain matches.

## Rejected

Deciding missing as pending inside the verb: it would let a release read as not-yet-red forever. The script handles the post-push settling window instead.

## Flag vocabulary

D4 locks the spellings `--sha`, `--required` and `--runs-file`. No existing flag name means the same thing (`--commit` and `--file` name other concepts), so the catalog's distinct-flag pin in catalog.rs rose by these three, on purpose.

## Cap proof rules roll out record-only (cells.cap_proof_mode)

Read when: a cap that used to refuse now caps, an audit row of kind cap-proof-would-refuse appears, or you decide whether to flip cells.cap_proof_mode to enforce.

D7's three cap refusals (self-reported proof, zero tests run, open P1) follow the PRD rule that a new blocking check records first and blocks only after it is compared with an independent read. Default `observe`: the cap goes through and one audit row names the cell and the rule. `enforce` restores the hard refusal; any other value refuses the cap with a FIX, so a typo never silently picks a side. `bee report cap-proof` replays the same rule function over every capped cell, so the false-reject rate on the historical positive set is measured before enforce is chosen. The replay reads each cell's stored proof record; a legacy cell with none is listed as no-record, never counted as passing. An open P1 is judged against today's review sessions, so a replay can differ from what the cap saw then.
