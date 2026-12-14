---
artifact_contract: bee-plan/v2
mode: standard
---

# Plan: Xia temp clone route for every bee host

## Summary

The guard already allows a temp clone in every host that runs the new binary. This plan makes the skill, the shared playbook and the refusal text teach that route.

Mode: `standard` — 1 risk flag: audit-security (guard text).
Why this is the least workflow that protects the work: two doc edits and one sentence of guard text, each with its check.

## Requirements (from CONTEXT.md)

- D1: port-protocol step 2 clones into `mktemp -d`.
- D2: the shared playbook names the temp route first.
- D3: the refusal names the temp route, per contract dd5fe2a7.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The refusal text is built in one function | read | packages/bee-rs/crates/bee/src/hooks/write_guard/cross_project.rs:250 | `fn refusal(raw: &str, other: &Path) -> String {` |
| 2 | The shared playbook asks for a hand edit | read | packages/bee/playbooks/cross-project.md:26 | `guards.cross_project_allow` |

## Discovery

The leader read the refusal function, the playbook and port-protocol step 2 directly.

## Approach

Three cells: docs (xtr-1), code (xtr-2), tester (xtr-3). Decision ef615872.

Rejected: a memory note (the owner wants it in every project); release now (the owner decides).

## Risk map

- A test pins the old refusal sentence and goes red — LOW — Lands in: xtr-2 — proof: cross_project tests and hook_contracts.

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
      "reason": "xtc-1 writes the guard predicate, its tests and the knowledge bullet."
    },
    {
      "stage": "test-and-live-proof",
      "classification": "required",
      "role": "test",
      "reason": "A separate tester verifies xtc-1 and adds tests the implementer missed."
    },
    {
      "stage": "documentation-and-capture",
      "classification": "required",
      "role": "docs",
      "reason": "xtr-1 edits the skill reference and the shared playbook."
    },
    {
      "stage": "writing",
      "classification": "not-applicable",
      "role": "writer",
      "reason": "No delivery consolidation beyond the cell."
    },
    {
      "stage": "deployment",
      "classification": "not-applicable",
      "role": "deploy",
      "reason": "Release runs on the owner's word."
    },
    {
      "stage": "planning",
      "classification": "not-applicable",
      "role": "plan",
      "reason": "The leader wrote this plan."
    },
    {
      "stage": "read-only-gather",
      "classification": "not-applicable",
      "role": "read",
      "reason": "The leader read the guard directly; one file."
    },
    {
      "stage": "fact-extraction",
      "classification": "not-applicable",
      "role": "extraction",
      "reason": "No lookup left."
    },
    {
      "stage": "generation-fallback",
      "classification": "not-applicable",
      "role": "generation",
      "reason": "Every job has a role."
    },
    {
      "stage": "independent-review",
      "classification": "not-applicable",
      "role": "review",
      "reason": "Independent review stays user-invoked."
    },
    {
      "stage": "generic-advisor",
      "classification": "not-applicable",
      "role": "advisor",
      "reason": "One predicate, no hard-gate flag."
    },
    {
      "stage": "supervision",
      "classification": "not-applicable",
      "role": "supervisor",
      "reason": "No unattended loop."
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
      "stage": "design-ui",
      "classification": "not-applicable",
      "role": "design",
      "reason": "No rendered UI."
    },
    {
      "stage": "hat-facts-gaps",
      "classification": "not-applicable",
      "role": "hat-facts-gaps",
      "reason": "Inline plan check below."
    },
    {
      "stage": "hat-risks",
      "classification": "not-applicable",
      "role": "hat-risks",
      "reason": "Not high-risk."
    },
    {
      "stage": "hat-value",
      "classification": "not-applicable",
      "role": "hat-value",
      "reason": "Not high-risk."
    },
    {
      "stage": "hat-alternatives",
      "classification": "not-applicable",
      "role": "hat-alternatives",
      "reason": "Inline SMALLER PATH check below."
    },
    {
      "stage": "hat-user-impact",
      "classification": "not-applicable",
      "role": "hat-user-impact",
      "reason": "Inline plan check."
    }
  ]
}
```

## Shape

One slice. architect skipped: text only. tutorial skipped: no API. statechart skipped: no flow.

SMALLER PATH: a skill edit only would leave the refusal teaching the hand edit. PASS.

## Cells — current slice (preview)

| id | title | files | deps | you see | proof |
|---|---|---|---|---|---|
| xtr-1 | Teach the temp clone route in the xia skill and the shared cross-project playbook | port-protocol.md, cross-project.md | — | the skill says mktemp -d | `bee dev release-manifest --check` |
| xtr-2 | Name the temp clone route in the cross-project guard refusal | cross_project.rs, tests.rs | — | refusal names mktemp -d | `cargo test … -- cross_project` |
| xtr-3 | Verify the new refusal sentence independently | tests.rs | xtr-1, xtr-2 | test pins the text | `cargo test … -- cross_project` |

```json
[
  {
    "id": "xtr-1",
    "feature": "xia-temp-rollout",
    "lane": "standard",
    "role": "docs",
    "deps": [],
    "title": "Teach the temp clone route in the xia skill and the shared cross-project playbook",
    "goal": "Bee-researching port-protocol and the shared cross-project playbook tell every host to clone an external repo into a fresh mktemp -d dir and read it there, per CONTEXT D1-D2.",
    "action": "Edit skills/bee-researching/references/port-protocol.md step 2 Source recon per D1 (STE English, short). Edit packages/bee/playbooks/cross-project.md research sentence per D2. Then run .bee/bin/bee dev regen, commit the regenerated tracked outputs that belong to these two sources (plugin skill trees, .bee/playbooks/cross-project.md, manifests), and restore .claude/skills with git restore plus git clean -fd .claude/skills before the commit. No code comments.",
    "verify": ".bee/bin/bee dev release-manifest --check && .bee/bin/bee onboard --repo-root . --json",
    "files": [
      "skills/bee-researching/references/port-protocol.md",
      "packages/bee/playbooks/cross-project.md",
      ".bee/playbooks/cross-project.md",
      ".claude-plugin/skills/bee-researching/references/port-protocol.md",
      ".codex-plugin/skills/bee-researching/references/port-protocol.md",
      "docs/history/codex-harness-hardening/release-manifest.json",
      ".bee/onboarding.json"
    ],
    "affects_skills": [
      "skills/bee-researching/SKILL.md"
    ],
    "affects_specs": [],
    "decisions": [
      "ef615872-9c64-4d8a-8495-39eb2dfa32b4",
      "dd5fe2a7-4694-4f37-bbf5-ff98ade1eb9d",
      "03c0d662-47d5-4322-8f08-423f3155e7c5",
      "118414b3-89c0-499e-a23a-a827f03d74bb"
    ],
    "read_first": [
      "docs/history/xia-temp-rollout/CONTEXT.md"
    ],
    "must_haves": {
      "truths": [
        "port-protocol.md step 2 names mktemp -d and forbids a clone under the project or .bee/tmp",
        "cross-project.md names the temp clone route before cross_project_allow",
        "bee dev release-manifest --check is green"
      ],
      "why": "Owner wants the xia route to work in every project that deploys bee.",
      "out_of_scope": [
        "Guard code",
        "Release"
      ]
    }
  },
  {
    "id": "xtr-2",
    "feature": "xia-temp-rollout",
    "lane": "standard",
    "role": "code",
    "deps": [],
    "title": "Name the temp clone route in the cross-project guard refusal",
    "goal": "The refusal research sentence follows contract dd5fe2a7.",
    "action": "In packages/bee-rs/crates/bee/src/hooks/write_guard/cross_project.rs fn refusal, replace the last sentence with: 'To research an external repo, clone it into a fresh dir from mktemp -d and read it there; only a repo that must be read in place needs the user to add its path to guards.cross_project_allow in .bee/config.json.' Keep everything before it. Update the pinned text in packages/bee-rs/crates/bee/src/hooks/write_guard/tests.rs (near line 8087) and any other test that pins the old sentence (rg the crate, tests/ included). Update the refusal text in docs/knowledge/areas/hook-runtime/write-guard-request-shapes.md if it quotes it. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- cross_project",
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/write_guard/cross_project.rs",
      "packages/bee-rs/crates/bee/src/hooks/write_guard/tests.rs",
      "docs/knowledge/areas/hook-runtime/write-guard-request-shapes.md"
    ],
    "affects_skills": [],
    "affects_specs": [
      "docs/knowledge/areas/hook-runtime/write-guard-request-shapes.md"
    ],
    "decisions": [
      "ef615872-9c64-4d8a-8495-39eb2dfa32b4",
      "dd5fe2a7-4694-4f37-bbf5-ff98ade1eb9d",
      "03c0d662-47d5-4322-8f08-423f3155e7c5",
      "118414b3-89c0-499e-a23a-a827f03d74bb"
    ],
    "read_first": [
      "docs/history/xia-temp-rollout/CONTEXT.md"
    ],
    "must_haves": {
      "truths": [
        "The refusal names mktemp -d before cross_project_allow",
        "The refusal still starts with bee cross-project guard: and names the waggledance remedy",
        "cross_project tests green"
      ],
      "why": "The refusal is where an agent in any host learns the route.",
      "out_of_scope": [
        "The exemption predicate",
        "Release"
      ]
    }
  },
  {
    "id": "xtr-3",
    "feature": "xia-temp-rollout",
    "lane": "standard",
    "role": "test",
    "deps": [
      "xtr-1",
      "xtr-2"
    ],
    "title": "Verify the new refusal sentence independently",
    "goal": "A tester that did not write xtr-2 proves contract dd5fe2a7 holds.",
    "action": "Read the xtr-2 diff and contract dd5fe2a7. Run the cell verify and cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test hook_contracts -- cross_project. Add a test in packages/bee-rs/crates/bee/src/hooks/write_guard/tests.rs if no test checks that the refusal names mktemp -d. Fix nothing in cross_project.rs. No code comments. Also read the xtr-1 diff and check that port-protocol.md step 2 names mktemp -d and that cross-project.md names the temp route before cross_project_allow; report a gap as BLOCKED.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- cross_project",
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/write_guard/tests.rs"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "decisions": [
      "ef615872-9c64-4d8a-8495-39eb2dfa32b4",
      "dd5fe2a7-4694-4f37-bbf5-ff98ade1eb9d",
      "03c0d662-47d5-4322-8f08-423f3155e7c5",
      "118414b3-89c0-499e-a23a-a827f03d74bb"
    ],
    "read_first": [
      "docs/history/xia-temp-rollout/CONTEXT.md"
    ],
    "must_haves": {
      "truths": [
        "A test pins mktemp -d in the refusal",
        "hook_contracts cross_project tests pass"
      ],
      "why": "A code cell never certifies itself.",
      "out_of_scope": [
        "Changing cross_project.rs"
      ]
    }
  }
]
```

## Test matrix

- Happy: refusal names `mktemp -d`. Pass when the test sees it.
- Edge: refusal still has the prefix and waggledance remedy. Pass when existing tests stay green.

Amendment (plan_rev 1): xtr-1 verify adds the onboard check its regen obligation requires.

## Open Questions

(none)

## Out of scope

- Release: runs on the owner's word through scripts/release.sh.
