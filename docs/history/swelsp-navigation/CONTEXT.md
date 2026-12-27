# Code navigation with SWELSP — Context

**Feature slug:** swelsp-navigation
**Date:** 2026-12-26
**Shaping session:** complete
**Scope:** Deep (a new command group, a process that Bee owns, one hook, the link to the feature map, prompts)
**Request:** waggledance corr bee-symbol-v35-20261226, run-9d6abeca496db6e2. The owner approved the PRD v3.5 with the matrix N01 to N11. `PRD.md` holds it, `survey.md` holds the facts about SWELSP.
**Base:** main at e3da8979e, release 2.140.0. The feature map of v3.4 (branch wt/auto-feature-map, run-520e299ace6bb628 and run-84d3a3618a80c5db) is not in this base.

## Feature Boundary

An agent asks Bee for the outline of a file, one definition, or the places that use a symbol, and reads less code. The answer says what it does not know. The mode is `off` until an owner sets it. No merge to main, push, release or change of a default is part of this work.

## What exists already and stays

`rg` and the read tools; `bee verify` with its planner; the page writer of v3.4, which is the only writer of the map; the verifier; the write guard and its privacy rules. This work adds no graph of the repository, no second map store, no MCP server and no end-to-end suite.

## Locked Decisions

| ID | Decision | Rationale |
|----|----------|-----------|
| D1 | The command group is `bee nav`. Leader, worker and verifier use the same commands. | One interface, no new tool registration in each host. |
| D2 | The backend is SWELSP at the pinned commits, through one Python program that is text inside the `bee` binary. It asks the language server of the Serena fork for raw answers. All rules on paths, versions, states, pages and grouping are in Rust. | The text tools of SWELSP lack positions, versions and states. See `survey.md`. |
| D3 | The paths of the backend come only from `code_nav.backend` in the global config of the user. The same key in a file of the project is ignored and reported. Bee never installs or downloads. | A project file must not choose a program that runs. The write guard already keeps agents out of the global config. Limit: an agent that runs a shell script can point `BEEHIVE_CONFIG_DIR` at another folder. That gives it no new power, because it can run the same program from that script. The rule protects from project files, not from the agent. |
| D4 | The mode is `off`, `auto` or `shadow`, in `code_nav.mode` of the merged config, with the default `off`. `BEE_NAV=off` turns it off for one session. No variable turns it on. | PRD part 5. |
| D5 | A result has one of seven states. `empty` is allowed only when the query completed and the text of the project has no other use of the name. Else an answer with no location is `ok` with the coverage `partial` and the text matches. | On this repository the language server said "no use" while 17 uses existed. |
| D6 | Before a reference query Bee opens the files that hold the name, up to a limit. | A project without `tsconfig.json` gives all 17 uses only then. |
| D7 | Bee keeps no result cache. Each answer is made from the present bytes, and each location is checked against the file on disk. | No stale data without a cache to clear. A warm query takes some milliseconds. |
| D8 | One backend serves one real worktree root, one language group, one set of programs, one config and one user. It ends after the idle time, at `bee nav stop`, when the mode becomes `off`, or when its branch or the project config of its language changes. | PRD part 5. |
| D13 | Python, Rust and Go join TypeScript and JavaScript. The words of the owner and the scope are in "Scope change: Python, Rust and Go". | The owner asked for it on 2026-12-26. |
| D14 | Each language group of a worktree has its own backend: its own folder, lock, record, cache and processes. The groups are `script` (TypeScript and JavaScript), `python`, `rust` and `go`. | A fault, a config change or a stop of one language does not touch another. The rules of one backend stay as they are. |
| D15 | A language server never runs code of the project and never writes into the project. Where that loses uses, the coverage is `partial`. | A read question must be safe on a repository that nobody has checked. |
| D9 | The hook never starts a backend, never runs the shell command again, and never changes its output. It adds context only for the agent. | PRD part 4.2. |
| D10 | References add duties to a verification plan. They never remove one. | PRD part 4.5. |
| D11 | The link to the map uses the names and functions of v3.4. Bee proposes; the writer of v3.4 writes. This part starts when v3.4 reports its commit. | The owner: the adapter first, then the map. |
| D12 | The matrix N01 to N11 and the A/B runs stay outside the shipped tree. Narrow contract cases enter the repository. | The same rule as v3.3 and v3.4. |

## Contract: code-nav-v35

### Config

