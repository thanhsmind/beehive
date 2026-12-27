# Read code with bee nav

An agent asks Bee for the outline of a file, one definition or the places that
use a symbol, and reads less code. The answer says what it does not know. In the
mode `auto` the same references add checks to a verification plan and put ready
commands into a worker prompt.

## Sub-features

- `nav-query` gives outline, definition and references for TypeScript,
  JavaScript and Python, with status, report and stop.
- `nav-rust` answers on Rust files.
- `nav-go` answers on Go files.
- `nav-hint` adds the symbols around search hits and the session text. The hint
  also reaches a worker session, a read-only job gets no session text, and the
  hook files of the runtimes start the hint after a search.
- `nav-map` links the references to the feature map.
- `nav-setup` sets up the backend in the install command.

## How to get to it (user POV)

- Run `bee nav references --file <f> --symbol <s>`.
- Run `bee nav definition --file <f> --symbol <s>`.
- Run `bee nav overview --file <f>`.
- A search with rg or Grep in a session.
- Run `bee verify impact` or `bee verify affected --base <ref>` with the mode
  `auto`.
- Run `bash scripts/install.sh`.

## Driving it with control-bee

Preconditions:

- A checkout of this repository. The program is built from it through
  `bash scripts/own-profile.sh`. These recipes need no control-bee sandbox.
- The mode is `off` by default. Each recipe below sets its own config in a
  temporary folder.

- **Queries and the hook.** Run
  `bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test nav_contract`.
  It ends with `test result: ok.`.
- **The map link.** Run
  `bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test nav_map`.
  It ends with `test result: ok.`.
- **The hook files.** Run
  `bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test repository_text_rules`.
  It prints `test the_committed_hook_manifests_match_the_catalog ... ok`: the
  three hook files are the render of the catalog. No host runs here.
- **Rust and Go.** Run the same command with `--test nav_rust` or
  `--test nav_go`. A line that starts with `SKIPPED:` means that nothing was
  proven.
- **Install.** Run
  `bash .bee/verify/core/run-core --build --only K5-code-nav --out <dir>`.
  It ends with `run-core: 1 of 1 cases pass`.

