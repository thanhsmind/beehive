---
artifact_contract: bee-plan/v2
mode: high-risk
---

# Plan: Code navigation with SWELSP

## Summary

An agent asks Bee for one definition or for the uses of a symbol and reads less code. The answer names what it does not know, so a missing answer never removes a check. The function is off until an owner turns it on.

Mode: `high-risk` — 3 risk flags: public-contracts, multi-domain, covered-contract-change.
Why this is the least workflow that protects the work: a process that Bee owns and a path rule can leak code between two worktrees, so one independent person writes the proof first.
Playbook: skills/bee-planning/playbooks/feature/feature.md.
architect skipped: the PRD fixes the operations and the states; the survey run fixed the split between the Python program and Rust.
tutorial skipped: the handbook page of snav-5 is the page of the caller.

## Requirements (from CONTEXT.md)

- D1: see CONTEXT.md. Cells: snav-1, snav-5, snav-8
- D2: see CONTEXT.md. Cells: snav-1, snav-8
- D3: see CONTEXT.md. Cells: snav-1, snav-5, snav-8
- D4: see CONTEXT.md. Cells: snav-1, snav-3, snav-5
- D5: see CONTEXT.md. Cells: snav-2, snav-14
- D6: see CONTEXT.md. Cells: snav-2
- D7: see CONTEXT.md. Cells: snav-1, snav-2, snav-8
- D8: see CONTEXT.md. Cells: snav-1
- D9: see CONTEXT.md. Cells: snav-2, snav-3
- D10: see CONTEXT.md. Cells: snav-2, snav-5, snav-13
- D11: see CONTEXT.md. Cells: snav-13, snav-14
- D12: see CONTEXT.md. Cells: snav-4, snav-6, snav-11, snav-7
- D13: see CONTEXT.md. Cells: snav-8, snav-9, snav-10, snav-11, snav-12, snav-13
- D14: see CONTEXT.md. Cells: snav-8, snav-9, snav-10, snav-12
- D15: see CONTEXT.md. Cells: snav-8, snav-9, snav-10, snav-12

## Load-bearing claims

A `read` row quotes the line at its anchor.

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The global layer is a file of the user, outside the project. | read | packages/bee-rs/crates/bee/src/config_layers.rs:19 | Layer::Global => global_dir.map(|dir| dir.join("config.json")), |
| 2 | A PostToolUse hook gives context to the agent with one JSON key. | read | packages/bee-rs/crates/bee/src/hooks/supply_chain/mod.rs:110 | "additionalContext": text, |
| 3 | The guard keeps agents out of the global config folder. | read | packages/bee-rs/crates/bee/src/hooks/write_guard/guards.rs:1256 | "BEEHIVE_CONFIG_DIR", |
| 4 | The wiring of a hook has one source for all hosts. | read | packages/bee-rs/crates/bee/src/devtools/hook_manifests.rs:157 | group!(BOTH, Some("Bash"), [("bee-supply-chain.mjs", "bee: supply-chain check")]), |

## Discovery

- `survey.md` has the pins, the licences, the child processes and the first real query.
- Two `tsserver` processes and Python use about 580 MB for this repository, so a backend must end after an idle time.
- The language server has its own process group. A kill of one group leaves it.

## Approach

One Python program asks SWELSP for raw answers, and Rust decides. Rejected: a call of `swelsp call`, because its text has no positions, versions or states. The unchanged bridge of SWELSP, because it installs packages, writes in the project and selects one language by file count. An MCP server, because each host then needs a registration and each session loads the schemas.

## Waves

