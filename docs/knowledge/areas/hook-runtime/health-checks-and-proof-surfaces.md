---
type: bee.area
title: Hook Runtime — how the guardrails are inspected and proven
description: "The read-only doctor command's evidence-carrying rows and three-state verdict, the host-topology and deep-inventory checks behind them, and the real-CLI canary and core journeys that prove the guard chain now that the old suites are gone."
timestamp: 2026-07-22
bee:
  id: hook-runtime-health-checks-and-proof-surfaces
  lifecycle: active
  areas: [hook-runtime]
  required_context: [areas/hook-runtime/overview.md]
  decisions: [a83a3613 (shared isolated runner for nested Node entrypoints; real Git/Bash/Codex integration remains external), "codex-runtime-parity D1, D2", "pi-parity-review-fixes D5, D6"]
  sources: ["codex-sandbox-baseline cells codex-sandbox-baseline-2/codex-sandbox-baseline-4 (nested test entrypoints use the shared isolated runner; external integration keeps real status/output grading, 2026-07-16)", "codex-runtime-parity Safety foundation — cells codex-parity-2, 2b, 3, 4 (traces in .bee/cells/), reports in docs/history/codex-runtime-parity/reports/", codex-native-runtime-v2 cnr2-13/cnr2-14 (read-only doctor rows; conformance suite over real binaries with negative-state assertions), gh22-completion g22-3/g22-4/g22-6 (three-state doctor verdict and static attestation; deep skill-inventory audit; scripted real-CLI canary), pre-162-fixes p162-1 (doctor resolves hook handlers at host topology), "docs/specs/hook-runtime.md#E2", "docs/specs/hook-runtime.md#E3", "docs/specs/hook-runtime.md#E9", "docs/specs/hook-runtime.md#E10", "docs/specs/hook-runtime.md#E11", "docs/specs/hook-runtime.md#E12", "docs/specs/hook-runtime.md#E13", "docs/specs/hook-runtime.md#E14", "docs/specs/hook-runtime.md#P1", "docs/specs/hook-runtime.md#P2", "docs/specs/hook-runtime.md#P9"]
  authoritative_for: "hook-runtime: health reporting and the proof surfaces behind the guardrails"
  anchors: [packages/bee-rs/Cargo.toml, packages/bee-rs/crates/bee/src/doctor.rs, .pi/extensions/bee-guard/, .claude-plugin/plugin.json, packages/bee-rs/crates/bee/src/hooks/, packages/bee-rs/crates/bee/src/hooks/session_init.rs, .pi/extensions/bee-guard/events.ts, packages/bee-rs/crates/bee/tests/instruction_laws.rs, packages/bee-rs/crates/bee/src/hooks/model_guard.rs, packages/bee-rs/crates/bee/tests/]
  verified_at: 2026-11-07
  verified_commit: 9861c1b430dc099ce4e0ba481503579ad3a2d738
---

# Hook Runtime — how the guardrails are inspected and proven

A guardrail nobody can inspect is a guardrail nobody should trust. Two audiences
need that inspection and they get different surfaces for it: a human owner runs
a read-only health command whose every row carries its own evidence and whose
verdict distinguishes "mechanically broken" from "structurally unknowable", and
the automated chain drives the real guard and command binaries as subprocesses
against isolated fixtures, asserting that a denied action changed nothing.

## Edge Cases Settled

- Regenerating the RED-baseline evidence report is timestamp-stable in content;
  only noise fields differ.

- Simultaneously requesting the evidence-baseline and catalog-only test modes
  is rejected as contradictory.

- A read-only, fail-closed doctor command reports per-runtime health: every row
  carries value + evidence + ok/warn/unknown/unsupported; capability verdicts
  are version-scoped; the command performs zero writes, including the
  dispatcher's manifest-hash cache (codex-native-runtime-v2, cnr2-13).

