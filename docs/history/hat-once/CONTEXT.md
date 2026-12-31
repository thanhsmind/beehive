# Hats once, and no principle roll call: context

Feature: `hat-once`. Branch: `wt/hat-once`. Base: `c4f619b1b` (packages and skills equal to v2.141.0). Full PRD: `PRD.md` in this folder (revision 4).

## Request

Owner, 2026-12-31, verbatim: «Đồng ý Hat sau phác thảo trước khi chốt giải pháp, mỗi agent góp ý 1 lần rồi leader tổng hợp. Cập nhật PRD v3.6 rồi giao leader Beehive triển khai cả A và B đi.»

The owner approved parts A and B only. Phases 2 to 4 are out of scope. No merge, push or release.

## Decisions the owner locked

- **D1 (A) No duty to name a principle.** A cap with valid proof passes when the report is silent about principles, also for the arms `full`, `summary` and the old `principles`. The Stop warning goes. The texts that order a leader, a worker or a tester to name principles go. The old flags and the report field stay valid when somebody uses them.
- **D2 (A) Proof is as strict as before.** A cell without its proof is refused, whatever it says about principles. How bee selects and shows principles does not change.
- **D3 (A) Silent is not "none used".** Records and reports keep the two apart. Old records stay readable and keep their meaning.
- **D4 (B) Hats come after the sketch and before the choice of a solution.** The sketch holds goal, scope, limits, facts, pass criteria and open questions, and no favourite solution. The seats answer in parallel, one time each, and never read each other. The leader alone writes one plan from the answers.
- **D5 (B) When.** Tiny, clear small and simple low-risk standard work: the leader checks alone. The number of files never opens the hats. Standard work with an important trade-off, large work or work with an unclear method: three seats. High-risk: all five, also when the owner approved the scope and under gate bypass.
- **D6 (B) The hats are the high-risk consult.** The leader records the advisor ref after the last edit of the plan. To take in an answer, to resume or to compact opens no new round. Only an important scope change by the owner does. An expired ref never passes the gate, a prepare record is not an answer, and no answer means no consult.
- **D7 (B) No other round opens by itself**: blind lanes, the critique before Lock, the second blocker pass. The owner can still ask for each one.
- **D8 (B) Spike, test and stop limits** as PRD section 4.5 states them. The tester and the proof floors of 2.141.0 stay.
- **D9 (B) The gate conditions stay.** Only the texts of the gate and the hooks change, so that they lead to the hats and to a record on the final plan, not to one advisor or to a second run.
- **D10 Two commits of product change**, one for A and one for B. Each one can be reverted alone.

## Facts found

- `set_gate.rs:643-646` tells a leader with no fresh consult to run one advisor. `nudges.rs:462-466` says the same and names `bee decisions log`, a command that does not make the ref that the gate reads. `obligations.rs:252-278` tells the leader to run the five hats, also when the ref is only old because the plan changed.
- `harness-v32` on 2026-12-25 followed the gate text: one advisor, then a plan edit, a stale ref and a second advisor.
- `advisor_ref.rs` binds the ref to the feature, the newest active decision and the bytes of plan.md.
- `gates-and-delegation.md` says in one place that the hats build the plan and in another that they critique a draft. `plan-artifact.md` opens them after the plan is drafted and by file count.
- `skills/bee-swarming/SKILL.md:69` promises `map_action` and `Prove these behaviors:`. No Rust source holds either name.
- Sites that ask for a principle name: `packages/bee/LEADER.md:90`, `routing-and-contracts.md:193`, `execute.md:92-95,146`, `verb-shapes.md:22`, `principles.rs:299`, `prepare.rs:1325`, `claims.rs:193-230`, `handlers_close.rs:525-530`, `herding/run.rs:6258`. `herding/mailbox.rs:491` already calls the field optional.
- Generated copies: `.bee/LEADER.md`, `.bee/playbooks/`, `.agents/skills/`, `.claude-plugin/skills/`, `.claude/skills/`, the release manifest.

## Pass criteria

- A silent cap with proof passes in each arm; a cap without proof and with principle names is refused.
- A gate refusal and both hook texts lead to the hats and to a record on the final plan. A stale ref after a plan edit does not order a new run.
- No live text orders a principle name, a hat run by file count, a second blocker pass or an automatic blind lane.
- The checks of the affected area pass. A and B revert alone.

## Open questions

- Which live text, code path or reader did the facts above miss?
- What must the leader record, and in which order, so that a changed plan needs no second round and the gate still refuses a ref that is really old?
- What is the smallest change that keeps old records and the principle comparison readable?
- Where can the new texts make an agent skip a proof, a consult or an owner stop that it owes today?
- Which existing checks cover the change, and where is one more needed?

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/workflow-state/advisor-consult.md | suspect | It explains the ref and its age rule. |
| docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md | suspect | It holds the rule index with the principle rule. |

### Code

| Path | What it settles |
|------|-----------------|
| packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs | The cap refusal and the recorded answer. |
| packages/bee-rs/crates/bee/src/verbs/state_group/set_gate.rs | The gate refusal text. |
| packages/bee-rs/crates/bee/src/hooks/session_close/obligations.rs | The owed-consult text. |
