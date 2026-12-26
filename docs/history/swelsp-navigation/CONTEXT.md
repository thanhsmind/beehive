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
| D8 | One backend serves one real worktree root, one set of programs, one config and one user. It ends after the idle time, at `bee nav stop`, when the mode becomes `off`, or when its branch or TypeScript config changes. | PRD part 5. |
| D9 | The hook never starts a backend, never runs the shell command again, and never changes its output. It adds context only for the agent. | PRD part 4.2. |
| D10 | References add duties to a verification plan. They never remove one. | PRD part 4.5. |
| D11 | The link to the map uses the names and functions of v3.4. Bee proposes; the writer of v3.4 writes. This part starts when v3.4 reports its commit. | The owner: the adapter first, then the map. |
| D12 | The matrix N01 to N11 and the A/B runs stay outside the shipped tree. Narrow contract cases enter the repository. | The same rule as v3.3 and v3.4. |

## Contract: code-nav-v35

### Config

Merged config, all keys optional: `code_nav: {mode, start_secs: 8, query_secs: 10, max_groups: 30, page_bytes: 8192, idle_secs: 300, max_open: 40}`. A value outside a sane range is a usage error of `bee config validate` and falls back to the default in `bee nav` with a line in `notes`.

Global config only: `code_nav.backend: {kind: "swelsp", python, node, typescript_language_server, tsserver}`, four absolute paths. `typescript_language_server` and `tsserver` are the JavaScript files `lib/cli.mjs` and `lib/tsserver.js`. Bee checks each path two times: as written it is absolute and outside the real root, and after links are resolved it is a regular file outside the real root. Bee runs the path as written, because a Python environment is a link. Else the reason is `backend_untrusted`, or `backend_missing` when nothing is there.

### Commands

`bee nav capabilities [--file <f>]`, `overview --file <f> [--cursor <c>]`, `definition --file <f> --symbol <s> [--line <n> --column <n>] [--cursor <c>]`, `references --file <f> --symbol <s> [--line <n> --column <n>] [--cursor <c>] [--save]`, `annotate` (reads `path:line` lines or JSON `[{"file","line"}]` on stdin), `status`, `stop [--all]`, `report [--since <iso>]`. Each takes `--json`. `status`, `report` and `stop` never start a backend.

A `symbol` is a path of names with `.`, `/` or `::`. It matches a declaration when its names are the last names of the path of that declaration.

### Result `bee-nav/1`

`{schema, op, status, reason, backend: {name, version, server} | null, mode, document: {file, version} | null, coverage: {state, reasons}, elapsed_ms, truncated, cursor, data, fallback, notes}`

- `version` is the first 16 hex digits of the SHA-256 of the bytes on disk.
- `coverage.state` is `complete` or `partial`. Reasons: `text_only_matches`, `open_limit`, `outside_root`, `ignored_file`, `no_project_config`, `page_limit`, `position_mismatch`, `config_limit`, `dynamic_name` (the name is also in a string or a template), `default_export` (the symbol can have another name in a file that the server did not load), `no_declaration` (the file neither declares nor uses the name). `reasons` is empty only for `complete`, and for a state that is not `ok` or `empty`: there `reason` says why.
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
| `timeout` | `start`, `query`, `busy` |
| `error` | `outside_root`, `not_listed` (absent, ignored, or not a regular file), `backend_failed`, `position_outside_file`, `bad_cursor` |
| `ambiguous` | `declarations`, `targets` |
| `empty` | `no_reference`, `no_location` |

The keys of `data`:

| Operation | Keys |
|---|---|
| `capabilities` | `languages: [{id, extensions}]`, `operations: [{op, supported, reason}]`, `programs: [{name, path, version, ok}]`, `running` |
| `overview` | `symbols: [{path, kind, start_line, end_line, depth}]`, `unnamed` |
| `definition` | `declaration: {file, path, kind, line, column, start_line, end_line} or null`, `body: {lines: [first, last], of_lines, remaining_lines, text} or null`, `via: declaration, use or position`, `external`, `candidates` |
| `references` | `declaration`, `total`, `groups: [{file, symbol, start_line, end_line, uses: [{line, column, kind, text}]}]`, `unconfirmed: [{file, count, lines}]`, `outside`, `ignored`, `saved` |
| `annotate` | `annotations: [{file, line, symbol, kind, start_line, end_line}]`, `skipped` |
| `status` | `running`, `pid`, `processes`, `rss_mb`, `started_at`, `idle_secs`, `queries` |

`symbol` is null for a use with no enclosing symbol. `text` of a use is its line, at most 160 characters.

### The text for agents

Each session start, of a leader, a worker and a verifier, gets at most 90 words from `verbs/nav/agent.md`: which question fits which command, that `partial` needs a text search, and that a use is not a proof. It is there only in the mode `auto` with programs that pass the checks. The supervisor board does not get it.

### Operations

