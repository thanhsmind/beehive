---
type: bee.area
title: Hook Runtime — the request shapes the write guard can read
description: "How the write guard decides a batch file-change request target by target, how it reads a shell request past its first command and through its wrappers, how it shape-checks a workflow command against the published catalog, which command forms it still recognises, how it repairs a mechanically fixable question request instead of refusing it, and why an intercepted-but-unreadable request is denied rather than waved through."
timestamp: 2026-08-05
bee:
  id: hook-runtime-write-guard-request-shapes
  lifecycle: active
  areas: [hook-runtime]
  required_context: [areas/hook-runtime/overview.md]
  decisions: ["codex-runtime-parity D1, D2", "bbc6bcea (shim-retire D3: dual command-shape recognition, retired form transitional)", "ask-guard-autofix D1/D2 (fixable question violations repaired + announced, deny wins, 2026-07-23)", "d4182ff1 (blanket-staging-guard: git add -A/-u and git commit -a count as broad writes, 2026-07-26)", "5bd08e53 (ask-guard verdict correction: a repaired question escalates with \"ask\", an advisory reservation notice carries no verdict at all, 2026-08-03)", "761515d4 (guard-parser-depth Gate 2: close the compound-command and shell-wrapper bypasses in one parse every guard consumer shares, depth-bounded with truncation marked — cell gpd-1, 2026-08-05)", "js-parity-cleanup D3 as corrected by jp-9 (docs/history/js-parity-cleanup/CONTEXT.md, 2026-08-04 — display caps count characters, but the question-heading limit keeps the platform validator's own counting unit; judge finding bc2e2d44)", "38e323d6 (no-code-comments D1: no comment in a code file, in any language; three exceptions only)", "80ec3cd1 (no-code-comments D2: the ratchet — a committed per-file baseline that only ever goes down)", "0add770d (no-code-comments D2b, touches D2: the baseline is seeded from the per-file maximum over main and every unmerged wt/* branch)", "c2477366 (no-code-comments D3: the write guard refuses a write that adds a comment line to a code file, naming file, line and remedy)", "0ee8248d (no-code-comments D4: the why has two homes — a docs/knowledge concept or a bee decisions log entry — and no third)", "002a935d (no-code-comments D5: the rule lands in packages/bee/AGENTS.block.md and packages/bee/prompts/worker-cell.md)", "69326d15 (no-code-comments D6: removing the existing comments is separate, batched grooming work)", "owner-rules-enforced D6 (a feedback memory note with no Home: line is refused, cell ore-3)", "e3bf4a57 (no-code-comments D7: one config key no_code_comments, default false; this repo sets it true, hosts opt in)"]
  sources: ["codex-runtime-parity repo-fallback capture 2026-07-12 — cells codex-parity-6a, 6b", "dispatcher-unify du-2 (2026-07-12, flushed capture stub 9e68432b)", "shim-retire D3 transition guard (cell shim-retire-3, 2026-07-14)", "ask-guard-autofix cell ag-1 (2026-07-23, commit 52dad26)", "blanket-staging-guard cell bsg-1 (2026-07-26, commit b240110)", "docs/specs/hook-runtime.md#B3", "docs/specs/hook-runtime.md#B3a", "docs/specs/hook-runtime.md#R3", "docs/specs/hook-runtime.md#R14a", "docs/specs/hook-runtime.md#E1", "docs/specs/hook-runtime.md#P6", "docs/specs/hook-runtime.md#P7", "guard-parser-depth cell gpd-1 (trace .bee/cells/archive/guard-parser-depth/gpd-1.json, commit 98888896, plan docs/history/guard-parser-depth/plan.md, capped 2026-08-05)", "js-parity-cleanup cell jp-9 (heading guard restored to the platform's counting unit, the ASCII-only repair and its fall-through named; trace .bee/cells/archive/js-parity-cleanup/jp-9.json, 2026-08-04 — full suite 1006 passed, 0 failed)"]
  authoritative_for: "hook-runtime: write-guard request-shape recognition and per-target decisions"
  anchors: [packages/bee-rs/crates/bee/src/config_layers.rs, packages/bee-rs/crates/bee/src/state.rs, scripts/, packages/bee-rs/crates/bee/src/hooks/adapter.rs, packages/bee-rs/crates/bee/src/hooks/session_close/html.rs, packages/bee-rs/crates/bee/src/hooks/write_guard/mod.rs, packages/bee-rs/crates/bee/src/hooks/cli_shape.rs, packages/bee-rs/crates/bee/src/hooks/write_guard/guards.rs, packages/bee-rs/crates/bee/src/hooks/write_guard/detectors.rs, packages/bee-rs/crates/bee/src/textutil.rs, packages/bee-rs/crates/bee/src/comments.rs, packages/bee-rs/crates/bee/src/devtools/comment_baseline.rs, packages/bee-rs/crates/bee/src/hooks/write_guard/main.rs, packages/bee-rs/crates/bee/src/hooks/write_guard/cross_project.rs, packages/bee-rs/crates/bee/src/hooks/write_guard/checks.rs, packages/bee-rs/crates/bee/src/hooks/write_guard/memory_note.rs, packages/bee-rs/crates/bee/src/hooks/activity.rs, packages/bee-rs/crates/bee/src/hooks/session_close/mod.rs]
  verified_at: 2026-12-18
  verified_commit: 644ca78d31f5294f89f470e4d229940807ff106b
---

# Hook Runtime — the request shapes the write guard can read

Before the guard can decide whether a write is allowed, it has to understand what
was actually requested. Three request shapes reach it — a batch file-change
envelope, a shell invocation of a workflow verb, and the two command forms the
vendored surface has used over time — and the discipline is the same in all
three: a request the guard intercepted but cannot read is denied, while an event
it never saw at all fails open and says so.

