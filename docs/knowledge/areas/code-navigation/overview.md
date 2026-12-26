---
type: bee.area
title: "Code navigation — bee nav, the contract code-nav-v35 and why an answer says what it does not know"
description: "Why bee nav is off until an owner turns it on, why only the global config of the user names the backend programs, why an empty references answer is rare, and why partial coverage, unsupported, stale, ambiguous or timeout needs a text search."
tags: [code-navigation, language-server, trust-boundary, contract]
timestamp: 2026-12-27
bee:
  id: code-navigation-overview
  lifecycle: active
  areas: [code-navigation]
  required_context: []
  decisions: [swelsp-navigation D1-D15 (docs/history/swelsp-navigation/CONTEXT.md), d7871ef2 (contract code-nav-v35)]
  sources: [docs/history/swelsp-navigation/CONTEXT.md, docs/history/swelsp-navigation/PRD.md, docs/history/swelsp-navigation/survey.md]
  authoritative_for: "code-navigation: the contract of bee nav, its trust boundary and what its answers prove"
  owns.code: [packages/bee-rs/crates/bee/src/verbs/nav/definition.rs, packages/bee-rs/crates/bee/src/verbs/nav/lang/mod.rs, packages/bee-rs/crates/bee/src/verbs/nav/lang/script.rs, packages/bee-rs/crates/bee/src/verbs/nav/lang/python.rs, packages/bee-rs/crates/bee/src/verbs/nav/lang/python/reading.rs, packages/bee-rs/crates/bee/src/verbs/nav/lang/rust.rs, packages/bee-rs/crates/bee/src/verbs/nav/lang/rust/reading.rs, packages/bee-rs/crates/bee/src/verbs/nav/lang/go.rs, packages/bee-rs/crates/bee/src/verbs/nav/lang/go/reading.rs, packages/bee-rs/crates/bee/src/verbs/nav/mod.rs, packages/bee-rs/crates/bee/src/verbs/nav/config.rs, packages/bee-rs/crates/bee/src/verbs/nav/backend.rs, packages/bee-rs/crates/bee/src/verbs/nav/model.rs, packages/bee-rs/crates/bee/src/verbs/nav/paths.rs, packages/bee-rs/crates/bee/src/verbs/nav/program.py, packages/bee-rs/crates/bee/src/verbs/nav/references.rs, packages/bee-rs/crates/bee/src/hooks/nav_annotate.rs, packages/bee-rs/crates/bee/src/verbs/nav/impact.rs]
  owns.skills: []
  owns.tests: [packages/bee-rs/crates/bee/tests/nav_contract.rs, packages/bee-rs/crates/bee/tests/nav_rust.rs, packages/bee-rs/crates/bee/tests/nav_go.rs, packages/bee-rs/crates/bee/tests/nav_map.rs]
  anchors: [packages/bee-rs/crates/bee/src/verbs/nav/definition.rs, packages/bee-rs/crates/bee/src/verbs/nav/lang/mod.rs, packages/bee-rs/crates/bee/src/verbs/nav/lang/script.rs, packages/bee-rs/crates/bee/src/verbs/nav/lang/python.rs, packages/bee-rs/crates/bee/src/verbs/nav/lang/python/reading.rs, packages/bee-rs/crates/bee/src/verbs/nav/lang/rust.rs, packages/bee-rs/crates/bee/src/verbs/nav/lang/rust/reading.rs, packages/bee-rs/crates/bee/src/verbs/nav/lang/go.rs, packages/bee-rs/crates/bee/src/verbs/nav/lang/go/reading.rs, packages/bee-rs/crates/bee/src/verbs/nav/mod.rs, packages/bee-rs/crates/bee/src/verbs/nav/config.rs, packages/bee-rs/crates/bee/src/verbs/nav/backend.rs, packages/bee-rs/crates/bee/src/verbs/nav/model.rs, packages/bee-rs/crates/bee/src/verbs/nav/paths.rs, packages/bee-rs/crates/bee/src/verbs/nav/program.py, packages/bee-rs/crates/bee/src/verbs/nav/annotate.rs, packages/bee-rs/crates/bee/src/verbs/nav/references.rs, packages/bee-rs/crates/bee/src/hooks/nav_annotate.rs, packages/bee-rs/crates/bee/tests/nav_contract.rs, packages/bee-rs/crates/bee/tests/nav_rust.rs, packages/bee-rs/crates/bee/tests/nav_go.rs, packages/bee-rs/crates/bee/src/verbs/nav/overview.rs, packages/bee-rs/crates/bee/src/verbs/nav/agent.md, packages/bee-rs/crates/bee/src/verbs/nav/impact.rs, packages/bee-rs/crates/bee/src/verbs/verify/reference.rs, packages/bee-rs/crates/bee/tests/nav_map.rs, packages/bee-rs/crates/bee/src/herding/mailbox.rs]
