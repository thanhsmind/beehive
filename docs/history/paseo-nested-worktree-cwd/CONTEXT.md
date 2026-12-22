# paseo-nested-worktree-cwd — CONTEXT

## Problem

A herding run on the Paseo channel starts a worker in the wrong worktree when the worktree sits inside the main checkout (for example `.claude/worktrees/<name>`).

Reported by anphabe-goglbe on 2026-12-22: workers for cells `ceo-review-ux-1` and `ceo-review-ux-2` (worktree `.claude/worktrees/ceo-review-ux`) started in worktree `social-playbook`.

## Cause

- `resolve_paseo_workspace` (`herding/run.rs`) takes the Paseo workspace id from `paseo_ws::recorded_for_dir(main_root, cwd)`.
- `workspace_store::record_for_dir` selects the deepest workspace record whose `root` is a path prefix of `cwd`.
- A nested worktree with no record of its own matches the record of the main checkout, because the main root is a prefix of the nested path.
- `paseo_ws::ensure_and_record` then writes the Paseo workspace id of the nested worktree into that main record.
- The first nested worktree that runs a worker sets the id. Every later nested worktree without its own record reads that id and passes it as `paseo run --workspace`. Paseo starts the worker in the directory of that workspace.

## Decisions

- D1. A workspace record matches a directory only when no other checkout root sits between the record root and the directory. A checkout root is a directory that holds a `.git` entry (file or directory). The record root itself is not a boundary.
- D2. The fix is in `record_for_dir`, the place where the wrong record is selected. `ensure_and_record` keeps its write, because after D1 it writes only to the record of the same checkout.
- D3. No change to stale ids that other projects already recorded. A main record that holds a wrong id still applies to runs whose cwd is the main checkout. The report names this for the owner.
