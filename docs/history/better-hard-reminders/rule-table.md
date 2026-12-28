# Rule table and trust-grade proposal

Request: sup-20261228-0fcd. State: waits for the owner. No code, prompt or hook is changed.

The guide is <https://code.claude.com/docs/en/best-practices>. It asks two questions of each rule:

- **Q1**: can the agent find it in the repo, and would it look? If yes to both, leave the rule out.
- **Q2**: may the rule have no exception? If yes, it belongs in a hook, a deny rule or a refusal of the CLI.

## Scope of the reading

- Read in full: `LEADER.md` in `.bee/`, `leader-detail.md`, the root `LEADER.md`, the worker brief, and the source of the hard reminders.
- Read as refusal texts only: the other guards.
- Not read line by line: the skill bodies. Part 5 judges each skill by its description, its start mode and the rules it cites. Step 7 of the plan reads the bodies.

## Part 1. Facts that change the plan

| # | Fact | Evidence |
|---|---|---|
| F1 | The comment guard is **off** in this repo. Commit `1f0fdda94` switched it on (2026-09-22). The automatic bookkeeping commit `3c3e67129` removed the key (2026-10-02). No decision asks for that. | `git log -S no_code_comments -- .bee/config.json`; a dry run of the hook with a `#` line in `scripts/zz-dry.sh` gave exit 0 |
| F2 | The comment guard knows only Rust, shell and Python, and only folders of this repo. In a TypeScript project it refuses nothing. | `packages/bee-rs/crates/bee/src/comments.rs`, `CODE_ROOTS`, `under_code_root`, `code_lang` |
| F3 | There is **no** done/green check at stop. The stop hook checks citations, words of agreement, named principles and the opened playbook. "done/green" is one line of prose in `AGENTS.md`. | `hooks/session_close/claims.rs`, `citations.rs` |
| F4 | The trust grade already follows the anchored files through git. The result is still useless: **0 of 160** area pages are `confirmed`, 128 are `suspect`, 32 are `unverified`. | `bee knowledge check --json` |
| F5 | The door that asks for a page update at a cap is escaped. In December 349 of 413 capped cells used `--sync-ack`; in August it was 73 of 640. | `trace.sync_ack` in `.bee/cells` |
| F6 | `cat .env` through Bash passes. `Read .env` is refused. | dry run of `bee hook write-guard`: exit 0 and exit 2 |
| F7 | The largest group of write-guard refusals in 8 days is not a hard reminder. It is a shell path the guard cannot resolve: a `cd` before a write (about 40) or a `$VAR` (about 29). | `.bee/logs/errors.jsonl`, 2026-12-20 to 2026-12-28 |
| F8 | A Bash call starts 5 bee processes: 3 before and 2 after. A Read starts 4. One process takes about 9 ms, so the cost is small. | `.claude/settings.json`; 10 runs of `bee hook activity` in 0.085 s |
| F9 | `green:live` and the cell judge are still in the binary. The command groups `bee verify`, `bee verdict` and `bee nav` are the removed ones. | `verbs/cells/finish_support.rs`, `handlers_close.rs`; decision of 2026-12-27 |

## Part 2. The hard reminders: keep all, make each one better

Each row is a hook today and stays a hook.

| # | Reminder | Where it lives | Copies of the text | Find it / would look | No exception | Proposal |
|---|---|---|---|---|---|---|
| H1 | Comment guard | `write_guard/main.rs`, `comments.rs` | `LEADER.md`, `leader-detail.md`, worker brief, `bee-comment-review`, 2 knowledge pages | no | yes | Keep. Switch it on again (F1). Take the code folders and languages from the project (F2). Two-line refusal: the line, and the page that takes the why. An automatic commit must not drop the key. |
| H2 | Knowledge before code | `write_guard/knowledge_first.rs` | `LEADER.md`, `leader-detail.md`, session preamble, 2 knowledge pages | yes / no | no, it only informs | Keep. The hook does the lookup and names at most two pages for the file, with the state of that file (Part 6). One time for each file in a session, not one time for each turn. Silent when no page names the file. |
| H3 | Leader read cap | `write_guard/leader_read.rs` (400 lines) | second guard `check_read_size_denial` in `hook_local.rs` (800 lines) | no | yes | Keep. One guard, one limit for each role. The refusal prints an outline: name and line of each top item. |
| H4 | Multi-file `cat` guard | `write_guard/leader_read.rs` | same as H3 | no | yes | Keep as part of H3. The refusal names the lines of each file. |
| H5 | Memory-note rule | `write_guard/memory_note.rs`, again at stop | `LEADER.md`, `leader-detail.md`, `bee-capturing`, `bee-reflect` | no | yes | Keep. The refusal prints one complete command that sends the feedback to beehive, with the text of the note in it. |
| H6 | Citation check | `session_close/citations.rs`, `claims.rs` | `LEADER.md`, `leader-detail.md`, `routing-and-contracts.md` | no | yes for a false source | Keep the two checks: the file exists, the command ran. Accept `path:line` or a command in plain prose as evidence. |
| H7 | Wording check at stop | `session_close/claims.rs`, `owner_ask_net.rs` | `LEADER.md` | no | no | Keep. Give one message for all findings of a turn, not one for each. Do not add a done/green check: it is new (F3), and the decision of 2026-12-27 allows no new check. |
| H8 | Handoff mark line | `prompt_context.rs`, `compute_handoff_warning` | `handoff.md`, `bee-hive` and its references, `bee-swarming`, worker brief | no | no | Keep. `bee state handoff write` fills phase, feature, mode, tree, last capped cells with proof, and key files from state. The agent writes only the next action, traps, rejected paths and standing orders. Show the line one time for each 20k tokens, not on each prompt. |

