---
artifact_contract: bee-plan/v2
mode: high-risk
---

# Plan: prompt shrink

## Summary

Agents that use bee read less text and open less unneeded work. Each limit, proof, gate and right of the owner acts as before. All instruction text is read one time; a file that is already dense stays, with a reason. The result waits on a branch for the owner.

Mode: `high-risk` — 4 risk flags: public-contracts, covered-contract-change, multi-domain, proof-weakening.
Why this is the least workflow that protects the work: every project that uses bee reads this text, and a lost word can remove a limit, so one person who wrote nothing compares the removed lines.
Playbook: skills/bee-planning/playbooks/refactor/refactoring.md.
Hats: five of five answered one time on the sketch, before this plan. See `hat-synthesis.md`.

## Requirements (from CONTEXT.md)

- D1: all text is read. Cells: ps-1 to ps-13
- D2: what goes. Cells: ps-1 to ps-12
- D3: what stays. Cells: ps-1 to ps-13
- D4: no runtime change. Cells: ps-3, ps-12, ps-13
- D5: one source. Cells: ps-1 to ps-13
- D6: no word target. Cells: ps-1 to ps-12
- D7: hats stay. Cells: ps-1, ps-2, ps-5, ps-13
- D8: no excess checks. Cells: ps-1 to ps-13
- D9: delivery on a branch. No merge, push or release by any cell

## Load-bearing claims

A `read` row quotes the line at its anchor.

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | A herding worker does not get the native block. | read | packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs:1679 | let native_bookkeeping = if is_herding { "" } else { "1" }; |
| 2 | The two check blocks repeat each other. | read | packages/bee/prompts/worker-cell.md:80 | Prove the requested behavior using the smallest reliable check that covers it. |
| 3 | Hat wave is the single home. | read | skills/bee-hive/references/gates-and-delegation.md:192 | for when hats open and for the hat-wave PROCEDURE**; each other page points |
| 4 | A list row fails when a file drops the name of a listed skill. | read | packages/bee-rs/crates/bee/tests/agent_context_surface/mod.rs:89 | "bee-eval-upkeep", |
| 5 | The generator has a fixed chain. | read | packages/bee-rs/crates/bee/src/devtools/mod.rs:142 | /// The fixed chain, in the REGEN_OBLIGATION order: render-skill-trees, |

## Discovery

The sources equal tag 2.142.0. The inventory was counted again: 234 files, 244,779 words, no difference. The dispatch log holds 437 herding starts in nine days, and 314 of them carry `worker-cell.md` (hat-value). The pins that tests hold are in `writer-card.md`.

## Approach

Split by files with one owner for each, and judge by reader. The text that loads most gets the deepest edit; references and guides that open by section get fixes and many `kept` rows. The trial patch gives candidates, and the rows of the Fable seat say what each hunk must put back. Rejected: apply the patch as it is, because it fails a test and changes five limits. Rejected: a checker for each writer, because D8 limits checks. Rejected: a word target, because D6 forbids it.

