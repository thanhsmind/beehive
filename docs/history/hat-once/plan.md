---
artifact_contract: bee-plan/v2
mode: high-risk
---

# Plan: hats once, and no principle roll call

## Summary

A cell closes on its proof. Nobody must say which principle they used. For high-risk or unclear large work the leader writes a sketch, asks the hats one time, and then decides alone. The gate and the hooks point to that one round and to a record on the final plan.

Mode: `high-risk` — 4 risk flags: public-contracts, covered-contract-change, multi-domain, proof-weakening.
Why this is the least workflow that protects the work: the change removes a cap refusal and edits the text that leads to a consult, so a second person proves that proof and gate still hold.
Playbook: skills/bee-planning/playbooks/feature/feature.md.
Hats: five of five answered one time on the sketch, before this plan. See `hat-synthesis.md`.

## Requirements (from CONTEXT.md)

- D1: no duty to name a principle. Cells: hatonce-1, hatonce-3
- D2: proof stays strict. Cells: hatonce-1, hatonce-3
- D3: silent is not none. Cells: hatonce-1, hatonce-3
- D4: hats after the sketch. Cells: hatonce-2
- D5: when they open. Cells: hatonce-2
- D6: the hats are the consult. Cells: hatonce-2, hatonce-3
- D7: no other round by itself. Cells: hatonce-2
- D8: spike, test and stop limits. Cells: hatonce-2
- D9: gate conditions stay. Cells: hatonce-2, hatonce-3
- D10: two commits. Cells: hatonce-1, hatonce-2, hatonce-3

## Load-bearing claims

