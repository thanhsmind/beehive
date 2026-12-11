---
type: bee.area
title: "Hook Runtime — purpose, lifecycle checkpoints, and the fail-open frame"
description: "What the lifecycle checkpoints around an assistant guarantee, who observes them, and the two properties that hold for every checkpoint without exception: hostile input never ends a turn, and the guardrails are a safety net rather than the authority."
timestamp: 2026-08-05
bee:
  id: hook-runtime-overview
  lifecycle: active
  areas: [hook-runtime]
  required_context: []
  decisions: ["codex-runtime-parity D1, D2", orient-host-playbook D2, "citation-source-check D1, D2", "owner-rules-enforced D1, D2", "memory-guard-set-coverage D1, D2 (memory note needs a Home: line whatever its type; the shell half became the judge-after-write scan)", "memory-guard-set-coverage D3, D4 (an [unverified] marker covers its own line only for the size measure, stop-hook-citation-parse D1; a backticked JSON fragment in a Sources line is not a command source)", "c2c46488 (a closed feature's approvals never license the next write; the guard's silence is never permission)"]
  sources: ["codex-runtime-parity Safety foundation — cells codex-parity-2, 2b, 3, 4 (traces in .bee/cells/), reports in docs/history/codex-runtime-parity/reports/", "docs/specs/hook-runtime.md#B1", "docs/specs/hook-runtime.md#R2", "docs/specs/hook-runtime.md#R13", "knowledge-loop cell kl-4 (session-start critical-pattern digest ranked by relevance; trace .bee/cells/archive/knowledge-loop/kl-4.json, commit d74ca11c, 2026-08-05) — cross-referenced, owned by okf-profile/context-and-promote.md"]
  authoritative_for: "hook-runtime: purpose, actors, and the cross-cutting checkpoint frame"
  owns.code: [packages/bee-rs/crates/bee/src/hooks/*]
  owns.skills: []
  owns.tests: [packages/bee-rs/crates/bee/tests/hook_contracts.rs, packages/bee-rs/crates/bee/src/hooks/write_guard/tests.rs, packages/bee-rs/crates/bee/src/hooks/session_preamble/tests.rs, packages/bee-rs/crates/bee/src/hooks/session_close/tests.rs]
  anchors: [packages/bee-rs/crates/bee/src/hooks/session_close/mod.rs, packages/bee-rs/crates/bee/src/hooks/session_close/claims.rs, packages/bee-rs/crates/bee/src/hooks/session_close/citations.rs, packages/bee-rs/crates/bee/src/hooks/supply_chain/mod.rs, packages/bee-rs/crates/bee/src/hooks/supply_chain/parse.rs, packages/bee-rs/crates/bee/src/hooks/supply_chain/osv.rs, packages/bee-rs/crates/bee/src/hooks/supply_chain/persist.rs, packages/bee-rs/crates/bee/src/devtools/hook_manifests.rs]
  verified_at: 2026-12-04
  verified_commit: ee65992af347a03f67ceeaa242a33a69bc85f9b8
---

# Hook Runtime — purpose, lifecycle checkpoints, and the fail-open frame

Every other concept in this area describes one checkpoint or one guard. This one
describes the frame all of them sit inside: what the checkpoints are for, who
sees them, what a checkpoint does when its input is hostile, and why none of it
is ever allowed to be mistaken for the authority.

## Purpose

While an AI assistant works inside a bee-managed project, a set of lifecycle
checkpoints runs around it: session start context, per-prompt reminders, write
protection, dispatch auditing, state refresh, worker nudges, and close-time
hygiene. This area describes what those checkpoints guarantee, on which
assistant runtime, and what happens when input is hostile or a path is
unsupported. The guardrails are a safety net, not a security boundary — the
durable project instructions and the shared helper checks remain the final
belt for anything a checkpoint cannot see.

## Entry Points & Triggers

- A supported assistant runtime (two are supported today) fires a checkpoint at
  each lifecycle event: session start, user prompt submitted, before a tool
  runs, after tracked task updates, before context compaction, when a child
  agent starts, when a child agent stops, and when the session stops.
- **The session-start checkpoint's critical-pattern digest** — how it ranks the
  bundle's critical patterns by relevance to the bound feature, which files it
  reads to do so, and how its header names its own ranking mode versus a
  recency fallback — is owned by
  [`okf-profile/context-and-promote.md`](../okf-profile/context-and-promote.md)
  (B8, knowledge-loop D3), the same concept that owns the shared anchor the
  ranking resolves against. Kept there rather than duplicated here, since that
  concept already documents the digest's other rules (silence on no bundle,
  the byte-identical no-migration branch).

## Data Dictionary

| Element | Meaning |
|---|---|
| fail-open | On unreadable/hostile input or an internal crash, the checkpoint permits the action and logs the gap visibly. It never silently swallows the event. |
| fail-closed (deny) | The checkpoint blocks the action with a corrective message telling the actor how to proceed correctly. |
| coverage gap | A named event/path the runtime cannot intercept, logged visibly at runtime and listed here — never claimed as protected. |

## Actors & Access

- **The assistant** (either runtime) — subject of every checkpoint; observes
  context injections, denials with corrective messages, and advisories.
- **The human owner** — sees deny messages surfaced by the assistant and the
  visible gap log; approves anything the guardrails escalate (privacy reads,
  gates).
- **Workers (child agents)** — same write rules as the main assistant;
  additionally matched by registered identity for nudges.

## Behaviors & Operations

**B1 — Hostile-input immunity (every checkpoint).** Whatever arrives on a
checkpoint's input — empty, garbage bytes, null, a list where an object was
expected, a wrong-typed working directory, or a multi-megabyte payload — the
checkpoint normalizes it before touching any field. It never crashes the
assistant's turn. The decision it would have made is never *flipped* by an
internal failure: a crash in logging or loading support code ends in fail-open
with a visible log entry, not in a new allow or a new deny. Every actor
observes either the normal outcome or a logged fail-open — never a stack trace
ending the turn.

**B2 — Unverified-agreement warning (Stop).** When a session stops, the close
checkpoint reads the assistant text of the last turn from the transcript events
it already loaded. If that text agrees with a proposal ("you're right", "makes
sense", "hợp lý" and similar fixed phrases) yet counts as neither checked nor
conditional, it adds one advisory line naming the rule
`agents-verify-before-agreeing`. A reply counts as checked with the legacy
`[verified` marker, or when it is cited: an inline `[n]` plus, after a
`Sources:` or `Nguồn:` line (plain, heading or bold), a line that starts with
that same `[n]` (cited-claims D2). A conditional marker ("checking", "kiểm tra
trước") also silences it. The line names the citation form so the fix is
obvious. The line is advisory only: the turn is never blocked and the exit code
never changes, and a Stop that blocks or whose hook is disabled adds nothing.
When the last reply includes a `Sources:` or `Nguồn:` block, the same Stop
checkpoint also checks each `[n]` source against disk and the transcript: a
`path:line` or `path:a-b` source warns when the file is missing, the line is
past the end, or no 3+-character backticked token from the source or matching
`[n]` reply line appears case-insensitively within 20 lines of the range (or
anywhere in the file with no line number); a non-path, non-URL command source
(backticked span or `<command> — <result>`) warns when no shell command in the
transcript contains its first word and another word when multi-word, while URLs
and plain prose are skipped (citation-source-check D1, D2).
Pointer: `packages/bee-rs/crates/bee/src/hooks/session_close/claims.rs`, `packages/bee-rs/crates/bee/src/hooks/session_close/citations.rs`.

**B2b — Routed-reply warnings (Stop).** Beside B2, the same Stop reads the last
turn's tool calls and results (Claude `tool_use`/`tool_result` and Codex
`function_call`/`function_call_output`, linked by call id). When the turn ran
`bee orient --class` and its output listed principles, yet the final reply
carries no `bee-principle-` slug and no plain no-principle statement ("no
principle", "không principle", "không có principle"), it adds a line naming
rule `agents-name-applied-principles`. When that output listed a `situation:`
line and the turn neither `Read` nor `cat`/`sed`/`head`-ed a path under
`/playbooks/`, it adds a line saying the playbook was never opened. Both are
advisory in the same way as B2 and a turn without `bee orient --class` adds
neither (orient-host-playbook D2). The match is on fixed text, so a
reworded orient header silently disables the principle line. Pointer:
`routed_reply_warnings` in the same `claims.rs`.

**B2c — Stop claim findings block once (owner-rules-enforced D1, D2).** A Stop
`systemMessage` reaches the human only; the model never reads it and its turn
has ended, so an advisory citation rule leaked in hosts. The agreement check,
the uncited-checked-reply check (a turn with a tool call, 400+ characters left
once every line holding `[unverified` in any form, such as `[unverified, <text>]`,
is dropped from the size measure, and no Sources or Nguồn heading whose `[n]` list names a number
that appears as an inline `[n]` anywhere in the whole reply; a marker exempts
only its own line from the size measure, never its `[n]` from the citation
match, because dropping the line before the match falsely blocked two real
replies, stop-hook-citation-parse D1) and
the cited-source check now emit one `decision: block` with the findings as the
reason, so the model rewrites in the same turn. The block is skipped when
`stop_hook_active` is set (the continuation falls back to `systemMessage`), for
herding workers, and when the GitHub #18 net already blocked. Routed-reply
warnings stay advisory. The turn-end mark is skipped on a block. Test the
worker case through `run_inner_as`, never by setting `BEE_HERDING_WORKER`:
other modules' tests mutate that variable unlocked and race. Pointer:
`uncited_checked_reply_warning` in `claims.rs`, the Done arm of `run_inner_as`
in `session_close/mod.rs`.

A cited path word such as `` `path:36-47`: `` loses its trailing `:` and backtick in one
repeated trim in `find_path_token`; three fixed trims left the closing backtick
behind and warned file not found for a file that exists (stop-source-path-token D1).
Pointer: `find_path_token` in `session_close/citations.rs`.

## Business Rules

- R2 — A checkpoint failure never flips an allow/deny decision; fail-open is
  visible, never silent (codex-runtime-parity D2).

- R13 — The guardrails are a safety net, not the authority. The workflow's
  written law is what governs the assistant; a checkpoint exists to catch what
  the assistant forgets, and its silence is never permission. An assistant must
  never treat "the guard did not stop me" as approval, because that promotes
  the guard's coverage into the protocol and turns every gap in the guard into
  a gap in the workflow — which is exactly how R12's gap was found in real use
  (decision c2c46488).

## Open Gaps

- Native (non-shell) file reads and the incomplete unified-shell path on the
  second runtime cannot be intercepted — governed by the durable instructions
  and helper checks; logged as coverage gaps at runtime.
- **Pi-to-Claude workflow equivalence is unproven on Windows.** The evaluation
  of 2026-09-06 ran the full Rust suite and the sandbox record probes; one
  render-parity target failed and the Pi runtime fixtures are excluded on
  Windows, so the second runtime's parity there rests on the Unix lane only.
  Record: `.bee/mailbox/pi-workflow-eval-20260906.md`.
- **A bare session release does not resolve the current Pi session.** Under the
  Pi session variable the release verb reports no session id and needs an
  explicit `--session-id`; Claude resolves its own. The identity-resolution
  gap between the two runtimes is kept open for verification.

(The other named gaps live with the concept whose topic they belong to:
[`delivery-targets-and-the-fallback-command.md`](delivery-targets-and-the-fallback-command.md)
carries the dogfood-boundary and non-POSIX-shell gaps,
[`child-agent-attribution-and-audit.md`](child-agent-attribution-and-audit.md) the
child-identity gap, [`native-spawn-and-transport-classification.md`](native-spawn-and-transport-classification.md)
the override-field route-check, [`governed-paths-and-the-intake-gate.md`](governed-paths-and-the-intake-gate.md)
the invisible-experiment tradeoff, and
[`health-checks-and-proof-surfaces.md`](health-checks-and-proof-surfaces.md) the outstanding
live package proof.)

## The supply-chain hook denies only on pinned malware

Read when: an install command was blocked or waved through by `bee hook supply-chain`, or you are changing what it checks.

- It runs in herded workers too, so it is outside the herded short-circuit set. A worker is the actor that runs installs.
- The one deny is a pinned spec with a `MAL-` advisory id. An unpinned spec returns advisories for every version, so a `MAL-` id there is only a warning. Denying on it would block every package that was ever hijacked once.
- Every network or cache failure allows with one "verification skipped" warning, and the skip is cached for minutes, not a day, so a flaky link is retried soon but an offline user waits once.
- A private index sends nothing to OSV: the package names would leave the machine for a registry that does not hold them. Whether `-i` means an index in every manager is a guess; the parser flags it anywhere.
- Find the ttl and the cache key shape in `supply_chain/mod.rs`; the decisions are D5 to D11a in docs/history/talos-guards/CONTEXT.md.
- The persistence audit (`supply_chain/persist.rs`) is information only and never denies: a hook, rc line or authorized key planted by a postinstall script is reported on PostToolUse from a hash snapshot taken at PreToolUse. It needs the hook registered for both events; a PostToolUse with no snapshot says nothing. It is registered in the hook catalog as a command-only group on Bash for PreToolUse and PostToolUse on both runtimes, with no `.mjs` shim and no entry in the vendored-hook lists. Render the manifests with a binary built from the branch: an installed binary older than the catalog change reports them in sync. The git hooks directory comes from `--git-common-dir` because `.git` is a file in a linked worktree.

## Concepts in this area

- [Hook Runtime — argv-decidable refusals run before the blocking stdin read](argv-decidable-refusals-precede-the-stdin-read.md) — Why a hook's dispatch order refuses what argv alone can decide before it ever reads stdin: read_stdin_once has no timeout by design, so nothing argv-decidable may sit behind it.
- [Hook Runtime — the codex capability probe version pin and re-probe evidence](codex-capability-probe-version-pin-and-re-probe-evidence.md) — How the probed-codex-version constant is bumped only on live canary evidence, and which capability rows update automatically versus keep their prior provenance until independently re-exercised.
- [Hook Runtime — the codex spawn_agent dispatch payload schema and schema-agnostic guard evaluation](codex-spawn-agent-dispatch-payload-schema-and-schema-agnosti.md) — The live-probed codex spawn_agent tool schema the dispatch helper emits against, and how the pre-spawn guard judges every spawn_agent payload by tool name and marker regardless of which payload shape carries it.
<!-- bee:not-a-deferral: 'later readers' names who reads the stored path, not a promise to act later -->
- [Hook Runtime — durable state a checkpoint maintains as a side job](coordination-refresh-and-session-init.md) — The opportunistic heartbeat-and-lease refresh two checkpoints attempt without ever blocking on it, the try-once/skip-on-busy discipline every checkpoint uses against the coordination lock, and the transcript path session-init stores so later readers stop recomputing it.
<!-- /bee:not-a-deferral -->
- [Hook Runtime — the opt-in doc-viewer prefix in agent-facing briefings](doc-viewer-links-in-agent-briefings.md) — The opt-in configuration that turns every doc reference an assistant writes into a clickable viewer URL: the two briefing surfaces that carry the prefix, why the second one exists, what an unset key changes (nothing, silently) and what a half-set one does (warns, loudly), and why the prefix stops at agent prose instead of rewriting command output.
- [Hook Runtime — exactly one active hook source per installation](hook-source-exclusivity.md) — Why an installation runs the package projection or the project fallback but never both, how each transition proves the other source inactive before removing anything, and what survives every transition untouched.
- [Hook Runtime — the internals-reach bash guard](internals-reach-bash-guard.md) — Why the write guard denies an inline-eval Bash command that imports a bin/lib or templates/lib internal module, why file-based script runs that import the same modules are unaffected, and the open gap this leaves for the scribe workflow's formerly documented internals-eval helper calls.
- [Hook Runtime — the command surface a session starts with](the-command-surface-a-session-starts-with.md) — The briefing's command index: why every session opens carrying the whole command surface as grouped command names — flags demoted to per-command help after measurement — what that section states and omits, and the limit it inherits from the catalog it is generated from.
- [Hook Runtime — the read-size guard on inbound file reads](the-read-size-guard-on-inbound-file-reads.md) — Why an unbounded read of a large file is refused rather than warned about, which two escapes the refusal names, how the threshold is set and overridden, and why every measurement failure allows instead of denying.

## Patterns in this area

- [An append-only learning artifact transmits its own obsolete advice with the authority of a critical pattern](../../patterns/20260723-an-append-only-learning-artifact-transmits-obsolete-advice.md) — Corrections get appended; the headline is authored once. Under compaction and skim-reading an agent loads the summary and the citation, never the tail — so the doc keeps teaching the mistake it was written to stop.
- [A dead worker has the code and is missing the last mechanical step](../../patterns/20260827-a-dead-worker-has-the-code-and-is-missing-the-last-mechanical-step.md) — A dead worker has the code and is missing the last mechanical step
- [A session bound to no lane commits against the default record](../../patterns/20260828-a-session-bound-to-no-lane-commits-against-the-default-record.md) — A session bound to no lane commits against the default record
- [A guard that fails open on data it merely read](../../patterns/20260829-a-guard-that-fails-open-on-data-it-merely-read.md) — When a guard's readers can return an error, that error becomes a third verdict the guard never meant to have — and if the guard's undecidable answer is "let it through", one unreadable byte in a record the guard only consulted switches the whole guard off. Each reader looks correct on its own; the hole exists only at the seam between the reader's error type and the verdict channel.
- [Prose that recommends a dispatch shape drifts from the resolver that computes it](../../patterns/20260831-prose-that-recommends-a-shape-drifts-from-the-resolver-that-computes-it.md) — Three documents each told an agent a different preferred subagent_type/shape for the same dispatch, and all three disagreed with the running guard — a resolver command that reads the live config is the only shape that cannot drift, because it has nothing of its own to remember.
- [Windows Git Bash /tmp is invisible to node](../../patterns/20260708-windows-git-bash-tmp-is-invisible-to-node.md) — Windows Git Bash /tmp is invisible to node
- [A boundary that lists field names will leak the field you forgot](../../patterns/20260710-a-boundary-that-lists-field-names-will-leak.md) — A boundary that lists field names will leak the field you forgot
- [A control token in free text is injectable by construction; a fail-open contract needs malformed-input rows](../../patterns/20260711-a-control-token-in-free-text-is-injectable.md) — A control token in free text is injectable by construction; a fail-open contract needs malformed-input rows
- [Fixture vendored-module lists break on transitive imports](../../patterns/20260712-fixture-vendored-module-lists-break-on-transitive-imports.md) — Fixture vendored-module lists break on transitive imports
- [A guard that tests one state is a law with a hole](../../patterns/20260713-a-guard-that-tests-one-state-is-a.md) — A guard that tests one state is a law with a hole
- [A fail-open host swallows fail-closed throws into an allow](../../patterns/20260714-a-fail-open-host-swallows-fail-closed-throws.md) — A fail-open host swallows fail-closed throws into an allow
- [Hardcoded fixture file-lists rot silently — and fail-open makes rot look like PASS](../../patterns/20260714-hardcoded-fixture-file-lists-rot-silently.md) — Two independent hand-kept fixture lists rotted silently, and the hook’s fail-open turned the resulting crash into a universal PASS