## Part 3. `LEADER.md` and `leader-detail.md`

Each section of `leader-detail.md` is the second half of a row here and takes the same path. The file goes when the rows are moved. "Line" means one guideline line in the new `LEADER.md`.

| # | Rule | Copies | Find it / would look | No exception | Proposal |
|---|---|---|---|---|---|
| L1 | Index of playbooks | none | no | no | Line list, shorter |
| L2 | Lifecycle, sizes, flows | `bee-hive` | yes / yes, by skill | no | Drop as a repeat |
| L3 | `agents-review-user-invoked` | `bee-hive`, `bee-herding`, 3 references | no | yes | Line; user-only start of `bee-reviewing` |
| L4 | No source edit before the gate | gate guard, intake guard | no | yes | Keep as hook; text goes |
| L5 | `agents-gates-never-self-approved` | `AGENTS.md`, `bee-herding`, `gates-and-delegation.md` | no | yes | Keep the `AGENTS.md` line and the CLI refusal; copies go |
| L6 | State only through the CLI | `AGENTS.md`, write guard | no | yes | Keep as hook and `AGENTS.md` line; copy goes |
| L7 | Form of `bee decisions log` | refusal of the CLI | yes / yes, by refusal | yes | Move to `bee-capturing` |
| L8 | `agents-worktree-first` | hook, 5 skill files, 2 pages | no | yes | Keep as hook; line |
| L9 | Boundary rules and form rules | `gates-and-delegation.md` | no | no | Line |
| L10 | Answer to a spoken rule id | rule index page | no | no | Move to the rule index page |
| L11 | `agents-name-applied-principles` | `routing-and-contracts.md`, stop hook | no | no | Part of H7; move the text to `bee-hive` |
| L12 | Act, do not ask | principle `never-block-on-the-human` | no | no | Line |
| L13 | A question is a question | none | no | no | Line |
| L14 | Start a session | session preamble, `bee-hive` | yes / yes | no | Drop as a repeat |
| L15 | Nine task classes | `bee-planning` playbooks | yes / no | no | Move to `bee-hive` |
| L16 | Leader triages each PBI | 1 page | no | no | Move to `bee-shaping` |
| L17 | Trigger index | skill descriptions | yes / yes | no | Drop as a repeat |
| L18 | `WORKSPACE_PROTOCOL.md` | `bee-hive` | yes / no | no | Drop as a repeat |
| L19 | `agents-knowledge-before-code` | H2 | - | - | H2 carries it; line |
| L20 | `agents-proof-at-cap` | 9 skill files, 2 playbooks, 4 pages | no | yes at merge | Line with the one check command; details move to `bee-swarming` |
| L21 | Deep run, test map | `bee-deep-verify`, config reference | yes / yes | no | Move to `bee-deep-verify` |
| L22 | `agents-never-build-on-red` | cap refusal, 4 skill files | no | yes | Keep the refusal; line |
| L23 | Triage line at task start | `scout-and-ticks.md` | no | no | Move to `bee-planning` |
| L24 | Citations, `[unverified]` | H6 | - | - | H6 carries it; line |
| L25 | Agree only after the check | H7 | - | - | H7 carries it; same line as L24 |
| L26 | Conflict of user and code | `routing-and-contracts.md` | no | no | Line |
| L27 | Cheapest proof first | worker brief | yes / yes | no | Drop as a repeat |
| L28 | Report what is missing or skipped | `AGENTS.md`, worker brief | no | no | Keep the `AGENTS.md` line; copies go |
| L29 | Parallel work, fan out | `bee-swarming`, `bee-fanout` | yes / yes, by skill | no | Move to `bee-swarming` |
| L30 | One dispatch door | `AGENTS.md`, `CLAUDE.md`, preamble, model-guard | no | yes | Keep as hook and `AGENTS.md` line; 2 copies go |
| L31 | `--claim`, waves, reroute, reservations | refusals of the CLI | yes / yes, by refusal | yes | Move to `bee-swarming` |
| L32 | Hat wave | `gates-and-delegation.md` | no | no | Move to `bee-planning` |
| L33 | `agents-never-zero-execution-workers` | `gates-and-delegation.md`, 2 pages | no | the owner decides | Keep unchanged now. The plan brings a new text to the owner as its own question (step 4). |
| L34 | Watch a worker by its status | `bee-swarming` | no | no | Move to `bee-swarming` |
| L35 | Work of another project | hook, `cross-project.md` | no | yes | Keep as hook; the refusal names the playbook |
| L36 | Supervisor opened the session | project supervisor playbook | no | yes | The session-start hook prints it only when `BEE_LEAD_CORR` is set |
| L37 | CLI before MCP | playbook | no | no | Keep the playbook; line in the index |
| L38 | `agents-capture-line-at-close` | `bee-capturing`, `bee-hive`, 1 reference | no | no | Line; details stay in `bee-capturing` |
| L39 | `agents-feedback-changes-framework` | H5 | - | - | H5 carries it; line |
| L40 | `agents-reply-in-owner-language` | root `LEADER.md` | no | no | Line |
| L41 | `agents-one-next-action`, ticks | `routing-and-contracts.md` | no | no | Line; tick forms stay in the reference |
| L42 | Mark a wait on the human | stop hook sets a mark by itself | no | no | Move to `bee-hive` |
| L43 | `agents-hold-handed-out-work` | none | no | no | Line, only where `waggledance` is on PATH |
| L44 | Pre-send check, plain replies | `routing-and-contracts.md` | no | no | One line for both |
| L45 | Group calls, no second run | none | no | no | Line |
| L46 | `agents-one-commit-per-cell` | worker brief, `worker-details.md` | no | yes | Keep in the worker brief and the cap refusal; leader copy goes |
| L47 | `agents-no-code-comments` | H1 | - | - | H1 carries it; line |
| L48 | Record a mistake at once | `AGENTS.md`, `bee-reflect` | no | no | Keep the `AGENTS.md` line; form moves to `bee-capturing` |
| L49 | Clean end of work | stop hook | no | no | Keep as hook; text goes |
| L50 | Privacy marker | privacy guard | no | yes | Keep as hook; the refusal says to ask the user |
| L51 | Deep contracts pointers | skill descriptions | yes / yes | no | Drop as a repeat |

