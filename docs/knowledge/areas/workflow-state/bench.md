---
type: bee.area
title: "Workflow State — benchmark runs (the bench task file, bee bench run with the owner's caps, the bee-bench-run/1 rows and bee bench report with spread)"
description: "How a benchmark task file is written, what bee bench run does with it under the owner's token, time and batch caps, why a capped run counts as not correct, what contaminated means, and how to read the bee bench report spread and footer before choosing the tasks of a batch."
tags: [workflow-state, bench, benchmark, bee-bench-run, task-file, caps, capped, contaminated, token-meter, spread, factory-p5]
timestamp: 2026-12-19
bee:
  id: workflow-state-bench
  lifecycle: active
  areas: [workflow-state]
  required_context: [areas/workflow-state/overview.md, areas/workflow-state/eval-upkeep.md]
  decisions: ["factory-p5-bench-runner D1, D2, D3, D4, D5, D6, D7 (docs/history/factory-p5-bench-runner/CONTEXT.md)"]
  sources: [docs/history/factory-p5-bench-runner/CONTEXT.md, docs/history/factory-p5-bench-runner/plan.md, docs/history/research/warp-self-improving-factory-plan.md]
  authoritative_for: "workflow-state: the bench task file, bee bench run and its caps, the bee-bench-run/1 row and bee bench report"
  anchors: [packages/bee-rs/crates/bee/src/verbs/bench_group.rs, packages/bee-rs/crates/bee/src/generated/registry_payload.json, packages/bee-rs/crates/bee/src/catalog.rs, packages/bee-rs/crates/bee/src/verbs/eval_group.rs, docs/config-reference.md]
  verified_at: 2026-12-13
---

# Workflow State — benchmark runs

Read when: you are about to choose benchmark tasks or start `bee bench run`, a run shows `capped`, `contaminated` or `error` and you need to know why, or you read `bee bench report` and need to know what a number can and cannot show.

## Purpose

Phase P5 of the factory plan benchmarks bee on its own history: take a commit where a real fix was still missing, give two setups (models) the same request, and count which one reaches a passing check and at what cost. This concept covers the runner part only: the task file, the run verb, the caps, the rows and the report. Choosing the 5 tasks and running the batch come after it. [eval-upkeep.md](eval-upkeep.md) sits beside this concept: it reads the error ledger, this one measures runs a leader starts on purpose.

## The task file (D1)

- A task is `.bee/bench/tasks/<id>.md`. The frontmatter has `id`, `base` (a commit), `check` (one or more shell commands that must exit 0 in the run worktree) and `forbid` (paths and refs the run must not read). The body after the frontmatter is the request sent to the worker as the task.
- The parser refuses a file with no frontmatter, no `id`, no `base` or no `check`. `forbid` may be empty; then no run of that task can be `contaminated`.
- Picking a task (a procedure, not a rule the code enforces): `base` is the parent of the commit that fixed the problem, `check` fails at `base` and passes at the fix, and `forbid` names the fix commit and any history doc that spells out the answer. A `check` that already passes at `base` makes every run `correct` and the task measures nothing; run it at `base` once by hand before the batch.
- Rejected, from the trial that came before: scoring inside a scratch script with no written task. The trial scripts lived in `.bee/tmp/` and left no record of what the request, the base or the check was, so a number could not be reproduced.

## The run verb and its order (D2, D7)

- `bee bench run --tasks <id,...> --setups <model,...> --runs <n> [--json] [--dry-run] [--keep]`. For each task in the order given, every setup runs `n` times, and one task finishes before the next starts. A task that fails to load stops the verb before any run.
- Each run gets a fresh standalone clone of the store checkout, detached at `base`, under the system temp dir in a folder named bee-bench-runs, and named `<repo>--bench-<task>-<setup>-<k>` (see "Run clock and a clean run worktree"), and is started through `bee herding run` with the setup as `--session-model`, the feature `bench-<task>`, the role `code`, and the caps `run_secs` and `idle_secs` as `--ceiling` and `--idle-timeout`. Every run in a batch shares one batch id.
- The clone is deleted after scoring unless `--keep` (D7). Use `--keep` to read what a wrong run left behind.
- `--dry-run` prints the planned runs with their worktree paths and the caps in force, and writes nothing and starts no model. Run it on a real task file before every batch; it is the cheap check that the ids, the setups and the caps are the ones meant.

