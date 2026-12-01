---
artifact_contract: bee-plan/v2
mode: small
---

# Plan: owner-rules-enforced

## Summary

Make every rule from beehive's private memory hold in every host, with a
mechanism that acts on the model, not text alone. CONTEXT.md D1-D7 lock the
shape. Three disjoint file sets: the Stop hook claim checks, the write guard
memory check, and the shipped doctrine. Each code cell has its own tester.

architect skipped: the data shapes are two existing hook outputs (Stop block,
write-guard denial) with one new predicate each.
tutorial skipped: no other code calls these hooks.

## Load-bearing claims

Playbook: skills/bee-planning/playbooks/feature.md

| # | Claim | Label | Anchor | Verbatim evidence |
|---|---|---|---|---|
| 1 | Stop advisory output is a systemMessage | read | packages/bee-rs/crates/bee/src/hooks/adapter.rs:375 | jsjson::stringify(&serde_json::json!({ "systemMessage": text })) |
| 2 | citation check is silent with no Sources block | read | packages/bee-rs/crates/bee/src/hooks/session_close/citations.rs:30 | if source_lines.is_empty() { |
| 3 | the existing net passes on a continuation | read | packages/bee-rs/crates/bee/src/hooks/session_close/owner_ask_net.rs:147 | if ctx.payload.get("stop_hook_active") |

## Throughput checkpoint

- Blocking first steps: none; the three slices share no file.
- Independent workstreams: ore-1 (session_close), ore-3 (write_guard), ore-5
  (doctrine docs) run in parallel; ore-2 after ore-1, ore-4 after ore-3.
- Shared mutable state: n/a: no shared target.
- Smallest safe decomposition: one implementer and one tester per code slice.

## Cells, current slice preview

```json
[
  {
    "id": "ore-1",
    "feature": "owner-rules-enforced",
    "title": "Block the Stop turn once on an uncited checked reply",
    "lane": "standard",
    "role": "code",
    "deps": [],
    "decisions": [],
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/session_close/mod.rs",
      "packages/bee-rs/crates/bee/src/hooks/session_close/claims.rs",
      "packages/bee-rs/crates/bee/src/hooks/session_close/citations.rs",
      "packages/bee-rs/crates/bee/src/hooks/session_close/tests.rs"
    ],
    "read_first": [
      "docs/history/owner-rules-enforced/CONTEXT.md",
      "packages/bee-rs/crates/bee/src/hooks/session_close/owner_ask_net.rs",
      "packages/bee-rs/crates/bee/src/hooks/adapter.rs"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Add uncited_checked_reply_warning (CONTEXT D2) beside unverified_agreement_warning; on Stop, when any claim finding exists and stop_hook_active is false and the session is not a herding worker, emit encode_block with the joined findings instead of the systemMessage and skip the turn-end mark; otherwise keep the advisory path (CONTEXT D1)",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- session_close",
    "must_haves": {
      "truths": [
        "a Stop turn with a tool call and a 400+ character reply with no Sources block is blocked once with a reason naming agents-verify-before-agreeing",
        "the same transcript with stop_hook_active true emits a systemMessage, never a block",
        "a reply with matching [n] markers and a Sources block, or an [unverified] marker, is not blocked",
        "an agreement with no citation is blocked once"
      ],
      "artifacts": [
        {
          "path": "packages/bee-rs/crates/bee/src/hooks/session_close/claims.rs",
          "substantive": "uncited_checked_reply_warning"
        }
      ],
      "key_links": [],
      "prohibitions": [
        "no code comments",
        "herding workers are never blocked",
        "the GitHub #18 bypass-net block keeps its precedence"
      ],
      "why": "A Stop systemMessage never reaches the model, so the citation rule leaked in hosts (CONTEXT R1, R2).",
      "out_of_scope": [
        "routed_reply_warnings stay advisory",
        "no config key"
      ]
    },
    "behavior_change": true
  },
  {
    "id": "ore-2",
    "feature": "owner-rules-enforced",
    "title": "Test the one-time Stop block for uncited replies",
    "lane": "standard",
    "role": "test",
    "deps": [
      "ore-1"
    ],
    "decisions": [],
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/session_close/tests.rs"
    ],
    "read_first": [
      "docs/history/owner-rules-enforced/CONTEXT.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Independently verify ore-1 against CONTEXT D1 and D2 and add the missing edge tests: short reply, no tool call, Vietnamese Nguồn heading, Codex response_item transcript, stop_hook_active continuation, herding worker",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- session_close",
    "must_haves": {
      "truths": [
        "every edge named in the action has a test and the filter is green"
      ],
      "artifacts": [
        {
          "path": "packages/bee-rs/crates/bee/src/hooks/session_close/tests.rs",
          "substantive": "uncited reply block tests"
        }
      ],
      "key_links": [],
      "prohibitions": [
        "no change to production code"
      ],
      "why": "The author of a guard cannot certify it; an independent tester covers the edges (CONTEXT D1, D2).",
      "out_of_scope": [
        "production code"
      ]
    },
    "behavior_change": false
  },
  {
    "id": "ore-3",
    "feature": "owner-rules-enforced",
    "title": "Refuse a feedback memory note with no Home line",
    "lane": "standard",
    "role": "code",
    "deps": [],
    "decisions": [],
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/write_guard/main.rs",
      "packages/bee-rs/crates/bee/src/hooks/write_guard/memory_note.rs",
      "packages/bee-rs/crates/bee/src/hooks/write_guard/mod.rs",
      "packages/bee-rs/crates/bee/src/hooks/write_guard/tests.rs"
    ],
    "read_first": [
      "docs/history/owner-rules-enforced/CONTEXT.md",
      "docs/knowledge/areas/hook-runtime/write-guard-request-shapes.md",
      "packages/bee-rs/crates/bee/src/hooks/write_guard/hook_local.rs"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "In the harness memory branch of the write guard, for a Write (content) or Edit (file text with old_string replaced by new_string) whose target sits under <home>/.claude/projects/<dir>/memory/, refuse when the resulting text has a 'type: feedback' line and no line starting 'Home:'; the refusal FIX line names CONTEXT D5's two homes and the Home: line (CONTEXT D6)",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- write_guard",
    "must_haves": {
      "truths": [
        "a Write of a type: feedback memory note with no Home: line is refused with the FIX line",
        "the same note with a Home: line, a type: user note, and MEMORY.md are allowed",
        "an Edit whose result keeps type: feedback and drops Home: is refused"
      ],
      "artifacts": [
        {
          "path": "packages/bee-rs/crates/bee/src/hooks/write_guard/memory_note.rs",
          "substantive": "feedback note predicate"
        }
      ],
      "key_links": [],
      "prohibitions": [
        "no code comments",
        "paths outside the harness memory root are untouched"
      ],
      "why": "Owner feedback lands in private memory in 17 projects and never reaches the framework (CONTEXT R5).",
      "out_of_scope": [
        "memory files of other tools",
        "MEMORY.md index lines"
      ]
    },
    "behavior_change": true
  },
  {
    "id": "ore-4",
    "feature": "owner-rules-enforced",
    "title": "Test the feedback memory refusal",
    "lane": "standard",
    "role": "test",
    "deps": [
      "ore-3"
    ],
    "decisions": [],
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/write_guard/tests.rs"
    ],
    "read_first": [
      "docs/history/owner-rules-enforced/CONTEXT.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Independently verify ore-3 against CONTEXT D6 and add edge tests: MultiEdit, frontmatter type nested under metadata, Home line in body, a memory path in another project folder, a non-memory path under .claude/projects",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- write_guard",
    "must_haves": {
      "truths": [
        "every edge named in the action has a test and the filter is green"
      ],
      "artifacts": [
        {
          "path": "packages/bee-rs/crates/bee/src/hooks/write_guard/tests.rs",
          "substantive": "feedback memory refusal tests"
        }
      ],
      "key_links": [],
      "prohibitions": [
        "no change to production code"
      ],
      "why": "The author of a guard cannot certify it; an independent tester covers the edges (CONTEXT D6).",
      "out_of_scope": [
        "production code"
      ]
    },
    "behavior_change": false
  },
  {
    "id": "ore-5",
    "feature": "owner-rules-enforced",
    "title": "Ship the owner rules in the host doctrine",
    "lane": "small",
    "role": "docs",
    "deps": [],
    "decisions": [],
    "files": [
      "packages/bee/LEADER.md",
      "packages/bee/playbooks/leader-detail.md",
      "packages/bee/AGENTS.block.md",
      "LEADER.md",
      "AGENTS.md",
      "docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md",
      "docs/history/codex-harness-hardening/release-manifest.json"
    ],
    "read_first": [
      "docs/history/owner-rules-enforced/CONTEXT.md",
      "packages/bee/LEADER.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Apply CONTEXT D3, D4, D5, D7: widen agents-verify-before-agreeing to data and name the one-time Stop block; add rule agents-reply-in-owner-language; make agents-feedback-changes-framework hold in every host with the Home: pointer and the write-guard refusal; add Done means done and the rg/fd line to AGENTS.block.md; scope beehive LEADER.md STE to written artifacts; drop beehive AGENTS.md duplicates; sync leader-detail sections and the knowledge concept; then run bee dev regen so .bee/LEADER.md and AGENTS.md match; run the full bee dev regen chain (render-skill-trees, onboard --repo-root . --apply, release-manifest --write) inside this cell",
    "verify": "rg -c agents-reply-in-owner-language packages/bee/LEADER.md .bee/LEADER.md && .bee/bin/bee dev release-manifest --check",
    "must_haves": {
      "truths": [
        "packages/bee/LEADER.md carries D3, D4 and D5 and .bee/LEADER.md matches it after regen",
        "packages/bee/AGENTS.block.md carries Done means done and the search tools line",
        "the onboard filter of cargo test is green"
      ],
      "artifacts": [
        {
          "path": "packages/bee/LEADER.md",
          "substantive": "rule agents-reply-in-owner-language"
        }
      ],
      "key_links": [],
      "prohibitions": [
        "no product code changes",
        "beehive LEADER.md keeps Release, Report back to waggledance and Build notes"
      ]
    },
    "behavior_change": false
  },
  {
    "id": "ore-6",
    "feature": "owner-rules-enforced",
    "title": "Check the shipped doctrine reaches a fresh host",
    "lane": "small",
    "role": "test",
    "deps": [
      "ore-5"
    ],
    "decisions": [],
    "files": [
      "packages/bee/LEADER.md"
    ],
    "read_first": [
      "docs/history/owner-rules-enforced/CONTEXT.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Independently check ore-5 against CONTEXT D3, D4, D5, D7: run the onboard cargo filter, and confirm .bee/LEADER.md and the AGENTS.md bee block render from the shipped sources with every new rule present",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- onboard",
    "must_haves": {
      "truths": [
        "the onboard filter is green and the rendered doctrine carries D3, D4, D5 and D7"
      ],
      "artifacts": [
        {
          "path": "packages/bee/LEADER.md",
          "substantive": "rule agents-reply-in-owner-language"
        }
      ],
      "key_links": [],
      "prohibitions": [
        "no edits to the doctrine; report gaps instead"
      ]
    },
    "behavior_change": false,
    "regen_obligation_ack": "test cell edits no file under packages/bee; ore-5 owns the regen"
  }
]
```

## Role assignments

```json
{
  "schema_version": "1.0",
  "runtime": "claude",
  "roster_sha256": "d4e696dbde7989d6388dacce3fd7057cb3a6935b46024b79698596a46f6f41d3",
  "stages": [
    {"stage":"deployment","classification":"not-applicable","role":"deploy","reason":"Release is a separate lane after merge."},
    {"stage":"planning","classification":"not-applicable","role":"plan","reason":"This page is the plan; CONTEXT.md locks D1-D7."},
    {"stage":"implementation","classification":"required","role":"code","reason":"ore-1 and ore-3 change the Stop hook and the write guard."},
    {"stage":"test-and-live-proof","classification":"required","role":"test","reason":"ore-2 and ore-4 verify the code cells independently."},
    {"stage":"documentation-and-capture","classification":"required","role":"docs","reason":"ore-5 ships the doctrine text."},
    {"stage":"read-only-gather","classification":"not-applicable","role":"read","reason":"The leader read the hook code for CONTEXT.md."},
    {"stage":"fact-extraction","classification":"not-applicable","role":"extraction","reason":"No narrow lookup is open."},
    {"stage":"generation-fallback","classification":"not-applicable","role":"generation","reason":"Every job has a specific role."},
    {"stage":"independent-review","classification":"not-applicable","role":"review","reason":"Independent review stays user-invoked."},
    {"stage":"generic-advisor","classification":"not-applicable","role":"advisor","reason":"Small lane, no hard gate."},
    {"stage":"supervision","classification":"not-applicable","role":"supervisor","reason":"No unattended loop."},
    {"stage":"blind-lane-1","classification":"not-applicable","role":"lane-1","reason":"One shape per slice; no competing designs."},
    {"stage":"blind-lane-2","classification":"not-applicable","role":"lane-2","reason":"No competing designs."},
    {"stage":"blind-lane-3","classification":"not-applicable","role":"lane-3","reason":"No competing designs."},
    {"stage":"design-ui","classification":"not-applicable","role":"design","reason":"No rendered UI."},
    {"stage":"hat-facts-gaps","classification":"not-applicable","role":"hat-facts-gaps","reason":"Small lane: no hat wave."},
    {"stage":"hat-risks","classification":"not-applicable","role":"hat-risks","reason":"Small lane: no hat wave."},
    {"stage":"hat-value","classification":"not-applicable","role":"hat-value","reason":"Small lane: no hat wave."},
    {"stage":"hat-alternatives","classification":"not-applicable","role":"hat-alternatives","reason":"Small lane: no hat wave."},
    {"stage":"hat-user-impact","classification":"not-applicable","role":"hat-user-impact","reason":"Small lane: no hat wave."},
    {"stage":"writing","classification":"not-applicable","role":"writer","reason":"ore-5 is the docs role's job."}
  ]
}
```

## Proof

- ore-1, ore-3: their cargo filters green; ore-2, ore-4: the same filters with
  the new edge tests.
- `bee test` once in the worktree before merge.
- Live: run the built `bee hook` Stop path on a recorded transcript with an
  uncited checked reply and see `"decision":"block"`.
