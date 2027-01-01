---
type: bee.area
title: Hook Runtime — the token economy of injected context
description: "How bee saves host tokens when it does not own the host request: it controls only what it injects and what it prints. The session-start budget under the Claude Code inline limit, the fixed drop order and the Omitted line, the folded discovery maps, the session block scoped to the task, the short dispatch door, the capped orient promote blocker, the savings that were already in place, and the boundary that budgets bind generated payloads only."
timestamp: 2026-10-21
bee:
  id: hook-runtime-token-economy-of-injected-context
  lifecycle: active
  areas: [hook-runtime]
  required_context: [areas/hook-runtime/overview.md]
  decisions: ["token-thrift D1 (PREAMBLE_BUDGET_BYTES is 9500, below HOST_INLINE_LIMIT_CHARS 10,000)", token-thrift D2 (fixed drop order and one Omitted line that names each fetch path), token-thrift D3 (zero-frontier discovery maps fold into one count line), "token-thrift D4 (dispatch door prints one line per rendered target, roles in full)", "token-thrift D5 (orient promote blocker names at most 3 features, then +N more)", "691fcac4-14a8-40b1-8600-d720ebc47e6f (token-thrift D7: the preamble promote proposal line names at most 3 clear commands, then +N more)", token-thrift D6 (this concept), "8f63adb4-de70-424e-b082-1f4c5ec4b693 (budget-fence-removal D1: budgets bind generated payloads only, never authored instruction text)", lean-context D1 (prompt-context warns at handoff_context_tokens; token-spend-cuts D1 turned the line into a handoff directive with a 300000 default), token-spend-cuts D1 (handoff_context_tokens defaults to 300000; at or past it the prompt-context line tells the leader to hand off at the next clean stop; a green worktree merge ends its next action with the fresh-leader-session handoff), "token-spend-cuts D4 (lane_budget halves to tiny 4000, small 6000, standard 10000, high-risk 15000, default 10000; no docs/knowledge/index.md fallback in the learned-context block)", "token-spend-cuts D3 (every worker agent template in packages/bee/agents carries the read rule: rg -n first, then a Read range with offset and limit)", semantic-token-diet D7 (preamble trailer names bee orient for routing and bee status --json only for missing detail; Proof-per-change-type line removed), "semantic-token-diet D8 (herding brief renders # Proof command only for cell jobs)", "semantic-token-diet D9 (single-command help prints first sentence, flags, then remaining text under details:; heaviest descriptions drop decision ids and history narration)", reread-thrift D1 (a merge stores the merging session; feature start refuses a second feature in it with handoff_due unless --same-session carries a reason), "reread-thrift D2 (herding result --job prints a digest of at most 1500 characters; a report opens only on a red, a question or a blocked status)", "reread-thrift D3 (thin worker launches carry SLASH_COMMAND_TOOL_CHAR_BUDGET=1, --disable-slash-commands and --disallowedTools Agent; first call 20739 to 8887)", reread-thrift D4 (the worker cell prompt carries a search rule; a cell action names each function as path plus symbol), "reread-thrift D5 (packages/bee/LEADER.md cut from 21685 to 14915 bytes, detail moved to playbooks/leader-detail.md)", reread-thrift D6 (the fixed cell brief text cut from 15227 to 11413 bytes), handoff-mark-200k D1 (handoff_context_tokens defaults to 200000), "leader-context-thrift D1 (handoff_context_tokens defaults to 120000, down from 200000; the key, the directive line and the 0 switch stay)", "leader-context-thrift D2 (bee state handoff write carries six record fields: verified, tree, key files, gotchas, standing orders, ruled out)", leader-context-thrift D3 (a leader runs one cold-read probe of the handoff record before it releases the session), leader-context-thrift D4 (a leader session refuses an unranged Read of a file longer than leader_read_max_lines), leader-context-thrift D5 (bee dispatch prepare --prompt-out leaves the worker prompt in a file), leader-context-thrift D6 (bee report context measures leader context per call), "tool-call-thrift D1 (batching rule), D5 (one-call cell start), D6 (multi-file cat guard)", "parallel-session-unblock D2, D2a, D3 (context mark becomes a [handoff_due] door at claim, wave, and feature start; bee state handoff send dispatches the fresh leader)"]
  sources: [docs/history/parallel-session-unblock/CONTEXT.md, docs/history/leader-context-thrift/CONTEXT.md, docs/history/tool-call-thrift/CONTEXT.md, docs/history/token-thrift/CONTEXT.md, docs/history/token-thrift/reports/hat-wave-synthesis.md, "cell tt-1 (commit 3ca8a49fe, 2026-10-21)", "cell tt-2 (commit 646c14cff, 2026-10-21)", "cell tt-3 (commit 81f81b039, 2026-10-21)", "measured 2026-10-21: the session preamble on this repo was 11,041 to 11,161 bytes before tt-1", docs/history/lean-context/CONTEXT.md, cell lnc-1, docs/history/token-spend-cuts/CONTEXT.md, "token-spend-cuts cells tsc-1, tsc-2, tsc-4 (commits 5a9dae308, c4e633e93, 7674b3f4f, 2026-11-21)", docs/history/semantic-token-diet/CONTEXT.md, "semantic-token-diet cells stdi-1..stdi-6 (commits b519417c6, 66ca1f554, 73d8810d5, be207c310, c611721a7, 2026-11-16)"]
  authoritative_for: "hook-runtime: the size limits on injected session context and why they exist"
  anchors: [packages/bee-rs/crates/bee/src/hooks/prompt_context.rs, packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs, packages/bee-rs/crates/bee/src/hooks/session_init.rs, packages/bee-rs/crates/bee/src/hooks/model_guard.rs, packages/bee-rs/crates/bee/src/verbs/status_full/orient.rs, packages/bee-rs/crates/bee/src/verbs/fix_at.rs, packages/bee-rs/crates/bee/src/hooks/session_preamble/render.rs, packages/bee-rs/crates/bee/src/herding/mailbox.rs, packages/bee-rs/crates/bee/src/verbs/help.rs, packages/bee-rs/crates/bee/src/generated/registry_payload.json, packages/bee-rs/crates/bee/src/verbs/worktree/phases.rs, packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs, packages/bee-rs/crates/bee/src/herding/run.rs, packages/bee-rs/crates/bee/src/herding/claude_session.rs, packages/bee-rs/crates/bee/src/verbs/worktree/handlers.rs, packages/bee-rs/crates/bee/src/verbs/feature_group.rs, packages/bee-rs/crates/bee/src/herding.rs, packages/bee/prompts/worker-cell.md, packages/bee/LEADER.md, packages/bee-rs/crates/bee/src/hooks/write_guard/leader_read.rs, packages/bee-rs/crates/bee/src/hooks/write_guard/main.rs, packages/bee-rs/crates/bee/src/verbs/report_context.rs, packages/bee-rs/crates/bee/src/verbs/report_usage.rs, packages/bee-rs/crates/bee/src/hooks/session_close/perf.rs, packages/bee-rs/crates/bee/src/verbs/workflow_store/handoff.rs, packages/bee/playbooks/handoff.md, packages/bee-rs/crates/bee/src/verbs/state_group/sessions.rs, packages/bee-rs/crates/bee/src/verbs/next_step.rs, packages/bee-rs/crates/bee/src/hooks/compaction.rs, packages/bee-rs/crates/bee/src/hooks/session_preamble/store.rs]
  verified_at: 2026-12-18
  verified_commit: 2d1bfb38cf71c4ee609ab5965b60cb0401b622f4
