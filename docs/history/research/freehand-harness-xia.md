---
artifact_contract: bee-research/v1
topic: freehand-harness-xia
depth: standard
date: 2026-12-08
---

## Bottom Line

- Recommendation (ladder rung): adapt-upstream, for three small ideas only. Freehand's core thesis (no rules, no gates, the model edits its own context) conflicts with bee's purpose, so it is not a port candidate.
- The three ideas:
  1. **A meter every turn.** Today bee shows the context size only after it crosses the mark. Instead, show one short line on every prompt: context size against the mark, and elapsed time.
  2. **Doctrine weight by model tier.** Freehand's own data says rules help weaker models and hold back frontier models. bee dispatches to both, so it can give a frontier-tier worker a thinner brief and keep the full brief for haiku and sonnet.
  3. **An ablation measurement for bee doctrine.** Run the same tasks with the full preamble and with a lean one, and measure score, cost and time, the way Freehand benchmarks itself. This puts numbers behind the token-thrift work instead of byte counts only.
- Why this is the lightest credible path: each idea plugs into a part bee already has (`prompt_context.rs` handoff warning, `bee dispatch prepare` tiers, the seatworks SLP measurement). None needs a new subsystem.
- Why the next-best rung lost: "reuse only" misses idea 2. Today bee decides how much doctrine a worker gets by its role, never by how strong its model is.
- Confidence: 60%. Freehand's benchmark numbers are the authors' claims and were not reproduced here.
- Suggested next step: bee-shaping for idea 3 (the measurement) first, because ideas 1 and 2 should be judged by its numbers.

## Repo Snapshot

- Source: https://github.com/microsoft/FreeHand at `67dfee3a8c7e3b4bb0359d8b9a77fc909db0c3e9` (2026-12-07). The snapshot was read from a tarball in `.bee/tmp/freehand-src`.
- Freehand: Python 3.10+ CLI/TUI/web/desktop. Its `src/freehand/runtime/` is stdlib-only and runs on Python 3.9, so it can be copied into benchmark containers. MIT. Alpha. Paper: arXiv 2612.02442.
- bee: a Rust CLI plus hooks that runs inside a host (Claude Code, Codex, Pi). bee does not own the model request (`docs/knowledge/areas/hook-runtime/token-economy-of-injected-context.md`).

## Question & Assumptions

- Asked: review the features of this harness and find what bee can learn from it.
- Success means: a list of features, each mapped to bee as EXISTS, NEW or CONFLICT, with a recommendation.
- Assumption: bee keeps its gated, verified model. A finding that requires dropping gates is reported as a conflict, not as a recommendation.

## Findings

### Upstream: what Freehand is

The thesis (README "The idea"): give the model a shell, its own memory and a meter, and let it decide everything else. The model-facing surface is small on purpose:

| Part | Freehand | Evidence |
|---|---|---|
| System prompt | 7 lines, descriptive, no rules | `src/freehand/prompt.md` |
| Tools | one `bash`; the model sets `timeout_s` per call (1 to 86400); a long job runs detached with `nohup … &` | `runtime/agent.py:298-321`, `1490-1571` |
| Memory | the model edits `transcript.json` itself; the harness takes up the edit before the next call | `agent.py:1006-1047` |
| Meter | after every turn: `[harness] turn N \| context X / window \| total in (cached) out \| $cost \| min elapsed` | `agent.py:1590-1596` |
| Compaction | off by default; optional, adapted from pi | `docs/config.md:255-275`, `runtime/compaction.py` |
| Stop conditions | `max_turns`, `max_cost_usd`, context full | `agent.py:1688-1700` |

Rules it gives itself (`AGENTS.md`): the model-facing text never changes as a side effect of another task. No plan mode, todo tool, sub-agent tool, automatic compaction or approval prompt.

Results it claims (README "Results", not reproduced here): it beat Codex, Claude Code and Gemini CLI on score and cost across 11 settings with frontier models. With lower-tier models the order reverses: for example, on Terminal-Bench 4 Claude Code with Sonnet 5.5 scored 41.6% against Freehand's 34.9%.

### Upstream: supporting mechanisms

- **Self-repair from API errors** (`agent.py:1718-1780`). If the API rejects an edited transcript, the harness restores `transcript.last_good.json`. A rejected image is stripped, foreign reasoning items are stripped, and unpaired tool calls are repaired. Each repair leaves the model a `[harness]` note.
- **Lossless call trace** (`runtime/calltrace.py`). A content-addressed `blobs.jsonl` plus `requests.jsonl` records every request, response and context edit. It lives outside every directory the model can read, so the model cannot look up what it removed. Any request can be rebuilt byte-for-byte.
- **Undo per turn** (`snapshots.py`). Each turn is committed to a private git repo under `~/.freehand/snapshots/`, which borrows the project's object store through alternates. Nothing is written to the project's own repo. `/undo` refuses when someone else changed the same lines (`SnapshotConflict`).
- **Human-side hooks** (`hooks.py`). They are configured only in `~/.freehand/config.json`, never from a repo. A non-zero exit from `pre_bash` blocks the command and passes its stderr to the model as the reason. Other hooks only observe.
- **Trust boundary** (`docs/security.md:12-14`, `session.py:1052-1075`). A repo's `AGENTS.md` and skills load only in a folder the person has trusted.
- **MCP through bash, not as tools** (`mcp.py:459-464`). The first message lists the servers and the `freehand mcp tools/call` commands that reach them.
- **Progress reminder** (`runtime/progress.py`). Off by default. It fires after 5 silent replies or 60 s, at most 3 times, and re-arms from the last reminder.
- **Session lock** (`agent.py:1573-1588`). An `flock` stops two processes (CLI and web) from corrupting one session. Edits made by another process are taken up between turns (`sync`).
- **Benchmark adapter** (`integrations/harbor.py`, `docs/benchmarks.md`). It pins flat prices and turns off streaming and the prompt cache so runs compare fairly.