- The `binary_freshness` row exists only in a bee SOURCE checkout
  (`packages/bee-rs/Cargo.toml` present) and is absent — never a false
  not_ok — in a host project (doctor-binary-freshness dbf-1, 2026-08-11). It
  reads not_ok when the installed `.bee/bin/bee` reports a different RELEASE
  version than the checkout's own, or when any source input
  (`packages/bee-rs/crates/**/*.rs`, `packages/bee-rs/**/Cargo.toml`, the
  plugin manifest, `packages/bee/prompts/*.md`) is newer by mtime than the
  binary; the detail names the two versions or the offending path plus the
  rebuild remedy. No binary installed reads `unknown`, leaving absence to the
  host-binary rows. This gives the "source that ships without reinstalling the
  binary the hooks call is inert" pattern a machine owner instead of a doc
  line.

- **The version arm compares RELEASE versions, and the manifest that carries
  one is a source input (doctor-freshness-version, cell dfv-1, 2026-08-21).**
  Both halves were blind before it. The comparison read the installed
  binary's package version against the checkout's package version — one
  pinned value that no release ever bumps, read twice, so the two operands
  could not disagree and the row answered ok with authority. The mtime arm
  never watched the plugin manifest, which the build embeds and which a
  release bump is the only thing to touch, so a release could not move either
  operand. A binary a whole release behind its checkout therefore read `ok`
  while the session state reported the drift plainly in the same moment. The
  row now reads the checkout's release version from the plugin manifest and
  compares it against the release version the installed binary reports about
  ITSELF; a binary too old to report one is not_ok rather than ok, since
  predating the check is itself the staleness; a manifest that cannot be read
  is `unknown`, never invented agreement; and the manifest joins the
  freshness inputs so the mtime arm can see a bump the version arm cannot
  probe. Package version and release version stay separate answers — the
  binary reports both, and only the release one is compared.

- **A probe that FAILED is no longer read as agreement (doctor-probe-honesty,
  cell dph-1, 2026-08-25).** The version arm has three outcomes — the binary
  reports a version, reports none, or cannot be run at all — and the third had
  an empty branch. A binary that could not be executed skipped the comparison
  entirely and fell through to the closing row, which announced "installed
  binary matches source (version X)" — a claim about a version nothing had
  read. So the one row whose whole job is to notice a stale installed binary
  reported freshness precisely when it had learned nothing. The failed probe
  now ends in `unknown`, naming the failed probe and the rebuild remedy and
  quoting no version; the mtime arm still runs first and still wins with
  not_ok when it finds a newer input, because real evidence of drift beats an
  honest "I do not know". Proven before and after on one identical tree whose
  installed binary was a text file: `ok` / "matches source (version 9.9.9)"
  became `unknown` / "could not run the installed binary to read its release
  version". This is the THIRD blindness found in this row, and all three had
  the same shape — a path that could not learn the answer reported the
  reassuring one.

- Doctor's overall verdict is THREE-STATE (gh22-completion g22-3, supersedes
  the binary ready/not_ready): `blocked` = a mechanical blocking row is
  not-ok (hooks file missing, baseline drift, handlers unresolvable, skills
  missing/drifted); `degraded` = mechanical green but trust surfaces the
  runtime cannot expose are structurally unknown (the user is pointed at
  /hooks); `ready` = mechanical green plus, on the second runtime, a VALID
  static attestation. Both `bee doctor` and `bee doctor attest` are fully
  implemented in the Rust binary (`packages/bee-rs/crates/bee/src/doctor.rs`).
  `bee doctor attest --runtime codex` records
  {hooks-file sha256, CLI version, repo identity} into gitignored runtime
  state (`.bee/doctor-attest.json`). Validity requires that all three match
  live state (no liveness leg — the runtime exposes no hook-fire event surface,
  and the reason text says so honestly); any drift names its reason
  (hash_changed/version_changed/identity_changed/no_attestation) and the
  verdict falls back to degraded. Doctor attestation provides static
  verification of files and hashes, never live proof of execution. Live proof
  requires the isolated canary suite. Trust wording is probe-version-scoped:
  a CLI version other than the probed one reads `unprobed_version` (re-probe
  suggested), never a blanket "unsupported".