---

# Code navigation — bee nav

Read when: you change `bee nav`, you turn it on or off, or an answer surprises
you with `unsupported`, `partial`, `ambiguous`, `stale` or `timeout`.

`bee nav` gives an agent the outline of one file, one definition with its exact
text, or the places that use a symbol, so it reads less code. The contract is
`code-nav-v35` in `docs/history/swelsp-navigation/CONTEXT.md`; this page holds
the reasons. The page for the owner is `docs/handbook/code-navigation.md`.

The mode is `off` until an owner sets it. This page claims no saving in tokens
or money: the evidence of the feature holds no A/B run.

## Trust boundary

- Only the global config of the user names the programs of the backend. A
  project file must not choose a program that runs. A backend key in a project
  file is ignored and reported.
- Bee never installs or downloads. Upstream runs a package install when its
  server is absent and can run the `tsserver` of the project; Bee replaces the
  first and requires a trusted `tsserver` path for the second.
- A program path inside the project root is refused, so a commit cannot ship
  the program that Bee then runs.
- A file outside the real root is never read or named, in a question or in an
  answer.
- The privacy of the log is a rule: no path, no symbol, no code and no shell
  text goes into it.

## What an answer proves

- A use is not a proof of behavior. Dynamic names, templates, events and
  dependency injection are not seen.
- `empty` is rare on purpose. It needs a completed query and no other use of the
  name in the text of the project. On this repository the language server said
  that a symbol had no use while the text had 17 uses.
- A symbol with a second name (a default export, a renaming export clause,
  `export =`, CommonJS `exports`) is `complete` or `empty` only when each listed
  TypeScript or JavaScript file is in the file list of a loaded project or was
  opened. Rejected: a list of import forms; each verification round found a form
  that the list did not know. A search for importers stays only to open files.
- The loaded files are not enough for two cases. An alias that only a bundler
  knows loads the importer and links it to nothing, so such a symbol is also
  `partial` when a listed file imports a string that ends in the module name and
  holds no confirmed use. A project that sets `moduleSuffixes` is never proven:
  the import string check does not cover a suffixed project with no importer.
- In a project where one listed file is in no loaded project, such as a tool
  config outside `include`, a default export is never `complete`.
- `partial` means that the answer did not cover something that the page or the
  reason names. A text search is the next step, and the answer gives the
  commands.
- More than one declaration gives `ambiguous`. Bee selects none, because a
  wrong pick reads as a fact.
- Bee keeps no result cache. Each answer is made from the present bytes and each
  location is checked against the file on disk. Rejected: a cache with
  invalidation; a warm query of the language server took milliseconds, so it
  buys little and can serve stale data.
- A failure is never a reason to drop a check. References only add duties to a
  verification plan. `bee nav` has no write path to the map; the v3.4 writer is
  the only one.

## The link to the feature map

- Only `bee verify impact` and `affected` ask for references, after the v3.4
  plan is made. `prepare`, `quick`, `full`, `upkeep` and the verdict share the
  planner, so a query there would start a process where a user expects none.
- The added checks come from a second run of the v3.4 planner over the files
  that use a changed declaration. Rejected: items built by hand, a second place
  for the rules of cost, state and base checks.
- A changed line names its innermost symbol, but not a variable of one line in a
  function. Its references stay in the function, so the caller of the function
  would be missed.
- All starts and queries of one command share `start_secs` + `query_secs`. At
  the end Bee drops the connection and reports `busy`. It must not use the
  per-query deadline path, which stops the backend and counts a failure.
- A group that answers `loading` is not asked again in that command.
- A backend that `impact` starts stays, as after each other query.
- A rename with a move is v3.4 work. The case N03 asks that the criteria stay;
  the cap also adds the truths of the cell as criteria, and that is not a loss.