Waves: ps-1 to ps-11 run together, because no two share a file. ps-12 waits for all, because the generator reads all sources. ps-13 waits for ps-12, because it reads the final tree.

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
   "reason": "ps-3 edits text in Rust strings and ps-12 runs the generator and the build."
  },
  {
   "stage": "no-read",
   "classification": "not-applicable",
   "role": "read",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "independent-test",
   "classification": "required",
   "role": "test",
   "reason": "ps-13 reads the removed lines and proves the rendered prompts."
  },
  {
   "stage": "writing",
   "classification": "required",
   "role": "docs",
   "reason": "ps-1 and ps-2, ps-4 to ps-11 edit instruction text."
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
   "reason": "High-risk work asks all five seats one time. Done before this plan: see hat-synthesis.md."
  },
  {
   "stage": "hat-risks",
   "classification": "required",
   "role": "hat-risks",
   "reason": "High-risk work asks all five seats one time. Done before this plan: see hat-synthesis.md."
  },
  {
   "stage": "hat-value",
   "classification": "required",
   "role": "hat-value",
   "reason": "High-risk work asks all five seats one time. Done before this plan: see hat-synthesis.md."
  },
  {
   "stage": "hat-alternatives",
   "classification": "required",
   "role": "hat-alternatives",
   "reason": "High-risk work asks all five seats one time. Done before this plan: see hat-synthesis.md."
  },
  {
   "stage": "hat-user-impact",
   "classification": "required",
   "role": "hat-user-impact",
   "reason": "High-risk work asks all five seats one time. Done before this plan: see hat-synthesis.md."
  },
  {
   "stage": "no-design",
   "classification": "not-applicable",
   "role": "design",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-writer",
   "classification": "not-applicable",
   "role": "writer",
   "reason": "No job of this feature needs this role."
  }
 ]
}
```

## Risk map

| Risk | Where | Answer |
|---|---|---|
| A limit becomes a wish | all text | The five habits in writer-card.md; ps-13 reads each removed line |
| A rule leaves the only text that its reader gets | ps-1, ps-3, ps-7 | Rules for herding workers stay in the prompt and the brief |
| A literal that code reads changes | ps-1, ps-3 | The list in writer-card.md; ps-13 renders each prompt |
| A dead pointer in text that no test reads | ps-2, ps-10, ps-11 | ps-12 searches these files |
| Parallel commits in one worktree | ps-1 to ps-11 | Each writer commits only its own paths |

## Shape

One slice: writers, then the generator, then the proof.

## Cells — current slice (preview)

```json
[
 {
  "id": "ps-1",
  "feature": "prompt-shrink",
  "title": "Shrink the worker prompts, agent templates and worker contract",
  "lane": "high-risk",
  "role": "docs",
  "status": "open",
  "deps": [],
  "decisions": [
   "D1",
   "D2",
   "D3",
   "D4",
   "D5",
   "D6",
   "D7",
   "D8"
  ],
  "files": [
   "packages/bee/prompts/**",
   "packages/bee/agents/**",
   "skills/bee-swarming/references/execute.md",
   "skills/bee-swarming/references/worker-details.md",
   "docs/history/prompt-shrink/coverage/ps-1.md"
  ],
  "read_first": [
   "docs/history/prompt-shrink/CONTEXT.md",
   "docs/history/prompt-shrink/writer-card.md",
   "docs/history/prompt-shrink/hat-synthesis.md",
   "/srv/ai-workspaces/goglbe/beehive/.bee/mailbox/job-1798729763075-5041-1/report-1.md",
   "/srv/ai-workspaces/goglbe/beehive/.bee/mailbox/job-1798729763075-5041-1/report-2.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "regen_obligation_ack": "wave-barrier",
  "action": "This is the text that loads most. (1) worker-cell.md: join `Check limits` and `Proof rules`, which say the same thing two times in one prompt, and tighten the rest. Report-1 of the same job holds a keep-list with line numbers: each item stays in its conditional block. (2) The other prompts and the six agent templates: remove only what the same reader gets two times in one load. The templates keep the same read rule: a short file, or one that the work edits in most parts, may be read whole. (3) Settle three conflicts for a native worker: the input list of worker-cell.md names execute.md inside the native block; the search rule permits a short file whole; execute.md step 3 lets a worker add a missing piece only inside the files of the cell, and a different file is a question. (4) worker-details.md: the pointer near line 195 names the wrong home of the Result form, because worker-cell.md is the home; near line 259 the consult before the cap is ordered nowhere, so remove that dead name and keep the short digest form that the nudge consult uses; a duty of the leader near line 210 stays reachable for the leader. execute.md: drop what a native worker already has in its prompt, and keep what only this file says. The trial patch is .bee/tmp/ps-input/Beehive-2.142-lean.patch. A seat checked each hunk; its rows are in /srv/ai-workspaces/goglbe/beehive/.bee/mailbox/job-1798729763075-5041-1/report-2.md. Take a hunk by its meaning, and put back each clause that a row names. Follow docs/history/prompt-shrink/writer-card.md in full: it holds what goes, what stays, the bytes that do not change, the proof and the commit. Write your coverage rows in docs/history/prompt-shrink/coverage/ps-1.md. Cell ps-12 regenerates the copies and settles the knowledge concepts, so do neither here. No push, no merge.",
  "must_haves": {
   "why": "Agents pay for this text each time that they load it, and some lines open work that nobody asked for.",
   "out_of_scope": [
    "runtime logic, the release flow and the principle selector",
    "a new test, check, limit or rule",
    "files of a different cell",
    "a merge, a push or a release"
   ],
   "truths": [
    "Each source file of the cell was read one time and has its own coverage row with a reason",
    "Each duty, limit, right, condition and stop of the old text is still said to the same reader",
    "Repeats, general explanations and orders for unneeded work are gone where they stood"
   ],
   "artifacts": [
    {
     "path": "docs/history/prompt-shrink/coverage/ps-1.md",
     "substantive": "one row for each source file"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D9",
    "writer-card.md"
   ],
   "prohibitions": [
    "No gate, proof floor, owner right, status token, schema, placeholder, trigger or heading that is cited changes",
    "No generated copy is edited by hand",
    "No test becomes weaker"
   ],
   "open_choices": []
  },
  "verify": "python3 .bee/spikes/prompt-shrink/compare.py packages/bee/prompts packages/bee/agents skills/bee-swarming/references/execute.md skills/bee-swarming/references/worker-details.md",
  "behavior_change": true
 },
 {
  "id": "ps-2",
  "feature": "prompt-shrink",
  "title": "Shrink the router, the gate references and the leader playbooks",
  "lane": "high-risk",
  "role": "docs",
  "status": "open",
  "deps": [],
  "decisions": [
   "D1",
   "D2",
   "D3",
   "D4",
   "D5",
   "D6",
   "D7",
   "D8"
  ],
  "files": [
   "skills/bee-hive/**",
   "packages/bee/LEADER.md",
   "packages/bee/AGENTS.block.md",
   "packages/bee/AGENTS.windows.md",
   "packages/bee/playbooks/**",
   "AGENTS.md",
   "CLAUDE.md",
   "docs/history/prompt-shrink/coverage/ps-2.md"
  ],
  "read_first": [
   "docs/history/prompt-shrink/CONTEXT.md",
   "docs/history/prompt-shrink/writer-card.md",
   "docs/history/prompt-shrink/hat-synthesis.md",
   "/srv/ai-workspaces/goglbe/beehive/.bee/mailbox/job-1798729763075-5041-1/report-2.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "regen_obligation_ack": "wave-barrier",
  "action": "LEADER.md was cut a short time ago and five orders had to come back: give it a light edit only, and only where the full home stands beside the line. The section Hat wave stays as it is. gates-and-delegation.md, routing-and-contracts.md, scout-and-ticks.md and go-mode.md repeat lane and gate rules in long rows: give each rule one home and point there. The supervisor playbooks hold rights of the owner. AGENTS.block.md and the block in AGENTS.md must stay equal. bee-hive/SKILL.md keeps the names bee-herding and bee-eval-upkeep in the paragraph on skills that only the user starts, and the explicit word of the user wins over the classification. The trial patch is .bee/tmp/ps-input/Beehive-2.142-lean.patch. A seat checked each hunk; its rows are in /srv/ai-workspaces/goglbe/beehive/.bee/mailbox/job-1798729763075-5041-1/report-2.md. Take a hunk by its meaning, and put back each clause that a row names. Follow docs/history/prompt-shrink/writer-card.md in full: it holds what goes, what stays, the bytes that do not change, the proof and the commit. Write your coverage rows in docs/history/prompt-shrink/coverage/ps-2.md. Cell ps-12 regenerates the copies and settles the knowledge concepts, so do neither here. No push, no merge.",
  "must_haves": {
   "why": "Agents pay for this text each time that they load it, and some lines open work that nobody asked for.",
   "out_of_scope": [
    "runtime logic, the release flow and the principle selector",
    "a new test, check, limit or rule",
    "files of a different cell",
    "a merge, a push or a release"
   ],
   "truths": [
    "Each source file of the cell was read one time and has its own coverage row with a reason",
    "Each duty, limit, right, condition and stop of the old text is still said to the same reader",
    "Repeats, general explanations and orders for unneeded work are gone where they stood"
   ],
   "artifacts": [
    {
     "path": "docs/history/prompt-shrink/coverage/ps-2.md",
     "substantive": "one row for each source file"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D9",
    "writer-card.md"
   ],
   "prohibitions": [
    "No gate, proof floor, owner right, status token, schema, placeholder, trigger or heading that is cited changes",
    "No generated copy is edited by hand",
    "No test becomes weaker"
   ],
   "open_choices": []
  },
  "verify": "python3 .bee/spikes/prompt-shrink/compare.py skills/bee-hive packages/bee/LEADER.md packages/bee/AGENTS.block.md packages/bee/AGENTS.windows.md packages/bee/playbooks AGENTS.md CLAUDE.md",
  "behavior_change": true
 },
 {
  "id": "ps-3",
  "feature": "prompt-shrink",
  "title": "Shrink the agent text that Rust builds",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [],
  "decisions": [
   "D1",
   "D2",
   "D3",
   "D4",
   "D5",
   "D6",
   "D7",
   "D8"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/herding/mailbox.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs",
   "packages/bee-rs/crates/bee/src/hooks/compaction.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_close/nudges.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_close/obligations.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_init.rs",
   "packages/bee-rs/crates/bee/src/hooks/prompt_context.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/prompt.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs",
   "packages/bee-rs/crates/bee/src/verbs/lead_group.rs",
   "packages/bee-rs/crates/bee/src/herding/run.rs",
   "packages/bee-rs/crates/bee/src/onboard/templates.rs",
   "docs/history/prompt-shrink/coverage/ps-3.md"
  ],
  "read_first": [
   "docs/history/prompt-shrink/CONTEXT.md",
   "docs/history/prompt-shrink/writer-card.md",
   "docs/history/prompt-shrink/hat-synthesis.md",
   "/srv/ai-workspaces/goglbe/beehive/.bee/mailbox/job-1798729763075-5041-1/report-1.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "regen_obligation_ack": "wave-barrier",
  "action": "Change only the words inside string literals that an agent reads as a brief or an instruction. No condition, order of parts, name, format argument, schema key or parsed literal changes. (1) mailbox.rs render_brief goes with each herded job: it explains `temp file, then rename` three times and `report first, result last` two times. Say the write rule one time, before its first use, and keep each exact path pair, the ack as the first step, report first and result last, the rule that a stale report is not read, the statement that the result file is the done signal, the note command, each schema and the field meanings. The variants read-only, write, with question and with expertise stay complete. (2) In the other files read the text for the session start, the compaction, the Stop reminders, the lane mail, the design preamble and the worker brief of the run verb. Cut a repeat inside one message; keep each remedy, command, id and number. deployment_prompt and the principle lines stay as they are (D4). A file with nothing to cut gets a coverage row that says so. (3) Search packages/bee-rs/crates/bee for a test or a parser that matches a literal before you change it. Print the brief before and after the change in the report for one read-only and one write job. Follow docs/history/prompt-shrink/writer-card.md in full: it holds what goes, what stays, the bytes that do not change, the proof and the commit. Write your coverage rows in docs/history/prompt-shrink/coverage/ps-3.md. Cell ps-12 regenerates the copies and settles the knowledge concepts, so do neither here. No push, no merge.",
  "must_haves": {
   "why": "Agents pay for this text each time that they load it, and some lines open work that nobody asked for.",
   "out_of_scope": [
    "runtime logic, the release flow and the principle selector",
    "a new test, check, limit or rule",
    "files of a different cell",
    "a merge, a push or a release"
   ],
   "truths": [
    "Each source file of the cell was read one time and has its own coverage row with a reason",
    "Each duty, limit, right, condition and stop of the old text is still said to the same reader",
    "Repeats, general explanations and orders for unneeded work are gone where they stood"
   ],
   "artifacts": [
    {
     "path": "docs/history/prompt-shrink/coverage/ps-3.md",
     "substantive": "one row for each source file"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D9",
    "writer-card.md"
   ],
   "prohibitions": [
    "No gate, proof floor, owner right, status token, schema, placeholder, trigger or heading that is cited changes",
    "No generated copy is edited by hand",
    "No test becomes weaker"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test instruction_laws --test repository_text_rules --test agent_text_unhobbled",
  "behavior_change": true
 },
 {
  "id": "ps-4",
  "feature": "prompt-shrink",
  "title": "Shrink the swarming, TDD and capturing skills",
  "lane": "high-risk",
  "role": "docs",
  "status": "open",
  "deps": [],
  "decisions": [
   "D1",
   "D2",
   "D3",
   "D4",
   "D5",
   "D6",
   "D7",
   "D8"
  ],
  "files": [
   "skills/bee-swarming/SKILL.md",
   "skills/bee-swarming/references/swarming-reference.md",
   "skills/bee-swarming/references/provenance.md",
   "skills/bee-tdd/**",
   "skills/bee-capturing/**",
   "skills/bee-recall/**",
   "docs/history/prompt-shrink/coverage/ps-4.md"
  ],
  "read_first": [
   "docs/history/prompt-shrink/CONTEXT.md",
   "docs/history/prompt-shrink/writer-card.md",
   "docs/history/prompt-shrink/hat-synthesis.md",
   "/srv/ai-workspaces/goglbe/beehive/.bee/mailbox/job-1798729763075-5041-1/report-2.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "regen_obligation_ack": "wave-barrier",
  "action": "swarming-reference.md is the longest reference: remove rules that swarming SKILL.md, gates-and-delegation.md or worker-cell.md already give to the same reader, and leave a pointer. The judge table has its home in gates-and-delegation.md. critical_signatures.rs pins a quote near line 87 of swarming-reference.md (\"**Assign and claim first.**\"); keep the quote, and name its new line in `found` when it moves. `Doors are never waived` and `never re-run a recorded proof` stay. The duties of bee-capturing, also the diagram rule and the capture line, stay. The trial patch is .bee/tmp/ps-input/Beehive-2.142-lean.patch. A seat checked each hunk; its rows are in /srv/ai-workspaces/goglbe/beehive/.bee/mailbox/job-1798729763075-5041-1/report-2.md. Take a hunk by its meaning, and put back each clause that a row names. Follow docs/history/prompt-shrink/writer-card.md in full: it holds what goes, what stays, the bytes that do not change, the proof and the commit. Write your coverage rows in docs/history/prompt-shrink/coverage/ps-4.md. Cell ps-12 regenerates the copies and settles the knowledge concepts, so do neither here. No push, no merge.",
  "must_haves": {
   "why": "Agents pay for this text each time that they load it, and some lines open work that nobody asked for.",
   "out_of_scope": [
    "runtime logic, the release flow and the principle selector",
    "a new test, check, limit or rule",
    "files of a different cell",
    "a merge, a push or a release"
   ],
   "truths": [
    "Each source file of the cell was read one time and has its own coverage row with a reason",
    "Each duty, limit, right, condition and stop of the old text is still said to the same reader",
    "Repeats, general explanations and orders for unneeded work are gone where they stood"
   ],
   "artifacts": [
    {
     "path": "docs/history/prompt-shrink/coverage/ps-4.md",
     "substantive": "one row for each source file"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D9",
    "writer-card.md"
   ],
   "prohibitions": [
    "No gate, proof floor, owner right, status token, schema, placeholder, trigger or heading that is cited changes",
    "No generated copy is edited by hand",
    "No test becomes weaker"
   ],
   "open_choices": []
  },
  "verify": "python3 .bee/spikes/prompt-shrink/compare.py skills/bee-swarming/SKILL.md skills/bee-swarming/references/swarming-reference.md skills/bee-swarming/references/provenance.md skills/bee-tdd skills/bee-capturing skills/bee-recall",
  "behavior_change": true
 },
 {
  "id": "ps-5",
  "feature": "prompt-shrink",
  "title": "Shrink the planning and shaping skills",
  "lane": "high-risk",
  "role": "docs",
  "status": "open",
  "deps": [],
  "decisions": [
   "D1",
   "D2",
   "D3",
   "D4",
   "D5",
   "D6",
   "D7",
   "D8"
  ],
  "files": [
   "skills/bee-planning/SKILL.md",
   "skills/bee-planning/references/**",
   "skills/bee-shaping/**",
   "docs/history/prompt-shrink/coverage/ps-5.md"
  ],
  "read_first": [
   "docs/history/prompt-shrink/CONTEXT.md",
   "docs/history/prompt-shrink/writer-card.md",
   "docs/history/prompt-shrink/hat-synthesis.md",
   "/srv/ai-workspaces/goglbe/beehive/.bee/mailbox/job-1798729763075-5041-1/report-2.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "regen_obligation_ack": "wave-barrier",
  "action": "The hat rule in planning stays a pointer to `Hat wave`; move it to the start of the Shape section, because the hats come before the choice of a shape, and copy no procedure. The research trigger becomes: dispatch bee-researching when the user asks, when the territory is unfamiliar, or when approaches lead to different results and the repository has no pattern; else use the pattern. cells.md and plan-artifact.md hold schemas, the claims table and allowlisted lines that stay. Keep the definition of a novel surface and `cheaply`. The trial patch is .bee/tmp/ps-input/Beehive-2.142-lean.patch. A seat checked each hunk; its rows are in /srv/ai-workspaces/goglbe/beehive/.bee/mailbox/job-1798729763075-5041-1/report-2.md. Take a hunk by its meaning, and put back each clause that a row names. Follow docs/history/prompt-shrink/writer-card.md in full: it holds what goes, what stays, the bytes that do not change, the proof and the commit. Write your coverage rows in docs/history/prompt-shrink/coverage/ps-5.md. Cell ps-12 regenerates the copies and settles the knowledge concepts, so do neither here. No push, no merge.",
  "must_haves": {
   "why": "Agents pay for this text each time that they load it, and some lines open work that nobody asked for.",
   "out_of_scope": [
    "runtime logic, the release flow and the principle selector",
    "a new test, check, limit or rule",
    "files of a different cell",
    "a merge, a push or a release"
   ],
   "truths": [
    "Each source file of the cell was read one time and has its own coverage row with a reason",
    "Each duty, limit, right, condition and stop of the old text is still said to the same reader",
    "Repeats, general explanations and orders for unneeded work are gone where they stood"
   ],
   "artifacts": [
    {
     "path": "docs/history/prompt-shrink/coverage/ps-5.md",
     "substantive": "one row for each source file"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D9",
    "writer-card.md"
   ],
   "prohibitions": [
    "No gate, proof floor, owner right, status token, schema, placeholder, trigger or heading that is cited changes",
    "No generated copy is edited by hand",
    "No test becomes weaker"
   ],
   "open_choices": []
  },
  "verify": "python3 .bee/spikes/prompt-shrink/compare.py skills/bee-planning/SKILL.md skills/bee-planning/references skills/bee-shaping",
  "behavior_change": true
 },
 {
  "id": "ps-6",
  "feature": "prompt-shrink",
  "title": "Shrink the planning playbooks",
  "lane": "high-risk",
  "role": "docs",
  "status": "open",
  "deps": [],
  "decisions": [
   "D1",
   "D2",
   "D3",
   "D4",
   "D5",
   "D6",
   "D7",
   "D8"
  ],
  "files": [
   "skills/bee-planning/playbooks/**",
   "docs/history/prompt-shrink/coverage/ps-6.md"
  ],
  "read_first": [
   "docs/history/prompt-shrink/CONTEXT.md",
   "docs/history/prompt-shrink/writer-card.md",
   "docs/history/prompt-shrink/hat-synthesis.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "regen_obligation_ack": "wave-barrier",
  "action": "Nine class pages and their situations are compiled into the program; the class line formats stay. The session playbooks (orchestrate, babysit, the autopilots, shipping, opening a PR) repeat rules of the leader text and of each other: give each rule one home and point there. Remove general craft advice that gives no step. Keep spike limits, stop conditions and what each playbook delivers. Follow docs/history/prompt-shrink/writer-card.md in full: it holds what goes, what stays, the bytes that do not change, the proof and the commit. Write your coverage rows in docs/history/prompt-shrink/coverage/ps-6.md. Cell ps-12 regenerates the copies and settles the knowledge concepts, so do neither here. No push, no merge.",
  "must_haves": {
   "why": "Agents pay for this text each time that they load it, and some lines open work that nobody asked for.",
   "out_of_scope": [
    "runtime logic, the release flow and the principle selector",
    "a new test, check, limit or rule",
    "files of a different cell",
    "a merge, a push or a release"
   ],
   "truths": [
    "Each source file of the cell was read one time and has its own coverage row with a reason",
    "Each duty, limit, right, condition and stop of the old text is still said to the same reader",
    "Repeats, general explanations and orders for unneeded work are gone where they stood"
   ],
   "artifacts": [
    {
     "path": "docs/history/prompt-shrink/coverage/ps-6.md",
     "substantive": "one row for each source file"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D9",
    "writer-card.md"
   ],
   "prohibitions": [
    "No gate, proof floor, owner right, status token, schema, placeholder, trigger or heading that is cited changes",
    "No generated copy is edited by hand",
    "No test becomes weaker"
   ],
   "open_choices": []
  },
  "verify": "python3 .bee/spikes/prompt-shrink/compare.py skills/bee-planning/playbooks",
  "behavior_change": true
 },
 {
  "id": "ps-7",
  "feature": "prompt-shrink",
  "title": "Shrink the herding skills",
  "lane": "high-risk",
  "role": "docs",
  "status": "open",
  "deps": [],
  "decisions": [
   "D1",
   "D2",
   "D3",
   "D4",
   "D5",
   "D6",
   "D7",
   "D8"
  ],
  "files": [
   "skills/bee-herding/**",
   "skills/bee-herdr/**",
   "docs/history/prompt-shrink/coverage/ps-7.md"
  ],
  "read_first": [
   "docs/history/prompt-shrink/CONTEXT.md",
   "docs/history/prompt-shrink/writer-card.md",
   "docs/history/prompt-shrink/hat-synthesis.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "regen_obligation_ack": "wave-barrier",
  "action": "These texts hold safety limits for unattended runs. The role prompts start cold processes and read no other file first, so their repeats stay. operational-invariants.md, spawn-proof.md, role-dispatch-spawn.md and README.md hold history and repeats that a reader of the same page gets two times: remove those. When a sentence is the record of a failure that explains a limit, keep the limit and one short reason. Follow docs/history/prompt-shrink/writer-card.md in full: it holds what goes, what stays, the bytes that do not change, the proof and the commit. Write your coverage rows in docs/history/prompt-shrink/coverage/ps-7.md. Cell ps-12 regenerates the copies and settles the knowledge concepts, so do neither here. No push, no merge.",
  "must_haves": {
   "why": "Agents pay for this text each time that they load it, and some lines open work that nobody asked for.",
   "out_of_scope": [
    "runtime logic, the release flow and the principle selector",
    "a new test, check, limit or rule",
    "files of a different cell",
    "a merge, a push or a release"
   ],
   "truths": [
    "Each source file of the cell was read one time and has its own coverage row with a reason",
    "Each duty, limit, right, condition and stop of the old text is still said to the same reader",
    "Repeats, general explanations and orders for unneeded work are gone where they stood"
   ],
   "artifacts": [
    {
     "path": "docs/history/prompt-shrink/coverage/ps-7.md",
     "substantive": "one row for each source file"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D9",
    "writer-card.md"
   ],
   "prohibitions": [
    "No gate, proof floor, owner right, status token, schema, placeholder, trigger or heading that is cited changes",
    "No generated copy is edited by hand",
    "No test becomes weaker"
   ],
   "open_choices": []
  },
  "verify": "python3 .bee/spikes/prompt-shrink/compare.py skills/bee-herding skills/bee-herdr",
  "behavior_change": true
 },
 {
  "id": "ps-8",
  "feature": "prompt-shrink",
  "title": "Shrink the craft skills",
  "lane": "high-risk",
  "role": "docs",
  "status": "open",
  "deps": [],
  "decisions": [
   "D1",
   "D2",
   "D3",
   "D4",
   "D5",
   "D6",
   "D7",
   "D8"
  ],
  "files": [
   "skills/bee-architect/**",
   "skills/bee-arena/**",
   "skills/bee-blast-radius/**",
   "skills/bee-fanout/**",
   "skills/bee-figure-it-out/**",
   "skills/bee-interrogate/**",
   "skills/bee-how/**",
   "skills/bee-why/**",
   "skills/bee-teach/**",
   "skills/bee-show-me-your-work/**",
   "skills/bee-comment-review/**",
   "skills/bee-technical-writing/**",
   "skills/bee-unslop/**",
   "skills/bee-writing-skills/**",
   "docs/history/prompt-shrink/coverage/ps-8.md"
  ],
  "read_first": [
   "docs/history/prompt-shrink/CONTEXT.md",
   "docs/history/prompt-shrink/writer-card.md",
   "docs/history/prompt-shrink/hat-synthesis.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "regen_obligation_ack": "wave-barrier",
  "action": "bee-comment-review holds allowlisted full lines that stay. Skills that name a skill that only the user starts keep that name. Reviewer prompts go out alone, so they stay whole. Keep the conditions that need an ask of the owner. Follow docs/history/prompt-shrink/writer-card.md in full: it holds what goes, what stays, the bytes that do not change, the proof and the commit. Write your coverage rows in docs/history/prompt-shrink/coverage/ps-8.md. Cell ps-12 regenerates the copies and settles the knowledge concepts, so do neither here. No push, no merge.",
  "must_haves": {
   "why": "Agents pay for this text each time that they load it, and some lines open work that nobody asked for.",
   "out_of_scope": [
    "runtime logic, the release flow and the principle selector",
    "a new test, check, limit or rule",
    "files of a different cell",
    "a merge, a push or a release"
   ],
   "truths": [
    "Each source file of the cell was read one time and has its own coverage row with a reason",
    "Each duty, limit, right, condition and stop of the old text is still said to the same reader",
    "Repeats, general explanations and orders for unneeded work are gone where they stood"
   ],
   "artifacts": [
    {
     "path": "docs/history/prompt-shrink/coverage/ps-8.md",
     "substantive": "one row for each source file"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D9",
    "writer-card.md"
   ],
   "prohibitions": [
    "No gate, proof floor, owner right, status token, schema, placeholder, trigger or heading that is cited changes",
    "No generated copy is edited by hand",
    "No test becomes weaker"
   ],
   "open_choices": []
  },
  "verify": "python3 .bee/spikes/prompt-shrink/compare.py skills/bee-architect skills/bee-arena skills/bee-blast-radius skills/bee-fanout skills/bee-figure-it-out skills/bee-interrogate skills/bee-how skills/bee-why skills/bee-teach skills/bee-show-me-your-work skills/bee-comment-review skills/bee-technical-writing skills/bee-unslop skills/bee-writing-skills",
  "behavior_change": true
 },
 {
  "id": "ps-9",
  "feature": "prompt-shrink",
  "title": "Shrink the upkeep, review and research skills",
  "lane": "high-risk",
  "role": "docs",
  "status": "open",
  "deps": [],
  "decisions": [
   "D1",
   "D2",
   "D3",
   "D4",
   "D5",
   "D6",
   "D7",
   "D8"
  ],
  "files": [
   "skills/bee-curating/**",
   "skills/bee-deep-verify/**",
   "skills/bee-deploying/**",
   "skills/bee-eval-upkeep/**",
   "skills/bee-evolving/**",
   "skills/bee-formal-upkeep/**",
   "skills/bee-formal-verifying/**",
   "skills/bee-grooming/**",
   "skills/bee-knowledge-setup/**",
   "skills/bee-knowledge-upkeep/**",
   "skills/bee-reflect/**",
   "skills/bee-researching/**",
   "skills/bee-reviewing/**",
   "skills/bee-verifying/**",
   "skills/bee-verify-upkeep/**",
   "skills/bee-wayfinding/**",
   "docs/history/prompt-shrink/coverage/ps-9.md"
  ],
  "read_first": [
   "docs/history/prompt-shrink/CONTEXT.md",
   "docs/history/prompt-shrink/writer-card.md",
   "docs/history/prompt-shrink/hat-synthesis.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "regen_obligation_ack": "wave-barrier",
  "action": "Most of these load seldom: fix wrong, double and work-making text, and keep the rest with a reason. The reflect reviewers go out alone, so their repeats stay. bee-researching/references/provenance.md is a live procedure. The trigger of bee-researching in its own text agrees with this: the user asks, the territory is unfamiliar, or approaches lead to different results and the repository has no pattern. Follow docs/history/prompt-shrink/writer-card.md in full: it holds what goes, what stays, the bytes that do not change, the proof and the commit. Write your coverage rows in docs/history/prompt-shrink/coverage/ps-9.md. Cell ps-12 regenerates the copies and settles the knowledge concepts, so do neither here. No push, no merge.",
  "must_haves": {
   "why": "Agents pay for this text each time that they load it, and some lines open work that nobody asked for.",
   "out_of_scope": [
    "runtime logic, the release flow and the principle selector",
    "a new test, check, limit or rule",
    "files of a different cell",
    "a merge, a push or a release"
   ],
   "truths": [
    "Each source file of the cell was read one time and has its own coverage row with a reason",
    "Each duty, limit, right, condition and stop of the old text is still said to the same reader",
    "Repeats, general explanations and orders for unneeded work are gone where they stood"
   ],
   "artifacts": [
    {
     "path": "docs/history/prompt-shrink/coverage/ps-9.md",
     "substantive": "one row for each source file"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D9",
    "writer-card.md"
   ],
   "prohibitions": [
    "No gate, proof floor, owner right, status token, schema, placeholder, trigger or heading that is cited changes",
    "No generated copy is edited by hand",
    "No test becomes weaker"
   ],
   "open_choices": []
  },
  "verify": "python3 .bee/spikes/prompt-shrink/compare.py skills/bee-curating skills/bee-deep-verify skills/bee-deploying skills/bee-eval-upkeep skills/bee-evolving skills/bee-formal-upkeep skills/bee-formal-verifying skills/bee-grooming skills/bee-knowledge-setup skills/bee-knowledge-upkeep skills/bee-reflect skills/bee-researching skills/bee-reviewing skills/bee-verifying skills/bee-verify-upkeep skills/bee-wayfinding",
  "behavior_change": true
 },
 {
  "id": "ps-10",
  "feature": "prompt-shrink",
  "title": "Shrink the principles and the guides that they cite",
  "lane": "high-risk",
  "role": "docs",
  "status": "open",
  "deps": [],
  "decisions": [
   "D1",
   "D2",
   "D3",
   "D4",
   "D5",
   "D6",
   "D7",
   "D8"
  ],
  "files": [
   "skills/bee-principle-*",
   "expertise/planning.md",
   "expertise/architecture.md",
   "expertise/tests.md",
   "expertise/tests/**",
   "expertise/thinking.md",
   "expertise/debugging.md",
   "expertise/decisions.md",
   "docs/history/prompt-shrink/coverage/ps-10.md"
  ],
  "read_first": [
   "docs/history/prompt-shrink/CONTEXT.md",
   "docs/history/prompt-shrink/writer-card.md",
   "docs/history/prompt-shrink/hat-synthesis.md",
   "/srv/ai-workspaces/goglbe/beehive/.bee/mailbox/job-1798729763075-5041-1/report-2.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "regen_obligation_ack": "wave-barrier",
  "action": "A principle is short on purpose: the rule, Check, Not when, Why, Depth. Its description line is a trigger and program data and stays. Cut a repeat inside one principle and a passage that its Depth guide says better. Keep each exception. For the guides see the ruling on expertise in hat-synthesis.md: headings, rules, checks and thresholds stay. critical_signatures.rs pins quotes in red-before-green, migrate-callers-then-delete and tests/patterns/proving-the-code-under-test-ran.md: keep the quotes, and name a moved line in `found`. The trial patch is .bee/tmp/ps-input/Beehive-2.142-lean.patch. A seat checked each hunk; its rows are in /srv/ai-workspaces/goglbe/beehive/.bee/mailbox/job-1798729763075-5041-1/report-2.md. Take a hunk by its meaning, and put back each clause that a row names. Follow docs/history/prompt-shrink/writer-card.md in full: it holds what goes, what stays, the bytes that do not change, the proof and the commit. Write your coverage rows in docs/history/prompt-shrink/coverage/ps-10.md. Cell ps-12 regenerates the copies and settles the knowledge concepts, so do neither here. No push, no merge.",
  "must_haves": {
   "why": "Agents pay for this text each time that they load it, and some lines open work that nobody asked for.",
   "out_of_scope": [
    "runtime logic, the release flow and the principle selector",
    "a new test, check, limit or rule",
    "files of a different cell",
    "a merge, a push or a release"
   ],
   "truths": [
    "Each source file of the cell was read one time and has its own coverage row with a reason",
    "Each duty, limit, right, condition and stop of the old text is still said to the same reader",
    "Repeats, general explanations and orders for unneeded work are gone where they stood"
   ],
   "artifacts": [
    {
     "path": "docs/history/prompt-shrink/coverage/ps-10.md",
     "substantive": "one row for each source file"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D9",
    "writer-card.md"
   ],
   "prohibitions": [
    "No gate, proof floor, owner right, status token, schema, placeholder, trigger or heading that is cited changes",
    "No generated copy is edited by hand",
    "No test becomes weaker"
   ],
   "open_choices": []
  },
  "verify": "python3 .bee/spikes/prompt-shrink/compare.py skills/bee-principle-* expertise/planning.md expertise/architecture.md expertise/tests.md expertise/tests expertise/thinking.md expertise/debugging.md expertise/decisions.md",
  "behavior_change": true
 },
 {
  "id": "ps-11",
  "feature": "prompt-shrink",
  "title": "Shrink the other guides and the design text that bee owns",
  "lane": "high-risk",
  "role": "docs",
  "status": "open",
  "deps": [],
  "decisions": [
   "D1",
   "D2",
   "D3",
   "D4",
   "D5",
   "D6",
   "D7",
   "D8"
  ],
  "files": [
   "expertise/INDEX.md",
   "expertise/README.md",
   "expertise/apis.md",
   "expertise/behavior-acceptance.md",
   "expertise/data.md",
   "expertise/documentation.md",
   "expertise/frontend.md",
   "expertise/knowledge/**",
   "expertise/knowledge.md",
   "expertise/merges.md",
   "expertise/operations.md",
   "expertise/performance.md",
   "expertise/review-author.md",
   "expertise/review.md",
   "expertise/security.md",
   "expertise/static-rules.md",
   "packages/bee/design/**",
   "docs/history/prompt-shrink/coverage/ps-11.md"
  ],
  "read_first": [
   "docs/history/prompt-shrink/CONTEXT.md",
   "docs/history/prompt-shrink/writer-card.md",
   "docs/history/prompt-shrink/hat-synthesis.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "regen_obligation_ack": "wave-barrier",
  "action": "See the ruling on expertise in hat-synthesis.md: headings, rules, checks and thresholds stay. review.md loads several times in each review and gains most; keep its CRUD Lifecycle check and Claims-table audit whole. behavior-acceptance.md is the home of the check limits. instruction_laws.rs pins strings in static-rules.md. In packages/bee/design read only the six bee-design*/SKILL.md files and the .md files in additions/; scripts/sync-design-os.sh overwrites all other files, so they get one common coverage row. Run compare.py also on the design files that you change. Follow docs/history/prompt-shrink/writer-card.md in full: it holds what goes, what stays, the bytes that do not change, the proof and the commit. Write your coverage rows in docs/history/prompt-shrink/coverage/ps-11.md. Cell ps-12 regenerates the copies and settles the knowledge concepts, so do neither here. No push, no merge.",
  "must_haves": {
   "why": "Agents pay for this text each time that they load it, and some lines open work that nobody asked for.",
   "out_of_scope": [
    "runtime logic, the release flow and the principle selector",
    "a new test, check, limit or rule",
    "files of a different cell",
    "a merge, a push or a release"
   ],
   "truths": [
    "Each source file of the cell was read one time and has its own coverage row with a reason",
    "Each duty, limit, right, condition and stop of the old text is still said to the same reader",
    "Repeats, general explanations and orders for unneeded work are gone where they stood"
   ],
   "artifacts": [
    {
     "path": "docs/history/prompt-shrink/coverage/ps-11.md",
     "substantive": "one row for each source file"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D9",
    "writer-card.md"
   ],
   "prohibitions": [
    "No gate, proof floor, owner right, status token, schema, placeholder, trigger or heading that is cited changes",
    "No generated copy is edited by hand",
    "No test becomes weaker"
   ],
   "open_choices": []
  },
  "verify": "python3 .bee/spikes/prompt-shrink/compare.py expertise packages/bee/design",
  "behavior_change": true
 },
 {
  "id": "ps-12",
  "feature": "prompt-shrink",
  "title": "Regenerate the copies and settle pins, knowledge and coverage",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "ps-1",
   "ps-2",
   "ps-3",
   "ps-4",
   "ps-5",
   "ps-6",
   "ps-7",
   "ps-8",
   "ps-9",
   "ps-10",
   "ps-11"
  ],
  "decisions": [
   "D1",
   "D2",
   "D3",
   "D4",
   "D5",
   "D6",
   "D7",
   "D8"
  ],
  "files": [
   ".bee/LEADER.md",
   ".bee/playbooks/**",
   ".bee/expertise/**",
   ".bee/onboarding.json",
   ".bee/bin/prompts/**",
   ".agents/**",
   ".claude-plugin/**",
   ".claude/**",
   ".codex-plugin/**",
   ".codex/**",
   ".pi/**",
   "docs/history/codex-harness-hardening/release-manifest.json",
   "docs/knowledge/**",
   "packages/bee-rs/crates/bee/tests/**",
   "skills/**",
   "packages/bee/**",
   "expertise/**",
   "docs/history/prompt-shrink/coverage.md",
   "docs/history/prompt-shrink/coverage/**"
  ],
  "read_first": [
   "docs/history/prompt-shrink/CONTEXT.md",
   "docs/history/prompt-shrink/writer-card.md",
   "docs/history/prompt-shrink/hat-synthesis.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "regen_obligation_ack": "wave-barrier",
  "action": "All writers are done. (1) Build and run the generator one time: `bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- dev regen` from this worktree. Under .claude/skills commit only files that git tracks already, restore tracked files that the change did not need with `git restore <path>`, and leave untracked ones out. (2) Run the contract tests of the verify command. Repair a dead pointer or a lost literal in the source text, and run the generator again after a source repair. A line number or a list row that points at moved text goes to the new place; make no pin weaker and add no test. (3) Search prompts, agent templates, expertise, the five playbooks and the Rust strings that pointer_integrity does not read for a cited file or heading that does not exist, and repair each. (4) Knowledge: run `.bee/bin/bee knowledge check --json`; for each concept that a changed file anchors, correct a sentence that is now wrong, or confirm it with `.bee/bin/bee knowledge confirm --id <id>` after you read it. In prompt-writing-standard.md add, short, two lessons that this feature saw: judge a repeat by its reader and transport; the five habits that lose a rule. (5) Write docs/history/prompt-shrink/coverage.md: one table by group (prompts, Rust text, agent templates, leader text and playbooks, skills, references, principles, planning playbooks, expertise, design) with files read, changed, kept, words before and after from compare.py, and a link to the rows in coverage/. Each file of the 234 has a row; name a gap and close it by reading the file. (6) Commit all of it. MACHINE POLICY: remove single files by explicit path only, never a folder.",
  "must_haves": {
   "why": "Agents pay for this text each time that they load it, and some lines open work that nobody asked for.",
   "out_of_scope": [
    "runtime logic, the release flow and the principle selector",
    "a new test, check, limit or rule",
    "files of a different cell",
    "a merge, a push or a release"
   ],
   "truths": [
    "The generated copies equal a fresh run of the generator",
    "The contract tests that read this text pass",
    "No text cites a file or heading that does not exist",
    "coverage.md accounts for each of the 234 inventory files, the Rust text and the design text"
   ],
   "artifacts": [
    {
     "path": "docs/history/prompt-shrink/coverage.md",
     "substantive": "numbers and a reason for each group"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D9",
    "writer-card.md"
   ],
   "prohibitions": [
    "No gate, proof floor, owner right, status token, schema, placeholder, trigger or heading that is cited changes",
    "No generated copy is edited by hand",
    "No test becomes weaker"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test pointer_integrity --test agent_text_unhobbled --test rule_index_parity --test principle_index_parity --test class_playbook_parity --test skill_command_refs --test critical_signatures --test instruction_laws --test verb_doctrine_home --test skill_triggers --test repository_text_rules --test agents_block_render_parity --test knowledge_ratchet --test route_class_parity --test specs_fence",
  "behavior_change": false
 },
 {
  "id": "ps-13",
  "feature": "prompt-shrink",
  "title": "Prove that no duty was lost and that the prompts render",
  "lane": "high-risk",
  "role": "test",
  "status": "open",
  "deps": [
   "ps-1",
   "ps-2",
   "ps-3",
   "ps-4",
   "ps-5",
   "ps-6",
   "ps-7",
   "ps-8",
   "ps-9",
   "ps-10",
   "ps-11",
   "ps-12"
  ],
  "decisions": [
   "D1",
   "D3",
   "D4",
   "D5",
   "D7",
   "D8"
  ],
  "files": [
   "docs/history/prompt-shrink/reports/**"
  ],
  "read_first": [
   "docs/history/prompt-shrink/CONTEXT.md",
   "docs/history/prompt-shrink/writer-card.md",
   "docs/history/prompt-shrink/hat-synthesis.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "regen_obligation_ack": "wave-barrier",
  "action": "You wrote none of this text. Limits: each criterion has one plain check, and a rare small case opens nothing. (1) Read the removed lines of `git diff 9f253eb96 -- skills packages/bee expertise packages/bee-rs AGENTS.md CLAUDE.md` one time (sources only, not the generated trees). For each duty, limit, right, condition or stop in them, see that the same reader still gets it. Use the rows of /srv/ai-workspaces/goglbe/beehive/.bee/mailbox/job-1798729763075-5041-1/report-2.md and the keep-list in report-1 of the same folder for the first ten files. A lost one is a finding with file, old words, reader and effect. (2) Render with the program built from this worktree: `dev render-prompt` or a `dispatch prepare` payload in one temporary project for: worker native code, worker native test, worker herding code, worker herding test, advisor with a hat seat, reviewer, gather, and the herding brief read-only and write. Look for a left placeholder or `{{#if}}`, and for the parts that each reader needs. (3) Hats: `Hat wave` in gates-and-delegation.md is unchanged against the base; planning, shaping, LEADER.md, the advisor prompt and the gate and Stop texts lead there; the order is sketch, seats in parallel with one answer each, the leader decides. In the temporary project show that the high-risk gate still refuses without a consult and names the hats. (4) No runtime change: in the Rust diff only string literals, and pins that follow moved text, differ. scripts/ and the principle selector are unchanged. (5) Run `.bee/bin/bee test --affected --base 9f253eb96` one time on the committed head and reuse its record. Use one temporary project for all; no large repository and no benchmark. Edit no product text: a finding that blocks returns [BLOCKED] with its evidence. Write the result in docs/history/prompt-shrink/reports/proof.md, and give one judge block for each cell ps-1 to ps-12.",
  "must_haves": {
   "why": "Agents pay for this text each time that they load it, and some lines open work that nobody asked for.",
   "out_of_scope": [
    "runtime logic, the release flow and the principle selector",
    "a new test, check, limit or rule",
    "files of a different cell",
    "a merge, a push or a release"
   ],
   "truths": [
    "Each removed duty, limit, right, condition or stop is still said to the same reader",
    "Each prompt renders for its role and transport with no left placeholder",
    "The hat order and its single home are as before, and the gate still asks for the consult",
    "Only words changed in the Rust sources",
    "The affected checks pass on the committed head"
   ],
   "artifacts": [
    {
     "path": "docs/history/prompt-shrink/reports/proof.md",
     "substantive": "what ran, what it showed and what stays unverified"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D9",
    "writer-card.md"
   ],
   "prohibitions": [
    "No gate, proof floor, owner right, status token, schema, placeholder, trigger or heading that is cited changes",
    "No generated copy is edited by hand",
    "No test becomes weaker"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test pointer_integrity --test agent_text_unhobbled --test rule_index_parity",
  "behavior_change": false
 }
]
```

## Test matrix

| Criterion | Check | Pass when |
|---|---|---|
| Each source file was read | rows in coverage/ against the inventory | no file without a row |
| Each prompt renders | render for role and transport | no `{{` is left |
| Hats as before | diff of the section and a gate refusal in one temporary project | the diff is empty and the refusal names the hats |
| Nothing is lost | one read of the removed lines | no open finding |
| Contract tests | `bee test --affected --base 9f253eb96` | green |

## Open Questions

- The effect on tokens and speed in real work is not measured. D8 forbids a wide benchmark.

## Out of scope

The `--wait-ci` flag in the release brief, the principle selector, and the files that the design sync overwrites.
