# Storage budget: context

Feature: `storage-budget`. Branch: `wt/storage-budget`. Base: `e3da8979e`.
Owner approval: 2026-12-26. The owner approved the limits below for each project that uses bee.

## Problem, measured at 18:51 on 2026-12-26

| Area | Files | Logical bytes | Blocks, each inode one time |
|---|---:|---:|---:|
| swelsp-navigation/.bee/tmp/nav | 644,779 | 74.52 GB | 15.06 GB |
| code-nav-installer/.bee/tmp/cni | 373,662 | 11.88 GB | 12.82 GB |

- Each test run makes a new full tree, and no step removes it.
- About 12,000 sample Git repositories each hold a copy of the default hook template: 168,938 files.
- `bee tmp sweep` runs only by hand. It compares folder names with feature names, so it skips `nav` and `cni`.
- No limit exists before or during a test.
- The file system compresses data. The sum of blocks is not the same as the free space that a removal gives.

## Decisions

- **D1 Limits.** The program holds the defaults, so a new install and an upgrade have them with no config: project cache 200 MB, machine cache 2 GB, test data 1 GB for each feature with all runs together, log file 10 MB with 2 old copies, failed run 24 hours. 1 MB is 1,000,000 bytes. The config section `storage` can make a limit lower. A higher value has no effect, and `bee storage status` names it.
- **D2 Charge.** Bee counts allocated bytes, each inode one time, and at least 4,096 bytes for each entry. Thus a tree of many small files reaches the limit too. Each report gives files, logical bytes and allocated bytes.
- **D3 Managed run.** `bee storage run --feature <f> [--keep <path>]... -- <command>` gives a test its own folder `.bee/tmp/runs/<feature>/<run-id>/` with an owner record, a lock file that the live process holds, `data/` and `kept/`. `TMPDIR` and `BEE_RUN_DIR` point into `data/`. `GIT_TEMPLATE_DIR` points to an empty folder.
- **D4 Limit before and during a run.** Bee refuses a start when the feature is at its limit after the reclaim of finished runs. During the run bee measures all runs of the feature in all worktrees. At the limit bee stops the process group, gives a separate exit code and records `storage_limit`. The result is a failure. It is never a pass and never a skip.
- **D5 Reclaim.** A run that passes keeps `kept/` and its record, and bee removes `data/` at once. A run that fails, is stopped or crashes keeps `data/` for 24 hours after its end. A free lock proves the end of a run, also from a different sandbox. A process id does not. An idle session or an expired hold proves nothing.
- **D6 Safety of a removal.** Bee removes only `data/` of a run that has the owner record of this store. It follows no link, leaves no root, crosses no mount, and checks the owner and the lock again immediately before the removal. An entry that bee did not make stays and is named. A removal is one audit row with path, files, bytes, reason, time and actor.
- **D7 Data outside a managed run.** Bee measures `.bee/tmp` and `.bee/spikes` too, but never removes that data automatically. The first measurement is the baseline, so old data does not block a project after an upgrade. When the growth passes the feature limit, the write guard refuses a shell command that names a path there, and names `bee storage status` and `bee storage run`. A command that hides its target is not seen. The status says so.
- **D8 Shared cache.** Content that does not change (runtime, dependency) lives one time for the machine, under a key from its content. Bee publishes it with an atomic rename and makes it read-only. Writable data stays in the run. A user of an entry holds a shared lock. Bee removes the least recently used free entry first, and refuses a new entry that does not fit. Limits count for the project and for the machine, not for each agent or worktree.
- **D9 Accounts and rights.** Bee changes no right and no other cache. The machine limit covers one cache folder. When each account has its own folder, the status says `account`; when the owner gives one shared folder in the global config, it says `machine`. When bee cannot write or lock, it says `degraded` and names the reason.
- **D10 Logs.** A log in `.bee/logs` turns at 10 MB. A reader that needs history reads the old copies too. The stores of decisions, cells and backlog are records and never turn.
- **D11 Commands.** `bee storage status`, `bee storage clean` (a preview; `--apply` removes), `bee storage audit`, `bee storage run`, `bee storage cache`. All work offline and without waggledance.
- **D12 Entry points.** `bee test`, the declared tests of a cell and of a merge, and `run-core` use a managed run. A session start reclaims finished runs with a short time limit.

## Out of scope

The runtime of `bee nav`, the installer of its backend, a release, an upgrade of other repositories, and the removal of the two measured areas by an agent. The machine policy forbids an agent to clean up there, so the owner decides.

## Coordination

- `swelsp-navigation` owns `verbs/nav/*` and `.bee/tmp/nav`. Its candidates are in its `CLEANUP.md`.
- `code-nav-installer` owns `K5-code-nav.py`, `K5_host.py`, `scripts/code-nav/*` and `.bee/tmp/cni`. Its candidates are in its `disk-list.md`.
- `auto-feature-map` holds `verbs/verify/mod.rs`, `verbs/verify/lifecycle/*`, `verbs/worktree/phases.rs`, `onboard/apply.rs` and `onboard/mod.rs`. This feature does not change these files.
