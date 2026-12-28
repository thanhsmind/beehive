# Two stops: context

Feature: `two-stops`. Branch: `wt/two-stops`. Base: `abf14e047`. Request: sup-20261228-0fcd.

## Request

The owner answered «1a 2a» to question 002 and «Duyệt» to the scope of question 003 (2026-12-28). Decisions: 02e474ee, 5a35e008, 9747158c. The aim is faster product work in real projects with good quality.

## Decisions

- **D1 Small work needs no separate tester.** A cell in the lane `tiny` or `small` needs no `role: test` cell. The leader runs `bee test --affected` one time and pastes the raw output. The merge door that asks for a green `bee test` record stays, and it holds this proof. Where no such door can hold it (the feature has no worktree, or the project declares no `commands.test`), the tester cell stays owed as today. A dispatched worker still writes the code, and that worker never accepts its own work.
- **D2 Standard and high-risk work keep the separate tester**, as today.
- **D3 One scope stop.** On `standard` and `high-risk` work the owner answers one time on a short scope summary: what is done, what is not done. The gate `context` holds that answer. The answer covers the gates `shape` and `execution`.
- **D4 The scope stop cannot be skipped.** `--actor auto` never approves `context`. The lane is the stricter of the mode and the route. `--actor auto` for `shape` and `execution` is refused until the user approved `context`. This holds at each `gate_bypass` level, `total` too.
- **D5 `tiny` and `small` do not stop at the scope.** Their gates `shape` and `execution` are recorded by `--actor auto` at each level, `off` too. A hard-gate flag in the route (auth, authorization, data loss, audit or security, external provider, validation removal, migration) makes the work count as `standard` here.
- **D6 The second stop is the acceptance** (`uat`). It keeps its behavior. A merge on green stays as it is.
- **D7 One command does the bookkeeping.** `bee gate --merge --approved true` runs the preview and derives the plan conflicts when they are missing or old, then approves, then adds the cells of the approved packet. Each check of today stays: the claims table, the read set, the preview, a conflict with no verdict, the advisor for high-risk, the owner-first paths.
- **D8 `gate_bypass`** no longer decides about the gates of the plan. It still decides about a secret read and a P1 finding of a review. Each value of today stays legal.
- **D9 One home for each rule.** The rule texts in `packages/bee/LEADER.md` and the skills say the two stops in fewer words than today.
- **D10 No new test, limit or check layer** (owner, 2026-12-27). No hard reminder goes or gets weaker. An existing test changes only when its asserted text changes.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/workflow-state/gates.md | suspect | It holds the gate rules and the merged approval. |
| docs/knowledge/areas/doctrine-layer/lane-and-working-discipline.md | suspect | It holds the lanes and the tester rule. |

### Code

| Path | What it decides |
|------|-----------------|
| packages/bee-rs/crates/bee/src/verbs/state_group/set_gate.rs | Who can approve a gate, and when. |
| packages/bee-rs/crates/bee/src/verbs/state_group/plan_packets.rs | The preview and the tester pair in a plan. |
| packages/bee-rs/crates/bee/src/verbs/cells/proof.rs | The tester pair at merge and close. |
| packages/bee-rs/crates/bee/src/hooks/session_close/nudges.rs | The stop net that pushes an auto-approval. |
