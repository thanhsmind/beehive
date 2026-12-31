---
artifact_contract: bee-plan/v2
mode: standard
---

# Plan: session names that show the task

## Summary

The session list shows what each leader and worker does now. A leader is `beehive · hat-once`. A worker is `hatonce-3 · test · Prove the silent cap · 53392-1`. bee renames a leader when it starts a feature, so a leader that waggledance opened gets the name too.

Mode: `standard` — 2 risk flags: public-contracts, covered-contract-change.
Why this is the least workflow that protects the work: a leader sends messages to the worker name, so a separate person proves that the full name arrives.
Playbook: skills/bee-planning/playbooks/feature/feature.md.

## Requirements (from CONTEXT.md)

- D1: a leader shows the project and the feature. Cells: tn-1, tn-2
- D2: a worker shows its cell, role and title, or its seat and feature. Cells: tn-1, tn-2
- D3: the task text is cut to 40 characters. Cells: tn-1, tn-2
- D4: a tail keeps the name unique, and steer_to is the full name. Cells: tn-1, tn-2
- D5: a rename never stops a command. Cells: tn-1, tn-2

## Load-bearing claims

A `read` row quotes the line at its anchor.

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | One function makes the worker name. | read | packages/bee-rs/crates/bee/src/herding/claude_session.rs:108 | format!("bee-{label}-{}", tail.trim_start_matches('-')) |
| 2 | The parser cuts a name at the separator. | read | packages/bee-rs/crates/bee/src/herding/claude_session.rs:155 | let parts: Vec<&str> = line.split('·').map(str::trim).collect(); |
| 3 | The other Paseo runs build their own title. | read | packages/bee-rs/crates/bee/src/herding/paseo.rs:219 | Some(c) => format!("{c} {agent}"), |
| 4 | A bee leader is opened with the request id as its title. | read | packages/bee-rs/crates/bee/src/verbs/lead_group.rs:212 | let argv = paseo::run_argv(&spec, corr, &ctx.root.to_string_lossy(), &env, &leader_prompt(corr, task), "leader", None, None); |
| 5 | The run already reads the cell record for the feature. | read | packages/bee-rs/crates/bee/src/herding/run.rs:2563 | cell.get("feature").and_then(Value::as_str).and_then(clean) |
| 6 | A rename keeps the labels that waggledance uses to find a leader. | ran | paseo agent update "$PASEO_AGENT_ID" --name "beehive · đổi tên leader/worker" | waggledance.role=leader,waggledance.project=beehive,waggledance.run=run-85d8ac4f3506a3e5 |

## Discovery

A search of the test folder finds no check of a name, so tn-2 proves the result with the real program and stubs. Skipped steps of the playbook: architect skipped, because one pure function already owns the name; tutorial skipped, because no outside code calls it.

## Approach

One name family in `claude_session.rs`, used by each caller. Rejected: a change in waggledance, because the rename at feature start covers its leaders. Rejected: a hook that renames at each prompt, because it calls Paseo at each turn.