## Language groups

- What differs between languages lives in one place for each group: a module
  below `nav/lang` and a class in `program.py`. Shared code that names a
  language by hand is a fault.
- Pyright leaves the uses of a new name (`import x as y`) out of its references
  answer, but its definition request leads from the new name to the original
  declaration, also over two steps (seen with 1.1.403). So the Python proof asks
  for the definition at each match of each name. Rejected: the references
  request alone, which gave a `complete` answer with uses missing.
- A definition target can carry another name than the one asked (`import x as
  y` leads from `y` to `x`), or be a module with the name of its function
  (`from tally import tally`). Both gave `position_mismatch`, the first with no
  declaration (seen with Pyright 1.1.403). Each group says which names an import
  binds and which place is a module; `references` then starts from the
  declaration. The script group keeps the strict name check. A dotted symbol
  also keeps it, because its qualifier cannot be checked against the path of a
  renamed declaration.
- A match that leads into a `.pyi` twin or an ignored copy of the module stays
  unconfirmed, because it may be the same symbol.
- Pyright reads a closed file one time and asks its client to report changes.
  Without that report a repointed star re-export, in a file that does not hold
  the name, gave `empty` and `complete` for a symbol in use. The Python backend
  sends `workspace/didChangeWatchedFiles` before each query.
- Pyright needs no loaded-file proof: the text matches are the set that must be
  explained.
- The upstream wait for Pyright ends after 5 seconds and then continues, so Bee
  waits for the log line of the server that names its source files.
- A question on Python or a Python backend lists no text match of another
  language group. A TypeScript or JavaScript answer still lists all of them, so
  a setup that names only the four first keys answers as before.
- `annotate` starts a `script` backend as before, and attaches to the others
  only when one runs.
- An absent key, a refused path or a wrong version stops only the group that
  names it, so a machine with no Go toolchain still answers on TypeScript. The
  note names the key, because `backend_not_configured` alone does not say which
  one to add. With no `code_nav.backend` of kind `swelsp` there is no note.
- Only `references` compares its answer with what the server loaded. A
  `definition` or an `overview` can say `complete` where `references` says
  `partial` (seen for a Go file behind a build tag).

## Rust: why a repository cannot run code through the server

Each claim was seen with rust-analyzer 0.3.3162 and cargo 1.100.1 on a machine
without rustup.

- The environment beats `config.toml` of cargo for `rustc`, the wrappers and the
  rustflags. Empty rustflags matter: rust-analyzer sets `RUSTC_BOOTSTRAP` for
  some cargo calls, so a rustflag of the project could load a codegen backend.
  The cost is that code behind a `cfg` from rustflags is inactive.
- No variable clears the `[env]` table of a cargo config, and it reaches each
  `rustc` that cargo or rust-analyzer starts. A `LD_PRELOAD` there would load a
  library of the project. So a workspace whose config files set a loader
  variable, or cannot be parsed, is not given to the server, and references are
  `partial` with `not_loaded`. Rejected: the same variable set empty in the
  environment, because `force = true` wins over it.
- A `cargo` in `$CARGO_HOME/bin` wins over `CARGO`. The server therefore gets a
  `CARGO_HOME` in the backend folder that links only the registry, the git
  checkouts and the config files of the user.
- With no project at all the server searches by itself and would read a
  `rust-project.json`. An empty inline project stops that search.

## Rust: what the load hides

- The message of `experimental/serverStatus` is the sign of a smaller load, such
  as a missing `Cargo.lock`. The notice about a missing `rust-src` is ignored,
  or each answer on such a machine would be `partial`. Without `rust-src` a use
  inside `println!` or `assert!`, or behind a type of the standard library, is
  not resolved; it stays a text match.
- A file that holds the name and has no parent module gives `not_loaded`.
- rust-analyzer leaves the uses of a new name out of its references, so Bee asks
  for the definition at each match, as for Python.
- A call through a trait leads to the trait, not to the implementation. For a
  declaration in a `trait` or an `impl ... for` block, a match that leads
  elsewhere therefore stays unconfirmed.
- An `impl` block is a container of names and no symbol of its own, else the
  name of each type would be `ambiguous`.

## Go: what gopls and the go command do by themselves

Seen with gopls v0.25.0 and go 1.27.4.