Merged config, all keys optional: `code_nav: {mode, start_secs: 8, query_secs: 10, max_groups: 30, page_bytes: 8192, idle_secs: 300, max_open: 40, load_secs: 180}`. A value outside a sane range is a usage error of `bee config validate` and falls back to the default in `bee nav` with a line in `notes`.

Global config only: `code_nav.backend: {kind: "swelsp", python, node, typescript_language_server, tsserver, pyright, rust_analyzer, cargo, rustc, gopls, go}`, all absolute paths. `python` is necessary for each group. The other keys belong to the groups:

| Group | Files | Keys | Pinned version |
|---|---|---|---|
| `script` | `.ts .tsx .mts .cts .js .jsx .mjs .cjs` | `node`, `typescript_language_server`, `tsserver` | 5.1.3 and 5.9.3 |
| `python` | `.py .pyi` | `node`, `pyright` | 1.1.403, from the `package.json` beside the script |
| `rust` | `.rs` | `rust_analyzer`, `cargo`, `rustc` | `0.3.3162-standalone`, from `--version` |
| `go` | `.go` | `gopls`, `go` | `v0.25.0`, from `gopls version` |

`cargo`, `rustc`, `go` and `node` have no pin; `capabilities` shows their versions. A group is available when `python` and all its keys pass. An absent key gives `backend_not_configured`; a path or a version that is refused gives its own reason. A line in `notes` names the language and the key. One group never changes the state of another. A config with only the four first keys works as before.

`pyright` is the file `pyright/dist/langserver.index.js`. `rust_analyzer`, `cargo` and `rustc` are the real programs. A rustup proxy is refused with `backend_untrusted`, because it can install a toolchain. Bee knows a proxy before any run: the resolved file has the name `rustup`, or is the same file as a `rustup` in its folder. Each version check runs the program with the environment of its group and with the backend folder as working directory, never inside the project. `typescript_language_server` and `tsserver` are the JavaScript files `lib/cli.mjs` and `lib/tsserver.js`. Bee checks each path two times: as written it is absolute and outside the real root, and after links are resolved it is a regular file outside the real root. Bee runs the path as written, because a Python environment is a link. Else the reason is `backend_untrusted`, or `backend_missing` when nothing is there.

### Commands

`bee nav capabilities [--file <f>]`, `overview --file <f> [--cursor <c>]`, `definition --file <f> --symbol <s> [--line <n> --column <n>] [--cursor <c>]`, `references --file <f> --symbol <s> [--line <n> --column <n>] [--cursor <c>] [--save]`, `annotate` (reads `path:line` lines or JSON `[{"file","line"}]` on stdin), `status`, `stop [--all]`, `report [--since <iso>]`. Each takes `--json`. `status`, `report` and `stop` never start a backend.

A `symbol` is a path of names with `.`, `/` or `::`. It matches a declaration when its names are the last names of the path of that declaration.

### Result `bee-nav/1`

`{schema, op, status, reason, backend: {name, version, server} | null, mode, document: {file, version} | null, coverage: {state, reasons}, elapsed_ms, truncated, cursor, data, fallback, notes}`

- `version` is the first 16 hex digits of the SHA-256 of the bytes on disk.
- `coverage.state` is `complete` or `partial`. Reasons: `text_only_matches`, `open_limit`, `outside_root`, `ignored_file`, `no_project_config`, `page_limit`, `position_mismatch`, `config_limit`, `dynamic_name` (the name is also in a string or a template), `default_export` (the symbol can have another name in a file that the server did not load), `no_declaration` (the file neither declares nor uses the name), `not_loaded` (the server did not load a file or a package that can hold a use), `renamed` (a clause gives the symbol another name, and Bee could not follow it). `reasons` is empty only for `complete`, and for a state that is not `ok` or `empty`: there `reason` says why.
- `fallback` is present for each result except `ok` with the coverage `complete`: `{why, commands}` with `rg` and read commands that a user can run as they are. The commands name the file of the question, quoted, in each state, except a file outside the root.
- A public line is a line of `rg`: it starts at 1 and ends at LF. The CR of a CRLF is not a column. A column starts at 1 and counts Unicode code points. The server counts UTF-16 units, or the unit that it names in `positionEncoding`, and its lines also end at CR, U+2028 and U+2029; Bee converts inside.
- Text output has the same facts in fewer bytes. An agent reads it by default.

