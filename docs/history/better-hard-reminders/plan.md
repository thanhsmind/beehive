---
artifact_contract: bee-plan/v2
mode: high-risk
---

# Plan: better hard reminders

## Summary

Each hard reminder stays and gives help in place of an order. The comment guard works in the languages of each project and is on again here. The knowledge reminder names the page for the file and what changed since the page was checked. A refused read shows an outline. The stop check accepts plain evidence. The handoff fills itself from state. A read of `.env` is denied, also through `cat`.

Mode: `high-risk` — 2 risk flags: public-contracts, covered-contract-change.
Why this is the least workflow that protects the work: the change edits the guards that each session passes, so a second person proves that each one still fires.
Playbook: skills/bee-planning/playbooks/feature/feature.md.
No hat wave: the owner chose the exact rows of `rule-table.md`. One advisor consult checks the plan.

## Requirements (from CONTEXT.md)

- D1: no reminder goes. Cells: bhr-1, bhr-2, bhr-3, bhr-4, bhr-5, bhr-6, bhr-7
- D2: what better means. Cells: bhr-1, bhr-2, bhr-3, bhr-4, bhr-5, bhr-6
- D3: the comment guard. Cells: bhr-1, bhr-7
- D4: the trust grade. Cells: bhr-2, bhr-7
- D5: the knowledge reminder. Cells: bhr-2, bhr-7
- D6: the cap door. Cells: bhr-2, bhr-7
- D7: one read guard. Cells: bhr-3, bhr-7
- D8: the stop checks. Cells: bhr-4, bhr-7
- D9: the handoff. Cells: bhr-5, bhr-7
- D10: secret files. Cells: bhr-5, bhr-7
- D11: no new test, limit or check layer. Cells: bhr-1, bhr-2, bhr-3, bhr-4, bhr-5, bhr-7
- D12: the tester rule and the gates stay. No cell; the owner has question 002.

## Load-bearing claims

