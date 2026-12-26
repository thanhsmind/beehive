---
type: bee.area
title: "Workflow State — completion teeth, the judge verdict, and the archive transaction"
description: "What a unit must prove before it may be completed — proof scaled to change-class × lane, a diff_stats-backed test-shape guard, and the older hard door for red-first branches — the structured append-only judge verdict with its honest independence stamp and the reopen it can force on an already-capped unit, why archiving a cell is a journaled transaction serialized against every other mutator, why a unit that changed files does not complete until a commit claims it by name, and how a cap records which knowledge concepts changed a decision."
timestamp: 2026-08-06
bee:
  id: workflow-state-cells-completion-judge-and-archive
  lifecycle: active
  areas: [workflow-state]
  required_context: [areas/workflow-state/overview.md]
  decisions: ["leader-call-thrift D1 (a cap names every missing answer in one refusal; the judge override is written only after every check passes)", "self-correcting-loop D3/D4/D5 with Validating amendments Δ5-Δ6 (behavior-class completion teeth, judge-verdict schema, risk-scaled goal-check judge)", "gh-issue-fixes-172 D-GHF-C (the judge cap-guard: a needs-revision verdict blocks completion absent an audited override)", "565e68d0-327f-404e-b49e-d1c61ba81bfd (unchanged: the goal-check judge is never the user-invoked independent review)", "test-economy D1/D2/D3/D8 (proof-tier by change_class × lane replaces the flat behavior-vs-advisory split; diff_stats-backed test-shape guard at cap; the D8 negative-control floor — amending self-correcting-loop D3's completion door and narrowing decision 0009 / e54878b1 / 8ef2bae6 to the red-first branches only)", "derived-check-hardening E1/E9 (the cap door cross-checks the impact registry and warns, never refuses; the residual ships open and named)", "derived-check-hardening E6 (capCell resolves behavior_change from the top-level field or trace.behavior_change, forward-only)", worker-conformance D1/D10/D12/D14 (per-unit authored evidence stops being a completion precondition — exactly two doors become non-blocking recorded warnings; absence of proof is stamped as a distinct inert marker that arms only the feature-boundary door), "worker-conformance D11 (the feature-level trailing test-coverage door inherits the same treatment: an asserted pass with nothing recorded does not discharge it) + wc-2c (a withdrawn test unit owes no coverage and stands in for none)", worker-conformance D2 as corrected (the highest-risk lane raises the behaviour-bearing classes only — refactor/formatting stay suite-green and a coverage-authoring unit stays targeted-green even there), "worker-proof (the registered-execution-worker completion door for small-lane-or-larger units, escaped by a recorded inline reason; cell wp-1, commit 57738faa, 2026-08-04)", "hook-teeth D6/D7 (docs/history/hook-teeth/CONTEXT.md, 2026-08-04 — one commit per unit becomes a completion door: the unit's own commit trailer is verified over the feature checkout's recent history)", "knowledge-one-home D3/D4 (docs/history/knowledge-one-home/CONTEXT.md — the cap-time sync door: ownership, applied_at, and prediction checks REFUSE, never warn — the derived-check-hardening E1 precedent does not apply here; --sync-ack is the one recorded escape)", "knowledge-in-the-flow D4 (cell-level knowledge delta recorded on cap and finish)", "knowledge-useful-rules CONTEXT.md D5 (cap records which concepts changed a decision)", "token-spend-cuts D5 (standard-lane judge-debt door skips a capped behavior_change cell whose trace.changed_lines is below 30; high-risk still owes every verdict; the tester returns the judge block)", "outcome-scorecard D1 (docs/history/outcome-scorecard/CONTEXT.md, 2026-11-17 — report_from_job carries reaction, skipped, unknowns, found, and stopped onto herded caps)"]
  sources: ["self-correcting-loop cells scl-1..scl-5 (traces in .bee/cells/, reports docs/history/self-correcting-loop/reports/, 2026-07-19)", hardening-1-7-10 cells 1710-1..1710-11 (2026-07-21 — journaled crash-recoverable cell archive; needs-revision reopen clears verify evidence), "test-economy cells te-1/te-2 (proof-tier matrix + diff_stats handler; test-shape guard — new_suite_reason + ratio ceiling; docs/history/test-economy/CONTEXT.md, traces in .bee/cells/, 2026-07-25)", "docs/specs/workflow-state.md#B30", "docs/specs/workflow-state.md#B31", "docs/specs/workflow-state.md#B32", "docs/specs/workflow-state.md#B34", "docs/specs/workflow-state.md#B35", "docs/specs/workflow-state.md#B36", "docs/specs/workflow-state.md#R47", "docs/specs/workflow-state.md#R48", "docs/specs/workflow-state.md#R49", "docs/specs/workflow-state.md#R50", "docs/specs/workflow-state.md#R53", "docs/specs/workflow-state.md#R54", "docs/specs/workflow-state.md#E25", "derived-check-hardening cells dch-1/dch-2/dch-8 (cap-door impact-registry warning, behavior_change resolution, lazy registry import surviving a vendored-lib fixture; traces .bee/cells/dch-{1,2,8}.json, reports docs/history/derived-check-hardening/reports/, 2026-07-29)", "worker-conformance cells wc-1/wc-2/wc-2c/wc-3/wc-4 (absence-of-proof marker stamped after the refusal chain; both debt doors armed on it with the freshness clock over the union; withdrawn test unit skipped before the count; two doors loosened to recorded warnings; per-door bypass rows — traces .bee/cells/wc-*.json, reports docs/history/worker-conformance/reports/, CONTEXT docs/history/worker-conformance/CONTEXT.md, feature verify green 117 suites 2026-07-29)", "worker-proof cell wp-1 (registered-execution-worker cap door + inline-reason escape; trace .bee/cells/archive/worker-proof/wp-1.json, commit 57738faa, 2026-08-04)", "hook-teeth cell bh-6 (commit-trailer verification at completion over the feature branch history, --commit-pending escape on the trace, empty file list exempt; trace .bee/cells/archive/hook-teeth/bh-6.json, commit 08e95a4e, 2026-08-04 — cells 89 passed, full suite 1058 passed 0 failed)", "knowledge-in-the-flow cell kitf-5 (trace.knowledge_delta recorded and printed at cap and finish, commit becfaccd6, 2026-11-09)", "CONTEXT.md docs/history/knowledge-in-the-flow/CONTEXT.md", "docs/history/knowledge-useful-rules/CONTEXT.md", "outcome-scorecard cells osc-1/osc-1t (docs/history/outcome-scorecard/plan.md, 2026-11-17)", docs/history/token-spend-cuts/CONTEXT.md, "token-spend-cuts cells tsc-3, tsc-4 (commit e45b6f5cc, 7674b3f4f, 2026-11-21)"]
  authoritative_for: "workflow-state: unit completion teeth, judge verdicts, and the cell archive transaction"
  anchors: [skills/bee-hive/references/gates-and-delegation.md, packages/bee-rs/crates/bee/src/verbs/cells/mod.rs, packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs, packages/bee-rs/crates/bee/src/verbs/cells/proof_records.rs, packages/bee-rs/crates/bee/src/verbs/cells/proof.rs, packages/bee-rs/crates/bee/src/verbs/drivers/proof_pointers.rs, packages/bee-rs/crates/bee/src/herding/mailbox.rs, packages/bee-rs/crates/bee/src/state.rs, packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs, packages/bee-rs/crates/bee/src/verbs/cells/sync_door.rs, packages/bee-rs/crates/bee/src/herding/run.rs, packages/bee-rs/crates/bee/src/verbs/drivers/close.rs]
  verified_at: 2026-11-17
  verified_commit: 993b9548c8f1ec83c3b7d0e846b7930e662ae316
---

# Workflow State — completion teeth, the judge verdict, and the archive transaction

Read when: capping or finishing a cell, recording cell-level proof or knowledge used, or auditing the cell archive transaction.

