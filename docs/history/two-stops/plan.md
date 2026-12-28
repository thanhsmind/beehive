---
artifact_contract: bee-plan/v2
mode: high-risk
---

# Plan: two stops

## Summary

The owner answers two times: the scope of standard and high-risk work, and the acceptance before a release. Small work runs with no stop and with no separate tester; its proof is the green test record that the merge door asks for. One command takes a finished plan to added cells.

Mode: `high-risk` — 2 risk flags: audit-security, covered-contract-change.
Why this is the least workflow that protects the work: the change edits who can approve a gate, so a second person proves that no auto-approval passes the scope.
Playbook: skills/bee-planning/playbooks/feature/feature.md.
No hat wave: the owner chose the behavior in questions 002 and 003. One advisor consult checked the plan; its two blockers and eight warnings are in the cell texts.

## Requirements (from CONTEXT.md)

- D1: small work has no separate tester. Cells: ts-1, ts-4, ts-5
- D2: standard and high-risk keep the tester. Cells: ts-1, ts-4, ts-5
- D3: one scope stop. Cells: ts-2, ts-4, ts-5
- D4: no level skips the scope. Cells: ts-2, ts-4, ts-5
- D5: tiny and small do not stop. Cells: ts-2, ts-4, ts-5
- D6: the acceptance stop. Cells: ts-2, ts-4, ts-5
- D7: one command. Cells: ts-3, ts-4, ts-5
- D8: what gate_bypass still decides. Cells: ts-2, ts-4, ts-5
- D9: one home for each rule. Cells: ts-4, ts-5
- D10: no new test, limit or check layer. Cells: ts-1, ts-2, ts-3, ts-5

## Load-bearing claims

