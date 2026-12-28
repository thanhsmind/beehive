# Lean prompt: context

Feature: `lean-prompt`. Branch: `wt/lean-prompt`. Request: sup-20261228-0fcd.

## Request

The owner answered «6A» to question 005 (2026-12-28) and approved this scope. Decision: f7999d7b. The aim is faster product work in real projects with good quality. The guide is https://code.claude.com/docs/en/best-practices. The full table of the rules is `docs/history/better-hard-reminders/rule-table.md`, Parts 3, 4 and 5.

## Decisions

- **D1 A short LEADER.md.** `packages/bee/LEADER.md` has about 100 lines. It holds only what an agent cannot find in the code, the hooks or a refusal, and would do wrong without the line.
- **D2 One home for each rule.** Detail goes to the skill or playbook that uses it, or stays in the hook or refusal that enforces it. A second copy goes. `leader-detail.md` goes when its rows have a home.
- **D3 No rule is lost.** Each row L1 to L51 of the rule table has a named home after the move. Each rule id that a person can speak still has its marker and its index row.
- **D4 Text that depends on a fact is printed only when the fact is true.** The note on `BEE_LEAD_CORR` is printed by the session-start hook only when the variable is set. The note on `waggledance hold` is printed only when `waggledance` is on PATH.
- **D5 Skills with an outward effect start only when the user types them**: `bee-deploying`, `bee-evolving`, `bee-herding`, `bee-reviewing`. The unattended loop of `bee-herding`, and the draft entry of `bee-evolving` that `bee-eval-upkeep` hands over, still work.
- **D6 Fewer hook processes.** One tool call starts one bee process before the tool and one after it. Each guard, each refusal text, each log line and the activity record stay as they are. This holds for the Claude settings that onboarding writes, and only when the installed program knows the two names. The Codex wiring stays, because the owner must trust each changed command, and the plugin manifest stays, because it updates without the program.
- **D7 The model guard picks a default.** An Agent or Task call with no role, no model and no bee agent runs on a configured cheaper role in place of a refusal, and the answer says so. The refusal stays for a cell worker, for a hand-written bee role brief, for a role or model that nothing configures, for a role that runs as a cli or herding worker, and for a call that can write when the feature has an approved role plan or the prompt names a cell.
- **D8 No hard reminder goes or gets weaker.** No new test, limit or check layer (owner, 2026-12-27). An existing test changes only when the text or list that it asserts moves.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md | suspect | It holds the rule index and the duplication boundary. |
| docs/knowledge/areas/hook-runtime/overview.md | suspect | It holds the hook wiring. |

### Code

| Path | What it decides |
|------|-----------------|
| packages/bee/LEADER.md | The doctrine that each leader reads in full. |
| packages/bee/playbooks/leader-detail.md | The second half of the rules. |
| packages/bee/hooks/hooks.json | Which hook process starts at each event. |
| packages/bee-rs/crates/bee/src/hooks/mod.rs | The entry of each hook. |
| packages/bee-rs/crates/bee/src/hooks/model_guard.rs | The refusal of a call with no role. |