```json bee-map
{
 "paths": [
  "packages/bee-rs/crates/bee/src/verbs/nav/**",
  "packages/bee-rs/crates/bee/src/hooks/nav_annotate.rs",
  "scripts/code-nav/setup.py",
  "packages/bee-rs/crates/bee/src/hooks/mod.rs",
  "packages/bee-rs/crates/bee/src/hooks/worker_guard.rs",
  "packages/bee-rs/crates/bee/src/devtools/hook_manifests.rs",
  "packages/bee/hooks/claude-hooks.json",
  "packages/bee/hooks/hooks.json",
  ".codex/hooks.json",
  "packages/bee-rs/crates/bee/tests/repository_text_rules.rs"
 ],
 "behaviors": [
  {
   "id": "nav-query",
   "line": "bee nav references --file <f> --symbol <s>",
   "paths": [
    "packages/bee-rs/crates/bee/src/verbs/nav/mod.rs",
    "packages/bee-rs/crates/bee/src/verbs/nav/backend.rs",
    "packages/bee-rs/crates/bee/src/verbs/nav/config.rs",
    "packages/bee-rs/crates/bee/src/verbs/nav/cursor.rs",
    "packages/bee-rs/crates/bee/src/verbs/nav/definition.rs",
    "packages/bee-rs/crates/bee/src/verbs/nav/log.rs",
    "packages/bee-rs/crates/bee/src/verbs/nav/model.rs",
    "packages/bee-rs/crates/bee/src/verbs/nav/overview.rs",
    "packages/bee-rs/crates/bee/src/verbs/nav/paths.rs",
    "packages/bee-rs/crates/bee/src/verbs/nav/process.rs",
    "packages/bee-rs/crates/bee/src/verbs/nav/program.py",
    "packages/bee-rs/crates/bee/src/verbs/nav/references.rs",
    "packages/bee-rs/crates/bee/src/verbs/nav/report.rs",
    "packages/bee-rs/crates/bee/src/verbs/nav/text.rs",
    "packages/bee-rs/crates/bee/src/verbs/nav/annotate.rs",
    "packages/bee-rs/crates/bee/src/verbs/nav/lang/mod.rs",
    "packages/bee-rs/crates/bee/src/verbs/nav/lang/script.rs",
    "packages/bee-rs/crates/bee/src/verbs/nav/lang/python.rs",
    "packages/bee-rs/crates/bee/src/verbs/nav/lang/python/**",
    "packages/bee-rs/crates/bee/tests/nav_contract.rs"
   ],
   "criteria": [
    "nav-query"
   ],
   "result": "an answer names its state and what it does not cover",
   "risk": "medium",
   "checks": [
    {
     "id": "nav-contract",
     "method": "contract",
     "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test nav_contract",
     "expect": [
      {
       "contains": "test result: ok."
      }
     ],
     "observe": "the program answers on temporary projects through a stand-in language server",
     "cost": {
      "secs": 180,
      "starts": [
       "build"
      ]
     },
     "timeout_secs": 900
    }
   ]
  },
  {
   "id": "nav-rust",
   "line": "bee nav definition --file <f> --symbol <s>",
   "paths": [
    "packages/bee-rs/crates/bee/src/verbs/nav/lang/rust.rs",
    "packages/bee-rs/crates/bee/src/verbs/nav/lang/rust/**",
    "packages/bee-rs/crates/bee/tests/nav_rust.rs"
   ],
   "criteria": [
    "nav-rust"
   ],
   "result": "a Rust question gets exact places and runs no code of the project",
   "risk": "high",
   "checks": [
    {
     "id": "nav-rust",
     "method": "contract",
     "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test nav_rust",
     "expect": [
      {
       "contains": "test result: ok."
      }
     ],
     "observe": "the real rust-analyzer answers; it also ends ok when the SWELSP Python, the language server or the compiler is absent, and then it proves nothing",
     "cost": {
      "secs": 120,
      "starts": [
       "build"
      ]
     },
     "timeout_secs": 900
    }
   ]
  },
  {
   "id": "nav-go",
   "line": "bee nav overview --file <f>",
   "paths": [
    "packages/bee-rs/crates/bee/src/verbs/nav/lang/go.rs",
    "packages/bee-rs/crates/bee/src/verbs/nav/lang/go/**",
    "packages/bee-rs/crates/bee/tests/nav_go.rs"
   ],
   "criteria": [
    "nav-go"
   ],
   "result": "a Go question gets exact places and changes no file of the project",
   "risk": "high",
   "checks": [
    {
     "id": "nav-go",
     "method": "contract",
     "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test nav_go",
     "expect": [
      {
       "contains": "test result: ok."
      }
     ],
     "observe": "the real gopls answers; it also ends ok when the SWELSP Python, the language server or the compiler is absent, and then it proves nothing",
     "cost": {
      "secs": 120,
      "starts": [
       "build"
      ]
     },
     "timeout_secs": 900
    }
   ]
  },
  {
   "id": "nav-hint",
   "line": "A search with rg or Grep in a session",
   "paths": [
    "packages/bee-rs/crates/bee/src/hooks/nav_annotate.rs",
    "packages/bee-rs/crates/bee/src/verbs/nav/annotate.rs",
    "packages/bee-rs/crates/bee/src/verbs/nav/agent.md",
    "packages/bee-rs/crates/bee/src/hooks/mod.rs",
    "packages/bee-rs/crates/bee/src/hooks/worker_guard.rs",
    "packages/bee-rs/crates/bee/src/devtools/hook_manifests.rs",
    "packages/bee/hooks/claude-hooks.json",
    "packages/bee/hooks/hooks.json",
    ".codex/hooks.json",
    "packages/bee-rs/crates/bee/tests/repository_text_rules.rs"
   ],
   "criteria": [
    "nav-hint"
   ],
   "result": "the agent gets the symbols around the hits and the result of the tool stays",
   "risk": "medium",
   "checks": [
    {
     "id": "nav-contract",
     "method": "contract",
     "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test nav_contract",
     "expect": [
      {
       "contains": "test result: ok."
      },
      {
       "contains": "test the_hook_names_the_function_around_a_hit_only_with_a_live_backend_in_auto ... ok"
      },
      {
       "contains": "test a_read_only_herded_job_hears_nothing_of_bee_nav_at_its_start ... ok"
      }
     ],
     "observe": "the hook and the session text run on temporary projects",
     "cost": {
      "secs": 180,
      "starts": [
       "build"
      ]
     },
     "timeout_secs": 900
    },
    {
     "id": "text-rules",
     "method": "contract",
     "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test repository_text_rules",
     "expect": [
      {
       "contains": "test the_committed_hook_manifests_match_the_catalog ... ok"
      }
     ],
     "observe": "the three hook files are byte for byte the render of the catalog in the program; it proves the bytes, not that a host starts the hook",
     "cost": {
      "secs": 60,
      "starts": [
       "build"
      ]
     },
     "timeout_secs": 900
    }
   ]
  },
  {
   "id": "nav-map",
   "line": "bee verify impact",
   "paths": [
    "packages/bee-rs/crates/bee/src/verbs/nav/impact.rs",
    "packages/bee-rs/crates/bee/src/verbs/nav/mod.rs",
    "packages/bee-rs/crates/bee/src/verbs/nav/backend.rs",
    "packages/bee-rs/crates/bee/src/verbs/nav/annotate.rs",
    "packages/bee-rs/crates/bee/src/verbs/nav/references.rs",
    "packages/bee-rs/crates/bee/src/verbs/verify/reference.rs",
    "packages/bee-rs/crates/bee/src/verbs/drivers/verify_brief.rs",
    "packages/bee-rs/crates/bee/tests/nav_map.rs"
   ],
   "criteria": [
    "nav-map"
   ],
   "result": "a changed shared function adds the behavior of its caller and removes no duty",
   "risk": "high",
   "checks": [
    {
     "id": "nav-map",
     "method": "contract",
     "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test nav_map",
     "expect": [
      {
       "contains": "test result: ok."
      }
     ],
     "observe": "the program plans temporary projects with references from a stand-in language server",
     "cost": {
      "secs": 90,
      "starts": [
       "build"
      ]
     },
     "timeout_secs": 900
    }
   ]
  },
  {
   "id": "nav-setup",
   "line": "bash scripts/install.sh",
   "paths": [
    "scripts/code-nav/setup.py"
   ],
   "criteria": [
    "nav-setup"
   ],
   "result": "the install sets up the backend and leaves the mode off",
   "risk": "high",
   "checks": [
    {
     "id": "install-case",
     "method": "command",
     "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash .bee/verify/core/run-core --build --only K5-code-nav --out \"${TMPDIR:-/tmp}/bee-journeys\"",
     "expect": [
      {
       "contains": "run-core: 1 of 1 cases pass"
      }
     ],
     "observe": "the install runs with fake tools and a fake download, so it proves no real backend",
     "cost": {
      "secs": 120,
      "starts": [
       "build"
      ]
     },
     "timeout_secs": 900
    }
   ]
  }
 ]
}
```

## Gotchas

- `nav_rust` and `nav_go` pass when their servers are absent. They prove nothing
  then.
- `nav_contract` and `nav_map` use a stand-in language server. They prove the
  rules of Bee, not the answers of SWELSP.
- No check here observes the pins of the setup: `scripts/code-nav/build.txt`,
  `requirements.txt`, `package.json`, `package-lock.json`, `gopls-modules.txt`
  and `rust-analyzer.txt`. The install case fakes the tools that read them or
  replaces the file. The release manifest check of the onboard page holds their
  bytes and nothing about what a tool does with them.
