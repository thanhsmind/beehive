---
type: bee.area
title: Hook Runtime — the worker-outward guard
description: "Why a shell request from inside a linked worktree is refused a push, a GitHub write or an unsanctioned agent launch in every phase, which reads and which launches stay allowed, where the opt-out is read from, and why the main checkout's verdicts are byte-identical."
tags: [hook-runtime, guards, worktree]
timestamp: 2026-10-06
bee:
  id: hook-runtime-hook-runtime-the-worker-outward-guard
  lifecycle: active
  areas: [hook-runtime]
  decisions: [merge-guard-live-count D1-D5, leader-call-thrift D3, worker-outward-guard D1-D11, guard-config-and-class D3, paseo-pi-hardening D5 be1699f8, paseo-pi-hardening D9 e2af1dab, "contract:worker-guard 9659395e", wave-chain-thrift D3, remove-opencode D6]
  sources: [docs/history/merge-guard-live-count/CONTEXT.md, docs/history/worker-outward-guard/CONTEXT.md, docs/history/paseo-pi-hardening/CONTEXT.md, docs/history/paseo-pi-hardening/plan.md, docs/history/wave-chain-thrift/CONTEXT.md]
  anchors: [packages/bee-rs/crates/bee/src/herding/run.rs, .pi/extensions/bee-guard/events.ts, .pi/extensions/bee-guard/index.ts, packages/bee-rs/crates/bee/src/hooks/write_guard/checks.rs, packages/bee-rs/crates/bee/src/hooks/write_guard/guards.rs, packages/bee-rs/crates/bee/src/hooks/write_guard/paths.rs, packages/bee-rs/crates/bee/src/hooks/write_guard/worker_tree.rs, packages/bee-rs/crates/bee/src/hooks/write_guard/main.rs, packages/bee-rs/crates/bee/src/hooks/worker_guard.rs, packages/bee-rs/crates/bee/src/errors.rs, packages/bee-rs/crates/bee/src/hooks/supply_chain/mod.rs, packages/bee-rs/crates/bee/src/hooks/activity.rs, packages/bee-rs/crates/bee/src/hooks/session_close/mod.rs, packages/bee-rs/crates/bee/src/verbs/cells/validate.rs, packages/bee-rs/crates/bee/src/hooks/mod.rs, packages/bee-rs/crates/bee/src/herding/mailbox.rs]
  verified_at: 2026-12-18
  verified_commit: 2d1bfb38cf71c4ee609ab5965b60cb0401b622f4
---

## Purpose

Read when: a shell command in a linked worktree is refused for a push, a GitHub write or an agent launch, or you change what a herded worker may run.

A helper that works inside a linked git worktree shares the machine, the network and the operator's credentials, and until this guard nothing stopped it from publishing: a push runs CI on every branch, rebuilds the public site on main, and builds release assets from a tag; a GitHub write opens or merges a pull request; a nested agent launch starts a second, unsupervised worker. The idle intake gate refused a push only in a terminal phase, so a worker mid-feature was unguarded (worker-outward-guard D1). This guard refuses those three outward forms from any shell request whose working directory is a linked worktree, in every phase, and tells the caller the sanctioned path for its own case.

Adapted from the Seatworks plugin, which denies `git push`, `gh` and agent launches for every seat on every harness (`docs/history/research/seatworks-xia.md`, item A8).

## Entry Points & Triggers

- Every shell request the write guard judges — the Claude `Bash` tool, the codex `exec` tool, and the pi belt, which hands their shell tool to this one check as a Bash request (worker-outward-guard D9).
- The location decides, not the caller: a cell worker, a herding pane and a human in their own worktree are all refused the same way (worker-outward-guard D1, D10).
- Reading the opt-out: one config key in the MAIN checkout's configuration, default on; the worktree's own tracked copy of the file is never read (worker-outward-guard D6, D11).

## Data Dictionary

