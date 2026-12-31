---
type: bee.area
title: "Hook Runtime — the supply-chain hook, OSV check on package installs, fail-open and the persistence audit"
description: "Why `bee hook supply-chain` denies only a pinned package with a MAL- advisory, what it sends to api.osv.dev, why every network failure allows, and why the persistence audit reports a changed git hook, rc file or authorized key without ever denying."
timestamp: 2027-01-01
bee:
  id: hook-runtime-supply-chain-hook
  lifecycle: active
  areas: [hook-runtime]
  required_context: [areas/hook-runtime/overview.md]
  decisions: [talos-guards D5-D11a, talos-guards D15]
  sources: ["talos-guards cells tg-5, tg-6, tg-9, tg-10, tg-11, tg-12, tg-13 (docs/history/talos-guards/delivery.md)"]
  authoritative_for: "hook-runtime: the supply-chain hook and its persistence audit"
  anchors: [packages/bee-rs/crates/bee/src/hooks/supply_chain/mod.rs, packages/bee-rs/crates/bee/src/hooks/supply_chain/parse.rs, packages/bee-rs/crates/bee/src/hooks/supply_chain/osv.rs, packages/bee-rs/crates/bee/src/hooks/supply_chain/persist.rs, packages/bee-rs/crates/bee/src/devtools/hook_manifests.rs, packages/bee-rs/crates/bee/src/hooks/combined.rs]
  verified_at: 2026-12-11
---

# Hook Runtime — the supply-chain hook, OSV check on package installs, fail-open and the persistence audit

Read when: an install command was blocked or waved through by `bee hook supply-chain`, a persistence warning appeared after an install, or you are changing what the hook checks.

The hook reads only the Bash command text. It has two parts: a verdict on the package specs an install names, and an audit of files an install script can plant a foothold in. Both sit on PreToolUse and PostToolUse for Bash.

## The verdict

- It runs in herded workers too, so it is outside the herded short-circuit set. A worker is the actor that runs installs.
- The one deny is a pinned spec with a `MAL-` advisory id. An unpinned spec returns advisories for every version, so a `MAL-` id there is only a warning. A deny on it would block every package that was ever hijacked once.
- Every other advisory id is a warning in `additionalContext`, not a deny.
- A git, URL or local-path spec cannot be checked. It is allowed with a warning.
- A private index sends nothing to OSV: the package names would leave the machine for a registry that does not hold them. Whether `-i` means an index in every manager is a guess; the parser flags it anywhere.
- A bare lockfile restore names no spec and gets no query.

## Fail-open

Every network or cache failure allows with one "verification skipped" warning. The hook never fails closed on the network. A skip is cached for minutes, not a day, so a flaky link is retried soon and an offline user waits once. The one outbound call sends package names and versions to api.osv.dev; `guards.supply_chain` set to `"off"` stops it, and `guards.supply_chain_allow` skips named packages. Find the ttl and the cache key shape in `packages/bee-rs/crates/bee/src/hooks/supply_chain/mod.rs`, the curl time limit in `packages/bee-rs/crates/bee/src/hooks/supply_chain/osv.rs`, and the config keys in `docs/config-reference.md`.

## The persistence audit

The audit is information only and never denies. A git hook, rc line or authorized key that a postinstall script plants is reported on PostToolUse, from a hash snapshot taken at PreToolUse. A bare install is audited too, because postinstall scripts run there. Repo-tracked files are not watched: `git diff` already shows them.

- It needs the hook registered for both events. A PostToolUse with no snapshot says nothing.
- The git hooks directory comes from `--git-common-dir`, because `.git` is a file in a linked worktree.
- Find the watch list in `packages/bee-rs/crates/bee/src/hooks/supply_chain/persist.rs`.

## Registration

The catalog holds it as a command-only group on Bash for PreToolUse and PostToolUse, on both runtimes, with no `.mjs` shim and no entry in the vendored-hook lists. The joined Claude entries that onboarding writes, `bee hook pre-tool` and `bee hook post-tool`, run the guard too. Without this, a Claude session with only those settings installs a package that Codex stops.

Two limits apply:

- The snapshot stays in `.bee/cache` when a different guard refuses the call, because the tool does not run. It also stays when the command fails, because Claude then sends `PostToolUseFailure`. The Codex entry has the same limits. No sweeper removes old snapshots.
- A project with the plugin and the project settings runs the guard two times for one call. The verdict is the same.

Render the manifests with a binary built from the branch: an installed binary older than the catalog change reports them in sync.

Only the Claude and Codex belts run it (D15, decision 32fbf9f8). The Pi extension carries no supply-chain hook: the locked scope named the rendered manifests only, and wiring the Pi belt is separate belt work. This is a Claude-and-Codex-only exception. Rejected: wiring the other belts inside that feature, because that is new belt code outside the locked scope. The parity test that held the exception was removed on 2026-12-25 (remove-old-tests D2). No automatic check fails now when the Pi belt starts to route a tool to the hook, or when the hook stops being a blocking rule on Claude and Codex; none covers what the hook decides for a package.

## Not covered

Version and package age, postinstall and typosquat scans, and a deny for a non-`MAL-` advisory are not built. The conditions to build them are in `docs/history/talos-guards/CONTEXT.md`.