- **capabilities** names the backend, the versions, the languages with their file endings, each operation with `supported`, and the reason for each part that is absent. It does not start a server. It checks that the programs exist and that the installed package versions are the pinned ones.
- **overview** gives each symbol with its full path, kind and line range, and no body. A name that the server cannot give (`<unknown>`, a callback) is left out and counted.
- **definition** gives the declaration and its exact text. When the file does not declare the symbol but uses it, Bee follows the use, and `data.via` is `use`. With a position, Bee starts from that position. A function with overload signatures gives `ambiguous`, unless a position selects one. A declaration in a file that Bee does not read, such as a package, gives `ok` with `declaration` null, a count in `external` and the coverage `partial`. The same holds when no declaration is found, with the text matches in `fallback`. A text over the page limit has pages; `data.body` has `lines`, `of_lines` and `remaining_lines`.
- **references** gives the locations by file and enclosing symbol. A location with no enclosing symbol is in the group `null`. Each location has a `kind`: `import`, `call`, `type`, `write` or `reference`, from the tokens around it. `reference` is the answer when it is not clear. Text matches of the name that the server did not confirm are in `data.unconfirmed`, by file with a count and the first lines. Files are opened in this order: the file of the question, then by path. `--save` writes `.bee/tmp/nav/evidence/<digest of the query and the versions>.json` with the session, the root, the branch, the `HEAD` commit and the result, so that another session of this worktree can read it.
- **a loading project**: an answer counts only when the project of the file is loaded. Bee waits for the load inside `query_secs`, and gives `timeout` when the time ends. All pages of one query have the same `total`.
- **the query limit**: `query_secs` counts for all requests of one command together, from the time that the backend is ready.
- **a symbol with a second name**: a default export, with or without a name of its own, `export { x as y }`, `export =`, `module.exports` and `exports.y = x` can have another name in the file that uses it, so the text search on the name proves nothing there. For such a symbol, `complete` and `empty` need positive proof: each listed TypeScript or JavaScript file is in the set of files that the server says it loaded, or Bee opened it. Else the answer is `ok` and `partial` with `default_export`, or `no_project_config` when the project has no config. Bee does not try to know each import rule. Its search for importers can only add uses, and never proves that there are none. The fallback also searches for the name of the module.
- **each wait has an end**: a connect, a read, `stop` and the mode `off` end within the limits also when the backend process is frozen or its line is full. A new backend process waits and does nothing until its caller has written a record that names it, so `stop` can end each backend that does work. Known limit: no program can create a process and its record in one step. A process that is suspended between the two, and whose caller then dies, holds the lock for as long as it stays suspended.
- **the fallback finds what git lists**: also a file that `.ignore` or `.rgignore` names.
- **one read**: the version, the text and the positions of an answer come from the same bytes of an open file that Bee checked. Bee checks the open file, not only its path.
- **another local name**: a use under a changed name (`import { x as y }`, `export { x as y }`) is a use. Bee accepts a location when the token there is the name, or a local name that such a clause of that file gives to it.
- **the exact text** keeps the line ends of the file, so a CRLF file gives CRLF.
- **a name that is not in the file** gives `ok`, a null `declaration` and the coverage reason `no_declaration`. It never gives `empty`, because `empty` says that a symbol has no use.
- **annotate** gives for each location the innermost named symbol and its line range. An input line that cannot be parsed, or is outside the root, has no annotation and is counted.
- **cursor** is text that holds the operation, the query, the offset, and a digest of the versions of all files in the answer. Another digest gives `stale` with the reason `cursor_expired`.

### Paths

The root is the real path that `git rev-parse --show-toplevel` gives from the working directory of the caller, and in the hook from the `cwd` of the payload. It is never the control checkout of a worktree. A relative `--file` is relative to that working directory. The log, `--save` and the merged config belong to this root. Bee resolves the real path of the root and of each file, in the question and in the answer. A file outside the real root, through `..`, a link or a URI, is `error` with the reason `outside_root` in a question and a count in an answer. Bee never reads or names it. Bee reads only regular files that `git ls-files -co --exclude-standard` lists, so a nested worktree, an ignored folder and `node_modules` stay out. Files over 2 MB are `unsupported`. A project without git is `unsupported` with the reason `no_git`.

### Backend process

- The folder is `<runtime>/bee-nav-<uid>/<key>/`, mode 0700, with `<runtime>` as `$XDG_RUNTIME_DIR` or the temp folder. The folder must belong to the user and must not be a link. The key is the first 16 hex digits of a digest of the real root, the program paths, the pinned versions, the version of the program text and the uid. When the folder is a link or belongs to another user, or the socket path has more than 100 bytes, the reason is `runtime_unusable` and nothing starts.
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

PostToolUse for `Bash` and `Grep`. It acts only in the mode `auto`, when a backend of this root is live, the output has `path:line:` or the structured result of `Grep`, and the file is TypeScript or JavaScript below the root. It annotates a location only when the text after `path:line:` is equal to that line of the file on disk, without the outer spaces, so a path that is relative to another folder names no wrong symbol. It annotates at most 20 distinct locations in 400 ms and adds at most 1500 bytes of `additionalContext`. In `shadow` it only logs. On each problem it prints nothing and exits 0. It never holds or changes the result of the tool.

### Log

`.bee/logs/nav.jsonl`: `{ts, session, op, status, reason, backend, mode, shadow, elapsed_ms, bytes, groups, truncated, coverage, started, rss_mb}`. No path, no symbol, no code, no shell text. `bee nav report` gives the counts, the share of fallback, p50 and p95, the highest memory and the missing parts.

### Slice 2: the map (after v3.4)

- When `dispatch prepare` renders the block of the feature map and the mode is `auto`, each entry point has one ready command: `definition` when it has a symbol, else `overview`. A cell with no code file gets none.
- `bee verify impact` and `affected` add the reason `reference` for a behavior whose paths hold a file from saved evidence of this root and branch, or from a live reference query on the changed declarations, before and after the change. The item names the source, the location and the coverage. A result that is not complete adds a gap, and removes nothing.
- A rename or a move gives a proposal in the form of v3.4 with the same behavior id. `bee nav` has no write path.

### Limits that the report must state

- References are not proof of behavior. Dynamic names, templates, events and dependency injection are not seen.
- `.vue`, `.svelte` and other languages have no support in this version.
- The runtime folder of one sandbox is not visible in another, so two sandboxes on one worktree have two backends.
- Bee and the agent are one system user.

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
