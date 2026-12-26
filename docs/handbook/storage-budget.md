# Storage budget

Bee gives each test run its own folder, stops the run at a limit, and gives the space back.

## Commands

| Command | What it does |
|---|---|
| `bee storage run --feature <f> [--keep <path>]... [--json] -- <command>` | Run one command in a managed folder. |
| `bee storage status [--physical] [--json]` | Show the limits, the charge of each feature and each run. It removes nothing. |
| `bee storage clean [--run <id>] [--apply] [--json]` | Show what bee can remove. `--apply` removes it. |
| `bee storage audit [--json]` | Show each removal, each refusal and each stopped run. |
| `bee storage cache` | Reserved name. It is not available. |

## Limits

The program holds the defaults. 1 MB is 1,000,000 bytes.

| Key in the `storage` section | Default |
|---|---|
| `test_data_bytes`, for one feature with all runs in all worktrees | 1 GB |
| `project_cache_bytes` | 200 MB |
| `machine_cache_bytes` | 2 GB |
| `log_bytes` | 10 MB |
| `log_copies` | 2 |

A config can only make a limit lower. A higher value has no effect, and `bee storage status` names it.
The 24 hours of a failed run are fixed. A `failed_run_hours` value has no effect.
This version applies `test_data_bytes`, `log_bytes` and `log_copies`. It only shows the cache limits.

## Logs

These logs in `.bee/logs` turn at the limit: `compaction.jsonl`, `contention.jsonl`, `dispatch.jsonl`,
`errors.jsonl`, `hooks.jsonl`, `timings.jsonl` and `tools.jsonl`. An old copy has the suffix `.1` or `.2`.
`.1` is the newer copy. A turn after the second copy drops the oldest copy.
`test-results.json`, `scribing-runs.jsonl` and the stores of decisions, cells, backlog and audit never turn.

## The charge

The charge of an entry is the disk blocks of `stat`, with at least 4,096 bytes.
Bee counts the blocks of one inode one time. Each name of that inode still costs 4,096 bytes.
`status` also shows files and logical bytes. It shows the freed space as `not measured`.
`status --physical` shows the physical estimate: Exclusive plus Set shared of `btrfs filesystem du -s --raw`.
Without that program or a btrfs file system, the estimate is `not measured`.
The estimate is not the space that a removal gives.
When bee cannot read an entry, `status` names it and the total says `incomplete`.

## A managed run

The folder is `.bee/test-runs/<feature>/<run-id>/` in the checkout where the run starts.

| Entry | Content |
|---|---|
| `owner.json` | The identity of the run. Bee refuses a changed record. |
| `alive.lock` | The live bee process holds this lock. |
| `state.json` | The result, the end time and the reclaim state. |
| `data/` | Test data. `BEE_RUN_DIR` points to it. The temp variables point to `data/tmp`. |
| `kept/` | The `--keep` paths. Bee moves them here when the run ends. |
| `git-template/` | An empty folder for `GIT_TEMPLATE_DIR`. |

The command gets no standard input.

### The temp path

A unix socket path can have at most 108 bytes. `data/tmp` can be longer.
Thus bee makes one short link, `bee-<10 characters>`, in the system temp folder, and it points to `data/tmp`.
`TMPDIR`, `TMP` and `TEMP` give this link. Bee makes it with an exclusive create.
When bee cannot make it, the variables give the long path, and `owner.json` says why in `temp_long`.
`owner.json` names the link in `temp_link` before bee makes it.
Bee removes only this link, at the end of the run, after a check that it still points to `data/tmp`.
A caller that may not remove keeps the link. After a crash, `bee storage clean --apply` removes it.

`GIT_CEILING_DIRECTORIES` names `data/` and the run folder.
Thus git in `data/` does not find the repository around it.

A feature name has letters, digits, `.`, `_` and `-`, and starts with a letter or a digit.
A kept path is relative and passes through no link.