| State | Meaning | Exit |
|---|---|---|
| `ok` | The query completed. The coverage says how much it covers. | 0 |
| `empty` | The query completed and nothing exists. Only `references`, and `annotate` with no location in its input. | 0 |
| `ambiguous` | More than one declaration fits. `data.candidates` has the position, kind, path and first line of each. Bee selects none. | 3 |
| `stale` | The content changed while Bee worked, or the cursor belongs to other content. | 4 |
| `unsupported` | Mode off, no backend, no such language, no such platform. The reason names it. | 5 |
| `timeout` | A limit passed. | 6 |
| `error` | Any other failure, also a path outside the root. | 1 |

Usage errors have the exit code 2. When two states fit, the first of this order wins: usage, `mode_off`, the path rules, the other `unsupported` reasons, `stale`, `timeout`, `error`, `ambiguous`, `empty`, `ok`.

The closed list of reasons:

| State | Reasons |
|---|---|
| `unsupported` | `mode_off`, `shadow`, `platform`, `no_git`, `language`, `file_too_large`, `encoding`, `backend_not_configured`, `backend_untrusted`, `backend_missing`, `backend_version`, `backend_incompatible`, `backend_paused`, `runtime_unusable` |
| `stale` | `content_changed`, `cursor_expired` |
| `timeout` | `start`, `query`, `busy`, `loading` |
| `error` | `outside_root`, `not_listed` (absent, ignored, or not a regular file), `backend_failed`, `position_outside_file`, `bad_cursor` |
| `ambiguous` | `declarations`, `targets` |
| `empty` | `no_reference`, `no_location` |

The keys of `data`:

| Operation | Keys |
|---|---|
| `capabilities` | `languages: [{id, extensions, available, reason, missing}]`, always five rows (`typescript`, `javascript`, `python`, `rust`, `go`), `operations: [{op, supported, reason}]`, `programs: [{name, path, version, ok}]` with a row for each configured key, `running` |
| `overview` | `symbols: [{path, kind, start_line, end_line, depth}]`, `unnamed` |
| `definition` | `declaration: {file, path, kind, line, column, start_line, end_line} or null`, `body: {lines: [first, last], of_lines, remaining_lines, text} or null`, `via: declaration, use or position`, `external`, `candidates` |
| `references` | `declaration`, `total`, `groups: [{file, symbol, start_line, end_line, uses: [{line, column, kind, text}]}]`, `unconfirmed: [{file, count, lines}]`, `outside`, `ignored`, `saved` |
| `annotate` | `annotations: [{file, line, symbol, kind, start_line, end_line}]`, `skipped` |
| `status` | `running`, `pid`, `processes`, `rss_mb`, `started_at`, `idle_secs`, `queries`, and `backends` with the same facts for each group. The first keys are of the one backend when one runs; with more, `pid` is null, and `processes`, `rss_mb` and `queries` are sums |

`symbol` is null for a use with no enclosing symbol. `text` of a use is its line, at most 160 characters.

### The text for agents

Each session start, of a leader, a worker and a verifier, but not of a read-only herded job, whose guard refuses the command, gets at most 90 words from `verbs/nav/agent.md`: which question fits which command, that `partial` needs a text search, and that a use is not a proof. It is there only in the mode `auto` with programs that pass the checks. The supervisor board does not get it.

### Operations