---

# Hook Runtime — the token economy of injected context

Read when: the session preamble or a hook output grows near the host inline
limit, the handoff mark fires, or a change adds text that every session or
leader call carries.

bee runs inside a host: Claude Code, Codex or Pi. The host builds the request
to the model. bee cannot trim or drop history that is already in that request.
bee controls two things only: the text it injects, and the text its commands
print. So "save tokens" in bee means three things. Inject less. Keep each
injection small enough that the host shows it in full. Print less.

## Behaviors & Operations

**The host inline limit sets the budget.** Claude Code keeps hook output of
more than 10,000 characters out of the context. It saves that output to a
file and shows a 2 KB preview. Thus an injection over the limit costs tokens
and the agent still does not read most of it. Before this feature, the
session preamble on this repo was 11,041 to 11,161 bytes, and the old budget
was 14,336 bytes. The constant `HOST_INLINE_LIMIT_CHARS` (10,000) recorded the
host limit; it was removed on 2026-12-25. `PREAMBLE_BUDGET_BYTES` is 9500. The budget counts bytes. A byte
count is never smaller than the character count of the same text, so a
render under 9500 bytes is always under 10,000 characters. No automatic check
asserts that the budget stays below the limit since 2026-12-25.

**The budget binds the whole session-start stdout, on every runtime.** The
host counts all of the hook output, not only the preamble. The session-start
hook first computes the belt line and the intent anchor. It then subtracts
their bytes and their separators from the budget, and it gives the remainder
to `build_session_preamble_within`. A long anchor on a `resume` start thus
makes the preamble smaller; it never pushes the stdout over the limit. All
runtimes use the same builder, so the smallest host limit sets the budget
for all of them.

