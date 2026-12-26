# Storage budget

Bee gives each test run its own folder, stops the run at a limit, and gives the space back.

## Commands

| Command | What it does |
|---|---|
| `bee storage run --feature <f> [--keep <path>]... [--json] -- <command>` | Run one command in a managed folder. |
| `bee storage status [--physical] [--json]` | Show the limits, the charge of each feature and each run, and the growth of the scratch areas. It removes nothing. |
| `bee storage clean [--run <id>] [--apply] [--json]` | Show what bee can remove. `--apply` removes it. |
| `bee storage clean --new-baseline [--apply] [--json]` | Show the new baseline of the scratch areas. `--apply` sets it. It removes nothing. |
| `bee storage audit [--json]` | Show each removal, each refusal and each stopped run. |
| `bee storage cache put --key <k> --from <folder>` | Publish a copy of a folder as an entry of the shared cache. |
| `bee storage cache put --key <k> -- <command>` | Publish what the command writes into `BEE_CACHE_BUILD_DIR`. |
| `bee storage cache path --key <k> [--copy <name>]` | In a managed run: give the entry, or a writable copy of it. |
| `bee storage cache release --key <k>` | In a managed run: end the hold of the run on the entry. |
| `bee storage cache list` | Show the scope, the charges, each entry and its live users. |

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

## The shared cache

The cache holds content that does not change: a runtime, a dependency, or a sample Git repository.
It lives one time for the machine. Writable data stays in the run.

- A key is a name, `-` and the SHA-256 of what decides the content, for example of a lock file or of the script
  that makes a sample. Bee checks the form. It cannot check that the digest is right.
- Two callers that ask for one key at the same time get one build and one entry. The second caller waits.
- Bee builds in `staging/` and publishes with one rename. A build that stops leaves no entry.
- While a command builds, bee measures `staging/`. At the smaller cache limit bee stops the command with each
  of its processes, makes no entry and gives `storage_limit`.
- An entry is read-only. Its content must work at any path, because bee moves it after the build.
- A link in an entry must not lead out of the entry. An absolute link to a place outside the cache stays.
- A user of an entry is a managed run. `path` records the run. The entry is in use while the lock of the run
  is held, until `release` or the end of the run. A lock that bee cannot open counts as held.
- `path --copy <name>` copies the entry to `data/<name>`. Every file and folder of the copy is writable.
  The copy shares blocks where the file system permits it, and is a plain copy elsewhere.
  Each case takes its own name. A name that is there already is refused.

A check keeps its own real repository when it needs a branch, a worktree, tracked or ignored files,
or a move of `HEAD` that the sample does not give. Else it takes a copy of the sample.

```sh
key=sample-$(sha256sum make-sample.sh | cut -d' ' -f1)
bee storage cache put --key "$key" -- sh make-sample.sh
bee storage run --feature my-feature -- sh -c 'bee storage cache path --key "$1" --copy case-1' sh "$key"
```

### The folder, the scope and the limits

The cache folder is `storage-cache/` in the global config folder of the account. The scope is then `account`.
The global config key `storage.cache_dir` names one shared folder that is there already. The scope is then `machine`.
When bee cannot write or lock, the scope is `degraded`, with the reason.
Bee changes rights only inside entries that it made. It changes no other cache.

The machine limit counts the whole cache folder, with stopped builds. The project limit counts the entries
that this repository asked for. Both use the charge. A worktree or an agent does not count a second time.

When a new entry does not fit, bee removes the least recently used free entry first. An entry with a live user
is never removed. When the free entries are not enough, bee removes nothing and refuses with `storage_limit`.
A caller that may not remove gets `storage_limit` with `waits_for_owner`, the entries that would go, and the
command for a person. On such a host a stopped or refused build stays in `staging/` and counts.
`list` names it. The next `put` of a caller that may remove takes it away.

## Logs

These logs in `.bee/logs` turn at the limit: `compaction.jsonl`, `contention.jsonl`, `dispatch.jsonl`,
`errors.jsonl`, `hooks.jsonl`, `timings.jsonl` and `tools.jsonl`. An old copy has the suffix `.1` or `.2`.
`.1` is the newer copy. A turn after the second copy drops the oldest copy.
With `log_copies` 0, a turn drops the log itself.

