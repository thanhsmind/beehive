---
artifact_contract: bee-plan/v2
mode: standard
---

# Plan: principles-full-text

## Summary

A worker gets the full text of the principles that fit its work, in its prompt. The leader can name more skills for each piece of work, and bee puts them in. For each other principle the worker sees when it applies and opens it with one command. bee records what was given, loaded and used. It works on each machine, also with no hub.

Mode: `standard` — 3 risk flags: public-contracts, covered-contract-change, data-model
Playbook: skills/bee-planning/playbooks/feature/feature.md
Why this is the least workflow that protects the work: the prompt, the cell and the report change together, and one independent tester drives the real program.

## Requirements (from CONTEXT.md)

- D1 (`01c1ff26-bb61-4363-8cd3-912106ab91bd`): full text in the prompt, held in the bee program.
- D2 (`d03030f3-58ff-40db-bdd3-4dcd7443e71d`): the cell field `skills`.
- D3 (`e21fed32-858f-4ab7-b6c6-2e622e8ed739`): one line and one load command for each other principle.
- D4 (`86f5f282-05a9-42cd-9ef7-8a7793d2063a`): records and report.

## Load-bearing claims

Each label is `read`: the file was open at that line.

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The control arm gets no principle today | read | packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs:1261 | `return ("holdout", Vec::new());` |
| 2 | The block comes from the summary lines | read | packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs:1264 | `("principles", crate::principles::principle_lines(` |
| 3 | Both control shares use one default constant | read | packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs:1225 | `const KNOWLEDGE_HOLDOUT_DEFAULT_PERCENT: u64 = 10;` |
| 4 | The cap asks only the old arm name | read | packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs:1361 | `arm == "principles")` |
| 5 | The report compares the old arm names | read | packages/bee-rs/crates/bee/src/verbs/knowledge/report.rs:390 | `const PRINCIPLE_ARMS: [&str; 2] = ["principles", "holdout"];` |
| 6 | A herded worker may run one bee command | read | packages/bee-rs/crates/bee/src/herding/mailbox.rs:431 | `Never run any `bee` command except `bee herding notify`.` |
| 7 | The build already embeds repo files | read | packages/bee-rs/crates/bee/build.rs:42 | `include_str!(` |
| 8 | The hub read can be replaced in tests | read | packages/bee-rs/crates/bee/src/verbs/skillstation_group.rs:34 | `pub(crate) fn set_test_hub(` |
| 9 | A cell update has a closed list of fields | read | packages/bee-rs/crates/bee/src/verbs/cells/handlers_write.rs:451 | `"affects_specs" => {` |

## Discovery

The texts are in `skills/bee-principle-*/SKILL.md`: 38 files, 59 KB. A sum over the class index gives 49 KB for the feature class and 12.7 KB for its first 7. The read set of CONTEXT.md holds the concepts.

## Approach

The data shape comes first: one typed value for each dispatch, with the arm, the block, and the lists full, listed and missing. The prompt, the record and the cap read that value or its record.

Rejected:

- Read each text from the hub at dispatch: it fails on a machine with no hub, and it is a new process for each principle.
- Put all principles of the class in full: 49 KB for a feature cell, about 12000 tokens, and most of it does not fit the cell. A project that wants it sets `principles_cap`.
- Ask the worker to read files: today the prompt only asks, and the supervisor counted few loads. This plan does not rest on that count.
- Support only principles in the new field: item 2 of the owner names skills.

Architect skipped: the shape follows the present prepare code and one precedent in build.rs.
Tutorial skipped: no outside code calls this.