**`R14a` is a disambiguated id.** This rule shipped as `R14` and shared that id
with the gate-bypass block-verdict rule in
[`advisories-and-turn-control.md`](advisories-and-turn-control.md); the collision made
one of the two permanently unmeasurable by the coverage gate. The two are
genuinely different rules, so neither was dropped: this one — the id no other
document ever cited — was renumbered `R14a` in the source before the migration
pin was captured, and the pointer stub's anchor map records both readings.

## Behaviors & Operations

**B3 — Batch file-change requests are guarded per target.** When the runtime
announces a batch file-change request (the patch-style tool), the write guard
parses every add/update/delete/move target and runs each one through the same
gate, direct-edit, and reservation decisions that govern single writes.
- All targets provable → each target decided on its own; one denied target
  denies the request with a corrective message.
- Request intercepted but targets NOT provable (no parsable change lines, a
  blank path, a target resolving outside the project) → **deny** with a
  corrective message. An intercepted-but-unreadable batch is never waved
  through.
- The outer event itself malformed (no batch envelope present at all) →
  fail-open, logged: the guard cannot know a write was intended.
- Containment recognizes the worktree-companion mount (PR #61, cell mp61-1,
  2026-07-24): a path under the recorded `commands.worktree_companion_mount`
  symlink — the mount `bee worktree new --with-companion` creates for a nested
  repo's own worktree — resolves to its companion-relative form instead of
  being denied as an out-of-worktree escape. Every other out-of-worktree
  target keeps today's denial.

**B3a — Workflow-command requests are shape-checked against the published
catalog.** When a shell request invokes a workflow verb, the guard resolves the
command against the catalog of record — including verbs whose full name is
three words deep (group, sub-group, action) — and validates the required
parameters and value shapes before the command runs. A malformed invocation is
denied with the command, the missing or wrong field, and the corrective shape;
a well-formed one proceeds untouched. Deep verbs previously escaped this check
unvalidated (a silent fail-open); they no longer do.

**B3c — Asking a command for its own help is never shape-checked.** A request
that asks a workflow command to explain itself passes the shape check
untouched, whatever parameters that command requires. Help is how a caller
learns the shape, so the check that teaches the shape may not stand in front of
it — and the denial text itself points the caller at the command's help, which
would otherwise be denied in turn. The exemption is read from the request as
the catalog parses it, not from the raw words: a help word that a preceding
parameter consumes as its own value is a value, not a help request, and the
shape check still applies in full.

**B3b — A shell request is read past its first command and through its
wrappers.** The guard no longer judges a shell request by its opening command
alone. Every command in a compound request — the pieces joined by the
sequencing, conditional, and pipe separators — is read, so a guarded command
hidden behind a harmless one is still seen. On top of that, a command handed to
a shell for interpretation (a shell name invoked with the read-a-command-string
option, or the built-in evaluate verb) has its payload re-read as commands in
its own right, recursively, so wrapping a guarded command in a shell no longer
hides it. Three limits keep the deeper reading from over-reaching:
- Only a wrapper's own payload is re-read. A quoted span that is merely an
  argument — a message, a literal string — stays one opaque word, so a
  guarded verb *named inside* a commit message or an echo is never mistaken
  for an invocation.
- A wrapper's payload is fenced. Commands unwrapped from inside a payload can
  never join with the text on either side of the wrapper to form a command
  that was never written.
- The re-reading is depth-bounded. A nesting deeper than the bound stops and
  marks the reading truncated rather than recursing without end; the marker
  travels with the reading so a consumer can treat a truncated reading as
  unproven rather than as clean.
All three write-guard consumers that reason about a shell request — the
reservation-target extraction, the guarded-command checks, and the
request-shape detectors — read through this same deeper parse, so a wrapper
closes for all of them at once or for none (cell gpd-1, 2026-08-05).