A `read` row quotes the line at its anchor. A `ran` row quotes the output.

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The comment guard sees only folders of this repo. | read | packages/bee-rs/crates/bee/src/comments.rs:13 | const CODE_ROOTS: [&str; 4] = [ |
| 2 | The bookkeeping commit takes the whole .bee folder, with the config. | read | packages/bee-rs/crates/bee/src/verbs/worktree/merge.rs:338 | let mut roots = vec![".bee".to_string(), "docs/decisions".to_string()]; |
| 3 | Any commit to an anchor makes the page suspect. | read | packages/bee-rs/crates/bee/src/verbs/knowledge/freshness.rs:304 | grade.grade = if changed.is_empty() { CONFIRMED } else { SUSPECT }; |
| 4 | The knowledge reminder is a fixed text. | read | packages/bee-rs/crates/bee/src/hooks/write_guard/knowledge_first.rs:14 | const NUDGE: &str = "bee rule agents-knowledge-before-code: before reading code, search the knowledge store — run `.bee/bin/bee knowledge search --text \"<what you need>\"`."; |
| 5 | The leader read limit has its own default. | read | packages/bee-rs/crates/bee/src/hooks/write_guard/leader_read.rs:4 | const DEFAULT_LIMIT: u64 = 400; |
| 6 | The comment switch is not in the config of this repo. | ran | git show 38dda9ff1:.bee/config.json \| grep -c no_code_comments | 0 |

## Discovery

`rule-table.md` holds the facts F1 to F9 and the dry run of the trust grade: 466 of 868 page and file pairs are usable at once.

## Approach

Change the reminders in place, one commit for each cell, so one `git revert` takes back one reminder. Rejected: a new crate or a general rule engine, because five small edits do the work. Rejected: a mass confirm of the pages, because a stamp that nobody checked is a false grade.

Waves: one cell after the other, because the cells share `write_guard/main.rs`, the knowledge pages, the rendered copies and one git index.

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
   "reason": "bhr-1 to bhr-5"
  },
  {
   "stage": "independent-test",
   "classification": "required",
   "role": "test",
   "reason": "bhr-7"
  },
  {
   "stage": "consolidation",
   "classification": "required",
   "role": "writer",
   "reason": "bhr-6"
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
| The comment guard refuses a comment that a tool needs | comments.rs | A list of directives; bhr-7 drives two of them |
| The guard stops work in a host that did not ask for it | config | The default stays off for a host |
| The lookup slows each read | knowledge_first.rs | One time for each file; under 100 ms, measured |
| A page reads as good when it is not | freshness.rs | The middle state never prints confirmed |
| The outline shows a secret | leader_read.rs | The privacy check runs first |
| A looser stop check lets a false source pass | citations.rs | A missing file and a command that did not run stay findings |

## Shape

bhr-1 to bhr-5 in order, then bhr-6 settles the knowledge and bhr-7 proves all of it.

## Cells — current slice (preview)

```json
[
 {
  "id": "bhr-1",
  "feature": "better-hard-reminders",
  "title": "Make the comment guard run by the language of the project",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [],
  "decisions": [
   "D1",
   "D2",
   "D3",
   "D11"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/comments.rs",
   "packages/bee-rs/crates/bee/src/hooks/write_guard/main.rs",
   "packages/bee-rs/crates/bee/src/devtools/comment_baseline.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/merge.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/phases.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/close.rs",
   ".bee/config.json",
   ".bee/comment-baseline.json",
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
   "docs/history/better-hard-reminders/CONTEXT.md",
   "docs/knowledge/areas/hook-runtime/write-guard-request-shapes.md",
   "packages/bee-rs/crates/bee/src/comments.rs",
   "packages/bee-rs/crates/bee/src/hooks/write_guard/main.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/merge.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-boundary-discipline",
   "bee-principle-smallest-honest-shape"
  ],
  "regen_obligation_ack": "wave-barrier",
  "action": "1) comments.rs: extend the languages by file extension to the common ones: the // and /* */ family (rs, js, jsx, mjs, cjs, ts, tsx, mts, cts, go, java, kt, swift, c, h, cc, cpp, hpp, cs, php, scala, dart) and the # family (sh, bash, py, rb, plus the shebang case). In JSX a line that starts with `{/*` is a comment too. 2) The write guard no longer asks for a code folder of this repo: a file with a known language is in scope anywhere in the project, except under docs/, .bee/ (but .bee/verify/ stays in scope), and vendored or generated folders (node_modules, dist, build, vendor, target, .next, coverage). Leave code_lang, under_code_root and walk_code_files as they are for the comment baseline of this repo, so its counts do not move; the guard gets its own language and scope functions. 3) Allow a comment that a tool reads. For each language list the real directives, matched at the start of the comment text: eslint-, @ts-, biome-ignore, prettier-ignore, @jsx, `/// <reference`, webpack magic comments, istanbul ignore, c8 ignore, v8 ignore, //go: and // +build, //nolint, type:, noqa, pylint:, mypy:, ruff:, fmt:, isort:, pragma:, coding, shellcheck, frozen_string_literal, rubocop:, phpcs:, @phpstan-, clang-format, NOLINT, swiftlint:, noinspection. Keep the three exceptions of today. A Rust doc comment stays refused. 4) The refusal is two lines: line 1 names file, line and the comment text; line 2 is the fix: `FIX: write the same code without it; put the why in <page> or run bee decisions log.` <page> is the docs/knowledge page with the fewest anchors that anchors this file, read from the frontmatter; when no page anchors it, say `a docs/knowledge page that names this file`. 5) Set `no_code_comments: true` in .bee/config.json of this repo. 6) The bookkeeping commit of `bee worktree merge` never commits .bee/config.json: leave a change of that file uncommitted in main and print one line that names it. A merge whose branch does not touch that file still passes with that dirt. When the branch changes .bee/config.json and main holds an uncommitted change of it, refuse before the merge with WORKTREE_MERGE_MAIN_DIRTY and name the file. `commit_close_bookkeeping` in verbs/drivers/close.rs stages .bee whole; give it the same rule. Leave the text of LEADER.md alone except a fact that is now wrong. Rules of this repo: write no code comment and leave the existing ones as they are; read the root LEADER.md for cargo; run `bee dev regen` with the program of this checkout when a rendered source changes, and restore .claude/skills changes that are not yours; write STE prose in docs. Add no test, limit or check layer (D11); change an existing test only when the text it asserts changes. Prove the behavior by driving the built program (`bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- hook ...` with a JSON payload on stdin) and put the input, output and exit code in the report. Update the knowledge page that owns the behavior in the same commit. MACHINE POLICY: never delete a folder, never `rm -rf`, clean up nothing. Commit one time on wt/better-hard-reminders with the trailer `cell: bhr-1`.",
  "must_haves": {
   "why": "The owner wants each hard reminder kept and made better.",
   "out_of_scope": [
    "a release",
    "a new test, limit or check layer",
    "the shorter LEADER.md",
    "the tester rule and the gates"
   ],
   "truths": [
    "A new comment in a .ts file of a project with the switch on is refused, and `// eslint-disable-next-line` and `// @ts-expect-error` are allowed",
    "This repo refuses a new comment again",
    "A merge does not commit a changed .bee/config.json",
    "The comment baseline of this repo is green with unchanged counts"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/comments.rs",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D12"
   ],
   "prohibitions": [
    "No guard becomes weaker than CONTEXT.md allows",
    "No kept test is skipped or made weaker"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test repository_text_rules --test knowledge_ratchet --test pointer_integrity && bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- devtools::comment_baseline && bash scripts/own-profile.sh cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -- -D warnings"
 },
 {
  "id": "bhr-2",
  "feature": "better-hard-reminders",
  "title": "Grade each page and file pair, and let the reminder show it",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "bhr-1"
  ],
  "decisions": [
   "D1",
   "D2",
   "D4",
   "D5",
   "D6",
   "D11"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/knowledge/**",
   "packages/bee-rs/crates/bee/src/hooks/write_guard/knowledge_first.rs",
   "packages/bee-rs/crates/bee/src/hooks/write_guard/mod.rs",
   "packages/bee-rs/crates/bee/src/hooks/write_guard/main.rs",
   "packages/bee-rs/crates/bee/src/hooks/prompt_context.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_preamble/render.rs",
   "packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/sync_door.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs",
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
   "docs/history/better-hard-reminders/CONTEXT.md",
   "docs/knowledge/areas/okf-profile/freshness-and-document-homes.md",
   "docs/history/better-hard-reminders/rule-table.md",
   "packages/bee-rs/crates/bee/src/verbs/knowledge/freshness.rs",
   "packages/bee-rs/crates/bee/src/hooks/write_guard/knowledge_first.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/sync_door.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-boundary-discipline",
   "bee-principle-smallest-honest-shape",
   "bee-principle-make-illegal-states-unrepresentable"
  ],
  "regen_obligation_ack": "wave-barrier",
  "action": "Read Part 6 of rule-table.md; it is the approved shape. 1) freshness.rs: add the state of one page and file pair. Compare the net content of the anchor between verified_commit and the checkout (`git diff -U0 <commit> -- <anchor>`): no diff is `unchanged`. When a changed line (added or removed) holds, as a whole word, a name that the page puts in backticks, the pair is `named part changed` and carries the names. Else it is `changed, not in a named part`. A name is an identifier of five or more characters with `_`, `-` or inner capitals, taken from a backtick span with no `/`. 2) The page grade: every pair unchanged is confirmed; any named part changed is suspect with the pairs and names; else a new grade word `moved` (changed, but no named part). Print `moved` in check, search, show, context, pack and the counts, and never count it as confirmed. The preamble line in hooks/session_preamble/render.rs prints the count too; verbs/upkeep_group.rs keeps suspect_loaded for suspect pages only. A page that a commit edited together with the anchor keeps the rule of today: that commit does not make it suspect. 3) A verified_commit that git does not know or that is not an ancestor falls back to the last commit of HEAD on or before verified_at; with no such commit the page is unverified as today. 4) sync_door.rs: the door refuses only when a file of THIS cell (its own commit or touched list, not the whole branch) has a named part changed for a page that the cell did not edit. Take the changed lines of the cell from `git diff -U0 HEAD^ HEAD -- <file>` at history_root, the commit that head_commit_numstat in handlers_close.rs reads; the names count only when those lines hold them, and a touched path with no diff there has no named part changed. The text names the page, the names, and one command `bee knowledge confirm --id <id>`. An orphan refuses as today. 5) knowledge_first.rs: replace the fixed order. On a read of one source file (Read, or a Bash read verb with a literal path) find the pages of docs/knowledge (areas and patterns) that anchor that exact file; take at most two, the page with the fewest anchors first; print for each: the path, its verified date, and the state of the pair with at most six names. Example: `bee: state.rs is explained in docs/knowledge/areas/x.md (verified 2026-11-15). Since then it changed in: read_state_brief, bypass_level. Check these against the code; the rest of the page holds.` For the middle state say that the file changed but no name of the page did. One time for each file in a session, kept in .bee/cache by session; drop the state of the turn: remove reset_turn, its re-export in hooks/write_guard/mod.rs and its live call in hooks/prompt_context.rs. A state file of the old shape reads as empty. Silent when no page anchors the file, on Glob and Grep, in a worker and in a subagent as today. The lookup must stay cheap: under 100 ms on this repo, with no full grade of the bundle; measure and report it. A failure of git prints the page without a state. 6) The rule text agents-knowledge-before-code in packages/bee/LEADER.md and its row in the rule index say what the hook does now, in fewer words. Report the counts of `bee knowledge check` before and after. Rules of this repo: write no code comment and leave the existing ones as they are; read the root LEADER.md for cargo; run `bee dev regen` with the program of this checkout when a rendered source changes, and restore .claude/skills changes that are not yours; write STE prose in docs. Add no test, limit or check layer (D11); change an existing test only when the text it asserts changes. Prove the behavior by driving the built program (`bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- hook ...` with a JSON payload on stdin) and put the input, output and exit code in the report. Update the knowledge page that owns the behavior in the same commit. MACHINE POLICY: never delete a folder, never `rm -rf`, clean up nothing. Commit one time on wt/better-hard-reminders with the trailer `cell: bhr-2`.",
  "must_haves": {
   "why": "The owner wants each hard reminder kept and made better.",
   "out_of_scope": [
    "a release",
    "a new test, limit or check layer",
    "the shorter LEADER.md",
    "the tester rule and the gates"
   ],
   "truths": [
    "`bee knowledge check` gives the three states and no page is confirmed when an anchored file has a net change",
    "A read of an anchored file names its page and the names that changed, one time in a session",
    "A read of a file with no page prints nothing",
    "The cap door stays silent when the cell changed no named part"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/knowledge/freshness.rs",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D12"
   ],
   "prohibitions": [
    "No guard becomes weaker than CONTEXT.md allows",
    "No kept test is skipped or made weaker"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_ratchet --test pointer_integrity --test rule_index_parity --test critical_signatures --test skill_command_refs --test verb_doctrine_home --test agents_block_render_parity && bash scripts/own-profile.sh cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -- -D warnings"
 },
 {
  "id": "bhr-3",
  "feature": "better-hard-reminders",
  "title": "Join the read guards and print an outline",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "bhr-2"
  ],
  "decisions": [
   "D1",
   "D2",
   "D7",
   "D11"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/hooks/write_guard/**",
   "packages/bee-rs/crates/bee/src/state.rs",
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
   "docs/history/better-hard-reminders/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/hooks/write_guard/leader_read.rs",
   "packages/bee-rs/crates/bee/src/hooks/write_guard/hook_local.rs",
   "packages/bee-rs/crates/bee/src/hooks/write_guard/main.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-boundary-discipline",
   "bee-principle-smallest-honest-shape"
  ],
  "regen_obligation_ack": "wave-barrier",
  "action": "Make one read guard in leader_read.rs. A leader session uses `leader_read_max_lines` (default 400); a worker uses `guards.max_read_lines` (default 800). Both config keys and their values of today keep working, and a leader whose limit is 0 falls back to guards.max_read_lines, which stops that leader today too. A leader value above 800 with no max_read_lines in the config keeps the 800 stop of today. Keep each comparison of today (leader: more than the limit; worker: at the limit or more). Remove check_read_size_denial and its call. The guard covers a Read with no range and a `cat` of one or more files, as today; a worker `cat` stays allowed as today. The refusal stays short: the size and the limit in one line, then an outline of at most 25 entries `<line> <text>`: for code the top-level items (fn, struct, enum, impl, trait, class, def, function, export, interface, type, const that opens a block), for markdown the headings, else no outline; when there are more, keep the largest sections evenly spread and say how many are left out. For several files give the line count of each file and no outline. The last line is the exact fix: Read with offset and limit, with one example range taken from the outline. Keep the dispatch command only when the file is over 2000 lines. The guard runs before the privacy check today: the outline must never print the content of a secret file, so test is_secret_path first and give that refusal instead. Rules of this repo: write no code comment and leave the existing ones as they are; read the root LEADER.md for cargo; run `bee dev regen` with the program of this checkout when a rendered source changes, and restore .claude/skills changes that are not yours; write STE prose in docs. Add no test, limit or check layer (D11); change an existing test only when the text it asserts changes. Prove the behavior by driving the built program (`bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- hook ...` with a JSON payload on stdin) and put the input, output and exit code in the report. Update the knowledge page that owns the behavior in the same commit. MACHINE POLICY: never delete a folder, never `rm -rf`, clean up nothing. Commit one time on wt/better-hard-reminders with the trailer `cell: bhr-3`.",
  "must_haves": {
   "why": "The owner wants each hard reminder kept and made better.",
   "out_of_scope": [
    "a release",
    "a new test, limit or check layer",
    "the shorter LEADER.md",
    "the tester rule and the gates"
   ],
   "truths": [
    "A refused read shows where each part of the file starts",
    "One guard answers for a leader and for a worker, each with its own limit",
    "The refusal of a secret file shows no line of it"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/hooks/write_guard/leader_read.rs",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D12"
   ],
   "prohibitions": [
    "No guard becomes weaker than CONTEXT.md allows",
    "No kept test is skipped or made weaker"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_ratchet --test pointer_integrity --test critical_signatures && bash scripts/own-profile.sh cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -- -D warnings"
 },
 {
  "id": "bhr-4",
  "feature": "better-hard-reminders",
  "title": "Accept plain evidence at stop and give one message",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "bhr-3"
  ],
  "decisions": [
   "D1",
   "D2",
   "D8",
   "D11"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/hooks/session_close/**",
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
   "docs/history/better-hard-reminders/CONTEXT.md",
   "docs/knowledge/areas/hook-runtime/advisories-and-turn-control.md",
   "packages/bee-rs/crates/bee/src/hooks/session_close/claims.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_close/citations.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_close/mod.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-boundary-discipline",
   "bee-principle-smallest-honest-shape"
  ],
  "regen_obligation_ack": "wave-barrier",
  "action": "1) A reply counts as cited when it holds the numbered form of today, or evidence in plain prose: a `path` or `path:line` of a file that exists, or a backtick command that ran in the session. The uncited and the agreement checks use that rule. They lower the case of the reply today: test paths and commands in the original case, with the project root and the events of the session. A numbered reply that lacks its Sources, or Sources with no marker, still gets its finding only when the reply holds no plain evidence. 2) A false source stays a finding in both forms: a file that does not exist, a line past the end, a command that did not run. In plain prose a path that does not exist is not evidence and gives no finding by itself; only a backtick `path:line` whose file is missing or whose line is past the end is a false source there. 3) The search for the backtick text near a cited line stays when the source has a line number, and goes when the source names a whole file: there it refuses correct replies (session 7e7b7727, 2026-12-28: a branch name in the sentence was searched in the cited file). 4) One message for all findings of the turn, blocked and advisory: one opening line, then one line for each finding with its exact fix, then the instruction to reply with only the fix. The principle, playbook, owner-ask and memory-note findings keep their meaning; an advisory finding alone never blocks. Keep the rule ids in the text. Add no new kind of finding. 5) The rule text agents-verify-before-agreeing in packages/bee/LEADER.md, its detail and its index row allow plain evidence, in fewer words. Rules of this repo: write no code comment and leave the existing ones as they are; read the root LEADER.md for cargo; run `bee dev regen` with the program of this checkout when a rendered source changes, and restore .claude/skills changes that are not yours; write STE prose in docs. Add no test, limit or check layer (D11); change an existing test only when the text it asserts changes. Prove the behavior by driving the built program (`bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- hook ...` with a JSON payload on stdin) and put the input, output and exit code in the report. Update the knowledge page that owns the behavior in the same commit. MACHINE POLICY: never delete a folder, never `rm -rf`, clean up nothing. Commit one time on wt/better-hard-reminders with the trailer `cell: bhr-4`.",
  "must_haves": {
   "why": "The owner wants each hard reminder kept and made better.",
   "out_of_scope": [
    "a release",
    "a new test, limit or check layer",
    "the shorter LEADER.md",
    "the tester rule and the gates"
   ],
   "truths": [
    "A reply that names an existing path:line or a command that ran passes without a Sources list",
    "A cited file that does not exist is still refused",
    "All findings of one turn come in one message"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/hooks/session_close/claims.rs",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D12"
   ],
   "prohibitions": [
    "No guard becomes weaker than CONTEXT.md allows",
    "No kept test is skipped or made weaker"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test instruction_laws --test rule_index_parity --test agents_block_render_parity --test knowledge_ratchet --test pointer_integrity --test critical_signatures && bash scripts/own-profile.sh cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -- -D warnings"
 },
 {
  "id": "bhr-5",
  "feature": "better-hard-reminders",
  "title": "Fill the handoff from state, print the note command, deny secret reads",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "bhr-4"
  ],
  "decisions": [
   "D1",
   "D2",
   "D9",
   "D10",
   "D11"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/hooks/write_guard/memory_note.rs",
   "packages/bee-rs/crates/bee/src/hooks/prompt_context.rs",
   "packages/bee-rs/crates/bee/src/verbs/state_group/**",
   "packages/bee-rs/crates/bee/src/onboard/**",
   ".claude/settings.json",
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
   "docs/history/better-hard-reminders/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/hooks/write_guard/memory_note.rs",
   "packages/bee-rs/crates/bee/src/hooks/prompt_context.rs",
   "packages/bee-rs/crates/bee/src/verbs/state_group/sessions.rs",
   "packages/bee-rs/crates/bee/src/onboard/hooks_wiring.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-boundary-discipline",
   "bee-principle-smallest-honest-shape"
  ],
  "regen_obligation_ack": "wave-barrier",
  "action": "1) memory_note.rs: the refusal prints one complete command with the text of the note in it, shell-quoted and cut at 600 characters: `waggledance dispatch --project beehive --leader --request-id note-<short hash of the note> --task '<text>'`. In the beehive repo itself, and for a rule of one project, it names the project's LEADER.md. Then one line shows the pointer note to write: `Home: <where>`. When the note holds a secret-shaped text (use the scanners of verbs/decisions) print the command with `<text>` in place of the note. The finding at stop uses the same command form. 2) `bee state handoff write` fills each field that the caller omits: feature, phase, mode, tree (branch, short sha, count of changed files), verified (the last five capped cells of the feature with their proof line), key files (CONTEXT.md and plan.md of the feature and the files of the claimed cell). A given flag always wins. The answer lists what was filled and which of next-action, gotchas, ruled-out and standing-orders are still empty. The two kinds and their refusals stay. 3) The mark line in prompt_context.rs shows at the first prompt past the mark, and again each 20,000 tokens, kept by session in the inject cache; a count that falls below the last value (after a compaction) starts again. The line names the short command and the fields that only the agent can give. 4) Secret files: add deny rules to the Claude settings baseline and to .claude/settings.json: Read(**/.env), Read(**/.env.local), Read(**/.env.*.local), Read(**/.env.development), Read(**/.env.production), Read(**/.env.staging), Read(**/.env.test), Read(**/*.pem), Read(**/*.p12), Read(**/*.key), Read(**/id_rsa*). An example file such as .env.example gets no deny rule. A host that already has some rules keeps its own. The privacy guard stays. Say in the report which kind of onboard writes the rules. `allowed_then_denied` must not report these by mistake. 5) The handoff playbook says what the verb fills, in fewer words. Rules of this repo: write no code comment and leave the existing ones as they are; read the root LEADER.md for cargo; run `bee dev regen` with the program of this checkout when a rendered source changes, and restore .claude/skills changes that are not yours; write STE prose in docs. Add no test, limit or check layer (D11); change an existing test only when the text it asserts changes. Prove the behavior by driving the built program (`bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- hook ...` with a JSON payload on stdin) and put the input, output and exit code in the report. Update the knowledge page that owns the behavior in the same commit. MACHINE POLICY: never delete a folder, never `rm -rf`, clean up nothing. Commit one time on wt/better-hard-reminders with the trailer `cell: bhr-5`.",
  "must_haves": {
   "why": "The owner wants each hard reminder kept and made better.",
   "out_of_scope": [
    "a release",
    "a new test, limit or check layer",
    "the shorter LEADER.md",
    "the tester rule and the gates"
   ],
   "truths": [
    "A refused memory note prints a command that works as printed",
    "A handoff written with only --kind pause and --next-action holds phase, feature, tree, proof and key files",
    "The mark line does not repeat on each prompt",
    "An onboarded project denies a read of .env, also through cat"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/hooks/prompt_context.rs",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D12"
   ],
   "prohibitions": [
    "No guard becomes weaker than CONTEXT.md allows",
    "No kept test is skipped or made weaker"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_ratchet --test pointer_integrity --test rule_index_parity --test critical_signatures --test skill_command_refs --test agents_block_render_parity && bash scripts/own-profile.sh cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -- -D warnings"
 },
 {
  "id": "bhr-6",
  "feature": "better-hard-reminders",
  "title": "Consolidate this feature's knowledge and write its delivery",
  "lane": "high-risk",
  "role": "writer",
  "status": "open",
  "deps": [
   "bhr-1",
   "bhr-2",
   "bhr-3",
   "bhr-4",
   "bhr-5"
  ],
  "decisions": [
   "D1",
   "D2"
  ],
  "files": [
   "docs/knowledge/**",
   "docs/history/better-hard-reminders/delivery.md"
  ],
  "read_first": [
   "docs/history/better-hard-reminders/CONTEXT.md",
   "docs/history/better-hard-reminders/plan.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-one-fact-one-home"
  ],
  "regen_obligation_ack": "wave-barrier",
  "action": "Run `bee knowledge consolidate --feature better-hard-reminders`. Trim the changes that the cells wrote in docs/knowledge, never restate code, and write docs/history/better-hard-reminders/delivery.md with one line for each changed page and why. Confirm a page only when you read it against the code. Use STE and write no deferral word. One commit with the trailer `cell: bhr-6`.",
  "must_haves": {
   "why": "The owner wants each hard reminder kept and made better.",
   "out_of_scope": [
    "a release",
    "a new test, limit or check layer",
    "the shorter LEADER.md",
    "the tester rule and the gates"
   ],
   "truths": [
    "Each changed behavior has one home in docs/knowledge",
    "delivery.md lists each changed page"
   ],
   "artifacts": [
    {
     "path": "docs/history/better-hard-reminders/delivery.md",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D12"
   ],
   "prohibitions": [
    "No guard becomes weaker than CONTEXT.md allows",
    "No kept test is skipped or made weaker"
   ],
   "open_choices": []
  },
  "verify": ".bee/bin/bee knowledge check"
 },
 {
  "id": "bhr-7",
  "feature": "better-hard-reminders",
  "title": "Prove each reminder on the candidate",
  "lane": "high-risk",
  "role": "test",
  "status": "open",
  "deps": [
   "bhr-1",
   "bhr-2",
   "bhr-3",
   "bhr-4",
   "bhr-5",
   "bhr-6"
  ],
  "decisions": [
   "D1",
   "D3",
   "D4",
   "D5",
   "D6",
   "D7",
   "D8",
   "D9",
   "D10",
   "D11"
  ],
  "files": [
   "docs/history/better-hard-reminders/CONTEXT.md"
  ],
  "read_first": [
   "docs/history/better-hard-reminders/CONTEXT.md",
   "docs/history/better-hard-reminders/plan.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-prove-it-works"
  ],
  "regen_obligation_ack": "wave-barrier",
  "action": "You did not write the code. On the committed candidate run `bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- test --affected --base main` one time. Then use the program of this checkout in ONE throwaway onboarded repo under .bee/tmp that has a TypeScript file, a knowledge page that anchors it, and `no_code_comments: true`. Drive one real case for each truth of bhr-1 to bhr-5 with a hook payload or the real verb, and one case where each reminder must stay silent: a tool directive in TypeScript, a file with no page, a second read of the same file, a read with a range, a reply with plain evidence, a second prompt past the mark. For the secret rule: read `.env` with `cat` in a real `claude -p` session with the onboarded settings when that works from here; else report D10 as failed. Read the diff against main and name each line that makes a guard weaker than CONTEXT.md allows, and each new test, limit or check layer. Report each entry point as passed, failed, missing or skipped, and if a red is red on main too. Change no product code and write no test. MACHINE POLICY: remove no folder and clean up nothing.",
  "must_haves": {
   "why": "The owner wants each hard reminder kept and made better.",
   "out_of_scope": [
    "a release",
    "a new test, limit or check layer",
    "the shorter LEADER.md",
    "the tester rule and the gates"
   ],
   "truths": [
    "Each reminder fires in its case and is silent in the other case",
    "The affected tests are green",
    "No reminder is gone and no check layer is new"
   ],
   "artifacts": [
    {
     "path": "docs/history/better-hard-reminders/CONTEXT.md",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D12"
   ],
   "prohibitions": [
    "No guard becomes weaker than CONTEXT.md allows",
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
| bhr-1 | Make the comment guard run by the language of the project | see the JSON | — | A new comment in a .ts file of a project with the switch on is refused, and `// eslint-disable-next-line` and `// @ts-expect-error` are allowed | `bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test repository_text_rules --test knowledge_ratchet --test pointer_integrity && bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- devtools::comment_baseline && bash scripts/own-profile.sh cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` |
| bhr-2 | Grade each page and file pair, and let the reminder show it | see the JSON | bhr-1 | `bee knowledge check` gives the three states and no page is confirmed when an anchored file has a net change | `bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_ratchet --test pointer_integrity --test rule_index_parity --test critical_signatures --test skill_command_refs --test verb_doctrine_home --test agents_block_render_parity && bash scripts/own-profile.sh cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` |
| bhr-3 | Join the read guards and print an outline | see the JSON | bhr-2 | A refused read shows where each part of the file starts | `bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_ratchet --test pointer_integrity --test critical_signatures && bash scripts/own-profile.sh cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` |
| bhr-4 | Accept plain evidence at stop and give one message | see the JSON | bhr-3 | A reply that names an existing path:line or a command that ran passes without a Sources list | `bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test instruction_laws --test rule_index_parity --test agents_block_render_parity --test knowledge_ratchet --test pointer_integrity --test critical_signatures && bash scripts/own-profile.sh cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` |
| bhr-5 | Fill the handoff from state, print the note command, deny secret reads | see the JSON | bhr-4 | A refused memory note prints a command that works as printed | `bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_ratchet --test pointer_integrity --test rule_index_parity --test critical_signatures --test skill_command_refs --test agents_block_render_parity && bash scripts/own-profile.sh cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` |
| bhr-6 | Consolidate this feature's knowledge and write its delivery | see the JSON | bhr-1, bhr-2, bhr-3, bhr-4, bhr-5 | Each changed behavior has one home in docs/knowledge | `.bee/bin/bee knowledge check` |
| bhr-7 | Prove each reminder on the candidate | see the JSON | bhr-1, bhr-2, bhr-3, bhr-4, bhr-5, bhr-6 | Each reminder fires in its case and is silent in the other case | `bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- test --affected --base main` |

## Test matrix

| Criterion | Check |
|---|---|
| D3 | Pass when a comment in a `.ts` file gives exit 2 and `// @ts-expect-error` gives exit 0 |
| D4, D5 | Pass when a read of an anchored, changed file prints the page and the changed name, and the second read prints nothing |
| D6 | Pass when a cap that changes no named part gets no refusal of the door |
| D7 | Pass when a refused read prints line numbers and the text of a secret file is absent |
| D8 | Pass when a reply with an existing `path:line` ends the turn and one with a missing file is blocked |
| D9 | Pass when `bee state handoff write --kind pause --next-action x` stores feature, phase, tree and key files |
| D10 | Pass when the onboarded settings hold `Read(**/.env)` in `permissions.deny` |

## Open Questions

(none for these cells)

## Out of scope

A release, the shorter LEADER.md, the skills, fewer hook processes, the tester rule and the gates.
