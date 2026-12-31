---
artifact_contract: bee-plan/v2
mode: high-risk
---

# Plan: lean prompt

## Summary

A leader reads one short file at the start, and finds the detail in the skill that uses it. One tool call starts two bee processes in place of up to seven. A forgotten model gets a cheaper default. Four skills with an outward effect wait for the user.

Mode: `high-risk` — 2 risk flags: audit-security, covered-contract-change.
Why this is the least workflow that protects the work: the change joins the guards into one process and moves the rules that agents obey, so a second person compares each guard and each order with main.
Playbook: skills/bee-planning/playbooks/feature/feature.md.
No hat wave: the owner approved the rule table and the scope. One advisor consult checks the plan.

## Requirements (from CONTEXT.md)

- D1: a short LEADER.md. Cells: lp-3, lp-5
- D2: one home for each rule. Cells: lp-3, lp-5
- D3: no rule is lost. Cells: lp-3, lp-5
- D4: text that depends on a fact. Cells: lp-2, lp-3, lp-5
- D5: skills that only the user starts. Cells: lp-4, lp-5
- D6: fewer hook processes. Cells: lp-1, lp-5
- D7: a default model. Cells: lp-2, lp-5
- D8: no reminder weaker, no new check. Cells: lp-1, lp-2, lp-3, lp-4, lp-5

## Load-bearing claims

