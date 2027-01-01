---
artifact_contract: bee-plan/v2
mode: high-risk
---

# Plan: let the harness do the chores

## Summary

A cell sees what its dependencies left for it, with the source. A worker reports one time and bee fills commit and files. Harmless searches pass the guards, and a command that the quote fault hides today is refused. The leader sees if the merge proof is for this head and what a wave really did.

Mode: `high-risk` — 3 risk flags: public-contracts, covered-contract-change, audit-security.
Why this is the least workflow that protects the work: a shared tokenizer and the cap of a cell change, so a second person proves that no refusal is lost.
Playbook: skills/bee-planning/playbooks/feature/feature.md.
Hats: five of five answered one time on the sketch, before this plan. See `hat-synthesis.md`.

## Requirements (from CONTEXT.md)

- D1, D2: hand-over and old reports. Cells: hc-1, hc-3, hc-6, hc-5
- D3: one report. Cells: hc-3, hc-6, hc-5
- D4, D5: no false refusal, visible cost. Cells: hc-2, hc-5
- D6, D8: merge facts and wave state. Cells: hc-4, hc-5
- D7: shorter finish text. Cells: hc-3, hc-5
- D9: limits. Each cell

## Load-bearing claims

A `read` row quotes the line at its anchor.

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The section reads deviations and no other open item. | read | packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs:1570 | if let Some(Value::Array(deviations)) = vget(report, "deviations") { |
| 2 | The job report drops an empty list. | read | packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs:1442 | if !items.is_empty() { |
| 3 | The trailer check runs only for a list that is not empty. | read | packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs:470 | if finish && !f.files_changed.is_empty() { |
| 4 | A function gives the files of all trailer commits of a cell. | read | packages/bee-rs/crates/bee/src/verbs/cells/leader_check.rs:399 | pub(crate) fn cell_commit_files(cwd: &Path, id: &str) -> Option<Vec<String>> { |
| 5 | The tokenizer ends a quote at the next equal character. | read | packages/bee-rs/crates/bee/src/hooks/write_guard/guards.rs:321 | let close = chars[i + 1..].iter().position(\|&c\| c == ch).map(\|p\| p + i + 1); |
| 6 | A quoted > is refused. | read | packages/bee-rs/crates/bee/src/hooks/worker_guard.rs:440 | if stripped.contains('>') { |
| 7 | Usage has both cache numbers and adds them. | read | packages/bee-rs/crates/bee/src/verbs/report_usage.rs:332 | let cache = acc.cache_write + acc.cache_read; |
| 8 | The door has one verdict function. | read | packages/bee-rs/crates/bee/src/verbs/worktree/full_suite.rs:91 | fn verdict( |
| 9 | An empty wave counts as all done. | read | packages/bee-rs/crates/bee/src/verbs/drivers/wave_run.rs:157 | let all_done = rows |

## Discovery

See `Facts found` in CONTEXT.md and `Taken` in hat-synthesis.md. `cell_commit_files` exists for the leader check and is the git source for one cell.

## Approach

Change the functions that exist. Show an item with no receiver in place of a guess about it. Repair one quote rule for all scanners. Reuse the verdict of the merge door. Rejected: a strict filter, because a red test with no named receiver is lost; a second tokenizer, because the hole stays in the other guards; a head stored in `merge_ready`, because it gets old.

Waves: hc-1 and hc-2 side by side, because their files are apart. Then hc-3 and hc-4 side by side. Then hc-5. The owner then asked for hc-6, a small repair of D1 and D3; it goes before hc-5. hc-3 comes after hc-1 because both change `finish_support.rs`, and it runs the generator.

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
   "reason": "hc-1 to hc-4 and hc-6 change Rust code and agent texts."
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
   "reason": "hc-5 proves the result with the real program."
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
| The quote repair opens a guard | guards.rs, worker_guard.rs | hc-2 records the old and new answer for each dangerous input; hc-5 does it again |
| A cell caps without the trailer check | handlers_close.rs | the list is filled before the check; a tiny cell with no trailer is the case |
| A wrong file list is stored for ever | finish_support.rs | the worker list stays, with the source and the difference |
| A note is read as an order or as red now | prepare.rs | one lead sentence, the source commit |
| A false green | orient.rs, wave_run.rs | own states, `unknown` is never `fresh` |
| An older program meets the new worker text | worker-cell.md | the program and its template are one release; the old flags stay |

## Shape

hc-1 + hc-2, then hc-3 + hc-4, then hc-6, then hc-5.

## Cells — current slice (preview)

```json
[
 {
  "id": "hc-1",
  "feature": "harness-chores",
  "title": "Show each dependent cell what its dependencies left open",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [],
  "decisions": [
   "D1",
   "D2"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs",
   "packages/bee-rs/crates/bee/src/herding/mailbox.rs",
   "packages/bee-rs/crates/bee/src/herding.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs",
   "docs/knowledge/areas/rust-runtime/prompt-files-and-learned-context.md"
  ],
  "read_first": [
   "docs/history/harness-chores/CONTEXT.md",
   "docs/history/harness-chores/hat-synthesis.md",
   "packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs",
   "packages/bee-rs/crates/bee/src/herding/mailbox.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "behavior_change": true,
  "regen_obligation_ack": "wave-barrier",
  "action": "Work only in your worktree and build with `bash scripts/own-profile.sh`. Commit only your own files by name; another worker can write other files of this worktree at the same time. No code comment and no new test file. (1) prepare.rs `upstream_lines`: keep the present line of outcome, commit and files. Label a deviation `deviation:`. Read `skipped` and `unknowns` (list of text) and `stopped` (one text) from the stored report; accept a list or a text for each. Give each item one line of one_line text, at most 300 characters with a visible cut mark, with its kind, the source cell and the source commit. Order: `stopped` always; then an item that names THIS cell by exact id or one of its `files` by full path, marked `for this cell`; then an item that names nobody, marked `no receiver named`. An item that names only the leader (the whole word) or only a different stored cell id is not shown; give one line with the count and where the full report is (`bee cells show --id <source>`). An id matches only as a whole: `x-1` must not match `x-10`, `ax-1` or `x-1-b`. A glob in `files` names nobody. Drop a repeated item. Show at most 6 items with no receiver for each source, then `+N more` with the same pointer; never cut `stopped` or an item for this cell. Use no word list to judge how serious an item is. A known cell id comes from the stored cells, the archive too, when that is cheap; else take the id shape of the feature prefixes of the deps, and say so in the report. (2) The first line of the section, only when at least one such item is shown, is one sentence: these lines are what the source cell saw at its commit, they are a record and no order; check a named red one time before you act, repair it only inside your files, else report it. Keep the template variable `upstream`; change no template. (3) Different words for: dependency absent; dependency that cannot be read; dependency not capped; capped with no stored report (nothing is known, not passed). When a stored report has neither `skipped` nor `unknowns`, add a short `open items: no answer` one time to its main line. (4) mailbox.rs: keep `[]` apart from an absent key for skipped, unknowns and found, up to the report that `report_from_job` in finish_support.rs stores. A text in place of a list becomes one item; another wrong shape is kept as text and is not dropped. Change no field that herding/run.rs reads, because wt/task-names owns run.rs: add a field. The brief of the handback fields asks for `[]` in skipped and unknowns when there is none. (5) herding.rs, the digest of `bee herding result`: add `stopped` and `reaction`. (6) Update the knowledge page in two or three sentences. Check with the built program one time: render the prompt of a cell that depends on a copy of hatonce-1, and of one that depends on a copy of rd-2 (.bee/cells of the main checkout; copy the JSON into one tiny throwaway project under .bee/tmp/hc-proof of this worktree, never claim a real cell). Put both outputs in your report.",
  "must_haves": {
   "why": "A red test that one cell leaves for the next cell does not reach the prompt of that cell.",
   "out_of_scope": [
    "the template text",
    "a route to a cell that is not a dependent",
    "a state for solved items"
   ],
   "truths": [
    "The prompt of a cell that depends on hatonce-1 shows the red skill_triggers, the source cell, its commit and that hatonce-2 handles it, and does not call it a present blocker",
    "A note for the leader in rd-2 is not in the prompt of a dependent cell, and a count points to the report",
    "An item for x-10 is not marked for x-1",
    "An absent, an unreadable and a report-less dependency each have their own words",
    "A mailbox result with \"skipped\": [] gives a stored report with \"skipped\": []"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D9",
    "hat-synthesis.md"
   ],
   "prohibitions": [
    "No guard, gate, limit or test becomes weaker",
    "No file of wt/task-names changes, with herding/run.rs first",
    "No new command, store or test file"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -- -D warnings"
 },
 {
  "id": "hc-2",
  "feature": "harness-chores",
  "title": "Read quotes as the shell does in every guard, and show cache reads apart",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [],
  "decisions": [
   "D4",
   "D5"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/hooks/write_guard/guards.rs",
   "packages/bee-rs/crates/bee/src/hooks/worker_guard.rs",
   "packages/bee-rs/crates/bee/src/verbs/report_usage.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_close/perf.rs",
   "docs/knowledge/areas/hook-runtime/**"
  ],
  "read_first": [
   "docs/history/harness-chores/CONTEXT.md",
   "docs/history/harness-chores/hat-synthesis.md",
   "packages/bee-rs/crates/bee/src/hooks/write_guard/guards.rs",
   "packages/bee-rs/crates/bee/src/hooks/worker_guard.rs",
   "packages/bee-rs/crates/bee/src/verbs/report_usage.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "behavior_change": true,
  "regen_obligation_ack": "wave-barrier",
  "action": "Work only in your worktree and build with `bash scripts/own-profile.sh`. Commit only your own files by name; another worker can write other files of this worktree at the same time. No code comment and no new test file. This is a security change: read the table R3 and the list \"Inputs that must stay refused\" in /srv/ai-workspaces/goglbe/beehive/.bee/mailbox/job-1798777734383-5863-1/report-1.md. First build the base program and record the present answer for each input below; pass each command only as text in a hook JSON on stdin with BEE_HERDING_READ_ONLY=1, BEE_HERDING_JOB_ID=<fake job> and the other variables that the guard needs; never run such a command. (1) One small shared function gives the end of a quoted span: in double quotes a backslash escapes the next character when it is `\"`, backslash, `$` or a backquote, in pairs; in single quotes a backslash is literal. Use it in `tokenize`, `fence_heredocs` and `heredoc_writes` (guards.rs) and in `strip_redirects` with its target reader (worker_guard.rs). `tokenize` removes only those escape backslashes inside double quotes, so `\"C:\\x\"` in double quotes with one backslash before x keeps it. Look for any other scanner with the same quote rule in hooks/ and use the function there too. (2) The last `>` check in `read_only_bash_blocked` looks only at text outside quotes. (3) `cd`: when the first segment is `cd <literal folder that exists>`, the next separator is `&&` and no other `cd` is in the command, a relative mailbox target is resolved from that folder. Every other form with `cd` stays as today: `;`, `||`, `&`, a newline, a second `cd`, `-`, `~`, `$`, a glob, a for body. (4) `$(` and a backquote stay refused everywhere. (5) The read-only denial text says in one short clause that a simpler form of a permitted command is fine. (6) report_usage.rs: keep `input`, `cache`, `output`, `total` with their present meaning, in the JSON and in the text. Add `new_input`, `cache_read`, `cache_write`, and, from the same transcript events, `model_turns` and `tool_calls`. A source that does not have a number gives null in JSON and `not recorded` in text, never 0. Do not change what perf.rs stores for its present readers. (7) Two or three sentences in the knowledge page of the worker guard, and one on the limit that a quoted lone separator such as `rg \"|\" file` is still read as a separator. Put a table in your report: input, base answer, new answer. Inputs that must pass: the stored refusals `rg -n \"native|\\\"herding\\\"|role_test\" src --glob \"*.rs\" -m 25`, `rg -n \"contains\\(\\\"|starts_with\\(\\\"\" a.rs`, a pattern with `(await|wait|x)` inside double quotes that holds `\\\"`, `rg -F \"contains('>')\" src`, `cd <mailbox> && echo x >> progress.jsonl`. Inputs that must be refused: numbers 1 to 8 of the list in the report. For the write guard: one write outside the worktree that the quote fault hides today must be refused, and one plain in-tree write must still pass.",
  "must_haves": {
   "why": "A harmless search costs a worker a turn, and the same fault hides a real command from the guards.",
   "out_of_scope": [
    "a longer list of permitted commands",
    "substitution inside single quotes",
    "a token type for quoted separators"
   ],
   "truths": [
    "Each stored false refusal passes the read-only guard of the built program",
    "Each input 1 to 8 of the risk list is refused by the built program",
    "The write guard refuses a write outside the worktree that follows an escaped quote",
    "bee report usage --json has cache_read, cache_write and new_input apart and keeps input, cache, output and total unchanged"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/hooks/write_guard/guards.rs",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D9",
    "hat-synthesis.md"
   ],
   "prohibitions": [
    "No guard, gate, limit or test becomes weaker",
    "No file of wt/task-names changes, with herding/run.rs first",
    "No new command, store or test file"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -- -D warnings"
 },
 {
  "id": "hc-3",
  "feature": "harness-chores",
  "title": "Let a worker report one time and let bee fill commit and files",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "hc-1",
   "hc-2"
  ],
  "decisions": [
   "D2",
   "D3",
   "D7"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/leader_check.rs",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "packages/bee-rs/crates/bee/src/verbs/drivers/prompt.rs",
   "packages/bee/prompts/worker-cell.md",
   "skills/bee-swarming/**",
   "docs/knowledge/areas/workflow-state/cells-authoring-and-revision.md",
   "docs/knowledge/areas/rust-runtime/prompt-files-and-learned-context.md",
   ".bee/bin/prompts/**",
   ".bee/onboarding.json",
   ".agents/skills/**",
   ".claude/skills/**",
   ".claude-plugin/**",
   ".codex-plugin/**",
   ".codex/agents/**",
   "docs/history/codex-harness-hardening/release-manifest.json"
  ],
  "read_first": [
   "docs/history/harness-chores/CONTEXT.md",
   "docs/history/harness-chores/hat-synthesis.md",
   "packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/leader_check.rs",
   "packages/bee/prompts/worker-cell.md"
  ],
  "affects_skills": [
   "skills/bee-swarming/SKILL.md"
  ],
  "affects_specs": [],
  "skills": [],
  "behavior_change": true,
  "regen_obligation_ack": "wave-barrier",
  "action": "Work only in your worktree and build with `bash scripts/own-profile.sh`. Commit only your own files by name; another worker can write other files of this worktree at the same time. No code comment and no new test file. (1) Git facts of one cell: take the union of the files of every commit with the exact trailer (`cell_commit_files` in leader_check.rs; add --no-renames) and the newest such commit as the commit, from the history root that the trailer check uses. Never HEAD of a shared branch and never the branch diff when a trailer commit exists. (2) `cells finish` with --report or --report-file: when --outcome or --files is absent, take it from the report; when the report has no `commit` or no `files`, take it from the git facts. Do this BEFORE the commit trailer check near `if finish && !f.files_changed.is_empty()`, so that no lane, tiny too, skips that check. A flag that is given wins, as today. When there is no trailer commit and no list from the worker, refuse and say what to do; never cap with an empty list in silence. The rule for a tester with no file stays. (3) When the worker gave a list and it is not equal to the git list, keep the worker list, store the source and the difference on the trace beside it in one small field, and print one line about it. Do not refuse for it. (4) --from-job: commit and, when the worker gave no list, files come from the same git facts; the old branch diff stays only as the last choice and the stored source says that it is not sure. Keep the mistakes answer and every other condition. herding/run.rs calls this path and must not change. (5) parse_report_flag: collect every error that can be found alone and return all in one answer; the text of a single error does not change; a missing key gives no second error for the same key. Use the collector that exists in handlers_close.rs when it fits. Say in your report which later refusals still come one at a time. (6) `commit` and `files` become optional keys of the report; old reports and flags work. Update the help text of the flags in registry_payload.json only if it is now false. (7) worker-cell.md, native part only: the form gets `skipped`, `unknowns` and `stopped` with a few words each and `[]` for none; `commit` and `files` leave the form, because bee fills them; the values in brackets after [DONE] go; the JSON is given one time, in `--report`; the finish line has no --outcome and no --files. Keep the status tokens, [BLOCKED], [PARKED], [HANDOFF], the proof words and the line on skipped orders in `deviations`. Say that the JSON block is printed only when the cell does not finish with a cap. The native part of the text must get shorter. Then see who reads the JSON block from the final message in skills/bee-swarming and point that text to the stored report (`bee cells show --id <id>`). Remove the sentence that makes a leader copy open items by hand, when one exists. (8) Two or three sentences of knowledge. (9) Run `bee dev regen` of this branch as in cell rd-2 and commit the copies with the sources; restore only files that regen changed and that are not yours. Check with the built program in a tiny throwaway project under .bee/tmp/hc-proof: finish with a report only; finish with the old flags; a report with two errors; a tiny cell with a report and no trailer commit (must refuse); a list that differs from the commit.",
  "must_haves": {
   "why": "A worker types the same outcome and files three times and learns of report errors one by one.",
   "out_of_scope": [
    "the mistakes answer of --from-job",
    "a schema file",
    "the herding part of the template"
   ],
   "truths": [
    "A native cell caps with one --report and no --outcome and no --files, and the trace has commit and files from its trailer commits",
    "The old call with --outcome and --files still caps",
    "A report with two independent errors gives both in one refusal",
    "A tiny cell with a report and no trailer commit is refused",
    "The rendered native worker prompt asks for skipped, unknowns and stopped and does not ask for the same value two times",
    "A second bee dev regen changes no file"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D9",
    "hat-synthesis.md"
   ],
   "prohibitions": [
    "No guard, gate, limit or test becomes weaker",
    "No file of wt/task-names changes, with herding/run.rs first",
    "No new command, store or test file"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test instruction_laws --test agent_text_unhobbled --test pointer_integrity --test skill_command_refs --test critical_signatures"
 },
 {
  "id": "hc-4",
  "feature": "harness-chores",
  "title": "Show if the merge proof is fresh, and give a wave a true state",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "hc-1",
   "hc-2"
  ],
  "decisions": [
   "D6",
   "D8"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/status_full/orient.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/full_suite.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/wave_run.rs",
   "docs/knowledge/areas/workflow-state/merge-readiness.md",
   "docs/knowledge/areas/bee-herding/**"
  ],
  "read_first": [
   "docs/history/harness-chores/CONTEXT.md",
   "docs/history/harness-chores/hat-synthesis.md",
   "packages/bee-rs/crates/bee/src/verbs/worktree/full_suite.rs",
   "packages/bee-rs/crates/bee/src/verbs/status_full/orient.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/wave_run.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "behavior_change": true,
  "regen_obligation_ack": "wave-barrier",
  "action": "Work only in your worktree and build with `bash scripts/own-profile.sh`. Commit only your own files by name; another worker can write other files of this worktree at the same time. No code comment and no new test file. Another worker changes verbs/cells and the prompt at the same time; do not touch those. (1) full_suite.rs: add one read-only function that uses `demand` and `verdict` of the merge door and gives: state `fresh`, `old`, `red`, `missing`, `not_required` or `unknown`, the head, the head of the proof, the scope, the reason and if the tree has changes that are not committed. Only a real comparison that ends with no objection is `fresh`. No declared test, no worktree, an unreadable head or an unreadable diff is `unknown`, or `not_required` when the door really asks for nothing. The door keeps its answers byte for byte. A waiver is never a proof. (2) orient.rs: put this object as `merge_facts` into the worktree block that exists, for the active feature only, from main and from inside the worktree, with `blocked_by` and `uat` of the stored merge_ready when it is there, the gates that are open, and the path of the test record. Add `merge_right: \"owner\"`. Give no merge command as the next operation. Compute it at read, store nothing and change no other key. One short line in the text form. orient must stay fast: a few git calls for one worktree, none when there is no such worktree. (3) wave_run.rs `finish_value`: add `counts` (total, done, capped, done_not_capped, not_done, no_answer, native, skipped), `no_answer` with the ids, and `state`: `empty` (nothing ran and nothing waits), `waiting` (native items that nobody started), `incomplete` (a row is not done or gave no answer), `needs_settle` (each row is done and one is not capped), `done`. A mix takes the first that fits in the order incomplete, needs_settle, waiting. Exit code 1 for `empty` and `incomplete`, as today for a row that is not done; 0 for the others. In the rolling run an id that started and has no row is named in no_answer. Copy skipped, unknowns, found and stopped of the envelope into the row when they are there. Keep ran, native, skipped, empty_wave and each old key. Nothing starts again. (4) Look at the two callers of the exit code in prepare.rs and say in your report what changes for them; do not edit prepare.rs. (5) Two or three sentences in each knowledge page. Check with the built program: orient with a record at HEAD, with a code commit after the record, with no record; and the wave states by feeding `run_wave_with` shapes through the real command in a throwaway project under .bee/tmp/hc-proof, or say which state you could not reach by a cheap real path.",
  "must_haves": {
   "why": "The leader cannot see if the proof is for this head, and an empty wave reads as done.",
   "out_of_scope": [
    "a right to merge",
    "the merge door",
    "a retry"
   ],
   "truths": [
    "bee orient --json shows fresh for a green record at the head, old after a later code commit, missing with no record and unknown when it cannot be read",
    "The merge door gives the same answer as before",
    "A wave with nothing to run has state empty and exit code 1",
    "A wave with only native items has state waiting",
    "A silent worker is named in no_answer"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/status_full/orient.rs",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D9",
    "hat-synthesis.md"
   ],
   "prohibitions": [
    "No guard, gate, limit or test becomes weaker",
    "No file of wt/task-names changes, with herding/run.rs first",
    "No new command, store or test file"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -- -D warnings"
 },
 {
  "id": "hc-6",
  "feature": "harness-chores",
  "title": "Hide only what is handed to another, and never call HEAD the commit of a cell",
  "lane": "high-risk",
  "role": "code",
  "deps": [],
  "decisions": [
   "D1",
   "D2",
   "D3"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/proof.rs",
   "packages/bee-rs/crates/bee/src/verbs/mailbox.rs",
   "docs/knowledge/areas/rust-runtime/prompt-files-and-learned-context.md",
   "docs/knowledge/areas/workflow-state/cells-authoring-and-revision.md",
   "docs/knowledge/areas/workflow-state/dispatch.md"
  ],
  "read_first": [
   "docs/history/harness-chores/CONTEXT.md",
   "docs/history/harness-chores/delivery.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "behavior_change": true,
  "action": "Work only in your worktree; build with `bash scripts/own-profile.sh`. No code comment, no new test file, no new flag, no template change. herding/run.rs stays as it is.\n\nA. drivers/prepare.rs, the upstream section.\n(1) `receiver_of` hides an item when the word `leader` or another stored cell id stands anywhere in it. Hide it only when the text hands the item to that receiver: the receiver word comes directly after for, to, by or cell (an article or the word cell can stand between), or directly before a verb of ownership such as runs, owns, renders, repairs, fixes, handles, owes, does. In all other uses show it. When in doubt, show.\n(2) An item with a whole word that signals a hard fact (red, fail and its forms, broken, block and its forms, gate, unsafe, safety, security, secret, error, danger) is never hidden and never cut by the limit of six; `red-first` is not the word red. This list only reveals an item and never hides one. Such an item that is handed to another receiver gets the label `for another cell` or `for the leader`, not `for this cell`.\n(3) Remove text that repeats: the `(from X at commit)` tail of each item, because the main line directly above gives the source and the commit; the label `no receiver named` on each item (the `+N more` line keeps its words); a deviation that is only `followed the plan`; an item whose full text a shown deviation of the same source already has. Make UPSTREAM_LEAD shorter, with the same sense: a record at the commit of each source, no order, check a named red one time before you act, repair it only inside your files, else report it. Keep `open items: no answer`, the three words for absent, unreadable and report-less, and the pointers.\n(4) When `trace.files_source.source` of the dependency starts with `branch diff`, say `(branch diff, not sure)` after its files.\n\nB. cells/handlers_close.rs and finish_support.rs. `cells finish --from-job` with no commit that has the cell trailer stores the branch HEAD as report.commit. HEAD is not the commit of the cell. Store `pending` when --commit-pending is given, else `unknown`; never a hash. The same for the plain `--report` finish: an absent commit with --commit-pending and no trailer commit is `pending`, not `none`. Keep `none` for work with no commit, keep a commit that the caller wrote, keep the trailer check and each refusal. Keep the branch-diff file list with its present mark. Then follow each reader of report.commit (handlers_close.rs about lines 912 and 1559, cells/proof.rs about line 200, mailbox.rs) so that `pending` and `unknown` are treated as no commit and never as a proven one. Old stored records stay readable.\n\nC. Correct the sentences about these rules in the knowledge pages of `files`, short, with full repo paths in backticks.\n\nChecks, each one time: clippy with -D warnings; the verify command; the old replay, `python3 .bee/tmp/hc-proof/chk/build.py WT` writes .bee/tmp/hc-proof/chk/h/main.rs from the working tree against the base 152a27f1d (find how h/harness is built; it takes the main checkout as root and prints one JSON row for each cell with old and new), then count characters old and new, the items hidden now, and give the text for hatonce-2 and for hatonce-3; in one small throwaway project under .bee/tmp/hc-proof: --from-job --commit-pending with no trailer, the same with a trailer commit under a later unrelated commit, and without --commit-pending (refused). Put the output lines in the report. The stored cells of the main checkout are read only.",
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_ratchet --test repository_text_rules --test pointer_integrity --test critical_signatures",
  "must_haves": {
   "why": "A red item can stay hidden from the next cell, and a cap can name a commit that is not of the cell.",
   "out_of_scope": [
    "a new test file",
    "herding/run.rs",
    "a token quota"
   ],
   "truths": [
    "An item that only mentions the leader or another cell id is shown, and a note that the leader runs stays out with a count",
    "An item about a red, a blocker or safety is never hidden or cut",
    "The upstream section of the same replay has fewer characters than at 4e2573e47 and keeps the source, the commit and the pointers",
    "A from-job finish with no trailer commit stores pending or unknown and never a hash",
    "A from-job finish with a trailer commit stores that commit, also when HEAD is another"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs",
     "substantive": "complete behavior, no stub"
    },
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D3"
   ],
   "prohibitions": [
    "No guard, gate, refusal or test becomes weaker",
    "No file of wt/task-names changes"
   ],
   "open_choices": []
  }
 },
 {
  "id": "hc-5",
  "feature": "harness-chores",
  "title": "Prove the hand-over, the report, the guards and the states with the real program",
  "lane": "high-risk",
  "role": "test",
  "status": "open",
  "deps": [
   "hc-1",
   "hc-2",
   "hc-3",
   "hc-4",
   "hc-6"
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
   "84000e92-2111-47f1-b067-2b4299df9446"
  ],
  "files": [
   "docs/history/harness-chores/delivery.md"
  ],
  "read_first": [
   "docs/history/harness-chores/CONTEXT.md",
   "docs/history/harness-chores/hat-synthesis.md",
   "docs/history/harness-chores/PRD.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "behavior_change": false,
  "regen_obligation_ack": "wave-barrier",
  "action": "You did not write the code. Use the program built from this branch. Use the evidence of hc-1 to hc-4 again where it is a command with its output at a commit whose code did not change since; do again only what is missing, and one own run of these: (a) the prompt of a dependent of hatonce-1 and of rd-2; (b) the eight refusals and the stored false refusals of hc-2, only as text in hook JSON, never executed; (c) a finish with one report, and a tiny cell with no trailer commit; (d) an old and a fresh proof in orient, and an empty wave. Use the one throwaway project .bee/tmp/hc-proof that exists; copy no repository and start no model. Replay the stored cells of the main checkout one time with a small read-only script of under one minute: characters of the whole upstream section before and after, number of lines for this cell, with no receiver, not shown, cut; name a line that went to a wrong cell. Characters are not tokens: say so. Compare the rendered native prompt before and after in words, with the same cell. Then run `bee test --affected --base wt/runtime-drift` one time with this program; if it also needs a run against main, say so and do not do it. If a check is red, see if it is red at the base. Compare the diff with the base and name each changed source line outside D1 to D9. Return one judge record for each code cell. Write docs/history/harness-chores/delivery.md in ASD-STE100 English: each pass criterion with its command and output line, before and after, numbers, limits, what is not proven. Change no product code and add no test. Commit delivery.md one time with the cell trailer.",
  "must_haves": {
   "why": "The writer of the code does not accept the work.",
   "out_of_scope": [
    "a new test file",
    "a full suite run",
    "a model run"
   ],
   "truths": [
    "Each pass criterion of CONTEXT.md has a command and its output, or is named as not proven",
    "The affected checks pass on the candidate, or each red one is named with its state at the base"
   ],
   "artifacts": [
    {
     "path": "docs/history/harness-chores/delivery.md",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D9",
    "hat-synthesis.md"
   ],
   "prohibitions": [
    "No guard, gate, limit or test becomes weaker",
    "No file of wt/task-names changes, with herding/run.rs first",
    "No new command, store or test file"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- test --affected --base wt/runtime-drift"
 }
]
```

## Test matrix

| Criterion | Smallest check | Pass when |
|---|---|---|
| 1, 2, 3 hand-over | render two prompts from stored cells | the red test, its source and its receiver are in the text; the leader note is not |
| 4 one report | four finishes in one throwaway project | Pass when the trace has commit and files, and the tiny cell without a trailer is refused |
| 5 refusals | hook JSON on stdin | Pass when each stored false refusal exits 0 and each dangerous input exits 2 |
| 6 usage | one report of a stored session | Pass when the old fields are equal and the new fields are there |
| 7 merge facts | orient with three records | Pass when the states are fresh, old and missing |
| 8 wave | an empty wave | Pass when the state is empty and the exit code is 1 |
| no loss elsewhere | `bee test --affected` one time | Pass when it is green |

## Open Questions

None.

## Out of scope

YAML, `bee flow`, a checkpoint store, policy files, provider schemas, automatic retry, machine settings, merge, push and release.