A `read` row quotes the line at its anchor.

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | Each lane owes a tester pair, because the lane is not read. | read | packages/bee-rs/crates/bee/src/verbs/cells/proof.rs:87 | cell.get("tester_rule").and_then(Value::as_bool) == Some(true) |
| 2 | A plan with any code cell and no tester is refused. | read | packages/bee-rs/crates/bee/src/verbs/state_group/plan_packets.rs:215 | && !crate::verbs::cells::proof::has_dependent_with_role_test(&cells, id, false) |
| 3 | An auto-approval needs only a level and a reason. | read | packages/bee-rs/crates/bee/src/verbs/state_group/set_gate.rs:876 | if actor == "auto" && (bypass_level.is_none() \|\| reason.is_none()) { |
| 4 | Levels full and total cover each lane in the stop net. | read | packages/bee-rs/crates/bee/src/hooks/session_close/nudges.rs:375 | if level == "total" \|\| level == "full" { |
| 5 | The merge door asks for a test record in each lane. | read | packages/bee-rs/crates/bee/src/verbs/worktree/full_suite.rs:161 | let Some(declared) = crate::verbs::test_runner::declared_test_commands(main_root) else { |

## Discovery

In the last feature the merged gate needed four more commands: preview, derive, advisor record and add. The gate `context` was never answered, and no code asked for it.

## Approach

Use the gate `context` as the scope stop. Rejected: a new gate name, because each record and each reader would need a migration. Rejected: a new config key, because the owner chose one behavior for all projects. Rejected: a new proof verb for small work, because the merge door already asks for a green test record.

Waves: one cell after the other, because the cells share `set_gate.rs`, the knowledge pages and one git index.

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
   "reason": "ts-1 to ts-3"
  },
  {
   "stage": "independent-test",
   "classification": "required",
   "role": "test",
   "reason": "ts-5"
  },
  {
   "stage": "consolidation",
   "classification": "required",
   "role": "writer",
   "reason": "ts-4"
  },
  {
   "stage": "advisor-check",
   "classification": "required",
   "role": "advisor",
   "reason": "One read-only consult on the plan before the build"
  },
  {
   "stage": "no-read",
   "classification": "not-applicable",
   "role": "read",
   "reason": "No job of this feature needs this role."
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
   "stage": "no-hat-facts-gaps",
   "classification": "not-applicable",
   "role": "hat-facts-gaps",
   "reason": "No job of this feature needs this role."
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
   "stage": "no-hat-alternatives",
   "classification": "not-applicable",
   "role": "hat-alternatives",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-user-impact",
   "classification": "not-applicable",
   "role": "hat-user-impact",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-design",
   "classification": "not-applicable",
   "role": "design",
   "reason": "No job of this feature needs this role."
  }
 ]
}
```

## Risk map

| Risk | Where | Answer |
|---|---|---|
| An auto-approval passes the scope by another path | set_gate.rs | One predicate; ts-5 reads each path that writes a gate |
| Small work ships with no proof | full_suite.rs | The door stays and ts-1 drives it |
| Risky work is routed as small | set_gate.rs | A hard-gate flag counts as standard, and the stricter of mode and route wins |
| Small work has no merge door | proof.rs | The tester pair stays owed with no worktree or no `commands.test` |
| Work in progress stops | set_gate.rs | Claimed cells finish; the next gate call and the stop net ask for a missing scope answer |
| One command hides a failed step | set_gate.rs | Each check keeps its text, and a failed add gives an exit code that is not 0 |

## Shape

ts-1 to ts-3 change the program in order, ts-4 makes the texts agree, ts-5 proves it.

## Cells — current slice (preview)

```json
[
 {
  "id": "ts-1",
  "feature": "two-stops",
  "title": "Ask for a separate tester on standard and high-risk work only",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [],
  "decisions": [
   "D1",
   "D2",
   "D10"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/cells/**",
   "packages/bee-rs/crates/bee/src/verbs/state_group/plan_packets.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/full_suite.rs",
   "docs/knowledge/**",
   ".bee/config-sample.json",
   "docs/config-reference.md",
   "packages/bee-rs/crates/bee/src/generated/**",
   "docs/history/codex-harness-hardening/release-manifest.json",
   "packages/bee/**",
   ".bee/LEADER.md",
   ".bee/playbooks/**",
   ".bee/bin/prompts/**",
   ".bee/onboarding.json",
   ".bee/verify/verify-app/**",
   ".agents/**",
   ".claude/**",
   ".claude-plugin/**",
   ".codex-plugin/**",
   ".codex/**",
   "skills/**"
  ],
  "read_first": [
   "docs/history/two-stops/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/cells/proof.rs",
   "packages/bee-rs/crates/bee/src/verbs/state_group/plan_packets.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/handlers_write.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/full_suite.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-boundary-discipline",
   "bee-principle-smallest-honest-shape"
  ],
  "regen_obligation_ack": "wave-barrier",
  "action": "1) One predicate says if a lane owes a separate tester: `standard` and `high-risk` do, and a lane that is missing or unknown does; `tiny`, `small`, `docs` and `spike` do not. Put it in verbs/cells/proof.rs. The lane is the stricter of the lane of the cell and the lane of its feature (mode or `route.lane`; a reader is feature_route_record in verbs/cells/rigor_floor.rs), so a `small` cell in a `standard` feature still owes the pair. The relief needs a merge door that can hold the proof: a `tiny` or `small` code cell still owes the pair, as today, when the project declares no `commands.test` (declared_test_commands gives None) or when the feature has no granted worktree. This keeps a check of today; it adds none. 2) `needs_tester` uses it, so `feature_proof_check` (merge and close) and `emit_tester_pairing_warnings` stop asking for the pair on `tiny` and `small`. 3) parse_plan_packets_problems uses the same predicate; it has no record, so it uses the strictest lane in the packet, and the two conditions on the merge door are read from the project where the caller has them. When the caller cannot know them, the plan does not refuse and the pair check of merge and close holds the rule. 4) The proof of small work is the door that exists: worktree/full_suite.rs refuses a merge with no green `bee test` record. Do not change its rule. Check that a small feature with code and no tester meets that door, and that its text names the command to run. If it names the tester as the one who runs it, say `run` with no person. 5) The refusal of `--inline-reason` in handlers_close.rs stays: a dispatched worker still writes the code. Correct its words when they claim that each lane has a tester. 6) Leave the rule texts of LEADER.md and the skills to ts-4. Drive in the throwaway repo: a small feature with one capped code cell and no tester passes the pair check of merge and close, and merge then asks for the test record; the same feature in `standard` is refused as today; a `standard` feature whose code cell says `small` is refused; a `tiny` cell capped on main with no worktree is refused by `bee close` as today; a small feature in a project with no `commands.test` is refused as today; a merge with `--full-suite-waiver` (report what it lets pass; change nothing in it). Rules of this repo: write no code comment, and when a comment that exists becomes false, correct or remove that sentence only; read the root LEADER.md for cargo; run `bee dev regen` with the program of this checkout when a rendered source changes, and restore .claude/skills changes that are not yours. Add no test, limit or check layer (D10); change an existing test only when the text it asserts changes. Prove the behavior by driving the built program in a throwaway onboarded repo under .bee/tmp/ts-1/ (never a state verb, `hook session-init` or `hook session-close` against the store of this repo) and put input, output and exit code in the report. Update the knowledge page that owns the behavior in the same commit. Name a principle by its full slug (`bee-principle-...`) in the result. MACHINE POLICY: never delete a folder, never `rm -rf`, clean up nothing. Commit one time on wt/two-stops with the trailer `cell: ts-1`.",
  "must_haves": {
   "why": "The owner wants faster product work with two stops that are worth an answer.",
   "out_of_scope": [
    "a release",
    "a new test, limit or check layer",
    "the shorter LEADER.md",
    "fewer hook processes"
   ],
   "truths": [
    "A small feature with no tester cell is not refused for the missing tester",
    "The same feature in the lane standard is refused as today",
    "A small feature with code and no green test record is still refused at merge when the project declares commands.test",
    "Small code work with no merge door that can hold the proof still owes the tester pair"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/cells/proof.rs",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D10"
   ],
   "prohibitions": [
    "No hard reminder goes or gets weaker",
    "No kept test is skipped or made weaker"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures --test integration_queue_contract --test knowledge_ratchet --test pointer_integrity && bash scripts/own-profile.sh cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -- -D warnings"
 },
 {
  "id": "ts-2",
  "feature": "two-stops",
  "title": "Stop one time for the owner on the scope",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "ts-1"
  ],
  "decisions": [
   "D3",
   "D4",
   "D5",
   "D6",
   "D8",
   "D10"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/state_group/**",
   "packages/bee-rs/crates/bee/src/hooks/session_close/nudges.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_preamble/**",
   "packages/bee-rs/crates/bee/src/hooks/compaction.rs",
   "packages/bee-rs/crates/bee/src/hooks/prompt_context.rs",
   "packages/bee-rs/crates/bee/src/verbs/status_full/**",
   "packages/bee-rs/crates/bee/src/verbs/status_brief.rs",
   "packages/bee-rs/crates/bee/src/verbs/protocol.rs",
   "packages/bee-rs/crates/bee/src/state.rs",
   "packages/bee-rs/crates/bee/src/verbs/workflow_store/**",
   "packages/bee-rs/crates/bee/src/verbs/cells/handlers_write.rs",
   "docs/knowledge/**",
   ".bee/config-sample.json",
   "docs/config-reference.md",
   "packages/bee-rs/crates/bee/src/generated/**",
   "docs/history/codex-harness-hardening/release-manifest.json",
   "packages/bee/**",
   ".bee/LEADER.md",
   ".bee/playbooks/**",
   ".bee/bin/prompts/**",
   ".bee/onboarding.json",
   ".bee/verify/verify-app/**",
   ".agents/**",
   ".claude/**",
   ".claude-plugin/**",
   ".codex-plugin/**",
   ".codex/**",
   "skills/**"
  ],
  "read_first": [
   "docs/history/two-stops/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/state_group/set_gate.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_close/nudges.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_preamble/state.rs",
   "packages/bee-rs/crates/bee/src/verbs/status_full/store.rs",
   "docs/knowledge/areas/workflow-state/gates.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-boundary-discipline",
   "bee-principle-smallest-honest-shape"
  ],
  "regen_obligation_ack": "wave-barrier",
  "action": "1) One predicate says if a record owes the scope stop: its lane is `standard` or `high-risk`, or is missing or unknown, or its `route.flags` carries a flag of HARD_GATE_ROUTE_FLAGS (verbs/state_group/workflows.rs; write no second list). The lane of a record is the stricter of `mode` and `route.lane`, so neither value can lower the other; a record with no route uses `mode`. `docs` and `spike` do not owe it. 2) set_gate.rs, for a record that owes it: `--actor auto` for `shape`, `execution` or `--merge` is refused until `context` is true with the actor `user` on the live workflow record (read it with crate::uat::live_workflow, as rigor_floor.rs does). `--actor auto` never sets `context` to true, in any lane; small work does not need it. So a true `context` always came from a user. The refusal starts with `gate: GATE_SCOPE_PENDING`, says that the owner answers one time on the scope, and gives the exact fix: send the scope summary (what is done, what is not done), then `bee gate --name context --approved true --reason \"<the answer of the owner>\"`, then the merged command. A record with no live workflow, lane or default, reads `approved_gates.context`. 3) A user approval of `--merge` answers the scope too: it sets `context` with the same stamp. 4) `--actor auto` no longer needs `--bypass-level`; the flag stays legal and is recorded when given. `--reason` stays needed. On `tiny` and `small` with no hard-gate flag, `--actor auto` works at each level, `off` too. The owner-first door, the advisor door, the claims, the read set, the preview and the conflict door stay as they are. A revocation (`--approved false`) needs no scope answer. 5) nudges.rs: the stop net keeps its case (level is not off, phase planning, merged gate open), and fires only when the scope is answered by the user or not owed; its text gives the merged command with `--actor auto --reason`. When the scope is owed and open, it stays silent, because the stop is right. 6) The banner lines (session_preamble/state.rs, render.rs, status_full/store.rs) say the truth for each level: the scope of standard and high-risk work and the acceptance stop for the owner at each level; `full` and `normal` change nothing else; `total` also passes secret reads and P1 findings. One source for the text if the two copies can share it with a small change. 7) Find each place that decides or says from the level that a gate of the plan can pass (`level_covers_gate`, status next action, orient, the claim refusal in verbs/cells/handlers_write.rs that explains the levels) and make it agree with the predicate. No Rust code of the herding loop reads the level; its texts belong to ts-4. 8) A feature keeps running when its `execution` was approved by the actor `user`, or by `auto` after a user `context`, or when it does not owe the stop. When a record owes the stop, its `execution` came from `auto` and `context` does not come from a user, each `bee gate` approval by auto and the stop net say GATE_SCOPE_PENDING; add no check at claim time. A bump of plan_rev does not reopen the scope; the leader revokes `context` and asks again when the scope summary changes. 9) Leave LEADER.md and the skills to ts-4. Drive in the throwaway repo: standard with auto context (refused), standard with auto merge before the answer (refused with the fix), the same after a user context (passes the scope check), small with auto merge at level off (passes the scope check), small with a hard-gate flag (refused), level total on high-risk (refused), a small feature approved by auto and then promoted with `bee state route --set` (GATE_SCOPE_PENDING at the next gate and in the stop net), a standard route with `bee state set --mode small` (refused), and the stop net silent and speaking. Rules of this repo: write no code comment, and when a comment that exists becomes false, correct or remove that sentence only; read the root LEADER.md for cargo; run `bee dev regen` with the program of this checkout when a rendered source changes, and restore .claude/skills changes that are not yours. Add no test, limit or check layer (D10); change an existing test only when the text it asserts changes. Prove the behavior by driving the built program in a throwaway onboarded repo under .bee/tmp/ts-2/ (never a state verb, `hook session-init` or `hook session-close` against the store of this repo) and put input, output and exit code in the report. Update the knowledge page that owns the behavior in the same commit. Name a principle by its full slug (`bee-principle-...`) in the result. MACHINE POLICY: never delete a folder, never `rm -rf`, clean up nothing. Commit one time on wt/two-stops with the trailer `cell: ts-2`.",
  "must_haves": {
   "why": "The owner wants faster product work with two stops that are worth an answer.",
   "out_of_scope": [
    "a release",
    "a new test, limit or check layer",
    "the shorter LEADER.md",
    "fewer hook processes"
   ],
   "truths": [
    "On standard and high-risk work no auto-approval passes before the owner answered the scope, at each bypass level",
    "After the one answer the other gates of the plan need no more answer",
    "Tiny and small work passes its gates with no stop, also with gate_bypass off",
    "The acceptance gate behaves as before"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/state_group/set_gate.rs",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D10"
   ],
   "prohibitions": [
    "No hard reminder goes or gets weaker",
    "No kept test is skipped or made weaker"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures --test integration_queue_contract --test knowledge_ratchet --test pointer_integrity && bash scripts/own-profile.sh cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -- -D warnings"
 },
 {
  "id": "ts-3",
  "feature": "two-stops",
  "title": "Do the bookkeeping of a plan in one command",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "ts-2"
  ],
  "decisions": [
   "D7",
   "D10"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/state_group/**",
   "packages/bee-rs/crates/bee/src/verbs/cells/**",
   "docs/knowledge/**",
   ".bee/config-sample.json",
   "docs/config-reference.md",
   "packages/bee-rs/crates/bee/src/generated/**",
   "docs/history/codex-harness-hardening/release-manifest.json",
   "packages/bee/**",
   ".bee/LEADER.md",
   ".bee/playbooks/**",
   ".bee/bin/prompts/**",
   ".bee/onboarding.json",
   ".bee/verify/verify-app/**",
   ".agents/**",
   ".claude/**",
   ".claude-plugin/**",
   ".codex-plugin/**",
   ".codex/**",
   "skills/**"
  ],
  "read_first": [
   "docs/history/two-stops/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/state_group/set_gate.rs",
   "packages/bee-rs/crates/bee/src/verbs/state_group/plan_packets.rs",
   "packages/bee-rs/crates/bee/src/verbs/state_group/plan_conflicts.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/handlers_write.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-boundary-discipline",
   "bee-principle-smallest-honest-shape"
  ],
  "regen_obligation_ack": "wave-barrier",
  "action": "`bee gate --merge --approved true` does the steps that a leader types one by one today. 1) Before the checks, for a target with a plan.md that has a cell packet: when the recorded preview is missing or its plan hash is old, run the preview (the body of run_gate_preview_body) and record it; when the conflict review is missing or was derived at an older plan_rev, derive it (the body of the derive verb, with the verdicts it carries over). Do these before the mutation locks, in the way the two verbs do it alone, so no lock is taken two times. Run them before the first peek of the checks, or the peek refuses on the old preview. The scope refusal comes before any write. The owner-first check reads the files of the recorded preview, so it runs after the fresh preview is recorded, on the peek and again under the lock as today; the recorded preview and review are the only writes that can come before it. On a lane that gate_preview_refusal exempts (`tiny`, `small`, `docs`) a preview that fails does not refuse: the gate goes on as today, no cell is added, and the answer says why. For a default record skip the derive, as the conflict check does. The derive keeps reading the cell store, so a fresh plan has no candidate. 2) Then run each check of today with its text of today. A conflict candidate with no verdict still refuses; the refusal lists each candidate with id and title, and one verdict command to copy for each. 3) After the approval is stored and the locks are free, add the cells of the approved packet with the validation of `cells add` (build_add_cells_report). Skip a cell id that already is in the store for this feature. When the add fails, the gate stays approved, the exit code is not 0, and the text gives the problem and `bee cells add` as the way on. 4) The answer is short: what was run, the gates, the count of cells added. With `--json` it adds `ran` and `cells_added`. 5) `--name shape`, `--name execution`, `--preview`, `plan-conflicts derive` and `cells add` keep working alone. A target with no plan.md or no packet behaves as today. Drive in the throwaway repo: one plan from no preview to added cells in one command; a second run changes nothing and says so; a conflict with no verdict (approve and add, change a cell so that two cells conflict, `bee state plan-rev bump`, run the merged command again); a small feature with a bad packet; a plan with a bad cell; the same from a linked worktree. Rules of this repo: write no code comment, and when a comment that exists becomes false, correct or remove that sentence only; read the root LEADER.md for cargo; run `bee dev regen` with the program of this checkout when a rendered source changes, and restore .claude/skills changes that are not yours. Add no test, limit or check layer (D10); change an existing test only when the text it asserts changes. Prove the behavior by driving the built program in a throwaway onboarded repo under .bee/tmp/ts-3/ (never a state verb, `hook session-init` or `hook session-close` against the store of this repo) and put input, output and exit code in the report. Update the knowledge page that owns the behavior in the same commit. Name a principle by its full slug (`bee-principle-...`) in the result. MACHINE POLICY: never delete a folder, never `rm -rf`, clean up nothing. Commit one time on wt/two-stops with the trailer `cell: ts-3`.",
  "must_haves": {
   "why": "The owner wants faster product work with two stops that are worth an answer.",
   "out_of_scope": [
    "a release",
    "a new test, limit or check layer",
    "the shorter LEADER.md",
    "fewer hook processes"
   ],
   "truths": [
    "One merged gate command takes a finished plan to added cells",
    "A conflict with no verdict still refuses, and the refusal gives the command for each candidate",
    "The single verbs work as before"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/state_group/set_gate.rs",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D10"
   ],
   "prohibitions": [
    "No hard reminder goes or gets weaker",
    "No kept test is skipped or made weaker"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures --test integration_queue_contract --test knowledge_ratchet --test pointer_integrity && bash scripts/own-profile.sh cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -- -D warnings"
 },
 {
  "id": "ts-4",
  "feature": "two-stops",
  "title": "State the two stops and the tester rule in one home each",
  "lane": "high-risk",
  "role": "writer",
  "status": "open",
  "deps": [
   "ts-1",
   "ts-2",
   "ts-3"
  ],
  "decisions": [
   "D1",
   "D2",
   "D3",
   "D4",
   "D5",
   "D6",
   "D7",
   "D8",
   "D9"
  ],
  "files": [
   "docs/knowledge/**",
   "docs/history/two-stops/delivery.md",
   "README.md",
   "packages/bee-rs/crates/bee/tests/fixtures/**",
   ".bee/config-sample.json",
   "docs/config-reference.md",
   "packages/bee-rs/crates/bee/src/generated/**",
   "docs/history/codex-harness-hardening/release-manifest.json",
   "packages/bee/**",
   ".bee/LEADER.md",
   ".bee/playbooks/**",
   ".bee/bin/prompts/**",
   ".bee/onboarding.json",
   ".bee/verify/verify-app/**",
   ".agents/**",
   ".claude/**",
   ".claude-plugin/**",
   ".codex-plugin/**",
   ".codex/**",
   "skills/**"
  ],
  "read_first": [
   "docs/history/two-stops/CONTEXT.md",
   "packages/bee/LEADER.md",
   "packages/bee/playbooks/leader-detail.md",
   "skills/bee-hive/references/gates-and-delegation.md",
   "skills/bee-hive/references/routing-and-contracts.md",
   "skills/bee-planning/SKILL.md",
   "skills/bee-swarming/references/execute.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-one-fact-one-home"
  ],
  "regen_obligation_ack": "wave-barrier",
  "action": "Make the instruction texts agree with the code of ts-1 to ts-3 (read their commits first). Use fewer words than today; the total of the changed files of packages/bee and skills must go down. 1) packages/bee/LEADER.md: `agents-never-zero-execution-workers` says: a dispatched worker writes the code in each lane; standard and high-risk work gets one separate tester for the feature; on tiny and small the leader runs `bee test --affected --base <ref>` one time and pastes the raw output; a code writer never accepts its own work. `agents-gates-never-self-approved` says: the owner has two stops, the scope of standard and high-risk work and the acceptance; the leader records the other gates; no bypass level skips a stop. Keep the rule ids and the markers. 2) leader-detail.md and verb-shapes.md: the scope message (what is done, what is not done, what the owner must know, the answer that is needed), how a leader with a supervisor sends it (`bee lead mail --kind question`), and the one merged command. 3) skills/bee-hive/references/gates-and-delegation.md is the home of the gate table and the levels; rewrite these two parts, and cut the text that explains the levels for the gates of the plan. routing-and-contracts.md, go-mode.md, scout-and-ticks.md, provenance.md, bee-hive/SKILL.md, bee-planning, bee-shaping, bee-swarming, bee-tdd, the session playbooks and bee-herding only point to it or say the one fact that they need. In bee-herding (references/role-dispatch.md, route-prompt.md, role-bootstrap.md, README.md) and leader-detail.md, the loop no longer needs `gate_bypass` full: it runs tiny and small work, parks standard and high-risk work at the scope stop, and says so. State one time that a new plan revision does not reopen the scope, and that a changed scope summary means: revoke `context` and ask again. 4) docs/config-reference.md and .bee/config-sample.json: the meaning of `gate_bypass` now. 5) The rule index row of each changed rule, and the knowledge pages gates.md, lane-and-working-discipline.md and each other page of areas/ with a sentence that is now false (search for `Gate 1`, `Gate 2`, `bypass`, `tester`). Do not edit patterns, log.md or docs/history of other features. 6) Run `bee dev regen` with the program of this checkout and restore .claude/skills changes that are not yours. 7) Write docs/history/two-stops/delivery.md: what is different, one line for each changed knowledge page and why, the word counts before and after, and what is not proven. Change no Rust code. STE prose, no deferral word. One commit with the trailer `cell: ts-4`. MACHINE POLICY: never delete a folder, clean up nothing. Name a principle by its full slug in the result.",
  "must_haves": {
   "why": "The owner wants faster product work with two stops that are worth an answer.",
   "out_of_scope": [
    "a release",
    "a new test, limit or check layer",
    "the shorter LEADER.md",
    "fewer hook processes"
   ],
   "truths": [
    "LEADER.md and the skills name two stops and the tester rule by lane, and no text says the opposite",
    "The changed instruction files have fewer words than before",
    "delivery.md lists each changed page"
   ],
   "artifacts": [
    {
     "path": "docs/history/two-stops/delivery.md",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D10"
   ],
   "prohibitions": [
    "No hard reminder goes or gets weaker",
    "No kept test is skipped or made weaker"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test rule_index_parity --test agents_block_render_parity --test skill_command_refs --test verb_doctrine_home --test instruction_laws --test knowledge_ratchet --test pointer_integrity --test repository_text_rules"
 },
 {
  "id": "ts-5",
  "feature": "two-stops",
  "title": "Prove the two stops on the candidate",
  "lane": "high-risk",
  "role": "test",
  "status": "open",
  "deps": [
   "ts-1",
   "ts-2",
   "ts-3",
   "ts-4"
  ],
  "decisions": [
   "D1",
   "D2",
   "D3",
   "D4",
   "D5",
   "D6",
   "D7",
   "D8",
   "D9",
   "D10",
   "68e742d7-32f4-4d03-8d3b-ecebdd8316ff"
  ],
  "files": [
   "docs/history/two-stops/evidence/drives.md"
  ],
  "read_first": [
   "docs/history/two-stops/CONTEXT.md",
   "docs/history/two-stops/plan.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-prove-it-works"
  ],
  "regen_obligation_ack": "wave-barrier",
  "action": "You did not write the code. 1) On the committed candidate run `bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- test --affected --base main` one time; build the program first and drive the cases while it runs. 2) In throwaway onboarded repos under .bee/tmp/ts-5/ drive with the program of this checkout: a small feature with a linked worktree from start to merge with no tester and no stop, with `gate_bypass` off, and the refusal when no test record exists; a standard feature that is refused before the scope answer, passes after one answer with one merged command, and is refused at merge or close with no tester; high-risk with level total; a small feature with a hard-gate flag; a small feature approved by auto and then promoted to standard; a mode set below the route; small work with no worktree, and with no `commands.test`; the acceptance gate with `--actor auto`; a conflict with no verdict. Your pane refuses some verbs (`bee gate`, `claude`, `bee worktree merge`): put those steps in one script .bee/tmp/ts-5/leader-steps.sh that prints each command and its output, name it in the report, and do not wait for it. 3) Read the diff against main. Name each line that lets work pass with less proof than CONTEXT.md allows, each new test, limit or check layer, and each instruction text that contradicts the code. Report each entry point as passed, failed, missing or skipped, and if a red is red on main too. Write the raw output to docs/history/two-stops/evidence/drives.md and commit only that file with the trailer `cell: ts-5`. Change no product code and write no test. Name a principle by its full slug in the result. MACHINE POLICY: remove no folder and clean up nothing.",
  "must_haves": {
   "why": "The owner wants faster product work with two stops that are worth an answer.",
   "out_of_scope": [
    "a release",
    "a new test, limit or check layer",
    "the shorter LEADER.md",
    "fewer hook processes"
   ],
   "truths": [
    "The affected tests are green",
    "The small and the standard feature behave as D1 to D7 say",
    "No hard reminder is weaker and no check layer is new"
   ],
   "artifacts": [
    {
     "path": "docs/history/two-stops/evidence/drives.md",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D10"
   ],
   "prohibitions": [
    "No hard reminder goes or gets weaker",
    "No kept test is skipped or made weaker"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- test --affected --base main"
 }
]
```

| id | title | files | deps | you see | proof |
|---|---|---|---|---|---|
| ts-1 | Ask for a separate tester on standard and high-risk work only | see the JSON | — | A small feature with no tester cell is not refused for the missing tester | `bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures --test integration_queue_contract --test knowledge_ratchet --test pointer_integrity && bash scripts/own-profile.sh cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` |
| ts-2 | Stop one time for the owner on the scope | see the JSON | ts-1 | On standard and high-risk work no auto-approval passes before the owner answered the scope, at each bypass level | `bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures --test integration_queue_contract --test knowledge_ratchet --test pointer_integrity && bash scripts/own-profile.sh cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` |
| ts-3 | Do the bookkeeping of a plan in one command | see the JSON | ts-2 | One merged gate command takes a finished plan to added cells | `bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures --test integration_queue_contract --test knowledge_ratchet --test pointer_integrity && bash scripts/own-profile.sh cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` |
| ts-4 | State the two stops and the tester rule in one home each | see the JSON | ts-1, ts-2, ts-3 | LEADER.md and the skills name two stops and the tester rule by lane, and no text says the opposite | `bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test rule_index_parity --test agents_block_render_parity --test skill_command_refs --test verb_doctrine_home --test instruction_laws --test knowledge_ratchet --test pointer_integrity --test repository_text_rules` |
| ts-5 | Prove the two stops on the candidate | see the JSON | ts-1, ts-2, ts-3, ts-4 | The affected tests are green | `bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- test --affected --base main` |

## Test matrix

| Criterion | Check |
|---|---|
| D1 | Pass when a small feature with no tester merges after a green test record and is refused with no record |
| D2 | Pass when the same feature in standard is refused with no tester |
| D3, D4 | Pass when `--merge --actor auto` on standard gives GATE_SCOPE_PENDING before the answer and passes after it, at level total too |
| D5 | Pass when small passes with level off, and a hard-gate flag gives GATE_SCOPE_PENDING |
| D6 | Pass when `--name uat --actor auto` is refused |
| D7 | Pass when one merged command gives added cells |

## Open Questions

(none for these cells)

## Out of scope

A release, the shorter LEADER.md, fewer hook processes, a default model in the model guard.
