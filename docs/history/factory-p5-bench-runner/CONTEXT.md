# factory-p5-bench-runner — Context

## Feature Boundary

Phase P5 of the factory plan (`docs/history/research/warp-self-improving-factory-plan.md` § "P5 (r1: P4) — Benchmarks from bee's own history", PBI `p-29548507`), runner part only: a verb that runs benchmark tasks under the owner's bounds (decision `40f1da30`) and a report verb. Choosing the 5 tasks and running the batch come after this feature.

## What exists today

- A two-run trial ran from scripts in `.bee/tmp/` (`bench_run.py`, `bench_score.py`) through `bee herding run --session-model <setup>` in detached worktrees at a base commit (decisions `2155a7ff`, `130dbfe2`).
- The trial scorer summed `usage` on every transcript line and overstated tokens 1.6–2x; `job.json` `usage` and a per-message-id sum agree (advisor report `.bee/mailbox/job-1797167296960-3388629-1/report-1.md`).
- `bee herding run` takes `--ceiling` and `--idle-timeout`; `bee herding cancel` stops a job; `activity.json` names the live transcript path.

## Locked Decisions

- D1: A task file is `.bee/bench/tasks/<id>.md`: frontmatter `id`, `base` (commit), `check` (one or more shell commands that must exit 0 in the run worktree), `forbid` (paths and refs the run must not read), then the request body sent as the task.
- D2: `bee bench run --tasks <id,...> --setups <model,...> --runs <n> [--json] [--dry-run]` runs, for each task in order, every setup `n` times, finishing one task before the next. Each run gets a fresh detached worktree at `base` under the repo's sibling `<repo>--bench-<task>-<setup>-<k>` and runs `bee herding run --task-file - --cwd <wt> --feature bench-<task> --role code --session-model <setup> --ceiling 2700 --idle-timeout 900`.
- D3: Tokens are counted from the live transcript, one usage per message id (output, cache_read, cache_write, input). The runner polls while the job runs and cancels it with `bee herding cancel` when a per-run cap is crossed.
- D4: Caps come from `.bee/config.json` `bench` with the owner's defaults: `run_output 100000`, `run_cache_read 8500000`, `run_secs 2700`, `idle_secs 900`, `batch_output 1500000`, `batch_cache_read 125000000`, `max_capped 3`. Before each launch the runner stops the batch when the remaining batch budget is below one run's cap; it stops for the owner after `max_capped` capped runs. Both setups get the same caps.
- D5: After a run: run every `check` command in the worktree; scan the transcript for any `forbid` entry and mark `contaminated`. One row `bee-bench-run/1` per run in `.bee/bench/runs.jsonl`: task, setup, k, base, outcome (`correct`, `wrong`, `capped`, `contaminated`, `error`), cap name if capped, tokens, secs, commit of the run, check results. A capped run counts as not correct.
- D6: `bee bench report [--json] [--batch <id>]` prints one row per task and setup: runs, correct, capped, contaminated, mean and min–max of output tokens, cache-read and seconds, and a footer naming what the numbers cannot show (run count, one repo, task choice).
- D7: The run worktrees are removed after scoring unless `--keep`.

## Read set

### Knowledge

| Concept | Why it matters |
|---------|----------------|
| `docs/knowledge/areas/workflow-state/eval-upkeep.md` | The eval report shape the bench report sits beside. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/verbs/eval_group.rs` | A verb group of the same family. |
| `packages/bee-rs/crates/bee/src/herding/` | `herding run`, `cancel`, job.json and activity.json. |

## Outstanding Questions

None.