**Over budget, six optional sections drop in a fixed order.** The builder
assembles the full preamble. While the text is over budget, it removes one
whole section, in this order:

1. Recent decisions
2. Critical patterns (digest)
3. Command surface
4. Project map
5. Fix-at debt (`### Fix-at debt`, registered in `DROPPABLE` in `budget.rs`, mistake-loop-closed D6)
6. Policy ladder (`### Policy ladder`, registered in `DROPPABLE`, policy-ladder D8)

A dropped section takes its heading and its blank separator line with it. The
header, the state line, HANDOFF, the dispatch door, the knowledge context, the pointer
line and, with layer `backlog` on, the capture queue and the discovery maps never drop. When the six drops are not
sufficient, the builder stops and returns the text that remains. It never
cuts a section in the middle.

**One Omitted line names each fetch path.** When at least one section
dropped, one line goes before the closing trailer:
`### Omitted to fit the host limit: <section> → <fetch>; …`. Each entry names
its own fetch path, because one command does not carry all of them:

- Recent decisions → `.bee/bin/bee status --json`
- Critical patterns (digest) → `docs/knowledge/index.md`
- Command surface → `.bee/bin/bee --help --names`
- Project map → `docs/knowledge/index.md`
- Fix-at debt → `bee backlog fix-at next` (mistake-loop-closed D6)
- Policy ladder → `bee policy report` (policy-ladder D8)

`bee status --json` carries the recent decisions, but not the pattern digest
or the project map. A quiet repo that fits renders no Omitted line.

**The session block is scoped to the task of the session (scoped-leader-context D1).**
Read when: a debt, handoff, pattern or decision block is missing at session start, or you want to add a project-wide block.
The block is in every leader session, and most of it served no task of that session. `verbs::next_step::session_scope` is the one answer to "what is the task": a bound lane, a granted worktree record, or the only record of a repo with no lanes. A session with no id never adopts the lane of the one live session, because that hands one leader the task of another. A broken lane binding is not "no task": the block and the prompt line name the lane, so the fault is not hidden. Project-wide blocks sit behind preamble layer `backlog`, off by default, and their scans do not run while it is off, because a scan costs time at each start. One pointer line names the command for each hidden part. A new project-wide block goes under `backlog`, never in the default layers.

**The Fix-at debt block summarizes open fix-at groups when any exist (mistake-loop-closed D6).**
Inserted after the capture queue, `### Fix-at debt` shows the total open count,
per-layer counts (`check`, `architecture`, `rejudge`), recurred count, oldest
open age in days, and a `next` / `promote` pointer. It is registered in
`DROPPABLE` in `packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs`
with fetch target `bee backlog fix-at next` so it drops before core gates if
the preamble approaches `PREAMBLE_BUDGET_BYTES`.

**The Policy ladder block prints only when a proposal is open (policy-ladder D8).**
It follows Fix-at debt and shows the tighten, add and ready-to-loosen counts
from `verbs::policy::ladder(..).summary()`. An empty ladder prints nothing. The
ladder read costs one version-control log call, the revert scan, so keep any
second one out of the preamble.

**A note that holds only under a fact is printed only under that fact
(lean-prompt D4).** The session-start hook adds the supervisor note when
`BEE_LEAD_CORR` is set, and the `waggledance hold` note when `waggledance` is
on PATH, on every start source including `compact`. A supervisor board start
and a thin peer boot get neither, because neither reader leads work. The two
notes count against the preamble budget, so optional sections drop before the
whole output passes the host inline limit. A `waggledance` program inside this
project does not count as one on PATH.

**Discovery maps with no frontier ticket fold into one line.** A map with
frontier tickets keeps its own line. All maps with zero frontier tickets fold
into one count line: `### Open discovery map(s): <n> with no frontier ticket —
bee discovery list`. The count is the signal. A map with nothing to resume
is not an action, and one line per map was a list that grew with the store.

**The dispatch door prints the command and the role names (scoped-leader-context D3, which supersedes token-thrift D4).** A session with no task gets the command line only. The model per role and the sentence about the open role set are gone: the guard enforces both and its refusals list every configured role. The compaction re-inject reads the same function, so both surfaces print the same lines.