A turn that drops a copy is a removal. It needs the permission of "Who can remove".
Without it the log does not turn and grows, and no old copy is lost. `status` names the log with its bytes,
`waits_for_owner` and the command `bee storage clean --apply`. A person can run that command.
A turn that drops nothing needs no permission.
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

At the limit, and at a signal, bee stops the process group of the command and each descendant of the command,
also one in its own group, such as a command that `timeout` starts. It signals no other process.
A process that left the group and whose parent ended before the stop is not found in this way.

A caller that captures the output waits at most 2 seconds after the command ends. When a process still holds
the run, a passed run names it as `in_use` and keeps `data/`.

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

## Tests that bee starts

`bee test`, `bee test --affected` and the tests of `bee verify` use one managed run for all their commands.
The feature is the feature of the checkout, or `bee-test` when it has none.
A refused start and a stop at the limit make the record red. The excerpt starts with `storage_limit:`, and the
full text with the runs is in the failure log. `bee test` then ends with code 90.
The cell cap and the merge run no command. They read this record.
`run-core` starts its own managed run.

A session start runs `bee storage clean --apply` as a separate process when the repository has a run.
The session does not wait for it, and its failure changes nothing.

## Data outside a managed run

`.bee/tmp` and `.bee/spikes` of all worktrees are measured together, with the charge.
The first measurement is the baseline, in `.bee/test-runs/growth.json` of the main checkout.
Bee never removes this data by itself.
When the growth is above `test_data_bytes`, the write guard refuses a shell command that names a path there.

These pass without a check: a command that names no such path, a plain read, `rm`, `rmdir`, `unlink`
and each `bee storage` command. A redirect into such a path is a write.

The guard measures for at most 1.5 seconds. A result is used again for 60 seconds. A result above the limit
is always measured again. When a measurement passes its time, the guard does not try again for 60 seconds.
It judges the last stored measurement and says how old it is. With no stored measurement it allows the
command and says `unmeasured`.

When the guard passes its time, one measurement for the repository goes on as a process of its own
(`bee storage status --background-measure`). It stores its value, so a later command is judged by it. It removes
nothing.

`bee storage status` and `bee storage clean` (without `--run`) measure with no time limit. They store the
measurement and, the first time, the baseline. A large area gets its first value from one of them, or from the measurement that goes on after the guard.
The session start runs `bee storage clean` when the repository has a managed run or one of these folders.

`bee storage status` shows the state (`within`, `over` or `baseline_lost`), the baseline, the charge, the growth,
the limit and the time of the measurement. `unmeasured` means that the last try of the guard passed its time.
`incomplete` means that bee cannot read each entry.

When the baseline file is missing after a first measurement, or is unreadable, bee says `baseline_lost`
and sets no new baseline by itself. The guard then allows the command.

When the data gets smaller, a complete measurement lowers the baseline to the present charge, so removed data
is no room for new data. Bee never raises the baseline by itself. A new baseline is for a lost one, or for data
that the owner accepts.
`bee storage clean --new-baseline` shows the old baseline and the present charge.
With `--apply` a person at a terminal sets it, and the audit gets one row. An agent session or a process
with no terminal is refused with `owner_only`, also when the host lets agents remove: a caller that sets
its own baseline has no limit.

The guard does not see a command that hides its target, for example a path in a variable or in a script,
or a command that starts inside one of these folders.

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

The checks of the cache are in `tests/storage_cache.rs`, and of the logs in `tests/storage_logs.rs`.
The order of removal is proved by what a refusal names. One `ignored` check in `tests/storage_cache.rs`
removes a cache entry and a stopped build.
The wait for captured output has a unit test in `storage/run.rs`.

The checks in `tests/storage_contract.rs` that need a real removal, or a host that refuses one,
are marked `ignored`. A normal test run reports them as ignored, which means not run.
The owner or CI runs them with `BEE_STORAGE_REMOVAL_TESTS=1` and `--ignored`.
Each one fails when the variable is absent or the host does not fit:
a removal needs a host file that permits agent reclaim, or a person at a terminal.
The walk by folder handle, the host answer and the reader of the estimate have unit tests in their modules.
