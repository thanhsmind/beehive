# Storage budget: context

Feature: `storage-budget`. Branch: `wt/storage-budget`. Base: `e3da8979e`.
Owner approval: 2026-12-26. The owner approved the limits below for each project that uses bee.

## Problem, measured at 18:51 on 2026-12-26

| Area | Files | Logical bytes | Blocks of `stat`, each inode one time | Physical estimate of btrfs |
|---|---:|---:|---:|---:|
| swelsp-navigation/.bee/tmp/nav | 644,779 | 74.52 GB | 15.06 GB | 2.35 GB |
| code-nav-installer/.bee/tmp/cni | 373,662 | 11.88 GB | 12.82 GB | 11.52 GB |

The physical estimate is Exclusive plus Set shared of `btrfs filesystem du -s --raw`. Copies share blocks on this file system, and `stat` counts a shared block more than one time. No number here is the space that a removal gives. That number comes only from a measurement before and after.

- Each test run makes a new full tree, and no step removes it.
- About 12,000 sample Git repositories each hold a copy of the default hook template: 168,938 files.
- `bee tmp sweep` runs only by hand. It compares folder names with feature names, so it skips `nav` and `cni`.
- No limit exists before or during a test.

## Decisions

- **D1 Limits.** The program holds the defaults, so a new install and an upgrade have them with no config: project cache 200 MB, machine cache 2 GB, test data 1 GB for each feature with all runs together, log file 10 MB with 2 old copies, failed run 24 hours. 1 MB is 1,000,000 bytes. The config section `storage` can make a limit lower. A higher value has no effect, and `bee storage status` names it.
- **D2 Charge.** The cache and test limits use the charge: the blocks of `stat`, each inode one time, and at least 4,096 bytes for each entry. It is never lower than the disk use because of shared blocks, it works on each file system, it is quick enough during a test, and a tree of many small files reaches the limit too. The log limit uses logical bytes, because that is the size of the file that a reader opens. A report gives four separate numbers: files, logical bytes, physical estimate (or `not measured`), and space measured as freed (or `not measured`). An entry that bee cannot read is named, and the total then says `incomplete`.
- **D3 Managed run.** `bee storage run --feature <f> [--keep <path>]... -- <command>` gives a test its own folder `.bee/test-runs/<feature>/<run-id>/` with an owner record, a lock file that the live process holds, `data/` and `kept/`. The place is outside `.bee/tmp` and `.bee/spikes`, so `bee tmp sweep` cannot reach it, and it holds its own ignore file. A feature is one safe name. A kept path is relative, stays inside `data/` after it is resolved, and passes through no link. `TMPDIR` and `BEE_RUN_DIR` point into `data/`. `GIT_TEMPLATE_DIR` points to an empty folder.
- **D4 Limit before and during a run.** Bee refuses a start when the feature is at its limit after the reclaim that D5 permits. During the run bee measures all runs of the feature in all worktrees of the repository. At the limit bee stops the process group, gives a separate exit code and records `storage_limit`. The result is a failure. It is never a pass and never a skip. The text names the runs that hold the space and the command that a person can use.
- **D5 Reclaim.** A run that passes keeps `kept/` and its record, and its `data/` is free at once, after bee stops the process group and sees that it ended. A run that fails or is stopped keeps `data/` for 24 hours after its end. A crash has no recorded end: the first command that finds the free lock writes that time, and the 24 hours start then. A free lock proves the end, also from a different sandbox. A process id, an idle session or an expired hold proves nothing. A missing or unreadable lock or record means: keep it and name it. Bee never shortens the 24 hours. A person can free one named failed run with `bee storage clean --run <id> --apply`.
- **D6 Safety of a removal.** The store is the repository, so any worktree of it can free a run of another worktree. Bee removes only `data/` of a run that has the owner record of this repository. It follows no link, leaves no root, crosses no mount, and checks the owner and the lock again immediately before the removal. An entry that bee cannot explain stays and is named. A removal is one audit row with path, files, bytes, reason, time and actor.
- **D7 Data outside a managed run.** Bee measures `.bee/tmp` and `.bee/spikes` too, but never removes that data automatically. The first measurement is the baseline, so old data does not block a project after an upgrade. When the data gets smaller, a complete measurement lowers the baseline, so removed data is no room for new data; only a person raises it. When the growth passes the feature limit, the write guard refuses a shell command that names a path there, and names `bee storage status` and `bee storage run`. `bee storage`, a plain read and `rm` always pass. A measurement that passes its time limit allows the command and shows `unmeasured`. A lost baseline is named and never set again silently. When the guard passes its time limit, one measurement for the repository goes on as a process of its own, stores its value for a later command and removes nothing. `bee storage status` measures again. A command that hides its target is not seen, and the status says so.
- **D8 Shared cache.** Content that does not change (runtime, dependency) lives one time for the machine, under a key from its content. Bee publishes it with an atomic rename and makes it read-only. Writable data stays in the run. A user of an entry holds a shared lock. Bee removes the least recently used free entry first, where D13 permits it, and refuses a new entry that does not fit. Limits count for the project and for the machine, not for each agent or worktree.
- **D9 Accounts and rights.** Bee changes no right and no other cache. The machine limit covers one cache folder. When each account has its own folder, the status says `account`; when the owner gives one shared folder in the global config, it says `machine`. When bee cannot write or lock, it says `degraded` and names the reason.
- **D10 Logs.** Only a named list of event logs turns at 10 MB. A gate record such as `test-results.json` never turns. A log that a gate reads as proof turns only when each of its readers reads the old copies too. The stores of decisions, cells, backlog and audit are records and never turn. A turn that drops the oldest copy is a removal: it needs the answer of D13. With no permission the log does not turn, grows, and the status names it as `waits_for_owner`.
- **D11 Commands.** `bee storage status`, `bee storage clean` (a preview; `--apply` removes), `bee storage audit`, `bee storage run`, `bee storage cache`. All work offline and without waggledance.
- **D12 Entry points.** `bee test`, the declared tests of a cell and of a merge, and `run-core` use a managed run. A session start reclaims finished runs with a short time limit, where D13 permits it.
- **D13 Who can remove.** A person at a terminal can always remove what D6 permits. For an agent session or a hook, the host decides. The host file `/etc/beehive/storage.json` with `"agent_reclaim": true` or `false` is the answer; no project, no user config and no environment variable can change it. With no such file, the answer is `false` when the host has a managed agent policy (`/etc/claude-code/CLAUDE.md` or `managed-settings.json` exists), and `true` on another host after D14 is met. With `false`, bee removes nothing in an agent session: it marks the run `waits_for_owner`, counts it, refuses a new start at the limit, and gives the exact command for the owner. It looks for no other way.

