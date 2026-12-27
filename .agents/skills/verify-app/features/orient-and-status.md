# Orient and status

These are the two "where am I" answers a user asks for. `bee orient` is the
routing answer — phase, gates, blockers, and the next skill to run. `bee status`
is the full store report — onboarding, gates with their approval records, cells,
lanes and debt. `bee version` is the one answer that needs no repo at all.

## Sub-features

- `orient-idle` reports a clean, unstarted repo and names the next skill.
- `orient-active` reflects a started feature, its phase and its gate states.
- `status-full` reports onboarding, drift, gate records and cell counts.
- `version-rootless` answers with no `.bee` store and no repo.

## How to get to it (user POV)

- Run `bee orient --json` at the start of a session.
- Run `bee status --json` for the full picture, or `bee status --brief`.
- Run `bee version`, `bee --version` or `bee -V` anywhere.

## Driving it with control-bee

Preconditions:

- A launched sandbox, `control-bee doctor` fully `ok`.
- No feature started yet (a freshly launched sandbox is in this state).

- **Version needs no repo.** Ask outside any bee store. Run
  `control-bee sh -- <binary> version --json`, using the path from
  `control-bee bin`. Exit code `0`, and the payload is
  `{"version": "<release>", "binary": "<crate>"}` where `version` equals the
  `version` field of `.claude-plugin/plugin.json`.
- **Orient on an idle repo.** Run `control-bee cli -- orient --json`. The payload
  reports `where.phase: "idle"`, `where.feature: null`, every entry of
  `where.gates` `false`, `work.cells` all zero, and
  `next.skill: "bee-hive"`, or `"bee-wayfinding"` when a discovery map has a
  frontier and the pipeline is idle (no handoff, no open/claimed/parked cells,
  and phase is `"idle"` or `"compounding-complete"`).
- **Status on an idle repo.** Run `control-bee cli -- status --json`. It reports
  `onboarding.installed: true`, `onboarding.drift: false`, `phase: "idle"`,
  `feature: null`, and a `gate_records` object whose entries each carry
  `state: "pending"` with `actor: null`.
- **Orient reflects a started feature.** Start one — see
  [feature-gates](./feature-gates.md) — then run
  `control-bee cli -- orient --json` again. `where.feature` is the slug,
  `where.phase` is `"exploring"`, `where.mode` is the mode passed, and
  `next.skill` is `bee-shaping`.
- **Proof.** Run `control-bee snapshot orient`. `state.json` in the snapshot
  carries the same phase, feature and gate values the two verbs reported.
- **Map check.** Run `bash .bee/verify/verify-app/map-check orient-and-status`. It builds
  the program, onboards a new sandbox under `TMPDIR`, drives this page and
  prints each payload. It removes nothing. The block below states what must
  be in that output.

```json bee-map
{
 "paths": ["packages/bee-rs/crates/bee/src/verbs/status_full/**", "packages/bee-rs/crates/bee/src/verbs/status_brief.rs", "packages/bee-rs/crates/bee/src/verbs/config.rs", "packages/bee-rs/crates/bee/src/verbs/feedback.rs", "packages/bee-rs/crates/bee/src/hooks/tools_logger.rs"],
 "behaviors": [
  {
   "id": "orient-idle",
   "line": "bee orient --json",
   "criteria": ["orient-idle"],
   "result": "an unstarted project is reported and the next skill is named",
   "risk": "low",
   "checks": [
    {"id": "lint", "method": "static", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings", "observe": "clippy ends with no warning; it proves the program compiles, not what it does", "cost": {"secs": 20, "starts": ["build"]}, "timeout_secs": 600},
    {"id": "flow", "method": "command", "run": "bash .bee/verify/verify-app/map-check orient-and-status", "expect": [{"contains": "\"skill\": \"bee-hive\""}], "observe": "a sandbox project answers orient, status and version before and after a feature start", "cost": {"secs": 50, "starts": ["build", "install"]}, "timeout_secs": 900}
   ],
   "entry_points": [
    {
     "file": "packages/bee-rs/crates/bee/src/verbs/status_full/orient.rs",
     "symbol": "build_orient"
    }
   ]
  },
  {
   "id": "orient-active",
   "line": "bee orient --json",
   "criteria": ["orient-active"],
   "result": "the started feature and its phase are reported",
   "risk": "low",
   "checks": [
    {"id": "lint", "method": "static", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings", "observe": "clippy ends with no warning; it proves the program compiles, not what it does", "cost": {"secs": 20, "starts": ["build"]}, "timeout_secs": 600},
    {"id": "flow", "method": "command", "run": "bash .bee/verify/verify-app/map-check orient-and-status", "expect": [{"contains": "\"skill\": \"bee-shaping\""}], "observe": "a sandbox project answers orient, status and version before and after a feature start", "cost": {"secs": 50, "starts": ["build", "install"]}, "timeout_secs": 900}
   ],
   "entry_points": [
    {
     "file": "packages/bee-rs/crates/bee/src/verbs/status_full/orient.rs",
     "symbol": "build_orient"
    }
   ]
  },
  {
   "id": "status-full",
   "line": "bee status",
   "criteria": ["status-full"],
   "result": "onboarding and drift are reported",
   "risk": "low",
   "checks": [
    {"id": "lint", "method": "static", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings", "observe": "clippy ends with no warning; it proves the program compiles, not what it does", "cost": {"secs": 20, "starts": ["build"]}, "timeout_secs": 600},
    {"id": "flow", "method": "command", "run": "bash .bee/verify/verify-app/map-check orient-and-status", "expect": [{"contains": "\"installed\": true"}, {"contains": "\"drift\": false"}], "observe": "a sandbox project answers orient, status and version before and after a feature start", "cost": {"secs": 50, "starts": ["build", "install"]}, "timeout_secs": 900}
   ]
  },
  {
   "id": "version-rootless",
   "line": "bee version",
   "criteria": ["version-rootless"],
   "result": "the version is the one of the plugin manifest",
   "risk": "low",
   "paths": ["packages/bee-rs/crates/bee/src/router.rs", "packages/bee-rs/crates/bee/src/version.rs"],
   "checks": [
    {"id": "lint", "method": "static", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings", "observe": "clippy ends with no warning; it proves the program compiles, not what it does", "cost": {"secs": 20, "starts": ["build"]}, "timeout_secs": 600},
    {"id": "flow", "method": "command", "run": "bash .bee/verify/verify-app/map-check orient-and-status", "expect": [{"contains": "version matches the plugin manifest"}], "observe": "a sandbox project answers orient, status and version before and after a feature start", "cost": {"secs": 50, "starts": ["build", "install"]}, "timeout_secs": 900}
   ]
  }
 ]
}
```

## Gotchas

- Both verbs print a `[bee] <verb> Nms` timing line to **stderr** on every call
  (except `orient --class <c>`, which prints no timing line).
  It is not part of the payload. Parse stdout only.
- `bee status --json` is large. Assert on named keys; never diff the whole
  payload between runs, because counts and timestamps move.
- `bee doctor` is a different thing from a health check for this harness, and it
  requires `--runtime`. Use `control-bee doctor` instead.
- `orient` is the session-start ritual, and it runs lease and claim expiry
  sweeps, so it is not a pure read. A recipe that calls it instead of the verb
  under test proves nothing.
- Version numbers come from two places. `version` is the release, read from
  `.claude-plugin/plugin.json`; `binary` is the crate version, pinned at `0.1.0`
  and meaningless. Asserting on `binary` will pass forever.
