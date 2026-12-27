---
type: bee.pattern
title: A wrapper on PATH is not the binary a derivation reads
description: "A test that derives facts from an installed binary's own bytes silently derives nothing when PATH resolves to a wrapper script or a versionless shim"
tags: [failure, tests, environment, path, release]
timestamp: 2026-08-26
bee:
  id: pattern-20260826-a-wrapper-on-path-is-not-the-binary-a-derivation-reads
  lifecycle: active
  areas: [verify-pipeline, rust-runtime]
  sources: ["opencode-250-registry D1 (resolver walks PATH, follows the sh exec wrapper)", "release 2.22.2 run (capture stub 352153e0, 2026-08-26): opencode_plugin_contracts red locally, green in CI", remove-opencode D1]
  polarity: pitfall
  critical: true
  evidence: wired
  evidence_ref: packages/bee-rs/crates/bee/src/doctor.rs (is_appimage_wrapper_script); the doctor test of the wrapper script was removed on 2026-12-25
  signature_kind: unguarded
  unguarded_reason: "the test of a wrapper script in front of the agent program was removed, and no automatic check runs the readiness check of the doctor"
---

# A wrapper on PATH is not the binary a derivation reads

Read when: a test or a check that reads an installed tool is red or finds
nothing, and the tool on PATH can be a wrapper script or a version-manager
shim.

The story below is history: bee no longer supports OpenCode, and its contract
suite and resolver are removed. The lesson holds for any tool. The test that
holds it now is in the removed `doctor` unit tests: `bee doctor` reads a `paseo` wrapper
script on PATH and fails the row with a named remedy. No automatic check holds it since 2026-12-25.

The release test gate went red on this machine while CI stayed green. Two
causes, one shape: `command -v` answered with something that was not the
tool.

- `node` resolved to a version-manager shim with no version set for it —
  the shim exists, executes, and fails, so "node not found on PATH" was
  the honest but confusing symptom.
- `opencode` resolved to a 121-byte bash wrapper that delegates to the
  version manager. The contract test reads the resolved file's own bytes
  to derive the tool registry from its bundled payload — and read the
  wrapper's 121 bytes instead, reporting "the tool-id Set literal was not
  found" as though the tool had changed shape.

The derivation was right to refuse rather than report zero tools. The
fix is on the resolver's side: it must see through wrappers and shims, or
fail with "this is a script, not the binary". The OpenCode resolver did both
(opencode-250-registry D1). A tool whose derivation has no such resolver needs
the real install directory first on PATH.

The same release surfaced a sibling one-line rule for docs: the shipped
command-spelling guard reads fenced lines one at a time, so a
backslash-continued `bee` invocation shows the guard only its first line
and reads as missing its required flags. Until the extractor joins
continuations (filed in the backlog), a fenced bee invocation stays on
one line.

## Resolver walks PATH (history, opencode 2.5.0 fix)

Two shapes fail a resolver that reads the first PATH hit:

- The mise symlink shim. `~/.local/share/mise/shims/opencode` is a symlink
  to the `mise` ELF. Canonicalizing it and reading its bytes reads mise.
  `mise which opencode` exits 1 when opencode is not active in mise, and at
  run time the shim falls through to the next PATH entry. This symlink to
  the manager ELF is the new failure shape; the older one was a bash script
  that delegated to the manager.
- The plain sh exec wrapper. `/usr/bin/opencode` is a `#!/bin/sh` script
  that exports `OPENCODE_DISABLE_AUTOUPDATE=1` and runs
  `exec /usr/lib/opencode/opencode "$@"`. Its own bytes hold no tool
  registry.

The resolver mirrored the run-time order: it walked every executable
`opencode` in PATH order, asks the manager only when the canonical file is a
manager binary, and steps past a manager that cannot name the tool. It
follows a `#!` script whose only command is `exec <absolute path> "$@"`
(plus `export` and `set` lines) to that path. Any other script stays a
named wrapper error. Rejected: asking `mise which` alone, which exits 1 when
opencode is not active in mise. Holds while the wrapper has no `$` or
backquote in its exec path; a shell-computed target still needs a PATH fix.
