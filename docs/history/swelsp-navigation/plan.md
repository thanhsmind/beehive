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

- D1: see CONTEXT.md. Cells: snav-1, snav-5
- D2: see CONTEXT.md. Cells: snav-1
- D3: see CONTEXT.md. Cells: snav-1, snav-5
- D4: see CONTEXT.md. Cells: snav-1, snav-3, snav-5
- D5: see CONTEXT.md. Cells: snav-2
- D6: see CONTEXT.md. Cells: snav-2
- D7: see CONTEXT.md. Cells: snav-1, snav-2
- D8: see CONTEXT.md. Cells: snav-1
- D9: see CONTEXT.md. Cells: snav-2, snav-3
- D10: see CONTEXT.md. Cells: snav-2, snav-5
- D11: see CONTEXT.md. Slice 2, after v3.4 reports its commit.
- D12: see CONTEXT.md. Cells: snav-4, snav-6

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

snav-1 and snav-4 together. Then snav-2. Then snav-3 and snav-5 together. Then snav-6.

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
| A changed shell output | MEDIUM | snav-3 | N07 |

## Shape

Two slices. This one is the adapter, the hook and the texts. Slice 2 is the link to the feature map and the A/B runs, and starts when v3.4 reports its commit.

## Cells — current slice (preview)

| id | title | files | deps | you see | proof |
|---|---|---|---|---|---|
| snav-1 | Start and stop one SWELSP backend for a worktree and show the outline of a file with bee nav | packages/bee-rs/crates/bee/src/verbs/nav/mod.rs, packages/bee-rs/crates/bee/src/verbs/nav/config.rs, packages/bee-rs/crates/bee/src/verbs/nav/backend.rs | — | bee nav overview on a copy of a real TypeScript file of this repository gives the full names, kinds and line ranges through SWELSP, and no body | contract cases and matrix run |
| snav-2 | Give one definition, the uses of a symbol and names for search hits with bee nav | packages/bee-rs/crates/bee/src/verbs/nav/definition.rs, packages/bee-rs/crates/bee/src/verbs/nav/references.rs, packages/bee-rs/crates/bee/src/verbs/nav/annotate.rs | snav-1 | references on beltEnv in .pi/extensions/bee-guard/state.ts gives 17 uses by file and enclosing symbol, with import and call told apart | contract cases and matrix run |
| snav-3 | Name the symbol around each search hit for the agent without a change of the shell output | packages/bee-rs/crates/bee/src/hooks/nav_annotate.rs, packages/bee-rs/crates/bee/src/hooks/mod.rs, packages/bee-rs/crates/bee/src/devtools/hook_manifests.rs | snav-2 | With auto and a live backend, a Bash or Grep result with path:line: adds the innermost symbol and its range as context | contract cases and matrix run |
| snav-4 | Write the N01 to N11 matrix from the contract before the code is seen | .bee/tmp/nav/matrix/* | — | run-matrix prints one result line for each case N01 to N11 and a missing part is not_run, never pass | contract cases and matrix run |
| snav-5 | Tell each role when a code question fits bee nav and how an owner turns it on | docs/config-reference.md, docs/handbook/*, docs/knowledge/* | snav-2 | An owner who follows the handbook page gets a real answer from bee nav overview and can turn it off again | contract cases and matrix run |
| snav-6 | Verify the built bee nav against the matrix and the changed code | .bee/tmp/nav/matrix/*, .bee/tmp/nav/live/* | snav-1, snav-2, snav-3, snav-4, snav-5 | Each case N01 to N11 has pass, fail or not_run with evidence on the built program | contract cases and matrix run |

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
   "snav-5"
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
 }
]
```