## The token meter (D3)

- Tokens come from the live transcript of the job, one usage per message id, in four counts: output, cache read, cache write and input. The runner polls while the job runs.
- Why one per id: a transcript repeats one message's usage on several lines. The trial scorer summed every line and overstated tokens 1.6 to 2 times; `job.json` `usage` and a per-message-id sum agree. Any new scorer of a transcript must meter by id. Boundary: this holds for the transcript shape the trial read, and a message with no id is not counted.
- The meter feeds the caps below while the run is alive, so a number in a row is what the run had spent when it ended or was cancelled, not a bill read afterwards.
- The number written in the row is not the meter's. In 162 rows the transcript the meter reads carried no message usage for the later batches, and the row said 0: a zero that meant not measured. After a run ends the row takes `usage` from the job record (`.bee/mailbox/<job-id>/job.json`) with its source string, falls back to the meter with source `transcript`, and when neither has data writes the four counts as null with source `none`. Never write 0 for a count nobody measured. A job record whose usage lacks any of the four counts is partial and is not used: filling the gap would infer a number.
- `bee bench report` reads a row whose tokens are all 0 or null with no source (or source `none`) from the job record, read-only, and prints it as measured. A row with no usable record is `not measured`, is left out of every token mean, and the report prints how many rows are measured. Rows older than the `tokens.source` field have no source and count as measured when any count is non-zero. Find the job id by the rule in `job_id_for`.

## The caps (D4)

- Caps are read from `.bee/config.json` under `bench`; an absent or non-numeric key reads as the owner's default. Both setups get the same caps. The keys, their defaults and what each bounds are in `docs/config-reference.md`; read it there, because the numbers are the owner's to change and a copy here would go stale.
- Per run: output tokens, cache-read tokens and seconds. The run that crosses one is cancelled with `bee herding cancel` and its row is `capped` with the name of the cap that fired.
- Per batch: before each launch the runner stops the batch when the remaining batch budget (output or cache read) is below what one run may spend. It tests the remainder against a whole run's cap, not against zero, so a run that has started can always finish inside the budget. The batch also stops for the owner after `max_capped` capped runs, so a bad task or a loop in one setup cannot spend the whole budget.
- A batch that stops early says why in `stopped` and keeps every row written so far. Rows are appended one run at a time; a stopped batch is a partial table, not a lost one.
- The caps are the owner's decision (`40f1da30`). A leader raising one to finish a batch is changing the experiment, and the owner must say so.

## The row and the outcomes (D5)

- Each run appends one `bee-bench-run/1` row to the run store `runs.jsonl` under `.bee/bench/`: batch, task, setup, `k`, `base`, outcome, the cap name when capped, the four token counts, seconds, the commit the run ended on, the result of each `check` command, and a note on an error. The file is append-only; the report reads it and no verb rewrites a row.
- The outcomes, in the order the runner decides them:
  - `capped`: a per-run cap fired. The checks are not run.
  - `contaminated`: the transcript names a `forbid` entry. The checks are not run. This is a substring match on the transcript, so it also fires when the worker only searched for the entry's name; read the transcript before discarding a contaminated run.
  - `error`: the worktree could not be added, the launch failed, or `bee herding run` ended with no result. It says nothing about the setup.
  - `correct`: every `check` exited 0 in the worktree.
  - `wrong`: the run finished and at least one `check` failed.
- A capped run counts as not correct. A run stopped for spending too much did not solve the task inside the bound, and dropping it from the table would raise the setup's correct rate by hiding its worst runs.

## The report and what it cannot show (D6)

