# paseo-0224-support — CONTEXT

## Problem

Request sup-20261223-5b96, part 2: bee must work with the latest Paseo, 0.22.4. The owner also saw 5 Paseo workspaces for one git worktree.

## What was checked on 0.22.4

The leader ran each Paseo call that bee makes against the installed daemon on 2026-12-23.

| Call | Result |
|---|---|
| `run`, `inspect`, `agent wait`, `logs`, `project ls`, `workspace create`, `workspace archive`, `archive --force`, `import` | works |
| `send` with steer, queue and interrupt, `send --prompt-file`, `stop` | works |
| `permit allow --all`, `permit deny <id>` | the arguments are accepted; no real permission request was open |
| `ls --label bee_job` | refused; corrected in paseo-live-count |
| `ls --global --label bee_job=<id> --json` | works, but leaves out background agents |
| `workspace ls --json` | works, but leaves out background workspaces |
| `run --workspace <archived id>` | refused: `WORKSPACE_NOT_FOUND`, exit 1 |

## Cause of the duplicate workspaces

`ensure_and_record` reads the record, lists the workspaces, creates one and writes the id, and holds no lock. Paseo does not join two workspaces of one directory. Five real `bee herding run` processes at the same time made 5 workspaces, with a record and without one.

Why no id was recorded when the worktree was made:

- `bee worktree register` makes no workspace record at all, so there is no place for an id.
- `bee worktree new` outside Paseo, or with a Paseo error, makes a record without an id. The session hook does the same.

The advisor confirmed the race and added the register path and the stale id. The leader found the background case.

## Locked Decisions

Contract decision: d4fa93de-29d5-4310-a939-0f6be803dd4c.

| ID | Decision |
|----|----------|
| D1 | One worktree gets one Paseo workspace. bee holds a store lock while it lists, creates and records. The lock name comes from the checkout root directory, not from a record id, because a record can be missing. |
| D2 | Inside the lock bee reads the record and the list again before it creates. When the lock stays busy, bee stops with a message that says to run the command again. bee never creates a workspace without the lock. |
| D3 | `bee worktree register` makes the workspace record and tries the Paseo registration, the same as `bee worktree new`. A Paseo error does not fail the register. |
| D4 | bee checks a recorded id against the list of active workspaces. When the list is readable and the id is not in it, bee gets a new workspace and replaces the id. When the list is not readable, bee keeps the recorded id. Outside Paseo this list is the only new call, and it runs only when a record holds an id. |
| D5 | bee lists workspaces with `--background` and uses a visible workspace before a background one. A Paseo that does not know the flag gets the call without the flag. |
| D6 | bee never archives an extra workspace itself, because it cannot know who made it, and Paseo archives the agents of a workspace with it. bee prints one line that names the extra ids and the command. |
| D7 | The search for one job after a failed spawn uses `ls -a`, so that it also finds a background agent. |

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/bee-herding/the-paseo-channel.md | suspect | holds each Paseo call and the workspace rules |
| docs/knowledge/areas/worktree-parallelism/entering-creating-and-registering.md | not graded | holds the difference between new and register |

### Code

| Path | What it decides |
|------|-----------------|
| packages/bee-rs/crates/bee/src/verbs/worktree/paseo_ws.rs | finds, makes and records the workspace |
| packages/bee-rs/crates/bee/src/verbs/worktree/registry.rs | the register verb |
| packages/bee-rs/crates/bee/src/herding/paseo.rs | the Paseo command lines and the list match |
| packages/bee-rs/crates/bee/src/herding/run.rs | the workspace of a run and the search after a failed spawn |
| packages/bee-rs/crates/bee/src/lock.rs | the wait and the takeover of a store lock |
| packages/bee-rs/crates/bee/src/verbs/workspace_store.rs | the workspace record |
