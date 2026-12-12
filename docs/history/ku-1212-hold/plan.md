---
mode: tiny
---

# Plan: Correct four drifted knowledge concepts and confirm five concepts at HEAD

Playbook: skills/bee-planning/playbooks/docs/docs.md (situation docs.md)

Mode: `tiny` — 0 risk flags. One docs-only cell in docs/knowledge/ and one test cell that checks it.

## Summary

Correct six drifted claims in four concepts in place, then confirm those four concepts and the one concept that held.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | DROPPABLE has six entries | read | `packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs:523` | `const DROPPABLE: [(&str, &str); 6] = [` |
| 2 | The concept says five sections drop | read | `docs/knowledge/areas/hook-runtime/token-economy-of-injected-context.md:53` | `**Over budget, five optional sections drop in a fixed order.**` |
| 3 | The Trigger index is one pick sentence | read | `packages/bee/LEADER.md:133` | `Pick the skill whose` |
| 4 | The concept says a ten-line pointer list | read | `docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md:143` | `is a pointer list of at most ten lines` |
| 5 | active_workers lives in feature.rs | read | `packages/bee-rs/crates/bee/src/verbs/state_group/feature.rs:522` | `pub(crate) fn active_workers(root: &Path, exclude_session_id: Option<&str>)` |
| 6 | validate_route_lane_transition starts near line 430 | read | `packages/bee-rs/crates/bee/src/verbs/state_group/workflows.rs:430` | `pub(crate) fn validate_route_lane_transition(` |
| 7 | NO_TEST_VERIFICATION_OFFER is in templates.rs | read | `packages/bee-rs/crates/bee/src/onboard/templates.rs:425` | `pub const NO_TEST_VERIFICATION_OFFER: &str =` |
| 8 | The nightly script treats every non-zero exit as FAIL | read | `skills/bee-deploying/references/nightly-drive.sh.template:33` | `echo "$STAMP FAIL exit $rc $LOG" > "$LOG_DIR/latest"` |

## Verify deviation

`bee knowledge check --strict` exits 1 on the base: about 920 profile warnings exist before this feature. The docs verify runs the plain check, the index check, and proves that no `stale_anchor` finding names the five concepts.

## Cells

- kuh1212-a (docs): the in-place corrections, five confirms, and the index regen.
- kuh1212-b (test): independent check of kuh1212-a.

