---
artifact_contract: bee-plan/v2
mode: standard
---

# unhobble-harness — plan

Playbook: `skills/bee-planning/playbooks/feature.md`, situation `skills/bee-planning/playbooks/feature/feature.md`.

## Summary

A dispatched worker now sees how much time it has before bee stops it.
Two passages that told agents to re-run proof after advice are gone. Kept
worker rules now say why they exist. The skill-writing guide stops
teaching capital-letter emphasis. A new test keeps those patterns out of
bee's agent text.

Mode: `standard` — 0 risk flags: none
Why this is the least workflow that protects the work: one small Rust change with its own tester, one docs edit, and one ratchet test; no gate, guard or state format changes.

## Requirements (from CONTEXT.md)

- D1: the worker brief shows the ceiling and idle timeout; limits stay backstops.
- D2: remove the two re-run rituals.
- D3: kept worker rules state when and why.
- D4: the authoring template stops teaching boosters.
- D5: a ratchet test over shipped agent text.
- D6: delete the wrong statusline comment.
- D7: owner rules do not change here.

## Load-bearing claims

Labels: read (file read this session) or ran (command run). Every row matches its anchor.

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The run kills the worker at the ceiling | read | packages/bee-rs/crates/bee/src/herding/run.rs:3401 | `if start.elapsed() >= ceiling {` |
| 2 | The ceiling default is 6 hours | read | packages/bee-rs/crates/bee/src/herding/run.rs:69 | `const DEFAULT_CEILING_SECS: u64 = 21_600;` |
| 3 | Every transport's brief comes from one struct | read | packages/bee-rs/crates/bee/src/herding/mailbox.rs:263 | `pub(crate) struct BriefSpec<'a> {` |
| 4 | A re-run ritual exists after advice | read | skills/bee-swarming/references/swarming-reference.md:309 | `re-run the verify yourself regardless of what the advisor said.` |
| 5 | The authoring template teaches boosters | read | skills/bee-writing-skills/references/creation-log-template.md:51 | `"MUST" / "NEVER" / "No exceptions" where discipline is enforced` |
| 6 | No ratchet checks agent text for boosters today | ran | `rg -n 'IMPORTANT\|booster' packages/bee-rs/crates/bee/tests` | no booster lint found by audit C |

## Discovery

Three read-only audits (`.bee/mailbox/job-1796835412847-1396581-1`,
`job-1796835276829-1391556-1`, `job-1796835276829-1391557-1`) mapped the
article to bee. The leader checked each used finding. Map: `audit.md`.

## Approach

- uh-1 adds a typed time-limits field to the brief spec and renders one
  short block. Enforcement does not change.
- uh-3 edits text only. uh-4 locks the result with a ratchet.

## Role assignments

```json
{
  "schema_version": "1.0",
  "runtime": "claude",
  "roster_sha256": "d4e696dbde7989d6388dacce3fd7057cb3a6935b46024b79698596a46f6f41d3",
  "stages": [
    {"stage": "implementation", "classification": "required", "role": "code", "reason": "uh-1 changes the herding brief."},
    {"stage": "test-and-live-proof", "classification": "required", "role": "test", "reason": "uh-2 tests uh-1 on real transport paths; uh-4 is the ratchet test."},
    {"stage": "documentation-and-capture", "classification": "required", "role": "docs", "reason": "uh-3 edits shipped agent text."},
    {"stage": "planning", "classification": "not-applicable", "role": "plan", "reason": "The leader wrote this plan."},
    {"stage": "deployment", "classification": "not-applicable", "role": "deploy", "reason": "No release in this feature."},
    {"stage": "read-only-gather", "classification": "not-applicable", "role": "read", "reason": "Discovery is done: three audits ran."},
    {"stage": "fact-extraction", "classification": "not-applicable", "role": "extraction", "reason": "Discovery is done."},
    {"stage": "generation-fallback", "classification": "not-applicable", "role": "generation", "reason": "Every job has a specific role."},
    {"stage": "independent-review", "classification": "not-applicable", "role": "review", "reason": "Review is user-invoked."},
    {"stage": "generic-advisor", "classification": "not-applicable", "role": "advisor", "reason": "No consult trigger fired."},
    {"stage": "supervision", "classification": "not-applicable", "role": "supervisor", "reason": "No unattended loop runs here."},
    {"stage": "design", "classification": "not-applicable", "role": "design", "reason": "No rendered UI."},
    {"stage": "consolidation", "classification": "not-applicable", "role": "writer", "reason": "One docs cell; no consolidation pass."},
    {"stage": "blind-lane-1", "classification": "not-applicable", "role": "lane-1", "reason": "One shape."},
    {"stage": "blind-lane-2", "classification": "not-applicable", "role": "lane-2", "reason": "One shape."},
    {"stage": "blind-lane-3", "classification": "not-applicable", "role": "lane-3", "reason": "One shape."},
    {"stage": "hat-facts-gaps", "classification": "not-applicable", "role": "hat-facts-gaps", "reason": "Standard lane with 3 product files and no hard-gate flag: the leader ran the plan check inline (plan-artifact.md, Scaling)."},
    {"stage": "hat-risks", "classification": "not-applicable", "role": "hat-risks", "reason": "Standard lane with 3 product files and no hard-gate flag: the leader ran the plan check inline (plan-artifact.md, Scaling)."},
    {"stage": "hat-value", "classification": "not-applicable", "role": "hat-value", "reason": "Standard lane with 3 product files and no hard-gate flag: the leader ran the plan check inline (plan-artifact.md, Scaling)."},
    {"stage": "hat-alternatives", "classification": "not-applicable", "role": "hat-alternatives", "reason": "Standard lane with 3 product files and no hard-gate flag: the leader ran the plan check inline (plan-artifact.md, Scaling)."},
    {"stage": "hat-user-impact", "classification": "not-applicable", "role": "hat-user-impact", "reason": "Standard lane with 3 product files and no hard-gate flag: the leader ran the plan check inline (plan-artifact.md, Scaling)."}
  ]
}
```

## Shape

Two parallel streams: uh-1 then uh-2; uh-3 then uh-4.

## Risk map

| Risk | Where | Control |
|---|---|---|
| A transport builds its brief without the new field | herding/run.rs, six BriefSpec sites | The field is required; the build fails until each site passes it; uh-2 tests two transports |
| The time block makes workers rush | mailbox.rs render_brief | The block says to use the time the task needs and that limits are backstops |
| A reworded rule loses its force | uh-3 text files | uh-3 truths: keep each rule, add only the reason |
| The ratchet blocks a legitimate label | uh-4 allowlist | Exact file:line-text allowlist; stale entries fail |

## Cells — current slice (preview)

| id | title | files | deps | you see | proof |
|---|---|---|---|---|---|
| uh-1 | Show the worker its time limits | herding/mailbox.rs, herding/run.rs | — | brief has a Time block | cargo test herding::mailbox |
| uh-2 | Transport tests for the time block | herding/run.rs | uh-1 | test fails without the block | cargo test herding:: |
| uh-3 | Remove rituals, add reasons, stop boosters | 7 text files | — | rituals gone | rg returns no match; manifest check |
| uh-4 | Ratchet test over agent text (new) | tests/agent_text_unhobbled.rs | uh-3 | test guards the text | cargo test --test agent_text_unhobbled |

```json
[
  {
    "id": "uh-1",
    "feature": "unhobble-harness",
    "lane": "standard",
    "role": "code",
    "title": "Show the worker its wall-clock ceiling and idle timeout in the herding brief",
    "behavior_change": true,
    "files": [
      "packages/bee-rs/crates/bee/src/herding/mailbox.rs",
      "packages/bee-rs/crates/bee/src/herding/run.rs"
    ],
    "read_first": [
      "docs/history/unhobble-harness/CONTEXT.md",
      "docs/knowledge/areas/bee-herding/the-run-verb-and-worker-outcomes.md",
      "packages/bee-rs/crates/bee/src/herding/mailbox.rs"
    ],
    "action": "Per CONTEXT D1. Add a typed time-limits field to BriefSpec (herding/mailbox.rs:263) that carries the wall-clock ceiling and the idle timeout in seconds. render_brief (mailbox.rs:287) renders one short '# Time' block from it: the hard wall-clock limit for this round in minutes, the idle limit in minutes, stated as the idle check in herding/run.rs actually measures activity (read it; do not guess), with what the worker does on a long step to stay active, and one sentence: use the time the task needs, do not stop early or hand off to save time; the limits are backstops. Every BriefSpec construction site in herding/run.rs (lines near 2641, 3280, 3631, 3973, 4398, 5350) passes opts.ceiling_secs and opts.idle_timeout_secs. Test constructions in mailbox.rs compile with the new field. Add one unit test in mailbox.rs that renders a brief with a 1800 s ceiling and 900 s idle timeout and asserts the block names 30 minutes and 15 minutes. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- herding::mailbox",
    "must_haves": {
      "truths": [
        "A rendered herding brief names the wall-clock ceiling and the idle timeout of its run in minutes",
        "The brief tells the worker not to stop early to save time and that the limits are backstops",
        "The ceiling and idle enforcement in herding/run.rs is unchanged"
      ],
      "why": "The article finds that an agent cannot plan around a limit it cannot see; today the worker is stopped at a limit it was never told.",
      "out_of_scope": ["the leader prompt context line", "the handoff mark value", "the ceiling defaults"]
    },
    "affects_skills": [],
    "affects_specs": [],
    "deps": []
  },
  {
    "id": "uh-2",
    "feature": "unhobble-harness",
    "lane": "standard",
    "role": "test",
    "title": "Test that every herding transport's brief carries the run's real time limits",
    "behavior_change": false,
    "files": [
      "packages/bee-rs/crates/bee/src/herding/run.rs"
    ],
    "read_first": [
      "docs/history/unhobble-harness/CONTEXT.md",
      "packages/bee-rs/crates/bee/src/herding/mailbox.rs"
    ],
    "action": "Tester for uh-1, written without uh-1's context. Read the uh-1 commit diff. Add tests in the herding/run.rs test module that run a dry or fake-transport herding run with a non-default --ceiling and --idle-timeout and assert that the brief file the run writes (brief-1.txt in the job mailbox) names those exact limits in minutes, not the defaults. Cover at least the herdr pane path and one other transport whose test harness already exists in run.rs (claude-session or paseo). Prove the new test fails when the time block is removed from render_brief, then restore it. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- herding::",
    "must_haves": {
      "truths": [
        "A test fails when a transport's brief omits the run's ceiling or idle timeout",
        "The tests use non-default limits so a hard-coded default cannot pass"
      ],
      "why": "A code cell never certifies itself; the tester proves the limits reach the worker on real transport paths.",
      "out_of_scope": ["changes to production code"]
    },
    "affects_skills": [],
    "affects_specs": [],
    "deps": ["uh-1"]
  },
  {
    "id": "uh-3",
    "feature": "unhobble-harness",
    "lane": "standard",
    "role": "docs",
    "title": "Remove re-run rituals, give kept worker rules their reason, stop teaching boosters",
    "behavior_change": true,
    "files": [
      "skills/bee-swarming/references/swarming-reference.md",
      "skills/bee-swarming/references/worker-details.md",
      "packages/bee/prompts/worker-cell.md",
      "packages/bee/prompts/peer-boot.md",
      "skills/bee-writing-skills/references/creation-log-template.md",
      "docs/handbook/writing-skills-references/creation-log-template.md",
      "packages/bee/statusline/statusline-command.sh",
      "docs/history/codex-harness-hardening/release-manifest.json"
    ],
    "read_first": [
      "docs/history/unhobble-harness/CONTEXT.md",
      "docs/history/unhobble-harness/audit.md",
      ".bee/tmp/unhobble/article.txt"
    ],
    "action": "Per CONTEXT D2, D3, D4, D6. Write in ASD-STE100 Simplified Technical English. (D2) swarming-reference.md:309: replace 're-run the verify yourself regardless of what the advisor said' with: advice never replaces proof; the retry's cap carries its own fresh proof line, which the leader reads as for any cap. worker-details.md:292: replace 'always re-run the cell's related tests yourself before deciding' with: run the cell's related tests after you apply the advised retry, because that run is the retry's proof. (D3) worker-cell.md:41 search rule: add the reason (unbounded output fills the worker's context). peer-boot.md:6 comment rule: add the reason in a few words (this project keeps the why in docs/knowledge or the decision log, where it does not go stale beside the code). worker-details.md:180 two-attempt limit: add the reason (a third blind attempt rarely finds a root cause the first two missed; the parent can add context). Do not delete or weaken any rule. (D4) creation-log-template.md lines 51-52 in BOTH copies: replace the MUST/NEVER and IMMEDIATELY advice with: state each rule plainly with when it applies and why; capitals and urgency words are an uncalibrated effort signal for current models. (D6) statusline-command.sh:44: delete the comment line that says red is past the ~65% mark (it disagrees with the code below it). Then run bee dev regen and keep only the regen output that these edits cause; restore .claude/skills per LEADER.md build notes.",
    "verify": "rg -n 'regardless of what the advisor said|always re-run the cell|IMMEDIATELY do Y|\"MUST\" / \"NEVER\"' skills packages/bee docs/handbook; test $? -eq 1 && .bee/bin/bee dev release-manifest --check",
    "must_haves": {
      "truths": [
        "No shipped text orders a re-run of verification after advice",
        "Each touched worker rule states its reason and keeps its force",
        "The skill-authoring template teaches when-and-why instead of capitals"
      ],
      "why": "The article finds verification rituals and boosters add cost with no gain, and that a kept rule works best when it says when and why.",
      "out_of_scope": ["changing any owner rule", "the CREATION-LOG.md history files of existing skills"]
    },
    "affects_skills": ["skills/bee-swarming/SKILL.md", "skills/bee-writing-skills/SKILL.md"],
    "affects_specs": [],
    "deps": []
  },
  {
    "id": "uh-4",
    "feature": "unhobble-harness",
    "lane": "standard",
    "role": "test",
    "title": "Ratchet test that keeps boosters, reasoning scaffolds and re-run rituals out of agent text",
    "behavior_change": true,
    "files": [
      "packages/bee-rs/crates/bee/tests/agent_text_unhobbled.rs"
    ],
    "read_first": [
      "docs/history/unhobble-harness/CONTEXT.md",
      "docs/history/agent-text-checks/CONTEXT.md",
      "packages/bee-rs/crates/bee/tests/specs_fence.rs"
    ],
    "action": "Per CONTEXT D5. New integration test file agent_text_unhobbled.rs. It walks the shipped agent text: packages/bee/prompts, packages/bee/agents, packages/bee/AGENTS.block.md, packages/bee/LEADER.md, packages/bee/playbooks, and every .md under skills/. It fails on any line that matches: the words IMPORTANT, MUST or CRITICAL in capitals as standalone words; 'be extra careful'; 'think step by step'; '<brainstorm>' or '<thinking>' tags; 'write out your reasoning'; 'double-check your work'; 'regardless of what the advisor said'; 'always re-run'. A small allowlist constant of exact file:line-text pairs holds the current legitimate uses (severity labels such as 'CRITICAL/MINOR' and 'CRITICAL FLAGS' in plan-artifact.md and gates-and-delegation.md, the quoted 'IMPORTANT' in comment-reviewer.md, and the pressure-test scenario lines in pressure-test-template.md). A second test fails when an allowlist entry no longer matches any line, so the list can only shrink. The failure message names file:line, the phrase, and the fix (state the rule with when and why). Find the repo root the way specs_fence.rs does. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test agent_text_unhobbled",
    "must_haves": {
      "truths": [
        "The test fails when a booster, scaffold or re-run ritual phrase is added to shipped agent text",
        "A stale allowlist entry fails the test",
        "The test passes on the tree after uh-3"
      ],
      "why": "A ratchet keeps the text clean after this feature, as the agent-text-checks ratchets do for other rules.",
      "out_of_scope": ["design references under packages/bee/design", "history and CREATION-LOG files"]
    },
    "affects_skills": [],
    "affects_specs": [],
    "deps": ["uh-3"]
  }
]
```

## Test matrix

| Change | Test |
|---|---|
| Time block renders | uh-1 unit test in mailbox.rs |
| Time block reaches real transports | uh-2 tests in run.rs |
| Text stays clean | uh-4 ratchet |
| Whole repo | `bee test` at feature end |

## Throughput

- Blocking first steps: the gate.
- Independent workstreams: uh-1 and uh-3 share no file and run in parallel.
- Shared mutable state: none.
- Smallest safe decomposition: four cells; uh-1 is one worker because the struct and its call sites change together.

## Open Questions

- Owner answer on D7 (waggledance seq 462). It does not block this plan.

## Out of scope

- Owner rules (D7), the handoff mark value, preamble budgets, a doctrine ablation eval.