**B23 — Blanket staging reads as a broad write, not as zero targets.** When a
shell request's targets are extracted for the reservation guard, `git add
-A`/`--all`/`-u`/`--update` and `git commit -a`/`--all` (combined short
clusters like `-am` included) set the broad-write marker even though they name
no path — they stage or fold in *every* changed file, which on a shared
checkout can sweep another session's in-progress work into the commit. The
broad-write marker resolves to the `**` target, so the existing reservation
flow blocks exactly when another session holds a reservation and stays a no-op
for a single session. Explicit-path `git add`, plain `git commit`/`-m`, and
`--amend` (matched by exact token, never substring) are untouched (cell bsg-1,
2026-07-26).

**B22 — A malformed question-to-the-human request is repaired when the repair
is mechanical, refused when it is not.** When the runtime announces the
ask-the-human tool, the guard shape-checks the request before the platform's
own opaque validation can reject it. Trigger: any question request. What
happens: a violation whose repair is deterministic and meaning-preserving — a
chip-label heading over the 12-unit limit (B28) — is FIXED, not refused: the
heading is rewritten (first 11 characters, right-trimmed, plus an ellipsis) on
a copy of the request, and the question proceeds with the rewritten input; the
platform is told, in the approval itself, exactly what was changed, and the
human sees a one-line note of the rewrite. A violation with no mechanical
repair — question count outside 1–4, option count outside 2–4, an option
missing its label or description — refuses with the specific correction, and a
refusal always wins over any repair collected in the same request: the mixed
case refuses. Odd shapes still fail open. What each actor observes: the asker's
question reaches the human instead of dying on a label-length technicality;
the original request object is never mutated — the rewrite rides a replacement
copy (ask-guard-autofix D1/D2, cell ag-1, 2026-07-23).

**B22a — The repair escalates the question to the human; it never pre-approves
it.** The repaired request is announced to the platform as an *escalation*
(`permissionDecision: "ask"`), not as an approval. The distinction is the whole
behavior: for the ask-the-human tool the platform's approval prompt IS the
question the human answers, so an approval verdict answers the prompt away —
the tool then returns with no selection and the asker falls back to its own
default, swallowing the very question the repair existed to save. The
escalation verdict carries the rewritten request with it, and forces the prompt
even where the permission mode would otherwise skip it. Observed and fixed
2026-08-03: a 13-character heading tripped the repair, and the human never saw
the question.

**B28 — The heading limit is counted the way the platform counts it, and the
repair runs only where it is provably safe (js-parity-cleanup D3 as corrected by
jp-9, 2026-08-04).** Trigger: shape-checking a question's chip-label heading.
What happens: the length is measured in the platform's own unit — the unit its
external validator uses, in which a character outside the basic range counts as
two — because a guard that measures a limit differently from the validator it
exists to satisfy will wave through exactly the requests that validator then
rejects. Every other length cap in this runtime counts characters instead; this
one is deliberately the exception, and it says so where it is written. The
repair is narrower than the check: a heading that is plain ASCII is rewritten
and the question proceeds, while a heading carrying any character outside that
range is not rewritten at all — truncating a paired character in the middle is
not a meaning-preserving repair, and our agreement with the platform on where
such a pair may be cut has never been proven. What each actor observes: an
over-long ASCII heading is repaired and announced exactly as B22 describes; an
over-long non-ASCII heading falls through to the guard's unported branch, which
is an open gap named below rather than a working path.

## Business Rules

- R3 — An intercepted batch change with unprovable targets is denied, not
  fail-opened (codex-runtime-parity D2, strengthening).

- R3a — Depth of reading is a property of the request, not of a consumer. Every
  guard decision that reads a shell request reads the same compound-and-wrapper
  parse; a reading that hit the depth bound is marked truncated and is treated
  as unproven, never as clean (cell gpd-1, 2026-08-05).

- R14a — The write guard's command-shape recognition accepts both the unified
  dispatcher form (group + verb) and the retired per-command helper form. The
  retired form is a transition affordance for hosts whose vendored tools predate
  the unified surface — it is slated for removal once hosts have upgraded (a
  debt item tracks it), and its recognition never revives the deleted scripts
  themselves (decision bbc6bcea, D3).

- R22 — A question-request violation is repaired only when the repair is
  deterministic and meaning-preserving; everything else refuses with the
  specific correction, and a refusal always beats a repair found in the same
  request. The repair is announced — to the platform in the escalation, and to
  the human as a one-line note — never applied silently (ask-guard-autofix
  D1/D2, 2026-07-23; verdict corrected 2026-08-03, see R23).

- R23 — No advisory verdict the guard emits may carry a permission approval.
  A repaired question escalates to the human; a soft reservation notice emits
  its warning as context and nothing else. The guard's only permission verdict
  is a refusal — anything short of a refusal leaves the host's ordinary
  permission flow exactly as it found it. An approval verdict attached to an
  advisory buys the guarded call more permission than it had, and on the
  ask-the-human tool it destroys the answer outright (2026-08-03).

- R27 — The chip-label heading limit is measured in the platform validator's own
  counting unit, not in characters — the one deliberate exception to this
  runtime's char-based length caps — and the automatic repair is restricted to
  plain-ASCII headings, because no truncation of a paired character has been
  proven to match the platform's own (js-parity-cleanup D3 as corrected by jp-9,
  2026-08-04).

## Edge Cases Settled

- A change line with a whitespace-only path counts as unprovable → deny (found
  and pinned during matrix construction).

- A program whose own name merely ends in a shell name's letters is not a
  wrapper: only a real shell name, invoked with the read-a-command-string
  option, opens its payload for re-reading (cell gpd-1).


**A shell request the guard cannot resolve statically is refused, not
resolved.** Three shapes reach the guard as unreadable and are denied rather
than executed and checked afterwards (proven 2026-09-01 while building
`.claude/skills/verify-bee`, and hit again 2026-09-08 during a capture drain):

- **An unexpanded `$VAR` in a write target or in command position.** The guard
  sees `$SP/out.sh`, cannot canonicalise it, and refuses by name — its remedy
  line says to expand the variable first or pass a plain in-worktree path.
  A literal dollar in a filename must be escaped or quoted so the shell never
  expands it.
- **A write after a `cd` in the same compound command.** The refusal applies to
  relative targets only: the target is resolved against the request's own
  worktree root, not against the directory the compound command would have
  moved to, so the write is refused instead of landing somewhere the guard never
  checked. An absolute target after a `cd` is checked normally
  (guard-cd-absolute-targets D1, docs/history/guard-cd-absolute-targets/CONTEXT.md).
- **A redirect to an absolute path outside the worktree.**

The consequence for tooling: a harness that drives bee against an out-of-tree
sandbox ships as an executable script invoked by its literal absolute path,
never as inline compound shell.

## The comment arm and the comment ratchet

No comment may be written in code in this repository. Two layers hold the rule:
the write guard refuses the write for a hooked agent, and a ratchet test in the
declared suite goes red when any file's comment count rises above its committed
baseline (38e323d6, 80ec3cd1, c2477366). The why a comment used to carry has two
homes and no third — a `docs/knowledge` concept whose Pointers name the file, or
a `bee decisions log` entry (0ee8248d) — and the rule is stated where agents read
it, as the marked rule `agents-no-code-comments` (002a935d).

**The switch.** One config key, `no_code_comments` (boolean, default false),
turns the arm on (e3bf4a57). The arm reads it through the guard's own merged
config read (`read_config`, `write_guard/store.rs`), which uses the ordered
layered config (global, `.bee/config.json`, `.bee/team.json`, `.bee/config.local.json`)
so higher layers win as for every other key. A host that onboards bee
gets the hook code and the doctrine line and refuses nothing until it sets the
key — `scripts/` exists in most hosts, and an always-on arm would refuse a host's
own code the moment it installed bee. The store the key is read FROM follows the
worktree grant (`packages/bee-rs/crates/bee/src/hooks/adapter.rs`): a GRANTED feature worktree reads its own
`.bee/config.json`, so a branch that predates the key is never refused; an
UNGRANTED worktree reads main's store, so main's key decides for it.

**The files in scope.** The guard reads the language from the file name, or
from the `#!` line of a file with no extension (`guard_lang`). It covers a file
of a known language in each folder of a project. It does not cover `docs/`,
`.bee/` (but it covers `.bee/verify/`), or a vendored or generated folder
(`in_guard_scope`). The rejected option was the list of code folders of this
repository: it made the switch do nothing in a host. The ratchet still uses that
list (`under_code_root`, `code_lang`), so its counts do not move when the guard
learns a language.

