# Code navigation — `bee nav`, the page for the owner

`bee nav` gives an agent the outline of one file, one definition with its exact
text, or the places that use a symbol. The agent then reads less code.

- It is **off** until you set it on.
- It reads TypeScript, JavaScript, Python, Rust and Go. A `.vue` or `.svelte`
  file, and each other language, gives `unsupported`. [Languages](#languages)
  says what each one needs and where it stops.
- It runs on Linux and macOS, in a project with git.
- A use that it lists is not a proof of behavior. Dynamic names, templates,
  events and dependency injection are not seen.
- This page claims no saving in tokens or money. That is not measured yet.

## 1. The standard install sets up the parts

Install and turn on are two things. The standard install command
(`scripts/install.sh`, for a new install and an upgrade) sets up the backend of
`bee nav` for your account and names it in your global config. The mode stays as
it is; step 3 turns it on. `bee`, `bee onboard`, a hook and an agent never
install or download a backend.

**What you need.** Python 3.12 to 3.14 with `venv` and `ensurepip`, and git.
About 500 MB on disk, and more scratch space while gopls is built.

**Languages.** Only those that this release of bee names in
`.bee/bin/bee nav capabilities`; the install says which ones it does not read.

| Language | You must have also |
|---|---|
| TypeScript, JavaScript | node 20 or newer with npm |
| Python | node 20 or newer |
| Rust | `cargo` and `rustc`; `rust-src` for names of the standard library |
| Go | Go 1.21 or newer |

A missing node, Rust toolchain or Go toolchain stops only the languages that
need it. The install never installs a toolchain.

| Part | Pin |
|---|---|
| SWELSP (`swelsp-workspace` 0.1.0) | commit `7248816ac053cc0fb774b542f06b0954fd16cae0` |
| Serena fork (`serena-agent` 1.1.2) | commit `daa98c404a96a9b2afc0a307defb3e872cc797b4` |
| `typescript-language-server` | 5.1.3 |
| `typescript` | 5.9.3 |
| `pyright` | 1.1.403 |
| rust-analyzer | release 2026-12-21 |
| gopls | v0.25.0 |

**Where it goes.** `${XDG_DATA_HOME:-~/.local/share}/bee-nav`, or
`--code-nav-dir <dir>`. The install deletes no folder. It names the folders that
your config no longer uses, so that you can delete them.

**What is kept.** A program that passes the check is used and not installed
again. A key that you named and that does not pass stays, with the reason. A
second run with all parts there changes nothing.

**Skip.** `--no-code-nav`. `--dry-run` shows the plan and writes nothing in your
home or project.

**Retry.** A failure leaves bee installed and prints the reason and the log.
Correct the cause and run the same install command again.

**Another account.** The step belongs to the account that runs the installer.
When the project belongs to another account, set `BEEHIVE_CONFIG_DIR` and
`--code-nav-dir`, and make the programs readable by the other account.

**Windows.** `bee nav` has no support there. In WSL, `install.sh` works.

**By hand (second way).** Install outside each project that you want to use it
in:

```bash
python3 -m venv "$HOME/.local/share/bee-nav/venv"
"$HOME/.local/share/bee-nav/venv/bin/python" -m pip install \
  "swelsp-workspace @ git+https://github.com/THU-WingTecher/swelsp.git@7248816ac053cc0fb774b542f06b0954fd16cae0" \
  "serena-agent @ git+https://github.com/Gwihwan-Go/serena.git@daa98c404a96a9b2afc0a307defb3e872cc797b4"
npm install --prefix "$HOME/.local/share/bee-nav/node" --save-exact typescript-language-server@5.1.3 typescript@5.9.3
```

Install the two Python parts from git at the commit, as above. Bee then reads the
commit from the install. From a local copy, each answer has the note
`commit not proven by the install`. Another commit or version gives
`unsupported` with the reason `backend_version`.

Do not run the installer script of SWELSP for Bee. It also writes a setup into a
project, and Bee does not use that.

## 2. Name the programs in your global config

The standard install writes this key for you. Do this step only after an install
by hand, or when the install printed the JSON for you.

Only your global config can name the programs. It is
`~/.config/beehive/config.json` (or `$XDG_CONFIG_HOME/beehive/config.json`, or
`$BEEHIVE_CONFIG_DIR/config.json`). `bee` reads it and never writes
it (the install script writes only `code_nav.backend`), and the
write guard refuses an agent. Add the `code_nav` key to the file that you have.
Do not replace the file.

```json
{
  "code_nav": {
    "backend": {
      "kind": "swelsp",
      "python": "/home/you/.local/share/bee-nav/venv/bin/python",
      "node": "/usr/bin/node",
      "typescript_language_server": "/home/you/.local/share/bee-nav/node/node_modules/typescript-language-server/lib/cli.mjs",
      "tsserver": "/home/you/.local/share/bee-nav/node/node_modules/typescript/lib/tsserver.js"
    }
  }
}
```

The rules for each path:

- It is absolute. `~` and `$HOME` are not expanded.
- It is outside the project, as written and after links are resolved.
- After links it is a regular file.

A `code_nav.backend` in a file of a project is ignored, and `bee config validate`
reports it.

## 3. Turn it on

For this checkout only:

```bash
bee config set --key code_nav.mode --value auto --local
```

`--local` writes `.bee/config.local.json`, which git ignores. A worktree has its
own root and does not get this file. Without `--local` the key goes into
`.bee/config.json`, which the team shares. A machine with no backend in its
global config then answers `backend_not_configured` and starts nothing.

Check it, then ask a real question:

```bash
bee config explain --key code_nav.mode
.bee/bin/bee nav capabilities
.bee/bin/bee nav overview --file <file>
```

`capabilities` starts no server. Each row of `programs` must have `ok=true`. A
real answer starts like this:

```
nav overview ok mode=auto coverage=complete
.pi/extensions/bee-guard/state.ts @7f2585141ba1e687
interface BeltState 3-29
  property BeltState.cachedPreamble 4-4
```

A question with no running backend starts one, so it takes some seconds.
Each language group has its own backend. It stays for `idle_secs` seconds after
its last question and uses some hundreds of megabytes while it runs.

## 4. The questions

| You want | Command |
|---|---|
| What is in this file | `.bee/bin/bee nav overview --file <f>` |
| One declaration and its text | `.bee/bin/bee nav definition --file <f> --symbol <s>` |
| Who uses a symbol | `.bee/bin/bee nav references --file <f> --symbol <s>` |
| The symbol around some lines | `.bee/bin/bee nav annotate`, with `path:line` rows on stdin |
| What works here | `.bee/bin/bee nav capabilities` |
| Is a backend running | `.bee/bin/bee nav status` |
| Stop it now | `.bee/bin/bee nav stop` |
| Counts of past questions | `.bee/bin/bee nav report` |

A `<s>` is a path of names, such as `ReviewService.requestRework`. `.`, `/`
and `::` separate the names.
`definition` and `references` also take `--line <n> --column <n>` to select one
of two declarations. A long answer has a `cursor`; give it back with
`--cursor <c>`. `references --save` writes the answer under `.bee/tmp/nav/` so
that another session of this worktree can read it. `--json` gives the full
result.

## 5. Read an answer

| State | Meaning | Exit |
|---|---|---|
| `ok` | The query completed. Look at the coverage. | 0 |
| `empty` | The query completed and nothing exists. | 0 |
| `ambiguous` | Two or more declarations fit. Bee selects none. | 3 |
| `stale` | The content changed during the query, or the cursor is old. | 4 |
| `unsupported` | Bee cannot ask. The reason says why. | 5 |
| `timeout` | A time limit passed. | 6 |
| `error` | Another failure, also a path outside the project. | 1 |

A wrong command line gives the exit code 2.

With `coverage=partial`, and with each state that is not a full answer, search
the text too. The answer prints the `rg` and read commands for that under
`fallback:`.

| Reason | What to do |
|---|---|
| `mode_off` | Set the mode, or remove `BEE_NAV=off` |
| `shadow` | The mode is `shadow`, see below |
| `backend_not_configured` | Add the key that the note names, see [Languages](#languages) |
| `backend_missing` | A path of step 2 names nothing |
| `backend_untrusted` | A path is relative, inside the project, not a file or a rustup proxy |
| `backend_version` | Install the pins of step 1 |
| `backend_incompatible` | The installed code lacks a function that Bee needs |
| `backend_paused` | Two failures in a row. A new session asks again |
| `runtime_unusable` | The runtime folder is not yours, is a link, or its path is too long |
| `loading` | The server still loads the project. Ask again |
| `renamed` (coverage) | The symbol has another name somewhere, and Bee could not follow it. Search for that name too |
| `not_loaded` (coverage) | The server did not load a file or a package that can hold a use. See [Languages](#languages) |
| `no_git`, `platform`, `language`, `file_too_large`, `encoding` | This file or project has no support. Read the file |
| `default_export` (coverage) | The symbol can have a second name, and either a TypeScript or JavaScript file of the project was not loaded by the server, the project sets `moduleSuffixes`, or a file imports the module and no use in it is confirmed. Search for the module name too |

## 6. Shadow

```bash
bee config set --key code_nav.mode --value shadow --local
```

The query runs and goes to the log, and the caller gets `unsupported` with the
reason `shadow`. Use it to measure without giving the answer to an agent.

## 7. Turn it off

```bash
bee config set --key code_nav.mode --value off --local
```

With the mode off, each question is `unsupported` with `mode_off`, starts nothing
and writes nothing in the project. The next question in this checkout also stops
the backends that still run. `status` does not stop them.

For one session only, start it with `BEE_NAV=off` in its environment. That stops
no backend, because another session can use it. No variable turns the function
on.

## 8. Status, stop and report

`.bee/bin/bee nav status` shows whether a backend runs, with its processes,
memory (`rss_mb`), start time and count of queries, and one `backends` row for
each language group. `.bee/bin/bee nav stop` stops the backends of this
worktree, and `.bee/bin/bee nav stop --all` stops each of your backends. Neither
`status`, `stop` nor `report` starts one.

`.bee/bin/bee nav report` reads `.bee/logs/nav.jsonl` and gives the counts, the
share of answers that needed a text search (`fallback_share`), the p50 and p95
times, the highest memory and the missing parts. `--since <iso-time>` limits it.
The log holds no path, no symbol name, no code and no shell text.

## 9. What the agent gets

With the mode `auto` and a usable backend, each new session starts with a short
text that names the commands of step 4. A session that already runs does not get
it. With another mode no session gets more text, and a read-only herded job gets
none, because its guard refuses the command.

There is also a note after a search. With the mode `auto` and a running backend, Claude Code and Codex agents get one
extra note after a `Bash` or `Grep` search that prints `path:line:`. It names the
symbol around each hit. It starts no backend and does not change the output of
the search. Pi and agy agents do not get it.

## 10. Go back

1. Set the mode off, or remove the key from the file where you set it:

   ```bash
   bee config unset --key code_nav.mode --local
   ```

2. Stop what still runs: `.bee/bin/bee nav stop --all`.
3. Remove `code_nav.backend` from your global config.
4. If you do not need the programs, remove `~/.local/share/bee-nav` (or your
   `--code-nav-dir`) yourself. The next install sets it up again unless you pass
   `--no-code-nav`.

The log and the saved answers stay under `.bee/`. No source file of your project
was changed.

## The feature map

These need the mode `auto`. With `off` or `shadow` nothing changes.

- A worker prompt gets one command for each entry point of the map whose
  language has its programs: `.bee/bin/bee nav definition` for an entry point
  with a symbol, else `.bee/bin/bee nav overview`. It is an offer. Preparing the
  prompt starts no backend.
- `bee verify impact` and `bee verify affected` ask for the uses of each changed
  declaration, at most 20 in one command and one page each. A behavior of the
  map whose files use one gets its checks with the reason `reference`, the
  location and the coverage. No check is removed.
- A gap `reference_coverage` says what was not covered. It is advice and changes
  no conclusion.
- All starts and queries of one command share `start_secs` + `query_secs`. The
  rest is a gap. The backend keeps running.
- The uses before a change come only from a saved answer. Run
  `.bee/bin/bee nav references ... --save` before you change a shared declaration.

## Languages

The ending of the file in the question selects one language group. Each group
has its own server and its own backend in each worktree. A question starts only
the backend of its group. A fault, a config change or a stop of one backend does
not touch another.

| Group | Files | Keys in `code_nav.backend`, besides `kind` and `python` | Pin |
|---|---|---|---|
| `script` | `.ts .tsx .mts .cts .js .jsx .mjs .cjs` | `node`, `typescript_language_server`, `tsserver` | `typescript-language-server` 5.1.3, `typescript` 5.9.3 |
| `python` | `.py .pyi` | `node`, `pyright` | Pyright 1.1.403 |
| `rust` | `.rs` | `rust_analyzer`, `cargo`, `rustc` | `0.3.3162-standalone` |
| `go` | `.go` | `gopls`, `go` | gopls `v0.25.0` |

`pyright` is the file `pyright/dist/langserver.index.js`. `rust_analyzer`,
`cargo` and `rustc` are the real programs. Bee refuses a rustup proxy, because it
can install a toolchain. The path rules of step 2 hold for each key.

`annotate` and the note after a search start no `python`, `rust` or `go`
backend. They use one that already runs. `annotate` starts a `script` backend.

### A group that is not set up

It stops only its own language. `capabilities` shows `available=false` for it,
with the missing keys. A question on one of its files starts nothing and has the
exit code 5:

```
nav overview unsupported backend_not_configured mode=auto coverage=partial
shape.py @758a3df30cf940dd
note: python: code_nav.backend.pyright is not set in the global config
fallback:
  rg -n '^\s*(async\s+)?(def|class)\b' -- 'shape.py'
  sed -n '1,200p' -- 'shape.py'
```

A refused path or a wrong version also stops only that language. The reason is
then `backend_untrusted`, `backend_missing` or `backend_version`, and the note
names the key.

### What no server does

No server runs code of your project or writes into it. Rust build scripts,
procedural macros and check-on-save are off, Pyright starts no Python
interpreter, and neither cargo nor Go downloads anything. That costs some uses.

### Limits of all languages

- A text match of the name that the server cannot explain gives `partial`, also a
  match in a string. In Python, Rust and Go a match in a plain comment does not.
  A Rust doc comment, a Go directive (`//go:`, `//export`) and a Python type
  comment are not plain comments.
- The records that bee writes itself (the logs that merge by union, such as
  `.bee/wave-ledger.jsonl`, and `.bee/cells/*.json`) are not searched for text
  matches.
- More than `max_open` files with the name can give `partial` with `open_limit`.
- A use under another name (`import x as y`, `use x as y`) is followed. When Bee
  cannot follow it, the reason is `renamed`. An assignment that copies a value to
  a new name is not followed.
- A Python, Rust or Go answer lists no text match in a file of another of these
  languages or of TypeScript or JavaScript. A TypeScript or JavaScript answer
  lists them all, so in a mixed repository it is often `partial`.
- Only `references` checks what the server loaded. A `definition` or an
  `overview` can say `complete` where `references` says `partial`.

### Python

- A package that is not in the project stays unresolved. A use or a declaration
  behind it gives `partial`.
- Names that `getattr`, `importlib` or an assignment makes are not followed. A
  string that holds the name gives `partial`.

### Rust

- Without the `rust-src` component the standard library is not resolved. A use
  inside `println!` or `assert!`, or behind a type of the standard library, stays
  a text match, so the answer is `partial`.
- A project without `Cargo.lock` is `partial` with `not_loaded`, because `cargo`
  runs with `--locked --offline`.
- A use that the server cannot resolve through a macro stays a text match, so the
  answer is `partial`. Names that a macro or a build script makes are not seen.
- A file or a module behind an inactive `cfg` or feature is not loaded. Bee
  clears `rustflags`, so a `cfg` that only they set is inactive.
- A cargo config that sets `LD_*`, `DYLD_*` or `GCONV_PATH` in `[env]`, or that
  cannot be read, can load a library of the project. Bee then does not give that
  workspace to the server, and `references` is `partial` with `not_loaded`.
- A workspace whose root is outside the project gives `not_loaded`. A project
  with `rust-project.json` and no `Cargo.toml` is `unsupported` with `language`.
- Two trait implementations can give two declarations with one path. The answer
  is then `ambiguous`; select one with `--line` and `--column`. A use of a method
  of a trait can lead to another declaration, and the answer is then `partial`.

### Go

- A required module that is not in your module cache makes the `references`
  answers of that module graph `partial` with `not_loaded`. Fill the cache, run
  `.bee/bin/bee nav stop`, and ask again.
- A file behind an inactive build tag, or with `import "C"`, is not loaded.
- Bee uses the `go.work` at the root, else the only listed one. With more than
  one `go.work` the answer is `partial`. A `go.work` that is above the root or
  that git does not list is not read.
- A method is written with its receiver: `Circle.Area`.

## Settings

All keys are optional. Each goes in any config layer, except `code_nav.backend`.

| Key | What it sets | Default | Range |
|---|---|---|---|
| `code_nav.mode` | `off`, `auto` or `shadow` | `off` | |
| `code_nav.start_secs` | Time limit for the start of the backend | `8` | 1 to 120 |
| `code_nav.query_secs` | Time limit for one query | `10` | 1 to 60 |
| `code_nav.max_groups` | Groups in one page | `30` | 1 to 500 |
| `code_nav.page_bytes` | Bytes in one page | `8192` | 512 to 65536 |
| `code_nav.idle_secs` | Idle time before the backend ends | `300` | 1 to 3600 |
| `code_nav.max_open` | Files that Bee opens for one reference query | `40` | 1 to 500 |
| `code_nav.load_secs` | Time limit for the load of a project by the server | `180` | 1 to 3600 |
| `code_nav.backend` | `kind` (`swelsp`), `python` and the keys of [Languages](#languages). Global config only | none | absolute paths |

A value outside its range is reported by `bee config validate`. `bee nav` then
uses the default and says so in a note.

Where a timeout repeats on a large project, raise `start_secs` or `query_secs`.
A `loading` timeout stops nothing: ask again, and the load goes on.

## Read more

The reasons are in
[the knowledge page of code navigation](../knowledge/areas/code-navigation/overview.md).
The full contract is `code-nav-v35` in
[CONTEXT.md](../history/swelsp-navigation/CONTEXT.md).
