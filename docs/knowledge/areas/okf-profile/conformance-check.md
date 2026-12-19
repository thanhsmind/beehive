---
type: bee.area
title: Bee OKF Profile — the two-level conformance check and its finding codes
description: "How a bundle is graded: OKF errors versus the profile's own errors and warnings, the exact code each finding carries, the emitter-first codec behind them, and the checker's never-writes boundary."
timestamp: 2026-07-22
bee:
  id: okf-profile-conformance-check
  lifecycle: active
  areas: [okf-profile]
  required_context: [areas/okf-profile/overview.md]
  decisions: [D2, D4, D10, D12, D13, D18, D19, D23, D31, G14 (okf-switchover-f3 — the profile-error severity that fails a non-strict chain run)]
  sources: ["okf-foundation cell okf-1 (knowledge.mjs core — emitter-first frontmatter codec, concept model, two-level check verb; trace in `.bee/cells/`, report `docs/history/okf-foundation/reports/`, 2026-07-22)", CONTEXT.md `docs/history/okf-foundation/CONTEXT.md`, "docs/specs/okf-profile.md#B1", "docs/specs/okf-profile.md#B2", "docs/specs/okf-profile.md#B3", "docs/specs/okf-profile.md#B4", "docs/specs/okf-profile.md#E2", "docs/specs/okf-profile.md#P1", "knowledge-orphan-check cell koc-1 (orphan_concept NOTE tier + profile.orphans JSON list; trace .bee/cells/archive/knowledge-orphan-check/koc-1.json, capped 2026-09-06)"]
  authoritative_for: "okf-profile: the two-level conformance check and its finding codes"
  anchors: [packages/bee-rs/crates/bee/src/verbs/knowledge/mod.rs, packages/bee-rs/crates/bee/src/verbs/knowledge/check.rs]
  verified_at: 2026-11-07
  verified_commit: 9861c1b430dc099ce4e0ba481503579ad3a2d738
---

# Bee OKF Profile — The Two-Level Conformance Check and Its Finding Codes

This concept owns how a bundle is graded: the two severities the check reports, the exact codes it
emits, the emitter-first codec that makes those codes possible at zero dependency cost, and the
boundary that keeps the checker a reader and never a writer.

## Behaviors & Operations

**B1 — Two-level check, OKF errors vs. profile findings (D4).** `bee knowledge check` grades every
`.md` inside `docs/knowledge/` (D23). **OKF errors** are the spec's own MUSTs; the **profile** layer
is bee's own, and it has two severities: **profile errors**, which fail on their own, and **profile
warnings**, bee's SHOULD layer, which fail only under `--strict` (`--strict` promotes every warning
to an error). The `--json` shape is
`{okf:{errors:[...]}, profile:{errors:[...], warnings:[...]}, counts}`, and the command exits
non-zero when an OKF error exists, when a profile error exists, or (under `--strict`) when any
finding at all exists. `counts` carries `files`, `concepts`, `errors` (OKF), `profile_errors`, and
`warnings`.

The profile-error severity exists because the chain runs this verb **without** `--strict` (D13), so
an invariant parked in `warnings` is decorative. Exactly the findings that guard *one subject, one
readable authority* live there — see the profile-error table in B2.

**B2 — Exact finding codes emitted by `packages/bee-rs/crates/bee/src/verbs/knowledge/mod.rs` (formerly .bee/bin/lib/knowledge.mjs).**

OKF-error codes (each finding also carries `file` and a human `message`):

| Code | Fires when |
|---|---|
| `unreadable` | The file could not be read at all (a filesystem failure, not itself an OKF clause — but an unreadable file cannot be graded conformant, so it is surfaced as an error). |
| `missing_frontmatter` | A non-reserved `.md` inside the bundle (a concept, D23) has no leading `---` block. |
| `unparseable_frontmatter` | A concept's or the root `index.md`'s frontmatter starts but fails to parse under the emitted subset (D12) — the underlying parser error code and line are folded into the message. |
| `empty_type` | `type` is absent, not a string, or blank (OKF §4.1 MUST). |
| `index_frontmatter` | A **non-root** `index.md` carries any frontmatter at all (OKF §6: index files carry none). |
| `root_index_extra_keys` | The **root** `index.md` carries any key besides `okf_version` (OKF §9). |
| `log_heading_not_iso` | A `## `-level heading inside `log.md` is not an ISO 8601 date (OKF §7 MUST). |