**What counts as a comment line, and what passes.** A doc comment is a comment,
because it carries the why in code as a plain comment does. A `#!` line, a Rust
`SAFETY:` comment, a license header at the top of a file and a comment that a
tool reads pass. A directive belongs to its language, so `noqa` in a TypeScript
file is a plain comment. To allow a new tool, add its directive to the list of
its language (`is_tool_directive`). The ratchet does not use that list.
The JavaScript `global` and `globals` directives pass only in a block comment,
because ESLint reads them only there and a line comment with these words is prose.

**The request shapes the arm can read.** The arm runs per target, after the
config guard and before the worktree-first guard, and it skips the `**`
broad-write sentinel. It reads:

- `Write` — `tool_input.content` is the whole proposed file.
- `Edit` and `MultiEdit` — `reconstruct_target_text` (`write_guard/main.rs`)
  rebuilds the WHOLE proposed file from disk plus the replacement, so line
  numbers, block-comment state, the shebang and the license rule all see the
  full file rather than a fragment.
- A `Bash` heredoc whose body is redirected into a code path — `heredoc_writes`
  (`write_guard/guards.rs`) pairs each body with its `>` or `>>` target, and an
  append is judged against the file it would extend.
- `apply_patch` — `apply_patch_added_lines` (`write_guard/detectors.rs`) returns
  the added lines per `*** Add File:` / `*** Update File:` target, and the arm
  judges those added lines alone.

It CANNOT read a Bash write with no readable body — a `sed -i`, a `cp`, a
redirect from a command's output. That shape is allowed through, by design: the
arm refuses only what it can prove, and the D2 ratchet catches whatever reaches
the tree anyway.

The comparison is old-versus-new as a multiset of trimmed comment text
(`added_comment_lines`), so moving a comment, deleting one, or reindenting one
passes; only a comment that was not there before refuses. The refusal gives the
fix with the line (better-hard-reminders D2): write the same code without the
comment, and put the why in the knowledge page or in the decision log. It names
the page that anchors the file and has the fewest anchors, so the reader gets
the most exact home. It reaches the host as exit 2 on stderr like every other
write-guard deny.

A herded worker (`BEE_HERDING_WORKER`) gets the reduced guard, which also runs
this arm through the same `comment_write_denial` as the full guard, because
workers write most of the code and a ban that skips them does not hold
(better-hard-reminders D1, D3). A second copy of the arm would drift.

**The known limitation.** The comment predicate is a line predicate, not a
parser: a line that STARTS with `//` or `#` inside a string literal counts as a
comment. One such line exists today
(`packages/bee-rs/crates/bee/src/hooks/session_close/html.rs`, a `// expand a project row…` line inside an
embedded script string). A false red there is fixed by rewriting the string —
never by an allowlist.

**The ratchet.** `.bee/comment-baseline.json` holds `{"files": {path: count}}`,
keys `/`-separated on every platform, written sorted from a `BTreeMap` so the
bytes are identical across runs. `bee dev comment-baseline --check` reports every
file above its baseline and fails; `--write` lowers and drops entries and REFUSES
to raise one, naming the file. Both are source-checkout-only verbs. The seed is
taken once from the per-file MAXIMUM over main and every unmerged `wt/*` branch
(0add770d), so a sibling feature that merges after the seed cannot push a file above its
baseline and turn CI red; after those merges, `--write` lowers every entry that
now sits above the tree. A count that rose from a merge is fixed by deleting the
merged comment lines, never by raising the entry. The declared suite carries the
fence as the bin unit test
`devtools::comment_baseline::tests::every_code_file_is_at_or_below_its_comment_baseline`,
and the end-to-end refusal as
`a_comment_guard_deny_reaches_the_host_as_exit_two_on_stderr`
(the removed `hook_contracts.rs`; no automatic check covers the refusal now). The baseline and its test are this repository's own
and never ship to a host.

<!-- bee:not-a-deferral: D6 records the batched cleanup as separate grooming work; nothing here promises a date -->
The comment lines that already exist stay for now: removing them is separate,
batched grooming work, module by module, and each batch moves every un-homed why
into `docs/knowledge` or the decision log before it deletes the comments and
lowers the baseline (69326d15).
<!-- /bee:not-a-deferral -->

## Open Gaps

- An over-long heading containing any non-ASCII character reaches a branch that
  hands the request off to a runtime that no longer exists, so nothing repairs
  it and nothing refuses it in this guard's own terms. The safe half is
  correct — such a heading is never truncated blindly — but the fall-through is
  a dead delegation signal, not a decision. Closing it means either proving a
  paired-character truncation matches the platform's, or turning the branch into
  an explicit refusal that tells the asker to shorten the heading itself
  (js-parity-cleanup D6 scoped the live delegation signals out and filed them;
  this is one of them).

## Pointers (implementation)

- Batch guard: `packages/bee-rs/crates/bee/src/hooks/write_guard/mod.rs` (formerly packages/bee/hooks/bee-write-guard.mjs) (`extractApplyPatchTargets`).

- CLI-shape guard incl. 3-token verb resolution: `packages/bee-rs/crates/bee/src/hooks/write_guard/mod.rs` (formerly packages/bee/hooks/bee-write-guard.mjs)
  against the `command-registry.mjs` catalog. Evidence: cell du-2 (trace purged from .bee/cells/),
  `docs/history/dispatcher-unify/`.

- Help exemption: `check_cli_shape` in
  `packages/bee-rs/crates/bee/src/hooks/cli_shape.rs` breaks out of the segment
  when `parse_cli_flags` produced a `help` key, before `validate`. No registry
  entry declares a `help` property, so the key can only be a help request.
  Test: `asking_a_subcommand_for_its_help_reaches_the_help_surface`
  (same file; removed, and no automatic check covers the help path). Provenance: cell `chsg-1`, commit 8dd2e846.