**The orient promote-proposal blocker names at most three features.** The
blocker names three features with their clear commands, then `+N more`. The
count stays the total. Three or fewer features render the same bytes as
before. Before, the line named every feature (74 on this repo). The
preamble's `### Unapplied promote proposal(s)` line has the same cap: it keeps
the count and the newest path, names at most 3
<!-- bee:not-a-deferral: names the clear command, promises no later action -->
`bee deferred-queue complete`
<!-- /bee:not-a-deferral -->
clear commands, then `; +N more` (token-thrift D7).

**Already in place, before this feature:**

- The per-turn reminder is deduped by hash. `should_inject` in
  `packages/bee-rs/crates/bee/src/hooks/prompt_context.rs` injects again only when the hash changes, or when
  30 minutes (`INJECT_INTERVAL_MS`) have passed since the last injection.
- Per-turn text is appended. It never edits earlier text, so the cached
  prefix of the host request stays the same.
- Each cell runs in a fresh dispatched worker. A worker starts with the brief
  of its cell, not with the history of the session that dispatched it.

**The prompt-context hook tells the leader to hand off once the context passes the mark (token-spend-cuts D1).**
On UserPromptSubmit, the prompt-context hook reads the payload's `transcript_path`
and takes the latest request context (input + cache read + cache creation tokens,
as statusline `context_and_turns` computes it). When that value is at or above
`handoff_context_tokens` from `.bee/config.json` (integer; absent or not a number
means 120000 (leader-context-thrift D1 lowered it from 200000); 0 turns the check off), the injected context carries exactly one extra line:
`context <N>k tokens (mark <T>k): hand off at the next clean stop (a capped cell or a merged worktree), then continue in this session.`, then the short write command and the fields that only the agent can give.
The line shows at the first prompt at or past the mark, then one time for each 20000 tokens more (better-hard-reminders D9): on each prompt it was noise that the agent read past. The last shown count is kept by session in the inject cache. A count below it means a compaction, so the steps start again. A linked worktree session gets no line, because the hook delegates there before the plan.
The line is a directive, not advice: the leader writes the handoff record at the next clean stop, never mid-cell, and keeps working in the same session (`own-project-handoff` D2; before it, the line sent the leader to a new session, now superseded).
It replaced the context-mark-advisory line `keep working; hand off only on the user's word or at feature close`
and the 150000 default, because two survey-platform leader sessions ran about 4.5 hours with
12 merges each and peaked at 556k and 425k tokens, and 65 percent of spend was cache read.
A green `bee worktree merge` ends its next action with the same handoff:
`Merged into main at <sha>; capture what settled, then bee close --feature <feature>, then write the handoff and continue in this session.`
The uat merge variant is unchanged.
Below the mark, with no `transcript_path`, or with an unreadable or usage-free
transcript, nothing is added and the hook never fails or slows the turn.