Profile-**error** codes — reported in `profile.errors` and **chain-failing on their own**, with no
`--strict` (G14 layer 3, D4). The chain runs `knowledge check` non-strict by design, so a finding that
guards single-home rules and anti-fork invariants cannot live in `warnings`: a backstop that never
blocks is not a backstop. Exempt trees (`docs/history/`, `docs/discovery/`, `docs/specs/`, `.bee/`)
are skipped during rule marker and copy scans. Markers and references are read **outside code
regions only**: a fenced block (` ``` ` / `~~~`) or an inline backtick span is stripped before the
scan (`strip_code_regions`), so a doc that *teaches* the `<!-- rule: <id> -->` or `(rule: <id>)`
spelling quotes it without homing a rule or pointing at one.

| Code | Fires when |
|---|---|
| `duplicate_authoritative_for` | Two or more concepts claim the same `bee.authoritative_for` subject (D31). Grouped by the **hardened subject skeleton** (NFKC + lowercase + accent strip + confusable fold + punctuation/whitespace collapse), not the raw string — so claims differing only by a trailing period, case, or a Cyrillic homoglyph are one subject with two authorities, not two subjects. |
| `malformed_authoritative_for` | A concept's `bee.authoritative_for` is present but is not one non-empty string (a list, a boolean, an empty or blank string). A claim bee cannot read is an owner the anti-fork gate cannot see, so it is never silently skipped. |
| `dangling_applied_at` (knowledge-one-home koh-2, D4) | A `bee.applied_at` path (trailing-`*` glob allowed) does not resolve to an existing file inside the bundle or at the repo root. With no repo root, out-of-bundle targets are skipped and noted. |
| `dangling_owns` (knowledge-one-home koh-2, D4) | A `bee.owns.*` path (trailing-`*` glob allowed) does not resolve to an existing file or directory inside the bundle or at the repo root. With no repo root, out-of-bundle targets are skipped and noted. |
| `duplicate_rule_home` (knowledge-one-home koh-2, D4) | The same `<!-- rule: <id> -->` opening marker appears in two or more files across the bundle, `AGENTS.md`, and `skills/**`. Exempt trees are skipped, and so are code regions — a backticked or fenced marker is quotation, never a home. |
| `unknown_rule_ref` (knowledge-one-home koh-2, D4) | A `(rule: <id>)` reference appears in a scanned file whose `<id>` is homed by no `<!-- rule: <id> -->` marker in the bundle or `AGENTS.md`. Exempt trees are skipped, and so are code regions — a backticked or fenced reference is quotation, never a pointer. |
| `applied_at_unlinked` (knowledge-one-home koh-2, D4) | A file listed in a concept's `bee.applied_at` contains no `(rule: <id>)` reference for any rule homed in that concept. |
| `owns_missing` (knowledge-one-home koh-2, D4) | An area overview concept (`areas/<area>/overview.md` of type `bee.area`) carries none of the `owns.*` keys (`owns.code`, `owns.skills`, `owns.tests`). |

Profile-warning codes — reported always, failing only under `--strict`:

| Code | Fires when |
|---|---|
| `unknown_type` | `type` parses but is outside the nine D18 types — an OKF consumer must tolerate it; bee flags it. |
| `missing_profile_field` | One of `title`, `description`, `bee.id`, `bee.lifecycle` is missing or blank (D10: never invented — must be authored). |
| `not_canonical` | Parsing the file's frontmatter and re-emitting it (`emitFrontmatter`) does not byte-match the file — a hand-edited colon/`#`/CRLF/key-order outside the canonical emitted form (the advisor round-trip guard). |
| `duplicate_id` | Two or more concepts share one `bee.id` (D31). |
| `dangling_required_context` (knowledge-distill-trigger kdt-1) | A `bee.required_context` entry does not resolve to a real file inside the bundle OR against the repo root (same two-step order `dangling source` uses) — a promote-generated `docs/history/<feature>/...` pointer that exists on disk is not dangling. Both dangling codes also feed the knowledge-freshness close door: findings scoped to a closing feature's touched areas plus its `work/<feature>/` files block `bee close` unless a recorded deferral decision names the feature. |
| `dangling_supersedes` | A `bee.supersedes` id matches no concept's `bee.id` in the bundle. |
| `dangling_source` (knowledge-usable U2, cell ku-2, 2026-08-10) | A `bee.sources` entry that names an in-repo file path resolving to no file on disk is reported, so a concept citing code that a port has since retired degrades visibly instead of silently. |
| `dangling_source` and `dangling_required_context` presence rule (verify-results vr-1, D1) | In a git work tree a repo-root path counts as present only when `git ls-files` tracks it (a tracked directory prefix counts); outside git the `.exists()` rule stays. Why: a gitignored file such as the installed `.bee/bin/bee` exists on one machine only, so CI in a clean clone saw 2 dangling sources while a local run saw 0. |
| `dangling_md_link` (knowledge-link-check klc-1, 2026-08-11) | A relative body link ending in `.md` (external `http(s)`/`mailto`, absolute paths, and anchor-only links are skipped) resolved against the containing file's directory does not exist or escapes the bundle. |
| `dangling_wiki_link` (knowledge-link-check klc-1, 2026-08-11) | A `[[target]]` body reference where neither `target` nor `target` minus an optional `pattern-` prefix matches the stem of any `.md` in the bundle. Code fences and inline backtick spans are stripped first — quoted syntax never warns. A host-repo integration test keeps the shipped bundle clean of both link codes. |
| `invalid_evidence_state` (evidence-ladder el-1, 2026-08-11) | A `bee.evidence` value outside present/wired/exercised, named by file and value. Absent stays valid and reads as present; `bee.evidence_ref` names the enforcing hook/guard/doctor check/test. `bee knowledge report` surfaces the ladder — per-state counts over patterns plus the present-only list — so a doc-only pattern is visible risk, never a silent default. |
| `evidence_without_ref` (mistake-loop-closed D10) | `bee.evidence` is `wired` or `exercised` while `bee.evidence_ref` is absent or empty. Skipped when no repo root is present. |
| `evidence_ref_missing_path` (mistake-loop-closed D10) | `bee.evidence_ref` is split on whitespace, `;`, `(`, and `)` (stripping quotes, backticks, trailing `:`, `,`, and `#fragment`), and a token with a `/` and a file extension exists under none of the repo root, `packages/bee-rs/crates/bee/src`, or `packages/bee-rs/crates/bee`. Skipped when no repo root is present. |

**B2b — The orphan report is a NOTE, never a warning (knowledge-orphan-check cell koc-1,
2026-09-06).** `check` also lists every concept that no other concept links to. It rides the human
output as one `NOTE: orphan_concept: <n> …` line and the `--json` payload as `profile.orphans` (a
path array) with `counts.orphans`, and it carries **no finding code**: it counts toward neither
`errors` nor `warnings`, so `--strict` stays green on it.

The tier is forced by the corpus, not by taste — 207 of 351 concepts were unlinked when the check
shipped, so a warning would have reddened every `--strict` run and broke seven existing tests. The
bar it does set is forward-looking: a NEW concept must not appear in that list — link it from its
area or a sibling pattern.

Two scoping rules keep the list meaningful:

- Only `bee.area` and `bee.pattern` concepts are graded. The feature-history types (`bee.work-item`,
  `bee.plan`, `bee.delivery`, …) only ever link OUT, so grading them would report the whole
  `work/` tree as unreachable.
- An `overview.md` is exempt. An area's front door is a root by construction — the thing other
  concepts reach through, not the thing they cite.

**One concept links to another** when any of these holds, and this same rule is what
`bee knowledge show` reports as `links_in` (`concept-model-and-authoring.md`):

- a `bee.required_context` entry names the target's bundle-relative path (with or without the
  `docs/knowledge/` prefix);
- the body mentions that path as text, in either form;
- a relative markdown link in the body resolves, against the citing file's own directory, to the
  target.

**B3 — Emitter-first parsing, zero dependencies (D12).** `knowledge.mjs` ships its own frontmatter
codec covering exactly the YAML subset its own emitter can produce; anything outside that subset
fails loudly with a typed `{code, message, line}`, never a silent misparse. This is strictly easier
than parsing the three incompatible legacy frontmatter schemas across 114 files, because the bundle
is authored fresh (D20) — the subset is one bee controls.

**B4 — The bundle is read-only from the checker's side (D2).** `knowledge.mjs` performs no writes
at all, apart from `index`'s generated `index.md` files inside the bundle, and never writes into
`.bee/*.json(l)` runtime stores. The bundle is the knowledge layer; it is never a write path into
runtime state, though reads from it are permitted.

## Business Rules

- The checker never leaves `docs/knowledge/` (D23) and never writes anything, anywhere (D2).
- The pointer form a copy carries names a **marker-homed rule id and nothing else**
  (knowledge-one-home D4, koh-10/koh-12). An area concept's own numbered rule (`R138`, `B50`) lives
  in a different namespace: it is cited in prose, never through the pointer form, because no
  `<!-- rule: … -->` marker homes a rule number. A pointer naming one is exactly what
  `unknown_rule_ref` is for.

## Edge Cases Settled

- A hand-edited frontmatter block that still parses but does not re-emit byte-identically is a
  `not_canonical` warning naming the file, not a silent pass — the class of error a colon in an
  unquoted title, a `#` mid-value, or CRLF line endings would otherwise cause.
- **A generated area overview carries its own ownership map, so `bee knowledge bootstrap` cannot
  trip `owns_missing` on its own output** (koh-2). The bootstrap path writes `areas/<area>/overview.md`,
  which is exactly the shape `owns_missing` grades, so the generator emits an `owns.code` entry
  with the overview. A check added over a shape some generator produces is tried against that
  generator in the same cell, or the generator's next run is the first violation.
- **A document that TEACHES the marker or pointer spelling does not home a rule or point at one.**
  Both extractors strip fenced blocks and inline backtick spans first, so quoting the syntax is
  quotation. Before that stripping landed, this very concept read as a second home for every rule
  id it names (koh-2, closed by koh-10).

## Pointers (implementation)

- Checker + emitter-first codec + concept model: `packages/bee-rs/crates/bee/src/verbs/knowledge/mod.rs` (formerly .bee/bin/lib/knowledge.mjs) (mirrored from
  `packages/bee-rs/crates/bee/src/verbs/knowledge/mod.rs` (formerly packages/bee/lib/knowledge.mjs) — scripts/tests/test_lib_mirror.mjs (retired with the Node runtime, 2026-08-02) enforces the
  mirror). `checkBundle` is the two-level check; `emitFrontmatter`/`parseFrontmatter` are the D12
  codec; `CONCEPT_TYPES`/`LIFECYCLES`/`PROFILE_REQUIRED` are the D18/D19 tables.

## Pitfalls found by CI

- A hand-added frontmatter key outside the fixed key lists is emitted in byte order after the known keys, so `signature` must precede `signature_kind`; a pair written the other way round is `not_canonical` on every run. Find the drifted files by diffing the `not_canonical` list of two checkouts, never by eye.
- Run `bee knowledge check` and the ratchet test from a standalone `git clone` when proving a CI red. A `git worktree` of this repository resolves the bundle through the main checkout's store, so its counts can differ from CI (observed: 65 against CI's 67 `not_canonical`, and 348 against 349 `dangling_code_path`).