| Term | Meaning |
|---|---|
| outward form | A command whose effect leaves the machine or starts another agent: a push, a GitHub write, a nested agent launch |
| linked worktree | A checkout whose `.git` is a file pointing back into the main repository's worktree list and whose back-link round-trips; the guard's resolution value for it is `linked-valid` (worker-outward-guard D1, D10) |
| read-only gh form | A `gh` command on the allowlist: pull-request, run, issue, release, repo, workflow, cache, label and auth reads, `status` and `search`, plus `api` with a GET method or with no method and no field flag (`-f`, `-F`, `--field`, `--raw-field`), and `api graphql` with no mutation (worker-outward-guard D3, D10) |
| sanctioned launch | A nested agent command the dispatch door itself returns: one that starts with a cli command configured for a role, or a codex exec carrying a read-only sandbox (worker-outward-guard D10) |
| command head | The first token of a shell segment after wrappers, environment assignments, `sudo`, `nohup`, `timeout <n>`, leading flags and group openers are skipped (worker-outward-guard D10) |

## Behaviors & Operations

**Refuse a push** (worker-outward-guard D2): any git invocation in the request whose subcommand is `push`, in every spelling the guard already resolves — a repository flag before the verb, a wrapper shell, a compound line — is refused. A push inside a heredoc body is not seen, because bodies are fenced; a bare `echo git push` is refused, because the git finder scans every token.

**Refuse a GitHub write** (worker-outward-guard D3, D10): a `gh` command head is allowed only when its subcommand pair is on the read-only list after global flags are skipped; `--input` is always refused; a glued or `=`-joined method other than GET is a write; `api graphql` is a read unless a token is `mutation`.

**Refuse an unsanctioned launch** (worker-outward-guard D4, D10): a command head of `claude`, `codex`, `pi` or `opencode` is refused unless it is a sanctioned launch. The `bee` command is never judged, so dispatch, herding and every bee verb run as before.

**Let the leader with the grant launch an agent** (guard-config-and-class D3): a session that holds the worktree grant and has no live claimed cell may start `pi`, `claude`, `codex` or `opencode` in that linked worktree, so the leader can run its own live proof. This is the one named exception to the location rule in D1: workers, claim holders and sessions without the grant stay refused. Push and GitHub writes are never exempted. The grant holds when the worktree is its own workspace (workspace id equals worktree id) and the session has no live claim in the control root or in the workspace root. No config switch, because a switch would let any worker open it.

**Say the remedy for the form** (worker-outward-guard D5, D11): a push refusal tells a cell worker to stop and report blocked and tells a human to land through the worktree merge from main, releases through the release script from main; a GitHub-write refusal names the same landing path and lists the reads that still run; a launch refusal names the dispatch door. Every refusal names the current worktree id and ends with the opt-out, spelled with the MAIN checkout's configuration file and the note that the worktree's copy is not read.

**Never delegate on an opaque request** (worker-outward-guard D11): when the tokenizer gives up on a wrapper nest, the guard scans the flat tokens and refuses on a push, a `gh` head or an agent head; otherwise it records the gap and allows, as the git check does.

**Leave main byte-identical** (worker-outward-guard D7): a request from the main checkout produces the same verdict and the same text as before this guard existed; the idle intake refusal of a push at a terminal phase is untouched. Inside a worktree at idle, the outward text takes precedence over the intake text.

## The worker-guard hook

The `worker-guard` hook guards shell commands for Paseo workers and the Pi supervisor (paseo-pi-hardening D5, store `be1699f8`; paseo-pi-hardening D9, store `e2af1dab`; contract store `9659395e`).

Under `BEE_HERDING_WORKER`, most hooks exit immediately with code 0. Four hook names run past the marker short-circuit: `activity`, `worker-guard`, `write-guard` and `agy-belt` (agy-runtime D9). `agy-belt` is a translator: the child hooks it starts inherit the marker and keep these same rules.

For a read-only herded job (`BEE_HERDING_READ_ONLY` with `BEE_HERDING_JOB_ID`), the hook judges every tool request first, write tools included. Mode A also denies every `mcp__paseo__*` tool request. Mode B and the full-suite check judge only shell requests (`Bash` tool). It reads `PreToolUse` JSON input from stdin. Mode A and Mode B judge the command text alone; the read-only mailbox rule and the full-suite check resolve paths against the payload `cwd`.

