# paseo-nested-worktree-cwd — delivery

## Cause

`workspace_store::record_for_dir` selected the deepest workspace record whose root was a path prefix of the run cwd. A worktree inside the main checkout, with no record of its own, matched the main record. The first nested worktree wrote its Paseo workspace id into that record. Each later nested worktree read that id and passed it as `paseo run --workspace`, so its worker started in the first worktree. The full chain is in `CONTEXT.md`.

## Fix

A record now matches only when no other checkout root (a `.git` entry) sits between the record root and the cwd. The change is in `record_for_dir` (`packages/bee-rs/crates/bee/src/verbs/workspace_store.rs`). Contract decision `f8ae134b-9b8d-4333-97f4-7631740dcc8f`.

Commits on branch `fix/paseo-nested-worktree-cwd`:

- `3804ad173` — fix.
- `918c0cd04` — cause and locked decisions.
- `b6fcb41d4` — four tests in `packages/bee-rs/crates/bee/src/verbs/worktree/paseo_ws.rs`.

## Proof

Command:

```text
cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- paseo_ws workspace_store
```

Red on base `f611fb1f9`: 25 passed, 2 failed.

- `nested_worktree_without_a_record_has_no_recorded_id`: left `Some("wks_social")`, right `None`.
- `nested_worktree_creates_its_own_workspace_and_leaves_the_main_record`: left `"wks_social"`, right `"wks_ceo"`.

Green on the fix: 27 passed, 0 failed.

## Open for the owner

Ids that are already recorded do not change (D3). A main record that holds a wrong id still applies to a run whose cwd is in the main checkout.

## Live proof, 2026-12-23

Two real Paseo workers ran through `bee herding run` with a binary built from `7a4af8a62`. The main record had no Paseo id, and neither worktree had its own record.

| Worker | Worktree | Paseo workspace | Agent cwd |
|---|---|---|---|
| `bee-pssd-1-481-165095-1` (first) | `.claude/worktrees/pi-stub-stdin-drain` | `wks_345ca04daf863942` | its own worktree |
| `bee-run-ive-nested-a` (second) | `.claude/worktrees/paseo-nested-worktree-cwd` | `wks_5121ffd961d44287` | its own worktree |

The second worker printed its own worktree from `pwd`. The main record still had no Paseo id after both runs.

A different limit appeared. In this machine's agent sandbox, a Paseo worker in a nested worktree sees the main checkout as read-only. It cannot write its mailbox result, so its run does not finish.