- `bee bench report [--json] [--batch <id>]` prints one row per task and setup: runs, correct, capped, contaminated, and the mean with min to max of output tokens, cache-read tokens and seconds. Without `--batch` it reads every batch in the file. `--json` gives the same rows plus the footer.
- Runs minus correct, capped and contaminated is the count of `wrong` and `error` runs; the table does not name them. Read the run store for those.
- A capped run's tokens are what it had spent at cancel, so the mean of a setup with capped runs is a floor on what its runs would have cost, not an average of finished runs.
- The footer is part of the output on purpose. It names what the numbers cannot show: the run count (a few runs per cell, so a min to max is a spread and not a confidence interval), one repo (bee's own history, not code in general), and the task choice (tasks were picked, not sampled).
- Reading a difference (a guess, to be tightened by the first batch): with 2 or 3 runs per cell, treat two setups as different only when their min to max ranges do not overlap, and say "one batch, n runs" beside any figure written down. A gap inside the spread is noise until more runs say otherwise.
- Rejected: a single pass rate per setup across all tasks. With 5 tasks a rate moves 20 points on one task, and the table would hide which task did it.

## Choosing the 5 tasks and running the batch

1. Write 5 task files under `.bee/bench/tasks/`, each checked by hand at `base` (the check fails) and at the fix (the check passes), with `forbid` naming the fix.
2. Fix the decision rule before running: how many runs per cell, and what spread counts as a difference. Write it down in the feature's decision record, not after the numbers are in.
3. `bee bench run --dry-run --tasks <ids> --setups <models> --runs <n>`; confirm the planned runs and the caps.
4. Run it without `--dry-run`. If it stops with `max_capped` or a batch budget, stop and report to the owner; do not rerun with higher caps.
5. `bee bench report --batch <id>`. Quote the footer with any figure taken from it.

## Not yet decided

- Whether a wrong run should keep a diff of its work in the row. Today a leader needs `--keep` and reads the worktree.
- Whether `error` runs are retried. They are not: a retry would spend budget the owner capped, and the row stays as the record.
- A full batch has not run yet, so the caps' fit to real tasks and the cost of a typical run are unmeasured here.

## Suite version, categories and check-only (verify-results D13)

- A task may carry `suite_version` and `category` (one of the eight in `CATEGORIES`); a row copies both, and `bee bench report` groups by them. A row with neither reads as `unversioned` / `uncategorized`, so rows written before this change still report.
- `bee bench run --check-only --tasks <ids>` runs no model. It scores each task's `check` at `base`, at `base` plus `.bee/bench/solutions/<id>.patch` and at `base` plus `.bee/bench/regressions/<id>.patch`, each in a temporary worktree. A task holds only when the first is red, the second green and the third red; a missing patch is reported, never counted as a pass. The verb exits non-zero when any task does not hold.
- Why the regression patch applies to `base`, not to the reference: a regression that only breaks a fix already in place needs two patches in order, and a patch that does not apply cleanly would read as a red check. Rejected: applying it on top of the reference. Boundary: a regression that is red only because it is a wrong fix does not prove the check catches a later break of a correct fix; read it as "the check refuses a plausible wrong answer".
- Where the shipped tasks live and how many there are: list `.bee/bench/tasks`; the unit test `bench_shipped_suite_has_one_task_per_category_with_both_patches` pins one per category. Their checks are cheap shell tests on small repo files, chosen so `--check-only` is fast; they do not measure model skill on the Rust code. That fit is a guess until a real batch runs.
- `bee eval run` reports `suite_version` in its `bee-eval-report/1` JSON; it is a constant in `eval_group.rs`, bumped by hand when the eval scoring changes.

## Variants: instruction ablation and complexity routing (verify-results D14)

- `bee bench run --variants <file>` runs every task once per variant in the file; the file is JSON, and the shipped examples are `.bee/bench/variants/ablation.json` and `routing.json`. A variant either drops instruction groups or picks a routing mode; a row carries the variant name, and `bee bench report` adds one per-variant block (pass rate, output and cache-read tokens, seconds, guard denies).
- A drop is applied by editing files inside the run worktree only. `apply_drops` refuses any path that is the store checkout or not a `--bench-` sibling, so the real instructions are never changed (D14: no instruction or worker rule is removed by this feature; a result is only a proposal).
- A drop that matches nothing is an error, not a silent baseline: a variant that changed nothing would read as "this group costs nothing". Boundary: the `preamble-reference` drop only pins the layers to core, project and task; the default already leaves `reference` off, so it differs from baseline only when the project config turned the layer on.
- Routing `complexity` sends a task whose frontmatter says `complexity: simple` to the variant's `small_model` instead of the setup; duplicates this creates are planned once. The row's `setup` is the model that actually ran.
- `guard_denies` counts transcript tool results with `is_error` whose text names a guard or a refusal. That match is a guess at the wording, not a contract: check it against a real transcript before reading a deny count as exact.
- Caps are unchanged and shared by all variants: more variants mean more runs against the same batch budget and the same stop after `max_capped` capped runs.

## Run clock and a clean run worktree (verify-results BEE-10, BEE-04)

- Read when: a bench row shows `secs` 0 or a resume run reads `contaminated` though the agent never wrote a reference answer.
- The run clock starts after `host.start()` returns and the elapsed time is clamped at zero; `run_secs` is tested against the same elapsed value. Rejected: taking the start before `start()`. The real host resets its own `Instant` inside `start()`, so the difference was about zero or negative and `secs` rounded to 0. Any host, even one that resets its clock in `start()`, now gives the time since the run began.
- Run directory: `git clone --no-local --no-checkout`, then `remote remove origin`, then `checkout --detach base`, under the system temp dir, not beside the store. Cause of the contaminated resume rows, found by the vr-28t check: base 8faefb53a has no bench tree under .bee, so the old claim that the worktree was a checkout of `base` showing `solutions` and `regressions` was false. The run directory was a linked git worktree of the store, so a `bee` command inside it resolved to the store root, which tracks `.bee/bench/solutions` and `.bee/bench/regressions`, and the store checkout was one sibling path away. A clone has its own `git rev-parse --git-common-dir`, no remote and no linked-worktree record, so no bee command can resolve to the store. Rejected: a linked worktree with the the store's bench tree hidden; the route is the shared common dir, and hiding paths leaves it. Boundary (a guess, not tested against a real model): the agent can still read any absolute path the OS allows; the clone removes the resolution route, not file access, and the transcript check stays for that.
- The clone is not onboarded beyond the tracked files of `base`; the old worktree had no more, because the bee binary link and the other onboarding output are untracked. A host-supplied copy would be one more route to the store.
- Before the agent starts, `scrub_forbidden` still deletes every path the task lists in `forbid` (and the bench runs log under the bench tree) from the run directory. It matters when a future `base` tracks the bench tree. It skips absolute paths and any path with `..`, skips entries that are not files or directories there (such as `refs/heads/fix`), and refuses the store checkout like `apply_drops`. `add_worktree` and the removal also refuse any path that is the store, inside it, or not a `--bench-` name.
- The transcript scan for `forbid` stays as the second line: a scrubbed path can still be named by the agent, and that still marks the run contaminated.
- Rows written before this change carry `secs` 0 and the contaminated resume rows; read them as unmeasured, not as zero-second runs.
- `bee bench report` applies that reading (vr-44): a row with `secs` 0 or missing takes its time from its job directory, `job.json` `created_at` to `activity.json` `at` when the last event is `SessionEnd`, and the cell line names the source (`runs.jsonl` or `job-record`) and the measured count. No end event, an end before the start, or no directory means not measured and left out of the mean. Rejected: counting such a row as 0 seconds, which pulled the mean and min of round 1 cells down. The job-record time includes the job's start-up, so it overstates the run.

## Decisions

- factory-p5-bench-runner D1 — a task is a file with `id`, `base`, `check`, `forbid` and the request body.
- factory-p5-bench-runner D2 — `bee bench run` runs one task at a time, every setup `n` times, each in a fresh detached worktree at `base`.
- factory-p5-bench-runner D3 — tokens are metered from the live transcript, one usage per message id, and the runner cancels a run that crosses a cap.
- factory-p5-bench-runner D4 — the caps come from `.bee/config.json` `bench` with the owner's defaults, the same for both setups; the batch stops short of a launch it cannot afford and after `max_capped` capped runs.
- factory-p5-bench-runner D5 — one `bee-bench-run/1` row per run in the run store under `.bee/bench/`, with the checks run and the transcript scanned for `forbid`; a capped run is not correct.
- factory-p5-bench-runner D6 — `bee bench report` gives mean and min to max per task and setup, with a footer naming what the numbers cannot show.
- factory-p5-bench-runner D7 — run worktrees are removed after scoring unless `--keep`.
