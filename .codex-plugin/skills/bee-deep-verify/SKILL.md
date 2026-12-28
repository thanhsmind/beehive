---
name: bee-deep-verify
description: >-
  Attack the commits that no deep run covered and file each fault. Use when /bee-deep-verify comes from a schedule or a person, or someone asks for a deep check of a project or of its risky code. Not for the tests of one cell, a review of one diff (bee-reviewing) or a fix.
disable-model-invocation: true
metadata:
  version: '0.1'
  ecosystem: bee
  dependencies:
    bee-cli:
      kind: command
      command: .bee/bin/bee
      missing_effect: unavailable
      reason: The range, the two marks, the backlog items and the run rows come from the vendored binary. Without it the pass cannot say what no run covered, and cannot record what it covered.
    waggledance:
      kind: command
      command: waggledance
      missing_effect: degraded
      reason: A schedule starts the run and a serious fault goes out by mail through it. Without it a person starts the run, and the final reply names a serious fault.
---

# Deep verify — check what no run covered

Before a release, bee tests only the code that a change affects. This pass is
the separate, heavy check of the commits that no deep run covered. It needs no
session of the feature leader: a person or any bot can start it at any time
with `/bee-deep-verify`. It never starts by itself after a release.

## Outcomes

Pick one, and say which:

- **clean** — each range was checked and no fault reproduced, or there was
  nothing to check.
- **filed** — each range was checked, and each fault has a backlog item.
- **blocked** — a step could not finish. Say what blocked it.

## Boundaries

- Fix nothing. The project leader fixes a fault, before new work.
- Approve no gate. Gates belong to the owner.
- Write bee state only through the CLI. Never edit `.bee/` files by hand.
- Read, run and break the checked code only in the copy of step 3.
- Run each `bee` command of this pass in the main checkout of the project, never
  in the copy, because the copy has its own store.
- Run install, upgrade, migration and delete code only against temporary
  folders and a temporary `HOME`, because the real ones hold work.
- Never push, tag, publish, release or dispatch from this pass.

## Pass

1. **Range.** `bee deep-verify range --json` prints `from`, `to`, `commits`,
   `files` and `risk_first`. `from` is the schedule mark, `to` is HEAD of main,
   and `risk_first` lists the risky paths that no run covered.
   - `no baseline`: run `bee deep-verify start`, then `range` again.
   - Any other refusal: the outcome is blocked. Name the refusal and its
     `Next:` command. Never run `bee deep-verify start --again`: it can skip
     commits, so the leader or the owner decides it.

   Keep this `to` for the whole pass, also when main moves.

2. **Choose the ranges.** A range is a `from`, the `to` of step 1 and a scope.
   - `files` and `risk_first` are empty: say clean, record nothing and stop.
   - `risk_first` is empty: one range, scope `all`.
   - `risk_first` is not empty: run `bee deep-verify range --risk --json`. When
     its `from` is an earlier commit than the `from` of step 1, take two ranges:
     first that `from` with scope `risk`, then the `from` of step 1 with scope
     `all`. An `all` run that starts after the risk mark leaves a hole, and the
     risk mark does not move. Otherwise take one range, scope `all`. A `from`
     is earlier when the two differ and
     `git merge-base --is-ancestor <risk from> <from>` exits 0.
   - Two ranges and `files` is empty: take only the risk range.
   - A short run on the risky code only: take only the `--risk` range, scope
     `risk`.

3. **Copy.** `git clone <main checkout> <new temporary folder>`, then
   `git -C <copy> checkout --detach <to>`. A copy can share a build folder with
   the main checkout. Give it its own, as the build notes of the project say,
   before you trust a test result.

4. **Attack each range**, the risk range first. Read `git diff <from> <to>`,
   the `risk_first` paths first. Take each angle: contracts, data loss and
   rollback, security, upgrade and migration, writes into other projects,
   races, wrong or missing input. `.bee/expertise/review.md` holds the method
   for a finding.
   - Break each contract of the range one time in the copy and run its tests.
     They must go red. Green means that no test holds the contract, and that is
     a fault. Restore the copy after each break.
   - Reproduce each suspect fault with a real command. A suspicion that does
     not reproduce is no fault: list it in the report as not reproduced. A case
     that `.bee/expertise/behavior-acceptance.md` ("Which risks count") skips is
     no fault either.