- **capabilities** names the backend, the versions, the languages with their file endings, each operation with `supported`, and the reason for each part that is absent. It does not start a server, and it stops none. It checks that the programs exist and that the installed package versions are the pinned ones.
- **overview** gives each symbol with its full path, kind and line range, and no body. A name that the server cannot give (`<unknown>`, a callback) is left out and counted.
- **definition** gives the declaration and its exact text. When the file does not declare the symbol but uses it, Bee follows the use, and `data.via` is `use`. With a position, Bee starts from that position. A function with overload signatures gives `ambiguous`, unless a position selects one. A declaration in a file that Bee does not read, such as a package, gives `ok` with `declaration` null, a count in `external` and the coverage `partial`. The same holds when no declaration is found, with the text matches in `fallback`. A text over the page limit has pages; `data.body` has `lines`, `of_lines` and `remaining_lines`.
- **references** gives the locations by file and enclosing symbol. A location with no enclosing symbol is in the group `null`. Each location has a `kind`: `import`, `call`, `type`, `write` or `reference`, from the tokens around it. `reference` is the answer when it is not clear. Text matches of the name that the server did not confirm are in `data.unconfirmed`, by file with a count and the first lines. The records that bee writes itself are not code of the project, so no text check reads them: the append-only logs that onboarding merges by union, such as `.bee/wave-ledger.jsonl`, and `.bee/cells/*.json`. Each other file stays in the check. Files are opened in this order: the file of the question, then by path. `--save` writes `.bee/tmp/nav/evidence/<digest of the query and the versions>.json` with the session, the root, the branch, the `HEAD` commit, the `backend` and `document` of the answer and the result, so that another session of this worktree can read it.
- **a loading project**: an answer counts only when the project of the file is loaded. Bee waits for the load inside `query_secs`, and gives `timeout` when the time ends. All pages of one query have the same `total`.
- **the query limit**: `query_secs` counts for all requests of one command together, from the time that the backend is ready.
- **a symbol with a second name**: a default export, with or without a name of its own, `export { x as y }`, `export =`, `module.exports` and `exports.y = x` can have another name in the file that uses it, so the text search on the name proves nothing there. For such a symbol, `complete` and `empty` need positive proof: each listed TypeScript or JavaScript file is in the set of files that the server says it loaded, or Bee opened it. Else the answer is `ok` and `partial` with `default_export`, or `no_project_config` when the project has no config. Bee does not try to know each import rule. Its search for importers can only add uses, and never proves that there are none. One more condition holds for `complete` and `empty`: no listed file has a string in an import, export or require whose last part, without its ending, is the name of the module file (for an index file, also the name of its folder), unless that file has a confirmed use. So an alias that only a bundler knows, or a suffix of a platform, gives `partial`. The fallback also searches for the name of the module.
- **each wait has an end**: a connect, a read, `stop` and the mode `off` end within the limits also when the backend process is frozen or its line is full. A new backend process waits and does nothing until its caller has written a record that names it, so `stop` can end each backend that does work. Known limit: no program can create a process and its record in one step. A process that is suspended between the two, and whose caller then dies, holds the lock for as long as it stays suspended.
- **the fallback finds what git lists**: also a file that `.ignore` or `.rgignore` names.
- **one read**: the version, the text and the positions of an answer come from the same bytes of an open file that Bee checked. Bee checks the open file, not only its path.
- **another local name**: a use under a changed name (`import { x as y }`, `export { x as y }`) is a use. Bee accepts a location when the token there is the name, or a local name that such a clause of that file gives to it.
- **the exact text** keeps the line ends of the file, so a CRLF file gives CRLF.
- **a name that is not in the file** gives `ok`, a null `declaration` and the coverage reason `no_declaration`. It never gives `empty`, because `empty` says that a symbol has no use.
- **annotate** gives for each location the innermost named symbol and its line range. An input line that cannot be parsed, or is outside the root, has no annotation and is counted.
- **cursor** is text that holds the operation, the query, the offset, and a digest of the versions of all files in the answer. Another digest gives `stale` with the reason `cursor_expired`.

### Languages

These rules hold for `python`, `rust` and `go`. The rules above hold for them too, except those that name TypeScript.

- **the server** comes from the ending of the file in the question. One question starts one group at most. `annotate` asks each live backend for its own files and starts none.
- **the project** is what the server needs to see the whole worktree, not only the folder of the question. For Rust, Bee gives the server each listed `Cargo.toml` that no other listed workspace holds, because the server looks only one folder deep by itself. For Go, each listed `go.mod` or `go.work` counts. Bee gives the server no project file that git does not list. A project file above the root must not change the load: Go runs with the `go.work` of the root, or with the only listed one below it, as a copy in the backend folder, and with `GOWORK=off` when none is listed; with more than one and none at the root the answer is `partial`; and a workspace root that the server reports outside the root gives `not_loaded`. A repository with `rust-project.json` and no listed `Cargo.toml` gets no Rust backend: `unsupported` with `language`.
- **a name** has the containers of the language: `Circle.area` for a method in Python, in Rust in each `impl` block of the type, and in Go with the receiver. A Rust trait implementation can give two declarations with the same path; the answer is then `ambiguous`.
- **a use under another name** (`import x as y` in Python, `use x as y` in Rust) is a use. The servers do not give the uses of the new name with those of the old one: Pyright 1.1.403 and rust-analyzer 0.3.3162 were seen to leave them out. Bee follows the new name, over more than one step and over files that hand it on. It accepts a location only when the server leads from it to the declaration in question. When it cannot follow, the coverage reason is `renamed`. An assignment that copies a value to a new name is not followed. In Rust, `Self` inside an `impl` of the type is a use of the type.
- **proof of an empty or complete answer**: each text match of the name, and of each new name, is a confirmed use, a declaration, a use that the server leads to another declaration, or a match in a comment. A Rust doc comment, a Go directive (`//go:`, `//export`) and a Python type comment are not such comments, because their text is code for a tool. All other matches, also those in a string, give `partial`. When the server says that a package did not load, or fell back to a smaller load, the reason is `not_loaded`. Examples: a Rust project without `Cargo.lock`, code behind an inactive `cfg` or feature, a Go file behind a build tag or with `import "C"`.
- **the state of the load**: an answer counts only when the server has finished its load. A limit of upstream, such as the wait of 5 seconds for Pyright that then continues, must not give an early answer. A wait for the load that reaches `query_secs` gives `timeout` with the reason `loading`. It stops no backend and is no failure while the server works on the load; the next question goes on waiting. A load over `load_secs` is a failure.
- **the programs**: the `PATH` of a backend of `python`, `rust` or `go` is one folder inside the backend folder. It holds links with the plain names to the programs of the group (`go` and `gopls`; `cargo` and `rustc`; none for `python`) and nothing else. Each process that a server starts is a program of the config.

