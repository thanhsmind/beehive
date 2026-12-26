# Storage budget

Bee gives each test run its own folder, stops the run at a limit, and gives the space back.

## Commands

| Command | What it does |
|---|---|
| `bee storage run --feature <f> [--keep <path>]... [--json] -- <command>` | Run one command in a managed folder. |
| `bee storage status [--json]` | Show the limits, the charge of each feature and each run. It removes nothing. |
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
This version applies `test_data_bytes`. It only shows the cache and log limits.

## The charge

The charge of an entry is the disk blocks of `stat`, with at least 4,096 bytes.
Bee counts the blocks of one inode one time. Each name of that inode still costs 4,096 bytes.
`status` also shows files and logical bytes. It shows the physical estimate and the freed space as `not measured`.
When bee cannot read an entry, `status` names it and the total says `incomplete`.

## A managed run

The folder is `.bee/test-runs/<feature>/<run-id>/` in the checkout where the run starts.

| Entry | Content |
|---|---|
| `owner.json` | The identity of the run. Bee refuses a changed record. |
| `alive.lock` | The live bee process holds this lock. |
| `state.json` | The result, the end time and the reclaim state. |
| `data/` | Test data. `TMPDIR` and `BEE_RUN_DIR` point into it. |
| `kept/` | The `--keep` paths. Bee moves them here when the run ends. |
| `git-template/` | An empty folder for `GIT_TEMPLATE_DIR`. |

The command gets no standard input.
A feature name has letters, digits, `.`, `_` and `-`, and starts with a letter or a digit.
A kept path is relative and passes through no link.

| Exit code | Meaning |
|---|---|
| 0 | The command passed. |
| 90 | `storage_limit`: bee stopped the run, or refused the start. |
| 130 | A signal stopped bee, and bee stopped the run. |
| other | The exit code of the command. |

## Reclaim

A passed run has its `data/` removed at once, when its process group ended and each kept path moved.
Each other run keeps `data/` for 24 hours after its end.
When bee finds a run with a free lock and no end time, it writes the result `crashed` and that time.
A held lock means the run is live. A process id proves nothing.
A missing or unreadable lock or record means that bee keeps the run and names it.
`bee storage clean --run <id> --apply` frees one ended run before the 24 hours end.

Bee removes only `data/`, one entry after the other. It follows no link: it removes the link, not its target.
It keeps and names a mount, a device node, and an entry of another account.

## Who can remove

A person at a terminal can remove. For an agent session, a hook or a job with no terminal, the host decides.

1. `/etc/beehive/storage.json` with `"agent_reclaim": true` or `false` is the answer.
2. With no such file, the answer is `false` when `/etc/claude-code/CLAUDE.md` or `/etc/claude-code/managed-settings.json` exists.
3. On each other host the answer is `true`.

With `false`, bee removes nothing. It marks the run `waits_for_owner` and gives the command for the owner.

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

The tests in `tests/storage_contract.rs` that remove a file need `BEE_STORAGE_REMOVAL_TESTS=1`.
Without it they print `NOT RUN`. The test runner counts them as passed, so read the output with `--nocapture`.
They also need a host that permits agent reclaim, or a person who runs them at a terminal.
