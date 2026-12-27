# Survey of SWELSP before the dependency

Date: 2026-12-26. Each fact is from the source at the pinned commit or from a run on this repository.

## Versions and licences

| Part | Pin | Licence |
|---|---|---|
| SWELSP | `7248816ac053cc0fb774b542f06b0954fd16cae0`, package `swelsp-workspace` 0.1.0 | MIT |
| Serena fork `Gwihwan-Go/serena` | `daa98c404a96a9b2afc0a307defb3e872cc797b4`, package `serena-agent` 1.1.2. The installer of SWELSP pins the same commit. | MIT |
| typescript-language-server | 5.1.3, the pin of the fork | Apache-2.0 |
| typescript | 5.9.3, the pin of the fork | Apache-2.0 |

The Python environment has 293 MB. The two npm packages have 26 MB. It needs Python 3.12 or newer, `node` and `npm`.

## Real interface

- `python -m serena_agent.bridge <project> <socket>` keeps one Serena agent and reads one JSON request for each connection on a unix socket. The tools are `get_symbols_overview`, `find_symbol`, `find_referencing_symbols` and others.
- `swelsp call <tool>` prints text for an agent: `get_code_overview`, `read_def`, `find_refs`.
- Neither gives the character positions, a document version, a cursor, or the seven states of the PRD.

## Languages

Upstream says that Python, Go and JS/TS are tested with Claude Code and Codex. C, C++, Ruby, Rust and PHP are in progress there. Java is not supported. This work checked TypeScript and JavaScript only. A `.vue` file needs another server, so it is `unsupported`.

## Child processes

One bridge starts `typescript-language-server`, and that one starts two `tsserver` processes. The language server has its own process group, so a kill of the group of the bridge does not reach it. Measured on this repository: 123 MB for Python, 71 MB, 190 MB and 197 MB for node, about 580 MB together. After a kill of Python with signal 9 all three node processes ended in 0.25 s.

## What upstream does that Bee must not accept

| Behavior of upstream | Answer of the adapter |
|---|---|
| It runs `npm install` when the server or its version file is absent. | Bee gives the paths of an installed server. The install function is replaced by one that returns that path. |
| Automatic type acquisition of tsserver downloads packages. | `disableAutomaticTypingAcquisition` is set. |
| With no valid `tsserver.path`, typescript-language-server uses the `tsserver` of the project before its own (`lib/cli.mjs` of 5.1.3, `findTypescriptVersion`). That runs code of the project. | `tsserver.path` is set to the trusted one and checked before the start. |
| Serena selects one language by the number of files. On this repository it selected Rust and failed. | The project file of Serena names the language of the query. |
| Serena writes `.serena/` in the project and reads settings from it. | The data folder is in the runtime folder of Bee. |
| The bridge has tools that edit files. | The adapter has no operation that writes. |
| A location outside the project is dropped with no count. | The adapter reads the raw answer and counts it. |

## First real query

Command: a probe on `.pi/extensions/bee-guard/state.ts`, symbol `beltEnv`, through `serena_agent.bridge` of SWELSP.

| Step | Result |
|---|---|
| Start | 1.3 s to 3.2 s |
| `find_symbol` | correct file and lines |
| `find_referencing_symbols` | no usage, although the text has 17 uses |
| LSP references after the 7 files with that name are open | 17 of 17 uses, 50 ms, then 4 ms |

The folder has no `tsconfig.json`, so tsserver knows only open files. An empty answer is then false. The adapter opens the files that hold the name before it asks, and it compares the answer with the text.

## Decision

Bee wraps SWELSP. A small Python program inside the `bee` binary runs in the Python of SWELSP. It builds the agent with `serena_agent.bridge._build_agent` and asks the language server object of the fork. The name of the backend in each result is `swelsp`, with both commits. The parts that Bee adds are: positions, versions, states, pages, the candidate files, the text comparison, the limits of the table above, and the ownership of the processes.