**No code of the project runs.** Build scripts, procedural macros and check-on-save are off for Rust. `cargo` runs with `--locked --offline`, a target folder in the backend folder, and no compiler wrapper, also when `.cargo/config.toml` names one or names another `rustc`. `rust-analyzer.toml` and `rust-toolchain.toml` of the project change none of this. The table `[env]` of a cargo config reaches each compiler, and no variable clears it, so a workspace whose cargo configs set `LD_*`, `DYLD_*` or `GCONV_PATH`, or cannot be read, is not given to the server; its answers are `partial` with `not_loaded`. The compiler flags of the project are cleared, so a `cfg` from `rustflags` is inactive. The server gets an own `CARGO_HOME` with links to the registry, the git folder and the config of the user, because it prefers a `cargo` in `CARGO_HOME/bin` over the one of the config. Go runs with `GOPROXY=off`, `GOTOOLCHAIN=local`, `GOENV=off`, `GOPACKAGESDRIVER=off`, `CGO_ENABLED=0` and an empty `GOFLAGS`, because `-mod=readonly` is the default and a forced value breaks a `vendor` folder. The Rust server gets a `HOME` in the backend folder too, so a `rust-analyzer.toml` of the user turns nothing on. The telemetry of Go is off for the server and for each version check, because `gopls version` alone starts a helper process that stays. Pyright starts no Python interpreter, so packages that are not in the project stay unresolved. The functions of upstream that install a server are replaced for each language.

**No file of the project changes.** That includes `Cargo.lock`, `go.sum`, `go.work.sum`, `target` and `__pycache__`.

A change of these files, when they are on disk below the root, listed or not, starts a new backend of its group only: for Python `pyproject.toml`, `pyrightconfig.json`, `setup.cfg` and `setup.py`; for Rust `Cargo.toml`, `Cargo.lock`, `rust-toolchain`, `rust-toolchain.toml`, `rust-analyzer.toml`, `rust-project.json` and `.cargo/config*`; for Go `go.mod`, `go.sum`, `go.work` and `go.work.sum`.

### Paths

The root is the real path that `git rev-parse --show-toplevel` gives from the working directory of the caller, and in the hook from the `cwd` of the payload. It is never the control checkout of a worktree. A relative `--file` is relative to that working directory. The log, `--save` and the merged config belong to this root. Bee resolves the real path of the root and of each file, in the question and in the answer. A file outside the real root, through `..`, a link or a URI, is `error` with the reason `outside_root` in a question and a count in an answer. Bee never reads or names it. Bee reads only regular files that `git ls-files -co --exclude-standard` lists, so a nested worktree, an ignored folder and `node_modules` stay out. Files over 2 MB are `unsupported`. A project without git is `unsupported` with the reason `no_git`.

### Backend process