> **Superseded in part (2026-07-31 — decision 412e9b3a,
> docs/specs/test-simple.md).** The proof-economy tier system this concept
> describes — the proof-tier matrix (B30/B37/B38, R55–R57), the red-first
> evidence doors, the deferred-proof/absence-of-proof markers and the
> feature-boundary debt doors they arm (B41–B43, R89–R93), and the
> test-volume brakes — is deleted wholesale. The current completion door is
> a recorded proof line per cap (rule: agents-proof-at-cap).
> The judge-verdict rules
> (B31/B32, R48–R50) and the archive transaction (B34–B36, R53/R54) remain
> current. Everything below about proof tiers is kept intact as the
> historical record of the superseded system.

Finishing a unit is a door, not a declaration. Three guards stand at it: proof
that a behavior change fixed something real, a structured verdict from a judge
whose independence is stamped honestly rather than assumed, and — for the unit
that turns out not to have been finished after all — a reopen that takes its
stale evidence away with it. A reopen is VISIBLE downstream since
revision-deadlock-visibility cell rdv-1 (2026-08-11, friction row 618): a
dependent unit's claim refused over an unmet dep that is open BECAUSE a
NEEDS_REVISION verdict reopened it names that dep, quotes the verdict, and
states both sanctioned roads — claim and re-cap the reopened dep first, or
amend the dependent's declared dependencies with a recorded reason — where
the generic unmet-deps text used to read as a permanent deadlock. The
dependency law itself is unchanged: capped is still required, nothing is
claimable-through. The archive transaction sits here too, because it
is the other way a unit's record moves without a mutator having asked it to.

## Behaviors & Operations

**The recorded verdict has closed vocabularies, and the command's help states
the payload's field names without them.** A verdict reads PASS or
NEEDS_REVISION. Each check names itself with an id — never a name — and carries
a status of PASS or FAIL plus its evidence; a failing check owes a failure
signature. Fixability reads automatic or authority, and confidence reads low,
medium or high. A judge prompt written from the help text alone therefore
produces a payload the recorder refuses. The refusal names every offending
field and value at once, so the cost is one round trip rather than a silent
pass — but that round trip is bought by help text stopping one step short of
the contract.

**Judge-debt close door (workflow-lessons wfl-3, 2026-08-11; ownership,
grandfather, deferral, and archive fixes review-p1-fixes hpf-1,
2026-08-12).** When the closing feature's route lane is standard or
high-risk, every capped `behavior_change` cell must carry a recorded
semantic-judge verdict (`trace.semantic_judge`, written by
`cells judge-record`); missing verdicts make a BLOCKING `judge-debt` door
naming the offending cell ids, remedy `bee cells judge` /
`bee cells judge-record`. A slice judge answers with one fenced block per
cell whose info string is `json <cell-id>`; `bee cells judge-record
--from-text <answer.md>` records every valid block on its own cell, reports an
invalid block by id and exits non-zero, and refuses an answer with no block,
a duplicate cell id, an `--id` that differs from a block, or `--file` together
with `--from-text` before it records anything (herding-leader-toil D3, store
`6824f849`). Tiny/small routes never grow the door —
the semantic judge stays on smell there. On a standard lane the door skips a capped
`behavior_change` cell whose `trace.changed_lines` is a number below 30
(token-spend-cuts D5): the cap stores that number as the added plus removed lines of
the report commit against its first parent, binary files count 0, and a commit that is
none, absent or uncountable stores nothing. A cell with 30 or more lines, or with no
`changed_lines`, still owes a verdict, and a high-risk route owes every verdict. The
door reads the stored number, so close never runs git, and a rebased commit cannot
change the count. The skip exists because the judge passed 16 of 16 cells and changed
nothing in survey-platform. A code cell's tester returns the judge block with its
test report, and the leader records it with `bee cells judge-record`. The leader completeness check is
separate and runs on every cap in every lane (R102). Judgment moved from
instructed to enforced for the lanes where a missed smell costs most. The closing feature's route
is read `route.lane` first from its own lane record, then — ONLY when that
default-state route names THIS feature (`route.feature`, the same identity
check `gated_add_refusal` already uses) — from the global default-state
route; a route recorded for ANOTHER feature is never read as this feature's
own (hpf-1, fixing a live bug where one feature's close inherited whatever
OTHER feature last ran `state route --set`). A last-resort fallback reads
the lane record's own `mode` field, but only when it happens to spell a
lane class (docs/tiny/small/spike/standard/high-risk) — `mode` usually
carries the workflow class ("feature" on the live shape), never a lane, so
that ordinary value is never misread as one. The door also grandfathers
cells capped before it existed: only a cell whose `trace.capped_at` is at
or after `JUDGE_DOOR_INTRODUCED_AT` ("2026-08-11T00:00:00.000Z", the day
the door shipped) counts as debt; a cell with no `capped_at` at all reads
as pre-door. Without this, the 122 capped `behavior_change` cells already
live the day the door shipped (only 10 judged) would have blocked every
legacy feature's close — not a migration path. A logged decision tagged
`judge-deferral` naming the feature clears the door without touching the
underlying count, mirroring the scribing-debt door's `capture-deferral`
escape. When an offending cell id resolves only under the archive,
`cells judge-record` refuses it outright (`assert_not_archived`), so the
door's remedy names `bee cells unarchive --feature <feature>` BEFORE the
judge commands.