- **Context mark (`own-project-handoff` D2; supersedes the `parallel-session-unblock` D2, D2a, D3 door).** The PreToolUse Bash hook still records `context: { tokens, measured_at }` on the session record for bee verbs, and only the prompt line above reads it. Past `handoff_context_tokens` nothing refuses: no claim, wave or `feature start` returns `[handoff_due]`, and `bee state handoff send` always refuses and names `bee state handoff write`. The leader writes the handoff record with `bee state handoff write` at the next clean stop and continues in the same session. The rejected option kept a waggledance door that dispatched a fresh leader (`own-project-handoff` D1, option A, and the owner's choice of B on 2026-12-13). A session with no context record is never reminded, and no test covers that path yet.

**Leader context thrift: the leader's own context stays small (leader-context-thrift D1 to D6).**
Read when: a leader session passes the handoff mark, a handoff record loses what the next leader needs, a leader Read is refused, or a dispatch output floods the leader context.
The leader was 90.1 percent of weighted cost across 207 leader sessions, because each call re-reads the whole context: the mean was 208k per call and cache read was 81 percent of leader cost. The numbers come from one transcript sample on 2026-11-21; weights for cost share are assumed list ratios.

- Default mark (D1). `handoff_context_tokens` defaults to 120000 (`DEFAULT_HANDOFF_MARK` in `hooks/prompt_context.rs`), replacing the 200000 default of handoff-mark-200k D1, which had replaced the 300000 of token-spend-cuts D1. A replay with a reset at the mark cut 47 percent of leader input at 200k and 64 percent at 120k; both are upper bounds, because the successor is assumed to re-read nothing. The key, the directive line, the clean-stop rule and the 0 switch are unchanged.
- Handoff record (D2). `bee state handoff write` takes six fields on both kinds: `--verified`, `--tree`, `--key-files`, `--gotchas`, `--standing-orders` and `--ruled-out`. `bee state handoff show` and the preamble HANDOFF block print each present field on its own line, capped at 300 characters; an absent field adds nothing. The fields hold what a fresh leader otherwise re-derives by reading.
- Cold-read probe (D3). After the write and before the release, the leader dispatches one read-role gather whose brief holds only the `bee state handoff show` output and asks for the next action and the ruled-out paths. A miss means the record is thin: rewrite it and probe once more. The probe tests the record with a reader that holds no session history, the same position the successor starts in.
- Leader read cap (D4). In a leader session the PreToolUse guard refuses a Read with no limit on a file longer than `leader_read_max_lines` (default 400, 0 turns it off), and a Bash command whose only segment is `cat` of one such file. A `cat` of two or more files is refused when their summed line count passes the same limit (tool-call-thrift D6). The refusal names offset plus limit and a read gather through `bee dispatch prepare`. Workers, short files and ranged reads pass. File and search results were about 40 percent of attributed leader re-read, so the cap sends the large ones to a worker whose context ends with the job.
- Prompt file (D5). `bee dispatch prepare --prompt-out <path>` writes the prompt to the path on the herding and cli-exec arms, drops payload stdin and returns a command that reads `--task-file <path>`. `prompt_sha256` is unchanged and the Agent arm ignores the flag. Worker briefs were 31 percent of the leader's Write arguments, and each one stayed in the leader context for each call after it.
- Measurement (D6). `bee report context --since <iso>` prints, for leader sessions (transcripts no mailbox job claims), the session count, the calls, the mean and p90 context per call, and the input share above the handoff mark. For handoff-started sessions it adds the count of `cells reopen` and `mailbox reflect` commands in their first 40 calls. `--json` prints the same fields. Run it before and after a change to the mark: the tool errors of a leader fall with context size only because guard refusals and user denials come early in a session, so the counts show a warm-up cost, not reasoning quality.

**Tool call thrift: fewer calls, and less text per call (tool-call-thrift D1, D5, D6).**
Read when: a leader session makes many short calls, starts a cell in several steps, or reads files one `cat` at a time.
Cost is calls, not words: each call re-reads the whole session, and cache read was 77 percent of weighted leader cost. The numbers are one sample of six leader transcripts on 2026-11-21: 1023 tool calls in 828 tool turns, and only 135 turns (16 percent) ran more than one tool. Bee bookkeeping verbs were about 270 calls (26 percent), and 109 help reads cost 2.9k chars each.

- Batching rule (D1). The Work section of `packages/bee/LEADER.md` says independent commands go in one call. The rule is doctrine; no guard enforces it.
- One call starts a cell (D5). The doctrine names `bee dispatch prepare` with `--claim` for one cell and `bee dispatch wave` for a wave. A separate claim and reserve before prepare is the pattern it replaces. The fold already existed, so no verb was added.
- Multi-file cat guard (D6). The leader read cap above also refuses the bare multi-file `cat`. One-file, ranged and piped reads, workers and the 0 switch are unchanged.
- The help half of this feature, the `--brief` card, the refusals that carry it and the preamble line, lives in `areas/rust-runtime/command-surface.md`.

**The worker brief's learned-context block is smaller and never falls back to the knowledge index (token-spend-cuts D4).**
`lane_budget` in `verbs/drivers/prepare.rs` caps the knowledge pack by lane:
tiny 4000, small 6000, standard 10000, high-risk 15000, and 10000 for any other or absent lane.
These halved the old 8000 to 30000 range. When the manifest ranks no concept for the
cell, `bundle_learned_lines` returns an empty list; it no longer lists `docs/knowledge/index.md`,
which survey-platform workers were handed 31 times and read 0 times. Workers still
reach knowledge through `bee knowledge search`. The knowledge A/B holdout is unchanged.

**The preamble trailer points routing at `bee orient` (semantic-token-diet D7).**
The closing `TRAILER_LINE` reads: `Everything above is already read — do not
re-fetch it. Run .bee/bin/bee orient when you route work (claim, plan, change
phase).` The `status --json` clause left with scoped-leader-context D1,
because the pointer line now says where the rest is. It drops the sentences `Never hand bee commands to the user.` and
`Route via bee-hive.` because `LEADER.md` already holds them. The preamble
also drops the `Proof-per-change-type` line because `agents-proof-at-cap`
already owns that rule.

**A herding brief renders `# Proof command` only for a cell job (semantic-token-diet D8).**
`render_brief` in `packages/bee-rs/crates/bee/src/herding/mailbox.rs` emits
`# Proof command` only when `spec.cell_id` is `Some`. A non-cell job such as a
reviewer or advisor has no cell verify to prove, so printing the project test
command added noise to its brief.

**Every worker agent template carries one read rule (token-spend-cuts D3).**
Each template in `packages/bee/agents` (`bee-worker`, `bee-comb`, `bee-guard`,
`bee-forager`, `bee-scout`, `bee-elder`) tells its agent to locate with `rg -n`
first, then Read a range with offset and limit, never to dump a file with
`cat`, `head`, `tail` or `sed`, and to read a whole file only when the work
edits most of it or it is short. The rule sits in the template because a
template reaches every project that installs bee. Find the rule with
`rg -n "Read rule"` in that directory.

**Reread thrift: the leader and its workers stop re-reading what they never use.**
Read when: a leader session grows past the mark, a worker's first call is heavy, or a brief, a report or a search floods a context.
Each rule below came from one measured session of 103.4M tokens, where the leader read its own context again on 334 calls.

- Thin worker switches (reread-thrift D3). A thin worker launch gets `SLASH_COMMAND_TOOL_CHAR_BUDGET=1` with `THIN_PEER_CLAUDE_ENV`. Where bee builds the claude argument list, it also adds `--disable-slash-commands` and `--disallowedTools Agent`. The first-call context was 20739 tokens, 14803 with the env switch, and 8887 with all three. A switch stays only when it cuts at least 2000 tokens. A paseo worker gets the env switch alone, because `paseo run` passes only `--env`. The SessionStart, PreToolUse and Stop hooks still fire.
- Handoff door (reread-thrift D1, superseded by `own-project-handoff` D3). A merge stores the merging session. `bee feature start` no longer refuses a second feature in that session: it opens the feature and writes a `handoff-waived` audit row with the note `own-project session`. The flags `--handoff-task` and `--same-session` are gone. A caller with no session id writes no row. The `handoff-waived` audit row is written after the worktree and lane exist, so a refused or failed start leaves no row. A failed merger record write warns on stderr and does not fail the merge.
- Result digest (reread-thrift D2). `bee herding result --job <id>` prints at most 1500 characters of the result file and never the report body. The leader opens a report only on a red, a question or a blocked status, and starts a diff review with the stat view.
- Search rule (reread-thrift D4). The worker cell prompt says to locate with `rg -l`, or one `rg -n` on a named path, to bound every search output, and then to read a range with offset and limit. A cell action names each function it changes as path plus symbol. `rg` and `fd` output was 41 percent of worker tool output.
- LEADER.md size limit (reread-thrift D5). `packages/bee/LEADER.md` went from 21685 to 14915 bytes against a limit of 15000. No test holds that limit, and the file has grown past it: 15292 bytes on 2026-11-26, 17221 bytes on 2026-12-01. Since lean-prompt D1 and D2 (2026-12) the file holds about 100 lines: each rule marker stays with its boundary sentence, and the detail sits in the skill reference or playbook that uses it.
- Brief size cut (reread-thrift D6). The fixed text of a cell brief went from 15227 to 11413 bytes, a cut of 25 percent, measured on one rendered cell brief before and after. Every result field and status the parser accepts is still named.

**Single-command help prints flags before details (semantic-token-diet D9).**
For a single command, `render_help_text` in
`packages/bee-rs/crates/bee/src/verbs/help.rs` prints the invoke line, the first
sentence of `description`, the `flags:` block, and then any remaining text
under `details:`. Multi-command help (`--all`) keeps its existing layout. The
heaviest descriptions in `registry_payload.json` drop decision IDs and history
narration while keeping every current behavior; `herding control-loop` help
names all five roles (`dispatch`, `merge`, `route`, `supervisor`, `broker`).

## Business Rules

- R1 — A byte budget on an injected payload stays below the smallest host
  inline limit. Keep `PREAMBLE_BUDGET_BYTES` below the host limit of 10,000
  characters (token-thrift D1). The test that pinned it was removed on 2026-12-25.
- R2 — A cap must hold for any store. A section that grows with the store
  either drops whole in the fixed order, folds into a count, or names a fixed
  number of items and then `+N more` (token-thrift D2, D3, D5, D7).
- R3 — A dropped section is never silent. The Omitted line names it and the
  path that fetches it again (token-thrift D2).
- R4 — Budgets bind generated payloads only: the preamble, the door, the
  orient blockers. They never bind authored instruction text, such as skills
  or AGENTS.md (decision 8f63adb4-de70-424e-b082-1f4c5ec4b693,
  budget-fence-removal D1).

## Edge Cases Settled

- When the sections that never drop are over budget alone, the stdout stays
  over budget. The builder drops every optional section (`DROPPABLE` now holds
  six) and returns. Cell tt-1 first measured the pathological fixture with
  the four sections it had then removed, and the result was under 9500 bytes.
  A live render on this repo then measured 11,444 bytes with those four
  sections gone, because the promote
  proposal line carried 74 clear commands. D7 capped that line.

## Out of Scope

- Trimming or dropping host history. The host owns the request.
- Wait timing tuned to the cache TTL. The host owns its wakeup tool, and the
  TTL is different for each host and plan.
- Byte budgets on skills or AGENTS.md. Decision 8f63adb4 forbids them.

## Open Gaps

- The compact capsule (`build_compact_capsule_with_runtime`) has no budget
  yet. It is a separate path, and nobody measured it over the limit.

## Pointers (implementation)

- Budget, drop order and Omitted line:
  `packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs`
  (`PREAMBLE_BUDGET_BYTES`, `DROPPABLE`,
  `fit_blocks`, `compose_with_drops`, `build_session_preamble_within`,
  `open_maps_lines`). The stdout budget: `compose_output_budgeted` in
  `packages/bee-rs/crates/bee/src/hooks/session_init.rs`. Tests:
  the removed `session_preamble` unit tests
  (`the_preamble_stays_inside_its_budget_however_big_the_store_gets`; removed, and no automatic check covers it).
- Grouped dispatch door: `dispatch_door_lines` in
  `packages/bee-rs/crates/bee/src/hooks/model_guard.rs`. Tests:
  `the_door_prints_one_line_per_target`,
  `dispatch_door_groups_all_18_roles_by_target_in_full` (both removed; no automatic check covers the door).
- Reminder dedupe: `should_inject` and `INJECT_INTERVAL_MS` in
  `packages/bee-rs/crates/bee/src/hooks/prompt_context.rs`. Test:
  `should_inject_dedup_rules` (removed; no automatic check covers it).
- Orient promote blocker cap: `PROMOTE_PROPOSALS_SHOWN` in
  `packages/bee-rs/crates/bee/src/verbs/status_full/orient.rs`.
- Preamble promote proposal line cap: `promote_proposal_lines` and
  `PROMOTE_CLEAR_COMMANDS_SHOWN` in
  `packages/bee-rs/crates/bee/src/hooks/session_preamble/render.rs`.
- Handoff context warning: `compute_handoff_warning` and
  `handoff_context_tokens` in
  `packages/bee-rs/crates/bee/src/hooks/prompt_context.rs`. Tests:
  `transcript_past_handoff_mark_carries_warning_line`,
  `transcript_below_handoff_mark_adds_no_line`,
  `handoff_context_tokens_zero_adds_no_line_at_any_size`,
  `missing_or_unreadable_transcript_adds_no_line_and_exits_zero`.
  These four were removed; no automatic check covers the warning now.
  The green merge next action lives in
  `packages/bee-rs/crates/bee/src/verbs/worktree/phases.rs`. Its
  contract tests were removed on 2026-12-25; no automatic check covers it now.
- Knowledge pack budget: `lane_budget` and `bundle_learned_lines` in
  `packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs`. Its
  contract tests were removed on 2026-12-25; no automatic check covers it now.
- Preamble trailer: `TRAILER_LINE` in
  `packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs`
  (semantic-token-diet D7).
- Cell-only proof command in herding briefs: `render_brief` in
  `packages/bee-rs/crates/bee/src/herding/mailbox.rs`
  (semantic-token-diet D8).
- Flags-before-details single-command help: `render_help_text` in
  `packages/bee-rs/crates/bee/src/verbs/help.rs` and command descriptions in
  `packages/bee-rs/crates/bee/src/generated/registry_payload.json`
  (semantic-token-diet D9).
- Reread thrift: thin worker env in `THIN_PEER_CLAUDE_ENV` and `thin_peer_env` in
  `packages/bee-rs/crates/bee/src/herding/run.rs`; the argument list in `spawn_argv` in
  `packages/bee-rs/crates/bee/src/herding/claude_session.rs` and the thin pane flags
  (`THIN_CLAUDE_FLAGS`, appended to the pane argv) in
  `packages/bee-rs/crates/bee/src/herding/run.rs`; the merge session in
  `merge_text_lines` in `packages/bee-rs/crates/bee/src/verbs/worktree/handlers.rs`
  and the merged-session waiver in `run_start` in
  `packages/bee-rs/crates/bee/src/verbs/feature_group.rs`; the digest in
  `envelope_result` in `packages/bee-rs/crates/bee/src/herding.rs`; the brief in
  `render_brief` in `packages/bee-rs/crates/bee/src/herding/mailbox.rs` and
  `packages/bee/prompts/worker-cell.md`. Find the numbers again with
  `bee report usage` on a session and `claude -p` with the thin env.
- Worker read rule: `packages/bee/agents/bee-worker.md.tmpl` and its five
  sibling templates in `packages/bee/agents` (token-spend-cuts D3).
- Leader context thrift: the default mark in `compute_handoff_warning` in
  `packages/bee-rs/crates/bee/src/hooks/prompt_context.rs` and the rule text in
  `packages/bee/playbooks/handoff.md`; the record fields in `write_mailbox_handoff` in
  `packages/bee-rs/crates/bee/src/verbs/workflow_store/handoff.rs` and the block in
  `handoff_block_lines` in `packages/bee-rs/crates/bee/src/hooks/session_preamble/render.rs`;
  the read cap in `packages/bee-rs/crates/bee/src/hooks/write_guard/leader_read.rs`, reached
  from `packages/bee-rs/crates/bee/src/hooks/write_guard/main.rs`; the prompt file in
  `packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs`; the report in
  `packages/bee-rs/crates/bee/src/verbs/report_context.rs`. The contract tests of
  these four parts were removed on 2026-12-25; no automatic check covers them now.
- Tool call thrift: the multi-file `cat` in `read_refusal` in
  `packages/bee-rs/crates/bee/src/hooks/write_guard/leader_read.rs`; the batching rule and the one-call-start rule in `packages/bee/LEADER.md` (Work section). Their contract tests were removed on 2026-12-25; no automatic check covers them now.
- Locked decisions: `docs/history/token-thrift/CONTEXT.md`,
  `docs/history/lean-context/CONTEXT.md` (D1),
  `docs/history/semantic-token-diet/CONTEXT.md` (D7–D9),
  `docs/history/token-spend-cuts/CONTEXT.md` (D1, D3–D5),
  `docs/history/reread-thrift/CONTEXT.md` (D1–D6),
  `docs/history/leader-context-thrift/CONTEXT.md` (D1–D6),
  `docs/history/tool-call-thrift/CONTEXT.md` (D1, D5, D6).

`bee report usage` shows new input, cache read, cache write, model turns and tool
calls apart, and a number that the transcript does not carry is `null` (text:
`not recorded`), never 0, because a 0 reads as a cache that was not used. The
old `input` and `cache` fields keep their sums, and `perf.rs` stores the same
fields as before.

## A 0 context reading is no reading

Read when: a handoff label reads "context 0k tokens past 120k mark", or a context reading of 0 counts as past the mark.

The session record's `context.tokens` is written only after a Bash bee verb, so a session that never ran one has no reading. An absent reading turned into 0 (`unwrap_or(0)`) and the context-mark line and every `bee state handoff send` label read past the mark. Now the write guard returns before the record write when the reading is 0, so it never records a 0 reading (`packages/bee-rs/crates/bee/src/hooks/write_guard/main.rs`, the `if tokens == 0` return before the sessions directory write). `handoff send` is gone as a dispatcher (`own-project-handoff` D4); the 0-reading rule stands. The mark stays advisory. Decisions: `docs/history/handoff-reading-and-followup/CONTEXT.md` D1, D2.

## The preamble loads in layers, and `bee report context --preamble` prices them (verify-results D12)

Read when: the session preamble lists every command name again, a section needs a layer, or you want the first-turn token cost and rule-retrieval hits of a layer set.

The preamble tags each section core (always), project (standard commands, doc links, project map, recent decisions, critical-pattern digest), task (route and principles, handoff, knowledge bridge, scribing, fix-at, ladder, open maps) or reference (the command-name list). `preamble.layers` in `.bee/config.json` picks the set; the default is core, project, task, and core is always on. Reference off leaves one pointer line naming `bee <verb> --help --brief` and `bee route`. A listed name that is not a layer is ignored.

Why the command list left the default: it was the one section that grew with the verb count and answered a question the reader can ask on demand. The rejected option was to keep it and shorten the names; the list still scaled with the registry.

The measure verb renders each layer set with no byte budget, so the drop order does not hide a layer's size. Its probe is a heuristic, and "found" is a guess at retrieval: a verb counts when it is in the rendered text, in `.bee/playbooks` or LEADER.md text, or in `docs/knowledge` text. Run it to read the current numbers; they are not recorded here because the store and the registry change them.
