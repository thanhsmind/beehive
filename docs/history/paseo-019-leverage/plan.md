---
artifact_contract: bee-plan/v2
mode: small
---

# paseo-019-leverage — plan

## Summary
Close the Paseo 0.19 orchestration-tool gap for herded Claude workers and
record the Paseo 0.19 facts. Decisions: docs/history/paseo-019-leverage/CONTEXT.md (D1-D4).

## Shape
Two independent cells, one slice, disjoint files. p19-1 is code; p19-3 is its
separate tester. p19-2 is docs and needs no tester (doctrine: a docs-only
cell needs no tester; plan check asks for one, deviation named here).
Playbook: skills/bee-planning/playbooks/feature.md.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | Mode A needs both env values | read | packages/bee-rs/crates/bee/src/hooks/worker_guard.rs:30 | let mode_a = !herding_worker.is_empty() && !paseo_agent_id.is_empty(); |
| 2 | Non-Bash tools return before mode A | read | packages/bee-rs/crates/bee/src/hooks/worker_guard.rs:63 | if tool_name != "Bash" { |
| 3 | Mode A denies the paseo CLI | read | packages/bee-rs/crates/bee/src/hooks/worker_guard.rs:131 | if base == "paseo" { |

## Role assignments

```json
{
  "schema_version": "1.0",
  "runtime": "claude",
  "roster_sha256": "d4e696dbde7989d6388dacce3fd7057cb3a6935b46024b79698596a46f6f41d3",
  "stages": [
    {
      "stage": "implementation",
      "classification": "required",
      "role": "code",
      "reason": "p19-1 changes the worker guard in Rust."
    },
    {
      "stage": "test-and-live-proof",
      "classification": "required",
      "role": "test",
      "reason": "p19-1 gets a separate tester worker."
    },
    {
      "stage": "documentation-and-capture",
      "classification": "required",
      "role": "docs",
      "reason": "p19-2 updates the Paseo channel concept."
    },
    {
      "stage": "planning",
      "classification": "not-applicable",
      "role": "plan",
      "reason": "The leader wrote this plan."
    },
    {
      "stage": "deployment",
      "classification": "not-applicable",
      "role": "deploy",
      "reason": "A release is a separate user ask."
    },
    {
      "stage": "read-only-gather",
      "classification": "not-applicable",
      "role": "read",
      "reason": "The leader read the guard and the Paseo 0.19.1 source during the spike."
    },
    {
      "stage": "fact-extraction",
      "classification": "not-applicable",
      "role": "extraction",
      "reason": "Discovery is done."
    },
    {
      "stage": "generation-fallback",
      "classification": "not-applicable",
      "role": "generation",
      "reason": "Every job has a specific role."
    },
    {
      "stage": "independent-review",
      "classification": "not-applicable",
      "role": "review",
      "reason": "Review is user-invoked."
    },
    {
      "stage": "generic-advisor",
      "classification": "not-applicable",
      "role": "advisor",
      "reason": "The hat wave is the plan consult."
    },
    {
      "stage": "supervision",
      "classification": "not-applicable",
      "role": "supervisor",
      "reason": "No unattended loop runs here."
    },
    {
      "stage": "blind-lane-1",
      "classification": "not-applicable",
      "role": "lane-1",
      "reason": "One shape."
    },
    {
      "stage": "blind-lane-2",
      "classification": "not-applicable",
      "role": "lane-2",
      "reason": "One shape."
    },
    {
      "stage": "blind-lane-3",
      "classification": "not-applicable",
      "role": "lane-3",
      "reason": "One shape."
    },
    {
      "stage": "hat-facts-gaps",
      "classification": "not-applicable",
      "role": "hat-facts-gaps",
      "reason": "Small lane: no hat wave."
    },
    {
      "stage": "hat-risks",
      "classification": "not-applicable",
      "role": "hat-risks",
      "reason": "Three seats on standard work."
    },
    {
      "stage": "hat-value",
      "classification": "not-applicable",
      "role": "hat-value",
      "reason": "Three seats on standard work."
    },
    {
      "stage": "hat-alternatives",
      "classification": "not-applicable",
      "role": "hat-alternatives",
      "reason": "Small lane: no hat wave."
    },
    {
      "stage": "hat-user-impact",
      "classification": "not-applicable",
      "role": "hat-user-impact",
      "reason": "Small lane: no hat wave."
    },
    {
      "stage": "design",
      "classification": "not-applicable",
      "role": "design",
      "reason": "No rendered UI changes."
    },
    {
      "stage": "writing",
      "classification": "not-applicable",
      "role": "writer",
      "reason": "Docs cells use the docs role."
    }
  ]
}
```

## Cells — current slice (preview)

```json
[
  {
    "id": "p19-1",
    "feature": "paseo-019-leverage",
    "lane": "small",
    "role": "code",
    "slice": 1,
    "title": "Deny the injected Paseo orchestration tools to a herded Paseo worker",
    "action": "Paseo 0.19 injects an MCP server named paseo into every agent by default, with tools such as create_agent, send_agent_prompt, kill_agent and archive_agent; a Claude worker sees them as mcp__paseo__<tool>. In packages/bee-rs/crates/bee/src/hooks/worker_guard.rs, run() denies the paseo CLI in mode A (BEE_HERDING_WORKER and PASEO_AGENT_ID both set) through evaluate_mode_a, but returns success for any non-Bash tool before mode A runs, so a worker that is not read-only can call mcp__paseo__create_agent. Add a pure function that, in mode A, denies every tool_name that starts with mcp__paseo__ with the mode_a_denial text naming the tool, and call it in run() after the read-only check and before the non-Bash early return. Do not deny other mcp__ tools outside read-only mode. Add table tests in the existing tests module: mcp__paseo__create_agent and mcp__paseo__kill_agent are denied in mode A; mcp__other__x and Read are allowed in mode A; mcp__paseo__create_agent is allowed when not in mode A. Decision: CONTEXT.md D1.",
    "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee worker_guard",
    "judge_obligation_ack": "p19-3 is a separate dispatched tester that drives the real hook binary; it is the independent read",
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/worker_guard.rs"
    ],
    "read_first": [
      "docs/history/paseo-019-leverage/CONTEXT.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "deps": [],
    "decisions": [],
    "must_haves": {
      "why": "A herded worker that starts its own agent through Paseo skips the bee dispatch door, the model choice and the occupancy count.",
      "out_of_scope": [
        "Pi, codex and other non-Claude providers (CONTEXT.md D3)",
        "Changing read-only mode behavior"
      ],
      "truths": [
        "In mode A a tool named mcp__paseo__create_agent exits 2 with the mode A denial",
        "Outside mode A and outside read-only mode the same tool passes",
        "Other mcp__ tools still pass in mode A"
      ],
      "prohibitions": [
        "No code comments"
      ]
    }
  },
  {
    "id": "p19-2",
    "feature": "paseo-019-leverage",
    "lane": "small",
    "role": "docs",
    "slice": 1,
    "title": "Record the Paseo 0.19 facts in the Paseo channel concept",
    "action": "Update docs/knowledge/areas/bee-herding/the-paseo-channel.md in ASD-STE100 English per docs/history/paseo-019-leverage/CONTEXT.md D4. (1) Add a 'Paseo 0.19' subsection after 'Paseo 0.17': agent tools are on by default since 0.19 (daemon.tools.enabled, legacy fallback daemon.mcp.injectIntoAgents, orchestration group on by default); the daemon injects an MCP server named paseo with create_agent, send_agent_prompt, kill_agent, archive_agent and update_agent; worker-guard mode A denies every mcp__paseo__ tool (D1); Pi, codex and other providers stay outside that denial (D3); bee does not use paseo run --output-schema because the CLI refuses it with --no-wait (D2); the live contract test passes 3 of 3 on 0.19.1. (2) Correct the Paseo 0.17 subsection: in 0.19 an agent sender defaults to steer and a person may send queue; bee still pins --behavior interrupt. (3) Add 'paseo-019-leverage D1-D4' to the bee.decisions front matter and docs/history/paseo-019-leverage/CONTEXT.md to sources. Do not rewrite other sections.",
    "verify": ".bee/bin/bee knowledge check",
    "files": [
      "docs/knowledge/areas/bee-herding/the-paseo-channel.md"
    ],
    "read_first": [
      "docs/history/paseo-019-leverage/CONTEXT.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "deps": [],
    "decisions": [],
    "must_haves": {
      "why": "The concept still says a person queue send is refused and says nothing about the injected orchestration tools.",
      "out_of_scope": [
        "Other knowledge concepts"
      ],
      "truths": [
        "The concept names the 0.19 tools default and the mode A mcp__paseo__ denial",
        "The 0.17 subsection no longer claims a person queue send is refused on 0.19"
      ],
      "prohibitions": [
        "No text outside ASD-STE100 style"
      ]
    }
  },
  {
    "id": "p19-3",
    "feature": "paseo-019-leverage",
    "lane": "small",
    "role": "test",
    "slice": 1,
    "title": "Verify the mcp__paseo__ denial end to end through the hook binary",
    "action": "Independent tester for p19-1; share no context with its implementer. Read docs/history/paseo-019-leverage/CONTEXT.md D1 and the p19-1 diff. Build the bee binary and drive `bee hook worker-guard` with a PreToolUse JSON payload on stdin (tool_name mcp__paseo__create_agent) under three env setups: mode A (BEE_HERDING_WORKER=1 and PASEO_AGENT_ID set) must exit 2 with the mode A denial; neither variable set must exit 0; mode A with tool_name mcp__other__x must exit 0. Add these as an integration test in a new file packages/bee-rs/crates/bee/tests/worker_guard_paseo_mcp.rs that runs the built binary, following the pattern of an existing hook test in that directory. Fix nothing in src; report a defect instead.",
    "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test worker_guard_paseo_mcp",
    "files": [
      "packages/bee-rs/crates/bee/tests/worker_guard_paseo_mcp.rs"
    ],
    "read_first": [
      "docs/history/paseo-019-leverage/CONTEXT.md",
      "packages/bee-rs/crates/bee/src/hooks/worker_guard.rs"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "deps": [
      "p19-1"
    ],
    "decisions": [],
    "must_haves": {
      "why": "A code cell never certifies itself; the hook binary path is what a Claude worker hits.",
      "out_of_scope": [
        "Editing worker_guard.rs"
      ],
      "truths": [
        "The new test runs the real bee binary and fails if the denial is removed"
      ],
      "prohibitions": [
        "No code comments"
      ]
    }
  }
]
```