### Mode A: Paseo worker guard

When `BEE_HERDING_WORKER` and `PASEO_AGENT_ID` are both non-empty, the hook enforces worker restrictions (paseo-pi-hardening D5, store `be1699f8`).

The hook inspects each command segment and refuses:
- `git push` in any segment or syntax.
- Non-read-only `gh` commands.
- Agent command heads (`claude`, `codex`, `pi`, `opencode`), except read-only `codex exec`.
- `paseo` command heads.
- `bee` commands whose verbs are `dispatch`, `herding run`, `worktree merge`, or `gate`.

The hook allows ordinary work commands like `cargo test`, `git commit`, `git status`, and `bee cells list`.

When only `BEE_HERDING_WORKER` is set without `PASEO_AGENT_ID`, Mode A does not run. The full-suite check and the read-only job check still run when their job variables are set (see "Full-suite refusal"). This preserves existing behavior for terminal pane workers.

### Mode B: Supervisor allowlist mode

When `BEE_SUPERVISOR_ALLOWED` is non-empty, the hook enforces the supervisor allowlist (paseo-pi-hardening D9, store `e2af1dab`).

The variable contains a comma-separated list of tool prefixes in the format `Bash(<prefix>:*)`.
The hook allows any command segment that matches an allowed prefix after trimming.
Leading prefixes `bee`, `./.bee/bin/bee`, or paths ending in `/.bee/bin/bee` normalize to `.bee/bin/bee`.

The hook refuses any command segment that matches no allowed prefix.
The hook also refuses commands with command substitutions (`$(...)`, backticks) or file redirections (`>`).

### Full-suite refusal for herded cell jobs

Read when: a herded cell worker's shell command is denied with "it starts the full suite".

When `BEE_HERDING_WORKER` and `BEE_HERDING_JOB_ID` are set and the job's `job.json` carries a cell id, the hook refuses a command with a full-suite segment (a `commands.test` entry after env stripping, `bee test`, `.bee/bin/bee test`, or either with `--affected` and no `--dry-run`) and names the cell verify as the fix (leader-call-thrift D3). The cell's non-blank `full_suite_reason` is the escape, the same field the verify check honours. A job with no cell id is unchanged. The segment test is shared with the cell verify check in `validate.rs`, so the two cannot disagree on what counts as the suite. The affected tests run once per feature (the full suite when the project has no `test_impact` map), not inside a cell.

### Belt integration

When Mode A and Mode B are off and no read-only or herded job is set, `worker-guard` exits 0 without output.

The Pi extension belt (`.pi/extensions/bee-guard/events.ts`) routes shell calls to `worker-guard`.
The belt blocks execution on a deny exit (code 2), a crash, a missing binary, or a binary missing `worker-guard`.

For a Paseo worker, the extension also omits registration of `bee_dispatch`, `bee_advisor`, and `bee_steer` tools (`.pi/extensions/bee-guard/index.ts`).

## A read-only brief lists the shell rules it will be held to (wave-chain-thrift D3)

Read when: a read-only gather or advisor job burned calls on Bash forms the guard refuses, or the brief's shell rules and the guard disagree.

- A read-only job's brief carries a `# Shell rules` block: the allowed commands, then the refused forms. The allowed commands come from `READ_ONLY_ALLOWED` through `read_only_commands`, the one source the guard itself judges against, so the brief cannot drift from the guard.
- The refused forms are prose in the brief builder and are not derived from the guard, so a new refused form needs a line there too. Find them in `herding/mailbox.rs` beside the `shell_rules_block` binding.
- The read-only ack step needs no command substitution: the worker runs `date` alone as its own command and pastes the output. Rejected: telling the worker to substitute the timestamp inline, because the guard refuses `$(...)`.

## A read-only run may grep and loop over read-only commands (eval-check-key-fixes D4)