Root `LEADER.md` (this repo only): release, report to waggledance, STE and the build traps are not visible in code. Keep them. Move the release steps to a user-only release skill, because a release has side effects.

Playbooks: `multi-session.md`, `cross-project.md`, `bee-defects.md`, `cli-before-mcp.md` stay and load on demand. `supervisor.md` and `project-supervisor.md` load only for that role; about half of each is the same text, so one shared base is possible. `verb-shapes.md` is a list of refusals: each line moves into the refusal it describes, then the file goes.

## Part 4. The other hooks

| # | Hook | No exception | Proposal |
|---|---|---|---|
| K1 | Write outside the worktree, shell path not resolved | yes | Keep. Resolve a `cd` to a literal path in place of a refusal (F7). |
| K2 | Reservations, shared checkout, parallel `git add` | yes | Keep |
| K3 | Gate, intake, worktree-first | yes | Keep |
| K4 | Cross-project, governed config | yes | Keep |
| K5 | Secret files | yes | Keep for Read. Add deny rules in settings for `.env` and other secret files, which also cover `cat` (F6). A script that opens the file is not covered. |
| K6 | Read-size guard, 800 lines | - | Merge into H3 |
| K7 | Vendored folders, scratch file shape, malware list | yes | Keep |
| K8 | CLI shape check | yes | Keep; it names the exact flag |
| K9 | Repair of `AskUserQuestion` | - | Settings deny that tool in Claude. Remove it from the Claude matcher only; no process is saved, so this is low value. |
| K10 | Worker guards: full suite, outward acts, read-only run | yes | Keep |
| K11 | Model guard | no for a read or web agent | Use the configured default model in place of a refusal. Keep the refusal for a cell worker. |
| K12 | Stop: claimed cell, open approval, unmet merge | yes | Keep |
| K13 | Stop: capture queue, new decision, decision review | no | Three messages become one line. |
| K14 | `chain-nudge`, `state-sync`, `tools-logger`, `activity` | - | No rule for the agent. Join `write-guard`, `worker-guard` and `activity` in one process for each event. |
| K15 | Prompt: state line, intent line, supervisor note | no | Keep; each one is state the agent cannot see |