```json
[
 {
  "id": "kuh1212-a",
  "title": "Correct four drifted knowledge concepts and confirm five concepts at HEAD",
  "feature": "ku-1212-hold",
  "role": "docs",
  "lane": "tiny",
  "files": [
   "docs/knowledge/areas/hook-runtime/token-economy-of-injected-context.md",
   "docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md",
   "docs/knowledge/areas/workflow-state/sessions-lanes-and-identity.md",
   "docs/knowledge/areas/onboarding/host-project-artifacts.md",
   "docs/knowledge/areas/bee-herding/thin-peer-boot.md",
   "docs/knowledge/index.md",
   "docs/knowledge/areas/hook-runtime/index.md",
   "docs/knowledge/areas/doctrine-layer/index.md",
   "docs/knowledge/areas/workflow-state/index.md",
   "docs/knowledge/areas/onboarding/index.md",
   "docs/knowledge/areas/bee-herding/index.md"
  ],
  "action": "Revise in place in ASD-STE100; never append a correction. (1) token-economy-of-injected-context.md: line 53 'five optional sections drop' becomes 'six optional sections drop'; line ~244 'DROPPABLE now holds five' (or 'five)') becomes six. Check the list under line 53 names the six entries of DROPPABLE in budget.rs:523 in source order (Recent decisions, Critical patterns (digest), Command surface, Project map, Fix-at debt, Policy ladder). (2) router-triage-and-the-agents-md-duplication-boundary.md line 143: replace 'is a pointer list of at most ten lines from a situation to the skill that owns it' with the current shape from packages/bee/LEADER.md:131-146: one sentence that picks the skill whose `Use when` matches and names bee-figure-it-out when no skill fits, plus the WORKSPACE_PROTOCOL.md pointer and the agents-knowledge-before-code rule; and replace 'seeds the todo list from the class playbook as a projection' with 'seeds the session todo list from the numbered steps of the situation that matches, after bee orient --class names the class playbook' (LEADER.md:114-121). Keep the per-task-router D5 citation and the rejected-alternative sentence only where still true. (3) sessions-lanes-and-identity.md: the 'Active workers (D6)' pointer (~line 645) names `active_workers(root, exclude_session_id)` in packages/bee-rs/crates/bee/src/verbs/state_group/feature.rs and the status variant in verbs/status_full/cells.rs, not claims.rs and not the old JS name; the re-lane validation pointer (~lines 680-685) names HARD_GATE_ROUTE_FLAGS, triage_ladder_rank and validate_route_lane_transition in workflows.rs without line ranges, and says the demoted_at carry-forward is inside validate_route_lane_transition. (4) host-project-artifacts.md: the pointer near line 314 says NO_TEST_VERIFICATION_OFFER is defined in onboard/templates.rs and declares_test is in onboard/notices.rs; the nightly sentence near line 354 keeps the drive --full contract (0 pass, 1 red, 2 entry point unknown) but says the nightly script writes FAIL for every non-zero exit and exits with the same code, with no special branch for 2 (skills/bee-deploying/references/nightly-drive.sh.template:27-35). For each concept, check the description frontmatter and the 'Read when:' line; change them only if they state a corrected fact. Then run .bee/bin/bee knowledge confirm --id for each of hook-runtime-token-economy-of-injected-context, doctrine-layer-router-triage-and-duplication-boundary, workflow-state-sessions-lanes-and-identity, onboarding-host-project-artifacts, bee-herding-thin-peer-boot. Regenerate the indexes with .bee/bin/bee knowledge index.",
  "goal": "The four concepts state their facts as the code has them and all five concepts are confirmed at HEAD.",
  "affects_skills": [],
  "affects_specs": [
   "docs/knowledge/areas/hook-runtime/token-economy-of-injected-context.md",
   "docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md",
   "docs/knowledge/areas/workflow-state/sessions-lanes-and-identity.md",
   "docs/knowledge/areas/onboarding/host-project-artifacts.md"
  ],
  "verify": ".bee/bin/bee knowledge check && .bee/bin/bee knowledge index --check && ! .bee/bin/bee knowledge check --strict 2>&1 | rg \"stale_anchor\\] areas/(hook-runtime/token-economy-of-injected-context|doctrine-layer/router-triage-and-the-agents-md-duplication-boundary|workflow-state/sessions-lanes-and-identity|onboarding/host-project-artifacts|bee-herding/thin-peer-boot)\"",
  "read_first": [
   "packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs",
   "packages/bee/LEADER.md",
   "packages/bee-rs/crates/bee/src/verbs/state_group/workflows.rs",
   "skills/bee-deploying/references/nightly-drive.sh.template"
  ],
  "must_haves": {
   "why": "A knowledge-upkeep run found six drifted claims in four concepts and one concept that held.",
   "out_of_scope": [
    "product code",
    "other concepts",
    "the pre-existing profile warnings"
   ],
   "truths": [
    "token-economy says six droppable sections",
    "router-triage describes the Trigger index as it is in packages/bee/LEADER.md",
    "sessions-lanes-and-identity points active_workers at state_group/feature.rs",
    "host-project-artifacts puts NO_TEST_VERIFICATION_OFFER in onboard/templates.rs and says the nightly script has no exit-2 branch",
    "no stale_anchor finding names the five concepts"
   ],
   "artifacts": [],
   "key_links": [],
   "prohibitions": [
    "No code comments",
    "Revise in place; never append a correction",
    "Never hand-edit generated index.md files"
   ]
  }
 },
 {
  "id": "kuh1212-b",
  "title": "Check the four corrected concepts against their sources",
  "feature": "ku-1212-hold",
  "role": "test",
  "lane": "tiny",
  "deps": [
   "kuh1212-a"
  ],
  "files": [
   "docs/knowledge/areas/hook-runtime/token-economy-of-injected-context.md",
   "docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md",
   "docs/knowledge/areas/workflow-state/sessions-lanes-and-identity.md",
   "docs/knowledge/areas/onboarding/host-project-artifacts.md"
  ],
  "action": "Read the kuh1212-a diff. Check each new sentence against its source: budget.rs DROPPABLE, packages/bee/LEADER.md Trigger index and Route each task, state_group/feature.rs active_workers, state_group/workflows.rs validate_route_lane_transition, onboard/templates.rs NO_TEST_VERIFICATION_OFFER, skills/bee-deploying/references/nightly-drive.sh.template. Check that the five concepts carry a verified_commit at the kuh1212-a commit or later. Run the verify. Edit nothing unless a sentence is wrong.",
  "goal": "Independent proof that the new sentences match the code and the five concepts are confirmed.",
  "affects_skills": [],
  "affects_specs": [],
  "verify": ".bee/bin/bee knowledge check && .bee/bin/bee knowledge index --check && ! .bee/bin/bee knowledge check --strict 2>&1 | rg \"stale_anchor\\] areas/(hook-runtime/token-economy-of-injected-context|doctrine-layer/router-triage-and-the-agents-md-duplication-boundary|workflow-state/sessions-lanes-and-identity|onboarding/host-project-artifacts|bee-herding/thin-peer-boot)\"",
  "read_first": [
   "packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs",
   "packages/bee/LEADER.md"
  ],
  "must_haves": {
   "why": "A docs cell never certifies itself.",
   "out_of_scope": [
    "other concepts",
    "product code"
   ],
   "truths": [
    "the new sentences match their cited source",
    "no stale_anchor finding names the five concepts"
   ],
   "artifacts": [],
   "key_links": [],
   "prohibitions": [
    "No code comments"
   ]
  }
 }
]
```
