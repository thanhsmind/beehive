# vr-31t — independent check of vr-31

PRD BEE-04, decision D14. Tester for cell vr-31, commit `1105ecf5b97e71b81ba8d59c86575ecfe104337d` (found with `git log --grep 'cell: vr-31$'`). Worktree HEAD `693c21495`. No product code changed. No model run.

Result: vr-31 holds. Each bench directory is a standalone clone outside the store. Inside the clone, `bee status` resolves to the clone and not the store, and the clone holds no `.bee/bench`.

## Setup

- Binary: `cargo build --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee`. Exit 0. The binary was already up to date with the sources: `Finished release profile ... in 0.02s`.
- The check-only mode removes each directory after its check, so I ran it with a probe. The probe was a `rg` shim at `/tmp/vr31t-probe/bin/rg`, outside the repo. The resume task's check command calls `rg` with the clone as cwd. On each call, the shim logged these from that cwd, then ran `/usr/bin/rg` with the same arguments:
  - `git rev-parse --path-format=absolute --git-common-dir`, `--git-dir` and `--show-toplevel`
  - `git remote`, the worktree count and `HEAD`
  - whether `.bee/bench` and `.bee` exist
  - `bee status` and `bee status --json`, run with the `BEE_HERDING_*` variables unset

  The task's verdict comes from the real `rg`, so the probe does not change it.
- Before and after: the store had 9 linked worktrees and 90 lines in `.bee/bench/runs.jsonl`.

## Cases

| # | Command | Exit | Result |
|---|---|---|---|
| 1 | `bee bench run --tasks resume --setups opus --runs 1 --dry-run --json` | 0 | `planned[0].worktree` = `/tmp/bee-bench-runs/beehive--bench-resume-opus-1`. This is under the system temp dir, not next to the store. `dry_run: true`, with the caps listed. |
| 2 | `bee bench run --tasks resume --setups opus --runs 1 --dry-run` | 0 | `bench run (dry run, nothing written):` / `resume opus #1 -> /tmp/bee-bench-runs/beehive--bench-resume-opus-1` |
| 3 | `PATH=/tmp/vr31t-probe/bin:$PATH bee bench run --tasks resume --check-only --json` | 0 | `ok: true`, `base_red: true`, `reference_green: true`, `regression_red: true`, `notes: []`. Took 60.6 s. |
| 4 | Probe log from case 3: the git common dir in each of the 3 directories (5 `rg` calls) | — | Each common dir is the directory's own `.git`, for example `/tmp/bee-bench-runs/beehive--bench-resume-check-base/.git`. `git-dir` and `toplevel` are the same directory. Remotes: none. Worktree count: 1. HEAD: `8faefb53acfa400bd2f690804c2f1b2591d917e2`, which is the task's `base`. |
| 5 | Probe log: `bee status` inside each directory | 0 | `bee status --json` gives `"root": "/tmp/bee-bench-runs/beehive--bench-resume-check-<label>"`. The text output shows `Phase: idle \| Mode: none \| Feature: none` and every gate `pending`. For contrast, `bee status --json` from this worktree gives `"feature": "verify-results"`. So the status inside the clone reads the clone's own state, not the store's. |
| 6 | Probe log: `.bee/bench` inside each directory | — | `.bee/bench: absent` in base, reference and regression. `.bee` itself is present: it holds the files tracked at base, such as `.bee/bin`, `.bee/cells` and `.bee/playbooks`. |
| 7 | `ls -A /tmp/bee-bench-runs` after case 3 | 0 | Empty: every check directory was removed. |
| 8 | `git -C <store> worktree list \| wc -l` before and after | 0 | 9 and 9. Case 3 added no linked worktree to the store. |
| 9 | `wc -l < <store>/.bee/bench/runs.jsonl` before and after | 0 | 90 and 90. Neither mode wrote a run row. |
| 10 | Cell verify: `PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- bench` | 0 | `test result: ok. 58 passed; 0 failed; 0 ignored; 0 measured; 6628 filtered out`. Both new tests pass: `bench_run_directory_is_a_standalone_clone_with_its_own_git_common_dir` and `bench_run_clone_refuses_a_path_inside_the_store_and_an_unknown_base`. |
| 11 | Round proof: `cargo clippy ... -- -D warnings && cargo test --release --no-fail-fast ...` | not run | The worker guard refused it: `it starts the full suite ... The full suite runs once per feature through bee test, not inside a cell.` I followed the refusal. |

## Findings

- No red result for vr-31.
- The store still lists 2 linked worktrees in the old naming, next to the store: `/mnt/data/Projects/goglbe/beehive--bench-elti-opus` (`f776ef771`) and `beehive--bench-elti-sonnet` (`f862953cc`). Case 3 did not create them: the worktree count was 9 before and after. They come from batches run before vr-31, and vr-31 does not clean them up. They are outside this cell's scope.
- The clone holds `.bee` state tracked at the task base, such as old `.bee/cells`. That state is the base's own snapshot and not a route to the store: case 5 shows `bee status` resolves to the clone. This does not break the vr-31 claims. A later task with a newer base carries a newer snapshot of tracked `.bee` files.
- A guess, not tested: the vr-31 report says the same, and this check did not test it either. An agent can still read absolute paths that the OS allows, such as the store checkout.