Waves: pft-1, then pft-2, then pft-3, because each one uses the code of the one before. pft-4 and pft-5 run together, because their files differ. Then pft-6, then pft-7, then pft-9, then pft-8. pft-9 came after the first full suite run, which was red in four tests. The summary arm has 50 percent of the cells (D5). The claims rows quote the code before the change, so their anchors moved when the cells landed.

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
   "reason": "pft-1 to pft-4 change the program."
  },
  {
   "stage": "no-read",
   "classification": "not-applicable",
   "role": "read",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "test-and-live-proof",
   "classification": "required",
   "role": "test",
   "reason": "pft-6 checks the feature with no shared context."
  },
  {
   "stage": "documentation",
   "classification": "required",
   "role": "docs",
   "reason": "pft-5 changes the rules for leaders and workers."
  },
  {
   "stage": "no-deploy",
   "classification": "not-applicable",
   "role": "deploy",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-plan",
   "classification": "not-applicable",
   "role": "plan",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-extraction",
   "classification": "not-applicable",
   "role": "extraction",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-generation",
   "classification": "not-applicable",
   "role": "generation",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-review",
   "classification": "not-applicable",
   "role": "review",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-advisor",
   "classification": "not-applicable",
   "role": "advisor",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-supervisor",
   "classification": "not-applicable",
   "role": "supervisor",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-lane-1",
   "classification": "not-applicable",
   "role": "lane-1",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-lane-2",
   "classification": "not-applicable",
   "role": "lane-2",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-lane-3",
   "classification": "not-applicable",
   "role": "lane-3",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "hat-facts-gaps",
   "classification": "required",
   "role": "hat-facts-gaps",
   "reason": "Default seat of the plan check."
  },
  {
   "stage": "no-hat-risks",
   "classification": "not-applicable",
   "role": "hat-risks",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-value",
   "classification": "not-applicable",
   "role": "hat-value",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "hat-alternatives",
   "classification": "required",
   "role": "hat-alternatives",
   "reason": "Default seat of the plan check."
  },
  {
   "stage": "hat-user-impact",
   "classification": "required",
   "role": "hat-user-impact",
   "reason": "Default seat of the plan check."
  },
  {
   "stage": "no-design",
   "classification": "not-applicable",
   "role": "design",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "consolidation",
   "classification": "required",
   "role": "writer",
   "reason": "pft-7 writes the knowledge."
  }
 ]
}
```

## Risk map

| Component | Risk | Reason | Lands in | Proof |
|---|---|---|---|---|
| Prompt size | MEDIUM | the one fact: the first 7 texts of each class are 10 to 13 KB | pft-3 | the sum in Discovery |
| Old records mix with new arms | MEDIUM | the one fact: the new arm names differ from the old names | pft-4 | a report test on a mixed log |
| Hub is slow or away | LOW | only a skill that is no principle uses it, and it never stops a dispatch | pft-3 | a run with no hub |
| bee orient changes by mistake | LOW | principle_lines does not change | pft-6 | the bytes compared with main |

## Shape

| Phase | What changes | Why now | Demo | Unlocks |
|---|---|---|---|---|
| 1 | Texts in bee, the load command, the cell field | the prompt needs both | `bee principle show` | phase 2 |
| 2 | The prompt, the record, the cap | the goal of the owner | a prepared prompt with full texts | phase 3 |
| 3 | The report, the rules, the check, the knowledge | the measure and the use | `bee knowledge report` | — |

One slice.

## Cells — current slice (preview)

```json
[
 {
  "id": "pft-1",
  "feature": "principles-full-text",
  "title": "Hold each principle text in bee and open one with a command",
  "lane": "standard",
  "role": "code",
  "deps": [],
  "decisions": [
   "01c1ff26-bb61-4363-8cd3-912106ab91bd",
   "e21fed32-858f-4ab7-b6c6-2e622e8ed739",
   "5e3551d9-2e5a-44c7-865f-7ba7d30d0d42"
  ],
  "files": [
   "packages/bee-rs/crates/bee/build.rs",
   "packages/bee-rs/crates/bee/src/principles.rs",
   "packages/bee-rs/crates/bee/src/verbs/principle_group.rs",
   "packages/bee-rs/crates/bee/src/verbs/mod.rs",
   "packages/bee-rs/crates/bee/src/router.rs",
   "packages/bee-rs/crates/bee/src/catalog.rs",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "packages/bee-rs/crates/bee/src/herding/mailbox.rs",
   "packages/bee-rs/crates/bee/tests/verb_doctrine_home_allowlist.txt"
  ],
  "read_first": [
   "docs/history/principles-full-text/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/principles.rs",
   "packages/bee-rs/crates/bee/build.rs",
   "packages/bee-rs/crates/bee/src/verbs/skillstation_group.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Embed the SKILL.md of each skills/bee-principle-* folder at build time in build.rs, next to the present guard files, with a rerun line for the folder. In principles.rs give one reader for an id: its body with no frontmatter and LF line ends, and its Apply when text, which is the first sentence of the frontmatter description. Build bee principle show as contract:principle-load states, in the new verbs/principle_group.rs, and register it the way skillstation_group is registered. The load row goes to the control root log, also when the command runs in a linked worktree. In mailbox.rs allow bee principle show beside bee herding notify in the sentence that limits bee commands, only when the brief has a cell id. Leave worker_guard.rs alone: cell workers are not read-only and pass it. Update the existing tests that the change forces and add one smoke test for the command. A raised pin in catalog.rs needs its reason in the commit message.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- principle catalog mailbox",
  "must_haves": {
   "why": "A worker must be able to open a principle on a machine with no hub.",
   "truths": [
    "bee principle show prints the full text of a known principle with no hub on the machine",
    "Each load adds one row with the skill and the cell to the control root log",
    "An unknown id exits non-zero and names the closest ids"
   ],
   "out_of_scope": [
    "The worker prompt",
    "The report",
    "bee orient"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run the full suite"
   ]
  },
  "behavior_change": true,
  "regen_obligation_ack": "wave-barrier"
 },
 {
  "id": "pft-2",
  "feature": "principles-full-text",
  "title": "Let the leader name the skills of a cell",
  "lane": "standard",
  "role": "code",
  "deps": [
   "pft-1"
  ],
  "decisions": [
   "d03030f3-58ff-40db-bdd3-4dcd7443e71d",
   "8e3dd289-f2b5-41fc-b64d-65c000c93d5a"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/cells/validate.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/handlers_write.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/tests.rs",
   "packages/bee-rs/crates/bee/src/verbs/state_group/plan_packets.rs",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json"
  ],
  "read_first": [
   "docs/history/principles-full-text/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/cells/validate.rs",
   "packages/bee-rs/crates/bee/src/verbs/state_group/plan_packets.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Add the optional cell field skills, an array of skill ids. bee cells add, bee cells update and the plan packet parser accept it. They refuse a value that is not an array of strings, a repeated id, an id with a character outside lowercase letters, digits and dash, and an id that starts with bee-principle- and is no known principle; the refusal names the closest ids. An id of any other skill gets no lookup here. A cell with no field stays valid and keeps its bytes. In plan_packets.rs, render_preview_text prints the skills of a cell beside its files when the field is present, and check_cell_matches_approved_preview compares skills too. Update the existing tests that the change forces.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- cells:: plan_packets preview",
  "must_haves": {
   "why": "The leader knows the work of a cell better than a rank by class.",
   "truths": [
    "A cell with skills is stored and can be updated",
    "An unknown principle id is refused with the closest ids",
    "The gate preview shows the skills of each cell",
    "A cell added with other skills than the approved plan is refused"
   ],
   "out_of_scope": [
    "The worker prompt"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run the full suite"
   ]
  },
  "behavior_change": true,
  "regen_obligation_ack": "wave-barrier"
 },
 {
  "id": "pft-3",
  "feature": "principles-full-text",
  "title": "Put the full texts in the worker prompt and record them",
  "lane": "standard",
  "role": "code",
  "deps": [
   "pft-2"
  ],
  "decisions": [
   "01c1ff26-bb61-4363-8cd3-912106ab91bd",
   "d03030f3-58ff-40db-bdd3-4dcd7443e71d",
   "e21fed32-858f-4ab7-b6c6-2e622e8ed739",
   "86f5f282-05a9-42cd-9ef7-8a7793d2063a",
   "8e3dd289-f2b5-41fc-b64d-65c000c93d5a"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/tests.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/prompt.rs",
   "packages/bee-rs/crates/bee/src/principles.rs",
   "packages/bee-rs/crates/bee/src/verbs/skillstation_group.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/tests.rs",
   "packages/bee-rs/crates/bee/src/herding/run.rs",
   "packages/bee/prompts/worker-cell.md",
   ".bee/bin/prompts/worker-cell.md",
   "docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md"
  ],
  "read_first": [
   "docs/history/principles-full-text/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs",
   "packages/bee-rs/crates/bee/src/principles.rs",
   "packages/bee/prompts/worker-cell.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Build contract:worker-skills-block. Change cell_principles in prepare.rs so that it returns one typed value with the arm, the rendered block, and the lists full, listed and missing; compute it one time for each dispatch and use it for the prompt and for the record. Keep ranked_rows as the rank. Leave principle_lines unchanged, because bee orient and the preamble use it. Prepare builds each dispatch two times, a probe and the real pass, so resolve the skills one time for the command. Use carries_alias_marker to find a hub link, and extend hub_show to keep the content; do not write a second reader. The hub read of prepare gets a time limit. The command line in the block uses the absolute bee path of the control root. Put the default share of the summary arm in its own constant with value 10, apart from the knowledge share. The config key principles_holdout_percent stays and now sets the summary arm. prepare_put_in_principles_arm accepts full, summary and the old value principles. Update the existing tests that the change forces; tests of the old holdout now assert the summary arm by contract. Add the role of the cell to Hints as the token role:<role>, and add role:test to the signals of red-before-green, test-behavior-not-structure and prove-it-works in the principle index. In the cap, an id of cell.skills is not off_route.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- drivers:: principle cells:: every_template",
  "must_haves": {
   "why": "Workers did not open the texts when the prompt only asked them to.",
   "truths": [
    "A cell of arm full has the full text of its chosen skills and of the first principles of its class in the prompt",
    "A cell of arm summary has its chosen skills in full and one line for each other principle",
    "The prepare record names the skills that are full, listed and missing",
    "A machine with no hub gives the same principle text",
    "A cell with no principle in its prompt is never asked for principles_used"
   ],
   "out_of_scope": [
    "The default share of the control arm",
    "bee orient and the preamble"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run the full suite"
   ]
  },
  "behavior_change": true,
  "regen_obligation_ack": "wave-barrier"
 },
 {
  "id": "pft-4",
  "feature": "principles-full-text",
  "title": "Show which principles were given, loaded and used",
  "lane": "standard",
  "role": "code",
  "deps": [
   "pft-3"
  ],
  "decisions": [
   "86f5f282-05a9-42cd-9ef7-8a7793d2063a",
   "5e3551d9-2e5a-44c7-865f-7ba7d30d0d42"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/knowledge/report.rs",
   "packages/bee-rs/crates/bee/src/verbs/knowledge/tests.rs",
   "packages/bee-rs/crates/bee/tests/knowledge_outcomes.rs",
   "packages/bee-rs/crates/bee/tests/knowledge_in_the_flow_e2e.rs"
  ],
  "read_first": [
   "docs/history/principles-full-text/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/knowledge/report.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "In bee knowledge report compare the arms full and summary in principles_outcomes. Count the cells of the old arms principles and holdout in a separate earlier block and one text line, never in the comparison. Add principle_delivery: for each id the number of cells that got it in full, that had it only listed, that loaded it (distinct cell and skill pairs, and loads with no cell apart), and that used it by trace.principles_used. The text shows the totals and at most ten principles that were given in full and never used. Update the existing tests that the change forces.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- knowledge:: && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_outcomes && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_in_the_flow_e2e",
  "must_haves": {
   "why": "The owner wants a real measure, not a text match on transcripts.",
   "truths": [
    "The report shows given, listed, loaded and used counts for each principle",
    "The old arms are never mixed with the new arms"
   ],
   "out_of_scope": [
    "The use count of the hub"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run the full suite"
   ]
  },
  "behavior_change": true,
  "regen_obligation_ack": "wave-barrier"
 },
 {
  "id": "pft-5",
  "feature": "principles-full-text",
  "title": "Tell leaders and workers how to use the skills field",
  "lane": "standard",
  "role": "docs",
  "deps": [
   "pft-3"
  ],
  "decisions": [
   "d03030f3-58ff-40db-bdd3-4dcd7443e71d",
   "e21fed32-858f-4ab7-b6c6-2e622e8ed739",
   "8e3dd289-f2b5-41fc-b64d-65c000c93d5a"
  ],
  "files": [
   "skills/bee-planning/SKILL.md",
   "skills/bee-planning/references/cells.md",
   "skills/bee-swarming/references/execute.md",
   "packages/bee/playbooks/verb-shapes.md",
   ".bee/playbooks/verb-shapes.md",
   "docs/config-reference.md"
  ],
  "read_first": [
   "docs/history/principles-full-text/CONTEXT.md",
   "skills/bee-planning/references/cells.md",
   "skills/bee-swarming/references/execute.md"
  ],
  "affects_skills": [
   "skills/bee-planning/SKILL.md",
   "skills/bee-planning/references/cells.md",
   "skills/bee-swarming/references/execute.md"
  ],
  "affects_specs": [],
  "action": "Write in ASD-STE100 Simplified Technical English. In bee-planning say that the leader names the skills of each cell at plan time: read the list of bee orient --class, choose by the work of the cell and not by the class alone, and add another skill only when the cell needs it. Put the field in the example cell of cells.md. In execute.md say that the prompt has full texts and one-line entries, and that the worker opens an entry with bee principle show when its case applies. In verb-shapes.md correct the line about the principles arm to the arms full and summary. In config-reference.md add principles_cap and principles_holdout_percent. State each rule in one place and point to it from the others. Then run the regen command of LEADER.md and commit only the files that belong to this change.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test instruction_laws && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test principle_index_parity",
  "must_haves": {
   "why": "A field that no leader fills gives nothing.",
   "truths": [
    "The planning skill tells the leader to name the skills of each cell",
    "The config reference documents both principle keys"
   ],
   "out_of_scope": [
    "AGENTS.md"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run the full suite"
   ]
  },
  "behavior_change": true,
  "regen_obligation_ack": "wave-barrier"
 },
 {
  "id": "pft-6",
  "feature": "principles-full-text",
  "title": "Check the principle texts end to end",
  "lane": "standard",
  "role": "test",
  "deps": [
   "pft-1",
   "pft-2",
   "pft-3",
   "pft-4",
   "pft-5"
  ],
  "decisions": [
   "8e3dd289-f2b5-41fc-b64d-65c000c93d5a",
   "5e3551d9-2e5a-44c7-865f-7ba7d30d0d42"
  ],
  "files": [
   "packages/bee-rs/crates/bee/tests/worker_skills_block.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/tests.rs"
  ],
  "read_first": [
   "docs/history/principles-full-text/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/principles.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "You did not write this code. Read the two contracts in the store. Judge the present tests first and add only what is missing. Drive the real program in a throwaway repo with no skillstation on PATH: add a cell with a principle and with an unreadable skill, prepare it, and read the prompt and the record; do it in the full arm and in the summary arm; open a listed principle from a linked worktree and read the log row; run the report. Compare one principle text in the prompt with its SKILL.md. Check a project that has no principle index and no config. Check that bee orient prints the same bytes as main. Report a contract gap as [BLOCKED] with the case; do not change product code.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test worker_skills_block && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- drivers::",
  "must_haves": {
   "why": "The writer of the code does not certify it.",
   "truths": [
    "Both arms and the load row are proven with the real program and no hub",
    "A project with no index and no config gets the full texts"
   ],
   "out_of_scope": [
    "Product code"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run the full suite"
   ]
  },
  "behavior_change": false,
  "regen_obligation_ack": "wave-barrier"
 },
 {
  "id": "pft-7",
  "feature": "principles-full-text",
  "title": "Write the knowledge and the delivery",
  "lane": "standard",
  "role": "writer",
  "deps": [
   "pft-6"
  ],
  "decisions": [
   "01c1ff26-bb61-4363-8cd3-912106ab91bd",
   "d03030f3-58ff-40db-bdd3-4dcd7443e71d",
   "e21fed32-858f-4ab7-b6c6-2e622e8ed739",
   "86f5f282-05a9-42cd-9ef7-8a7793d2063a"
  ],
  "files": [
   "docs/knowledge/areas/doctrine-layer/per-task-route-tester-pairing-and-proof-floors.md",
   "docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md",
   "docs/knowledge/areas/workflow-state/dispatch.md",
   "docs/knowledge/areas/okf-profile/critical-bar.md",
   "docs/knowledge/areas/workflow-state/cells-completion-judge-and-archive.md",
   "docs/history/principles-full-text/delivery.md"
  ],
  "read_first": [
   "docs/history/principles-full-text/CONTEXT.md",
   "docs/knowledge/areas/doctrine-layer/per-task-route-tester-pairing-and-proof-floors.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Run bee knowledge consolidate --feature principles-full-text. Correct each concept that states the old Principles block, the old holdout or the old report arms. Keep each rule in one home. Write delivery.md: what changed, the proof, and what is not covered.",
  "verify": ".bee/bin/bee knowledge check",
  "must_haves": {
   "why": "A concept that lags the code misleads the next reader.",
   "truths": [
    "No active concept describes the old block or the old arms as current"
   ],
   "out_of_scope": [
    "Code"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run the full suite"
   ]
  },
  "behavior_change": false,
  "regen_obligation_ack": "wave-barrier"
 },
 {
  "id": "pft-9",
  "feature": "principles-full-text",
  "title": "Let the guard accept the principle command and repair the four suite failures",
  "lane": "standard",
  "role": "code",
  "deps": [
   "pft-7"
  ],
  "decisions": [
   "d03030f3-58ff-40db-bdd3-4dcd7443e71d",
   "e21fed32-858f-4ab7-b6c6-2e622e8ed739",
   "8e3dd289-f2b5-41fc-b64d-65c000c93d5a"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "packages/bee-rs/crates/bee/src/verbs/principle_group.rs",
   "docs/knowledge/patterns/20260814-a-phase-record-that-drifts-is-caught-by-the-guard-that-counts-things-not-the-one-that-reads-state.md",
   ".bee/config.json",
   "docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md",
   "docs/knowledge/areas/okf-profile/critical-bar.md",
   "skills/bee-planning/SKILL.md"
  ],
  "read_first": [
   "docs/history/principles-full-text/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/hooks/cli_shape.rs",
   "packages/bee-rs/crates/bee/tests/test_impact_map.rs"
  ],
  "affects_skills": [
   "skills/bee-planning/SKILL.md"
  ],
  "affects_specs": [],
  "action": "The full suite is red. Repair each cause; do not weaken a test.\n1. The CLI-shape guard refuses `bee principle show <id>`, the form that the worker prompt prints, because the registry marks `id` as required and the guard reads only flags. Make the registry entry legal for the form with an argument and for `--id`: take `id` out of `required` and say in the description that one of the two forms is needed. Keep a clear error with exit non-zero when no id is given: run the built program with no id and see it. Add a test in cli_shape.rs or principle_group.rs that the guard accepts the exact line that prepare.rs prints with `--cell`, and still refuses an unknown flag.\n2. The pattern file names drivers/tests.rs:5982 as signature_source. The sample moved to line 5989. Correct the pointer after your last change of that file.\n3. In critical-bar.md write the two file paths of this feature (verbs/drivers/prepare.rs and verbs/principle_group.rs) from the repo root, so knowledge_ratchet passes. Never raise a baseline.\n4. In .bee/config.json, test_impact: add the command for `--test worker_skills_block` to the rule of verbs/drivers/** in the same form as the other commands of the rule, and map src/principles.rs and src/verbs/principle_group.rs to it when no rule runs it for them. Use `bee config set --key test_impact --value <json>` with the whole new value, never an edit by hand.\n5. Two sentences of the router concept are wrong. Ranking: a matching `role:` signal comes first, then the number of signal matches, then fewer classes, then file order (principles.rs, ranked_rows). off_route: a known slug outside the routed list gets off_route true unless the leader chose it in the `skills` field of the cell (handlers_close.rs).\n6. In bee-planning/SKILL.md the paragraph `The leader names the skills of each cell` is under Prep, after approval, but the packet is frozen at approval. Move it to Shape, where the cells are drafted. Do not write it two times. Then run the regen command (`bee dev regen` with the built program, as pft-5 did) and commit all rendered copies.\nWrite docs in ASD-STE100 Simplified Technical English.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- hooks::cli_shape:: verbs::principle_group:: && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_ratchet && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test test_impact_map && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test instruction_laws && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test principle_index_parity",
  "must_haves": {
   "why": "The guard would refuse the command that opens a principle, so half of the cells could not load a full text.",
   "truths": [
    "The guard accepts the principle command line that the worker prompt prints",
    "The four failed tests of the full suite pass with no weaker assertion",
    "The two wrong sentences of the router concept agree with the code",
    "The planning skill gives the skills rule before the plan is approved"
   ],
   "out_of_scope": [
    "AGENTS.md"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run the full suite"
   ]
  },
  "regen_obligation_ack": "wave-barrier"
 },
 {
  "id": "pft-8",
  "feature": "principles-full-text",
  "title": "Check the knowledge and the pointers",
  "lane": "standard",
  "role": "test",
  "deps": [
   "pft-7",
   "pft-9"
  ],
  "decisions": [
   "8e3dd289-f2b5-41fc-b64d-65c000c93d5a",
   "5e3551d9-2e5a-44c7-865f-7ba7d30d0d42"
  ],
  "files": [
   "docs/history/principles-full-text/delivery.md"
  ],
  "read_first": [
   "docs/history/principles-full-text/CONTEXT.md",
   "docs/history/principles-full-text/delivery.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "You did not write these files. Compare each changed concept and the changed rules of pft-5 with the code and the two contracts. Check each pointer, each config default and each command name against the program. Correct nothing: report a wrong statement as [BLOCKED] with the file and the line. Also check the work of pft-9: run its verify, and give the exact command line of the summary arm to the guard of the built program and see that the guard accepts it.",
  "verify": ".bee/bin/bee knowledge check",
  "must_haves": {
   "why": "The writer does not certify the text.",
   "truths": [
    "Each changed concept agrees with the code"
   ],
   "out_of_scope": [
    "Product code"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run the full suite"
   ]
  },
  "behavior_change": false,
  "regen_obligation_ack": "wave-barrier"
 }
]
```

| id | title | deps | you see |
|---|---|---|---|
| pft-1 | Hold each principle text in bee and open one with a command | — | bee principle show prints the full text of a known principle with no hub on the machine |
| pft-2 | Let the leader name the skills of a cell | pft-1 | A cell with skills is stored and can be updated |
| pft-3 | Put the full texts in the worker prompt and record them | pft-2 | A cell of arm full has the full text of its chosen skills and of the first principles of its class in the prompt |
| pft-4 | Show which principles were given, loaded and used | pft-3 | The report shows given, listed, loaded and used counts for each principle |
| pft-5 | Tell leaders and workers how to use the skills field | pft-3 | The planning skill tells the leader to name the skills of each cell |
| pft-6 | Check the principle texts end to end | pft-1, pft-2, pft-3, pft-4, pft-5 | Both arms and the load row are proven with the real program and no hub |
| pft-7 | Write the knowledge and the delivery | pft-6 | No active concept describes the old block or the old arms as current |
| pft-9 | Let the guard accept the principle command and repair the suite | pft-7 | The guard accepts the command line of the worker prompt, and the full suite is green |
| pft-8 | Check the knowledge and the pointers | pft-7, pft-9 | Each changed concept agrees with the code |

## Test matrix

- Full arm, class feature, no `skills`: the prompt has 7 full texts and one line for each other principle. Pass when `skills_full` has 7 ids and the body text is equal to SKILL.md with no frontmatter.
- Full arm, 9 chosen principles: all 9 are in full. Pass when `skills_full` has 9 ids.
- Summary arm: one line for each principle. Pass when only chosen skills have body text and `principles_arm` is `summary`.
- Unreadable skill: the dispatch goes on. Pass when `skills_missing` has the id and the envelope has the warning.
- No route class and no `skills`: no block. Pass when the prompt has no Principles header, `principles_arm` is `none`, and the cap accepts no answer.
- Load from a linked worktree: Pass when the control root log has one row with `source: load`.
- Same scenario on main and on head: the old holdout prompt has no principle; the new summary prompt has them.

## Open Questions

- The default share of the summary arm: 50 or 0. The owner decides. The constant stays 10 until the answer. The merge waits for it.

## Out of scope

Domain skills for other projects, the use count of the hub, and the text of `bee orient`.