- `bee doctor --runtime pi` returns a fail-closed health report across mechanical
  rows (`hooks_file`, `hook_handler`, `skills_installed`,
  `wiring_matches_binary`, `binary_freshness`, `herding_transport`). Pi has no
  structurally unprovable trust rows; `doctor attest --runtime pi` is refused.
  Module-file equality verifies `.pi/extensions/bee-guard/` (entry `index.ts`) against the
  embedded extension bytes (failing if legacy `.pi/extensions/bee-guard.ts` is present). Binary freshness checks the release version against
  `.claude-plugin/plugin.json` in the source checkout; in a host it reads
  `.bee/onboarding.json` `bee_version` first (null or absent is missing),
  falls back to the plugin manifest, and reports unknown with neither. Every
  host remedy names the bee installer, never cargo (host-packaging-gaps D1).
  Reading the installed binary's version retries a short while when the
  executable is reported busy — a freshly spawned worker may still be loading
  it — so a transient busy file never reads as a stale or missing binary
  (spawn-busy-retry, cell sbr-1, 2026-10-07).
  Herding transport validates configured agent pane transport readiness (tmux
  or direct) — except when every `team.pi` slot is a herding slot whose agent
  is a Pi process: those dispatch with `--no-pane`, so the row is ok with no
  multiplexer (host-packaging-gaps D5). Any required row that is not ok or unknown results in a `blocked`
  verdict (exit 1) (pi-parity-review-fixes D5, D6).

- Doctor resolves hook handlers at HOST topology: each handler filename is
  checked at both `.bee/bin/hooks/` and `packages/bee-rs/crates/bee/src/hooks/` (formerly hooks/) (dual-location, evidence
  names which resolved) — a normal host repo without the dev repo's root
  hooks/ dir is judged correctly (pre-162-fixes p162-1).

- Skill install checks are a DEEP INVENTORY audit (gh22-completion g22-4):
  the render sidecar is `bee-render/2` `{schema, target_runtime,
  skills:[{name, sha256}]}` with per-skill digests over the rendered
  per-runtime bytes, single-sourced beside the renderer; doctor recomputes
  and names missing/stray/drifted skills (blocking); a legacy `bee-render/1`
  sidecar degrades to a non-blocking "inventory unavailable" warn. The marker
  labels a skill source may declare are a strict superset of the runtimes
  this render pipeline actually writes a tree for: the `pi` and `agy` labels
  are grammar-valid — content scoped to them is stripped from the rendered
  plugin trees like any other off-runtime block — even though the pipeline
  emits no plugin tree for them; any label outside that known set is refused
  outright rather than silently defaulted into another runtime's tree
  (opencode-support D1, oc-4).

- A scripted canary drives the REAL second-runtime CLI against a throwaway
  fixture (isolated CODEX_HOME so trust writes never touch the user's real
  config; per-hook trust bypass does NOT bypass per-project trust — both must
  be seeded in the fixture): session-init fires end-to-end, and the installed
  guard chain is proven via synthetic envelopes through the installed hook
  files (spawn deny/allow, state-sync, intake deny). Skip-guarded; nightly /
  manual only, never a push gate (gh22-completion g22-6).

- A scripted conformance suite drove the guard and CLI programs as
  subprocesses against isolated fixtures with negative-state assertions
  (denied action changed nothing). It went with the Node runtime on 2026-08-02;
  the core `K1` cases drive the guards now. Agent-behavior scenarios live in a
  manual checklist with named metrics and are never auto-asserted
  (codex-native-runtime-v2, cnr2-14).

### Runtime rows and the belt contract (piggery-borrow D4 and D7, 2026-10-07)

`bee doctor` prints one advisory row per runtime: claude, codex, pi, agy and paseo (decision `da84d0f0`).
The rows sit in the advisory channel, so they never change the verdict.
Each row says whether the tool is on PATH (located, never run, so a wrapper script never runs) and whether the repo's bee wiring for that runtime is present and current.
Every not-ok row carries a `fix:` line: `bee onboard --apply` for stale or missing wiring, or an install line for a missing tool.
Paseo counts as wired when a `herding.agents` entry has a `paseo` block or `herding.paseo` is set; its fix tells the user to add such an agent, because `bee onboard --apply` never writes paseo config.

The pi belt sends `belt_contract: {belt, version}` in the session-init payload (decision `d79958fd`).
session-init compares it with `doctor::BELT_CONTRACT`; on a mismatch it puts one line at the top of its output naming the side to update, and the belt shows that line to the human (`ctx.ui.notify`).
A payload with no contract is accepted silently.
The pi runtime row carries the same check.
Bump rule: any change to a `bee hook` stdin shape or a belt-visible verdict shape bumps `BELT_CONTRACT_VERSION` in the belt and `BELT_CONTRACT` in the binary.