A `read` row quotes the line at its anchor.

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | One entry runs one hook for each process. | read | packages/bee-rs/crates/bee/src/hooks/mod.rs:226 | "write-guard" => write_guard::run(&rest, &stdin_str), |
| 2 | A call with no role gets a refusal. | read | packages/bee-rs/crates/bee/src/hooks/model_guard.rs:1661 | deny(reason, "bare-denied", None, None, subagent_type) |
| 3 | The rule index must name the file of each marker. | read | packages/bee-rs/crates/bee/tests/rule_index_parity.rs:41 | const PLAYBOOKS_DIR: &str = "packages/bee/playbooks"; |
| 4 | LEADER.md sends the reader to a second file for the rest of a rule. | read | packages/bee/LEADER.md:55 | Detail: leader-detail § agents-gates-never-self-approved. |
| 5 | A test lists each text that names a skill which only the user starts. | read | packages/bee-rs/crates/bee/tests/agent_context_surface/mod.rs:59 | const LISTED_NAMES: &[(&str, &str, &str)] = &[ |

## Discovery

LEADER.md has 366 lines and 3019 words, and leader-detail.md has 1869 words more. One hook process took 2 to 10 ms on this machine, so the join saves little time for each call; its gain is one place for the order of the guards.

## Approach

Keep each hook function and join only the entry. Rejected: one new guard that holds all rules, because it would need a new proof for each rule. Rejected: a LEADER.md that imports the detail files, because an import loads all of it at the start. Rejected: a word limit in a test, because the owner wants no new check.

Waves: one cell after the other, because the cells share the hooks, the rendered files and one git index.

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
   "reason": "lp-1 and lp-2"
  },
  {
   "stage": "independent-test",
   "classification": "required",
   "role": "test",
   "reason": "lp-5"
  },
  {
   "stage": "consolidation",
   "classification": "required",
   "role": "writer",
   "reason": "lp-3 and lp-4"
  },
  {
   "stage": "advisor-check",
   "classification": "required",
   "role": "review",
   "reason": "One read-only consult on the plan before the build; the advisor model has no quota until 2026-12-30, so the configured review role does it"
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
| New wiring meets an old program and no guard runs | onboard/hooks_wiring.rs | Onboarding asks the installed program first; the plugin and Codex wiring stay |
| A guard stops working in the joined process | hooks/mod.rs | The same functions run; lp-1 and lp-5 compare each refusal with the old wiring |
| One hook error hides the next guard | hooks/mod.rs | Each part fails open alone, each part runs, and the refusals are joined |
| A rule is lost in the move | LEADER.md | The table L1 to L51, and lp-5 searches each old order |
| The default model hides a wrong dispatch | model_guard.rs | The cell worker, the role brief and an unknown role stay refused; the log names the default |
| The unattended loop needs a skill that only the user starts | bee-herding | lp-4 proves a dry run |

## Shape

lp-1 and lp-2 change the program, lp-3 and lp-4 move the texts, lp-5 proves it.

## Cells — current slice (preview)

```json
[
 {
  "id": "lp-1",
  "feature": "lean-prompt",
  "title": "Start one hook process before a tool and one after it",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [],
  "decisions": [
   "D6",
   "D8"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/hooks/**",
   "packages/bee-rs/crates/bee/src/onboard/**",
   "packages/bee-rs/crates/bee/src/devtools/**",
   "packages/bee-rs/crates/bee/src/doctor.rs",
   "packages/bee-rs/crates/bee/src/router.rs",
   "packages/bee-rs/crates/bee/src/herding/run.rs",
   "packages/bee-rs/crates/bee/src/verbs/report_errors.rs",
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
   "skills/**",
   "AGENTS.md",
   "README.md",
   "docs/product-description/**"
  ],
  "read_first": [
   "docs/history/lean-prompt/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/hooks/mod.rs",
   "packages/bee/hooks/hooks.json",
   "packages/bee-rs/crates/bee/src/devtools/hook_manifests.rs",
   "packages/bee-rs/crates/bee/src/onboard/hooks_wiring.rs",
   "docs/knowledge/areas/hook-runtime/catalog-projections-and-activation.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-boundary-discipline",
   "bee-principle-smallest-honest-shape"
  ],
  "regen_obligation_ack": "wave-barrier",
  "action": "Today one Bash call in an onboarded Claude project starts write-guard, worker-guard and activity before the tool, and tools-logger and activity after it. 1) Give `bee hook` two names, `pre-tool` and `post-tool`, also in the list of router.rs. Each reads stdin one time and runs, in one process, the parts that the project settings of Claude (.claude/settings.json) wire today for the tool of the payload, with these matchers in one table. 2) SCOPE: only the project settings that onboarding writes for Claude. The Codex wiring stays, because a changed command is skipped until the owner trusts it. The plugin manifest stays, because the marketplace updates it without the program, and its guards differ (supply-chain). Write these two reasons in the knowledge page. 3) Each part runs and decides; a refusal does not stop the next part. Join the refusal texts, exit 2 when one part refused, and print no stdout then. A part that cannot decide keeps its fail-open line, and a panic in one part is caught and does not stop the next one. 4) One stdout holds at most one JSON object. Join `additionalContext` and `systemMessage` by line; `decision`, `reason`, `updatedInput` and `permissionDecision` pass through from the part that owns them. Use the buffered forms of the parts. After the tool, activity can print `{decision: block}` (activity.rs:205): nothing may be lost there. 5) The switches of config `hooks.*`, the rules of a herded pane (marker_short_circuits, run_herded), the crash log, the error ledger and the dispatch log apply to each part as today, with the same rows. 6) A new wiring with an old program must never happen, because no guard would run: onboarding writes `pre-tool` and `post-tool` only when the program that the project has installed (.bee/bin/bee) lists them in `hook --help` (a probe exists in herding/run.rs near line 3628); else it writes the wiring of today. This repo has an old program installed, so its tracked .claude/settings.json does not change in this cell. The old names keep working. Onboarding replaces the old bee entries and keeps the entries of the user. 7) herding/run.rs:3651 accepts settings for a read-only run only when they contain `hook worker-guard`: accept `hook pre-tool` too, and prove one read-only start (no model call needed when a dry run shows the settings check). Look for each other reader of a hook name in settings (doctor, onboarding checks, uninstall). Join Stop, SubagentStop, SessionEnd and UserPromptSubmit entries: not in this cell. 8) Measure one Bash call before and after: number of processes and the median time of 20 runs. Drive for the tools Bash, Read, Edit, Agent and one MCP tool: an allowed call; each guard with a refusal (a comment write, a full-suite run by a worker, a bare Agent call, a `.env` read), a call that two parts refuse, a note with no home after a Bash call, a herded pane, a hook that is switched off in config, old wiring against new wiring, and compare text and exit code; the activity record and the tool log after each.  Prove the behavior by driving the built program in a throwaway onboarded repo under .bee/tmp/lp-1/ (never a state verb, `hook session-init` or `hook session-close` against the store of this repo) and put input, output and exit code in the report. The driver `.bee/verify/verify-app/control-bee` has steps that run `rm -rf` (`launch`, `newrepo`); do not use these two. Rules of this repo: write no code comment, and when a comment that exists becomes false, correct or remove that sentence only; read the root LEADER.md for cargo; run `bee dev regen` with the program of this checkout when a rendered source changes, and restore .claude/skills changes that are not yours. Add no test, limit or check layer (D8); change an existing test only when the text or list that it asserts moves. Update the knowledge page that owns the behavior in the same commit. Copy the verify command word for word as the first segment of `proof`, and use `\"reaction\": \"partial\"` only with a `stopped` line. Name a principle by its full slug (`bee-principle-...`). MACHINE POLICY: never delete a folder, never `rm -rf`, clean up nothing; a file that a move makes empty goes with `rm <one explicit relative path>`. Commit one time on wt/lean-prompt with the trailer `cell: lp-1`.",
  "must_haves": {
   "why": "The owner wants agents that read less and make a product faster with good quality.",
   "out_of_scope": [
    "a release",
    "a new test, limit or check layer",
    "a change of the gates"
   ],
   "truths": [
    "In a Claude project with the new program one tool call starts one bee process before the tool and one after it",
    "Onboarding with an old program installed writes the old wiring",
    "Each refusal has the same text and exit code as with the old wiring",
    "The activity record and the logs hold the same lines as before",
    "The old hook names still work"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/hooks/mod.rs",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D8"
   ],
   "prohibitions": [
    "No hard reminder goes or gets weaker",
    "No kept test is skipped or made weaker"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures --test integration_queue_contract --test knowledge_ratchet --test pointer_integrity --test repository_text_rules && bash scripts/own-profile.sh cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -- -D warnings"
 },
 {
  "id": "lp-2",
  "feature": "lean-prompt",
  "title": "Pick a default model in place of a refusal, and print two notes only when they apply",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "lp-1"
  ],
  "decisions": [
   "D4",
   "D7",
   "D8"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/hooks/**",
   "packages/bee-rs/crates/bee/src/verbs/drivers/**",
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
   "skills/**",
   "AGENTS.md",
   "README.md",
   "docs/product-description/**"
  ],
  "read_first": [
   "docs/history/lean-prompt/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/hooks/model_guard.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_init.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_preamble/render.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_preamble/supervisor.rs",
   "packages/bee/playbooks/leader-detail.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-boundary-discipline",
   "bee-principle-smallest-honest-shape"
  ],
  "regen_obligation_ack": "wave-barrier",
  "action": "1) model_guard.rs, the last branch of evaluate_claude_model (`bare-denied`): a call with no role, no model and no bee agent no longer gets a refusal. The guard sets the `model` field to the configured model and lets the call run, in the way that `repair` does it for the other repairs, with a note that names the model and the door `bee dispatch prepare`. The default is only for the built-in types general-purpose, claude, Explore, Plan and web-fetch, and for a call with no type. A `fork` runs on the model of the session whatever the field says, and a custom agent can name its own model: these and each other type keep the refusal of today. The role is `read` for an agent type that only reads (Explore, Plan, web-fetch), else `generation`. The transport word in the dispatch log is new and says that a default was picked. 2) These stay refusals with their text of today: a hand-written bee role brief, a role or model that nothing configures, a feature with an approved role plan that needs a stage, a cell worker, a retired agent name, and a role that resolves to a cli or herding worker or to no model (there is no default to pick then). The types that can write (general-purpose, claude, no type) also keep the refusal when the feature of the session has an approved role plan, or when the prompt names a cell id that the store has: such a call is work of a cell with no claim. Explore, Plan and web-fetch get the default in each case. Codex spawns do not change. 3) session-init: print the note on the supervisor (text of the item `A supervisor session of this project may have opened you` in packages/bee/LEADER.md) only when `BEE_LEAD_CORR` is set, and the note on `waggledance hold` (rule agents-hold-handed-out-work) only when `waggledance` is on PATH. A compact start prints them too. lp-3 removes the two texts from LEADER.md; do not edit it here. Drive: a bare general-purpose call with and without an approved role plan, the prompt `Implement cell <a real id>`, a bare Explore call, each refusal of point 2, session-init with and without the variable, and with a PATH that has no waggledance. Prove the behavior by driving the built program in a throwaway onboarded repo under .bee/tmp/lp-2/ (never a state verb, `hook session-init` or `hook session-close` against the store of this repo) and put input, output and exit code in the report. The driver `.bee/verify/verify-app/control-bee` has steps that run `rm -rf` (`launch`, `newrepo`); do not use these two. Rules of this repo: write no code comment, and when a comment that exists becomes false, correct or remove that sentence only; read the root LEADER.md for cargo; run `bee dev regen` with the program of this checkout when a rendered source changes, and restore .claude/skills changes that are not yours. Add no test, limit or check layer (D8); change an existing test only when the text or list that it asserts moves. Update the knowledge page that owns the behavior in the same commit. Copy the verify command word for word as the first segment of `proof`, and use `\"reaction\": \"partial\"` only with a `stopped` line. Name a principle by its full slug (`bee-principle-...`). MACHINE POLICY: never delete a folder, never `rm -rf`, clean up nothing; a file that a move makes empty goes with `rm <one explicit relative path>`. Commit one time on wt/lean-prompt with the trailer `cell: lp-2`.",
  "must_haves": {
   "why": "The owner wants agents that read less and make a product faster with good quality.",
   "out_of_scope": [
    "a release",
    "a new test, limit or check layer",
    "a change of the gates"
   ],
   "truths": [
    "A bare Agent call runs on a configured cheaper model and the answer says so",
    "Each refusal of point 2 stays",
    "The two notes are printed only when their fact is true",
    "A bare call that can write stays refused for the work of a cell"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/hooks/model_guard.rs",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D8"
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
  "id": "lp-3",
  "feature": "lean-prompt",
  "title": "Cut LEADER.md to about 100 lines and give each rule one home",
  "lane": "high-risk",
  "role": "writer",
  "status": "open",
  "deps": [
   "lp-2"
  ],
  "decisions": [
   "D1",
   "D2",
   "D3",
   "D4",
   "D8",
   "ad420378-6b01-4cc7-84c8-274675fea166"
  ],
  "files": [
   "docs/knowledge/**",
   "docs/history/lean-prompt/delivery.md",
   "packages/bee-rs/crates/bee/tests/**",
   "packages/bee-rs/crates/bee/src/hooks/session_preamble/**",
   "packages/bee-rs/crates/bee/src/onboard/**",
   "packages/bee-rs/crates/bee/src/verbs/knowledge/**",
   "packages/bee-rs/crates/bee/src/verbs/bench_group.rs",
   "LEADER.md",
   "expertise/**",
   ".bee/expertise/**",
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
   "skills/**",
   "AGENTS.md",
   "README.md",
   "docs/product-description/**"
  ],
  "read_first": [
   "docs/history/lean-prompt/CONTEXT.md",
   "packages/bee/LEADER.md",
   "packages/bee/playbooks/leader-detail.md",
   "docs/history/better-hard-reminders/rule-table.md",
   "docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md",
   "packages/bee-rs/crates/bee/tests/rule_index_parity.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-one-fact-one-home"
  ],
  "regen_obligation_ack": "wave-barrier",
  "action": "Follow Part 3 of the rule table (rows L1 to L51) with the commits of the features better-hard-reminders and two-stops, and of lp-1 and lp-2, taken into account. 1) New packages/bee/LEADER.md: about 100 lines and at most 1300 words. For each line ask: would an agent do wrong without it, and can it not find it in the code, a hook or a refusal? Order: what bee is (2 lines); the boundaries (state by CLI, no source edit before the gate, the two stops, worktree first, secrets); work (class and skill, one dispatch door, who writes and who tests, proof before a claim, red base); talk (the language of the owner, a question is a question, act on reversible work, one next action, plain words); close (capture, one commit per cell, record a mistake); the list of playbooks with their read-when. A line says the rule and the reason in one sentence where the reason changes what an agent does. No line repeats AGENTS.md. 2) Move each row with the proposal `Move` or `Line; details ...` to the named skill reference or playbook, only when the text is not there already; merge it with the text that is there, and do not paste a copy. The scope message and the two gate commands go to skills/bee-hive/references/gates-and-delegation.md. The skills bodies stay lean: put detail in a reference file and name when to read it. 3) leader-detail.md: each section goes to its home, then the file goes. Remove the pointers `Detail: leader-detail ...`, its row in the playbook lists, the onboarding list and the tests that name it. Say what happens with .bee/playbooks/leader-detail.md in a project that updates: onboarding must not leave a stale file that LEADER.md does not name, in the way it treats other retired files. L11 (agents-name-applied-principles) and L46 (agents-one-commit-per-cell) stay as one marked line in LEADER.md. L43 (agents-hold-handed-out-work) keeps its marked text in one playbook, and the session-start hook prints it when its fact is true. L33 (agents-never-zero-execution-workers) keeps its text of today, word for word, in LEADER.md or in a playbook that LEADER.md names: a new text of it is a question for the owner. L23 (the `Triage:` line before the first tool call) stays as one line in LEADER.md, because the skill loads after that moment. 4) Each rule id with a marker today keeps one marker in LEADER.md or a playbook, and its index row names the right file. expertise/review.md:133 names two sections of LEADER.md: correct it with the move. 5) verb-shapes.md stays; remove the lines that the refusal of the verb already says. The texts that code or a test reads by its words: `Drop::LeaderSection` in verbs/bench_group.rs, `## Act. Don't ask.` and `**Plain replies**` in rule_index_parity.rs, the leader-detail readers in agent_context_surface/mod.rs, verbs/knowledge/check.rs, and the read limit of the write guard against the order to read LEADER.md in full. Keep the words or move both sides in the same commit. The floor of 7 named playbooks stays. 6) A test changes only where it lists a file, a heading or a text that moved; say each one in the report. No rule of a test gets weaker. 7) docs/history/lean-prompt/delivery.md: one table with L1 to L51, each with its home now; the word and line counts before and after of LEADER.md, the playbooks and the skills; the changed knowledge pages; what is not proven. The total of the text that a leader reads at the start must go down, and the total of all changed files must not go up. STE prose, no deferral word. Rules of this repo: write no code comment, and when a comment that exists becomes false, correct or remove that sentence only; read the root LEADER.md for cargo; run `bee dev regen` with the program of this checkout when a rendered source changes, and restore .claude/skills changes that are not yours. Add no test, limit or check layer (D8); change an existing test only when the text or list that it asserts moves. Update the knowledge page that owns the behavior in the same commit. Copy the verify command word for word as the first segment of `proof`, and use `\"reaction\": \"partial\"` only with a `stopped` line. Name a principle by its full slug (`bee-principle-...`). MACHINE POLICY: never delete a folder, never `rm -rf`, clean up nothing; a file that a move makes empty goes with `rm <one explicit relative path>`. Commit one time on wt/lean-prompt with the trailer `cell: lp-3`.",
  "must_haves": {
   "why": "The owner wants agents that read less and make a product faster with good quality.",
   "out_of_scope": [
    "a release",
    "a new test, limit or check layer",
    "a change of the gates"
   ],
   "truths": [
    "LEADER.md has about 100 lines and at most 1300 words",
    "Each row L1 to L51 has a home that delivery.md names, and the text is there",
    "Each rule id that had a marker still has one marker and one index row",
    "No file names leader-detail.md as a live playbook"
   ],
   "artifacts": [
    {
     "path": "packages/bee/LEADER.md",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D8"
   ],
   "prohibitions": [
    "No hard reminder goes or gets weaker",
    "No kept test is skipped or made weaker"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test rule_index_parity --test agents_block_render_parity --test skill_command_refs --test verb_doctrine_home --test instruction_laws --test knowledge_ratchet --test pointer_integrity --test repository_text_rules --test agent_context_surface --test agent_text_unhobbled && bash scripts/own-profile.sh cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -- -D warnings"
 },
 {
  "id": "lp-4",
  "feature": "lean-prompt",
  "title": "Let four skills with an outward effect start only when the user types them",
  "lane": "high-risk",
  "role": "writer",
  "status": "open",
  "deps": [
   "lp-3"
  ],
  "decisions": [
   "D5",
   "D8",
   "ad420378-6b01-4cc7-84c8-274675fea166"
  ],
  "files": [
   "docs/knowledge/**",
   "docs/history/lean-prompt/delivery.md",
   "packages/bee-rs/crates/bee/tests/**",
   "packages/bee-rs/crates/bee/src/onboard/**",
   "packages/bee-rs/crates/bee/src/devtools/**",
   "packages/bee-rs/crates/bee/src/verbs/state_group/**",
   "packages/bee-rs/crates/bee/src/hooks/**",
   "packages/bee-rs/crates/bee/src/herding/**",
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
   "skills/**",
   "AGENTS.md",
   "README.md",
   "docs/product-description/**"
  ],
  "read_first": [
   "docs/history/lean-prompt/CONTEXT.md",
   "skills/bee-deep-verify/SKILL.md",
   "skills/bee-deploying/SKILL.md",
   "skills/bee-evolving/SKILL.md",
   "skills/bee-herding/SKILL.md",
   "skills/bee-reviewing/SKILL.md",
   "packages/bee-rs/crates/bee/tests/agent_context_surface/mod.rs",
   "packages/bee-rs/crates/bee/src/herding/control_loop.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-one-fact-one-home"
  ],
  "regen_obligation_ack": "wave-barrier",
  "action": "1) Set `disable-model-invocation: true` on bee-deploying, bee-evolving, bee-herding and bee-reviewing in the way that the skills which have it do it, for each runtime that the renderer serves. Say what a runtime without this flag does. 2) An agent can no longer start them with the Skill tool. Find each text that orders an agent to start or load one of the four (skills, playbooks, prompts, LEADER.md, README.md, knowledge pages, refusal texts of the program). Change it so: when the user or the owner asked for the review, the deploy or the herding in words (a leader that a supervisor started has nobody who types), the agent reads that SKILL.md by its path and follows it; else it names `/<skill>` to the user and does not start it. Give this rule one home in bee-hive and let the other texts point there or say nothing. The program prints `Continue bee-{phase}` as next action (verbs/state_group/policy.rs): for the phase reviewing it must not order a Skill call. The user must not lose the plain words `review this`. The duty to handle a due review finding (bee-hive/references/routing-and-contracts.md:142) stays without a request: point it at the file that holds the Finish rule. 3) The unattended loop: `bee herding control-loop` reads references/<role>-prompt.md by path, but references/dispatch-prompt.md and merge-prompt.md say `Load and follow the bee-herding skill`: make them name the files to read. Prove by reading and by one dry run with the built program that no step of the loop needs the Skill tool for bee-herding or bee-reviewing; repair the prompt text when one does. The same for the draft entry of bee-evolving from bee-eval-upkeep. 4) The lists of tests that name the refused skills (LISTED_NAMES in tests/agent_context_surface/mod.rs) want a row for each file that names a refused skill, and about 41 files name one of the four. First remove a name that says nothing useful there; give the rest a row with its true reason. Do not make the test accept a name without a row. 5) Update the skill lists of README.md and the knowledge pages, and delivery.md. STE prose. Rules of this repo: write no code comment, and when a comment that exists becomes false, correct or remove that sentence only; read the root LEADER.md for cargo; run `bee dev regen` with the program of this checkout when a rendered source changes, and restore .claude/skills changes that are not yours. Add no test, limit or check layer (D8); change an existing test only when the text or list that it asserts moves. Update the knowledge page that owns the behavior in the same commit. Copy the verify command word for word as the first segment of `proof`, and use `\"reaction\": \"partial\"` only with a `stopped` line. Name a principle by its full slug (`bee-principle-...`). MACHINE POLICY: never delete a folder, never `rm -rf`, clean up nothing; a file that a move makes empty goes with `rm <one explicit relative path>`. Commit one time on wt/lean-prompt with the trailer `cell: lp-4`.",
  "must_haves": {
   "why": "The owner wants agents that read less and make a product faster with good quality.",
   "out_of_scope": [
    "a release",
    "a new test, limit or check layer",
    "a change of the gates"
   ],
   "truths": [
    "The four skills cannot be started by an agent on its own",
    "The unattended loop and the draft entry still start",
    "A user who asks for a review in plain words gets a way that works"
   ],
   "artifacts": [
    {
     "path": "skills/bee-reviewing/SKILL.md",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D8"
   ],
   "prohibitions": [
    "No hard reminder goes or gets weaker",
    "No kept test is skipped or made weaker"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test rule_index_parity --test agents_block_render_parity --test skill_command_refs --test verb_doctrine_home --test instruction_laws --test knowledge_ratchet --test pointer_integrity --test repository_text_rules --test agent_context_surface --test agent_text_unhobbled && bash scripts/own-profile.sh cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -- -D warnings"
 },
 {
  "id": "lp-5",
  "feature": "lean-prompt",
  "title": "Prove the lean prompt on the candidate",
  "lane": "high-risk",
  "role": "test",
  "status": "open",
  "deps": [
   "lp-1",
   "lp-2",
   "lp-3",
   "lp-4"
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
   "ad420378-6b01-4cc7-84c8-274675fea166"
  ],
  "files": [
   "docs/history/lean-prompt/evidence/drives.md"
  ],
  "read_first": [
   "docs/history/lean-prompt/CONTEXT.md",
   "docs/history/lean-prompt/plan.md",
   "docs/history/lean-prompt/delivery.md",
   "docs/history/better-hard-reminders/rule-table.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-prove-it-works"
  ],
  "regen_obligation_ack": "wave-barrier",
  "action": "You did not write the code or the texts. 1) On the committed candidate run the verify command one time; build the program first and work on the other points while it runs. 2) Rules: take the old LEADER.md and leader-detail.md (`git show main:packages/bee/LEADER.md`, `git show main:packages/bee/playbooks/leader-detail.md`). For each sentence that orders something, find its home in the candidate: LEADER.md, a skill, a playbook, a hook or a refusal. List each order with no home and each order whose meaning changed. 3) Hooks: in throwaway onboarded repos under .bee/tmp/lp-5/ compare the program of main with the candidate, old wiring against new wiring (a project onboarded with the candidate installed): an allowed call and one refusal for each guard, the text, the exit code, the activity record, the tool log, a config with a hook switched off, a herded pane, and a guard that cannot decide. Count the processes. 4) The model guard: a bare call and each refusal that must stay. The two notes of session-init. 5) Skills: the flag on the four; a search for a text that orders an agent to start one of them; the loop of bee-herding with a dry run. 6) Onboard a repo with the released program, then update it with the candidate: the new wiring, the entries of the user, no stale leader-detail.md. Your pane refuses some verbs (`bee gate`, `claude`, a full-suite run): put those steps in one script .bee/tmp/lp-5/leader-steps.sh that runs alone, prints each command with output and exit code, deletes nothing and ends in about one minute; name it in the report and do not wait for it. Include one real `claude -p` start in a throwaway repo that shows which text a leader gets and that a bare Agent call runs. 7) Read the diff against main. Name each line that makes a guard weaker, each new test, limit or check layer, and each text that contradicts the code. Report each entry point as passed, failed, missing or skipped, and if a red is red on main too. Write the raw output to docs/history/lean-prompt/evidence/drives.md and commit only that file with the trailer `cell: lp-5`. Change no product file and write no test. Copy the verify command word for word as the first segment of `proof`. Name a principle by its full slug. MACHINE POLICY: remove no folder and clean up nothing. Do not use control-bee `launch` and `newrepo`.",
  "must_haves": {
   "why": "The owner wants agents that read less and make a product faster with good quality.",
   "out_of_scope": [
    "a release",
    "a new test, limit or check layer",
    "a change of the gates"
   ],
   "truths": [
    "The affected tests are green",
    "No order of the old LEADER.md is lost",
    "No guard is weaker and no check layer is new"
   ],
   "artifacts": [
    {
     "path": "docs/history/lean-prompt/evidence/drives.md",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D8"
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
| lp-1 | Start one hook process before a tool and one after it | see the JSON | — | In a Claude project with the new program one tool call starts one bee process before the tool and one after it | `bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures --test integration_queue_contract --test knowledge_ratchet --test pointer_integrity --test repository_text_rules && bash scripts/own-profile.sh cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` |
| lp-2 | Pick a default model in place of a refusal, and print two notes only when they apply | see the JSON | lp-1 | A bare Agent call runs on a configured cheaper model and the answer says so | `bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures --test integration_queue_contract --test knowledge_ratchet --test pointer_integrity && bash scripts/own-profile.sh cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` |
| lp-3 | Cut LEADER.md to about 100 lines and give each rule one home | see the JSON | lp-2 | LEADER.md has about 100 lines and at most 1300 words | `bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test rule_index_parity --test agents_block_render_parity --test skill_command_refs --test verb_doctrine_home --test instruction_laws --test knowledge_ratchet --test pointer_integrity --test repository_text_rules --test agent_context_surface --test agent_text_unhobbled && bash scripts/own-profile.sh cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` |
| lp-4 | Let four skills with an outward effect start only when the user types them | see the JSON | lp-3 | The four skills cannot be started by an agent on its own | `bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test rule_index_parity --test agents_block_render_parity --test skill_command_refs --test verb_doctrine_home --test instruction_laws --test knowledge_ratchet --test pointer_integrity --test repository_text_rules --test agent_context_surface --test agent_text_unhobbled && bash scripts/own-profile.sh cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` |
| lp-5 | Prove the lean prompt on the candidate | see the JSON | lp-1, lp-2, lp-3, lp-4 | The affected tests are green | `bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- test --affected --base main` |

## Test matrix

| Criterion | Check |
|---|---|
| D1 | Pass when `wc` gives about 100 lines and at most 1300 words |
| D2, D3 | Pass when each order of the old files has one home |
| D4 | Pass when session-init prints each note only with its fact |
| D5 | Pass when the four skills have the flag and the loop starts |
| D6 | Pass when one tool call starts one process before and one after, with the same refusals |
| D7 | Pass when a bare call runs with a default and each named refusal stays |

## Open Questions

(none for these cells)

## Out of scope

A release, a change of the gates, one shared base for the two supervisor playbooks, one line for the stop messages.
