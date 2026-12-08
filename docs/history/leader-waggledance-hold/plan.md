# leader-waggledance-hold — plan

Source: CONTEXT.md in this folder. Playbook: skills/bee-planning/playbooks/docs.md.

## Summary

Ship decision 33348f86 as leader doctrine: one marked rule in
`packages/bee/LEADER.md`, its regen, and its rule-index row.

## Shape (docs lane, 2 cells, 2 waves)

- **lwh-1 — ship the rule.** Add the marked block, run `bee dev regen`, add the
  index row.
- **lwh-2 — check it.** A read-only tester runs the parity tests and reads the
  rendered copy.

## Cells — current slice (preview)

```json
[
  {
    "id": "lwh-1",
    "feature": "leader-waggledance-hold",
    "title": "Ship the waggledance hold rule in the leader doctrine",
    "lane": "small",
    "role": "docs",
    "deps": [],
    "decisions": ["00aeed82-3399-4952-9d80-6a89c4ccbebd", "33348f86-c3ca-4fb1-869d-46da8dfd1c6d"],
    "files": [
      "packages/bee/LEADER.md",
      ".bee/LEADER.md",
      ".bee/onboarding.json",
      "docs/history/codex-harness-hardening/release-manifest.json",
      "docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md"
    ],
    "read_first": ["docs/history/leader-waggledance-hold/CONTEXT.md"],
    "affects_skills": [],
    "affects_specs": ["docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md"],
    "action": "In packages/bee/LEADER.md § Communication, right after the paragraph that ends 'Never leave a question pending without its mark.', add the block from CONTEXT.md D1-D3 between <!-- rule: agents-hold-handed-out-work --> and <!-- /rule -->. Run bee dev regen, then restore .claude/skills (git restore + git clean -fd .claude/skills). Add the rule-homes row in the doctrine-layer concept with a spoken line and an empty applied_at. Write no code comments.",
    "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test rule_index_parity --test pointer_integrity --test verb_doctrine_home && .bee/bin/bee knowledge index --check && .bee/bin/bee dev release-manifest --check && .bee/bin/bee onboard --repo-root . --json",
    "must_haves": {
      "truths": [
        "packages/bee/LEADER.md and .bee/LEADER.md carry the agents-hold-handed-out-work rule block",
        "the rule-homes index carries an agents-hold-handed-out-work row with a spoken line"
      ],
      "artifacts": [],
      "key_links": [],
      "prohibitions": ["No edit under packages/bee-rs/crates"]
    }
  },
  {
    "id": "lwh-2",
    "feature": "leader-waggledance-hold",
    "title": "Check the hold rule against its contract",
    "lane": "small",
    "role": "test",
    "deps": ["lwh-1"],
    "decisions": ["00aeed82-3399-4952-9d80-6a89c4ccbebd"],
    "files": ["packages/bee/LEADER.md", ".bee/LEADER.md"],
    "regen_obligation_ack": "read-only checker cell; lwh-1 runs the regen",
    "read_first": ["docs/history/leader-waggledance-hold/CONTEXT.md"],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Read-only: check the rule text against the contract decision, check .bee/LEADER.md matches packages/bee/LEADER.md, check the commands named exist (waggledance hold --help, waggledance mail send --help), run the verify.",
    "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test rule_index_parity --test pointer_integrity --test verb_doctrine_home && .bee/bin/bee knowledge index --check && .bee/bin/bee dev release-manifest --check",
    "must_haves": {
      "truths": ["the shipped rule says what the contract decision says"],
      "artifacts": [],
      "key_links": [],
      "prohibitions": ["No edits"]
    }
  }
]
```

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The human-wait paragraph is the anchor point | read | packages/bee/LEADER.md:285 | `mark.` |
| 2 | The decision exists | read | docs/decisions/index.md:2751 | `33348f86 · 2026-12-01 · A leader that ends a turn while work it handed out still runs first runs waggledance hold` |
| 3 | The index section heading | read | packages/bee-rs/crates/bee/tests/rule_index_parity.rs:52 | `const HEADING: &str = "## AGENTS.md rule homes";` |
| 4 | The CLI verb exists | ran | waggledance hold --help | `Tell waggledance this leader is waiting on handed-out work, or release the wait.` |

## Verify

The cell verify above.