- The folder is `<runtime>/bee-nav-<uid>/<key>/`, mode 0700, with `<runtime>` as `$XDG_RUNTIME_DIR` or the temp folder. The folder must belong to the user and must not be a link. The key is the first 16 hex digits of a digest of the real root, the language group, the program paths and the pinned versions of that group, the version of the program text and the uid. When the folder is a link or belongs to another user, or the socket path has more than 100 bytes, the reason is `runtime_unusable` and nothing starts.
- A kernel lock in the folder makes one start at a time. The record has each process with its id and its start time, so a reused id is never signalled.
- Python runs with `-I`. Bee starts the language server as `<node> <script> --stdio`, never through the first line of the script or a search in `PATH`. The environment is a short list: a `PATH` that Bee builds from the folder of `node` and `/usr/bin:/bin`, `HOME`, `LANG`, the runtime folder, `SERENA_HOME` in the backend folder, and `npm_config_offline`. No `NODE_OPTIONS`.
- The program names the language, sets `tsserver.path` and `disableAutomaticTypingAcquisition`, puts the Serena folder outside the project, and replaces the install function. It checks that `tsserver.path` is valid before the start, because the language server falls back to the project version when it is not. It gives no option that loads a plugin from the project. When a needed function of upstream is absent, the start fails with the reason `backend_incompatible`.
- The caller writes the first record with the id and the start time of the Python process. The Python program then replaces it, and adds each child as soon as it exists.
- The backend accepts only `symbols`, `definition`, `references`, `ping`, `shutdown`. It takes files as paths and reads the bytes itself, and returns their digests. Bee compares these with its own.
- It ends itself after `idle_secs`, or when its folder or root is gone. A stop signals the process group of each recorded process, waits, then kills. At most 10 seconds after the Python process is killed from outside, no process of the record lives. The next `bee nav` also reclaims it from the record.
- The backend serves one query at a time. The limit counts from the moment that the query starts there. A wait in the line over `query_secs` is `timeout` with the reason `busy`; it stops nothing and is no failure.
- A client that goes away cancels its query. A query that passes the limit stops the backend, because a server that hangs cannot be trusted. Another client whose query ends by that stop tries one more time, and that is no failure.
- Two failures in sequence (start, timeout, crash) in one session pause the backend for that session: `backend_paused`. `notes` names it one time. The count is a file in the backend folder by session id, or by the parent process when there is none.
- At the end of each query the backend closes each document that it opened, so the next query reads the present bytes. A location passes the check when the name is at that position in the bytes on disk. One that fails is left out and gives the coverage reason `position_mismatch`.
- A change of the content of `HEAD` in the folder of `git rev-parse --absolute-git-dir`, or of the bytes of a listed `tsconfig*.json` or `jsconfig.json`, starts a new backend. The record holds one digest of these, at most 200 files; over that the coverage reason is `config_limit`.
- Only Linux and macOS have support. Else the reason is `platform`.

### Mode

With `off`, each query is `unsupported` with the reason `mode_off`, starts nothing and writes nothing in the project. When the config says `off` and a backend of this root runs, that call stops it. `BEE_NAV=off` stops nothing, because another session can use the backend. In `shadow` a query runs, goes to the log with `shadow: true`, and the caller gets `unsupported` with the reason `shadow`.

### Hook `nav-annotate`

PostToolUse for `Bash` and `Grep`. It acts only in the mode `auto`, when a backend of this root is live, the output has `path:line:` or the structured result of `Grep`, and the file is of a language of `bee nav` below the root. It annotates a location only when the text after `path:line:` is equal to that line of the file on disk, without the outer spaces, so a path that is relative to another folder names no wrong symbol. It annotates at most 20 distinct locations in 400 ms and adds at most 1500 bytes of `additionalContext`. In `shadow` it only logs. On each problem it prints nothing and exits 0. It never holds or changes the result of the tool.

### Log

`.bee/logs/nav.jsonl`: `{ts, session, op, status, reason, backend, mode, shadow, elapsed_ms, bytes, groups, truncated, coverage, started, rss_mb}`. No path, no symbol, no code, no shell text. `bee nav report` gives the counts, the share of fallback, p50 and p95, the highest memory and the missing parts.

### Slice 2: the map (after v3.4)

Interface of v3.4: the entry points that the block of the behavior names, from the draft over the page; `verify::entry_points(root, feature, behavior)` gives the same for a page on disk. Each has a `file` from the project root and an optional `symbol`, at most 8. The scanner of v3.4 reads TypeScript, JavaScript, Python and Rust, and not Go, so a Go entry has no symbol. This slice adds; it changes no key, no id and no rule of the map.