## Part 5. The skills

`user` means the skill has `disable-model-invocation: true` today.

| Group | Skills | Proposal |
|---|---|---|
| Already `user` | `bee-curating`, `bee-deep-verify`, `bee-eval-upkeep`, `bee-formal-upkeep`, `bee-formal-verifying`, `bee-knowledge-setup`, `bee-knowledge-upkeep`, `bee-reflect`, `bee-verify-upkeep`, `bee-verifying` | Keep. `bee-verifying` and `bee-verify-upkeep` need a check against the removal of `bee verify`. |
| Side effects, the agent may start them | `bee-deploying`, `bee-evolving`, `bee-herding`, `bee-reviewing` | Make them `user`. First prove that the unattended loop of `bee-herding` and the draft entry of `bee-evolving` still start. |
| Core chain | `bee-hive`, `bee-shaping`, `bee-planning`, `bee-swarming`, `bee-capturing` | Keep. They take the moved rows of Part 3. `bee-hive` holds 6 rule citations and its references hold 1332 lines; remove the repeats first there. |
| Task skills | `bee-architect`, `bee-arena`, `bee-blast-radius`, `bee-comment-review`, `bee-design*`, `bee-fanout`, `bee-figure-it-out`, `bee-grooming`, `bee-herdr`, `bee-how`, `bee-interrogate`, `bee-recall`, `bee-researching`, `bee-show-me-your-work`, `bee-tdd`, `bee-teach`, `bee-technical-writing`, `bee-unslop`, `bee-wayfinding`, `bee-why`, `bee-writing-skills` | Keep; they load on demand. Read each body with Q1 in step 7. |
| Principles | 38 `bee-principle-*` | Keep; `bee orient` names them for a task |

## Part 6. Proposal for the trust grade

### The fault

The grade follows the files, but it is too coarse to use.

1. One commit to one anchored file makes the whole page `suspect`. A page has 4 anchors at the median and 68 at the maximum. `state.rs` is an anchor of 18 pages.
2. One stamp covers the page. A reader of one file cannot see whether that file changed.
3. The door at the cap asks for a new stamp too often, so agents escape it (F5). A page then stays `suspect` for good.
4. Of 188 pattern pages, 5 have anchors. A reminder cannot find the other 183 from a file.

### The change

1. **Grade each page and file pair**, not only the page. Compare the file at `verified_commit` with the file now. Three states:
   - `unchanged`: the content is the same.
   - `changed, not in a named part`: no changed line holds a name that the page puts in backticks.
   - `named part changed`: a changed line holds such a name. The names are printed.
2. **The page grade stays**, as the worst state of its files.
3. **A lost commit** (4 pages, after a squash or a rebase) falls back to the last commit on or before `verified_at`.
4. **The reminder H2 prints the pair**, for example:

   ```text
   bee: state.rs is explained in docs/knowledge/areas/workflow-state/gates.md (verified 2026-11-15).
   Since then the file changed in: read_state_brief, bypass_level. Trust the rest of the page; check these two.
   ```

   When more than two pages anchor the file, the pages with the fewest anchors come first.
5. **The door at the cap gets narrower.** It asks only when this cell changed a named part of an anchored file. Its text shows the page and the names, so one edit or one `bee knowledge confirm` ends it.
6. **No mass confirm.** A stamp that nobody checked is a false grade. Pages become good again when work touches them, and the reminder shows the most used pages first.

This adds no test, no limit and no check layer. It makes one existing grade finer and one existing door narrower.

### Dry run on the pages of today

| Measure | Result |
|---|---|
| Page and file pairs of the 128 `suspect` pages | 868 |
| `unchanged` | 202 (180 with no commit, 22 with no net change) |
| `changed, not in a named part` | 264 |
| `named part changed` | 402 |
| Pairs that are usable at once | 466 of 868, 54% |
| Whole pages with no named part changed | 28 of 128, 22% |
| Rust files that a page anchors | 217 of 293, 74% |
| Time of one `git log` for one file | about 10 ms |

### Limits of the proposal

- A name match is a sign, not proof. A change of behavior that touches no named word stays unseen. For that reason the middle state never prints `confirmed`.
- 100 of the 128 pages have a real change in a named part. Those pages stay weak until someone reads them.
- The dry run is a script in `.bee/tmp/sup0fcd/sim.py`, not product code.

## Part 7. What the owner decides

1. Approve Parts 2 to 5 as the work list, and the trust-grade change of Part 6.
2. With it, two corrections of the plan: the comment guard is switched on again and works in the languages of each project (F1, F2), and no done/green check is added (F3).

The tester rule (L33) and the two human stops come as two separate questions with their own text.