Waves: tn-1, then tn-3, then tn-2, in series. The pages describe the code, and the tester checks the full candidate.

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
   "reason": "tn-1 changes the Rust code."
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
   "reason": "tn-2 proves the names with the real program."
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
   "classification": "not-applicable",
   "role": "hat-facts-gaps",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "hat-risks",
   "classification": "not-applicable",
   "role": "hat-risks",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "hat-value",
   "classification": "not-applicable",
   "role": "hat-value",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "hat-alternatives",
   "classification": "not-applicable",
   "role": "hat-alternatives",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "hat-user-impact",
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
   "stage": "consolidation",
   "classification": "required",
   "role": "writer",
   "reason": "tn-3 updates the knowledge pages."
  }
 ]
}
```

## Risk map

| Component | Risk | Reason | Lands in | Proof needed |
|---|---|---|---|---|
| steer_to | LOW | The parser must keep all text after the second separator | tn-1 | tn-2 compares steer_to with the full name |
| feature start | LOW | A slow Paseo could delay the start, so the call has a limit of 5 seconds | tn-1 | tn-2 uses a stub that sleeps |

## Shape

One slice: the code, its proof and its pages.

## Cells — current slice (preview)

```json
[
 {
  "feature": "task-names",
  "lane": "standard",
  "status": "open",
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "id": "tn-1",
  "title": "Name each leader and worker session after its task",
  "role": "code",
  "deps": [],
  "decisions": [
   "D1",
   "D2",
   "D3",
   "D4",
   "D5",
   "d9c35ca5-da7a-4afd-846b-2846d62c49e8"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/herding/claude_session.rs",
   "packages/bee-rs/crates/bee/src/herding/paseo.rs",
   "packages/bee-rs/crates/bee/src/herding/run.rs",
   "packages/bee-rs/crates/bee/src/verbs/lead_group.rs",
   "packages/bee-rs/crates/bee/src/verbs/feature_group.rs",
   "packages/bee-rs/crates/bee/src/verbs/state_group/policy.rs"
  ],
  "read_first": [
   "docs/history/task-names/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/herding/claude_session.rs",
   "packages/bee-rs/crates/bee/src/herding/paseo.rs",
   "packages/bee-rs/crates/bee/src/herding/run.rs"
  ],
  "behavior_change": true,
  "action": "Build one pure name function family in herding/claude_session.rs and use it at every place that names a session. (1) session_name (claude_session.rs) today returns `bee-<cell|seat|run>-<job tail>`. Per D2 to D4 it returns `<cell id> · <role> · <cell title> · <tail>` with a cell, and `<seat, else role, else run> · <feature> · <tail>` with no cell. A part that is unknown is left out with its separator. The title is cut to 40 characters (characters, not bytes; the last one is `…` when it is cut). Collapse line breaks, control characters and repeated spaces to one space, and never start a name with `-`. The tail is the last two `-` groups of the job id, for example `53392-1`; a job id of another shape uses its last 12 safe characters as today. (2) run.rs: both callers (near 3880 and 4136) pass the role, the feature and the title. The role is the --role flag, else the `role` of the cell record; the title and the role come from `.bee/cells/<id>.json` of the main root, the same read that resolve_job_feature does. A missing or bad record gives a shorter name and no failure. Give the other Paseo runs (no claude_session) the same name, so that every `--title` that run.rs sends uses it; keep the bee_job, bee_agent and bee_cell labels. (3) parse_backgrounded (claude_session.rs:155) splits on each `·` and keeps part three, so it cuts the new names. Make the name everything after the second separator. steer_to must equal the full name on both routes; read how the Paseo route finds the name (run.rs near 3944, claude_session.rs near 268) and keep it right. named_agent_in_ls compares the title with the listed name: keep that match right. (4) lead_group.rs open_leader: the title becomes `<project> · <first line of the task, cut to 40>` in place of `leader <corr>`; the project is the folder name of the main root. (5) Leader rename per D1 and D5: a helper that takes the main root and the feature, runs `paseo agent update <PASEO_AGENT_ID> --name \"<project> · <feature>\"` through the existing Paseo client with a time limit of 5 seconds, and drops every error with no output on stdout. It does nothing when PASEO_AGENT_ID is empty or when BEE_HERDING_WORKER marks a worker. Call it after a successful `bee feature start` (feature_group.rs) and a successful `bee state start-feature` (policy.rs, default and lane). Add no test file: this repository dropped its unit tests. Update a check that exists only when the change forces it. MACHINE POLICY: remove only single files by explicit path, never a folder. Work only in the worktree. No push, no merge. No code comment. One commit on wt/task-names with the body line `cell: tn-1`.",
  "must_haves": {
   "why": "The Paseo list shows only `beehive leader` and job numbers, so the owner cannot tell which session does which task.",
   "out_of_scope": [
    "a change in waggledance",
    "a rename when a feature closes",
    "tmux and herdr pane labels",
    "a merge, a push or a release"
   ],
   "truths": [
    "A worker with a cell is named `<cell id> · <role> · <title> · <tail>`",
    "A worker with no cell is named `<seat or role> · <feature> · <tail>`",
    "steer_to is the full name and is never cut at a `·`",
    "Two runs of one cell have two names",
    "bee feature start and bee state start-feature rename the Paseo session of a leader",
    "A start still succeeds with the same output when Paseo is missing, fails or hangs",
    "A worker never renames its own session or its leader"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/herding/claude_session.rs",
     "substantive": "the name functions, no stub"
    }
   ],
   "key_links": [
    "every --title and --name that bee sends for a session comes from the one name family"
   ],
   "prohibitions": [
    "No label changes",
    "No new config key or flag"
   ],
   "open_choices": [
    "The exact helper names"
   ]
  },
  "verify": "bash scripts/own-profile.sh cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -- -D warnings"
 },
 {
  "feature": "task-names",
  "lane": "standard",
  "status": "open",
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "id": "tn-2",
  "title": "Prove the names with the real program",
  "role": "test",
  "deps": [
   "tn-1",
   "tn-3"
  ],
  "decisions": [
   "D1",
   "D2",
   "D3",
   "D4",
   "D5",
   "d9c35ca5-da7a-4afd-846b-2846d62c49e8"
  ],
  "files": [
   "docs/history/task-names/reports/tn-2.md"
  ],
  "read_first": [
   "docs/history/task-names/CONTEXT.md",
   "docs/history/task-names/plan.md"
  ],
  "behavior_change": false,
  "action": "You did not write the code. Build the committed candidate of wt/task-names and prove the test matrix of plan.md in a throwaway repository. Put a small stub program in place of paseo and of claude that records its arguments and prints a normal reply; the config keys herding.claude_command and the Paseo command key point bee at it. Never call the real Paseo daemon and never start a real agent. Prove: the --name and --title of a run with a cell, with a seat, and with a role only; two runs of one cell; a cell title with Vietnamese text longer than 40 characters; steer_to in the job record equal to the full name; the rename call at feature start and state start-feature; no rename when BEE_HERDING_WORKER=1 or PASEO_AGENT_ID is empty; a stub that exits 1 and a stub that sleeps 30 seconds, where the start still succeeds and ends in time. Check that the changed knowledge pages state the names that you saw. Then run `bee test --affected --base main` one time in the worktree. Write the result with raw output in docs/history/task-names/reports/tn-2.md with a verdict PASS or FAIL, and list every blocking defect of the round together. Fix no product code and add no test file. MACHINE POLICY: remove only single files by explicit path, never a folder. Work only in the worktree. No push, no merge. No code comment. One commit with the body line `cell: tn-2`.",
  "must_haves": {
   "why": "A cut name sends a leader message to nobody.",
   "out_of_scope": [
    "product code",
    "the full test suite"
   ],
   "truths": [
    "Each row of the test matrix has raw output",
    "The affected checks are green on the candidate"
   ],
   "artifacts": [
    {
     "path": "docs/history/task-names/reports/tn-2.md",
     "substantive": "verdict with raw output for each row"
    }
   ],
   "key_links": [
    "The report names the commit that it tested"
   ],
   "prohibitions": [
    "No real Paseo or Claude call"
   ],
   "open_choices": []
  },
  "verify": "test -s docs/history/task-names/reports/tn-2.md"
 },
 {
  "feature": "task-names",
  "lane": "standard",
  "status": "open",
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "id": "tn-3",
  "title": "Write the new names into the knowledge pages",
  "role": "writer",
  "deps": [
   "tn-1"
  ],
  "decisions": [
   "D1",
   "D2",
   "D3",
   "D4",
   "D5",
   "d9c35ca5-da7a-4afd-846b-2846d62c49e8"
  ],
  "files": [
   "docs/knowledge/**",
   "docs/history/task-names/delivery.md"
  ],
  "read_first": [
   "docs/history/task-names/CONTEXT.md",
   "docs/history/task-names/plan.md",
   "docs/knowledge/areas/bee-herding/claude-session-transport.md",
   "docs/knowledge/areas/bee-herding/the-paseo-channel.md",
   "docs/knowledge/areas/bee-herding/own-project-supervisor.md"
  ],
  "behavior_change": false,
  "action": "Run `bee knowledge consolidate --feature task-names`. Correct the sentences that state the old names: claude-session-transport.md (the name line and the steer_to paragraph), the-paseo-channel.md (the --title line) and own-project-supervisor.md if it names the leader title. Add the leader rename at feature start and its limits (D1, D5). Search docs/knowledge for other statements of the old form. Write docs/history/task-names/delivery.md with one line for each changed page. Write in ASD-STE100 Simplified Technical English. MACHINE POLICY: remove only single files by explicit path, never a folder. Work only in the worktree. No push, no merge. No code comment. One commit with the body line `cell: tn-3`.",
  "must_haves": {
   "why": "A page with the old name sends the next reader to a session that does not exist.",
   "out_of_scope": [
    "code",
    "skills/"
   ],
   "truths": [
    "No live knowledge page states the old name form"
   ],
   "artifacts": [
    {
     "path": "docs/history/task-names/delivery.md",
     "substantive": "the delivery record"
    }
   ],
   "key_links": [
    "The delivery lands in the same merge as the code"
   ],
   "prohibitions": [
    "No copy of code in a page"
   ],
   "open_choices": []
  },
  "verify": ".bee/bin/bee knowledge check"
 }
]
```

## Test matrix

| Criterion | Case | Pass when |
|---|---|---|
| D2 | a run with a cell | Pass when the name is `<cell> · <role> · <title> · <tail>` |
| D2 | a run with a seat, and one with a role only | Pass when the name is `<seat or role> · <feature> · <tail>` |
| D3 | a Vietnamese title with more than 40 characters | Pass when the title part has at most 40 characters and is valid text |
| D4 | two runs of one cell | Pass when the names differ and steer_to equals the full name |
| D1 | `bee feature start` and `bee state start-feature` | Pass when the stub gets `agent update <id> --name <project> · <feature>` |
| D5 | a worker, no Paseo id, a stub that fails, a stub that sleeps | Pass when no rename or no failure shows and the start exits 0 |

## Open Questions

(none)

## Out of scope

A change in waggledance, a rename at close, pane labels, a merge, a push and a release.
