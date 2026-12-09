# opencode-250-registry — brief

Lane: standard. Class: bugfix. Source: waggledance spec-drop
sup-20261209-8aa6:r3. The fix unblocks the release the owner asked for on
2026-12-09.

## Asked

`cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test
opencode_plugin_contracts` is red on main (a0234a916). The test
`every_registered_write_or_read_capable_opencode_tool_is_mapped_or_named_as_a_gap`
fails. Make it pass with this machine's PATH unchanged, keep the older 2.x
shape working, and close any guard gap that opencode 2.5.0 adds.

## Found

Repro 1, PATH unchanged: the test fails with "none of the known opencode
tool-id Set literals was found".

- `command -v opencode` gives `~/.local/share/mise/shims/opencode`. That
  file is a symlink to `/usr/bin/mise`, an ELF binary. `resolve_opencode_binary`
  canonicalizes the symlink, sees an ELF file, and reads the bytes of mise.
- `mise which opencode` exits 1: opencode is not active in mise here. At run
  time the shim falls through to the next PATH entry, `/usr/bin/opencode`.
- `/usr/bin/opencode` is a `#!/bin/sh` script: `export
  OPENCODE_DISABLE_AUTOUPDATE=1` and `exec /usr/lib/opencode/opencode "$@"`.
  `/usr/lib/opencode/opencode --version` prints `opencode v2.5.0`.

Repro 2, `PATH=/usr/lib/opencode:$PATH`: the 2.x Set literal is found. The
test fails at the anchor `name:"schedule_create"`.

Static read of the 2.5.0 binary:

- `schedule_create` is gone. A migration drops the `schedule` indexes, and an
  `automation` namespace replaces the tool. Its tools are `create`, `list`,
  `pause`, `resume` and `delete`.
- `automation.create` takes `action`: `{type:"prompt"}`, `{type:"code",
  code}` (Code Mode) or `{type:"shell", command}` (a fixed shell command).
  The shell action is a write-capable path with no guard mapping.
- A namespaced tool is stored under the key `<namespace>_<name>`, with each
  `.` in the namespace replaced by `_` (`function vR` and `_x`:
  `n.get(l.replaceAll(".","_"))`). The `execute.before` hook gets that key
  as `tool`. The literal `"opencode_list_mcp_events"` is in the binary. The
  hook also gets `codemode:true` for a call from a Code Mode script. These
  ids come from a static read, not a live probe.
- New tools in 2.5.0 that touch files or run commands:
  `opencode_artifact_create`, `opencode_artifact_update`,
  `opencode_artifact_delete`, `opencode_worktree_create`,
  `opencode_worktree_remove`, `machine_copy`, `machine_move`, `cd`,
  `browser_files_upload`, `browser_files_drop`, `browser_files_get`, and the
  TUI client tool `write_terminal`.
- New tools with no file path and no shell: `opencode_artifact_read`,
  `opencode_worktree_list`, `opencode_models`, the `opencode_session_*`
  tools, `automation_list`, `automation_pause`, `automation_resume`,
  `automation_delete`, `machine_list`, `machine_forward`,
  `machine_unforward`, the watch tools, and the other `browser_*` page
  tools.

## Decisions

- D1: `resolve_opencode_binary` walks every `opencode` entry on PATH in
  order. A candidate whose canonical file is a version-manager binary asks
  that manager. When the manager cannot name the tool, the walk goes on to
  the next PATH entry, as the shim does at run time. A `#!` script whose only
  command is `exec <absolute path> "$@"` (with optional `export NAME=value`
  and `set` lines) is followed to that path. Any other script is still a
  wrapper with a named error.
- D2: The registry derivation picks a shape by its Set literal and an
  optional marker anchor. The opencode 2.5.0 shape has the marker
  `description:"Create an automation that runs a prompt`. The older 2.x
  shape (2.2.5, with `schedule_create`) stays as it is.
- D3: The belt maps `automation_create` to write-guard `Bash` when
  `action.type` is `"shell"`, with `tool_input.command` set to
  `action.command`. Any other action maps to nothing.
- D4: Every other new write-capable 2.5.0 tool is a NAMED GAP on its own line
  in `docs/history/opencode-support/discovery.md`. The new tools with no file
  path and no shell are NAMED EXCLUSIONs.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/patterns/20260826-a-wrapper-on-path-is-not-the-binary-a-derivation-reads.md | pattern | the wrapper failure this fix closes |
| docs/knowledge/areas/hook-runtime/catalog-projections-and-activation.md | suspect | the opencode belt and its tool map |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/tests/opencode_plugin_contracts.rs` | the resolver, the registry shapes and the gap gate |
| `.opencode/plugins/bee-guard.ts` | `mapToolCall` and the 2.x `setup` hook |
| `docs/history/opencode-support/discovery.md` | the named gap lines the gate reads |

## Proof

The repro command, red on main, green after the fix with PATH unchanged:
`CARGO_TARGET_DIR=$HOME/.cache/cargo-target-oc250 cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test opencode_plugin_contracts`.
Then `bee test` once in the worktree before merge.