**The worker prompt.** When `dispatch prepare` renders the block of the feature map and the mode is `auto`, one added line comes below the line `entry points:` for each entry point of a file whose group is available, with one ready command: `bee nav definition` when it has a symbol, else `bee nav overview`. The text is quoted for a shell. The path is from the project root and the line says so. The first added line says that a command is an offer, not a duty. All other lines are those of v3.4 byte for byte. Preparing starts no backend. A cell with no code file, or any other mode, gets the text of v3.4 byte for byte.

**The reason `reference`.** Only the commands `bee verify impact` and `bee verify affected` add it, after the plan of v3.4 is made, and only in the mode `auto`. `dispatch prepare`, `quick`, `full`, `upkeep` and the verdict make no query and read no evidence; their output is that of v3.4 in each mode.

- The changed declarations are the symbols that `annotate` gives for the changed lines of the candidate, in each language of `bee nav`, at most 20 for one command in the order of the changed files. The rest is a gap. Bee reads the first page of each answer; a further page is a gap.
- A behavior whose paths hold a file from a reference answer on a changed declaration gets its checks with the reason `reference`. The item names the source, the location and the coverage. A behavior that the plan of v3.4 holds keeps its reason. A duty is never removed.
- The answer after the change comes from a live query. The answer before the change comes only from saved evidence; Bee checks out nothing and starts no backend for the base. A changed declaration with no saved answer that fits gives one gap that names it.
- Saved evidence fits when it is of this root, its `head` is the base commit or a commit between the base and `HEAD`, and its declaration file has, at that `head`, the version that the record names. The branch does not count.
- An answer that is not `complete` adds a gap. Each gap of this slice has the kind `reference_coverage` and is not open: it is advice in the report and changes no conclusion. A problem of `bee nav` never makes the command fail.
- All starts and all live queries of one command together have one limit, `start_secs` + `query_secs`. At its end Bee leaves as a client that goes away: this stops no backend and counts no failure. The first query of a group waits for the load inside this limit. After an answer `loading`, Bee does not ask that group again and gives a gap for each other declaration. The rest becomes a gap. The report names the time that the queries took.
- With the mode `off` or `shadow` the output is that of v3.4 byte for byte, with no new key.

**A rename or a move.** v3.4 owns this, and `bee nav` adds nothing and has no write path. The case N03 of the PRD is: a shared function gets a new name and moves to another file. By its code (`lifecycle/symbols.rs`, `follow`, and `lifecycle/apply.rs`, `follow_entries`, read at `edc67ec09`), v3.4 replaces the old entry with the new one in one write and keeps the behavior id, when exactly one new declaration in the changed files has the same body, where only its own name can differ, and no other removed declaration has that body. This is read and not run. So the part `same_id_one_write` of N03 runs on the merged build with exactly this case: the page has the old entry with its symbol, the function moves and gets a new name with the same body, and its callers follow. It passes when one cap writes the page one time, the id and the checks stay, each old criterion stays as it was, a new criterion is only a truth of the capped cell (the rule of v3.4 for each code cell), the new entry stands in place of the old one, and no gap `entry_unresolved` stays. When it does not pass, N03 is not met: the report says what is missing, and the owner decides before a release.

**The variant with a changed body.** When the function also gets a changed line, v3.4 has no proof. The old entry and its gap `entry_unresolved` stay, and a person or a report corrects the entry. v3.4 has no public function that replaces an entry with a proof of `bee nav` (answer of its leader, 2026-12-26). This variant is outside the text of N03 and is reported apart as a limit, never as a pass of N03.

### Limits that the report must state

- References are not proof of behavior. Dynamic names, templates, events and dependency injection are not seen.
- `.vue`, `.svelte` and languages outside the four groups have no support in this version.
- Rust: names that a macro or a build script makes are not seen. Without the `rust-src` component the standard library is not resolved.
- Python: names that `getattr`, `importlib` or an assignment makes are not followed.
- Go: files with `import "C"` or an inactive build tag are not loaded.
- The runtime folder of one sandbox is not visible in another, so two sandboxes on one worktree have two backends.
- Bee and the agent are one system user.

## Scope change: Python, Rust and Go

The owner wrote on 2026-12-26: "Tôi cần thêm python rust và golang". The Waggledance leader passed it on for the runtime and the installer in one shared release, with: "Hãy sửa mã, kiểm thử và bàn giao commit, không dừng ở kế hoạch." and "GIỚI HẠN: mode mặc định vẫn off. Không sudo, không đổi cấu hình thật trên máy, không phát hành riêng. Nếu upstream có hạn chế, báo cụ thể kèm bằng chứng, không hạ chuẩn."