- Deep command reading: `tokenize_deep` / `expand_wrappers` /
  `is_wrapper_shell_name` in
  `packages/bee-rs/crates/bee/src/hooks/write_guard/guards.rs`, consumed by
  `find_git_invocations` (`paths.rs`), `checks.rs`, and `detectors.rs`. Tests:
  the removed `write_guard` unit tests (`sh_bash_eval_wrapper_around_a_git_verb_is_now_refused`,
  `nested_wrapper_still_refuses`, `tokenize_deep_never_expands_a_quoted_span_that_is_not_a_wrapper_payload`,
  `tokenize_deep_bounds_recursion_and_flags_truncation`; no automatic check covers the
  refused wrapper forms or the recursion bound). Provenance:
  `.bee/cells/archive/guard-parser-depth/gpd-1.json`, commit 98888896. HEREDOC bodies are fenced BEFORE
  that deep read (`fence_heredocs`, ahead of `tokenize_deep` in
  `extract_bash_targets`): `<<`/`<<-` with quoted, unquoted, and dash
  terminators, several heredocs per line in operator order, unterminated
  bodies failing safe as skipped content — heredoc CONTENT can never become
  an extraction target, while the operator's neighboring real redirects keep
  byte-identical extraction and `<<<` here-strings are untouched
  (guard-heredoc-fencing cell ghf-1, 2026-08-11; friction row 570's residue —
  a body word had been denied as a write target repeatedly, including a
  live cells-add refusal over the word "it").

- Question-schema guard + auto-fix: `check_ask_user_question` in
  `packages/bee-rs/crates/bee/src/hooks/write_guard/detectors.rs`
  (`AskResult::{Allow, Deny, Fixed}`); verdict emission in the same module's
  `main.rs` (`fixed_ask` branch — stdout JSON `hookSpecificOutput` with
  `permissionDecision: "ask"` + `updatedInput`, exit 0; deny path unchanged,
  exit 2 + stderr). The advisory reservation branch below it emits
  `additionalContext` only, no verdict. Tests: the removed `write_guard` unit tests
  (`ask_long_header_is_auto_fixed`, `intent_reservation_allows_with_warning`). No automatic check covers these two now.
  Provenance: cell ag-1 (trace purged from .bee/cells/), commit 52dad26 (Node original).
- Heading counting unit and the ASCII-only repair (B28/R27):
  `textutil::utf16_len` (`packages/bee-rs/crates/bee/src/textutil.rs:51`) called
  at `packages/bee-rs/crates/bee/src/hooks/write_guard/detectors.rs:193` — the crate's only caller of that
  helper, with the reason written beside the call; the repair's ASCII guard and
  the delegation fall-through are at `detectors.rs:236-240`, the rewrite itself
  at `detectors.rs:241-243`. Full text-measurement rule:
  `areas/rust-runtime/text-measurement-and-the-two-counting-units.md`. Evidence:
  trace `.bee/cells/archive/js-parity-cleanup/jp-9.json` (full suite 1006 passed, 0 failed, 2026-08-04);
  the finding that produced it is judge decision bc2e2d44.

- Comment arm and ratchet: the code-root, code-file and comment-line predicates
  plus the added-lines diff live in `packages/bee-rs/crates/bee/src/comments.rs`;
  the verb, the seed, the lower-only rule and the ratchet test live in
  `packages/bee-rs/crates/bee/src/devtools/comment_baseline.rs`; the committed
  counts live in `.bee/comment-baseline.json`. The arm itself is the
  `comment_write_denial` function in `write_guard/main.rs` with
  `first_added_comment` / `comment_guard_denial`
  (`packages/bee-rs/crates/bee/src/hooks/write_guard/main.rs`), fed by
  `reconstruct_target_text` (same file), `heredoc_writes`
  (`write_guard/guards.rs`) and `apply_patch_added_lines`
  (`write_guard/detectors.rs`). Tests: the `comment_guard_*` cases in
  the removed `write_guard` unit tests, `a_comment_guard_deny_reaches_the_host_as_exit_two_on_stderr`
  (the removed `hook_contracts.rs`; no automatic check covers the refusal now), and the ratchet in `comment_baseline.rs`'s own
  test module. Provenance: feature `no-code-comments`, cells ncc-1 through ncc-4
  (`docs/history/no-code-comments/CONTEXT.md`).

## Cross-project refusal — another project's tree is never read from this session

Read when: a Read, Glob, Grep or shell call was refused with "bee cross-project
guard:", or you are changing which paths count as another project.

The rule and its four decisions are cross-project-guard D1-D4
(`docs/history/cross-project-guard/CONTEXT.md`). The check is `cross_project_denial` in
`packages/bee-rs/crates/bee/src/hooks/write_guard/cross_project.rs`, called from
`run_native_with_roots` right after the `hook_enabled` switch, so it runs in
every phase (idle included) for leaders and workers. It looks only at Read,
Glob, Grep and Bash/exec; a write outside the root was already refused by
containment.

- Ownership (D1): this project is the store/main root, the work root, and any
  directory whose `.git` resolves to the same git common dir (its worktrees).
  Anything else is walked up to the nearest ancestor holding `.git` or
  `.bee/onboarding.json`; a different root is another project. A directory in
  no repo that has a direct child root also counts, so `ls` of a folder of repos
  is refused. `/`, HOME and the system temp dir never count as a root or as such
  a folder: without the temp exclusion every `/tmp` fixture of another run made
  `cd /tmp` a refusal.
  Every root, git common dir, temp dir, allow entry and resolved candidate is
  canonicalized with `dunce::canonicalize`, so on Windows both sides of a
  compare carry the plain `C:\…` form; `std::fs::canonicalize` gave the
  verbatim `\\?\C:\…` form on one side only, and a refusal printed that prefix
  (windows-runtime-tests D1, D3).