Pointers: `packages/bee-rs/crates/bee/src/doctor.rs` (`runtime_checks_with_env`, `locate_on_path`, `BELT_CONTRACT`, `belt_contract_check`), `packages/bee-rs/crates/bee/src/hooks/session_init.rs` (`belt_contract_line`), `.pi/extensions/bee-guard/events.ts`.

## Pointers (implementation)

- The freshness row and its two arms are `binary_freshness_row`,
  `read_source_release_version`, `installed_binary_bee_version` and
  `source_inputs` in `packages/bee-rs/crates/bee/src/doctor.rs`; the release
  version the binary reports about itself is `bee_version` in `rs-info`
  (`router.rs`), carrying `crate::version::BEE_VERSION` beside the unchanged
  package `version` field. The regression that a removed unit test pinned is
  `binary_freshness_catches_release_drift_when_package_versions_agree` —
  package versions equal, release versions differing, every mtime older than
  the binary, which is exactly the case the old comparison could not see
  (cell dfv-1). No automatic check compares the two versions now.

- scripts/lib/run-module-worker.mjs (retired with the Node runtime, 2026-08-02) — shared isolated runner for nested test
  entrypoints used by the hook, command, onboarding, and metadata suites.

- `packages/bee-rs/crates/bee/tests/instruction_laws.rs` (formerly scripts/tests/test_portable_paths.mjs) and the removed `hook_contracts.rs` (formerly hooks/test_hook_contracts.mjs) — real
  external integration remains external; assertions grade concrete exit status,
  stdout, and stderr even when the execution environment adds a launch warning. `hook_contracts.rs` was removed on 2026-12-25.

- Suites: the removed `hook_contracts.rs` (formerly hooks/test_hook_contracts.mjs) (modes: default, `--baseline`,
  `--catalog-only`, `--repo-route-only`), the removed `write_guard` unit tests (formerly hooks/test_write_guard.mjs),
  `packages/bee-rs/crates/bee/src/hooks/model_guard.rs` (formerly hooks/test_model_guard.mjs); parity check in the onboarding tests (formerly packages/bee/scripts/test_onboard_bee.mjs).
  These suites were removed on 2026-12-25. Core `K1-write-guard`, `K1-role-guards` and `K5-onboard` cover
  parts of them; no automatic check runs the hook contract modes.

## Open Gaps

- Static attestation and live execution remain separate evidence levels. The
  installed probe requires an explicit direct executable and a private runtime
  home. It isolates process home and user-data locations, replaces inherited
  probe selection, and rejects sensitive aliases before execution. Executable
  helper links to the selected binary remain valid. Positive controls prove
  that fixture processes ran and wrote into the isolated locations.
- Process environment isolation prevents accidental user-setting changes. It
  does not restrict arbitrary executable code at the operating-system level.
  Restoration of prior global-setting changes remains unverified. Temporary
  sign-in cleanup remains blocked by the physical-worktree guard.
- Repair evidence: `docs/history/codex-reliability-closeout/live-canary.json`
  records installed write denial and allowance on Codex 0.154.0. The current isolated probe did not observe native spawn. Earlier raw
  hook records show a native spawn denial and child start/stop events; they
  do not prove successful role-verified native dispatch. `reservation-proof.log` in that directory proves creation
  and truncation refusal through the real command boundary in a fixture.

- Windows CI run 34709805168 failed three activity mailbox tests because the
  test fixture changed the job ID before the ambient cache first read it.
  `HerdedEnv::set` then initialized that cache before it changed the environment.
  A fresh child forced the non-Linux fallback on Linux and checked all three
  mailbox tests plus an inherited-job control. The change affected tests only, and
  those tests and `HerdedEnv` were removed on 2026-12-25.
  `docs/history/codex-reliability-closeout/windows-activity.md` records the
  failing reproduction and repair. `followup-suite.log` in that directory
  records 3,930 passed, zero failed, and 20 ignored across 36 targets. A Windows
  run of the repaired commit is still required.