| Exit code | Meaning |
|---|---|
| 0 | The command passed. |
| 90 | `storage_limit`: bee stopped the run, or refused the start. |
| 130 | A signal stopped bee, and bee stopped the run. |
| other | The exit code of the command. |

## Reclaim

A passed run has its `data/` removed at once, when its process group ended, each kept path moved
and no process still uses it.
Each other run keeps `data/` for 24 hours after its end.
When bee finds a run with a free lock and no end time, it writes the result `crashed` and that time.
A held lock means the run is live. A process id proves nothing.

The command inherits the lock handle. Each descendant that keeps it holds the lock,
also after `setsid` and in another sandbox. So a run stays `live` while such a process lives,
also when bee was killed.
Bee frees `data/` only when a new handle can take the lock.
On Linux bee also looks in `/proc` for a process with its working folder, root, an open file or
`BEE_RUN_DIR` in `data/`. When it finds one, it keeps `data/`, names the process id, and never stops it.
A passed run then keeps `data/` for 24 hours.
Bee cannot see a process that closed the handle and is hidden from `/proc`.
A missing or unreadable lock or record means that bee keeps the run and names it.
`bee storage clean --run <id> --apply` frees one ended run before the 24 hours end.

Bee removes only `data/`, one entry after the other. It follows no link: it removes the link, not its target.
On unix bee opens `data/` and each folder below it as a handle that follows no link,
compares the handle with the entry that it checked, and removes each entry relative to that handle.
On another system it checks each parent folder again before each removal.
The audit row of a removal has the free bytes of the file system before and after.
Other programs change this number too.
It keeps and names a mount, a device node, and an entry of another account.

## Who can remove

A person at a terminal can remove. For an agent session, a hook or a job with no terminal, the host decides.

1. `/etc/beehive/storage.json` with `"agent_reclaim": true` or `false` is the answer.
2. With no such file, the answer is `false` on each host, because a real removal has no proof yet.

With `false`, bee removes nothing. It marks the run `waits_for_owner` and gives the command for the owner.

The constant `REMOVAL_PROVED` in `storage/reclaim.rs` holds the second answer.
It changes only after a real removal is proved in a permitted place on a committed build.
With `true`, the answer for a host with no file is `false` when `/etc/claude-code/CLAUDE.md` or
`/etc/claude-code/managed-settings.json` exists, and `true` on each other host.

## Rust interface

The module is `crate::storage`. Another verb that starts a test uses these calls.

```rust
let store = Store::of(&work_root);
let mut run = run::start(&store, Feature::parse(name)?, vec![KeepPath::parse("report.json")?])?;
let output = run.execute(&mut command)?;
let ended = run.end()?;
```

- `start` reclaims due runs of the feature, then refuses with the kind `storage_limit` at the limit.
- `execute` sets the variables, the process group and an empty standard input. It returns `std::process::Output`.
  Output of a piped stream is in `stdout` and `stderr`. You can call `execute` again for the next command.
  After a `storage_limit` or a signal stop, it starts no other command.
- `end` gives `outcome`, `data`, `keep_problems` and `limit_text`. Only `outcome` says if the run passed.
  A command that ends with code 0 can have the outcome `storage_limit`.
- A `Run` that you drop without `end` counts as a crash.

## Tests

`BEE_STORAGE_TEST_CLOCK=<RFC 3339 time>` gives a test clock. It works only for a run that started with it.
`status` and each audit row of that run say `test_clock`.

The checks in `tests/storage_contract.rs` that need a real removal, or a host that refuses one,
are marked `ignored`. A normal test run reports them as ignored, which means not run.
The owner or CI runs them with `BEE_STORAGE_REMOVAL_TESTS=1` and `--ignored`.
Each one fails when the variable is absent or the host does not fit:
a removal needs a host file that permits agent reclaim, or a person at a terminal.
The walk by folder handle, the host answer and the reader of the estimate have unit tests in their modules.