- Temp clone exemption (xia-temp-clone D1-D3, `Scope::is_throwaway_clone`): a root strictly below the
  system temp dir whose `.git` is a directory and that holds no `.bee` directory is not another
  project, at both return sites of `other_root`, so a xia session reads its own throwaway clone with no
  allow entry. Limits: any root under temp that holds a `.bee` directory, a `.git`-only repo outside temp, and a linked
  worktree (`.git` is a file) stay refused. The waggledance registry is not consulted here, because
  `other_root` runs before the registry is resolved and a registered project holds `.bee`. The key is
  the directory, not `onboarding.json`: a bee workspace with a `.bee` directory but no `onboarding.json` slipped through the
  file key and broke the supervisor registry test (xtc-2).
- Allowed despite a match (D4): `guards.cross_project_allow` in `.bee/config.json`
  (and the local overlay), `permissions.additionalDirectories` of
  `~/.claude/settings.json`, `<root>/.claude/settings.json` and
  `settings.local.json`, and the harness-owned surfaces `harness_allowlisted_target`
  already exempts. `guards.cross_project_allow` is a governed key in
  `config_governed_view` / `diff_governed_views` (`write_guard/guards.rs`), so
  `bee config set` and an agent Edit/Write that adds or changes it are refused;
  only the user edits it. No environment variable turns the check off; HOME is
  read only to expand `~`. An allow entry is kept when it starts with `/` or `~`
  or is absolute for the platform (`C:\…` or `C:/…` on Windows); a relative entry
  is dropped. Before windows-runtime-tests D1 a Windows absolute entry was
  dropped without a word, so the user's allow did nothing on Windows.
- Shell candidates (D2): the hook cwd, plus every token of
  `tokenize_deep(fence_heredocs(command))` that starts with `/` or `~`, or is a
  relative path with a `..` segment, with a leading `--flag=` stripped. A
  relative token resolves against a base that starts at the hook cwd and moves
  with each `cd` in token order: a relative `cd` target joins onto the base, an
  absolute or `~` target replaces it, so `cd ../folder && cat child/x` checks
  `folder/child/x`. A relative token without `..` is not a candidate, which keeps
  `cat src/a.rs` free; without the `..` rule `cat ../../sibling/package.json`
  exited 0 because only `/` and `~` tokens were looked at. The base follows `cd`
  textually and ignores subshell scope and `cd -`.
  "Absolute" here, and for a short-flag tail (`-I/x`) and a Glob pattern
  prefix, means a leading `/` or `~` or a platform-absolute path, so a Windows
  `C:/…` token is a candidate too (windows-runtime-tests D1).
  The hook root is itself resolved from the cwd, so the cwd candidate only fires
  when a caller hands in a root and a cwd that disagree; the removed unit test
  called the check directly for that reason.
- Refusal (D3): names the path and the other root, says not to read or work it
  here, and gives the remedy CLI first: `waggledance state <project-id>`, then
  `waggledance dispatch --project <project-id> --leader --request-id <id>`, with the
  MCP tools `waggledance_ask_state` then `waggledance_dispatch` (`leader: true`, same
  `request_id`) as the fallback (waggledance-cli-first D4, D2,
  `docs/history/waggledance-cli-first/CONTEXT.md`); the research sentence names the temp clone route first (clone into a fresh `mktemp -d` dir and read it
  there, contract dd5fe2a7, xia-temp-rollout D1-D3: the xia skill port-protocol step 2 and the shared cross-project playbook teach the same route); only a repo that must be read in place needs the user to add its
  path to `guards.cross_project_allow`. Tests: the `cross_project_*` cases in
  the removed `write_guard` unit tests and `verbs/config.rs`; the Windows path forms are
  pinned by `cross_project_allow_honors_native_absolute_entry`,
  `cross_project_allow_filters_out_relative_entries` and
  `cross_project_denial_for_absolute_path_never_carries_verbatim_prefix`.
  All were removed. No automatic check covers the refusal of another project or the allow list.

### Supervisor grant — a supervising repo reads a managed project's bee store

Read when: a managed project's `.bee/` or `docs/knowledge/` read is refused from a repo that supervises
waggledance, or you are changing what that grant opens. Rules are supervisor-read-scope D1-D5 and supervisor-read-scope D7
(`docs/history/supervisor-read-scope/CONTEXT.md`).

- Opt-in (D1): `guards.supervises: "waggledance"`, governed in `config_governed_view` /
  `diff_governed_views` beside `guards.cross_project_allow`. Only that key is governed: `worker_outward` and
  `memory_root` are user toggles, so locking the whole `guards` subtree was rejected.
- Registry (D2): `waggledance_registry_roots` in `cross_project.rs` runs `waggledance list --json` (kept unchanged under waggledance-cli-first D5) only
  after a candidate already resolved to another project, so a repo without the key pays nothing. The 2 s
  kill and fail-closed result exist because a hang or panic reads as allow on a fail-open host. No cache:
  the registry is the owner's authority. A binary that resolves inside this project is never used.
  The guard's root list and the handoff door's `waggledance_list_projects` share one `list --json` call
  but parse it separately on purpose: the door needs a row `id`, the guard does not. Folding the guard
  onto the id-requiring parse (auto-handoff-on-due ahd-1) dropped id-less rows, so a registry naming the
  project only by `root_path` read as unreadable and the supervisor grant broke
  (`cross_project_supervisor_a_registry_naming_the_project_grants_the_read`, removed; no automatic check covers the grant); ahd-2 split them back.
- Match (D3): canonical root or shared git common dir, so the stale `/home/...` roots waggledance still
  holds and `--wt--` worktrees count as managed.
- Surface (D4): `.bee/**` and `docs/knowledge/**` minus secret-shaped files and `config.local.json`.
  `is_secret_path` checks a basename, so a directory-wide Grep would print secrets; `holds_secret_below`
  refuses such a directory.