- **D14 Proof before the automatic removal.** A check that did not run is counted as not run, never as passed: it is an ignored test, and each report gives passed, failed and not run. The automatic removal stays off on each host with no host file until all three are true: the scope protection of sb-7 is checked, the committed revision builds, and a real removal has valid evidence from a place that permits it. Until then bee marks a run `waits_for_owner`. A person can still remove by command.

- **D15 The smallest test.** The owner decided on 2026-12-26: when one folder proves a claim, a check uses one folder. A check uses the fewest throwaway folders, uses them again in place, and makes no repository for each case. Two projects are used only for the claim about two projects at the same time. "Ten passes in a row" is one tiny command ten times in one folder with a small limit, not ten runs of the core set. The numbers before come from runs that exist. Only a step that failed or that a change touches runs again. The checks that protect data from loss stay.

## Out of scope

The runtime of `bee nav`, the installer of its backend, a release, an upgrade of other repositories, and the removal of the two measured areas by an agent. The machine policy forbids an agent to clean up there, so the owner decides.

## Proof limits on this machine

The machine policy forbids an agent to clean up, also after a test. Thus an agent proves here: limits, charge, stop, locks, refusals, previews, the audit of a refusal, and D13 with `false`. The tests that remove a file need `BEE_STORAGE_REMOVAL_TESTS=1`. They run in CI or by the owner, and until then each report counts them as not run. State of sb-1: 9 passed, 2 not run, and 30 related checks passed.

## Coordination

- `swelsp-navigation` owns `verbs/nav/*` and `.bee/tmp/nav`. Its candidates are in its `CLEANUP.md`.
- `code-nav-installer` owns `K5-code-nav.py`, `K5_host.py`, `scripts/code-nav/*` and `.bee/tmp/cni`. Its candidates are in its `disk-list.md`.
- `auto-feature-map` holds `verbs/verify/mod.rs`, `verbs/verify/lifecycle/*`, `verbs/worktree/phases.rs`, `onboard/apply.rs` and `onboard/mod.rs`. This feature does not change these files.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/workflow-state/verdict-protocol.md | unverified | Lines 101 to 107 settle the lock as the proof of life, the process group of an orphan, and the stop of a removal at the first error. |
| docs/knowledge/areas/doctrine-layer/lane-and-working-discipline.md | suspect | One scratch home, and the sweep must reach what the guard permits. |

### Code

| Path | What it settles |
|------|-----------------|
| packages/bee-rs/crates/bee/src/verbs/verdict/scratch.rs | Owner record, lock and meter that this feature uses again. |
| packages/bee-rs/crates/bee/src/verbs/verdict/runner.rs | The stop of a process group at a limit. |
| packages/bee-rs/crates/bee/src/verbs/tmp_group.rs | Why the old sweep did not reach the data, and what it must not reach. |
| packages/bee-rs/crates/bee/src/verbs/test_runner.rs | The place where a test command starts. |
| .bee/verify/core/lib.sh | The shape of a core run and the variables that it removes. |