A `read` row quotes the line at its anchor.

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | One place refuses a silent principle answer. | read | packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs:525 | principles_used_answer == PrinciplesUsedAnswer::Silent && prepare_put_in_principles_arm(root, id) |
| 2 | The proof floor is separate code. | read | packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs:515 | proof_clears_floor(root, Some(cell_feature), floor, &proof_result, &proof_reason) |
| 3 | The trace already keeps an explicit none apart from silence. | read | packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs:793 | trace.insert("no_principles_used".into(), Value::Bool(true)); |
| 4 | The report calls a principle never used without looking for silence. | read | packages/bee-rs/crates/bee/src/verbs/knowledge/report.rs:561 | if given > 0 && used == 0 && id.starts_with(PRINCIPLE_ID_PREFIX) { |
| 5 | The gate text sends the leader to one advisor. | read | packages/bee-rs/crates/bee/src/verbs/state_group/set_gate.rs:645 | FIX: resolve the advisor from config (team.<runtime>.advisor) |
| 6 | The Stop text orders five runs for every stale ref. | read | packages/bee-rs/crates/bee/src/hooks/session_close/obligations.rs:265 | Run the plan-step hat wave now: 5 runs |
| 7 | A ref binds to the newest decision of the whole store. | read | packages/bee-rs/crates/bee/src/verbs/state_group/advisor_ref.rs:99 | let newest_decision_id = match active_decisions(root, false) { |

## Discovery

`advisor-ref record` takes any readable digest and stamps the anchors itself, so a second record on the final plan needs no new code. No test covers the cap answer, the gate text or the hook texts.

## Approach

Part A removes code and orders. It adds only the silent count in the report. Part B rewrites one page, turns the other pages into pointers, and changes three Rust texts. Rejected: a new field that marks a hat consult, because D9 keeps the gate conditions. Rejected: a rewrite of the blind-lane procedure, because only its opening rule is wrong.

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
   "reason": "hatonce-1 and hatonce-2 change Rust texts and rules."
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
   "reason": "hatonce-3 proves the result with the real program."
  },
  {
   "stage": "no-docs",
   "classification": "not-applicable",
   "role": "docs",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-deploy",
   "classification": "not-applicable",
   "role": "deploy",
   "reason": "The owner did not approve a release for this job."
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
   "reason": "Independent review is user-invoked."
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
| A cell without proof passes | handlers_close.rs | The floor is separate code; hatonce-3 sends a cap with a principle and no proof |
| One old advisor stands in for five hats | the new texts | The texts name the seats and the scope; bee cannot check it, and the owner hears this limit |
| A second round comes back | obligations.rs, set_gate.rs | hatonce-3 edits the plan after a record and reads the text |
| The plan audit loses its owner | plan-artifact.md | The self-check of the leader owns it |
| A and B do not come apart | LEADER.md, generated copies | hatonce-3 tries each undo; generated files come from `bee dev regen` |

## Shape

hatonce-1, then hatonce-2, then hatonce-3. The first two share LEADER.md, routing-and-contracts.md and the generated copies, so they do not run together.

## Cells — current slice (preview)

```json
[
 {
  "id": "hatonce-1",
  "feature": "hat-once",
  "title": "Close a cell on its proof without a principle answer",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [],
  "decisions": [
   "D1",
   "D2",
   "D3",
   "D10"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_close/claims.rs",
   "packages/bee-rs/crates/bee/src/herding/run.rs",
   "packages/bee-rs/crates/bee/src/principles.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs",
   "packages/bee-rs/crates/bee/src/verbs/knowledge/report.rs",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "packages/bee/LEADER.md",
   "packages/bee/playbooks/verb-shapes.md",
   "packages/bee/prompts/worker-cell.md",
   "skills/bee-hive/references/routing-and-contracts.md",
   "skills/bee-swarming/references/execute.md",
   "docs/knowledge/**",
   ".bee/LEADER.md",
   ".bee/playbooks/**",
   ".bee/onboarding.json",
   ".bee/bin/prompts/**",
   ".agents/skills/**",
   ".claude-plugin/**",
   ".claude/skills/**",
   ".codex-plugin/**",
   ".pi/**",
   "docs/history/codex-harness-hardening/release-manifest.json"
  ],
  "read_first": [
   "docs/history/hat-once/CONTEXT.md",
   "docs/history/hat-once/hat-synthesis.md",
   "packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs",
   "packages/bee-rs/crates/bee/src/verbs/knowledge/report.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "regen_obligation_ack": "wave-barrier",
  "action": "Part A. (1) handlers_close.rs: remove the refusal for a silent principle answer (near line 525) and its helper prepare_put_in_principles_arm, whose only caller it is. Keep the flags, the parser, the checks of an answer that somebody gives, and the three trace states: a list, no_principles_used, and nothing for silence. (2) herding/run.rs settle_command: remove the --principle-used hint. (3) claims.rs: remove PRINCIPLE_WARNING, NO_PRINCIPLE_STATEMENTS and the code that only they use; the playbook warning in the same function stays as it is. (4) principles.rs:299 and prepare.rs:1325: keep the header and the class, drop the order to name each principle and the decision; keep `Principles (class=` as the start text. Do not change selection, order, cap, arms or the dispatch log. (5) knowledge/report.rs build_principle_delivery: a cell that is silent is not a cell that used nothing. For the `never_used` list count only given cells whose trace has principles_used or no_principles_used, say in the line how many cells answered, and add the number of silent given cells to the section and the text. Old records keep their meaning. Leave the arm comparison alone. (6) registry_payload.json: the help of principle-used and no-principle-used in both commands says that the answer is optional; edit the source of this payload if one exists. (7) Texts: in packages/bee/LEADER.md rule agents-name-applied-principles cut the duty for orient principles and keep the marker and the duty for spoken rule ids; cut the Principles line in routing-and-contracts.md:193, the order in execute.md:92-95 and 146, and verb-shapes.md:22 (say that the flags are optional); worker-cell.md:154 makes principles_used optional and says to leave it out when there is nothing to say. mailbox.rs stays. (8) Knowledge: update the sentences that state the old duty in router-triage-and-the-agents-md-duplication-boundary.md (rule row and lines 368-371), hook-runtime/overview.md B2b, cells-completion-judge-and-archive.md near 873, the-run-verb-and-worker-outcomes.md near 880 and dispatch.md near 182. Search all live texts for other orders of this kind and list each hit that you left and why. Write prose in ASD-STE100 Simplified Technical English and add no code comment. MACHINE POLICY: remove single files by explicit path only, never a folder, and clean up nothing. Edit sources, then make the generated copies with `bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- dev regen` from this worktree; commit under .claude/skills only files that git already tracks, restore tracked files there that the change did not need with `git restore <path>`, and leave untracked ones uncommitted. Add no test file and no unit test. Do not run the full suite. One commit on wt/hat-once with the cell trailer. No push, no merge. The installed program is still 2.141.0, so its cap can ask for a principle answer: pass --no-principle-used or the real one.",
  "must_haves": {
   "why": "A worker with good proof loses a turn to a formality.",
   "out_of_scope": [
    "phases 2 to 4 of the PRD",
    "a change of how principles are selected or shown",
    "a release, a merge or a push"
   ],
   "truths": [
    "A cap with valid proof and a silent report passes for the arms full, summary and principles",
    "A cap without its proof is refused even when it names a principle",
    "The Stop hook gives no warning for a reply that names no principle, and the playbook warning still works",
    "The knowledge report does not list a principle as never used because of silent cells",
    "A report or flag that names a principle is recorded as before"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D10",
    "hat-synthesis.md"
   ],
   "prohibitions": [
    "No proof check, gate condition or owner stop becomes weaker",
    "No test is skipped or made weaker"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test rule_index_parity --test principle_index_parity --test pointer_integrity --test knowledge_ratchet --test skill_command_refs --test agents_block_render_parity --test agent_text_unhobbled"
 },
 {
  "id": "hatonce-2",
  "feature": "hat-once",
  "title": "Ask the hats once before the solution and lead each reminder there",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "hatonce-1"
  ],
  "decisions": [
   "D4",
   "D5",
   "D6",
   "D7",
   "D8",
   "D9",
   "D10"
  ],
  "files": [
   "skills/bee-hive/references/gates-and-delegation.md",
   "packages/bee-rs/crates/bee/src/verbs/state_group/set_gate.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_close/nudges.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_close/obligations.rs",
   "packages/bee/LEADER.md",
   "packages/bee/prompts/advisor.md",
   "skills/bee-hive/SKILL.md",
   "skills/bee-hive/references/go-mode.md",
   "skills/bee-hive/references/routing-and-contracts.md",
   "skills/bee-planning/**",
   "skills/bee-shaping/SKILL.md",
   "skills/bee-architect/SKILL.md",
   "skills/bee-swarming/SKILL.md",
   "docs/handbook/**",
   "docs/04-skills-spec.md",
   "docs/knowledge/**",
   ".bee/LEADER.md",
   ".bee/playbooks/**",
   ".bee/onboarding.json",
   ".bee/bin/prompts/**",
   ".agents/skills/**",
   ".claude-plugin/**",
   ".claude/skills/**",
   ".codex-plugin/**",
   ".pi/**",
   "docs/history/codex-harness-hardening/release-manifest.json"
  ],
  "read_first": [
   "docs/history/hat-once/PRD.md",
   "docs/history/hat-once/CONTEXT.md",
   "docs/history/hat-once/hat-synthesis.md",
   "skills/bee-hive/references/gates-and-delegation.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "regen_obligation_ack": "wave-barrier",
  "action": "Part B. PRD section 4.5 is the contract; read it in full. (1) gates-and-delegation.md section `Hat wave` is the one home. Rewrite the plan-step part: the leader first writes a sketch (goal, scope, limits, facts, pass criteria, open questions, no favourite solution, no full plan), then opens the seats before it chooses a solution. When: tiny, clear small and simple low-risk standard work gets no wave; the number of files never opens one; standard work with an important trade-off, large work or an unclear method gets three seats; high-risk gets all five, also when the owner approved the scope and under every gate bypass level. All seats get the same sketch and one own question, run in parallel, answer one time, never read each other, write no plan, give out no work and open no spike; nothing to add is a valid answer. The leader alone writes one plan, records in short why it took or dropped an important point, and makes one self-check of the plan. That self-check now owns MANDATE 1 Structure and the claims-table audit, because a sketch has no plan to audit; reword the seat rows so that each seat asks about the sketch. Delete the shuffled scoring of hat answers, the one permitted re-run and the hand-off to blind lanes. Order of the record: the last decisions log, the last plan edit, the advisor ref, the gate. The digest names in its first 500 characters the scope, the seats that answered and the seats that did not. A ref that is old because the plan took in the answers, or because a decision of another lane moved the anchor, is recorded again on the final plan from the same answers. Only an important scope change by the owner opens a new round. No answer at all is no consult: no digest, no record. A prepare record is not an answer. A silent seat is named in the gate message; when proof on a major risk is missing, the dependent part stops and the owner hears it. After an upgrade a fresh old ref stays valid; a stale one that did not come from hats opens the five seats one time. Keep the 10 minute limit, the Pi block and the seat description text. (2) Blind lanes and the pre-Lock critique open only when the owner asks; change only the opening rules (also bee-architect Phase B and design-sketch.md Candidates and its hat paragraph), not the procedure. (3) Remove the second blocker pass and the file-count scaling in plan-artifact.md, routing-and-contracts.md:97-98, go-mode.md, bee-planning/SKILL.md, bee-shaping/SKILL.md, lane-and-working-discipline.md R16b, advisor-protocol/triggers.md and the handbook. These pages point to the home and do not repeat it. (4) set_gate.rs high_risk_advisor_refusal, nudges.rs consult_sentence and obligations.rs message and user_notice: change texts only, never a condition, a key or a kind. One meaning in all three: if the hats already answered for this scope, finish the plan and record their synthesis with `bee state advisor-ref record`, no new run; if no seat answered, run the five hats one time. Say that bee cannot see which one is true. Keep the lane tail and the `No gate was changed` sentence. nudges.rs stops naming `bee decisions log` as the record; remove the false comment above it. The owner notice promises no five new runs. (5) packages/bee/LEADER.md gets one line in `Work`: high-risk or unclear large work asks the hats one time after the sketch and before the solution, the leader decides, home `bee-hive` gates-and-delegation. The size of the file stays near 118 lines. (6) Spike: SKILL.md of bee-planning, go-mode.md, playbooks/spike.md and prototype.md follow PRD 4.5: the four kinds of work, one YES/NO question, a time limit said before, one try, the four results, no follow-up spike for the same question; a prototype that the user asked for stays allowed, but no variant that nobody asked for. (7) Tests and data: one short place in bee-planning (Test scoping in cells.md) states the PRD rule for a new test, the reuse of a valid result, the limit on copied data, and the stop point. The tester rule and the proof floors stay as they are. (8) bee-swarming/SKILL.md:69: remove the promise of `Prove these behaviors:` and `map_action`, because no program text holds them. Search all live texts for sentences that now contradict this, fix them, and list what you left and why. Write prose in ASD-STE100 Simplified Technical English and add no code comment. MACHINE POLICY: remove single files by explicit path only, never a folder, and clean up nothing. Edit sources, then make the generated copies with `bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- dev regen` from this worktree; commit under .claude/skills only files that git already tracks, restore tracked files there that the change did not need with `git restore <path>`, and leave untracked ones uncommitted. Add no test file and no unit test. Do not run the full suite. One commit on wt/hat-once with the cell trailer. No push, no merge. The installed program is still 2.141.0, so its cap can ask for a principle answer: pass --no-principle-used or the real one.",
  "must_haves": {
   "why": "The gate text sends a leader to one advisor and a plan edit sends it round again.",
   "out_of_scope": [
    "phases 2 to 4 of the PRD",
    "a change of how principles are selected or shown",
    "a release, a merge or a push"
   ],
   "truths": [
    "The gate refusal, the bypass text and the Stop text all name the hats and `bee state advisor-ref record`, and none sends the leader to one advisor or to a second run",
    "One page defines when the hats open; no live text opens them by file count or after a finished plan",
    "High-risk work gets five seats also with an approved scope or a gate bypass",
    "No live text opens blind lanes, the pre-Lock critique, a second blocker pass or a follow-up spike without the owner",
    "The gate still refuses a missing or stale ref"
   ],
   "artifacts": [
    {
     "path": "skills/bee-hive/references/gates-and-delegation.md",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D10",
    "hat-synthesis.md"
   ],
   "prohibitions": [
    "No proof check, gate condition or owner stop becomes weaker",
    "No test is skipped or made weaker"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test instruction_laws --test pointer_integrity --test rule_index_parity --test knowledge_ratchet --test skill_command_refs --test verb_doctrine_home --test agents_block_render_parity --test agent_text_unhobbled"
 },
 {
  "id": "hatonce-3",
  "feature": "hat-once",
  "title": "Prove the silent cap, the gate texts and the separate undo",
  "lane": "high-risk",
  "role": "test",
  "status": "open",
  "deps": [
   "hatonce-1",
   "hatonce-2"
  ],
  "decisions": [
   "D1",
   "D2",
   "D3",
   "D6",
   "D9",
   "D10"
  ],
  "files": [
   "docs/history/hat-once/delivery.md"
  ],
  "read_first": [
   "docs/history/hat-once/CONTEXT.md",
   "docs/history/hat-once/hat-synthesis.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "regen_obligation_ack": "wave-barrier",
  "action": "You did not write the code. Build the program of this checkout and work in ONE small throwaway project that you onboard under .bee/tmp/hat-once-proof of this worktree; copy no repo, history, skill set or cache into other places. With the real program show: (a) for a prepare record with principles_arm full, summary and principles, a cap with valid proof and no principle answer passes, and its trace has neither principles_used nor no_principles_used; (b) a cap that names a real principle but has no valid proof is refused; (c) --no-principle-used and --principle-used still record what they did; (d) `bee knowledge report` keeps a silent cell apart from a cell that answered none, and still reads an old record; (e) a high-risk execution gate with no ref is refused and the text leads to the hats; record a ref, edit plan.md, see the refusal again with the text that needs no new run, record the same digest again, and see that the advisor check passes; (f) the Stop hook text for a stale ref and for the bypass, through the real hook command; (g) a reply after `bee orient` that names no principle gives no principle warning, while the playbook warning still appears. Then run `bee test --affected --base main` one time with this program. Then revert hatonce-1 alone and hatonce-2 alone with `git revert --no-commit` in this worktree, one after the other, each followed by `git revert --abort` or a restore of the exact files, and say for each if a source file conflicts; a conflict in a generated file is expected and named as such. Compare the diff with main: name each changed source line that is outside parts A and B. If a check is red, look if it is red on main too. Change no product code and add no test. Write docs/history/hat-once/delivery.md in ASD-STE100 English: what each step showed with the command and its output line, what is not proven (Codex and Windows, real leader behavior, time saved), and the size of the throwaway project. MACHINE POLICY: remove no folder and clean up nothing; report the path of the throwaway project. Commit delivery.md one time with the cell trailer.",
  "must_haves": {
   "why": "No existing check covers the cap, the gate text or the hook text.",
   "out_of_scope": [
    "phases 2 to 4 of the PRD",
    "a change of how principles are selected or shown",
    "a release, a merge or a push"
   ],
   "truths": [
    "Each pass criterion of CONTEXT.md has a command and its output, or is named as not proven",
    "The affected checks pass on the candidate, or each red one is named with its state on main",
    "The undo of A alone and of B alone is tried"
   ],
   "artifacts": [
    {
     "path": "docs/history/hat-once/delivery.md",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D10",
    "hat-synthesis.md"
   ],
   "prohibitions": [
    "No proof check, gate condition or owner stop becomes weaker",
    "No test is skipped or made weaker"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test repository_text_rules"
 }
]
```

| id | title | files | deps | you see | proof |
|---|---|---|---|---|---|
| hatonce-1 | Close a cell on its proof without a principle answer | see the JSON | — | A cap with valid proof and a silent report passes for the arms full, summary and principles | `bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test rule_index_parity --test principle_index_parity --test pointer_integrity --test knowledge_ratchet --test skill_command_refs --test agents_block_render_parity --test agent_text_unhobbled` |
| hatonce-2 | Ask the hats once before the solution and lead each reminder there | see the JSON | hatonce-1 | The gate refusal, the bypass text and the Stop text all name the hats and `bee state advisor-ref record`, and none sends the leader to one advisor or to a second run | `bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test instruction_laws --test pointer_integrity --test rule_index_parity --test knowledge_ratchet --test skill_command_refs --test verb_doctrine_home --test agents_block_render_parity --test agent_text_unhobbled` |
| hatonce-3 | Prove the silent cap, the gate texts and the separate undo | see the JSON | hatonce-1, hatonce-2 | Each pass criterion of CONTEXT.md has a command and its output, or is named as not proven | `bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test repository_text_rules` |

## Test matrix

| Criterion | Check |
|---|---|
| D1, D3 | Pass when a silent cap exits 0 in the three arms and its trace has neither answer key |
| D2 | Pass when a cap that names a principle but has no valid proof is refused |
| D6, D9 | Pass when the gate refuses a missing ref and a stale ref, and accepts the same digest recorded again on the final plan |
| D4, D5, D7, D8 | Pass when one page holds the rule and a search finds no live text against it |
| D10 | Pass when each of the two commits reverts with no conflict in a source file |

## Open Questions

(none for these cells)

## Out of scope

Phases 2 to 4 of the PRD, new checks in the program for the origin of a consult, a merge, a push, a release.
