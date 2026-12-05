# Paseo 0.19 leverage — Context

**Feature slug:** paseo-019-leverage
**Date:** 2026-12-05
**Shaping session:** complete (gate bypass full; the owner asked which Paseo 0.19 features help beehive, then said "Làm")
**Scope:** Small
**Domain types:** CALL

## Feature Boundary

Paseo CLI and daemon 0.19.1 run on this machine. The live contract test
`paseo_live_contract` passes 3 of 3 on 0.19.1. Most 0.18 and 0.19 gains
need no bee change: a faster CLI start, a host-side queue that survives a
daemon restart, and fixes to `paseo permit ls` and `paseo agent logs`.

This feature closes one new risk and corrects the knowledge drift.

Evidence (Paseo 0.19.1, 2026-12-05):

- Paseo 0.19 turns agent tools on by default. The daemon resolves
  `daemon.tools.enabled` and, when that key is absent, falls back to the
  legacy `daemon.mcp.injectIntoAgents` key. The default tool groups put
  `orchestration` on (`@getpaseo/protocol/dist/tool-groups.js`).
- The daemon injects an MCP server named `paseo` into each agent
  (`runtime-mcp-config.js`, `PASEO_MCP_SERVER_NAME = "paseo"`). Its tools
  include `create_agent`, `send_agent_prompt`, `kill_agent`,
  `archive_agent` and `update_agent` (`agent/tools/paseo-tools.js`). A
  Claude agent sees them as `mcp__paseo__<tool>`.
- The Claude, codex, Pi, opencode, omp and ACP providers all receive
  injected MCP servers.
- `bee` worker-guard mode A already denies the `paseo` CLI in a Paseo
  worker shell (`hooks/worker_guard.rs`, `evaluate_mode_a`). A Paseo
  worker that is not read-only can still call `mcp__paseo__create_agent`.
  That call starts an agent outside the `bee dispatch prepare` door.
- On this machine `daemon.mcp.injectIntoAgents` is `false`, so the tools
  are off here. A fresh 0.19 install has them on.
- `paseo run --output-schema` refuses `--no-wait`: "--output-schema
  cannot be used with --no-wait". bee starts every worker with `--no-wait`.
- `paseo send --help` (0.19.1): an agent sender defaults to `steer`, and a
  person may now send `queue`. bee pins `--behavior interrupt` on every
  plain send (paseo-017-compat D1), so bee behavior does not change.

## Locked Decisions

| ID | Decision | Rationale (only if it changes implementation) |
|----|----------|-----------------------------------------------|
| D1 | In mode A (a herded worker inside Paseo: `BEE_HERDING_WORKER` and `PASEO_AGENT_ID` set), `bee hook worker-guard` denies every tool whose name starts with `mcp__paseo__`, with the mode A denial text. | Parity with the mode A `paseo` CLI denial; the MCP door is the same capability. The Claude PreToolUse group already routes `mcp__.*` to worker-guard. |
| D2 | bee does not adopt `paseo run --output-schema`. | The CLI refuses it with `--no-wait`; the mailbox `result-N.json` contract stays. |
| D3 | The Pi, codex and other non-Claude Paseo workers stay outside D1 in this feature. A proposed PBI records the gap. | Their MCP tool names reach no bee guard today; the Pi belt names are not known. |
| D4 | `the-paseo-channel.md` records the Paseo 0.19 facts: the tools default, D1, D2, D3, and the 0.19 `paseo send` defaults. | The concept says the daemon refuses a person `queue` send, which 0.19 no longer does. |

## Read set

| Kind | Path |
|------|------|
| Knowledge | docs/knowledge/areas/bee-herding/the-paseo-channel.md |
| Code | packages/bee-rs/crates/bee/src/hooks/worker_guard.rs |