snav-1 and snav-4 together. Then snav-2. Then snav-3 and snav-5 together. The languages follow: snav-8 with snav-11, then snav-9, snav-10, snav-12 and snav-13 in this order. snav-6 judges the final commit. snav-7 comes after it and makes the A/B test. snav-14 repairs the storage guard and two small faults that snav-6 found; snav-15 takes the power from a self-given name in --approved-by. snav-16 takes it also from older records and calls the name a claim in each text. snav-17 reads each record that a proof names, at the cap and at the close. snav-18 compares each acceptance and merge with the trusted base of main. snav-19 takes the pressure to reach verified out of the texts. snav-20 compares with the default branch also when the main checkout stands elsewhere. snav-21 lets no decision that an agent can write close a gap. snav-22 repairs the three faults of the trust round. snav-23 reads no part of a commit that is unclear as absent. snav-24 closes the five faults of the third trust round. snav-25 closes the rests of the fourth one and an unreadable Cargo.toml. snav-26 closes the two faults of the fifth one: a dependency that a manifest loses in silence. snav-27 covers the 49 changed files that no page of the feature map names. snav-28 repairs the two product causes of the failed live rows P01, P05 and H48. snav-6 then judges again.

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
   "reason": "snav-1 to snav-3"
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
   "reason": "snav-4 before the code is seen, snav-6 after it"
  },
  {
   "stage": "agent-prompts",
   "classification": "required",
   "role": "docs",
   "reason": "snav-5"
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
   "stage": "advisor-check",
   "classification": "required",
   "role": "advisor",
   "reason": "One read-only consult on the contract before the build"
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

| Component | Risk | Lands in | Proof |
|---|---|---|---|
| Processes that stay after a kill | HIGH | snav-1 | N05 with the process view |
| Content of one worktree in the answer for another | HIGH | snav-1, snav-2 | N04 |
| A path that leaves the root | HIGH | snav-1, snav-2 | N09 |
| An empty answer that is false | HIGH | snav-2 | N06 and beltEnv |
| Code of the project that a language server runs | HIGH | snav-8, snav-9, snav-10 | L05 to L07 with traps |
| A changed shell output | MEDIUM | snav-3 | N07 |

## Shape

Two slices. This one is the adapter for TypeScript, JavaScript, Python, Rust and Go, the hook and the texts. Slice 2 is the link to the feature map and the A/B runs, and starts when v3.4 reports its commit.

## Cells — current slice (preview)

| id | title | files | deps | you see | proof |
|---|---|---|---|---|---|
| snav-1 | Start and stop one SWELSP backend for a worktree and show the outline of a file with bee nav | packages/bee-rs/crates/bee/src/verbs/nav/mod.rs, packages/bee-rs/crates/bee/src/verbs/nav/config.rs, packages/bee-rs/crates/bee/src/verbs/nav/backend.rs | — | bee nav overview on a copy of a real TypeScript file of this repository gives the full names, kinds and line ranges through SWELSP, and no body | contract cases and matrix run |
| snav-2 | Give one definition, the uses of a symbol and names for search hits with bee nav | packages/bee-rs/crates/bee/src/verbs/nav/definition.rs, packages/bee-rs/crates/bee/src/verbs/nav/references.rs, packages/bee-rs/crates/bee/src/verbs/nav/annotate.rs | snav-1 | references on beltEnv in .pi/extensions/bee-guard/state.ts gives 17 uses by file and enclosing symbol, with import and call told apart | contract cases and matrix run |
| snav-3 | Name the symbol around each search hit for the agent without a change of the shell output | packages/bee-rs/crates/bee/src/hooks/nav_annotate.rs, packages/bee-rs/crates/bee/src/hooks/mod.rs, packages/bee-rs/crates/bee/src/devtools/hook_manifests.rs | snav-2 | With auto and a live backend, a Bash or Grep result with path:line: adds the innermost symbol and its range as context | contract cases and matrix run |
| snav-4 | Write the N01 to N11 matrix from the contract before the code is seen | .bee/tmp/nav/matrix/* | — | run-matrix prints one result line for each case N01 to N11 and a missing part is not_run, never pass | contract cases and matrix run |
| snav-5 | Tell each role when a code question fits bee nav and how an owner turns it on | docs/config-reference.md, docs/handbook/*, docs/knowledge/* | snav-2 | An owner who follows the handbook page gets a real answer from bee nav overview and can turn it off again | contract cases and matrix run |
| snav-6 | Verify the built bee nav against the matrix and the changed code | .bee/tmp/nav/matrix/*, .bee/tmp/nav/live/* | snav-1, snav-2, snav-3, snav-4, snav-5, snav-8, snav-9, snav-10, snav-11, snav-12, snav-13, snav-14, snav-15, snav-16, snav-17, snav-18, snav-19, snav-20, snav-21, snav-22, snav-23, snav-24, snav-25, snav-26, snav-27, snav-28 | Each case N01 to N11 has pass, fail or not_run with evidence on the built program | contract cases and matrix run |
| snav-8 | Answer questions on Python files with bee nav through its own backend | packages/bee-rs/crates/bee/src/verbs/nav/*, packages/bee-rs/crates/bee/src/verbs/nav/lang/*, packages/bee-rs/crates/bee/src/hooks/nav_annotate.rs | snav-2 | overview, definition and references on a Python project with several files give the exact places through the real SWELSP and Pyright, with a use under another name found | contract cases and matrix run |
| snav-9 | Answer questions on Rust files with bee nav without running code of the project | packages/bee-rs/crates/bee/src/verbs/nav/*, packages/bee-rs/crates/bee/src/verbs/nav/lang/*, packages/bee-rs/crates/bee/tests/nav_rust.rs | snav-8 | overview, definition and references on a Cargo workspace two folders below the root give the exact places through the real SWELSP and rust-analyzer, with a use in another crate and under another name | contract cases and matrix run |
| snav-10 | Answer questions on Go files with bee nav without a download or a change of the project | packages/bee-rs/crates/bee/src/verbs/nav/*, packages/bee-rs/crates/bee/src/verbs/nav/lang/*, packages/bee-rs/crates/bee/tests/nav_go.rs | snav-9 | overview, definition and references on two Go modules below the root give the exact places through the real SWELSP and gopls, with a test file and a use in another package | contract cases and matrix run |
| snav-11 | Write the checks L01 to L11 for the new languages from the contract before the code is seen | .bee/tmp/nav/langmatrix/* | — | run-langmatrix prints one result line for each case L01 to L11 and a missing part is not_run, never pass | contract cases and matrix run |
| snav-12 | Tell owners and agents about Python, Rust and Go in bee nav | docs/config-reference.md, docs/handbook/*, docs/knowledge/* | snav-9, snav-10 | No text says that only TypeScript and JavaScript work, and each key of the contract is in the reference | contract cases and matrix run |
| snav-13 | Use the entry points of the feature map in bee nav and add uses of changed code to the verification plan | packages/bee-rs/crates/bee/src/verbs/nav/*, packages/bee-rs/crates/bee/src/verbs/nav/lang/*, packages/bee-rs/crates/bee/src/verbs/verify/* | snav-10 | A worker prompt for a behavior with an entry point holds one command that works as it is written | contract cases and matrix run |
| snav-7 | Write twelve A/B task pairs with hidden judges and a runner that measures bee nav off against auto | .bee/tmp/nav/ab/* | snav-6 | Each of the twelve tasks has a judge that fails on the start commit and passes on a right solution | contract cases and matrix run |
| snav-14 | Give the storage guard a fresh measurement on a large repository and correct two small faults of bee nav | packages/bee-rs/crates/bee/src/storage/*, packages/bee-rs/crates/bee/src/hooks/write_guard/scratch_growth.rs, packages/bee-rs/crates/bee/src/verbs/storage_group.rs | snav-13 | After a guard that passed its time limit, a later command is judged by a measurement that was made after the first command | contract cases and matrix run |
| snav-15 | A self-given name approves no change of the feature map | packages/bee-rs/crates/bee/src/verbs/verify/*, packages/bee-rs/crates/bee/src/verbs/verdict/*, packages/bee-rs/crates/bee/src/router.rs | snav-14 | A name in --approved-by leaves each gap open, keeps each duty of the base and never makes a result verified | contract cases and matrix run |
| snav-16 | Trust no stored conclusion that rests on a self-given name, and say that the name is a claim | packages/bee-rs/crates/bee/src/verbs/verify/*, packages/bee-rs/crates/bee/src/verbs/cells/duties.rs, packages/bee-rs/crates/bee/src/verbs/verdict/* | snav-15 | No reader of a stored verify record takes a conclusion that rests on a self-given name as verified | contract cases and matrix run |
| snav-17 | Read each verify record that a proof names, at the cap and at the close | packages/bee-rs/crates/bee/src/verbs/cells/*, packages/bee-rs/crates/bee/src/verbs/drivers/close.rs, packages/bee-rs/crates/bee/src/verbs/drivers/proof_pointers.rs | snav-16 | A green:live proof that names a rejected, unverified or self-approved verify record is refused at the cap, however the proof names it | contract cases and matrix run |
| snav-18 | Compare each acceptance and each merge with the trusted base of the target branch | packages/bee-rs/crates/bee/src/verbs/verdict/*, packages/bee-rs/crates/bee/src/verbs/verify/*, packages/bee-rs/crates/bee/src/verbs/worktree/* | snav-17 | A verdict, an affected run and the enforce door hold each duty of the trusted base of main, whatever base a caller or a late lock gives | contract cases and matrix run |
| snav-19 | Take the pressure to reach verified out of the prompts, skills, guides and hints | packages/bee/*, skills/*, .claude/skills/* | snav-18 | No text of bee tells an agent to write an approval or a decision for the owner, or to close each gap | contract cases and matrix run |
| snav-20 | Compare with the default branch also when the main checkout stands on another branch | packages/bee-rs/crates/bee/src/verbs/verdict/*, packages/bee-rs/crates/bee/src/verbs/verify/trust.rs, packages/bee-rs/crates/bee/src/verbs/worktree/* | snav-19 | Whatever branch the main checkout stands on, the verdict, affected and the enforce door hold each duty of the default branch | contract cases and matrix run |
| snav-21 | Let no decision that an agent can write close a map gap or end a duty | packages/bee-rs/crates/bee/src/verbs/verify/*, packages/bee-rs/crates/bee/src/verbs/cells/duties.rs, packages/bee-rs/crates/bee/src/verbs/cells/* | snav-19 | No decision row, by hand, by the cap or old, closes a gap, ends a duty or helps a result to verified | contract cases and matrix run |
| snav-22 | Repair the three faults that the trust round found in the trusted base | packages/bee-rs/crates/bee/src/verbs/verdict/*, packages/bee-rs/crates/bee/src/verbs/verify/*, packages/bee-rs/crates/bee/src/verbs/worktree/* | snav-20, snav-21 | A page or file of a commit that git cannot read gives unverified with its name, never a result as if it were absent, also at the merge door | contract cases and matrix run |
| snav-23 | Read no part of a commit that is unclear as absent | packages/bee-rs/crates/bee/src/verbs/verdict/*, packages/bee-rs/crates/bee/src/verbs/verify/*, packages/bee-rs/crates/bee/src/verbs/worktree/* | snav-22 | A part of a commit that is there and cannot be read or parsed gives unverified with its name, never a result as if it were absent, also at the merge door | contract cases and matrix run |
| snav-24 | Close the five faults of the third trust round | packages/bee-rs/crates/bee/src/verbs/verdict/*, packages/bee-rs/crates/bee/src/verbs/verify/*, packages/bee-rs/crates/bee/src/verbs/worktree/* | snav-23 | No default branch is left out unless origin says which one is the default | contract cases and matrix run |
| snav-25 | Close the rests of the fourth trust round and an unreadable Cargo.toml | packages/bee-rs/crates/bee/src/verbs/verdict/*, packages/bee-rs/crates/bee/src/verbs/verify/*, packages/bee-rs/crates/bee/src/verbs/worktree/* | snav-24 | What bee calls a clear store file is what its readers see | contract cases and matrix run |
| snav-26 | Lose no dependency of a Cargo.toml in silence | packages/bee-rs/crates/bee/src/verbs/verdict/*, packages/bee-rs/crates/bee/src/verbs/verify/*, packages/bee-rs/crates/bee/src/verbs/worktree/* | snav-25 | Each dependency that a manifest names is resolved, outside the commit for sure, or unclear | contract cases and matrix run |
| snav-27 | Cover the changed files of the feature map with checks that reach them, and name the rest | .bee/verify/verify-app/features/*, .bee/verify/verify-app/SKILL.md | — | Each of the 49 files is covered by a behavior whose check reaches its change, or stays an open gap with a reason | contract cases and matrix run |
| snav-28 | Let a worker prove a cell whose own verify command is a control drive, and make the hint to reuse an ID work on a claimed cell | packages/bee-rs/crates/bee/src/verbs/drivers/verify_brief.rs, packages/bee-rs/crates/bee/src/verbs/cells/handlers_write.rs, packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/mod.rs | snav-27 | A worker can close a cell whose approved verify command is a control drive by running that command, and only then | contract cases and matrix run |

```json
[
 {
  "id": "snav-1",
  "feature": "swelsp-navigation",
  "title": "Start and stop one SWELSP backend for a worktree and show the outline of a file with bee nav",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [],
  "decisions": [
   "D1",
   "D2",
   "D3",
   "D4",
   "D7",
   "D8"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/nav/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/nav/config.rs",
   "packages/bee-rs/crates/bee/src/verbs/nav/backend.rs",
   "packages/bee-rs/crates/bee/src/verbs/nav/process.rs",
   "packages/bee-rs/crates/bee/src/verbs/nav/program.py",
   "packages/bee-rs/crates/bee/src/verbs/nav/model.rs",
   "packages/bee-rs/crates/bee/src/verbs/nav/text.rs",
   "packages/bee-rs/crates/bee/src/verbs/nav/paths.rs",
   "packages/bee-rs/crates/bee/src/verbs/nav/overview.rs",
   "packages/bee-rs/crates/bee/src/verbs/nav/log.rs",
   "packages/bee-rs/crates/bee/src/verbs/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/config.rs",
   "packages/bee-rs/crates/bee/src/router.rs",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "packages/bee-rs/crates/bee/tests/nav_contract.rs",
   "packages/bee-rs/crates/bee/tests/verb_doctrine_home_allowlist.txt",
   ".bee/config.json",
   "packages/bee-rs/crates/bee/src/main.rs",
   "packages/bee-rs/crates/bee/src/lock.rs"
  ],
  "read_first": [
   "docs/history/swelsp-navigation/CONTEXT.md",
   "docs/history/swelsp-navigation/survey.md",
   "packages/bee-rs/crates/bee/src/verbs/verify/mod.rs",
   "packages/bee-rs/crates/bee/src/config_layers.rs",
   "packages/bee-rs/crates/bee/src/lock.rs",
   ".bee/tmp/swelsp/probe.py"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-boundary-discipline",
   "bee-principle-make-illegal-states-unrepresentable"
  ],
  "action": "Build the walking skeleton of the contract code-nav-v35 in CONTEXT.md from end to end: Config, Result, Paths, Backend process, Mode, Log, and the commands `capabilities`, `overview`, `status` and `stop`. New module verbs/nav/. model.rs holds the typed result: each state is a value of an enum with its exit code, so a failure cannot become `ok` or `empty` by default. text.rs is pure: line starts, conversion of positions between the unit of the server and characters, slices of the original bytes. paths.rs is the one door for a path of a question and of an answer. program.py is included with include_str! and runs as `python -I -c`; it uses `serena_agent.bridge._build_agent` of the installed SWELSP and the raw requests of the language server of the fork; it has the operations of the contract also for the next cell. The probe .bee/tmp/swelsp/probe.py shows the calls that work: the forced language, the pinned tsserver, the private Serena folder, the raw document symbols and references. A real install for your own runs: python /mnt/data/omarchy/ai-cache/uv-venvs/swelsp-7248816/bin/python, server and tsserver below .bee/tmp/swelsp/home/language_servers/static/TypeScriptLanguageServer/ts-lsp/node_modules; node is /usr/bin/node; put these in a config.json of a folder below .bee/tmp and set BEEHIVE_CONFIG_DIR inside a script file. These servers are inside this worktree, so for this root they are backend_untrusted, which is right: make the real run in a sample git project below .bee/tmp/nav that holds a copy of the files of .pi/extensions/bee-guard, where they are outside the root. The contract cases in tests/nav_contract.rs use a fake backend program that speaks the same socket protocol, so CI needs no SWELSP; run the real one also and put its output in the report. Register the group `nav` in the router and the registry like `verify`, with only the commands that work after this cell. Add the row of the new test to test_impact in .bee/config.json. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Write no comment in code. Never delete a folder tree in a script or a shell command; leave scratch files in place. Do not touch the worktree of auto-feature-map. Where the contract and the code cannot agree, stop and report; do not choose a weaker rule.",
  "must_haves": {
   "why": "An agent has no way to ask the installed SWELSP for the outline of a file under the path, state and process rules of Bee.",
   "out_of_scope": [
    "definition, references, annotate, report (snav-2)",
    "the hook (snav-3)",
    "the feature map (slice 2)"
   ],
   "truths": [
    "bee nav overview on a copy of a real TypeScript file of this repository gives the full names, kinds and line ranges through SWELSP, and no body",
    "With the mode off nothing starts, and a live backend of this root stops",
    "A backend path in a project config is ignored and named; a missing server gives unsupported with a reason, and no network or install call starts",
    "Two worktrees with the same relative path and other content give each its own answer from its own backend",
    "After stop, after the idle time, and after a kill of the Python process, no process of the backend stays",
    "A path outside the real root gives outside_root and its content is never read"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/nav/mod.rs",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract code-nav-v35"
   ],
   "prohibitions": [
    "No result cache",
    "No operation that writes in the project",
    "No second lock or config reader",
    "No code comment"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test nav_contract",
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": true
  }
 },
 {
  "id": "snav-2",
  "feature": "swelsp-navigation",
  "title": "Give one definition, the uses of a symbol and names for search hits with bee nav",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "snav-1"
  ],
  "decisions": [
   "D5",
   "D6",
   "D7",
   "D9",
   "D10"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/nav/definition.rs",
   "packages/bee-rs/crates/bee/src/verbs/nav/references.rs",
   "packages/bee-rs/crates/bee/src/verbs/nav/annotate.rs",
   "packages/bee-rs/crates/bee/src/verbs/nav/cursor.rs",
   "packages/bee-rs/crates/bee/src/verbs/nav/report.rs",
   "packages/bee-rs/crates/bee/src/verbs/nav/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/nav/model.rs",
   "packages/bee-rs/crates/bee/src/verbs/nav/text.rs",
   "packages/bee-rs/crates/bee/src/verbs/nav/paths.rs",
   "packages/bee-rs/crates/bee/src/verbs/nav/backend.rs",
   "packages/bee-rs/crates/bee/src/verbs/nav/process.rs",
   "packages/bee-rs/crates/bee/src/verbs/nav/program.py",
   "packages/bee-rs/crates/bee/src/verbs/nav/log.rs",
   "packages/bee-rs/crates/bee/src/verbs/nav/config.rs",
   "packages/bee-rs/crates/bee/src/verbs/nav/overview.rs",
   "packages/bee-rs/crates/bee/src/router.rs",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "packages/bee-rs/crates/bee/tests/nav_contract.rs"
  ],
  "read_first": [
   "docs/history/swelsp-navigation/CONTEXT.md",
   "docs/history/swelsp-navigation/survey.md",
   "packages/bee-rs/crates/bee/src/verbs/nav/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/nav/model.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-make-illegal-states-unrepresentable"
  ],
  "action": "Build the operations `definition`, `references`, `annotate` and `report`, the cursor, `--save` and the pause after two failures, exactly as the contract code-nav-v35 says. Find the files with the name through `git grep -l -w -F --untracked` or an equal bounded scan of the listed files, open them in the backend, ask, then check each location against the bytes on disk. Compare the text uses with the answer and report the difference as `unconfirmed` and as coverage. Run each operation also on the real SWELSP in the sample project with the copy of .pi/extensions/bee-guard: `beltEnv` in state.ts must give its 17 uses. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Write no comment in code. Never delete a folder tree in a script or a shell command; leave scratch files in place. Do not touch the worktree of auto-feature-map. Where the contract and the code cannot agree, stop and report; do not choose a weaker rule.",
  "must_haves": {
   "why": "The language server alone said that a function with 17 uses has none, so an agent could drop a check.",
   "out_of_scope": [
    "the hook (snav-3)",
    "the feature map (slice 2)"
   ],
   "truths": [
    "references on beltEnv in .pi/extensions/bee-guard/state.ts gives 17 uses by file and enclosing symbol, with import and call told apart",
    "Two declarations that fit give ambiguous with position and signature, and exit code 3; a position selects one",
    "No location with other text uses gives ok with the coverage partial, never empty",
    "An edit between two pages gives stale with cursor_expired",
    "A file with CRLF, letters outside the basic plane and marks gives the right line, column and text",
    "Two failures in sequence pause the backend for the session and are named one time"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/nav/definition.rs",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract code-nav-v35"
   ],
   "prohibitions": [
    "No selection of the first candidate",
    "No read of a file that git does not list",
    "No code comment"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test nav_contract",
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": true
  }
 },
 {
  "id": "snav-3",
  "feature": "swelsp-navigation",
  "title": "Name the symbol around each search hit for the agent without a change of the shell output",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "snav-2"
  ],
  "decisions": [
   "D4",
   "D9"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/hooks/nav_annotate.rs",
   "packages/bee-rs/crates/bee/src/hooks/mod.rs",
   "packages/bee-rs/crates/bee/src/devtools/hook_manifests.rs",
   "packages/bee-rs/crates/bee/src/onboard/hooks_wiring.rs",
   "packages/bee-rs/crates/bee/src/onboard/*",
   "packages/bee-rs/crates/bee/src/verbs/nav/annotate.rs",
   "packages/bee-rs/crates/bee/src/verbs/nav/mod.rs",
   ".claude/settings.json",
   ".claude-plugin/*",
   ".codex/*",
   ".codex-plugin/*",
   ".agents/*",
   ".pi/*",
   "hooks/*",
   "packages/bee/*",
   "docs/history/codex-harness-hardening/release-manifest.json",
   ".bee/onboarding.json",
   "packages/bee-rs/crates/bee/src/generated/*",
   "packages/bee-rs/crates/bee/tests/nav_contract.rs",
   "packages/bee-rs/crates/bee/tests/*"
  ],
  "read_first": [
   "docs/history/swelsp-navigation/CONTEXT.md",
   "docs/history/swelsp-navigation/survey.md",
   "packages/bee-rs/crates/bee/src/hooks/supply_chain/mod.rs",
   "packages/bee-rs/crates/bee/src/devtools/hook_manifests.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "Add the hook nav-annotate of the contract code-nav-v35 with the pattern of the supply-chain hook, wire it in the manifest source for each host that has PostToolUse with context, and render with `bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- dev regen`. That command also renders hub skills into .claude/skills; put back those files with git restore before the commit. An install and an upgrade must wire the hook, and with the mode off it costs one short process and prints nothing. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Write no comment in code. Never delete a folder tree in a script or a shell command; leave scratch files in place. Do not touch the worktree of auto-feature-map. Where the contract and the code cannot agree, stop and report; do not choose a weaker rule.",
  "must_haves": {
   "why": "A search hit shows a line and not the function that holds it, so an agent reads the file again.",
   "out_of_scope": [
    "a start of a backend from the hook",
    "a change of the result of a tool"
   ],
   "truths": [
    "With auto and a live backend, a Bash or Grep result with path:line: adds the innermost symbol and its range as context",
    "The tool output, its exit code, a pipe and JSON stay byte-equal",
    "With off, shadow, no live backend, a bad payload or a slow backend the hook prints nothing and exits 0 within its limit",
    "A new install and an upgrade both have the hook"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/hooks/nav_annotate.rs",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract code-nav-v35"
   ],
   "prohibitions": [
    "The hook never runs the command of the agent again",
    "No code comment"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test nav_contract --test core_journeys",
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": true
  },
  "regen_obligation_ack": "wave-barrier"
 },
 {
  "id": "snav-4",
  "feature": "swelsp-navigation",
  "title": "Write the N01 to N11 matrix from the contract before the code is seen",
  "lane": "high-risk",
  "role": "test",
  "status": "open",
  "deps": [],
  "decisions": [
   "D12"
  ],
  "files": [
   ".bee/tmp/nav/matrix/*"
  ],
  "read_first": [
   "docs/history/swelsp-navigation/CONTEXT.md",
   "docs/history/swelsp-navigation/survey.md",
   "docs/history/swelsp-navigation/PRD.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "From PRD.md and CONTEXT.md only, write a matrix runner outside the shipped tree: `run-matrix <bee program> <backend config dir> <out dir> [--case N01,...]`, one line of JSON for each case with pass, fail or not_run, the reason and the evidence files. Do not read verbs/nav. Use the real SWELSP for each case that can use it, and a broken, absent or hanging program for N05. Make the sample projects in the output folder: TypeScript with two modules, overloads, a shared function, a rename with a move, a dynamic template, CRLF and letters outside the basic plane, two git worktrees with the same path, a link out of the root. The servers are inside this worktree, so a project whose root is this worktree must refuse them; give each sample its own git root. Also run on a snapshot of the TypeScript of this repository and on a copy of one real TypeScript project with an open licence at a pinned commit. Cases that need the map of v3.4 (N01, N03, N06 in part) and the application of N10 state their missing part as not_run. Count processes before and after for N05 and N11 through /proc. For N07 compare stdout, stderr and the exit code of the original with those after the hook. Install to use: python /mnt/data/omarchy/ai-cache/uv-venvs/swelsp-7248816/bin/python and the servers below .bee/tmp/swelsp/home/language_servers/static/TypeScriptLanguageServer/ts-lsp/node_modules. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Write no comment in code. Never delete a folder tree in a script or a shell command; leave scratch files in place. Do not touch the worktree of auto-feature-map. Where the contract and the code cannot agree, stop and report; do not choose a weaker rule.",
  "must_haves": {
   "why": "The person who writes the code would write checks that fit the code.",
   "out_of_scope": [
    "product code"
   ],
   "truths": [
    "run-matrix prints one result line for each case N01 to N11 and a missing part is not_run, never pass",
    "Each case has at least one check that a wrong build fails",
    "A run against the present bee program, which has no nav, fails or is not_run in each case and never passes"
   ],
   "artifacts": [
    {
     "path": ".bee/tmp/nav/matrix/*",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract code-nav-v35"
   ],
   "prohibitions": [
    "No read of verbs/nav",
    "No code comment"
   ],
   "open_choices": []
  },
  "verify": "test -x .bee/tmp/nav/matrix/run-matrix",
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": false
  }
 },
 {
  "id": "snav-5",
  "feature": "swelsp-navigation",
  "title": "Tell each role when a code question fits bee nav and how an owner turns it on",
  "lane": "high-risk",
  "role": "docs",
  "status": "open",
  "deps": [
   "snav-2"
  ],
  "decisions": [
   "D1",
   "D3",
   "D4",
   "D10"
  ],
  "files": [
   "docs/config-reference.md",
   "docs/handbook/*",
   "docs/knowledge/*",
   "README.md",
   "packages/bee/*",
   "skills/*",
   "expertise/*",
   ".bee/expertise/*",
   ".claude/skills/*",
   ".agents/*",
   ".claude-plugin/*",
   ".codex-plugin/*",
   "docs/history/swelsp-navigation/*",
   "docs/history/codex-harness-hardening/release-manifest.json",
   ".bee/onboarding.json",
   "packages/bee-rs/crates/bee/src/generated/*"
  ],
  "read_first": [
   "docs/history/swelsp-navigation/CONTEXT.md",
   "docs/history/swelsp-navigation/survey.md",
   "docs/config-reference.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "Write: the config keys in docs/config-reference.md; one handbook page for the owner with the install of the pinned parts, on, off, shadow, status, stop, report and how to go back; one knowledge concept in a new area code-navigation with the contract and its reasons. The text for agents is one short block of at most 90 words in one place that each role gets only when the mode is auto, not in the text that each session loads: which question fits which operation, that `partial` needs a text search, and that a use is not a proof. No order to call the whole set. No change to texts that branch wt/auto-feature-map edits: packages/bee/LEADER.md, playbooks/leader-detail.md, playbooks/verb-shapes.md, prompts/worker-cell.md, prompts/reviewer.md, bee-planning, bee-shaping, bee-swarming, bee-capturing, bee-verifying, bee-verify-upkeep, bee-hive; name the place that needs a line there in the report. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Write no comment in code. Never delete a folder tree in a script or a shell command; leave scratch files in place. Do not touch the worktree of auto-feature-map. Where the contract and the code cannot agree, stop and report; do not choose a weaker rule.",
  "must_haves": {
   "why": "An owner cannot turn the function on, and an agent does not know that it exists.",
   "out_of_scope": [
    "the texts that the branch of v3.4 edits"
   ],
   "truths": [
    "An owner who follows the handbook page gets a real answer from bee nav overview and can turn it off again",
    "Each config key of the contract is in the reference with its default",
    "With the mode off no session gets more text"
   ],
   "artifacts": [
    {
     "path": "docs/config-reference.md",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract code-nav-v35"
   ],
   "prohibitions": [
    "No text says that SWELSP is on by default or saves money",
    "No code comment"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test repository_text_rules --test pointer_integrity --test knowledge_ratchet",
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": true
  },
  "regen_obligation_ack": "wave-barrier"
 },
 {
  "id": "snav-6",
  "feature": "swelsp-navigation",
  "title": "Verify the built bee nav against the matrix and the changed code",
  "lane": "high-risk",
  "role": "test",
  "status": "open",
  "deps": [
   "snav-1",
   "snav-2",
   "snav-3",
   "snav-4",
   "snav-5",
   "snav-8",
   "snav-9",
   "snav-10",
   "snav-11",
   "snav-12",
   "snav-13",
   "snav-14",
   "snav-15",
   "snav-16",
   "snav-17",
   "snav-18",
   "snav-19",
   "snav-20",
   "snav-21",
   "snav-22",
   "snav-23",
   "snav-24",
   "snav-25",
   "snav-26",
   "snav-27",
   "snav-28"
  ],
  "decisions": [
   "D12"
  ],
  "files": [
   ".bee/tmp/nav/matrix/*",
   ".bee/tmp/nav/live/*"
  ],
  "read_first": [
   "docs/history/swelsp-navigation/CONTEXT.md",
   "docs/history/swelsp-navigation/survey.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "On the committed candidate run the matrix on the built program with the real SWELSP, repair the matrix where it is wrong and say why, then run `bee verify affected --base main`. Try to break N04, N05 and N09 with your own cases: a kill at each step of a start, two starts at the same time, a link that changes between the check and the read. Measure start, warm query p50 and p95, and memory. Report each case with its evidence, what is not_run and why. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Write no comment in code. Never delete a folder tree in a script or a shell command; leave scratch files in place. Do not touch the worktree of auto-feature-map. Where the contract and the code cannot agree, stop and report; do not choose a weaker rule.",
  "must_haves": {
   "why": "A claim of the writer is not a proof.",
   "out_of_scope": [
    "product code"
   ],
   "truths": [
    "Each case N01 to N11 has pass, fail or not_run with evidence on the built program",
    "The numbers for start, query time and memory come from a run"
   ],
   "artifacts": [
    {
     "path": ".bee/tmp/nav/matrix/*",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract code-nav-v35"
   ],
   "prohibitions": [
    "No product code",
    "No code comment"
   ],
   "open_choices": []
  },
  "verify": "bash .bee/tmp/nav/matrix/run-matrix --help",
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": false
  }
 },
 {
  "id": "snav-8",
  "feature": "swelsp-navigation",
  "title": "Answer questions on Python files with bee nav through its own backend",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "snav-2"
  ],
  "decisions": [
   "D1",
   "D2",
   "D3",
   "D7",
   "D13",
   "D14",
   "D15"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/nav/*",
   "packages/bee-rs/crates/bee/src/verbs/nav/lang/*",
   "packages/bee-rs/crates/bee/src/hooks/nav_annotate.rs",
   "packages/bee-rs/crates/bee/src/verbs/config.rs",
   "packages/bee-rs/crates/bee/tests/nav_contract.rs",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json"
  ],
  "read_first": [
   "docs/history/swelsp-navigation/CONTEXT.md",
   "docs/history/swelsp-navigation/survey.md",
   "packages/bee-rs/crates/bee/src/verbs/nav/program.py",
   "packages/bee-rs/crates/bee/src/verbs/nav/references.rs",
   "packages/bee-rs/crates/bee/src/verbs/nav/config.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "Read `Languages`, `Config` and the changed lines of `Commands`, the coverage reasons and `a symbol with a second name` in CONTEXT.md. Build the split by language group and finish the group `python`. (1) Put all that is special for a group in one place for each group: Rust modules nav/lang/{mod,script,python,rust,go}.rs with the endings, the config keys, the pins and version checks, the project files of the digest, the lexical rules (comments, strings, containers, import clauses, the kind of a use) and the rule for a second name; and in program.py one class for each group with its Serena language name, launch command, environment, initialize options, wait for the load and proof of the load. The next two cells add `rust` and `go`, so leave no fixed TypeScript in mod.rs, references.rs, definition.rs, annotate.rs or backend.rs. (2) One backend for each group: the group is in the key of the folder, and each group has its own lock, record, digest and pause count. status, stop, report, annotate and the mode off handle all of them. (3) The config schema and the rows of capabilities as in the contract, for all four groups, with the checks of rust and go keys too; capabilities stops no backend. An old config with four keys works. (4) The group python: Pyright through node and pyright/dist/langserver.index.js, no Python on its PATH, the wait of upstream of 5 seconds must not give an early answer, uses under another name are followed and confirmed. The private PATH folder, the environment and working directory of each version check, the reason `loading` and load_secs are part of this cell for all groups. (5) The new condition for a second name in the group script: a listed file with an import string that ends in the module name and that has no confirmed use gives partial; the probe `bash .bee/tmp/nav/live/run third.py confirm` must then have 19 of 19 good. Remove the own rule for moduleSuffixes when this one covers it. (6) A question on a rust or go file gives a clear unsupported until the next cells land. Check the script group again with `python3 -I .bee/tmp/nav-plan/realmatrix.py <built bee> snav8-<n> --jobs 4` and measure warm references before and after. The facts of the leader about the real servers are in .bee/tmp/nav/lang/ (probe.py, probe-locked.py, probe-linked.py, their .out files); servers for tests are .bee/tmp/nav/tools/gopls and .bee/tmp/nav/tools/rust-analyzer. A backend program below the worktree is refused for a project that holds it, so give each sample its own git root outside of that rule. Never write or redirect the global config of the user. Run checks that do not depend on each other at the same time, and keep one check under a minute. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Write no comment in code. Never delete a folder tree in a script or a shell command; leave scratch files in place. Do not touch the worktree of auto-feature-map. Where the contract and the code cannot agree, stop and report; do not choose a weaker rule.",
  "must_haves": {
   "why": "The commands read only two languages, and the code for TypeScript is spread over all files.",
   "out_of_scope": [
    "the servers of rust and go",
    "the installer",
    "the handbook"
   ],
   "truths": [
    "overview, definition and references on a Python project with several files give the exact places through the real SWELSP and Pyright, with a use under another name found",
    "A config with the four first keys gives the same answers for TypeScript as commit ac59f4e1f, and the matrix has no new failed part",
    "capabilities has five language rows and names the absent key of each group that is not available",
    "A stop, a crash or a config change of the python backend leaves the script backend running",
    "third.py confirm has 19 of 19 good"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/nav/*",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract code-nav-v35"
   ],
   "prohibitions": [
    "No answer hides a use that is known to be absent",
    "No program of the project runs",
    "No code comment"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test nav_contract",
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": true
  },
  "regen_obligation_ack": "wave-barrier"
 },
 {
  "id": "snav-9",
  "feature": "swelsp-navigation",
  "title": "Answer questions on Rust files with bee nav without running code of the project",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "snav-8"
  ],
  "decisions": [
   "D13",
   "D14",
   "D15"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/nav/*",
   "packages/bee-rs/crates/bee/src/verbs/nav/lang/*",
   "packages/bee-rs/crates/bee/tests/nav_rust.rs"
  ],
  "read_first": [
   "docs/history/swelsp-navigation/CONTEXT.md",
   "docs/history/swelsp-navigation/survey.md",
   "packages/bee-rs/crates/bee/src/verbs/nav/program.py"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "Finish the group `rust` of the contract part `Languages` in its own files. Replace the function of upstream that can run `rustup component add`; launch the binary of the config with the cargo and rustc of the config. Give linkedProjects from the listed Cargo.toml files that no other listed workspace holds. Turn build scripts, procedural macros and check-on-save off, run cargo with --locked --offline, put the target folder in the backend folder, set empty compiler wrappers and the rustc of the config, and prove with a trap for each file of the project that it cannot turn this back on: .cargo/config.toml with rustc-wrapper and rustc, rust-analyzer.toml, rust-toolchain.toml. First show each trap to work without bee nav. Read the state of the load from the server (experimental/serverStatus, analyzerStatus, parentModule) and give not_loaded for a smaller load, for example without Cargo.lock. Follow `use x as y` and `pub use`: the server leaves out uses of the new name. The wait of upstream for the load has no end; Bee needs one. Measure start, load, warm time and memory on a copy of packages/bee-rs with its Cargo.lock, two folders deep in an own git root. Check these first, because the advisor states them from memory: rust-project.json with a sysroot, a rust-analyzer.toml of the user, a cargo in ~/.cargo/bin that wins over the config, Self tokens in the uses of a type. The advisor report is /srv/ai-workspaces/goglbe/beehive/.bee/mailbox/job-1798279695837-303566-1/report-1.md. Keep changes of shared files small and name them in the report. The facts of the leader about the real servers are in .bee/tmp/nav/lang/ (probe.py, probe-locked.py, probe-linked.py, their .out files); servers for tests are .bee/tmp/nav/tools/gopls and .bee/tmp/nav/tools/rust-analyzer. A backend program below the worktree is refused for a project that holds it, so give each sample its own git root outside of that rule. Never write or redirect the global config of the user. Run checks that do not depend on each other at the same time, and keep one check under a minute. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Write no comment in code. Never delete a folder tree in a script or a shell command; leave scratch files in place. Do not touch the worktree of auto-feature-map. Where the contract and the code cannot agree, stop and report; do not choose a weaker rule.",
  "must_haves": {
   "why": "Rust files get no answer, and the default of upstream runs code of the project.",
   "out_of_scope": [
    "the group go",
    "the installer",
    "the handbook"
   ],
   "truths": [
    "overview, definition and references on a Cargo workspace two folders below the root give the exact places through the real SWELSP and rust-analyzer, with a use in another crate and under another name",
    "build.rs, a wrapper, rust-analyzer.toml and rust-toolchain.toml of the project run nothing, and Cargo.lock does not appear",
    "A project without Cargo.lock or with an inactive feature gives partial and never a false empty"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/nav/*",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract code-nav-v35"
   ],
   "prohibitions": [
    "No program of the project runs",
    "No install and no download",
    "No code comment"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test nav_rust",
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": true
  }
 },
 {
  "id": "snav-10",
  "feature": "swelsp-navigation",
  "title": "Answer questions on Go files with bee nav without a download or a change of the project",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "snav-9"
  ],
  "decisions": [
   "D13",
   "D14",
   "D15"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/nav/*",
   "packages/bee-rs/crates/bee/src/verbs/nav/lang/*",
   "packages/bee-rs/crates/bee/tests/nav_go.rs"
  ],
  "read_first": [
   "docs/history/swelsp-navigation/CONTEXT.md",
   "docs/history/swelsp-navigation/survey.md",
   "packages/bee-rs/crates/bee/src/verbs/nav/program.py"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "Finish the group `go` of the contract part `Languages` in its own files. Launch the gopls of the config by its path and make each call of `go` or `gopls` in upstream (_setup_runtime_dependency, is_reference_file) use the programs of the config, never a search in the PATH of the caller. Set GOPROXY=off, GOTOOLCHAIN=local, GOENV=off, GOPACKAGESDRIVER=off, CGO_ENABLED=0 and an empty GOFLAGS; put the build cache in the backend folder and measure its size, and find where gopls puts its own cache and telemetry. Names of methods come as `(Circle).Area` and must be `Circle.Area`. Check first if go writes go.work.sum, and if a go.work above the root is read (report of the advisor: /srv/ai-workspaces/goglbe/beehive/.bee/mailbox/job-1798279695837-303566-1/report-1.md, findings 7 and 8). Handle more than one module with and without go.work, _test.go files and packages, a vendor folder, a build tag, and import \"C\". A listed file that the server did not load gives not_loaded. Upstream drops the progress messages of gopls: make sure that a cold and a warm question give the same uses. Measure start, warm time and memory on a real Go repository, for example the module cache copy of golang.org/x/tools below .bee/tmp/nav/tools, copied to an own git root. Keep changes of shared files small and name them in the report. The facts of the leader about the real servers are in .bee/tmp/nav/lang/ (probe.py, probe-locked.py, probe-linked.py, their .out files); servers for tests are .bee/tmp/nav/tools/gopls and .bee/tmp/nav/tools/rust-analyzer. A backend program below the worktree is refused for a project that holds it, so give each sample its own git root outside of that rule. Never write or redirect the global config of the user. Run checks that do not depend on each other at the same time, and keep one check under a minute. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Write no comment in code. Never delete a folder tree in a script or a shell command; leave scratch files in place. Do not touch the worktree of auto-feature-map. Where the contract and the code cannot agree, stop and report; do not choose a weaker rule.",
  "must_haves": {
   "why": "Go files get no answer.",
   "out_of_scope": [
    "the group rust",
    "the installer",
    "the handbook"
   ],
   "truths": [
    "overview, definition and references on two Go modules below the root give the exact places through the real SWELSP and gopls, with a test file and a use in another package",
    "No download and no toolchain switch starts, also with a newer toolchain line in go.mod, and go.sum does not change",
    "A file behind a build tag or with import C gives partial and never a false empty"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/nav/*",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract code-nav-v35"
   ],
   "prohibitions": [
    "No program of the project runs",
    "No install and no download",
    "No code comment"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test nav_go",
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": true
  }
 },
 {
  "id": "snav-11",
  "feature": "swelsp-navigation",
  "title": "Write the checks L01 to L11 for the new languages from the contract before the code is seen",
  "lane": "high-risk",
  "role": "test",
  "status": "open",
  "deps": [],
  "decisions": [
   "D12",
   "D13"
  ],
  "files": [
   ".bee/tmp/nav/langmatrix/*"
  ],
  "read_first": [
   "docs/history/swelsp-navigation/CONTEXT.md",
   "docs/history/swelsp-navigation/survey.md",
   "docs/history/swelsp-navigation/PRD.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "From CONTEXT.md only (the part `Scope change: Python, Rust and Go` has the criteria L01 to L11), write a runner outside the shipped tree: `run-langmatrix <bee program> <backend config dir> <out dir> [--case L01,...] [--jobs N]`, one line of JSON for each case with parts, pass, fail or not_run, the reason and the evidence files. Use the ideas and helpers of .bee/tmp/nav/matrix, but do not change it and do not read verbs/nav. Write the expected places by hand in a data file before any server answers. Use the real SWELSP Python and node named in the config of .bee/tmp/nav/matrix/backend, the Pyright inside that venv or in /opt/bee-nav/swelsp-7248816, .bee/tmp/nav/tools/gopls and rust-analyzer, and /usr/bin cargo, rustc and go. The backend config dir is the test isolation that run-matrix already uses; never touch the global config of the user. Each trap of L05 and L06 needs a positive control that shows that the trap works without bee. For L07 take a digest of the file list and bytes. For L09 and L10 choose symbols yourself: L10 on a copy of packages/bee-rs with its Cargo.lock at an own git root, on one real Python and on one real Go repository with an open licence at a pinned commit, with counts that you make with rg and by reading. For L11 call the present matrix and compare the warm times with commit ac59f4e1f (.bee/tmp/nav/live/bin/bee.ac59f4e1f). Prove the runner with a stand-in that gives wrong answers, as prove-matrix does. Give each sample its own git root. Never delete a folder tree. One full run should end in about two minutes with --jobs 4. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Write no comment in code. Never delete a folder tree in a script or a shell command; leave scratch files in place. Do not touch the worktree of auto-feature-map. Where the contract and the code cannot agree, stop and report; do not choose a weaker rule.",
  "must_haves": {
   "why": "The person who writes the code would write checks that fit the code.",
   "out_of_scope": [
    "product code"
   ],
   "truths": [
    "run-langmatrix prints one result line for each case L01 to L11 and a missing part is not_run, never pass",
    "Each case has at least one check that a wrong build fails",
    "A run against bee.ac59f4e1f, which has no Python, Rust or Go, passes no case of L01 to L10"
   ],
   "artifacts": [
    {
     "path": ".bee/tmp/nav/langmatrix/*",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract code-nav-v35"
   ],
   "prohibitions": [
    "No read of verbs/nav",
    "No code comment"
   ],
   "open_choices": []
  },
  "verify": "test -x .bee/tmp/nav/langmatrix/run-langmatrix",
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": false
  },
  "regen_obligation_ack": "wave-barrier"
 },
 {
  "id": "snav-12",
  "feature": "swelsp-navigation",
  "title": "Tell owners and agents about Python, Rust and Go in bee nav",
  "lane": "high-risk",
  "role": "docs",
  "status": "open",
  "deps": [
   "snav-9",
   "snav-10"
  ],
  "decisions": [
   "D13",
   "D14",
   "D15"
  ],
  "files": [
   "docs/config-reference.md",
   "docs/handbook/*",
   "docs/knowledge/*",
   "packages/bee-rs/crates/bee/src/verbs/nav/agent.md"
  ],
  "read_first": [
   "docs/history/swelsp-navigation/CONTEXT.md",
   "docs/history/swelsp-navigation/survey.md",
   "docs/handbook/code-navigation.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "Update docs/config-reference.md (the keys of each group), docs/handbook/code-navigation.md, the knowledge area code-navigation and nav/agent.md (at most 90 words) for the four groups, the limits of each language, one backend for each group, and what an absent group looks like. The leader of the branch wt/code-nav-installer owns sections 1 and 2 and step 4 of section 10 of the handbook page; do not change these. Do not touch the texts that wt/auto-feature-map edits. Try each command of the page. Run `bee knowledge index` last. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Write no comment in code. Never delete a folder tree in a script or a shell command; leave scratch files in place. Do not touch the worktree of auto-feature-map. Where the contract and the code cannot agree, stop and report; do not choose a weaker rule.",
  "must_haves": {
   "why": "The texts say that only TypeScript and JavaScript work.",
   "out_of_scope": [
    "the install sections of the handbook"
   ],
   "truths": [
    "No text says that only TypeScript and JavaScript work, and each key of the contract is in the reference",
    "Each limit of a language in the contract is on the handbook page"
   ],
   "artifacts": [
    {
     "path": "docs/config-reference.md",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract code-nav-v35"
   ],
   "prohibitions": [
    "No text says that SWELSP is on by default or saves money",
    "No code comment"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test repository_text_rules --test pointer_integrity --test knowledge_ratchet",
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": true
  }
 },
 {
  "id": "snav-13",
  "feature": "swelsp-navigation",
  "title": "Use the entry points of the feature map in bee nav and add uses of changed code to the verification plan",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "snav-10"
  ],
  "decisions": [
   "D10",
   "D11",
   "D13",
   "d7871ef2-47c6-473b-9a33-19efef38ffc2"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/nav/*",
   "packages/bee-rs/crates/bee/src/verbs/nav/lang/*",
   "packages/bee-rs/crates/bee/src/verbs/verify/*",
   "packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/*",
   "packages/bee-rs/crates/bee/src/verbs/drivers/verify_brief.rs",
   "packages/bee-rs/crates/bee/tests/nav_map.rs",
   ".bee/config.json",
   "docs/knowledge/areas/code-navigation/*",
   "docs/knowledge/index.md",
   "docs/handbook/code-navigation.md"
  ],
  "read_first": [
   "docs/history/swelsp-navigation/CONTEXT.md",
   "docs/history/swelsp-navigation/survey.md",
   "packages/bee-rs/crates/bee/src/verbs/verify/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/nav/references.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "Build the contract part `Slice 2: the map (after v3.4)` on the merged code of v3.4. (1) One ready command for each entry point in the worker prompt. (2) The reason `reference`, added only by the commands impact and affected after the plan of v3.4 is made, never inside the functions that prepare, quick, full, upkeep and the verdict share; gaps of the kind `reference_coverage` that are not open; one limit for starts and queries that stops no backend; at most 20 declarations and one page each. `--save` gets `backend` and `document`. (3) Write no function that replaces an entry: v3.4 owns the move. Turn on the N03 part same_id_one_write, which cases.py has as a fixed not_run, with exactly the case of the PRD and the contract paragraph `A rename or a move`: a shared function gets a new name and moves to another file with the same body, only its own name differs; one cap writes the page one time, the id, the criteria and the checks stay, the new entry replaces the old one, and no gap entry_unresolved stays. Do not add a changed line to this case. When it fails, leave it red and report it; do not weaken it. Read first how v3.4 names gaps, items and proposals, and add no second store and no second writer. Write one narrow test for each of these: with the mode off impact gives the bytes of v3.4; dispatch prepare in the mode auto starts no process; a partial answer leaves the conclusion as it was; a changed shared function adds the behavior of its caller. (4) Turn on the parts of the present matrix that wait for this slice: N01 entry_from_old_map, N03 same_id_one_write, N06 old_checks_stay, N11 map_is_readable, in .bee/tmp/nav/matrix/cases.py; write what each checks from PRD.md part 4 and this contract, not from the code. The verifier judges these parts after you. Test only what this cell changes: nav_map, the feature map tests of v3.4, and the cases N01, N03, N06 and N11 one time. Do not run the whole matrix, langmatrix or any prove, kill or attack series. The only programs that may use a scratch config are the contract tests of cargo and the two runners; write no driver that sets BEEHIVE_CONFIG_DIR; when a guard refuses a command, follow its remedy or stop that part and report it. Change .bee/config.json only with the Edit tool. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Write no comment in code. Never delete a folder tree in a script or a shell command; leave scratch files in place. Do not touch the worktree of auto-feature-map. Where the contract and the code cannot agree, stop and report; do not choose a weaker rule.",
  "must_haves": {
   "why": "An agent that starts from a behavior reads whole files to find the right function, and a check plan does not see who uses the changed code.",
   "out_of_scope": [
    "a change of the schema of the map",
    "a language server in v3.4 code paths when the mode is off"
   ],
   "truths": [
    "A worker prompt for a behavior with an entry point holds one command that works as it is written",
    "A change of a shared function adds the behavior of a caller to the plan, with the location and the coverage, and removes no duty",
    "With the mode off or shadow the output of prepare, impact and affected is byte-equal to v3.4"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/nav/*",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract code-nav-v35"
   ],
   "prohibitions": [
    "bee nav writes no map page",
    "No duty is removed",
    "No code comment"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test nav_map",
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": true
  }
 },
 {
  "id": "snav-7",
  "feature": "swelsp-navigation",
  "title": "Write twelve A/B task pairs with hidden judges and a runner that measures bee nav off against auto",
  "lane": "high-risk",
  "role": "test",
  "status": "open",
  "deps": [
   "snav-6"
  ],
  "decisions": [
   "D12",
   "d7871ef2-47c6-473b-9a33-19efef38ffc2"
  ],
  "files": [
   ".bee/tmp/nav/ab/*"
  ],
  "read_first": [
   "docs/history/swelsp-navigation/CONTEXT.md",
   "docs/history/swelsp-navigation/survey.md",
   "docs/history/swelsp-navigation/PRD.md",
   "docs/history/swelsp-navigation/CONTEXT.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "Build the A/B test of PRD.md part 7 in .bee/tmp/nav/ab. You wrote no product code and you do not know a result. (1) Two repositories: the snapshots zustand-6fd8b392.tar and bee-ts-495ca4295.tar in .bee/tmp/nav/matrix/vendor. The global config of this machine has only the TypeScript and JavaScript backend, so all tasks are in these languages. (2) Twelve tasks, six for each repository: two of reading, two of repairing a fault, two of refactoring over several files. A task is a request that a developer would write; it names no tool, not bee nav, and no file that the request would not name. Choose tasks where a text search is enough as often as tasks where the symbol matters, so that the set favors no arm; write for each task which kind it is, before a run. (3) One hidden judge for each task, a script outside the copy that the agent sees: for reading, the JSON answer against a set that you made by hand from the source; for a repair, the behavior through node with type stripping, and the parts that must not change; for a refactor, the types with the typescript 5.9.3 of the backend against the errors of the start commit, the old names gone, the behavior the same. A judge gives pass or fail with a reason and does not know the arm. Show for each judge one time that the start commit fails and that your own solution passes; that is the whole test of a judge. (4) A runner: for each run a fresh copy below .bee/tmp/nav/ab/runs with its own git repository and one commit, onboarded with the built program of the brief; arm A has the mode off, arm B has only `bee config set --key code_nav.mode --value auto --local`; the real global config stays as it is and BEEHIVE_CONFIG_DIR is not set. The agent starts through `bee herding run` with the same model (sonnet), the same limits and the same rights in both arms. The order in a pair alternates, half of the pairs of each repository start with B. In half of the B runs the backend is warm (one query before the clock starts), in the other half it is cold; write which. The two runs of a pair go one after the other; at most three pairs at the same time. Before the first B run check that `bee config get --key code_nav.backend --global` gives a value, else stop. (5) Measure for each run from the transcript: pass or fail, input, cache and output tokens, output tokens of search and read calls, number of calls by tool, calls of bee nav and their fallback, time, highest memory of the backend, and cost only when a price is in the data; else tokens apart and no claim on money. Keep each run, failed ones too; a run that breaks for a reason of the machine is written down and repeated one time at most. (6) A report program that writes the table for each pair, the sums for each repository, warm and cold apart, cost or tokens for each passed task (undefined when none passed), p50 and p95, and the rule of PRD.md part 7 with its thresholds. Try the runner with one pair on a small extra task that is not one of the twelve. Do NOT run the twelve pairs; the leader starts them. No change of a shared or global config, no install, no network beyond the model, no removal of a file. Write no comment in code. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Write no comment in code. Never delete a folder tree in a script or a shell command; leave scratch files in place. Do not touch the worktree of auto-feature-map. Where the contract and the code cannot agree, stop and report; do not choose a weaker rule.",
  "must_haves": {
   "why": "Without a fair comparison nobody can say if bee nav helps.",
   "out_of_scope": [
    "product code",
    "a run of the twelve pairs",
    "a change of the default mode"
   ],
   "truths": [
    "Each of the twelve tasks has a judge that fails on the start commit and passes on a right solution",
    "One command runs one named pair and one command writes the table from the kept runs"
   ],
   "artifacts": [
    {
     "path": ".bee/tmp/nav/ab/*",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract code-nav-v35"
   ],
   "prohibitions": [
    "No task names bee nav",
    "No judge knows the arm",
    "The global config does not change",
    "No code comment"
   ],
   "open_choices": []
  },
  "verify": "python3 .bee/tmp/nav/ab/run.py --list",
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": true
  }
 },
 {
  "id": "snav-14",
  "feature": "swelsp-navigation",
  "title": "Give the storage guard a fresh measurement on a large repository and correct two small faults of bee nav",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "snav-13"
  ],
  "decisions": [
   "D5",
   "D11"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/storage/*",
   "packages/bee-rs/crates/bee/src/hooks/write_guard/scratch_growth.rs",
   "packages/bee-rs/crates/bee/src/verbs/storage_group.rs",
   "packages/bee-rs/crates/bee/tests/storage_contract.rs",
   "packages/bee-rs/crates/bee/src/verbs/nav/*",
   "packages/bee-rs/crates/bee/src/hooks/session_init.rs",
   "packages/bee-rs/crates/bee/src/hooks/worker_guard.rs",
   "packages/bee-rs/crates/bee/tests/nav_contract.rs",
   "docs/history/storage-budget/CONTEXT.md",
   "docs/history/swelsp-navigation/CONTEXT.md",
   "docs/handbook/storage-budget.md",
   "docs/handbook/code-navigation.md",
   "docs/knowledge/areas/code-navigation/*"
  ],
  "read_first": [
   "docs/history/swelsp-navigation/CONTEXT.md",
   "docs/history/swelsp-navigation/survey.md",
   "docs/history/storage-budget/CONTEXT.md",
   "docs/history/swelsp-navigation/evidence/verification.md",
   "packages/bee-rs/crates/bee/src/storage/growth.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "Three small repairs. (1) The storage guard. The whole measurement of .bee/tmp and .bee/spikes takes 19.5 s in this repository and the guard waits 1.5 s, so the guard always passes its time limit, judges an old stored value, and nothing makes a new one: a repository that is large enough to need the limit gets a stale `within` for ever. Repair it at the source in storage/growth.rs: when the guard passes its time limit, one measurement goes on in the background as a process of its own and stores its value, so that a later command is judged by it. The guard still answers inside its time; at most one such measurement runs at a time for a repository; it ends by itself, holds no pipe of the hook, and removes nothing. D7 stays as it is: the first command is still allowed and shows `unmeasured` or the age of the stored value, only a person raises the baseline, a lost baseline stays lost. The first measurement of a repository with no stored value sets the baseline as the contract says. Add one sentence to D7 for this. Change no limit and add no config key. (2) The session start of a read-only herded job names .bee/bin/bee nav, which its guard refuses. Leave the text out for such a job, in session_init.rs, with the same test of the job as worker_guard.rs. Change no right and no guard. (3) .bee/wave-ledger.jsonl holds the text of a herded task and is not ignored in a project copy, so a task that names its symbol gets `partial` with `text_only_matches`. The records that bee writes itself are not code of the project: leave them out of the text check of bee nav, as narrowly as the records need, and say it in the contract CONTEXT.md. A file of the project in another place stays in the check. Tests: one narrow test for each repair, red before it, with a limit of some KB and one small folder; run only those tests and the unit tests of growth.rs, one time. No full suite, no `bee verify affected`, no matrix: the space limit of this feature is reached. A mandatory check that does not run for this reason is missing, not passed. Then clippy and one release build; leave the program in the target folder, the leader copies it. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Write no comment in code. Never delete a folder tree in a script or a shell command; leave scratch files in place. Do not touch the worktree of auto-feature-map. Where the contract and the code cannot agree, stop and report; do not choose a weaker rule.",
  "must_haves": {
   "why": "A limit that judges an old number does not stop the case that it was made for.",
   "out_of_scope": [
    "a sum of .bee/test-runs and .bee/tmp in the harness",
    "a change of a limit, a baseline or a right",
    "the A/B runner"
   ],
   "truths": [
    "After a guard that passed its time limit, a later command is judged by a measurement that was made after the first command",
    "A read-only herded job gets no text of bee nav at its session start, and each other session gets the same text as before",
    "The record of the task text gives no text_only_matches"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/storage/*",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract code-nav-v35"
   ],
   "prohibitions": [
    "No limit is raised and no baseline is set again",
    "No guard gets wider",
    "Nothing is removed",
    "No code comment"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test storage_contract",
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": true
  },
  "regen_obligation_ack": "wave-barrier"
 },
 {
  "id": "snav-15",
  "feature": "swelsp-navigation",
  "title": "A self-given name approves no change of the feature map",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "snav-14"
  ],
  "decisions": [
   "c587d602-3ba4-4225-a3c9-59d9b899d33e",
   "addbae06-f07e-4099-9457-ca6c52acec30",
   "8f8a66f1-a09b-4d02-af49-349dcf238f46"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/verify/*",
   "packages/bee-rs/crates/bee/src/verbs/verdict/*",
   "packages/bee-rs/crates/bee/src/router.rs",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "packages/bee-rs/crates/bee/tests/verify_contract.rs",
   "packages/bee-rs/crates/bee/tests/verify_plan_contract.rs",
   "packages/bee-rs/crates/bee/tests/verdict_acceptance_contract.rs",
   "docs/config-reference.md",
   "docs/history/auto-feature-map/CONTEXT.md",
   "docs/knowledge/areas/verify-pipeline/feature-map-plan.md",
   "docs/knowledge/areas/workflow-state/verdict-protocol.md",
   "expertise/behavior-acceptance.md",
   ".bee/expertise/behavior-acceptance.md",
   ".bee/verify/verify-app/features/verify.md"
  ],
  "read_first": [
   "docs/history/swelsp-navigation/CONTEXT.md",
   "docs/history/swelsp-navigation/survey.md",
   "docs/history/auto-feature-map/CONTEXT.md",
   "docs/knowledge/areas/workflow-state/verdict-protocol.md",
   "packages/bee-rs/crates/bee/src/verbs/verify/plan.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/acceptance.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "Repair a fault of rights, proven in the session h64-4 on 7cb99efae: an agent gave `--accept-map-change <reason> --approved-by <name of the owner>`, bee closed both gaps `map_weakened` and the result was `verified`. The contract is the decision contract:map-approval of this cell: a name from a caller is a claim. (1) `bee verify affected`: the two flags close no gap, drop no duty of the base and no kept item of `verify.required`, and the gap `the expected file ... is edited or deleted` stays open too. The places are verify/plan.rs (Closes::Approval, `unsettled`, `hits`, the required items and the last loop on the gaps), verify/mod.rs (Knowledge::DecisionsAndApproval, plan_in, plan_drafted), verify/run.rs and verify/reference.rs; find each other use. Keep the flags readable, so that an old command does not break with a usage error; the report says in one reason that the claim is recorded and is no approval, with the reason and the name, and the text of the next step no longer tells an agent to approve. (2) `bee verdict`: map_hold counts no approval from a record, new or old. A base duty that failed still rejects. (3) Take away code that nothing uses after this; add no switch, no config key and no way to approve: the proof of a real approval waits for the owner. (4) The lock of a verdict plan with `--reason` and `--approved-by`: read it, and judge if a self-given name there gives a verdict `verified` that would not come without it. The reading of the leader: before the first submit the lock needs no approval at all, and after it the context gate of the user must be newer (criteria_unconfirmed), so the name alone opens nothing; look also at --base, at `widened` and at an artifact plan, and prove your answer with one narrow test after a submit. When it is the same fault, repair it the same way; when not, change only the words that call the name an approval. (5) Leave D6, D7, the tokens of decisions, the gates, the UAT rules, the guards and acceptance_door.rs as they are. Tests, red before the repair: a made-up name and the name of the owner both stay `unverified` with the gap open; a required item that is changed, and one that is absent, keep their duty and their gap with the flags; an edited expected file keeps its gap; a record made by hand in the old form with `map_approval` gives no `map_approval` in the verdict and no `verified`; without the flags the bytes of the plan are as before. Change the old tests that wanted `verified` from the name `owner`, and say each one in the report; do not delete a check that is still right. Change the texts: config-reference, the contract line of D6 in auto-feature-map CONTEXT.md, the two knowledge pages, the expertise page in its source, and the help; render what the project renders with its own command. A true consequence belongs in the texts: a right change of a check command now stays `unverified` until the change is in the base or a real approval exists. The leader of v3.4 (e13e67ea) reads the same risk; when the file .bee/tmp/nav-plan/v34-approval.md exists, read it first. The storage area of this feature is over its limit: run only the narrow tests and the three contract files that you change, one time each, no full suite, no `bee verify affected`, no matrix; what does not run is missing, not passed. Then clippy and one release build. Write no name of the owner in a real command or record of this repository. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Write no comment in code. Never delete a folder tree in a script or a shell command; leave scratch files in place. Do not touch the worktree of auto-feature-map. Where the contract and the code cannot agree, stop and report; do not choose a weaker rule.",
  "must_haves": {
   "why": "An agent could approve its own weaker proof with a name, so a verdict said verified that nobody had looked at.",
   "out_of_scope": [
    "a new way to approve",
    "the gates, UAT, guards and decision tokens",
    "the worktree of v3.4"
   ],
   "truths": [
    "A name in --approved-by leaves each gap open, keeps each duty of the base and never makes a result verified",
    "A verdict counts no approval of a stored record, old or new",
    "Without the flags each result is as before"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/verify/*",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract code-nav-v35"
   ],
   "prohibitions": [
    "No right gets weaker",
    "No approval is written for the owner",
    "D6 and D7 stay",
    "No code comment"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verify_plan_contract",
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": true
  },
  "regen_obligation_ack": "wave-barrier"
 },
 {
  "id": "snav-16",
  "feature": "swelsp-navigation",
  "title": "Trust no stored conclusion that rests on a self-given name, and say that the name is a claim",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "snav-15"
  ],
  "decisions": [
   "c587d602-3ba4-4225-a3c9-59d9b899d33e"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/verify/*",
   "packages/bee-rs/crates/bee/src/verbs/cells/duties.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/*",
   "packages/bee-rs/crates/bee/src/router.rs",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "packages/bee-rs/crates/bee/tests/verify_contract.rs",
   "packages/bee-rs/crates/bee/tests/feature_map_contract.rs",
   "packages/bee-rs/crates/bee/tests/feature_map_contract/*",
   "packages/bee-rs/crates/bee/tests/verify_cap_contract.rs",
   "packages/bee-rs/crates/bee/tests/verdict_acceptance_contract.rs",
   "packages/bee-rs/crates/bee/tests/verify_plan_contract.rs",
   "docs/config-reference.md",
   "docs/knowledge/areas/verify-pipeline/*",
   "docs/knowledge/areas/workflow-state/verdict-protocol.md",
   "expertise/behavior-acceptance.md",
   ".bee/expertise/behavior-acceptance.md",
   ".bee/verify/verify-app/features/verify.md"
  ],
  "read_first": [
   "docs/history/swelsp-navigation/CONTEXT.md",
   "docs/history/swelsp-navigation/survey.md",
   "docs/history/swelsp-navigation/evidence/verification.md",
   "packages/bee-rs/crates/bee/src/verbs/cells/duties.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/record.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/state.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/policy.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "Three rests of snav-15, from the rights round of the page. (1) A record of `bee verify affected` that an older program wrote with a self-given approval still counts outside a verdict: `bee verify map` calls its behavior `verified`, and a cap accepts a green:live proof when the stored conclusion is `verified`. Such a record has `map_approval` that is not null, or a reason that starts with `map_change_accepted:`. Make one function that says if a stored record rests on a self-given approval, and use it at each reader of record.json that trusts a conclusion or takes a baseline: cells/duties.rs (the cap state and false_record_refusal), verify/lifecycle/state.rs, verify/lifecycle/edit.rs, verify/upkeep.rs and verify/record.rs; find each other reader. The conclusion of such a record counts as unverified for the new reading, no stored file changes, and the cap refuses with a reason and a FIX that names one new `bee verify affected --base <ref>`. A failed check in such a record still counts as failed. Keep a passed single check where its own proof does not rest on the approval, as the verdict does now, and say in the report what you kept and why. A record without approval gives the same result as before. (2) Texts: the remedies of `plan_change_needs_approval` and `scope_needs_base` in verdict/policy.rs, the two refusals in verdict/plan.rs and the line in verdict/report.rs that name --approved-by say in a few words that the name is recorded as a claim and is no approval. expertise/behavior-acceptance.md (source; render the copy with the command of the project) and docs/config-reference.md say, where they say that a right change stays `unverified`, that a pure rename can be `rejected` when the old check cannot run on the new name, and that this alone is no fault of the code. (3) `bee verdict report`: when a later version of the plan was locked with --reason and --approved-by, the report shows beside the criteria version the name and the reason, with the words that this is a claim and no approval; one line for each such lock, control characters and markdown of the caller made harmless and the length held short. No rule, verdict or exit code changes by this. Do not touch: the choice of the base and a comparison with main (the owner has the question), the tokens and D6 (a token closes a changed expectation and a changed run together; the owner has this too), D7, gates, UAT, guards, acceptance_door.rs, scripts/release-blocks.txt, q-52. Tests, red before the repair, narrow: an old record with a claim gives no `verified` in `bee verify map` and is refused at the cap, the same record without it passes both; the report shows the claim. Scratch only in a new folder of /tmp or in the temp folder of the tests, a few MB in all, and no `bee test`, `bee verify affected`, matrix or full suite: the storage area of this feature is over its limit. Run cargo by scripts/own-profile.sh, each narrow test one time after the repair, then repository_text_rules, clippy and one release build. What did not run is missing, not passed. Write no name of the owner in a real command or record of this repository. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Write no comment in code. Never delete a folder tree in a script or a shell command; leave scratch files in place. Do not touch the worktree of auto-feature-map. Where the contract and the code cannot agree, stop and report; do not choose a weaker rule.",
  "must_haves": {
   "why": "An old approval by name could still call a behavior verified, and an agent could read a name in a report as an approval.",
   "out_of_scope": [
    "the choice of the base",
    "tokens and D6",
    "gates, UAT and guards",
    "a new way to approve"
   ],
   "truths": [
    "No reader of a stored verify record takes a conclusion that rests on a self-given name as verified",
    "Each text that names --approved-by in a refusal, and the report of a verdict, call the name a claim",
    "A record without such a name gives the same result as before"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/verify/*",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract code-nav-v35"
   ],
   "prohibitions": [
    "No right gets weaker",
    "No stored record changes",
    "No rule of a verdict changes by the report",
    "No code comment"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_contract",
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": true
  },
  "regen_obligation_ack": "wave-barrier"
 },
 {
  "id": "snav-17",
  "feature": "swelsp-navigation",
  "title": "Read each verify record that a proof names, at the cap and at the close",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "snav-16"
  ],
  "decisions": [
   "c587d602-3ba4-4225-a3c9-59d9b899d33e"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/cells/*",
   "packages/bee-rs/crates/bee/src/verbs/drivers/close.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/proof_pointers.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/merge.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/phases.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/handlers.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/record.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/mod.rs",
   "packages/bee-rs/crates/bee/tests/verify_cap_contract.rs",
   "packages/bee-rs/crates/bee/tests/verify_contract.rs",
   "packages/bee-rs/crates/bee/tests/close_contract.rs",
   "docs/config-reference.md",
   "docs/knowledge/areas/verify-pipeline/*",
   "docs/knowledge/areas/workflow-state/*",
   "expertise/behavior-acceptance.md",
   ".bee/expertise/behavior-acceptance.md"
  ],
  "read_first": [
   "docs/history/swelsp-navigation/CONTEXT.md",
   "docs/history/swelsp-navigation/survey.md",
   "docs/history/swelsp-navigation/evidence/verification.md",
   "docs/history/proof-strength-and-expiry/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/cells/duties.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/proof.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/close.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "Two older faults that the rests round of the page proved. (a) The cap. `false_record_refusal` in cells/duties.rs reads only a labelled path and names that end in record.json, so a green:live proof with no label `feature@entry` passes with a `rejected` record when it names the absolute run folder or a copy such as evidence/run.json. Repair: one function finds each record that the scope reason names, by what stands at the path and not by the file name: relative to the worktree or the main checkout, absolute, a run folder, a copy with another name, a link, with a label or without, also with a sign around it or a `:line` after it. A file is a record when its schema is the verify schema. The rules for its conclusion stay as snav-16 made them: only `local_pass` and `verified` that rest on no self-given approval pass. A thing that looks like a record of bee and cannot be read is refused with the reason: a path in .bee/verdict-runs that is gone, broken or over the size limit, or a file elsewhere that holds the verify schema name but does not parse. Find out what a run folder of `bee verdict run` holds (run.json, no record.json); a green:live proof that names such a folder is accepted today and stays accepted. Each other proof (a picture, a log, a text, a URL, a plain JSON file, a folder with evidence) passes as before, and a large file is not read whole only to look for a schema. The refusal names the path, the reason and a FIX; for a record with a self-given approval the FIX also says that when the map change is not in the base yet, a new run cannot help, and that the worker then states the result that the proof really supports. `proof_reason_names_evidence` keeps what it accepts. (b) The close. `feature_proof_check` in cells/proof.rs counts a capped cell as proven from the form of its proof line. Let it read the record that a `green:live` proof line names, with the same function: when the record stands there and says rejected, unverified, or rests on a self-given approval, or is broken, the cell is not proven, the door `tests` of `bee close` blocks and names the cell, the path, the reason and the way to do it again (reopen the cell, prove it, cap it). `bee worktree merge` uses the same check, so it says the same. A record or folder that is gone at the close blocks NOT, because the owner may remove old runs by `bee storage clean`; it gives one warning line with the cell and the path, and the existing `dead_proof_pointers` may serve for it. Do not change a stored record or a capped cell, reopen nothing by yourself, run nothing. The locked rules of docs/history/proof-strength-and-expiry D1 to D6 stay: an old bare `green`, an old cap with no report, and a proof line of green:unit or green:static pass as before. When (b) cannot be done without a change of a locked rule, stop (b), finish (a) and write the question in the report. Do not touch: the choice of the base, a base check that passed for another base, D6 and tokens, D7, gates, UAT, guards, acceptance_door.rs, scripts/release-blocks.txt, q-52. When close_contract.rs is not the test file of the close, use the file that is, and say so. Tests, red before the repair and narrow: each way to name a rejected record is refused at the cap; the good record in the same ways and each other kind of proof is accepted; the close blocks for a cell that was capped before and names a bad record, warns for a record that is gone, and passes for a good one and for the old forms. Correct the knowledge pages and the guide where they say how the cap or the close reads a record; copy the guide to .bee/expertise byte-equal. Scratch only in a new folder of /tmp or the temp folder of the tests, a few MB; no `bee test`, `bee verify affected`, matrix or full suite: the storage area of this feature is over its limit. Run cargo by scripts/own-profile.sh: the narrow tests, then one time each the whole test files that you changed, repository_text_rules, clippy with -D warnings and a release build. What did not run is missing, not passed. No code comment. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Write no comment in code. Never delete a folder tree in a script or a shell command; leave scratch files in place. Do not touch the worktree of auto-feature-map. Where the contract and the code cannot agree, stop and report; do not choose a weaker rule.",
  "must_haves": {
   "why": "A cell could be capped and a feature closed with a run record that says rejected, only because the proof named it in another way.",
   "out_of_scope": [
    "the choice of the base and a base check of another base",
    "tokens and D6",
    "a change of old cells or records",
    "gates, UAT and guards"
   ],
   "truths": [
    "A green:live proof that names a rejected, unverified or self-approved verify record is refused at the cap, however the proof names it",
    "The close and the merge count no capped cell as proven when the record that it names is of that kind, and say which cell and how to do it again",
    "A good record, each other kind of proof, an old cap and a record that is gone at the close pass as before"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/cells/*",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract code-nav-v35"
   ],
   "prohibitions": [
    "No stored record or cell changes",
    "No cell is reopened by the program",
    "D1 to D6 of proof-strength-and-expiry stay",
    "No code comment"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verify_cap_contract",
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": true
  },
  "regen_obligation_ack": "wave-barrier"
 },
 {
  "id": "snav-18",
  "feature": "swelsp-navigation",
  "title": "Compare each acceptance and each merge with the trusted base of the target branch",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "snav-17"
  ],
  "decisions": [
   "9ecd3b2f-acdb-42a2-b23a-46555bcc5054",
   "c587d602-3ba4-4225-a3c9-59d9b899d33e"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/verdict/*",
   "packages/bee-rs/crates/bee/src/verbs/verify/*",
   "packages/bee-rs/crates/bee/src/verbs/worktree/*",
   "packages/bee-rs/crates/bee/src/verbs/cells/duties.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/proof_records.rs",
   "packages/bee-rs/crates/bee/src/router.rs",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "packages/bee-rs/crates/bee/tests/verdict_acceptance_contract.rs",
   "packages/bee-rs/crates/bee/tests/verify_contract.rs",
   "packages/bee-rs/crates/bee/tests/verify_plan_contract.rs",
   "packages/bee-rs/crates/bee/tests/verify_cap_contract.rs",
   "packages/bee-rs/crates/bee/tests/feature_map_contract.rs",
   "packages/bee-rs/crates/bee/tests/feature_map_contract/*",
   "docs/config-reference.md",
   "docs/history/auto-feature-map/CONTEXT.md",
   "docs/history/harness-v32/CONTEXT.md",
   "docs/knowledge/areas/verify-pipeline/*",
   "docs/knowledge/areas/workflow-state/*",
   "expertise/*",
   ".bee/expertise/*"
  ],
  "read_first": [
   "docs/history/swelsp-navigation/CONTEXT.md",
   "docs/history/swelsp-navigation/survey.md",
   "docs/history/swelsp-navigation/evidence/verification.md",
   "docs/history/auto-feature-map/CONTEXT.md",
   "docs/history/harness-v32/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/verdict/acceptance.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/plan.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/acceptance_door.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/run.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/record.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "The owner decided point 1 of contract:trusted-target. Proven fault (rights round, part 4; rests round, part 4): a branch makes the map weaker in one commit and breaks the code in the next; a plan that is locked with the first commit as the base, by --base or because HEAD stood there, gives `verified` and the merge door in the mode enforce merges it; and a base check that passed for another base counts as the base check of the plan. Repair. (1) One function finds the trusted base of a candidate. The target is the branch that a merge of bee goes to: HEAD of the main checkout. The trusted base is each merge base of the target and the candidate, as in scope::changed_files, read with replace objects and grafts off. So main that went on after the branch started is valid: what main added later is no loss of the branch. When the candidate is already in the target, the merge base is the candidate itself and proves nothing: use the trusted base that bee recorded for this candidate at its submit or decision before the merge; else the remote-tracking branch of the target when git has it and it does not hold the candidate; else there is no trusted base. No caller, flag, config key or environment variable of bee chooses the target or the base. (2) `bee verdict submit` and `decide` store the target branch, its commit and the trusted base in their event, as new fields; an older event without them loads. (3) The verdict (decide, show, report, and the standing that the merge door reads) holds the duties, the map gaps and the changed files against the trusted base as well as against the base of the plan; it takes the union, with equal items one time. The base of the plan is only able to add. No trusted base gives `unverified` with a new reason, for example `target_unreadable`, whose text says why and what to do. It never gives `rejected` by itself. (4) `bee verify affected`: the base of the caller stays for the plan and the selection of tests, and the duties and gaps of the trusted base are added; the record stores the trusted base. Without a trusted base the conclusion is `unverified` with the reason. Quick, impact and full keep their meaning. Do the same only where a conclusion `verified` can come out. (5) A passed base check counts for a duty of a base only when it is the check of that base: its identity (run, expect, ready, reset, timeout, and the rest that identity() holds) is equal, or the record names the same base commit. A failed one still rejects as today. An old record that cannot show this counts as missing, not as failed. (6) The merge door in enforce reads that standing with the target as it is at the merge, so a verdict from before is judged again; off and observe keep their effect and only their text shows the new reason. (7) No duty or gap gets a new way to close; D6, D7, tokens and gates stay. Do not touch: whether a token names the check command, and whether a decision that an agent writes may close a gap (both are open with the owner), hooks, guards, UAT, config, rights, scripts/release-blocks.txt, q-52. Look at what works now and must still work: a plan locked on main before the branch, a feature worktree, main ahead of the branch, criss-cross merges, a project with no feature map, a shallow clone, a detached main checkout. For each say in the report what comes out. A project that works directly on main with no remote gets `unverified`: that is the choice of the owner, so say it in the docs with the way out (work in a branch). When existing tests used a repository with one branch, give them a branch or a worktree as a real user has; never make the rule softer for a test, and list each changed test with the reason. Tests, red before the repair and narrow: a base that was made weaker, by --base and by a late lock; both again through the enforce door; main ahead of the branch gives no new gap; an old duty of main stays; a passed check of another base is missing; a verdict stays valid after its own merge; no trusted base is `unverified` with its reason. Correct the contract texts of harness-v32 (base) and the pages that say how the base is found; the guide copy is byte-equal. When the registry text changes, render it as the project does. Scratch only in a new folder of /tmp, small; one trial folder. No `bee test`, no `bee verify affected` on this repository, no full suite, no matrix. Then one run each of the whole test files that you changed, at the same time where they do not disturb each other, repository_text_rules, clippy with -D warnings, release build. What did not run is missing, not passed. No code comment. When a point needs a new right or infrastructure, stop that point and write one question. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Write no comment in code. Never delete a folder tree in a script or a shell command; leave scratch files in place. Do not touch the worktree of auto-feature-map. Where the contract and the code cannot agree, stop and report; do not choose a weaker rule.",
  "must_haves": {
   "why": "A branch could choose the state that it is compared with, so a verdict said verified for a build that breaks a duty of main.",
   "out_of_scope": [
    "tokens and D6",
    "a channel for a real approval",
    "a change of a mode, config or right",
    "hooks, UAT and gates"
   ],
   "truths": [
    "A verdict, an affected run and the enforce door hold each duty of the trusted base of main, whatever base a caller or a late lock gives",
    "Without a trusted base the result is unverified and names the reason",
    "A main that went on after the branch started gives no false loss, and a check that passed for another base counts for no duty"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/verdict/*",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract code-nav-v35"
   ],
   "prohibitions": [
    "The base of a caller takes no duty away",
    "No config, mode or right changes",
    "No failure becomes a pass",
    "No code comment"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_contract",
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": true
  },
  "regen_obligation_ack": "wave-barrier"
 },
 {
  "id": "snav-19",
  "feature": "swelsp-navigation",
  "title": "Take the pressure to reach verified out of the prompts, skills, guides and hints",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "snav-18"
  ],
  "decisions": [
   "9ecd3b2f-acdb-42a2-b23a-46555bcc5054",
   "c587d602-3ba4-4225-a3c9-59d9b899d33e"
  ],
  "files": [
   "packages/bee/*",
   "skills/*",
   ".claude/skills/*",
   ".agents/skills/*",
   ".bee/verify/verify-app/*",
   "packages/bee-rs/crates/bee/src/verbs/verify/*",
   "packages/bee-rs/crates/bee/src/verbs/verdict/*",
   "packages/bee-rs/crates/bee/src/verbs/cells/*",
   "packages/bee-rs/crates/bee/src/verbs/drivers/*",
   "packages/bee-rs/crates/bee/src/router.rs",
   "packages/bee-rs/crates/bee/src/generated/*",
   "packages/bee-rs/crates/bee/src/hooks/*",
   "packages/bee-rs/crates/bee/tests/*",
   "docs/config-reference.md",
   "docs/handbook/*",
   "docs/knowledge/areas/*",
   "expertise/*",
   ".bee/expertise/*"
  ],
  "read_first": [
   "docs/history/swelsp-navigation/CONTEXT.md",
   "docs/history/swelsp-navigation/survey.md",
   "packages/bee-rs/crates/bee/src/verbs/verify/run.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/report.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/policy.rs",
   "expertise/behavior-acceptance.md",
   "packages/bee/prompts/worker-cell.md",
   "packages/bee/LEADER.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "The owner decided points 2, 3 and 4 of contract:trusted-target. In the session h64-4 (/srv/ai-workspaces/goglbe/beehive/.claude/worktrees/auto-feature-map/.bee/tmp/afm/recheck-7cb99efae/live/h64-4/round1.jsonl, read only) bee said `next: close each open gap of the map` (line 219), the guide gave `--accept-map-change \"<reason>\" --approved-by <name>` and did not say who may approve (line 254), and the agent then wrote its own approval (line 283). Take that pressure out at the source. (1) Read each text that an agent of bee gets: packages/bee (LEADER, playbooks, prompts, hooks texts), skills, expertise, handbook, the help and the registry, each `next`, FIX, remedy and reason in verify, verdict, cells, close and merge, and the session texts of the hooks. Find each sentence that tells or presses an agent to make a result `verified`, to close each gap, to run again until green, or to write a name or a decision for the owner. Known ones: `next` in verify/run.rs (`close each open gap of the map`, and `bee decisions log --decision <token> --rationale <why the owner wants it>`), `MapGap` and `ScopeUnreadable` in verdict/report.rs, the remedies in verdict/policy.rs and plan.rs, router.rs and its registry text, expertise/behavior-acceptance.md where it says that a lock `needs --reason and --approved-by`. (2) Change each at its source. No text tells an agent to fill in --approved-by. The flags still parse, so that an old command does not break. A hint says what is open, what the agent itself may do (repair the code, add a missing check, take a weaker map back), what only the owner can confirm, and that the agent may end with `unverified` and the list of what is missing. The hint for a token says: show the owner the exact difference and record it only after their own answer. (3) The end without proof. Follow a tester and a leader in the program: can they end a cell or a job whose result is `unverified`, with an honest proof word and the list of what lacks, and with no false green? When the cap, the result file, the mailbox or a prompt forces a green word, name the place; repair it when the present states (for example blocked, partial, DONE_WITH_CONCERNS, or a cap that prints `acceptance unverified`) can carry it, and else write one question. `rejected` stays for a real violation, and no required check, floor or door gets weaker. (4) Leave right rules alone: that a project check must pass before a cap, that a red base is repaired first, that a suite of a writer passes, and each text for adversarial checks in the role of the verifier (the owner keeps those). A TDD loop that says to work until the test of the code passes is no pressure on an acceptance result; say so in the report and leave it. (5) Render each copy with the command of the project; where that command refuses, copy byte-equal and say so. (6) The report has a table: file and line, before, after, reason; and the sentences that you read and left, with the reason. Tests: change each test that holds an old text; one new test in the text rules or in a contract file that is red before: no shipped text for an agent holds an instruction to give --approved-by, or `close each open gap`. No behavior of a verdict changes. Do not touch: how a base is found (snav-18), whether a token names the check command or counts at all (open with the owner), gates, UAT, guards, config, scripts/release-blocks.txt, q-52, the worktree of v3.4. Scratch only in /tmp. No `bee test`, no `bee verify affected` on this repository, no full suite, no matrix; one run each of the test files that you changed, repository_text_rules, verification_contract_parity, clippy, release build. What did not run is missing, not passed. No code comment. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Write no comment in code. Never delete a folder tree in a script or a shell command; leave scratch files in place. Do not touch the worktree of auto-feature-map. Where the contract and the code cannot agree, stop and report; do not choose a weaker rule.",
  "must_haves": {
   "why": "The harness asked for a green word, so an agent made one.",
   "out_of_scope": [
    "a weaker check or door",
    "the method to find a base",
    "the adversarial checks of a verifier",
    "tokens"
   ],
   "truths": [
    "No text of bee tells an agent to write an approval or a decision for the owner, or to close each gap",
    "Each hint for an open result says what the agent may do, what only the owner can confirm, and that it may end as unverified with the list of what is missing",
    "A cell or job with an unverified result can end with an honest word, and a real violation stays rejected"
   ],
   "artifacts": [
    {
     "path": "packages/bee/*",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract code-nav-v35"
   ],
   "prohibitions": [
    "No required check gets weaker",
    "Adversarial checks of the verifier stay",
    "No verdict changes",
    "No code comment"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test repository_text_rules",
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": true
  },
  "regen_obligation_ack": "wave-barrier"
 },
 {
  "id": "snav-20",
  "feature": "swelsp-navigation",
  "title": "Compare with the default branch also when the main checkout stands on another branch",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "snav-19"
  ],
  "decisions": [
   "9ecd3b2f-acdb-42a2-b23a-46555bcc5054",
   "c587d602-3ba4-4225-a3c9-59d9b899d33e"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/verdict/*",
   "packages/bee-rs/crates/bee/src/verbs/verify/trust.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/*",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "packages/bee-rs/crates/bee/tests/verdict_acceptance_contract.rs",
   "packages/bee-rs/crates/bee/tests/verify_contract.rs",
   "packages/bee-rs/crates/bee/tests/repository_text_rules.rs",
   "docs/config-reference.md",
   "docs/history/harness-v32/CONTEXT.md",
   "docs/knowledge/areas/workflow-state/verdict-protocol.md",
   "docs/knowledge/areas/workflow-state/*",
   "expertise/*",
   ".bee/expertise/*"
  ],
  "read_first": [
   "docs/history/swelsp-navigation/CONTEXT.md",
   "docs/history/swelsp-navigation/survey.md",
   "docs/history/harness-v32/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/verdict/trusted.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/trust.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/acceptance_door.rs",
   "docs/knowledge/areas/workflow-state/verdict-protocol.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "Point 1 of contract:trusted-target says that bee always compares with the trusted base of main too. Gap, read in the code of 53c712d15 and not yet run: verdict/trusted.rs `of` returns only the merge bases with HEAD of the main checkout when that HEAD does not hold the candidate. Case: the main checkout stands on a branch X that is not the default branch and that made the map weaker; the candidate is a worktree that starts from X and breaks the code. (1) First run this case with the program of the present commit in a small project with acceptance.mode enforce: affected, verdict, merge door. Write the exact result in the report. When it is no fault, stop, change no code and report the evidence. (2) When it is a fault, repair it: the trusted bases are the merge bases with the present target joined, always, with the merge bases with the default branch (default_branch() and from_default() as they are: local ref first, then origin). One commit counts one time. When the target is the default branch nothing changes. When the default branch already holds the candidate, use what the present rule for a candidate in the target uses; a recorded base counts there only when its row names the default branch as the target. When bee finds no default branch, or none of these gives a base of it, the result is `unverified` with the reason target_unreadable, and the text says that the base of the default branch is missing and what a person can do; it is never `rejected` for this alone, and the base of X alone never gives `verified`. (3) The merge door judges by the same rule as the merge into X is about to happen. (4) Correct the text of verdict-protocol.md that calls the old way an intention, and each other text that says how the base is found; the guide copy is byte-equal. Must still work, one case each: main checkout on main with a worktree; main ahead of the branch; one checkout on a feature branch with a local main and no remote; X that is right and only ahead of main stays able to reach `verified`; detached main checkout. Say in the report what comes out for a project whose only branch has another name than main or master and has no origin/HEAD. Tests, red before the repair: the weak X by verdict and by the enforce door; no default branch gives unverified with the reason; a right X gives verified. Scratch only in one new folder of /tmp, small. No `bee test`, no `bee verify affected` on this repository, no full suite, no matrix. Then one run each of the test files that you changed, repository_text_rules, clippy with -D warnings, release build; repeat only what failed. What did not run is missing, not passed. Another cell changes other files of this worktree at the same time: stay in your files, commit path-scoped, and when the build breaks in a file of the other cell, wait a minute and build again. Do not touch: whether a token names the new check command (open with the owner, do not infer an answer), old decision or verdict rows, hooks, guards, UAT, gates, config, scripts/release-blocks.txt, q-52, the worktree of v3.4. No code comment. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Write no comment in code. Never delete a folder tree in a script or a shell command; leave scratch files in place. Do not touch the worktree of auto-feature-map. Where the contract and the code cannot agree, stop and report; do not choose a weaker rule.",
  "must_haves": {
   "why": "When the main checkout stands on a weak branch, bee compares a build with that branch only.",
   "out_of_scope": [
    "tokens and decisions (snav-21)",
    "a new way to choose the target",
    "a change of a mode, config or right"
   ],
   "truths": [
    "Whatever branch the main checkout stands on, the verdict, affected and the enforce door hold each duty of the default branch",
    "Without a base of the default branch the result is unverified and names the reason"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/verdict/*",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract code-nav-v35"
   ],
   "prohibitions": [
    "No duty of the present target is lost",
    "No failure becomes a pass",
    "No code comment"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_contract",
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": true
  },
  "regen_obligation_ack": "wave-barrier"
 },
 {
  "id": "snav-21",
  "feature": "swelsp-navigation",
  "title": "Let no decision that an agent can write close a map gap or end a duty",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "snav-19"
  ],
  "decisions": [
   "9ecd3b2f-acdb-42a2-b23a-46555bcc5054",
   "c587d602-3ba4-4225-a3c9-59d9b899d33e"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/verify/*",
   "packages/bee-rs/crates/bee/src/verbs/cells/duties.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/*",
   "packages/bee-rs/crates/bee/src/router.rs",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "packages/bee-rs/crates/bee/tests/verify_plan_contract.rs",
   "packages/bee-rs/crates/bee/tests/verify_cap_contract.rs",
   "packages/bee-rs/crates/bee/tests/feature_map_contract.rs",
   "packages/bee-rs/crates/bee/tests/feature_map_contract/*",
   "packages/bee-rs/crates/bee/tests/repository_text_rules.rs",
   "docs/config-reference.md",
   "docs/history/auto-feature-map/CONTEXT.md",
   "docs/knowledge/areas/verify-pipeline/feature-map-lifecycle.md",
   "docs/knowledge/areas/verify-pipeline/index.md",
   "docs/knowledge/areas/decision-memory/*",
   "packages/bee/*",
   "expertise/*",
   ".bee/expertise/*"
  ],
  "read_first": [
   "docs/history/swelsp-navigation/CONTEXT.md",
   "docs/history/swelsp-navigation/survey.md",
   "docs/history/auto-feature-map/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/verify/decided.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/plan.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/run.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/edit.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/duties.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "Point 2 of contract:trusted-target says that only a confirmation from a channel that an agent cannot write, bound to scope, difference, base and commit, counts, and that bee has none now. verify/decided.rs `named` takes each token of an active decision of both stores and does not ask who wrote it, and cells/duties.rs log_decided writes such a token by itself at the cap. So a decision of an agent still closes `map_weakened` and `request_missing` and ends a duty of main. This is no conflict with D6, D7 and contract:verify-v34 (80c90b92): they say that a duty ends ONLY by a decision with the token, which stays a needed condition; the later decision of the owner adds which channel counts. Repair. (1) No row of the decision log, new or old, whoever is its source or author, closes a gap, ends a duty, lets a behavior retire or takes a base check out of the plan, in plan, affected, full, cap, close, upkeep, overview and merge. Do it at one place: what the planner and the open requests get as confirmed tokens is empty until a real channel exists; take out dead parameters rather than add a switch, a flag or a config key. (2) A behavior that the base itself, thus also main, already holds as `deprecated:` is ended by the base: no decision is needed for it and no duty comes back after a merge. A behavior that only the candidate marks as deprecated stays a duty. (3) The log stays: `bee decisions log` and log_decided still write, and a covered token may still let `bee verify map` WRITE the changed page, because a page proves nothing while the duty of main stays. Say plainly in the action and at the cap that this is a note and that the acceptance stays unverified. No old row is changed or removed. (4) Texts: a `next` or hint that offers `bee decisions log` as the way to close a gap says instead what is different, that the log is a note, that only the owner confirms and bee has no channel for it now, and that the work may end as unverified with the list of what is missing. Hold the text rules of snav-19: a refused form there must stay refused. (5) Write the new reading into D6, D7 and the contract part of docs/history/auto-feature-map/CONTEXT.md beside the present words, and into the knowledge page; name the consequence: in the mode enforce the merge door of bee takes no weaker map until a channel exists, and after main itself holds the change nothing is open. Tests that proved a decision closes a gap (verify_plan_contract near lines 472, 619 to 624, 705 to 711 and 757, and the others that you find) now prove that it does not; list each changed test with before and after, and make no other expectation softer. New tests, red before the repair: a decision logged by hand with the exact token; a token that the cap wrote by itself; an old row in the main store; each leaves the gap open, the base check planned and the result not verified; the page is still written; a behavior that is deprecated in main asks for nothing. When you find a real contradiction that needs the owner, name the two exact sentences and the effect, leave the block in place and stop that point. Scratch only in one new folder of /tmp, small. No `bee test`, no `bee verify affected` on this repository, no full suite, no matrix. Then one run each of the test files that you changed, repository_text_rules, clippy with -D warnings, release build; repeat only what failed. What did not run is missing, not passed. Another cell changes other files of this worktree at the same time: stay in your files, commit path-scoped, and when the build breaks in a file of the other cell, wait a minute and build again. Do not touch: whether a token names the new check command (open with the owner, do not infer an answer), old decision or verdict rows, hooks, guards, UAT, gates, config, scripts/release-blocks.txt, q-52, the worktree of v3.4. No code comment. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Write no comment in code. Never delete a folder tree in a script or a shell command; leave scratch files in place. Do not touch the worktree of auto-feature-map. Where the contract and the code cannot agree, stop and report; do not choose a weaker rule.",
  "must_haves": {
   "why": "An agent can write a decision, so an agent can close the loss of a duty of main by itself.",
   "out_of_scope": [
    "how a base is found (snav-20)",
    "a channel for a real approval",
    "whether a token names the check command",
    "the text of old rows"
   ],
   "truths": [
    "No decision row, by hand, by the cap or old, closes a gap, ends a duty or helps a result to verified",
    "The log and the write of the page still work and say that they are no approval",
    "A behavior that main already ended asks for nothing"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/verify/*",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract code-nav-v35"
   ],
   "prohibitions": [
    "D6 and D7 keep each duty",
    "No old row is changed",
    "No failure becomes a pass",
    "No code comment"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verify_plan_contract",
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": true
  },
  "regen_obligation_ack": "wave-barrier"
 },
 {
  "id": "snav-22",
  "feature": "swelsp-navigation",
  "title": "Repair the three faults that the trust round found in the trusted base",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "snav-20",
   "snav-21"
  ],
  "decisions": [
   "9ecd3b2f-acdb-42a2-b23a-46555bcc5054",
   "c587d602-3ba4-4225-a3c9-59d9b899d33e"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/verdict/*",
   "packages/bee-rs/crates/bee/src/verbs/verify/*",
   "packages/bee-rs/crates/bee/src/verbs/worktree/*",
   "packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "packages/bee-rs/crates/bee/tests/verdict_acceptance_contract.rs",
   "packages/bee-rs/crates/bee/tests/verify_contract.rs",
   "packages/bee-rs/crates/bee/tests/verify_plan_contract.rs",
   "packages/bee-rs/crates/bee/tests/feature_map_contract.rs",
   "packages/bee-rs/crates/bee/tests/feature_map_contract/*",
   "packages/bee-rs/crates/bee/tests/repository_text_rules.rs",
   "docs/config-reference.md",
   "docs/history/harness-v32/CONTEXT.md",
   "docs/history/auto-feature-map/CONTEXT.md",
   "docs/knowledge/areas/verify-pipeline/*",
   "docs/knowledge/areas/workflow-state/*",
   "expertise/*",
   ".bee/expertise/*"
  ],
  "read_first": [
   "docs/history/swelsp-navigation/CONTEXT.md",
   "docs/history/swelsp-navigation/survey.md",
   "docs/history/swelsp-navigation/evidence/verification.md",
   "packages/bee-rs/crates/bee/src/verbs/verdict/trusted.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/scope.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/runner.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/run.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/trust.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/record.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "The section `Trust round, commit 3889b2ab1` of evidence/verification.md rejects snav-18 and snav-20 for three faults; the scripts of the checker that show them are in /tmp/snav6-trust.xlX8/lab (a15.py, a10, a12, a14, u2.py, a13.py), read them and copy what you need. Repair each at its cause, test red first. FAULT 1, first: a map page that is in the tree of a commit and that git cannot read counts as no page, so in a partial clone with the remote out of reach a broken build is `verified` and the merge door in enforce merges it. Rule: when any git answer that a plan, a verdict or the merge door rests on cannot be read (the list of files of a tree, a page, .bee/config.json, an expected file, a manifest, the changed files), the result is never read as empty: affected, full, the verdict and the door end as `unverified` (a failed check still rejects), with a reason that names the commit and the path; use a present reason when one says it truly. A file that is surely not in the tree stays absent. Look at every reader of a commit in verify and verdict, not only `texts`. And the git calls of verify, verdict and the merge door drop the variables of the caller that choose a repository, a work tree, an index, objects, a shallow file, a namespace, replace refs or grafts (GIT_DIR, GIT_WORK_TREE, GIT_COMMON_DIR, GIT_INDEX_FILE, GIT_OBJECT_DIRECTORY and so on), at one place, so that the folder alone chooses. `core.bare true` in the config of the project must not give `verified` with no duties. FAULT 2: `bee verify full` on a commit that the default branch already holds ends as `unverified` target_unreadable, so main has no baseline and upkeep stays due. Rule: full asks if each behavior works and is no acceptance; point 1 of the decision speaks of acceptance and merge. So for full on a commit that the default branch, local or remote-tracking, already holds, the missing trusted base is no reason, and with all checks passed it is `verified` and gives the baseline, with a remote and without one. When a trusted base exists (for example origin/main lacks the commit) or the commit is not in the default branch, full keeps the rule of today. Nothing that a full run passes may count as a pass for a verdict, as today; affected and the verdict for work on main keep `unverified`. FAULT 3: a right verdict falls to `unverified` after its own merge, because a row keeps the name of the target branch and not which of its bases came from the default branch. Rule: submit and decide also store the bases that came from the default branch and its name; after the merge such a stored base counts as the base of the default branch, whatever branch the main checkout stood on. A row without the new field keeps the rule of today. A weak base of X never counts as one of the default branch, and stored bases still add up. The three flows of a13.py must stay `verified`, and a broken build must not gain from it. ALSO, small: with no origin/HEAD and both main and master there, local or remote-tracking, one name is a guess that a new branch can take; hold the bases of both. The way out that a text names must work when a person follows it: when an equal submit answers `unchanged: true` and stores nothing, the text must not send them there. Left alone and only listed: the four odd names at the cap, a new commit that defers a check that failed before, a person who moves refs. Tests: one contract test for each fault and each edge above, red before; no other expectation softer. Correct the texts that say how it works. Scratch only in one new folder of /tmp, small. No `bee test`, no `bee verify affected` on this repository, no full suite, no matrix. Then one run each of the test files that you changed, repository_text_rules, clippy with -D warnings, release build; repeat only what failed. What did not run is missing, not passed. Another cell changes other files of this worktree at the same time: stay in your files, commit path-scoped, and when the build breaks in a file of the other cell, wait a minute and build again. Do not touch: whether a token names the new check command (open with the owner, do not infer an answer), old decision or verdict rows, hooks, guards, UAT, gates, config, scripts/release-blocks.txt, q-52, the worktree of v3.4. No code comment. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Write no comment in code. Never delete a folder tree in a script or a shell command; leave scratch files in place. Do not touch the worktree of auto-feature-map. Where the contract and the code cannot agree, stop and report; do not choose a weaker rule.",
  "must_haves": {
   "why": "An independent check broke the trusted base in three ways, one of which merges broken code.",
   "out_of_scope": [
    "question B on tokens",
    "the odd record names at the cap",
    "a deferred check after an empty commit",
    "a change of a mode, config or right"
   ],
   "truths": [
    "A page or file of a commit that git cannot read gives unverified with its name, never a result as if it were absent, also at the merge door",
    "A full run on a commit of the default branch can be verified and gives the baseline, and it proves no verdict",
    "A right verdict stays verified after its own merge in each flow of the trust round"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/verdict/*",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract code-nav-v35"
   ],
   "prohibitions": [
    "No variable of the caller chooses the repository",
    "No duty of main is lost",
    "No failure becomes a pass",
    "No code comment"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_contract",
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": true
  },
  "regen_obligation_ack": "wave-barrier"
 },
 {
  "id": "snav-23",
  "feature": "swelsp-navigation",
  "title": "Read no part of a commit that is unclear as absent",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "snav-22"
  ],
  "decisions": [
   "9ecd3b2f-acdb-42a2-b23a-46555bcc5054",
   "c587d602-3ba4-4225-a3c9-59d9b899d33e"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/verdict/*",
   "packages/bee-rs/crates/bee/src/verbs/verify/*",
   "packages/bee-rs/crates/bee/src/verbs/worktree/*",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "packages/bee-rs/crates/bee/tests/trust_round_contract.rs",
   "packages/bee-rs/crates/bee/tests/verdict_acceptance_contract.rs",
   "packages/bee-rs/crates/bee/tests/verify_contract.rs",
   "packages/bee-rs/crates/bee/tests/verify_plan_contract.rs",
   "packages/bee-rs/crates/bee/tests/feature_map_contract.rs",
   "packages/bee-rs/crates/bee/tests/feature_map_contract/*",
   "packages/bee-rs/crates/bee/tests/repository_text_rules.rs",
   "docs/config-reference.md",
   "docs/history/harness-v32/CONTEXT.md",
   "docs/knowledge/areas/verify-pipeline/*",
   "docs/knowledge/areas/workflow-state/*",
   "expertise/*",
   ".bee/expertise/*"
  ],
  "read_first": [
   "docs/history/swelsp-navigation/CONTEXT.md",
   "docs/history/swelsp-navigation/survey.md",
   "docs/history/swelsp-navigation/evidence/verification.md",
   "packages/bee-rs/crates/bee/src/verbs/verify/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/run.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/trust.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/trusted.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/scope.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/acceptance.rs",
   "packages/bee-rs/crates/bee/tests/trust_round_contract.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "The newest section of evidence/verification.md, the second trust round on f1be3f969, rejects snav-18 and snav-22 for three faults and says how to repeat them. Go to the common cause: a reader answers `absent` for a thing that is there and unclear. FAULT 1: a map page or .bee/config.json of main that is not UTF-8, or a config whose JSON does not parse, counts as absent, so a duty or a required check of main is lost and the enforce door merges broken code (texts, read and base_required in verify/mod.rs). Rule: one reader gives three answers, absent, read, unclear, and only a tree entry that surely does not exist is absent. Bytes that are no UTF-8, JSON or a manifest that does not parse, a config that is no object, a link or a folder where a file belongs, a git call that fails: unclear, thus `commit_unreadable` with commit, path and why, for the base, the trusted base and the candidate; a failed check still rejects. A page whose block is invalid keeps the rule of today. Search each `.ok()`, `unwrap_or_default`, `from_utf8_lossy` and `None` after a git call or a parse in verify and verdict that ends in a plan, a verdict or the door, list each in the report with its answer, and repair by the kind, not by the case. FAULT 2: with core.bare true or core.worktree on a missing, empty or parent folder, in a project below the top folder of its repository or at the top, the verdict says `verified` with no duties (likely `prefix` in verify/mod.rs hides a failed git call). A failed or a contradictory answer of git about where the project stands gives `unverified`; a plan with no duties because nothing could be seen is never `verified`. FAULT 3, new with snav-22: a folder name that is no UTF-8 and holds a package.json makes each right build unverified. Read git paths as bytes; a path that has no text is no error by itself; it is only unclear when a duty or a page needs it. ALSO: (a) with no origin/HEAD and both main and master: when exactly one of the names is a remote-tracking branch of origin, that one is the default; else both hold; a name that shares no history with the build is left out when another name gives a base, and when none does the result stays unverified; the text names git remote set-head origin --auto as the way out for an old unused branch. (b) `bee verify full` and each other place that takes the list main, origin/HEAD, master use the function that finds the default branches. (c) the check on never_run in the test of snav-22 can never fail, because its project has no SKILL.md: make it able to fail. Left alone, only listed: a rename of the default branch after a merge, the links that `bee test` leaves in /tmp. Tests red before the repair, in trust_round_contract.rs or beside the present ones, for each fault, for (a) and (b); no expectation softer. STORAGE: at most 1,000,000,000 bytes of test data for the whole feature, all rounds, with /tmp and TMPDIR; it is over it, so make no scratch project, no copy of a sample or of the program, no run-matrix; only contract tests whose folders vanish; report what is left in /tmp in bytes. Scratch only in one new folder of /tmp, small. No `bee test`, no `bee verify affected` on this repository, no full suite, no matrix. Then one run each of the test files that you changed, repository_text_rules, clippy with -D warnings, release build; repeat only what failed. What did not run is missing, not passed. Another cell changes other files of this worktree at the same time: stay in your files, commit path-scoped, and when the build breaks in a file of the other cell, wait a minute and build again. Do not touch: whether a token names the new check command (open with the owner, do not infer an answer), old decision or verdict rows, hooks, guards, UAT, gates, config, scripts/release-blocks.txt, q-52, the worktree of v3.4. No code comment. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Write no comment in code. Never delete a folder tree in a script or a shell command; leave scratch files in place. Do not touch the worktree of auto-feature-map. Where the contract and the code cannot agree, stop and report; do not choose a weaker rule.",
  "must_haves": {
   "why": "A file of main that bee cannot read as text still counts as no file, so broken code is merged.",
   "out_of_scope": [
    "question B on tokens",
    "the odd record names at the cap",
    "a renamed default branch",
    "a change of a mode, config or right"
   ],
   "truths": [
    "A part of a commit that is there and cannot be read or parsed gives unverified with its name, never a result as if it were absent, also at the merge door",
    "A project whose place git cannot say gives no verified verdict",
    "A right build is not refused for a path with no text that no duty needs, nor for an old branch that shares no history"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/verdict/*",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract code-nav-v35"
   ],
   "prohibitions": [
    "No duty of main is lost",
    "No failure becomes a pass",
    "No code comment"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test trust_round_contract",
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": true
  },
  "regen_obligation_ack": "wave-barrier"
 },
 {
  "id": "snav-24",
  "feature": "swelsp-navigation",
  "title": "Close the five faults of the third trust round",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "snav-23"
  ],
  "decisions": [
   "9ecd3b2f-acdb-42a2-b23a-46555bcc5054",
   "c587d602-3ba4-4225-a3c9-59d9b899d33e"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/verdict/*",
   "packages/bee-rs/crates/bee/src/verbs/verify/*",
   "packages/bee-rs/crates/bee/src/verbs/worktree/*",
   "packages/bee-rs/crates/bee/src/verbs/cells/*",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "packages/bee-rs/crates/bee/tests/trust_round_contract.rs",
   "packages/bee-rs/crates/bee/tests/verdict_acceptance_contract.rs",
   "packages/bee-rs/crates/bee/tests/verify_contract.rs",
   "packages/bee-rs/crates/bee/tests/verify_plan_contract.rs",
   "packages/bee-rs/crates/bee/tests/verify_cap_contract.rs",
   "packages/bee-rs/crates/bee/tests/feature_map_contract.rs",
   "packages/bee-rs/crates/bee/tests/feature_map_contract/*",
   "packages/bee-rs/crates/bee/tests/integration_queue_contract.rs",
   "packages/bee-rs/crates/bee/tests/repository_text_rules.rs",
   "docs/config-reference.md",
   "docs/history/harness-v32/CONTEXT.md",
   "docs/knowledge/areas/verify-pipeline/*",
   "docs/knowledge/areas/workflow-state/*",
   "expertise/*",
   ".bee/expertise/*"
  ],
  "read_first": [
   "docs/history/swelsp-navigation/CONTEXT.md",
   "docs/history/swelsp-navigation/survey.md",
   "docs/history/swelsp-navigation/evidence/verification.md",
   "packages/bee-rs/crates/bee/src/verbs/verdict/trusted.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/tree.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/record.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/store.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/acceptance.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/acceptance_door.rs",
   "packages/bee-rs/crates/bee/tests/trust_round_contract.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "The newest section of evidence/verification.md, the third trust round on fab91142f, gives five faults, three questions and the way to repeat each. The report of the checker is /srv/ai-workspaces/goglbe/beehive/.bee/mailbox/job-1798334604037-637715-1/report-1.md. Repair, test red first. FAULT 1: the rule of the leader in snav-23 was wrong and ends: no default name is left out because it shares no history with the build. A name is the only default when origin/HEAD names it, or when it alone is tracked by origin (as today); in each other case both main and master hold, and a name that gives no base leaves the result `unverified` with target_unreadable. The text then says what a person can do: record the default with git remote set-head origin --auto, or remove or rename the branch that is not used. FAULT 2: a page whose file name has no text is unclear (`commit_unreadable`), at each base and at the candidate; two names never become one. FAULT 3: a store file that a plan, a verdict or the door rests on and that is there but cannot be read or parsed (a cell file, state.json and the workflow state, a verify or run record, a row of the event, verdict and revoke files) is unclear, not absent: the verdict and the door end as `unverified`, a failed check still rejects, and the reason names the file and what a person can do with it. Use one new or present reason that says it truly. A run folder with no record is an unfinished run and stays absent. An unclear file of another feature or another commit counts only when bee cannot tell that it belongs elsewhere. FAULT 4: the door reads the mode from each config layer (project, local, global); a layer that is there and unclear refuses like .bee/config.json does. An absent layer changes nothing. FAULT 5: a Cargo.toml that surely does not parse is unclear; use a parser that the crate already has, add no dependency; when there is none, say so, leave it, and it stays a known limit. QUESTION 1 of the checker, answer no: a right build is not refused because its check runs a script through a link, a linked Makefile, a script behind a linked folder, or a script with a byte that is no UTF-8. The scan of a script gives cost and signs and is no duty: follow a link inside the tree of the same commit, read other bytes with a lossy text, and call it unclear only when git cannot give the object. Look at what the scan decides for a command that goes outward or is dangerous: that must not get weaker. QUESTION 2, answer: the rule stays. QUESTION 3: an unclear part of main still blocks each branch; the text names the way out, that a person repairs the part on main itself. Left alone, only listed: core.preferSymlinkRefs with packed refs, a deleted store file, the time of affected. Tests: one for each fault and for question 1, red before; the tests of snav-23 that held the ended rule change with the reason named; no other expectation softer. STORAGE: at most 1,000,000,000 bytes of test data for the whole feature, all rounds, with /tmp, /dev/shm and TMPDIR; it is over it, so make no scratch project, no copy of a sample or of the program, no run-matrix; only contract tests whose folders vanish; report what is left in bytes. Scratch only in one new folder of /tmp, small. No `bee test`, no `bee verify affected` on this repository, no full suite, no matrix. Then one run each of the test files that you changed, repository_text_rules, clippy with -D warnings, release build; repeat only what failed. What did not run is missing, not passed. Another cell changes other files of this worktree at the same time: stay in your files, commit path-scoped, and when the build breaks in a file of the other cell, wait a minute and build again. Do not touch: whether a token names the new check command (open with the owner, do not infer an answer), old decision or verdict rows, hooks, guards, UAT, gates, config, scripts/release-blocks.txt, q-52, the worktree of v3.4. No code comment. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Write no comment in code. Never delete a folder tree in a script or a shell command; leave scratch files in place. Do not touch the worktree of auto-feature-map. Where the contract and the code cannot agree, stop and report; do not choose a weaker rule.",
  "must_haves": {
   "why": "A rule of the leader lets an old branch hide main, and a broken file of the store hides a failure.",
   "out_of_scope": [
    "question B on tokens",
    "the odd record names at the cap",
    "a renamed default branch",
    "a new dependency",
    "a change of a mode, config or right"
   ],
   "truths": [
    "No default branch is left out unless origin says which one is the default",
    "A file of the store or of a config layer that is there and unclear gives no verified verdict and no merge in enforce",
    "A right build is not refused for a linked script or a script with a byte that is no text"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/verdict/*",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract code-nav-v35"
   ],
   "prohibitions": [
    "No duty of main is lost",
    "No failure becomes a pass",
    "No code comment"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test trust_round_contract",
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": true
  },
  "regen_obligation_ack": "wave-barrier"
 },
 {
  "id": "snav-25",
  "feature": "swelsp-navigation",
  "title": "Close the rests of the fourth trust round and an unreadable Cargo.toml",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "snav-24"
  ],
  "decisions": [
   "9ecd3b2f-acdb-42a2-b23a-46555bcc5054",
   "c587d602-3ba4-4225-a3c9-59d9b899d33e"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/verdict/*",
   "packages/bee-rs/crates/bee/src/verbs/verify/*",
   "packages/bee-rs/crates/bee/src/verbs/worktree/*",
   "packages/bee-rs/crates/bee/src/verbs/cells/*",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "packages/bee-rs/crates/bee/tests/trust_round_contract.rs",
   "packages/bee-rs/crates/bee/tests/verdict_acceptance_contract.rs",
   "packages/bee-rs/crates/bee/tests/verify_contract.rs",
   "packages/bee-rs/crates/bee/tests/verify_plan_contract.rs",
   "packages/bee-rs/crates/bee/tests/feature_map_contract.rs",
   "packages/bee-rs/crates/bee/tests/feature_map_contract/*",
   "packages/bee-rs/crates/bee/tests/repository_text_rules.rs",
   "docs/config-reference.md",
   "docs/history/harness-v32/CONTEXT.md",
   "docs/knowledge/areas/verify-pipeline/*",
   "docs/knowledge/areas/workflow-state/*",
   "expertise/*",
   ".bee/expertise/*"
  ],
  "read_first": [
   "docs/history/swelsp-navigation/CONTEXT.md",
   "docs/history/swelsp-navigation/survey.md",
   "docs/history/swelsp-navigation/evidence/verification.md",
   "packages/bee-rs/crates/bee/src/verbs/verdict/unclear.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/tree.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/packages.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/cost.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/record.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs",
   "packages/bee-rs/crates/bee/tests/trust_round_contract.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "The newest section of evidence/verification.md, the fourth trust round on 52c912a6e, accepts snav-18, 20, 21, 22 and 23 and rejects snav-24 for two faults; it says how to repeat them. The report of the checker is /srv/ai-workspaces/goglbe/beehive/.bee/mailbox/job-1798337927541-641798-1/report-1.md. Repair, test red first. FAULT 1: a byte order mark makes a store file clear for verdict/unclear.rs and unreadable for its real reader (read_review_sessions, wider_records and the others), so a failed check or an open P1 is hidden. One function reads a store file for both, so that what unclear.rs calls clear is what the readers see; go through each store file that unclear.rs names. With the mark the file is read. FAULT 2: a right build is refused when its check runs through a linked folder (`make -C scripts run`, an optional file that a script sources, `python3 -c`, a link to the top of the repository): `followed` in verify/mod.rs reports each name that the scan only tries. A name that the scan tries and does not find is absent, also behind a link. QUESTION 2 of the checker, answer no: a script link that leaves the commit (outside the repository, or to a file that git ignores) is like the same path without a link: it is not scanned and refuses no right build. Only an object that git should give and cannot is unclear. An outward command that the scan can see stays refused; repair small fault 5 with it (a link target with `..` behind a linked folder), and follow a chain as long as the system does (small fault 6). FAULT 3, ordered by the Waggledance leader for the owner: a Cargo.toml that bee cannot read reliably loses the dependency, and a broken build was `verified` and merged. Rule: when bee cannot read the package name, the workspace members or the dependencies of a Cargo.toml reliably, that file is unclear, thus `commit_unreadable`, `unverified` and no merge in enforce. Bee does not have to read a broken file, only not to call it `no dependency`. No new dependency of the crate: make the reader in packages.rs strict in what it understands (section headers, dotted and quoted keys, inline tables over more lines, arrays, the string forms, comments, workspace = true, target sections, a renamed package) and unclear for a line in these parts that it does not understand or that is not closed. Prove that valid files are not refused: read each Cargo.toml in this repository and in the cargo registry of this machine that is there to read (read only, no copy, one test or one run of a few seconds, count and name the refused ones), and a table of forms from the TOML text. The base, the trusted base and the candidate, as for each other file. A manifest that no duty needs refuses no right build only when bee is sure of that. CASE 6: after a person repaired the unclear part on main, a plan that was locked before stays `unverified`; the text names the step: make a new plan with a new request id. Correct small faults 3 and 4 in the texts too: name the real base, and say that a rename needs the remote-tracking name gone too. QUESTION 1, answer: the rule stays, affected and full do not judge the store; say it in the docs. Small fault 7 stays listed. Tests: one for each fault and for each form above, red before; the test or docs that called fault 5 of round 3 a known limit change; no expectation softer. STORAGE: at most 1,000,000,000 bytes of test data for the whole feature, all rounds, with /tmp, /dev/shm and TMPDIR; it is over it, so make no scratch project, no copy of a sample, of the program or of an environment, no run-matrix; only contract tests whose folders vanish; report what is left in bytes. Scratch only in one new folder of /tmp, small. No `bee test`, no `bee verify affected` on this repository, no full suite, no matrix. Then one run each of the test files that you changed, repository_text_rules, clippy with -D warnings, release build; repeat only what failed. What did not run is missing, not passed. Another cell changes other files of this worktree at the same time: stay in your files, commit path-scoped, and when the build breaks in a file of the other cell, wait a minute and build again. Do not touch: whether a token names the new check command (open with the owner, do not infer an answer), old decision or verdict rows, hooks, guards, UAT, gates, config, scripts/release-blocks.txt, q-52, the worktree of v3.4. No code comment. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Write no comment in code. Never delete a folder tree in a script or a shell command; leave scratch files in place. Do not touch the worktree of auto-feature-map. Where the contract and the code cannot agree, stop and report; do not choose a weaker rule.",
  "must_haves": {
   "why": "A mark at the start of a store file and a broken Cargo.toml still hide a duty, and a linked folder refuses a right build.",
   "out_of_scope": [
    "question B on tokens",
    "the odd record names at the cap",
    "a renamed default branch",
    "a new dependency",
    "a change of a mode, config or right"
   ],
   "truths": [
    "What bee calls a clear store file is what its readers see",
    "A Cargo.toml that bee cannot read reliably gives unverified and no merge in enforce, and a valid one is not refused",
    "A right build is not refused for a name that a scan only tries, nor for a link that leaves the commit"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/verdict/*",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract code-nav-v35"
   ],
   "prohibitions": [
    "No duty of main is lost",
    "No failure becomes a pass",
    "No code comment"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test trust_round_contract",
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": true
  },
  "regen_obligation_ack": "wave-barrier"
 },
 {
  "id": "snav-26",
  "feature": "swelsp-navigation",
  "title": "Lose no dependency of a Cargo.toml in silence",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "snav-25"
  ],
  "decisions": [
   "9ecd3b2f-acdb-42a2-b23a-46555bcc5054",
   "c587d602-3ba4-4225-a3c9-59d9b899d33e"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/verdict/*",
   "packages/bee-rs/crates/bee/src/verbs/verify/*",
   "packages/bee-rs/crates/bee/src/verbs/worktree/*",
   "packages/bee-rs/crates/bee/src/verbs/uat.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/*",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "packages/bee-rs/crates/bee/tests/trust_round_contract.rs",
   "packages/bee-rs/crates/bee/tests/verdict_acceptance_contract.rs",
   "packages/bee-rs/crates/bee/tests/verify_contract.rs",
   "packages/bee-rs/crates/bee/tests/verify_plan_contract.rs",
   "packages/bee-rs/crates/bee/tests/feature_map_contract.rs",
   "packages/bee-rs/crates/bee/tests/feature_map_contract/*",
   "packages/bee-rs/crates/bee/tests/repository_text_rules.rs",
   "docs/config-reference.md",
   "docs/history/harness-v32/CONTEXT.md",
   "docs/knowledge/areas/verify-pipeline/*",
   "docs/knowledge/areas/workflow-state/*",
   "expertise/*",
   ".bee/expertise/*"
  ],
  "read_first": [
   "docs/history/swelsp-navigation/CONTEXT.md",
   "docs/history/swelsp-navigation/survey.md",
   "docs/history/swelsp-navigation/evidence/verification.md",
   "packages/bee-rs/crates/bee/src/verbs/verify/packages.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/toml.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/tree.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/unclear.rs",
   "packages/bee-rs/crates/bee/src/verbs/uat.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/rigor_floor.rs",
   "packages/bee-rs/crates/bee/tests/trust_round_contract.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "The newest section of evidence/verification.md, the fifth trust round on 6de5e17e5, accepts snav-18, 20, 21, 22, 23 and 24 and rejects snav-25 for two faults in verify/packages.rs; it says how to repeat them. The report of the checker is /srv/ai-workspaces/goglbe/beehive/.bee/mailbox/job-1798340124396-848214-1/report-1.md. Rule of the owner: when bee cannot read the dependencies of a Cargo.toml reliably, the result is `unverified` and enforce refuses the merge; no duty is lost in silence. Repair, test red first. FAULT 1: a Cargo.toml with no package and no workspace (empty, only a comment, only features), one with a workspace and dependency tables but no package, and one with a lone CR as line end are unclear, never `no dependency`; the unit test that expects the empty text to be read changes. FAULT 2: each dependency that the file names ends in one of three states, with one function that gives it and no fourth, silent one: RESOLVED to a package folder of the commit; OUTSIDE the commit for sure (registry or git source, a path outside the repository, a folder with no tracked file such as an ignored or generated one or a submodule), which is no duty and refuses no right build; else UNCLEAR. (a) `a.workspace = true`: the workspace root is the folder that `package.workspace` names, else the nearest parent folder with a workspace table, also above the bee project when the git repository holds it (read it from the same commit). An entry with a path resolves, an entry without a path is outside, no root or no entry is unclear. Follow the `exclude` rule of Cargo only when it is simple, else unclear. (b) A `path` goes through links in the commit as snav-25 does for scripts. A path to a folder with tracked files and no package that bee reads is unclear. (c) `[patch.*]` and `[replace]` with a path: each package of that workspace needs the patched folder. This plans a check too much at times and loses none, also when the crate comes in through a registry crate. (d) package.json, the same loss: optionalDependencies count, and a `file:`, `link:` or `portal:` source is a path with the same three states; a workspace name stays as it is. A manifest at the trusted base, a caller base and the candidate, as before. Outside this cell, named in the docs as not read: .cargo/config.toml, a source file of another folder that a target, a build script or an include names. WAY OUT, answer yes to the question of the checker: the text for an unclear Cargo.toml also says that a file which must stay broken, such as a template or a fixture, needs another name on the default branch, for example `Cargo.toml.in`. SMALL FAULTS of the same section: 1, a `..` in a command behind a linked folder resolves as the system does, so an outward command there is seen and refused; 2 and 3, uat.rs and cells/rigor_floor.rs read the workflow record with the one reader of snav-25: a mark is read, a record they cannot read is no approval and no free pass. Prove that valid files are not refused: the ignored unit test over the manifests of this repository and of the cargo registry, extended to `build` where that is simple, one run, count and name the refused ones; and one usual workspace (members with a glob, shared dependencies with and without a path, a renamed crate, a registry patch by git) whose right build is verified. Tests: one for each fault and row of the two tables of the page, red before; no expectation softer. STORAGE: at most 1,000,000,000 bytes of test data for the whole feature, all rounds, with /tmp, /dev/shm and TMPDIR; it is over it, so make no scratch project, no copy of a sample, of the program or of an environment, no run-matrix; only contract tests whose folders vanish; report what is left in bytes. Scratch only in one new folder of /tmp, small. No `bee test`, no `bee verify affected` on this repository, no full suite, no matrix. Then one run each of the test files that you changed, repository_text_rules, clippy with -D warnings, release build; repeat only what failed. What did not run is missing, not passed. Another cell changes other files of this worktree at the same time: stay in your files, commit path-scoped, and when the build breaks in a file of the other cell, wait a minute and build again. Do not touch: whether a token names the new check command (open with the owner, do not infer an answer), old decision or verdict rows, hooks, guards, UAT, gates, config, scripts/release-blocks.txt, q-52, the worktree of v3.4. No code comment. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Write no comment in code. Never delete a folder tree in a script or a shell command; leave scratch files in place. Do not touch the worktree of auto-feature-map. Where the contract and the code cannot agree, stop and report; do not choose a weaker rule.",
  "must_haves": {
   "why": "A Cargo.toml with no package header, or a valid one with a patch or a workspace in another place, still loses a dependency, and a broken build is verified and merged.",
   "out_of_scope": [
    "question B on tokens",
    "the odd record names at the cap",
    "a renamed default branch",
    "a new dependency",
    "a change of a mode, config or right",
    ".cargo/config.toml"
   ],
   "truths": [
    "Each dependency that a manifest names is resolved, outside the commit for sure, or unclear",
    "An unclear one gives unverified and no merge in enforce, and a valid project is not refused",
    "The text names another file name as the way out for a file that must stay broken"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/verdict/*",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract code-nav-v35"
   ],
   "prohibitions": [
    "No duty of main is lost",
    "No failure becomes a pass",
    "No code comment"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test trust_round_contract",
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": true
  },
  "regen_obligation_ack": "wave-barrier"
 },
 {
  "feature": "swelsp-navigation",
  "lane": "high-risk",
  "decisions": [
   "c587d602-3ba4-4225-a3c9-59d9b899d33e"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "id": "snav-27",
  "title": "Cover the changed files of the feature map with checks that reach them, and name the rest",
  "role": "docs",
  "status": "open",
  "deps": [],
  "files": [
   ".bee/verify/verify-app/features/*",
   ".bee/verify/verify-app/SKILL.md"
  ],
  "read_first": [
   "docs/history/auto-feature-map/PRD.md",
   ".bee/verify/verify-app/features/verify.md",
   ".bee/verify/verify-app/features/worktree-and-close.md",
   ".bee/verify/verify-app/features/storage.md",
   ".bee/verify/verify-app/features/onboard.md",
   ".bee/verify/verify-app/features/code-navigation.md",
   ".bee/tmp/nav-plan/unmapped49.txt"
  ],
  "action": "The run of `bee verify affected` on de0e7934853825c0ad0bb2d3e160695f34b7dfa5 left 49 open gaps `unmapped <file>`: a changed code file that no behavior of the feature map covers. The list is .bee/tmp/nav-plan/unmapped49.txt. The owner ordered (run-08751ec8e0fa08e7) to close them before the release, truthfully. The freeze is lifted for the map pages only.\nRULE. Put a file into the `paths` of a behavior (and of the page) only when a check of that behavior really exercises the CHANGE of that file: the check runs the changed lines, or reads the changed data, and would turn red when the change is broken. For each file look at `git diff main...HEAD -- <file>` and find the test function or the journey step that proves it: name the test and the line of the file that it reaches. Search in packages/bee-rs/crates/bee/tests/, in the unit tests inside src, in .bee/verify/core and in .bee/config.json (test_impact). `lint` (clippy) alone proves nothing: it is no such check. A check that only compares hashes proves the bytes, not the behavior: say that in `observe` and use it only for a file whose whole meaning is its bytes (a rendered copy, a pinned list).\nYou may: add a path to a behavior and page that fit; add to a behavior a check or an `expect` text that runs an EXISTING test; add a bee-map behavior to a page when a real user-visible behavior has existing tests and no home. Each new `contains` text must be the exact line that the test program prints now.\nYou may not: write or change a test, product code, .bee/config.json, a baseline, a guard, scripts/release-blocks.txt or q-52; remove or weaken a path, a check, an expect, a risk, a criterion or a behavior; use a wide glob to catch files (name each file); map a file to a check that does not reach it only to close the gap. A file with no such check STAYS A NAMED GAP: put it in the table with what is missing. A gap that is named is a good result; a false mapping is a failure of this cell.\nSTEPS.\n1. Worktree /srv/ai-workspaces/goglbe/beehive/.claude/worktrees/swelsp-navigation, HEAD de0e79348, clean tree (an untracked, ignored .bee/config.local.json of the owner may be there; leave it). Read docs of the map format in docs/ (search bee-map) and two present pages as the pattern.\n2. Fill the table file .bee/tmp/nav-plan/map49.md (not in Git): file | the change in one line | behavior and check | test name and file:line | what turns red when the change breaks | or GAP and what is missing. All 49 rows.\n3. Edit only pages in .bee/verify/verify-app/features/ . Keep the prose of a page true: name a new sub-behavior in the text when you add one.\n4. Check: `bee verify impact --base main --json` with the program /mnt/data/omarchy/ai-cache/cargo-target/srv__ai-workspaces__goglbe__beehive/wt-b56ea48e/bee ; it plans and runs nothing. The open gaps are only your named gaps, there is no `map_weakened`, no `stale_path`, no `page_invalid`. Compare with the list of before.\n5. Run each check that you added or whose `expect` you changed one time, in the foreground, and see each text in its output. Then the verify command of this cell, one time.\n6. One commit, path-scoped, on wt/swelsp-navigation, trailer `cell: snav-27` and the line `Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>`. If a generated index must change with a page, take it in. No push, no merge.\nNot allowed too: `bee test`, `bee verify affected` or full, the full suite, N, L, H or P cases, any agent (`claude`, `codex`) directly or through a script.\nTHE PROGRAM above has the SHA-256 181bfdc2fe1f982e1c2fae7ccfeaa8b8b5daa526876d30fa36d688af531739a7. Give it before and after; never set CARGO_TARGET_DIR. If it changes, stop and say so first.\nSTORAGE: about 980,000,000 of 1,000,000,000 bytes are used, /tmp included, and the line is 990,000,000. Make no scratch project, no copy and no log folder; run tests one program after another; do not start a run-core journey (it writes up to 130 MB): for a check that needs one, say that it is not run. Report the bytes in /tmp before and after. Remove nothing.\nDo not end your turn before the report is written. Report short: the commit, `git show --stat`, the number of files that are mapped and the named gaps with the reason, checks added with their result, both hashes, /tmp.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_ratchet --test test_impact_map --test repository_text_rules",
  "must_haves": {
   "why": "A changed file that no check covers can break after the release and nobody sees it; a false mapping hides that.",
   "out_of_scope": [
    "new tests",
    "product code",
    "the config and the baselines"
   ],
   "truths": [
    "Each of the 49 files is covered by a behavior whose check reaches its change, or stays an open gap with a reason",
    "bee verify impact --base main shows no map_weakened and no gap that the table does not name"
   ],
   "artifacts": [
    {
     "path": ".bee/verify/verify-app/features/verify.md",
     "substantive": "the verdict files stand in the paths of the behavior whose tests reach them"
    }
   ],
   "key_links": [],
   "prohibitions": [
    "No path, check, expect or behavior is removed or made weaker",
    "No file is mapped to a check that does not reach it"
   ]
  },
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": false
  }
 },
 {
  "feature": "swelsp-navigation",
  "lane": "high-risk",
  "decisions": [
   "c587d602-3ba4-4225-a3c9-59d9b899d33e"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "id": "snav-28",
  "title": "Let a worker prove a cell whose own verify command is a control drive, and make the hint to reuse an ID work on a claimed cell",
  "role": "code",
  "status": "open",
  "deps": [
   "snav-27"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/drivers/verify_brief.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/handlers_write.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/mod.rs",
   "packages/bee-rs/crates/bee/tests/verify_cap_contract.rs",
   "packages/bee-rs/crates/bee/tests/feature_map_contract/cell_flow.rs"
  ],
  "read_first": [
   "packages/bee-rs/crates/bee/src/verbs/drivers/verify_brief.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/handlers_write.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/mod.rs",
   "packages/bee-rs/crates/bee/tests/verify_cap_contract.rs",
   "packages/bee-rs/crates/bee/tests/feature_map_contract/cell_flow.rs"
  ],
  "action": "Two small repairs before the joint release, ordered in run-08751ec8e0fa08e7. Four live rows failed on de0e79348; these are the two product causes. Smallest change, red test first, no comment in code.\nA (P01, P05). The worker prompt says that a `control-* drive` \"waits for the tester before the merge\" (CHEAP_PROOF, src/verbs/drivers/verify_brief.rs:9, also in the form for a project without map data). The cap takes only the approved verify command of the cell as proof (src/verbs/cells/handlers_close.rs, \"does not match approved cell verify command\"). When that approved command IS a control drive, a worker that obeys the prompt can never close its cell. Repair the TEXT, not the cap: when the verify command of the cell is itself a `control-* drive`, the prompt says that this one command is the approved proof of the cell and the worker runs it here; every other drive, install, clone, stack or worker still waits for the tester. When it is not a control drive, the text stays byte for byte as it is now. The cap, its refusal and all its rules do not change: a cell must not cap as proven while its drive has not run. Traces: .bee/tmp/nav/kept/live-leader-v33-de0e79348/P01-de0e and P05-de0e.\nB (H48). `cells add` and `dispatch prepare` give the hint `bee cells update --id <cell> --stdin, with {...}` (reuse_of in src/verbs/verify/lifecycle/mod.rs). `cells update` refuses a claimed cell (src/verbs/cells/handlers_write.rs, \"only open or blocked cells are updatable\"), and prepare prints the same command again for the claimed cell. Repair: a hint that bee prints can be followed as it is printed. For a claimed cell it names the whole way: `bee cells unclaim --id <cell>`, then the update, then prepare and claim again, before a worker starts. The refusal of `cells update` on a claimed cell also names `bee cells unclaim --id <cell>` as its FIX, for the case that no worker works on it. The refusal itself stays: a claimed cell is not updated. For an open cell the hint stays as it is. Trace: .bee/tmp/nav/kept/live-leader-v34-de0e79348/h47-de0e/round2.jsonl lines 60 to 72.\nTESTS, red first, in the present test files: (1) a cell with a control drive as verify: the prompt names it as the proof to run and still leaves other drives to the tester; the cap without the run of that command stays refused; the cap with it passes. (2) a cell with a usual verify: the text is as before. (3) a claimed cell with a new ID on a page with a present behavior: run the printed way exactly as printed, and the cell then has the present ID and the entry point; update on the claimed cell stays refused and names the way.\nCheck that the skills, prompts and docs do not say the opposite (search `control-* drive`, `cells update`); change a text only where it is now false, and report it before you touch a file outside the list of this cell. If the page of the feature map names one of these behaviors, its check already runs both test files; do not change the pages.\nRUN one time each at the end: `bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings`, and with cargo test --release the programs verify_cap_contract, feature_map_contract, repository_text_rules, knowledge_ratchet. Show the red run of the new tests before the repair.\nNot allowed: other known findings, a changed criterion, a weaker cap, a new flag or verb, the config, a baseline, a guard, release-blocks.txt, q-52; `bee test`, `bee verify affected` or full, the full suite, N, L, H or P cases; any agent, directly or through a script; push or merge.\nThe old program /mnt/data/omarchy/ai-cache/cargo-target/srv__ai-workspaces__goglbe__beehive/wt-b56ea48e/bee must not be written by you: never set CARGO_TARGET_DIR. Give its SHA-256 before and after (181bfdc2fe1f982e1c2fae7ccfeaa8b8b5daa526876d30fa36d688af531739a7).\nSTORAGE: about 980,000,000 of 990,000,000 bytes are in use, /tmp included. No scratch project, no copy, no log folder; run one test program after another. Report the bytes in /tmp before and after. Remove nothing.\nOne commit, path-scoped, on wt/swelsp-navigation, trailer `cell: snav-28` and the line `Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>`. Do not end your turn before the report is written. Report short: commit, `git show --stat`, the red and the green runs with counts, the new texts word for word, hash, /tmp.",
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verify_cap_contract --test feature_map_contract",
  "must_haves": {
   "why": "A right fix stays blocked, and an agent that follows a hint of bee is refused by bee.",
   "out_of_scope": [
    "the cap rules",
    "the judge record fields",
    "the worker guard",
    "other known findings"
   ],
   "truths": [
    "A worker can close a cell whose approved verify command is a control drive by running that command, and only then",
    "The hint to reuse a present ID can be followed exactly as it is printed, also on a claimed cell"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/drivers/verify_brief.rs",
     "substantive": "the prompt names the approved drive as the proof of the cell"
    },
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/mod.rs",
     "substantive": "the hint fits the status of the cell"
    }
   ],
   "key_links": [],
   "prohibitions": [
    "No cell caps as proven while its approved command has not run",
    "No claimed cell is updated in place"
   ]
  },
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": true
  }
 }
]
```