- Shell (D5, D5a): the grant never trusts the shared `tokenize_deep` for structure. `lex_shell` in
  `cross_project.rs` accepts only a plain pipeline: blank-separated words joined by a single `|`, a small
  word alphabet outside quotes, no `$` or backtick in any span, and the two exact words `2>/dev/null` and
  `2>&1`. Everything else (`;`, `&`, parentheses, braces, globs, redirects, backslash) refuses the grant.
  Why: three judge rounds hid a second command or a secret read past token-level checks: a `\"` inside
  double quotes, a shell function `cat () ( rm … )`, then `jq -L <m>/.bee 'import "config.local" as $c'`
  and a `--`-prefixed operand. The shared tokenizer splits commands for best-effort target detection, not
  as bash does; that gap in the base guard is backlog item "Write-guard tokenizer ignores
  backslash-escaped quotes". On top of the grammar: heads `cat head tail wc ls jq` plus the two bee report
  verbs; `jq -L` refused; a shell directory candidate is walked for secrets like a Grep path.
  `sqlite3` and `sort` run programs and a `/x/bee` head runs any binary, so none is granted.
- Refusal text (D7): with the key, the refusal adds the rule that tripped and the readable surface, or that
  the registry was unreadable, or that the project is unmanaged; without it, byte-identical to before.
- Tests: `cross_project_supervisor_*` in the removed `write_guard` unit tests, `verbs/config.rs` and `hook_contracts.rs`. No automatic check covers the supervisor grant now.

Owner setup, in order: hand-edit `guards.supervises` into the supervising repo's `.bee/config.json` (the
guard refuses `bee config set` and agent edits to it); refresh that repo's `.bee/bin/bee` to the release
that carries the grant, because source that ships without the reinstalled binary is inert; then Read
`<managed>/.bee/state.json` as a smoke check. `--root` for measuring a managed store is in
`areas/okf-profile/critical-bar.md`.

## The merged config the guard reads is one ordered list of layers

Read when: the write guard, `hook_enabled` or any config reader disagrees about which file wins, or you add a config file (`team-global-config D1-D5, D13`).

- `config_layers.rs` is the only place that names the layers and their order: global (`$BEEHIVE_CONFIG_DIR/config.json`, else `$XDG_CONFIG_HOME/beehive/config.json`, else `~/.config/beehive/config.json`), tracked `.bee/config.json`, `.bee/team.json`, `.bee/config.local.json`, with the highest winning. The strict reader, the compaction fail-open reader and the preamble fail-open reader call it and differ only in what they do after the merge (advisor strip) and in the corrupt-file warning, never in the layer list (`team-global-config D2, D3, D5`).
- The global layer drops `guards`, `gate_bypass` and `hooks` before the merge (`team-global-config D4`), so one file in the user's home cannot switch the write guard off or auto-approve gates in every project. `.bee/team.json` keeps only the team table (`team`, `herding.agents`, `herding.agent_command`); any other key in it never reaches the merge (`team-global-config D1`).
- The `models`-to-`team` fold runs once on the merged object (`team-global-config D13`). Folding per layer would let a `models` key in a lower layer shadow a `team` key in a higher one.
- The corrupt-file policy was recorded as silent for the preamble reader; its code warns like the other two, so the three readers keep one warning and only the strict reader adds the global-file hint.
- Before 2026-12-25 the default global dir resolved to none under `cfg(test)`. That form is gone, so a new test must pass a temp dir to the builder or set `BEEHIVE_CONFIG_DIR`, or it reads the developer's home. Find the key lists by searching `GLOBAL_FORBIDDEN_KEYS` and `TEAM_FILE_KEYS`.
- The outward guard reads its configured `cli` command slots from both `team` and `models` (guard-config-and-class D1). It loads the merged config without the `models`-to-`team` fold, because the fold drops `models` whenever `team` exists, so a slot declared under `models` never reached the check. Fixing only the lookup in `configured_cli_command` passes a models-only test and still fails a config holding both keys.
- A bound lane whose recorded route class is `research` is refused any Edit/Write outside `docs/` and `.bee/` (guard-config-and-class D2; the check sits in `check_write` right after the phase is read, before the phase dispatch, so it holds in every phase). The refusal names the class and the remedy that records a route, `bee state route --set --class <c> --lane <lane>` (`bee orient --class <c>` only prints a class and records nothing; guard-config-and-class D2 as amended). Only `research` carries a write rule; the class is read from the acting record's `route.class`, so a session with no recorded route is unaffected.

## The memory-note arm — every memory note must point at its real home

Read when: a Write, Edit or MultiEdit under `<home>/.claude/projects/<dir>/memory/` is refused for a memory note with no `Home:` line, or a PostToolUse or Stop block names memory notes after a shell or patch tool call.

Owner feedback saved as a private memory note never reached the framework (owner-rules-enforced R5), so a memory note must hold a line starting `Home:`. The trigger is the artifact (a file in a memory dir, `MEMORY.md` excepted), never the note's own `type:` label: the first version keyed on `type: feedback` and a `type: user` note walked past it (mgc-1, patterns 20260713 and 20260729).

The refusal and the Stop finding print the FIX as one command that holds the note text, then the `Home:` pointer line to write (better-hard-reminders D2). Why: a FIX that only named the two homes left the agent to compose the dispatch, and the note stayed private. In the bee source repo, known by `packages/bee/LEADER.md`, the FIX names that project's `LEADER.md` and prints no command, because the leader would send to itself. Two limits make the command run as printed: the frontmatter and leading hyphens go, because `waggledance` reads a value that starts with `-` as a flag; and a note that matches a secret pattern of `verbs/decisions` prints `<text>` in place of the note, so a hook message never repeats a credential. The request id comes from the note text, so a second send of one note is not a second dispatch.