Read when: a read-only advisor was refused `grep` or a `for k in ...; do rg ...; done` search and the refusal counted as a guard fight.

- `grep` sits in `READ_ONLY_ALLOWED` beside `rg`. A `for NAME in WORDS; do ...; done` loop is accepted only after the loop keywords are stripped and every body segment passes the same prefix list and redirect rules as a plain command, so a body that writes a file or a redirect outside the job mailbox is still refused.
- Any other loop shape (`while`, `until`, a missing `do` or `done`) is refused as before. Rejected: allowing every shell keyword, because `while` and `if` conditions run arbitrary commands the prefix check never sees.

## Guards read quotes as the shell does (harness-chores D4)

Read when: a search with `\"`, a pipe or a `>` inside quotes is refused, a relative mailbox write after `cd` is refused, or you add a scanner that reads shell text.

- Every guard scanner takes the end of a quoted span from `quote_end`, because a second quote rule hid a real `rm` after `"a\""` and refused harmless searches at the same time. A `cd` changes the folder for relative mailbox targets only in the form `cd <literal folder> && ...` with no other `cd` and no `&`, because in every other form the shell can stay in the worktree.
- A `\"` counts as an escape only for a quote that the shell can open: after a word-start `#` or inside `$'` on the same line the old first-quote rule applies, or a quote in a comment would hide the next line.
- The final `>` check ignores quoted text only when the quoting can be trusted: a comment, `$'`, `${` or an unclosed quote keeps the check on the whole text. Do not relax this while the scanners do not read comments.
- Limit: a quoted lone separator such as `rg "|" file` is still read as a separator, because tokens do not keep their quoting.

## Business Rules

- One arm inside the existing git bash check, after the git invocations are found and before the empty-invocation return, so one fence and one tokenize pass serve both checks (hat wave, alternatives seat).
- The configuration is read only when a form is about to be refused, so a broken configuration never turns a harmless command into a delegate.
- The allowlist has one prose home, the configuration reference; the contracts document and the verify map point at it.

## Edge Cases Settled

- The word `opencode` stays in the agent heads of both guards although bee no longer supports OpenCode: it is a safety rule that stops a worker from the start of another agent CLI, not support (remove-opencode D6).
- `git push --dry-run` is refused: the safe-form table has no push arm, and the idle gate refuses it too.
- A `gh` alias is refused: the matcher sees the alias token, never what it expands to.
- A worktree whose main is a submodule, or one set up with a separate git directory, resolves as ordinary and gets no refusal; the guard fails open to the old behavior there.
- A configuration copy flipped inside a worktree changes nothing there and reaches main only as an ordinary diff at merge; the merge diff is the signal.

## Open Gaps

- Refusing a raw push from the main checkout in execution phases, leaving the release script as the only push path, is filed as backlog; hosts push branches from main today.
- A doctor row that reports the key's state, the read-side signal for a flipped copy that landed at merge, is filed as backlog.
- The guard judges command lines, never script contents; a script that pushes is not seen.

## Pointers (implementation)

