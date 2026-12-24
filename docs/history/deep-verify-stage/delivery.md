# Deep verify stage — delivery

## What changed for you

- Before a merge and a release, bee tests only the code that a change affects (D1, D2, D3).
- One light tester checks each feature (D4).
- Deep verification is a separate job with the skill `bee-deep-verify`. A bot runs it on your schedule. It blocks no release by default (D5, D6, D7).
- A beehive release waits neither for CI nor for the macOS files. A red tag run or nightly run files a `verify-red` bug (D8, D10, D11).
- An upgrade of all projects does not wait for green CI (D12).
- Each checkout builds under its own cargo profile.

## Changed concepts

All paths are under `docs/knowledge/`.

- `areas/workflow-state/deep-verify.md` — new: the deep stage, the two marks, why a hole moves no mark, why the map lives in the config, and the known gap for blocked runs.
- `areas/verify-pipeline/overview.md` — the affected tests replace the full suite before a merge and a release.
- `areas/verify-pipeline/ci-check-release-and-merge-gate.md` — release order with no CI wait and no macOS wait (D8, D10, D11, D12), the red-run bug with the time limit case, and the merge door record.
- `areas/verify-pipeline/concurrency-and-hermetic-runs.md` — one cargo profile for each checkout.
- `areas/verify-pipeline/suite-topology-and-discovery.md` — the archive banner names the affected tests.
- `areas/verify-pipeline/index.md` — follows the new concept titles.
- `areas/doctrine-layer/per-task-route-tester-pairing-and-proof-floors.md` — one light tester for each feature.
- `areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md` — the spoken rule names that one tester.
- `areas/worktree-parallelism/returning-and-the-merge-gate.md` — the merge door accepts an affected test record.
- `areas/hook-runtime/hook-runtime-the-worker-outward-guard.md` — a worker is also refused an affected test run.
- `areas/decision-memory/audit-log.md` — the audit kind of the deep run.
- `areas/onboarding/release-identity-and-version-parity.md` — the release test gate and the publish steps.
- `areas/onboarding/installer-entrypoints-and-source-staging.md` — the installer on a Mac when its file is missing.
- `areas/project/overview.md` — follows the new release flow.
- `patterns/20260721-local-green-is-worthless-if-suites-inherit-harness.md` — no longer says that the release waits for CI.
- `patterns/20260818-a-green-count-is-not-evidence-that-your-new-test-ran.md` — quotes the current text of the tests expertise.
- `patterns/20261218-a-release-tagged-while-required-ci-is-red-on-the-same-sha.md` — retired for this repo by your decision. Its facts stay.
- `patterns/20261224-a-shared-cargo-target-dir-runs-another-checkouts-program.md` — new: why each checkout has its own build profile.

## Set the schedule

The schedule is off until you write the cron line. Run each command in `/srv/ai-workspaces/goglbe/beehive`, after this branch is on main.

1. Check that the bee of the project knows the deep kind. An older bee answers `unknown --kind "deep"`. Upgrade it first in that case.

```
cd /srv/ai-workspaces/goglbe/beehive
.bee/bin/bee upkeep due --kind deep --json
```

2. Turn the signal on. This branch already sets the value to `true` in `.bee/config.json`, so this step changes nothing unless you turned it off.

```
.bee/bin/bee config set --key deep_verify.enabled --value true
```

3. Write the baseline one time and commit it. An uncommitted row stops a release.

```
.bee/bin/bee deep-verify start
git add .bee/deep-verify.jsonl
git commit -m "Write the deep verify baseline" -- .bee/deep-verify.jsonl
```

4. Ask if a run is due. Exit 10 means due. Exit 0 means not due. Each other exit is an error.

```
.bee/bin/bee upkeep due --kind deep --json; echo $?
```

5. Add these two lines with `crontab -e`. The run is at 02:00 each day. The project id `beehive` comes from `waggledance projects`.

```
PATH=/usr/local/bin:/usr/bin:/bin
0 2 * * * sh /srv/ai-workspaces/goglbe/beehive/skills/bee-deep-verify/scripts/schedule.sh beehive /srv/ai-workspaces/goglbe/beehive --provider claude --thinking high
```

`PATH` note: cron has a short `PATH`. The line above finds `waggledance` in `/usr/local/bin` and `git` in `/usr/bin` on this machine. The `PATH` line applies to each job below it in your crontab. The script takes `.bee/bin/bee` of the project root.

The script asks the due signal. When no run is due, it does nothing. When a run is due, it sends `/bee-deep-verify` to the project leader, one time for each UTC day at most.

### Run it by hand

- In an agent session of the project, type `/bee-deep-verify`. This needs no due signal.
- Or run the script of the cron line. It dispatches only when a run is due.

```
sh /srv/ai-workspaces/goglbe/beehive/skills/bee-deep-verify/scripts/schedule.sh beehive /srv/ai-workspaces/goglbe/beehive --provider claude --thinking high
```

## Things to know

- Each checkout keeps about 1 GB of build files under `$CARGO_TARGET_DIR/wt-<id>/`. Nothing deletes them. The file `checkout-path` in each folder names its checkout.
- A `blocked` deep row moves no mark, also when it reports a serious fault. So with `deep_verify.release_gate` set to `before_release`, such a row may not hold a release. This repo uses `after_release`. Backlog item `p-5c62af91` holds the gap.

## Not tested

- A real Mac.
- Git Bash.
- The `wget` branch of the installer.
- The workflows on GitHub, also the read of the job annotations in `ci-result`.
- A real run of `scripts/release.sh`.
- The cron line, and a `waggledance dispatch` from `schedule.sh` against the real daemon.