- Before the write: Write, Edit and MultiEdit are judged on the resulting text, in the branch that already exempts the harness memory root from the containment deny, so an Edit that drops `Home:` is refused. A request whose text cannot be rebuilt (an Edit on a missing file) is allowed: the tool fails by itself.
- After the write: a Bash, exec or apply_patch call is not judged before it runs. The activity hook (PostToolUse) and the Stop hook scan the in-scope project memory dirs under `<home>/.claude/projects/` (scope below) for a regular file at any depth, only the top-level `MEMORY.md` excepted (`memory/sub/MEMORY.md` is a note), changed since the session started with no `Home:` line, and block with each path and a FIX to rewrite it with the Write tool or delete it. The Stop block follows the claims block: once per turn end, advisory in a herding worker. The live scan is `unhomed_memory_notes_listed` in `write_guard/memory_note.rs`.
- Scope of the after-the-write scans (memory-scan-project-scope D1, cell msp-1): the session-start snapshot, the PostToolUse/PostToolUseFailure scan and the Stop scan cover only `<home>/.claude/projects/<key>/memory/` where `<key>` is the Claude project key (`encode_project_dir`) of the hook cwd, of the hook root, of the control (main checkout) root, or of any root `git worktree list --porcelain` names for them (`memory_scope` in `write_guard/memory_note.rs`), and the carried named list is filtered by the same scope. Why: a jarvis session wrote a no-`Home:` note under its own project key after a beehive session started, and the beehive PostToolUse block named it — a session cannot fix another project's note, and only the key tells the two apart. The PreToolUse Write/Edit/MultiEdit guard is unscoped and still refuses a no-`Home:` note in every project's memory dir. A session started in a subdirectory is covered through its own cwd key; a worktree added after the session started is covered at its next scan because the listing is read per hook call. One listing names every worktree of a repository, so git runs for a root only when no earlier listing of the same call names it (lean-prompt); it ran three times after each Bash call before, and printed the same list each time. This holds while a listed worktree path still belongs to the repository that lists it. The removed unit tests seeded notes under the key of the test's own root and named a second in-scope project explicitly; a new test must do the same.
- Rejected: parsing the shell command before it runs. Seven tester rounds each found a new spelling that hid a note write (heredocs, option order, path hops, reader programs that run another program), because predicting a command's effect is always one shape short; the file on disk after the tool ran cannot hide. Do not rebuild a shell-command denylist for memory notes.
- Inside the scope, a note is judged by the session-start snapshot (below) and not by its mtime, so one changed before the session started is ignored (a session with no snapshot falls back to the note's max(mtime, ctime) against the session start on its first scan); a note written by a tool the hook does not list (a custom MCP writer) is caught only at Stop. Memory files of other tools are out of scope.
- The shell tokenizer in `write_guard/guards.rs` keeps `|` glued to a single `>` (noclobber override `>|`); a redirect form the tokenizer cannot see is a bypass, so test each redirect spelling through the full guard entry.
- The scan follows symlinked directories under `memory/` with a visited set of canonical paths (each real dir once, a loop ends), reads bytes and judges lossy UTF-8 so a non-UTF-8 note is never skipped, and counts a note as changed, when the session has no snapshot, when the latest of its mtime and status-change time (ctime on Unix, `created()` elsewhere), for the link and for its target, is at or after the session start: `mv`, `cp -p`, `ln` and `tar x` keep an old mtime and still move ctime. A test cannot backdate ctime, so an "older than the session" test seeds a session start in the future. Only the session's own project scope is scanned (point above). Guard and scan share one predicate, `is_note_relative` in `write_guard/memory_note.rs`; keep them in step.
- A note counts as changed since the session started by a start-of-session snapshot, not by times alone: `session_init` stores every note's path with a (dev, inode, size, mtime, ctime) stamp in the session record (`memory_notes_snapshot`; `.bee/sessions/` is untracked), and a note whose path is absent or whose stamp differs is changed. Rejected: carrying directory touch times down the walk (rounds 4-5) — a moved old directory and a new file in a subdirectory both bump the directory's times, so no carry rule named the first without also naming the second's old siblings. The snapshot covers only the own-project scope, and the mtime/ctime rule is only the fallback for a session with no snapshot (the `activity` fallback record, `started_at` of the session record read before the hook writes it, ten minutes back when none exists): the first scan judges each note by its own max(mtime, ctime) against `started_at`, then writes the snapshot; the Stop scan never writes it. Snapshot keys are the path itself when it is valid UTF-8 and `hex:` plus the hex of the path bytes (UTF-16 units on Windows) otherwise, never `to_string_lossy`: two non-UTF-8 names such as `\xff.md` and `\xfe.md` lossy-match and one stamp would overwrite the other, naming an untouched note. Holds on Unix, where ctime cannot be set from userland; elsewhere the stamp falls back to size and mtime.
- Named notes persist: each PostToolUse, PostToolUseFailure or Stop scan stores the paths it names in the session record (`memory_notes_named`), and the next scan re-checks that list first, naming a listed note while it sits under an in-scope project memory dir (the same scope as the scans, so another project's note is dropped from the list) and has no `Home:` line, whatever its touch time (a path with a `..` segment is never in scope), and dropping it once it has `Home:`, is gone or is out of scope. Why: a session whose first event is a PostToolUse gets a fallback record from `activity::minimal_record` with `started_at` of now, and without the list Stop would judge the note older than the session and stay quiet. PostToolUseFailure reuses the existing activity registration.
- Test pitfall: the scan reads the process `HOME`, resolved once at each hook entry through `activity::harness_home`. A unit test that ran the Stop or activity entry had to hold `hooks::ScratchHome` (a scratch `HOME` under `herding_env_lock`), or it read the real `~/.claude` or another test's scratch notes. `ScratchHome::ensure` skipped the lock when the thread already held one, because the lock was not reentrant. An integration test that spawned a hook set `HOME` to a scratch dir (the removed `hook_contracts.rs` `run_hook`, the removed `pi_plugin_contracts.rs` `real_bee`). These helpers and tests were removed on 2026-12-25; no automatic check covers the scan. A new test that spawns a hook still sets `HOME` to a scratch dir.