- `packages/bee-rs/crates/bee/src/hooks/write_guard/guards.rs` — `quote_end`, the one quote rule, used by `tokenize`, `fence_heredocs`, `heredoc_writes` and by `strip_redirects` and `entered_folder` in `worker_guard.rs`.
- `packages/bee-rs/crates/bee/src/hooks/write_guard/checks.rs` — `outward_arm` inside `check_git_bash_command`; `gh_read_only_form`, `gh_api_read_only_form`, `gh_api_method` beside `idle_gate_safe_form`.
- `packages/bee-rs/crates/bee/src/hooks/write_guard/paths.rs` — `OutwardForm`, `outward_fix_line`.
- `packages/bee-rs/crates/bee/src/hooks/write_guard/main.rs` — the one-argument change at the shell call site.
- the removed `write_guard` unit tests — the 13 `worker_outward_*` tests. No automatic check covers pushes, GitHub writes or agent starts now.
- `packages/bee-rs/crates/bee/src/hooks/worker_guard.rs` — the `worker-guard` hook implementation (paseo-pi-hardening D5, D9).
- `packages/bee-rs/crates/bee/src/hooks/worker_guard.rs` — `evaluate_mode_a_tool` denies every `mcp__paseo__*` tool in mode A before the non-Bash early return, because Paseo 0.19 injects an orchestration MCP server into each agent and that door starts agents outside `bee dispatch prepare`; Claude only, Pi and codex tool names reach no guard (paseo-019-leverage D1, D3).
- `packages/bee-rs/crates/bee/src/verbs/cells/validate.rs` — `command_runs_full_suite`, the segment test, reached through `full_suite_hit`, which `evaluate_full_suite` in `worker_guard.rs` calls (leader-call-thrift D3).
- `packages/bee-rs/crates/bee/src/herding/mailbox.rs` — the `shell_rules_block` binding, the brief block built from `read_only_commands` in `worker_guard.rs` (wave-chain-thrift D3).
- `packages/bee-rs/crates/bee/src/hooks/mod.rs` — hook dispatch and marker short-circuit routing.
- `.pi/extensions/bee-guard/events.ts` — Pi belt worker-guard hook call.
- `.pi/extensions/bee-guard/index.ts` — suppression of dispatch tools for Paseo workers.
- the removed `pi_worker_guard_contracts.rs` — contract tests for worker-guard. No automatic check covers the Claude hook or the Pi worker-guard.
- `docs/config-reference.md` § `guards.worker_outward` — the allowlist's prose home; `.bee/verify/verify-app/features/worker-outward-guard.md` — the drivable recipe.
- `docs/history/worker-outward-guard/CONTEXT.md` — decisions worker-outward-guard D1-D11; cells wog-1, wog-2 (capped 2026-09-23, merged at a05e1b0).
- `docs/history/paseo-pi-hardening/CONTEXT.md` — feature context and decisions D5, D9.
- `docs/history/paseo-pi-hardening/plan.md` — hardening plan and verification matrix.
- `packages/bee-rs/crates/bee/src/hooks/write_guard/paths.rs` — `resolve_live_worker_count` takes a merge flag (merge-guard-live-count D1-D5). Read when: `git merge` is refused with "N workers are live" and no worker works. For `git merge` only it skips a session record whose `role` is `supervisor` and one whose `activity.state` is `idle` or `exited` with a `no_signal` `session_signal`. Every other whole-tree verb keeps the plain heartbeat count, because those verbs destroy an idle session's uncommitted edits and a merge refuses to overwrite a dirty file. A `working` session with an old `activity.at` still counts: a long tool call looks the same as silence. The refusal lists each counted session with role, state and last heartbeat; both `checks.rs` `evaluate_git_invocation` and `worker_tree.rs` `whole_tree_denial` build it from `LiveWorkers::clause`.
- `packages/bee-rs/crates/bee/src/errors.rs` — factory-p0b-error-ledger D8. Read when: a guard deny, a tool failure or a Stop block should show up in the error ledger log under the logs directory, or a ledger write seems to change a hook verdict. Every deny of the write guard, worker guard and supply-chain hook writes one `guard-deny` row, a PostToolUseFailure writes one `tool-failure` row, a Stop block writes one `stop-block` row. The write guard records once in `run_native`, because its denies return from many sites and only that wrapper sees the final emit. A guard code comes from the text by `guard_code`: an upper-case token, else a bracketed code, else the guard name; the supply-chain hook passes its own code because its text names none. Rows skip a root with no `.bee` directory, so a hook fired from a scratch directory creates no store. A tool-failure row keeps only the first 200 redacted characters of the payload `error` string, never `tool_input`. Worker results `blocked` and `question` write a `worker-status` row from `read_result_for_round` in `packages/bee-rs/crates/bee/src/herding/run.rs`, the one place a run consumes a result; `HANDOFF`, `PARKED` and `NOOP` are subagent return tokens that no Rust code parses, so they have no row of their own (a herded `PARKED` is a `question` result).