- In workspace mode the go command writes a missing sum into `go.work.sum`.
  The server therefore gets a copy of `go.work`, with absolute paths, in the
  backend folder. A `vendor` folder beside `go.work` needs no sum and is only
  found from the real file, so that case keeps it.
- `GOWORK` is always set, to one listed file or to `off`, so a `go.work` above
  the root or one that git ignores is never read. One `go.work` is used: the one
  at the root, else the only one. With another one the answer is `partial`.
- Without a shared `go.work`, one references request does not give the uses in
  another module, also with `replace`. The definition request from that use
  leads back, so Bee asks it at each match that references did not give.
- A references request on a method also gives calls through an interface of
  the same view, but not of another module. A match that leads to an interface
  method, to nothing that the outline names, or out of the root stays
  unconfirmed for a method.
- A definition or references request in a file that no package holds, such as
  one behind a build tag, is an error. It counts as no answer for such a file
  only; for a loaded file it stays a failure.
- The loaded files come from `go list`. One required module that is not in the
  module cache fails the whole list, so every answer in that module graph is
  `partial` with `not_loaded`, although gopls still gives some uses.
- `gopls version` alone leaves a telemetry helper in its own process group,
  which a stop of the backend does not reach. The mode file in the `HOME` of
  the backend folder prevents it. The build cache, the gopls cache and the
  import index of gopls live in that folder too.
- A go command creates a lock file in its module cache. When the cache of the
  user is absent or empty, the backend folder gets one instead.

## The backend

- One backend serves one real worktree root, one language group, one set of
  programs, one config and one user, because two worktrees have the same
  relative paths and different bytes, and a fault of one language must not stop
  another.
- The project files of a group are searched in the folders that hold a listed
  file. One in a folder with only ignored files is not seen; a walk of each
  ignored folder was rejected for its cost.
- It ends after the idle time, at `bee nav stop`, when the mode is `off`, or
  when the branch or a project file of its language changes. One server holds some hundreds
  of megabytes on this repository.
- Two failures in a row in one session pause the backend for that session, so a
  broken install costs two waits and not one for each question.
- The hook `nav-annotate` never starts a backend, never runs the command again
  and never changes its output. A hook that starts a server makes each search
  pay for a start.

## How an agent hears of the commands

The session-start hook adds the file agent.md of the nav module. It is
the one place that a leader and a herded worker both pass. A line in a prompt or
a skill was rejected: each session loads it, also with the mode `off`. The text
goes out only when the programs of at least one language group pass the checks,
because a command that cannot run costs the agent a turn. It names all the
languages also where only one group is set up, so it says what `unsupported`
means for the others. It has a limit of 90 words.

Two faults kept a herded worker away from `bee nav`: the texts named `bee nav`,
which gives exit 127 where no `bee` is on `PATH`, and the herding brief forbade
it, so each command names `.bee/bin/bee nav` and the brief allows it under the
same test, except in a read-only job, whose guard refuses it. The session
start of such a job leaves the text out too, with the guard's own test of the
job.

## Why the records of bee are no text use

The records of bee hold the text of tasks, so a task that names its symbol made
the answer `partial` where those records are not ignored, as in a project copy.
Ignoring all of `.bee/` was rejected: a project can keep its own code there.

## Rejected ways to reach SWELSP

- A call of `swelsp call`: its text has no positions, no versions and no states.
- The unchanged bridge of SWELSP: it installs packages, writes in the project
  and selects one language by the number of files.
- An MCP server: each host then needs a registration and each session loads the
  tool schemas.

## Known limits

- TypeScript, JavaScript, Python, Rust and Go. Vue, Svelte and other languages
  give `unsupported`.
- Go files behind an inactive build tag or with `import "C"` are not loaded. A
  required module that is not cached, or a second `go.work`, makes `references`
  `partial`.
- Rust names that a macro or a build script makes are not seen. Without
  `rust-src` or `Cargo.lock`, or with a loader variable in a cargo config,
  `references` can be `partial`; the reasons are above.
- Python names that `getattr`, `importlib` or an assignment makes are not
  followed. A string that holds the name gives `partial`.
- Python packages that are not in the project stay unresolved. An interpreter of
  the project could run code of the project (D15), so none starts.
- Linux and macOS only.
- The runtime folder of one sandbox is not visible in another, so two sandboxes
  on one worktree have two backends.
- Bee and the agent are one system user.