**B30 — Completing a unit requires proof scaled to how risky its change class
and lane are, not one hard door for behavior change and advisory everywhere
else.** Trigger: completing a unit whose change is classified — explicitly,
or derived: an unclassified unit with `behavior_change: true` still derives to
`behavior`, and an unclassified `behavior_change: false` stays advisory-only,
exactly as before. What happens: the required proof is looked up from a fixed
matrix over change-class × lane (the proof-tier): `security`/`migration`
demand red-first proof in every lane; `bugfix` demands red-first only in the
`high-risk` lane and a single targeted-green test everywhere else;
`behavior`/`api` likewise demand red-first only in the `high-risk` lane and,
everywhere else, prove on the EXISTING targeted suite rather than on newly
authored rows; a unit whose whole mandate IS test coverage proves on its own
targeted suite green, in every lane including the highest-risk one, because it
has no prior production behavior to characterize a "before" for;
`refactor`/`formatting` demand only that the existing suite
still passes green, and are refused outright the moment their diff adds any
new test file at all — no evidence field can buy that door open, because a
refactor that needs a new suite was misclassified. Wherever the tier resolves
to red-first, the original hard door still applies unchanged: the recorded
proof-of-red evidence must exist, be long enough to be a real account rather
than a placeholder, and must not be identical to another unit's recorded
proof; falling short refuses completion, naming the missing minimum or the
colliding unit — the duplicate check tolerates an unreadable sibling record by
skipping it rather than failing the whole scan. A unit riding the existing
deliberate-exceptions door keeps that door's contract unchanged, with an
advisory noting it took that door instead. What each actor observes: a
behavior-changing unit in a low-risk lane no longer automatically pays the
full red-first cost — the same rigor now lands exactly on `security`/
`migration` in every lane and on the behaviour-bearing classes inside the
`high-risk` lane, never loosened for those. **The highest-risk lane does not
sweep every class into red-first**, and any statement that it does is wrong:
`refactor`/`formatting` stay at existing-suite-green there, and a
coverage-authoring unit stays at its own targeted green there — a unit with no
new behaviour to characterize cannot produce a real "before", so demanding one
would only create pressure to misclassify (worker-conformance, correcting the
"all classes" reading of that feature's D2)
(self-correcting-loop D3, Δ5; amended by test-economy D1/D2: decision 0009's
blanket behavior-change hard door and the self-correcting-loop D3 red-evidence
floor at e54878b1/8ef2bae6 keep their original shape but now apply only inside
this matrix's red-first branches, never outside them).

**B37 — The proof-tier's diff-shaped checks run on one `diff_stats` snapshot
computed per cap attempt, and skip themselves rather than block when git is
unavailable.** Trigger: a unit is being capped and its resolved proof tier
depends on what the diff actually changed (new test files, added-lines-to-
changed-lines ratio). What happens: the capping handler computes `diff_stats`
once — untracked new files from `git status --porcelain`, line deltas from
`git diff --numstat` — over the cell's declared changed files, deduping the
five template-mirror copies of any shared-library file down to one counted
instance before any check sees them, so editing one canonical template never
silently multiplies its own line counts across every mirror. That snapshot is
handed to the capping check as a plain value; nothing downstream recomputes
it. What each actor observes: when git errors or is unavailable, `diff_stats`
arrives as `undefined` and every diff-shaped check is skipped outright — fail
open, the same posture as this repo's other git-dependent guards — with a
warning recorded to the hooks log rather than a silent pass or a blocked cap
(test-economy D1).

**B38 — A new test file in the diff must justify itself, and a runaway
test-to-source ratio is capped by lane.** Trigger: capping a unit whose diff
(per B37's snapshot) adds one or more new `test_*.mjs` files, or whose
added-test-lines-to-changed-source-lines ratio is unusually high. What
happens: any new test file at all is an unconditional refusal for
`refactor`/`formatting` units (per B30) — no evidence overrides it. For every
other change class, a new test file requires a `new_suite_reason` of at least
20 characters recorded in the cap evidence; missing or short, the cap is
refused naming the requirement. Separately, the ratio of added test lines to
changed source lines is checked against a lane-scaled ceiling: `tiny`/`small`
lanes only warn above a ratio of 3; `standard`/`high-risk` lanes refuse above
a ratio of 4 unless the evidence carries a `ratio_waiver` of at least 20
characters justifying it — invoking the waiver is itself an audited event,
never a quiet exemption. What each actor observes: the two checks are
independent (a justified new suite can still trip the ratio ceiling, and vice
versa), and both trace back to the one diff snapshot from B37 rather than
re-deriving their own counts (test-economy D3).

**B39 — Completing a unit names every suite the dependency map ties to the
files it touched but its own check command leaves out.** Trigger: a unit is
completed and its record lists the files it changed. What happens: each of
those files is looked up in the project's own dependency map — the derived
record of which verification suites a given file can affect — and every
directly affected suite the map returns that the unit's recorded check command
does not mention is named back to the author on the same warning channel the
other completion advisories use. The door still opens: this is a loud warning,
never a refusal, and the unit completes either way. The lookup is resolved only
at the moment it is needed rather than pulled in when the completion path is
first loaded, and it sits inside the guard that already tolerates a map that
cannot be read — so a workspace where the map is absent, unreadable,
malformed, or where the component that derives it is not present at all
completes in silence rather than erroring. What each actor observes: an author
who scoped a check command too narrowly is told exactly which suites the map
says they left out, and can widen the command or accept the gap knowingly; a
workspace carrying no map behaves exactly as it did before the cross-check
existed. Why it reports rather than blocks: this door stands on the path of
every future unit, so making completion depend on the map being current would
let one stale or wrong edge block all work (derived-check-hardening E1/E9).

**B40 — The behavior-change flag is resolved from either place a unit may
record it.** Trigger: a unit is completed. What happens: the flag is taken from
the unit's explicitly set top-level value when one is present, and otherwise
from the value recorded inside the unit's own trace; an explicit top-level
setting always wins, and a unit that declares the flag in neither place is left
unset exactly as before. The resolution happens once, where the completion
reads the record, so every downstream consumer sees the same answer. The
correction is forward-only — units already completed are not revisited, because
the tooling refuses to rewrite a completed record. What each actor observes: a
unit authored the common way, declaring its change inside its own trace rather
than at the top level, now completes carrying the flag it actually declared,
and therefore falls inside both the spec-debt obligation (R21a/R22) and the
semantic goal-check judge's scope (B32) instead of silently escaping both
(derived-check-hardening E6).

**B41 — Completing a unit no longer asks a worker to AUTHOR evidence; exactly
two doors record the absence instead of refusing.** Trigger: a unit is
completed through the ordinary path (not the path that deliberately relocates
its proof to the feature boundary). What happens: two doors that used to refuse
now let the completion through and record a warning on the unit and on the
operator's channel — the door that demanded written evidence from a unit
declaring it changed behaviour, and the door that refused a small-or-larger
lane asserting its check passed with nothing recorded. Every other refusal at
this door survives untouched, including the one in the same block that demands
the unit list the files it actually touched: a file list states what was
touched, it is not authored proof, so it cannot drift into invention. Separately
from either warning, a completion that recorded NEITHER real check output NOR
supplied evidence is stamped with a distinct **absence-of-proof marker**. The
marker is computed only after the entire refusal chain has already run, on a
completion that is already going to succeed, so it can never decide whether a
completion is refused — only describe one that was not. What each actor
observes: a worker is never again asked to produce prose in order to pass a
gate; the absence of proof stops being either enforced per unit or silently
forgiven, and becomes a fact on the record (worker-conformance D1/D10/D14).

**B42 — The absence-of-proof marker is a new, inert field, and its only power
is arming the feature-boundary door.** Trigger: the marker is stamped by B41.
What happens: nothing, anywhere at the unit door — no refusal reads it, no
exemption keys on it, no brake is lifted or tightened by it. Its single
consumer is the feature-boundary door (R82), which it arms exactly as the
relocated-proof marker does. It is deliberately NOT that older marker: the
relocated-proof flag short-circuits six separate refusal sites at the unit
door, so routing an unproven completion onto it would have voided the red-first
tier and the test-volume brakes the instant the marker landed. A second,
powerless field was the whole design point. What each actor observes: a
completion carrying the marker looks and behaves exactly like any other
completed unit until the feature tries to close, at which point one real green
run at the feature boundary is owed and no bypass level lifts it
(worker-conformance D12).

**B43 — A feature owes trailing test coverage, and withdrawn work discharges
none of it.** Trigger: a feature attempts to leave execution or run its
knowledge sync. What happens: the door reads the feature's units and reports
one of two debts — *missing*, when the feature holds completed behaviour-or-
interface units that touched code and no test unit at all; or *not-green*, when
a test unit exists but is not completed, was completed on a recorded failing
check, or was completed carrying the absence-of-proof marker. That third case
is the one the evidence diet creates: the older judgement that an assertion is
not evidence outlives the per-unit door that used to enforce it, because an
asserted pass cannot be the coverage this door is holding out for. A
**withdrawn** test unit is neither an obligation nor a discharge — it is
skipped before the count of test units is taken, so a feature that drops its
only test unit falls through to *missing* rather than passing clean.
Withdrawing the work is never cheaper than doing it. Only withdrawal is exempt:
a test unit still open, claimed, or blocked is undischarged work somebody owes
and keeps refusing. Behaviour-or-interface units whose entire recorded file set
is instruction or knowledge text owe nothing here, and a missing or empty file
set counts conservatively as code so an unrecorded diff can never launder real
behaviour past the debt. What each actor observes: the trailing coverage
judgement is owed by the FEATURE, not by each slice's units individually
(worker-conformance D11; wc-2c, found live on this feature's own close-door).

**B44 — Completing a unit in the small lane or larger is refused unless the
worker its capping record names is registered for that unit, though an
explicit inline reason escapes the refusal.** Trigger: a unit whose lane is
`small` or heavier is being completed — the `tiny` lane never reaches this
door; it may run inline by contract, unchanged. What happens: the door reads
the worker named on the capping record and checks it against that unit's own
registered-worker record; when the two do not match, completion is refused,
naming the unit, the unmatched worker, and the two ways forward — register
that worker against the unit before capping, or supply an explicit inline
reason on this same call. The inline reason is never a quiet override: it is
recorded on the unit's own trace as the escape actually taken, so a later
reader always sees why the check was bypassed rather than finding a silent
gap in the record. What each actor observes: a `small`-or-larger unit can no
longer complete by naming a worker nobody registered for it and leaving no
trace of why; running the work inline stays permitted, but it is never silent
again (worker-proof, cell wp-1). The dispatch-preparation path no longer
under-registers: `dispatch prepare --claim`, on a successful claim, registers
the claimed-for worker through the same write path `state worker add` uses
(nickname, cell, tier from the cell's own field, status running), so this
door finds the worker without any manual remedy; a failed claim registers
nothing. A claim-LESS `--kind cell` prepare registers the same way over a
cell `--worker` already owns (status `claimed`, `trace.worker` matches),
so re-preparing an already-claimed cell without `--claim` still leaves the
worker findable here; an ownership refusal (unclaimed, or claimed by
someone else) registers nothing either way (dispatch-registers-worker cell
dpr-1, 2026-08-10; claim-less registration cell pro-1, 2026-08-23, closing
the gap first hit on knowledge-search ks-2 and filed as friction rows
670/707). A registration failure after a standing claim — or after a
claim-less ownership check passes — is loud in the payload
(`worker_registered: false` + `registration_error`), never silent.
No automatic check pins the payload keys or the registration-failure shape
since 2026-12-25. A new check of the keys needs a child process, since the
entry resolves its root off the process working directory; the failure shape
needs the inner claim seam, because the entry has no failure seam of its own (review-p2-hardening cell rph-4, 2026-08-11).
Completion also records DEVIATIONS structurally: `cells cap` and `cells
finish` accept `--deviation "<one line>"` (one line per call; a batch
rides the pre-existing `--deviations-file`), appended to the unit's
`trace.deviations` — the exact field the promote proposer mines for
pattern candidates, so a worker-reported deviation reaches the automatic
loop instead of dying in prose. An empty value is refused by name before
any write; a call without the flag is byte-identical
(finish-records-deviations cell frd-1, 2026-08-11, after four same-day
prose-only deviations mined as zero). A deviation the worker records in its
own structured result is added to the unit's deviation list at completion,
beside the ones passed by hand. It is a copy, never a move — the result
keeps its verbatim text. The two sources are treated alike, string and
non-string entries both, and an entry that renders the same as one already
there counts once (deviation-one-list cell dol-1, 2026-08-22).

**B44a — An inline `tiny` unit that changed more than one counted file is
refused unless an explicit inline reason is given.** Trigger: a `tiny` unit is
completed with no inline reason, and the worker on its capping record is not
registered for it. What happens: the door counts the unit's changed files and
leaves out every path under `.bee/` and `docs/history/`. More than one counted
file refuses completion. The refusal names the counted files, the bound (tiny
is one hand-authored file plus mechanical companions), the reroute (route the
feature `small`, then dispatch the next unit through the dispatch door with
its claim flag) and the escape (`--inline-reason`, recorded on the trace as in
B44). A unit capped by a registered worker is never refused by this door. The
route record holds the same bound one step earlier: `route --set --lane tiny`
with `--files` above 1 is refused and names `--lane small`. What each actor
observes: a change sized by its core edit but spread over tests, docs and
manifests can no longer pass as tiny and run inline in silence
(tiny-bound-delegation D2, D4, D5 — docs/history/tiny-bound-delegation/CONTEXT.md;
cell tbdel-1, 2026-11-09). Code: `counted_tiny_files` and its call site in
`packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs`;
`validate_route_set_flags` in
`packages/bee-rs/crates/bee/src/verbs/state_group/workflows.rs`.

**B31 — A judge verdict is a structured, append-only record with an honest
independence stamp.** Trigger: a judge examines a unit of work and renders a
verdict. What happens: the verdict is validated against one fixed shape before
it is accepted — free-form prose is not a verdict and is treated as a failed
judge run, re-dispatched once and then recorded as unverified rather than
accepted as free text. A valid verdict is appended to the unit's own record,
stamped with the builder's and judge's models as supplied by the dispatching
orchestrator at record time, and an independence status: `confirmed` only when
both models were pinned and genuinely differ, `same-model` when they match,
`unverified` otherwise — never a guess. What each actor observes: the verdict
history on a unit only ever grows; a malformed verdict never corrupts the
record, it simply fails validation with a named reason (self-correcting-loop
D5, Δ6).

**B32 — The goal-check's semantic judge scales with the lane's risk, and stays
inside the loop that finishes a unit, never the review gate.** Trigger: the
swarming goal-check evaluates a completed unit of work. What happens: tiny and
small lanes run mechanical checks only, unchanged; standard lanes dispatch one
judge per completed behavior-changing unit, except a unit whose cap commit changed
fewer than 30 lines (token-spend-cuts D5); high-risk lanes dispatch the same
judge with a preference for model independence from the builder, recording the
outcome honestly either way (B31). After a rebase, a conflict resolution, or a
minor fix — no new behavior and under 30 changed lines counted from the capped
commit — the leader has the worker re-run the recorded proof command at the new
head instead of dispatching a fresh judge; new behavior, a redesign, or a diff
at or over 30 lines returns to the lane's normal row, and the slice's sampled
judge still covers the cell (pstack-0-15-port D3, cell p15-3, 2026-10-16; the
row lives in the judge-tier table, `skills/bee-hive/references/gates-and-delegation.md`). A needs-revision verdict whose finding
looks automatically fixable means the unit is not yet done — it is
re-dispatched with the exact failing checks, and the attempt history (B26)
gains a failed entry carrying the judge's failure signature; a needs-revision
verdict that needs a person escalates to the human instead of looping. What
each actor observes: this judge never creates, approves, or substitutes for
the user-invoked review session (R4/R11); the review gate, the
review-candidates ledger, and the "review runs only on request" rule are all
untouched — a unit can be judged clean here and still show up as `unreviewed`
until someone asks for a review (self-correcting-loop D4, Δ6; decision
565e68d0 unchanged).

**B34 — Archiving a cell is a guarded transaction, not a plain file move.**
Trigger: a cell is archived (moved out of the live cell tree) or unarchived
(brought back). What happens: before anything moves, a preflight check
refuses the operation outright if a cell of the same identity already exists
at the destination — a collision is caught before the first write, never
discovered after. Once preflight clears, a journal recording the intended
move is written before the first move happens, so a crash mid-archive leaves
enough evidence for the very next archive or unarchive call to detect the
interrupted transaction and roll it back cleanly rather than leaving the cell
split between two locations. The summary write that records the archive
outcome sits inside this same guarded section, not after it, so a summary is
never recorded for a move that did not actually complete. Unarchiving refuses
to overwrite an existing active cell — the same collision discipline as
archiving, checked in the other direction. What each actor observes: an
archive or unarchive either fully happens or leaves a recoverable trail; it
never leaves a cell silently duplicated, silently missing, or silently
overwritten (hardening-1-7-10).

**B35 — Archiving is serialized against every other cell mutator at the one
place all of them write.** Trigger: a cell archive transaction runs at the
same time as any ordinary mutation (claim, update, verify, cap, reopen, and
the rest) targeting the same or a related cell. What happens: every mutator
funnels through the same single write path (`writeCell`), and an archive
transaction takes a brief synchronous acquire of the archive lock at that
funnel before it proceeds — so a mutator and an archive transaction can never
interleave their writes. A cell that exists only in the archive tree can
never be resurrected by an ordinary write: any mutator attempting to touch it
receives the typed `CELL_ARCHIVED` refusal instead of silently recreating a
live record out of an archived one. Conversely, while an archive transaction
is actually in flight, an ordinary write against the affected cell fails fast
with the typed `CELLS_ARCHIVE_BUSY` refusal rather than blocking indefinitely
or racing the transaction. Every mutator — including reopen, tier changes,
budget reset, and judge-verdict recording — is subject to both refusals
equally; none of them has a side door around an archived or mid-transaction
cell. What each actor observes: an archived cell stays archived until
deliberately unarchived, and a cell mid-archive is never silently mutated out
from under the transaction (hardening-1-7-10).

**B36 — A needs-revision verdict on an already-capped unit reopens it, and
re-capping demands fresh proof, never stale evidence.** Trigger: a judge
verdict of needs-revision (B31) is recorded against a unit that has already
been capped — a later or asynchronous judge pass catching what an earlier
pass missed, for example. What happens: the cell is reopened from capped back
to open, its recorded verify evidence is cleared (a passing verify that the
judge has just contradicted cannot be allowed to keep satisfying the capping
requirement), and the claims store is reconciled to match the reopened state.
The judge ledger and the reopen event itself are both preserved — append-only,
exactly like every other judge verdict and audit trail — so the history of
what was found and when is never lost even though the cell's own live status
just changed. Re-capping the unit afterward is structurally impossible on the
old evidence alone: the cap door requires a fresh verify run AND a subsequent
passing verdict on that fresh run before it will accept completion again.
Stale evidence — the verify result that was true before the needs-revision
finding — can never be replayed to re-cap the unit. What each actor observes:
a unit that looked done can be pulled back into open work by a later verdict
without losing its history, and the only way back to capped is doing the work
over and proving it again (hardening-1-7-10).

**B49 — A unit that changed files does not complete until a commit claims it by
name (hook-teeth D6, 2026-08-04).** Trigger: completing a unit whose record
lists changed files. What happens: the recent history of the feature's own
working checkout is scanned for a commit whose message carries a line naming
that unit and nothing else — a mention inside prose does not satisfy it. The
feature's granted worktree is preferred over the caller's own checkout, because
completion is normally run from the integration checkout while the work landed
on the feature's branch; without a granted worktree, the caller's own history is
read. Missing the line refuses the completion, and the refusal offers one
escape: a declared commit-pending reason, stored on the unit's own trace. What
each actor observes: one commit per unit stops being an honour system, while a
unit that recorded no changed files is exempt — there is nothing for a commit to
carry. A test-role cell with an empty list is the exception: a commit that carries
its trailer refuses the cap on both doors (harness-v32 D14). The door belongs to completion alone: capping a unit short of finishing
it never runs the scan. It fires after the test-green door, so a red run is
still the first thing anyone hears about.

**B50 — The cap-time sync door REFUSES a cap that leaves an owned skill,
a rule's `applied_at` file, or a declared prediction untouched — this is
not a warn-only door.** Trigger: a cell is capped or finished. What
happens: bee computes the touched set — the last commit's changed
files (`git show -1 --numstat` at the feature's resolved history root)
union the `--files` list, or `--files` alone when no commit resolves —
and runs three checks against it, each a hard refusal naming its own
remedy: (a) *ownership* — for every knowledge area whose `owns.code`
matches a touched path and whose `owns.skills` is non-empty, at least
one of those owned skills must also be touched, else the cap is refused
naming the area and its skills; (b) *applied_at* — for every rule whose
home file is touched, every one of its `applied_at` files must be
touched too, else the cap is refused naming the rule and the untouched
files; (c) *prediction* — the cell's own `affects_skills` must equal, as
a set, the touched `skills/**` paths, else the cap is refused naming the
difference; (d) *anchored knowledge* — for every area concept whose
`bee.anchors` intersects the touched set and that grades `suspect` or
`orphan`, the cap is refused until the concept is edited in the same
cell or re-confirmed with `bee knowledge confirm`; `unverified` passes.
The grade rule and the confirm step are the OKF profile's
(`areas/okf-profile/freshness-and-document-homes.md`, knowledge-freshness-mechanic D4).
`--sync-ack "<reason>"` is the one escape, on `cells cap`
and `cells finish` alike: blank is refused the same way `--deviation`
is, and a non-blank reason is recorded to `trace.sync_ack` AND appended
to `trace.deviations` as `sync-ack: <reason>` so `bee knowledge promote`
mines it. A cell with no `affects_skills` key predates this door and
skips check (c) alone — (a) and (b) still run — with `sync: no
prediction on legacy cell` appended to `trace.deviations` whenever the
touched set actually carried a `skills/**` path (nothing to flag
otherwise, and nothing changes for a cell that never touches an owned
path). Unlike derived-check-hardening E1/B39's dependency cross-check —
a warning that reports and never blocks — this door refuses outright:
the user rejected warn-only for this exact shape of drift, because soft
reminders are what fails today (knowledge-one-home D3/D4, decisions
3ea7500a/27e55095).

**B51 — Knowledge delta recorded on cell completion (knowledge-in-the-flow D4).**
Trigger: completing a cell via `cells cap` or `cells finish`.
What happens: bee derives the cell's knowledge delta from `trace.files_changed`,
filtering for relative paths starting with `docs/knowledge/`. This is persisted on
the trace as `trace.knowledge_delta` (an array of paths). Both `cells cap` and
`cells finish` display the count in their printed summary:
`knowledge delta: <N> file(s)` (or `knowledge delta: none`). Knowledge changes
commit alongside code at cap (D4) so knowledge never trails code, without
introducing any new gate or refusal (D1).

**B51a — A cap records which concepts changed a decision, and the answer is
read the way the mistakes answer is (knowledge-useful-rules D5).** Trigger:
completing a cell via `cells cap` or `cells finish`, and (for a dispatched
worker) the result file that `--from-job` reads. What happens: the answer has
two sources read in this order — `--knowledge-used "<docs/knowledge path> —
<the decision it changed>"` on the flag, then the worker report's
`knowledge_used` array (which `--from-job` fills from the result's own array
through `report_from_job`, and never requires; the same function copies the
result's `reaction`, `skipped`, `unknowns`, `found` and `stopped` onto the report
when present, so a herded cap records them as the native cap does and an absent
or empty answer stays absent, outcome-scorecard D1). Any entry lands on the trace
as `trace.knowledge_used`, a list of `{path, changed}` split on the FIRST
` — ` separator; a line carrying no separator keeps the whole value as the
path and leaves `changed` empty. With no entry, a `--no-knowledge-used` flag
or a present-but-EMPTY `knowledge_used` array states the explicit none and
records `trace.no_knowledge_used: true`. With neither, the cap writes NEITHER
key — silence stays distinct from a none, exactly as it does for mistakes.
What each actor observes: nothing here refuses a cap — not silence, not a
contradiction (an entry outranks the none flag, because an entry is a fact
somebody wrote down and the flag is a claim about the absence of one), and not
a path that names no concept. That is not leniency but the locked boundary:
knowledge-in-the-flow D1 forbids a mandatory knowledge-ref check, so the cap's
only duty is to record what it was told and let `bee knowledge report` count
the silent cells.

## Business Rules

- R47 — *(Superseded twice, kept for lineage — read R55 and R89 for the live
  rule.)* A behavior-changing unit's completion requires substantial (not
  placeholder), non-duplicated proof-of-red evidence; every other change
  classification stays advisory-only in this version (self-correcting-loop D3).
  R55 narrowed the demand to the red-first branches of the proof-tier matrix;
  R89 then made the remaining blanket "declared behaviour change with no
  written evidence" door a recorded warning rather than a refusal.
- R48 — A judge verdict is accepted only in its one structured shape;
  free-form prose is a failed judge run, re-dispatched once, then recorded
  unverified — never accepted as the verdict itself (self-correcting-loop D5).
- R49 — A verdict's model-independence status is derived, never asserted:
  `confirmed` requires both models pinned and different; anything else is
  recorded honestly as `same-model` or `unverified` (self-correcting-loop D5,
  Δ6).
- R50 — The goal-check's semantic judge is verification inside the loop that
  finishes a unit, scaled by lane risk — it is never the user-invoked
  independent review, never opens or approves a review session, and never
  touches the review-candidates ledger or Gate 3 (self-correcting-loop D4;
  decision 565e68d0-327f-404e-b49e-d1c61ba81bfd unchanged).
- R53 — Archiving or unarchiving a cell is refused before any move when the
  destination already holds a cell of the same identity, is journaled before
  the first move so a crash mid-transaction can be rolled back at the next
  archive/unarchive call, and is serialized against every other mutator at the
  single write funnel: a mutator against an archived cell is refused typed
  `CELL_ARCHIVED`, and a mutator against a cell mid-transaction is refused
  typed `CELLS_ARCHIVE_BUSY` (hardening-1-7-10).
- R54 — A needs-revision judge verdict recorded against an already-capped unit
  reopens it with its verify evidence cleared; re-capping requires a fresh
  verify run followed by a subsequent passing verdict, so stale evidence can
  never satisfy the completion door a second time (hardening-1-7-10).
- R55 — The proof a unit must show at completion is
  `requiredProofTier(change_class, lane)`: `red-first` for `security`/
  `migration` in every lane and for `bugfix`/`behavior`/`api` in the
  `high-risk` lane; `targeted-green` for `bugfix` outside `high-risk` and for
  a coverage-authoring `test` unit in EVERY lane; existing-targeted-green for
  `behavior`/`api` outside `high-risk`; `suite-green` (existing suite passes,
  new test files refused outright) for `refactor`/`formatting` in every lane.
  The `high-risk` lane raises the behaviour-bearing classes ONLY — it never
  sweeps `refactor`, `formatting`, or a coverage-authoring unit into
  red-first, and any statement that it covers "all classes" overstates the
  door (worker-conformance, correcting that feature's own D2 wording). An
  unclassified unit derives
  `behavior` when `behavior_change: true` and stays advisory-only when
  `false` — a lighter tier is never available without declaring the class
  (test-economy D1, amending self-correcting-loop D3 and narrowing decision
  0009 / e54878b1 / 8ef2bae6 to the red-first branches only).
- R56 — Diff-shaped cap checks run against one `diff_stats` snapshot
  (untracked new files via `git status --porcelain`, line deltas via `git
  diff --numstat`, five-mirror duplicates deduped to one) computed once per
  cap attempt and passed in, never recomputed inside the check; a git
  failure yields `diff_stats: undefined` and every diff-shaped check fails
  open with a logged warning rather than blocking the cap (test-economy D1).
- R57 — A new test file in the capped diff is refused outright for
  `refactor`/`formatting`, and elsewhere requires a `new_suite_reason` of
  ≥20 characters in cap evidence; the added-test-to-changed-source line
  ratio warns above 3 for `tiny`/`small` and refuses above 4 for
  `standard`/`high-risk` unless a `ratio_waiver` of ≥20 characters is
  recorded — an audited exemption, not a silent one (test-economy D3).
- R58 — At completion, the unit's recorded check command is cross-checked
  against the dependency map's directly affected suites for the files it
  touched, and every omission is named — but the omission never refuses the
  completion. A map that is absent, unreadable, or malformed is a silent skip,
  never an error, and the lookup is resolved lazily so a workspace without the
  deriving component still completes normally (derived-check-hardening E1/E9).
- R59 — The behavior-change flag at completion resolves from the explicit
  top-level value when it is set and otherwise from the value recorded in the
  unit's trace; an already-completed unit is never retroactively corrected,
  because the correction is forward-only (derived-check-hardening E6).
- R89 — **A worker is never asked to AUTHOR evidence in order to complete a
  unit.** Exactly two doors became non-blocking recorded warnings: a
  behaviour-changing unit that supplied no written evidence, and a
  small-or-larger lane asserting its check passed with nothing recorded.
  Every other refusal at that door survives, including the demand — in the
  same block as one of the two — that the unit list the files it touched: a
  file list reports what was touched and is not authored proof. Proof was
  relocated to the feature boundary, never removed (worker-conformance D1).
- R90 — **Absence of proof is recorded, not ignored.** A completion that
  carried neither real check output nor supplied evidence is stamped with a
  distinct absence-of-proof marker, computed after the whole refusal chain has
  run. The marker arms the feature-boundary door (R82) and buys nothing else:
  it is read by no refusal, lifts no brake, and grants no exemption. It is
  deliberately not the older relocated-proof flag, which short-circuits six
  refusal sites — reusing that flag would have voided the red-first tier and
  the test-volume brakes the moment an unproven completion carried it
  (worker-conformance D10/D12).
- R91 — **Genuine evidence with empty output is never marked, and a workspace
  that declares it runs no verification is exempt.** The marker means NEITHER
  channel carried proof, so a unit holding real supplied evidence — a
  low-lane security unit whose proof-of-red already passed the red-first door
  is the canonical case — stays unmarked even with no recorded output, because
  it holds the strongest proof in the system. A workspace whose declared
  verification command is the explicit "none" sentinel is exempt outright:
  a feature-level verification can never run there, so marking would arm a
  door that workspace could never satisfy. The exemption keys on the
  verification declaration alone and is deliberately narrower than the
  no-test-workspace test — a workspace that declares only its impacted-test
  command as "none" can still run a real feature verification and must keep
  arming the door (worker-conformance D14).
- R92 — **Several surviving refusals are DEFERRED by the default completion
  path, never waived.** The path that relocates proof to the feature boundary
  is the default for dispatched workers, and four doors do not fire on it: the
  demand for a recorded passing check, the new-suite justification, the volume
  ceiling's refusal (which becomes a recorded warning there, because its
  waiver channel is the per-unit evidence that path refuses by construction),
  and the red-first proof-of-red. Calling them unconditional misleads every
  worker taking the default; calling them waived misstates what the feature
  boundary still owes. Deferred is the exact word, and the distinction is
  load-bearing (worker-conformance, wc-5/wc-7).
- R93 — **A withdrawn test unit owes no coverage and stands in for none.** The
  feature-level coverage door skips a withdrawn test unit BEFORE counting test
  units, so a feature that drops its only test unit falls through to the
  *missing* debt rather than passing clean. Only withdrawal is exempt — open,
  claimed, and blocked test units are undischarged work and keep refusing. The
  order is the whole guard against withdrawal becoming an escape hatch
  (worker-conformance, wc-2c).
- R94 — Completing a unit in the `small` lane or larger is refused when the
  worker its capping record names is not registered for that unit; an
  explicit inline reason recorded on the unit's own trace is the sanctioned
  escape, and the `tiny` lane is exempt by contract (worker-proof, wp-1).
- R100 — Completing a unit with recorded file changes requires a commit in the
  feature checkout's recent history whose message carries a line naming that
  unit; a missing line refuses the completion, a declared commit-pending reason
  escapes it onto the unit's trace, and a unit with no recorded file changes is
  exempt (hook-teeth D6, cell bh-6, 2026-08-04).
- R101 — Completing a unit REFUSES when its touched set (last commit's
  changed files union `--files`) touches an owned area's code without
  touching one of its owned skills, touches a homed rule's file without
  every one of its `applied_at` files, or carries touched `skills/**`
  paths that differ from the unit's own `affects_skills` prediction; the
  one escape is `--sync-ack "<reason>"` (blank refused), recorded to
  `trace.sync_ack` and appended to `trace.deviations`. A unit with no
  `affects_skills` key skips the prediction check alone, and gets a
  visible `trace.deviations` line only when the touched set actually
  carried a `skills/**` path. This door refuses; it does not warn
  (knowledge-one-home D3/D4).
- R102 — Accepting a worker's completion is a leader step, every cap, every
  lane: before the cell counts, the leader compares every approved
  requirement (the unit's must-haves, the plan's acceptance criteria, the
  locked decisions it cites) against the actual artifacts — the diff, the
  wiring claimed, the recorded proof. The worker's report is a navigation
  aid that names where each requirement landed, never the evidence that it
  did; a requirement with no artifact behind it means the unit is not done.
  The check reuses existing requirements and proof lines — no new report
  schema, no mandatory full-suite rerun; a test re-run stays smell-only,
  and depth is risk-based (spot-check a low-risk mechanical unit, read the
  full diff and trace wiring on high risk, missing evidence, or a
  report-versus-diff contradiction) (f5e3c084, touching 565e68d0 —
  independent review stays user-invoked; feature leader-completeness-check).
  A door now enforces it (leader-check-door, `a38dc4bd`): `bee cells
  leader-check` records the check on `trace.leader_check` with verdict `ok`
  or `gap`, and both `bee close` and `bee worktree merge` refuse a feature
  whose capped cells carry no `ok` mark, unless a `leader-check-deferral`
  decision names the feature. The mark is verified, not typed: a path-shaped
  artifact must exist on disk, and at least one answer must name a path from
  the cell's own `trace.files_changed`. A directory entry in that list counts
  as touched when the commit touched any file under it; a bare string prefix
  that is not a directory is still refused (open-issues-sweep, decision
  `cf4781e7`, issue #121). A `gap` verdict records without
  reopening the cell: every debt reader counts capped cells only, so a
  reopen would clear both doors and make a recorded gap the cheapest way
  past them.

## Edge Cases Settled

- A behavior-changing unit riding the existing deliberate-exceptions door for
  its proof-of-red keeps that door's original contract untouched, with an
  advisory noting it took that door instead of meeting the length/duplicate
  floor (self-correcting-loop D3, Δ5).
- Every guard this feature loosens (the proof-tier matrix, the red-first
  scope narrowing, the impacted cap in verify-pipeline) ships its loosening
  in the same unit as a table-driven test proving both directions: the case
  now let through, and a case at the heavier tier that is still refused
  (missing red evidence on `security`, missing red evidence in `high-risk`,
  a new test file on `refactor`, a level-1 suite still running when the
  transitive cap trims it) — a widened threshold that stopped catching its
  own heavy case is a regression, not a relaxation (test-economy D8).
- A unit whose declared change is recorded only inside its own trace is the
  common authoring shape, not an exception. Reading the top-level field alone
  meant such units completed with the flag false while their own records
  plainly said otherwise — escaping the spec-debt obligation and the semantic
  judge together, and reporting nothing, because both consumers were handed a
  value that looked correctly resolved (derived-check-hardening E6).
- A unit holding real supplied evidence but no recorded check output is NOT
  marked absent-of-proof. The predicate was first written against recorded
  output alone, which would have armed the feature-boundary door for exactly
  the units carrying the strongest proof in the system; an adviser consult
  caught it before it shipped (worker-conformance D14).
- A feature that drops its only test unit reaches the *missing* coverage debt,
  not a clean close. Before the fix the door read one withdrawn unit two
  contradictory ways at once — counting it as a test unit that exists
  (suppressing *missing*) while also listing it as an offender for not being
  completed. Found live on this feature's own close-door
  (worker-conformance, wc-2c).
- A `tiny` unit never reaches the registered-worker check (B44) — it is
  permitted to run inline by contract, exactly as before this door existed
  (worker-proof, wp-1). It meets a narrower door instead (B44a).
- A unit that touches no owned path, and names no rule home, passes the sync
  door in silence — the door writes nothing, warns about nothing, and adds no
  deviation line. The legacy-cell note (a unit predating the prediction field)
  is written only when the touched set actually carried a skill path, because a
  note about a missing skill prediction on a unit that touched no skill says
  nothing. The first cut of the door wrote that note unconditionally and broke
  nine existing deviation tests that had nothing to do with ownership
  (knowledge-one-home D3, koh-6).
- **Cosmetic, named rather than repaired:** on the finish path the
  diff-versus-test advisory is printed before the sync door can refuse, so a
  finish that is about to be refused still prints an advisory about work that
  will not be recorded. The ordering misleads nobody about the outcome — the
  refusal follows immediately — and was left alone (koh-6).

## Open Gaps

- **The dependency cross-check reports and never blocks.** A unit whose check
  command omits suites the map names still completes, and nothing obliges the
  author to act on the warning — so the coverage the warning describes stays
  advisory. The stronger form, refusing completion until the command covers
  every directly affected suite, was considered and deliberately declined:
  this door stands on the path of every unit, and a refusal here would make
  all work depend on the map being fresh. It ships open and named, never
  recorded as a closed finding (derived-check-hardening E1/E9).
- **Units completed before the absence-of-proof marker existed carry none, so
  the coverage door cannot see them.** A legacy test unit that asserted a pass
  with nothing recorded stays invisible to the *not-green* debt. Backfilling
  the marker onto historical records was out of reach from the door's own
  layer and was not attempted. Named, not closed (worker-conformance, wc-2).
- **The behaviour-change warning and the marker key on different things, so a
  behaviour-changing unit can complete warned but unmarked.** The warning fires
  on missing supplied evidence alone; the marker requires that neither output
  nor evidence was recorded. A behaviour-changing unit that recorded real check
  output therefore warns without arming the feature-boundary door. This is the
  intended reading of R91, but the asymmetry is real and worth stating rather
  than discovering (worker-conformance, wc-4).
- **A workspace declaring only its impacted-test command as "none" takes an
  automatic evidence waiver and completes unmarked**, even though it could run
  a real feature-level verification. That waiver is the older declared-no-test
  semantics, deliberately untouched by this feature; the two exemptions
  (waiver vs marker) read the two declarations differently on purpose, and the
  seam ships named rather than reconciled (worker-conformance, wc-1).

## Pointers (implementation)

- Dependency cross-check at the cap door (B39/R58): `capCell` in
  `packages/bee-rs/crates/bee/src/verbs/cells/mod.rs` (formerly packages/bee/lib/cells.mjs) (byte-mirrored to `packages/bee-rs/crates/bee/src/verbs/cells/mod.rs` (formerly .bee/bin/lib/cells.mjs)),
  around the `queryRegistry(registry, cellFiles, { level: 1 })` call. The map
  is scripts/impact-registry.json (retired with the Node verify pipeline, 2026-08-02); `queryRegistry` is resolved by
  `await import('../../../scripts/impact_registry.mjs')` **inside** the
  existing guarded `try/catch` at the point of use — never a top-level import,
  so a fixture vendoring only `.bee/bin/lib/` (the Node-era vendored mirror, retired 2026-08-02; the single `.bee/bin/bee` binary replaces it) with no sibling `scripts/` tree
  hits the same catch as a missing or malformed map and skips silently.
  `capCell`'s `withStoreLock` callback is `async` to carry that await. The
  warning follows the `ratioWarning` shape in the same module. Evidence:
  traces cell dch-1 (trace purged from .bee/cells/), cell dch-8 (trace purged from .bee/cells/).
- Behavior-change resolution (B40/R59): `resolveDeclaredBehaviorChange` at
  `packages/bee-rs/crates/bee/src/verbs/cells/mod.rs:1821` (formerly packages/bee/lib/cells.mjs), consulted at the cap read
  (`cells.mjs:1869`) only when the top-level field is `undefined`. Evidence:
  trace cell dch-2 (trace purged from .bee/cells/).
- Tests: the removed `cells` unit tests (formerly packages/bee/tests/test_cells.mjs) (the registry-warning rows and the
  two behavior-change resolution rows), the removed `cells` unit tests (formerly packages/bee/tests/test_cli_cells.mjs).
  No automatic check covers these rows now.
- The two loosened doors (B41/R89): `capCell` in `packages/bee-rs/crates/bee/src/verbs/cells/mod.rs` (formerly packages/bee/lib/cells.mjs)
  (byte-mirrored to `packages/bee-rs/crates/bee/src/verbs/cells/mod.rs` (formerly .bee/bin/lib/cells.mjs)) — the `behaviorEvidenceWarning`
  branch (`cells.mjs:1969-1975`) and the `recordedProofWarning` branch
  (`:2186-2190`); the surviving non-empty `files_changed` refusal sits
  immediately below the second at `:2191-2195`. Throw count inside `capCell`
  went 18 → 16.
- The absence-of-proof marker (B42/R90/R91): `proofUnrecorded` at
  `packages/bee-rs/crates/bee/src/verbs/cells/mod.rs:2228-2237` (formerly packages/bee/lib/cells.mjs), written as `trace.proof:
  "unrecorded"` at `:2273`; the workspace exemption is `isNoTestCommand` from
  the config reader applied to `commands.test`. Both doors read
  it in `packages/bee-rs/crates/bee/src/state.rs` (formerly packages/bee/lib/state.mjs): `featureVerifyDebt` (`:2502-2560`) and
  `testCellDebt` (`:2570-2640`).
- The feature coverage door (B43/R93): `testCellDebt` in
  `packages/bee-rs/crates/bee/src/state.rs` (formerly packages/bee/lib/state.mjs) — the withdrawn-unit skip sits before the
  `testCellCount += 1` increment; the debt doors table is `DEBT_DOORS` in the
  same module. Evidence: traces cell wc-1 (trace purged from .bee/cells/), cell wc-2 (trace purged from .bee/cells/),
  cell wc-2c (trace purged from .bee/cells/), cell wc-4 (trace purged from .bee/cells/); reports
  `docs/history/worker-conformance/reports/`. Those tests are removed; core `K4-claims-and-caps` covers only the
  refusal of a bad proof at cap.
- Tests for all of the above: the removed `cells` unit tests (formerly packages/bee/tests/test_cells.mjs) (marker
  table rows) and packages/bee/tests/test_bee_cli.mjs (retired with the Node runtime, 2026-08-02) (end-to-end door rows
  driving real add/claim/verify/cap without hand-writing the marker, plus the
  per-door bypass rows).
- The registered-worker completion door (B44/R94): `registered_worker_for_cell`
  and its call site in `cap_cell_from_flags`,
  `packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs` — checks the
  capping record's `trace.worker` against `state.json`'s `workers[]` entries
  matching this cell's id (the shape `bee state worker add --nickname <n>
  --cell <id> --tier <t> --status <s>` writes). The escape is `--inline-reason
  "<why>"`, recorded as `trace.inline_reason`. Tests:
  the removed `cells` unit tests; no automatic check covers the inline door now. Evidence: trace
  `.bee/cells/archive/worker-proof/wp-1.json`, commit `57738faa`.
- Commit-trailer completion door (B49/R100): `cell_commit_trailer` (the exact
  trimmed line `cell: <id>`), `commit_trailer_history_root`
  (`find_granted_worktree_for_feature`, else the caller's root) and
  `commit_trailer_present` (`git log -n 50 --format=%B%x00` through the crate's
  own `run_git`, never a shell) in
  `packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs:212-261`; fired
  from `handlers_close.rs:219-237` only when `finish` is true and
  `files_changed` is non-empty, after the test-green door and before the
  per-cell lock. The escape is `--commit-pending "<reason>"`, recorded as
  `trace.commit_pending` (`handlers_close.rs:363-368`). Evidence: trace
  `.bee/cells/archive/hook-teeth/bh-6.json`, commit 08e95a4e (cells 89 passed; full suite 1058
  passed, 0 failed, 2026-08-04).
- The sync door (B50/R101): `sync_refusal` in
  `packages/bee-rs/crates/bee/src/verbs/cells/sync_door.rs`, reading
  `knowledge::ownership::load_ownership`/`matches_owned`; called from
  `cap_cell_from_flags` in
  `packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs`, after
  the touched set is built from `finish_support.rs`'s
  `head_commit_numstat` (union `--files`) and before the write. The
  `--sync-ack` flag is parsed in `cap_flags_from` and shape-checked
  alongside `--deviation`; `affects_skills`/`affects_specs` are
  updatable fields in `handlers_write.rs`'s `UPDATE_FIELDS`, so an old
  cell can be backfilled with `cells update`. Tests:
  the removed `cells` unit tests; no automatic check covers this backfill now. Evidence: trace
  `.bee/cells/koh-6.json`.
- Knowledge delta recording (B51, D4): `trace.knowledge_delta` extraction and
  `cap_text` formatting in
  `packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs`
  (`cap_cell_from_flags`, `finish_cap_and_release`).
- The knowledge-used answer (B51a, knowledge-useful-rules D5):
  `read_knowledge_used_answer` beside `read_mistakes_answer` in
  `packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs`, and the
  `trace.knowledge_used` / `trace.no_knowledge_used` write in
  `cap_cell_from_flags`. The herding half is `MailboxResult.knowledge_used`
  in `packages/bee-rs/crates/bee/src/herding/mailbox.rs` and the
  `knowledge_used` key `report_from_job` adds to the report in
  `packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs`, where the
  key is also accepted among `REPORT_OPTIONAL_KEYS`.

## The cap names its principles and meets a proof floor (per-task-router, 2026-11-14)

Read when: a cap is refused for a missing principle answer, or for a proof result weaker than the cell's floor.

Why the floor exists and how it pairs with the tester refusal: [per-task route, tester pairing and proof floors](../doctrine-layer/per-task-route-tester-pairing-and-proof-floors.md).

- A cap's principle answer (`--principle-used`, `--no-principle-used`, or a report `principles_used` array) is required only when the cell's latest prepare record in `.bee/logs/dispatch.jsonl` has `principles_arm` `full` or `summary`, or `principles`, the old name, kept so that a cell prepared before the rename still owes its answer. Arm `none` (the prompt held no principle), the old `holdout` arm and a record with no arm are never refused for silence, because a worker cannot answer for text it did not get. The answer takes principles only, never another skill, and a principle the leader chose in the cell's `skills` is never marked `off_route` (`principles-full-text` D2, D4). The knowledge-used obligation is untouched and stays never-refused.
- The proof floor covers every cell with declared files, checked in order: a docs-only cell (every path `.md` or under `docs/`, whatever its role) takes static, a test-role cell takes its route class's floor, any other cell takes unit. A cell with no files and a non-test role keeps no floor, so roleless fixtures stay legal. The accept rule is in `finish_support.rs`; find the class table there rather than copying it here. Decision `2ea86071`.
- Rejected: keying the floor on roles code and test only — a docs-only checker cell (role test) would refuse its own static parity proof, and a design or writer cell with code files took no floor.
- Guess: a docs-only cell with an empty declared file list gets no docs-only floor, since vacuous truth would grant it the weakest one.
- A `green:live` line of the form `<feature>@<entry> — <path>` caps only when a non-URL path exists, in the feature's worktree or the main checkout: a worker could name evidence that was never made and the cap accepted it. Other `green:live` lines keep the locator-form check only. Decision D11, `docs/history/harness-v32/CONTEXT.md`. The content of the evidence is not judged, with one exception below.
- A verify record that a `green:live` line names is found by what stands at the path, not by the file name or the label, and only a passing conclusion counts, at the cap, `bee close` and `bee worktree merge`. Rejected: read only a labelled path and names that end in `record.json`, because a proof with no label passed with a `rejected` record when it named the run folder or a copy. A file that is not the record of a run itself counts as a broken or too large record only when it starts as a JSON object and its first 64 KiB hold the `schema` key with the value `bee-verify/1`, the form of a record that bee wrote and that was cut or made larger. Rejected: refuse each unreadable file that holds that text, and each large file in a run folder, because a note, a log, a source file or a large picture named as evidence was refused and a cell capped with one blocked the close. What still passes: a path with spaces that no label names, and a changed copy that does not start in that form.
- At the close a record that is gone only warns, because the owner removes old runs with `bee storage clean`; a record that stands and does not pass blocks, also for a cell that was capped before. The close changes no cell and no record.
- The form is searched in every segment of the scope reason, because `--from-job` wraps the worker's whole proof line into the reason, and a first-segment test would let a missing path through on that route.
- A test-role cell whose floor is red-first also caps on `green:live` of that form with a non-empty file, never a URL or a folder: a tester of a bug fix has live proof but no build on which to show red. Decision D13.
- A test-role cell caps with an empty file list and no commit, in every lane, because a tester whose proof suffices has nothing to write and had to make a file to finish. When a commit carries the cell's trailer, the empty list is refused and the commit is named. Every other role still needs a file from lane `small` up. Decision D14.
- For that tester, nothing is read from git on its behalf: `--from-job` records commit `none` and no files instead of the branch diff and the dirty tree, `bee herding run` caps without a trailer commit, and the sync door skips the files of the HEAD commit. In a shared worktree those belong to other workers.

## The cap is a local result (feature-map-dev D11, 2026-12-26)

A cap or a finish of a cell with code files stores `trace.verify`: the acceptance `unverified`, the open duties of the feature map and the newest quick run. It prints one line with their number. It never refuses because a plan is missing. The words are in `docs/knowledge/areas/verify-pipeline/feature-map-plan.md`.

## One combined refusal and the judge override write order (leader-call-thrift D1)

Read when: a cap refused for several missing answers at once, or a needs-revision cap with an override left no audit row.

The cap door gathers its missing-answer refusals (mistakes, principles, principles arm, proof floor, finish commit trailer, sync door) into one refusal that names each fix; state refusals still refuse first and alone. The list and its rationale live in [One refusal for every missing cap answer](claims-and-ownership.md#one-refusal-for-every-missing-cap-answer); this page owns the consequence for the judge door: the override decision is logged only after every check has passed, so a cap refused for a missing answer leaves no override row, and the retry that finally passes writes it once. Pointers: `packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs` (`cap_cell_from_flags`).