### Local: what bee already has

- **Context mark:** `prompt_context.rs:353-378` prints a line only at or past `handoff_context_tokens`. `handoff_door.rs` turns the mark into a handoff door.
- **Per-call context measurement:** `bee report context` (leader-context-thrift D6). Per-turn cost and elapsed time are not shown to the model.
- **Injection budget:** the session preamble stays under 9500 bytes (token-thrift D1), and sections drop in a fixed order.
- **Cross-project guard:** this session hit it while reading Freehand. It serves the same purpose as Freehand's trust boundary.
- **Blocking write-guard hook:** the refusal reason goes back to the model, the same shape as Freehand's `pre_bash`.
- **MCP through a CLI:** the user's `mcp-gateway` skill already reaches MCP upstreams from the terminal instead of as tools.
- **Undo:** bee works in worktrees with a commit per cell, which is coarser than Freehand's per-turn snapshots.
- **Doctrine-cost measurement:** the seatworks SLP measurement (`docs/history/research/seatworks-slp-measurement.md`).

### Dependency matrix

| Freehand component | bee | Label |
|---|---|---|
| Meter every turn (context, cost, time) | NEW in part: bee shows only the mark warning | Local |
| Model edits its own transcript | CONFLICT: bee does not own the host request | Local |
| No rules, no gates, no sub-agents | CONFLICT: bee's purpose is gates and verified dispatch | Local |
| Doctrine weight varies with the model's strength | NEW: dispatch tiers pick a model per role; brief weight does not change with it | Inference |
| Ablation benchmark of the harness itself | NEW in part: SLP measurement exists; no full-versus-lean A/B of the preamble | Local |
| Lossless content-addressed call trace | NEW: the host owns the request; bee can only trace what it injects and prints | Inference |
| Self-repair from API errors | not applicable: the host handles it | Local |
| Undo per turn | EXISTS in coarser form (worktree + commit per cell) | Local |
| Human-only hooks, blocking pre-command | EXISTS (write-guard), but bee's hooks ship from the repo | Local |
| Trust prompt for a repo's AGENTS.md | EXISTS in a different form (cross-project guard) | Local |
| MCP through a CLI | EXISTS (mcp-gateway) | Local |
| Progress reminder | EXISTS at the host level (Claude Code sent one in this very session) | Local |
| Session lock | EXISTS (session bind/attach, claims) | Local |
| Model sets its own timeout | not applicable: the host owns the Bash tool | Local |

### Cross-cutting sweep

Wiring outside the agent loop that was checked: `hooks.attach` sets `pre_bash_hook`/`post_bash_hook` on the agent object (`hooks.py:97-113`). The status line is added in `run_turn` (`agent.py:1834-1835`). `progress.Reminder` is created only when `progress_updates` is true. The trace is written in `sending`/`_outcome`. The context block is sent once, in the first message. Not checked: `desktop/` (Electron shell, no agent code per `AGENTS.md`) and `web/` (UI only).

### Inference

- **Meter every turn.** Freehand's model sees its context size after every turn and manages its own context. bee's leader sees a number only after crossing the mark, which is too late to pace the work (memory rule: hand off past 200k). A short line on every prompt, such as `ctx 85k/120k · 42 min`, costs about 15 tokens and lets the leader plan where to stop cleanly.
- **Doctrine weight by tier.** The reversal Freehand reports for lower-tier models is the strongest evidence in the repo. bee runs haiku and sonnet workers, where rules probably help, and opus and fable leaders, where heavy doctrine may hurt. bee currently sends one doctrine weight to all of them.
- **Measure before cutting.** bee has cut tokens by byte count many times (token-thrift, reread-thrift, leader-context-thrift) without measuring the effect on outcomes. Freehand's method (same tasks, same endpoints, score/cost/time) is the missing half.

## Risks, Unknowns, Follow-Ups

- The benchmark numbers are the authors' claims, from one paper and one team, and were not reproduced here. The benchmarks are single-task with no human in the loop, a setting far from bee's gated, multi-session work.
- bee's gates protect the user, not the model's score. A lean brief that scores higher on Terminal-Bench can still skip a verify step. The ablation must measure gate compliance as well as task score.
- Open question: should the meter line go on every prompt, or only once context passes half the mark? This comes down to token cost against usefulness.
- Open question: is there a public task set comparable to bee's work, or does the measurement have to use replays of bee's own past cells?

## Source Pack

- Local files read: `docs/knowledge/areas/hook-runtime/token-economy-of-injected-context.md`, `packages/bee-rs/crates/bee/src/hooks/prompt_context.rs:353-378`, `packages/bee-rs/crates/bee/src/verbs/handoff_door.rs:15-35`, `.bee/config.json` (`guards.cross_project_allow`).
- Upstream (FreeHand @ 67dfee3a): `README.md`, `AGENTS.md`, `src/freehand/prompt.md`, `src/freehand/runtime/agent.py`, `runtime/progress.py`, `runtime/calltrace.py`, `src/freehand/hooks.py`, `snapshots.py`, `mcp.py`, `session.py:1052-1075`, `docs/security.md`, `docs/config.md`, `docs/benchmarks.md`.
- Docs: none beyond the repo's own docs.