5. **Send a serious fault at once.** A fault is serious when it loses data,
   opens a security hole or breaks an install; the owner decides on its patch release,
   other faults go into the next one. File it (step 6), then send:
   `waggledance mail send --to wd --corr <corr> --kind progress --body-file <file>`.
   `<corr>` is the correlation id of the task that started the run; a run with
   no task uses `deep-verify-<to>`. The body gives the commit, the command, its
   output and the item id, and asks the project leader to tell the owner at
   once. With no `waggledance`, or when the send fails, name the fault first in
   the final reply. Then continue.

6. **File** one item for each fault.
   - Search first: `bee backlog pbi list --json`. A fault that an item already
     names gets no second item and no second mail. It still counts in step 8.
   - `bee backlog pbi add --title "deep-verify: <serious|fault>: <what breaks> (<12 characters of to>)" --cos "<the command that reproduces it, and the result it must give after the fix>"`.
     Name the command, because a dispatch skips an item that no agent can check.

7. **Report.** Write `docs/history/deep-verify/<to>.md` in the main checkout:
   the ranges and their files; each angle with its commands and results; each
   break with its red or green; each fault with its reproduction, severity and
   item id; the suspicions not reproduced; and what you did not check. When the
   file exists, add a section to it.

8. **Record** one row for each range, the risk range first:
   `bee deep-verify record --from <from> --to <to> --scope <all|risk> --outcome <clean|filed|blocked> --faults <n> --serious <n> --actor <name> --report docs/history/deep-verify/<to>.md`
   - `--from` and `--to` are full commit ids.
   - `--faults` counts each fault that reproduces in the range, also one with an
     older item. Count a fault one time, in the first range that shows it.
   - `clean`: checked, 0 faults. `filed`: checked, with faults. `blocked`: the
     check of the range did not finish, and the row moves no mark.
   - A wrong row: `bee deep-verify void --id <row> --reason <text>`, then
     record again.

9. **Commit** on main before you end, because an uncommitted row stops a
   release. Commit only what this run changed of
   `docs/history/deep-verify/<to>.md`, `.bee/deep-verify.jsonl`,
   `.bee/audit.jsonl` and `.bee/backlog.jsonl`: `git add -N <new files>`, then
   `git commit -m "Record the deep run to <to>" -- <those paths>`.
   The rules of the project come first. When they forbid a commit on main, or
   main is not checked out there, make a worktree as they say, write the report
   there, run step 8 from it and commit the report on its branch. The `.bee/`
   rows stay uncommitted in main. Name the branch and each file that waits.

10. **Reply.** Give the outcome, the ranges, the report path, the item ids, the
    fault and serious counts, the two marks that `record` printed, what you did
    not check, and what waits for a commit or a merge.

## Schedule

The owner sets the schedule.

- Turn the signal on: `bee config set --key deep_verify.enabled --value true`.
- Name the risky code (data loss, security, migration, writes into other
  projects, install, upgrade, release):
  `bee config set --key deep_verify.risk_paths --value '["<glob>"]'`.
  A release warns about risky code with no deep run. It blocks nothing, unless
  `deep_verify.release_gate` is `before_release`.
- `bee upkeep due --kind deep --json` exits 10 when a run is due. After a
  finished `all` run it stays quiet for `deep_verify.cadence_hours` (default
  24). A run by hand needs no due signal.
- `scripts/schedule.sh <project-id> <project-root> [dispatch flags]` of this
  skill asks that verb. It stops on exit 0. On exit 10 it sends
  `/bee-deep-verify` to the project leader with `waggledance dispatch`, one
  time for each UTC day at most. One cron line:

```
0 2 * * * sh <skill-folder>/scripts/schedule.sh <project-id> <project-root> --provider claude --thinking high
```

Each such run is a fresh agent. The default turn limit is one hour, so record a
range that does not fit as blocked. Cron has a short `PATH`: set one in the
crontab that finds `waggledance` and `git`.

## Headless

A scheduled run has no user. Never wait for an answer. A question that only a
person can answer ends the run as blocked, with the question in the reply.

## Handoff

Deep run recorded. Invoke bee-hive skill.