This replaces the limit that `bee nav` reads only TypeScript and JavaScript. The installer (run-64464975ac9dc77c, branch `wt/code-nav-installer`) agreed to the keys and the pins on the same day.

### Criteria, fixed before any verdict

Each criterion runs on the real SWELSP backend with the real language server. A result of `rg`, of the fallback, or of a stand-in server does not count. The expected answers are written by hand from the sample, before the program answers.

| ID | Criterion |
|---|---|
| L01 | For each of Python, Rust and Go, on code in more than one file: the overview, the definition and the references are exact. With an unrelated symbol of the same name and without a string match the coverage is `complete`; with the word in a string it is `partial` with `text_only_matches`. The Rust sample has a use of `Self`. The sample has a method, a test file, a use in another package, and the same word in a comment, in a string and as an unrelated symbol. |
| L02 | A use under another name is found over two steps in Python and Rust. `renamed` is right only for a case that the report names. A use is never missing in a `complete` answer. |
| L03 | One repository with all five languages: each file goes to its own server, a question starts only that server, and no group of uses has a location of another language. A text match in a file of another language can stay in `unconfirmed`. |
| L04 | Projects below the root are found: a Cargo workspace two folders deep, two Go modules, two Python packages. A use in another Go module through `replace` that one question to gopls does not give is right only in a `partial` answer. |
| L05 | An absent key, a refused path or a wrong version stops only its language, and the answer names the key. No program that installs or downloads runs: traps for `rustup`, `npm` and `pip` stay empty, a local proxy that counts requests counts none, and an empty module cache stays empty. |
| L06 | No code of the project runs: `build.rs`, a procedural macro, a compiler wrapper, another `rustc`, `rust-analyzer.toml`, `rust-toolchain.toml`, a `toolchain` line in `go.mod`, a Python in the project, `rust-project.json` with a `sysroot`, `cargo.sysroot` and `cargo.extraEnv` in `rust-analyzer.toml`. Version 0.3.3162 obeys these keys only in the file of the user, so that file has the trap too, and each key has its control in the place where it works. This machine has no rustup, so the trap for `rust-toolchain.toml` is a stand-in for its proxy. The traps also hold for `capabilities` alone. Each trap is first shown to work without `bee nav` on one copy of the sample; Bee then gets a fresh copy. |
| L07 | The bytes and the list of the files of the project are the same before and after all questions. The samples hold each shape that makes a tool write: no `Cargo.lock`, one that is older than `Cargo.toml`, a line missing in `go.sum`, a `go.work` without `go.work.sum` and with a module from the cache, a `vendor` folder. |
| L08 | The backends are separate: a killed or hanging server of one language leaves the others answering; a change of `Cargo.toml` restarts only Rust; `stop` ends all of them and leaves no process; two worktrees never share one; a worktree below a checkout with its own `go.work` and `.cargo/config.toml` is not changed by them. |
| L09 | Code that the server cannot see gives `partial`, never a false `empty` or `complete`: no `Cargo.lock`, an inactive feature, a build tag, `import "C"`, `getattr` with the name as a string, a use in a Rust doc test. The state is judged; the reason is `not_loaded` or `text_only_matches`. |
| L10 | A real repository for each language, with symbols that an independent author selects and counts. No `complete` or `empty` answer has a miss, and no location is wrong. The report gives the misses of `partial` answers, the start time, the warm time and the memory. |
| L11 | TypeScript and JavaScript lose nothing: the matrix N01 to N11 and the probes have no new failed part, a config with only the four first keys works, and the warm p95 grows by at most 10 percent or 5 ms, the larger one, as the median of five runs of 50 queries. |

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/verify-pipeline/feature-map-plan.md | unverified | the planner that slice 2 extends |
| docs/knowledge/areas/hook-runtime/write-guard-request-shapes.md | suspect | the hook payloads |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/config_layers.rs` | the global layer |
| `packages/bee-rs/crates/bee/src/hooks/mod.rs` | the hook names |
| `packages/bee-rs/crates/bee/src/hooks/supply_chain/mod.rs` | the pattern of a PostToolUse hook with context |
| `packages/bee-rs/crates/bee/src/devtools/hook_manifests.rs` | the wiring for each host |
| `packages/bee-rs/crates/bee/src/verbs/verify/mod.rs` | the pattern of a command group |
| `packages/bee-rs/crates/bee/src/session_identity.rs` | the session of the caller |
