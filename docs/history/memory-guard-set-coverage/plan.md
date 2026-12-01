# memory-guard-set-coverage — plan

## Why

The close of owner-rules-enforced stops on two violated patterns. Pattern
20260713: the memory-note guard tests only Write, Edit and MultiEdit, so a
Bash write into a memory note bypasses it. Pattern 20260729: the guard fires
only on `type: feedback`, and one `[unverified]` marker anywhere in a reply
switches off the Stop uncited-reply check. The trigger must come from the
artifact, not from the author's label. A recorded reflect adds a third
defect on the same Stop hook: a backticked JSON fragment in a Sources line
fails as "command not run".

## Scope

Two cells, disjoint files, one wave.

### mgc-1 — memory-note guard (CONTEXT D1, D2)

- `write_guard/memory_note.rs`: any memory note except `MEMORY.md` needs a
  `Home:` line. Remove the `type: feedback` trigger.
- `write_guard/main.rs`: route Bash/exec and apply_patch write targets that
  resolve to a memory note through the check. A literal heredoc or redirect
  body is checked on its result. Any other shell write into a note is refused.
- `packages/bee/LEADER.md` and its rendered copy: the rule sentence names
  any memory note and any write tool. Regen chain runs in the cell.

### mgc-2 — Stop hook (CONTEXT D3, D4)

- `session_close/claims.rs`: drop `[unverified]` lines, then apply the
  uncited rule to the rest.
- `session_close/citations.rs`: a backticked JSON fragment is not a command
  source.

## Proof

Each cell: its scoped `cargo test --bin bee -- <module>` filter, written
red first. A separate dispatched tester per cell. The feature: `bee test`
once, with a private `CARGO_TARGET_DIR`, before merge.

## Cells — current slice (preview)

| id | title | files | deps | you see | proof |
|---|---|---|---|---|---|
| mgc-1 | Refuse every write path that leaves a memory note without a Home line | write_guard/memory_note.rs, write_guard/main.rs, write_guard/tests.rs, packages/bee/LEADER.md, .bee/LEADER.md, release-manifest.json | — | a Bash or type: user memory write with no Home: line is refused | cargo test write_guard; release-manifest --check; onboard |
| mgc-1t | Test the memory-note guard across every write path | write_guard/tests.rs | mgc-1 | adversarial tests by a separate tester | cargo test write_guard |
| mgc-2 | Scope the unverified marker to its own line and skip JSON fragments in sources | session_close/claims.rs, session_close/citations.rs, session_close/tests.rs | — | one [unverified] no longer silences the uncited check; a JSON fragment source passes | cargo test session_close |
| mgc-2t | Test the scoped unverified marker and JSON-fragment sources | session_close/tests.rs | mgc-2 | adversarial tests by a separate tester | cargo test session_close |

The cell packet:

```json
[
  {
    "id": "mgc-1",
    "feature": "memory-guard-set-coverage",
    "title": "Refuse every write path that leaves a memory note without a Home line",
    "lane": "standard",
    "role": "code",
    "deps": [],
    "decisions": [
      "818ada0c"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/write_guard/memory_note.rs",
      "packages/bee-rs/crates/bee/src/hooks/write_guard/main.rs",
      "packages/bee-rs/crates/bee/src/hooks/write_guard/tests.rs",
      "packages/bee/LEADER.md",
      ".bee/LEADER.md",
      "docs/history/codex-harness-hardening/release-manifest.json"
    ],
    "read_first": [
      "docs/knowledge/areas/hook-runtime/write-guard-request-shapes.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Today memory_note_denial in hooks/write_guard/memory_note.rs fires only from the harness_allowlisted_target branch in write_guard/main.rs (around line 711), which handles a single file target from Write/Edit/MultiEdit, and lacks_home_line only fires when the note's frontmatter says type: feedback. Change two things. (1) Trigger from the artifact: a memory note is any file under <home>/.claude/projects/<dir>/memory/ except MEMORY.md (is_memory_note_path already defines it); refuse a write whose resulting text has no line starting Home:, whatever its type: says. Delete is_feedback_note. Reword memory_note_refusal so it no longer says feedback note: it must say every memory note holds only a pointer with a Home: line naming where the rule lives (beehive leader through waggledance, or this project's LEADER.md through the bee chain), and how to fix. (2) Cover the whole write set: Write, Edit, MultiEdit, apply_patch/ApplyPatch, and Bash/exec. For Bash/exec, find every write target in the command (reuse the existing shell write-target extraction the guard already uses for redirects, tee, cp, mv, sed -i and heredoc_writes; read main.rs around lines 300-360 and 860-890 to find it). For a heredoc or redirect write whose body is literal (heredoc_writes gives target, body, append), compute the resulting text (append merges onto the current file) and refuse when it has no Home: line. For any other shell write whose target resolves to a memory note (tee, cp, mv, sed -i, dd, install, python/node -c or a script, printf/echo redirect with a non-literal body), refuse with a FIX telling the agent to use the Write tool with a Home: line. A shell command that only reads a memory note (cat, rg, head) must stay allowed. A write to MEMORY.md must stay allowed. A write elsewhere under <home>/.claude/projects/ must keep today's behavior. Update the rule agents-feedback-changes-framework sentence in packages/bee/LEADER.md ('the write guard refuses a feedback note without one') to say the guard refuses any memory note without one, through any write tool, and make the same edit in .bee/LEADER.md so the rendered copy matches (check how the parity test compares them; if bee dev regen renders it, run that instead and keep only the LEADER.md change). Add tests that drive the full guard entry, one per path: Write with type: user and no Home: refused; Write with Home: allowed; Edit and MultiEdit that remove the Home: line refused; Bash heredoc 'cat > <note> <<EOF' without Home: refused and with Home: allowed; Bash 'echo x >> <note>' onto a file without Home: refused; Bash tee, cp, mv, sed -i and python3 -c writes into a note refused; Bash cat of a note allowed; Write to MEMORY.md allowed. Write each new test first and watch it fail before the fix. After the LEADER.md edit, run the regen chain inside this cell: .bee/bin/bee dev regen (render-skill-trees, then onboard --repo-root . --apply, then release-manifest --write); then restore .claude/skills (git restore .claude/skills && git clean -fd .claude/skills) before the commit. No full-suite run inside this cell.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- write_guard && .bee/bin/bee dev release-manifest --check && .bee/bin/bee onboard --repo-root . --json",
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "must_haves": {
      "truths": [
        "a memory note write with no Home: line is refused whatever its type: frontmatter says",
        "every write tool (Write, Edit, MultiEdit, apply_patch, Bash/exec) that would leave a memory note without Home: is refused",
        "a shell write into a memory note whose result the guard cannot read is refused with a FIX naming the Write tool",
        "reads of memory notes and writes to MEMORY.md stay allowed",
        "every existing write_guard test stays green"
      ],
      "artifacts": [
        {
          "path": "packages/bee-rs/crates/bee/src/hooks/write_guard/memory_note.rs",
          "substantive": "memory_note"
        }
      ],
      "key_links": [],
      "prohibitions": [
        "no code comments",
        "no trigger keyed on the type: frontmatter",
        "no full cargo test suite run inside this cell"
      ],
      "why": "Patterns 20260713 and 20260729: the guard tested one write path and keyed on the author's own label, so a Bash write or a type: user note bypassed it.",
      "out_of_scope": [
        "session_close Stop hook",
        "other write_guard refusals"
      ]
    },
    "behavior_change": true,
    "tester_rule": true
  },
  {
    "id": "mgc-2",
    "feature": "memory-guard-set-coverage",
    "title": "Scope the unverified marker to its own line and skip JSON fragments in sources",
    "lane": "standard",
    "role": "code",
    "deps": [],
    "decisions": [
      "e0b43ca2"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/session_close/claims.rs",
      "packages/bee-rs/crates/bee/src/hooks/session_close/citations.rs",
      "packages/bee-rs/crates/bee/src/hooks/session_close/tests.rs"
    ],
    "read_first": [],
    "affects_skills": [],
    "affects_specs": [],
    "action": "(1) In hooks/session_close/claims.rs, uncited_checked_reply_warning returns None whenever the reply text contains [unverified anywhere. Change it so an [unverified] marker covers only the line it sits on: drop every line that contains [unverified (case-insensitive, as today), then apply the existing rule to what is left: the turn ran a tool call, the remaining text is at least UNCITED_MIN_CHARS chars, and it is not cited (is_cited) -> warn. A reply whose every claim line carries [unverified] still passes. The existing test a_cited_or_unverified_or_short_or_toolless_reply_is_not_flagged in session_close/tests.rs builds long_reply() + ' [unverified]' on one line; keep its intent (a reply where the marked line is the whole reply passes) and add a test where a long uncited multi-line reply has one short line with [unverified] and is still flagged. (2) In hooks/session_close/citations.rs, find_command_source reads any backticked span in a Sources/Nguồn line as a command, so a line like '[2] `{\"phase\":\"idle\"}` from bee status --json' fails with 'command not run'. Make a backticked span that is a JSON fragment (trimmed text starts with { or [, or contains a double-quoted key followed by a colon) not count as a command; fall through to the rest of the line (the ' — ' split) or return None. Add a test that a Sources line with a backticked JSON fragment is not reported, and keep every existing citation test green. Write each new test first and watch it fail before the fix. No full-suite run inside this cell.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- session_close",
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "must_haves": {
      "truths": [
        "one [unverified] marker no longer exempts the other lines of a long uncited reply that ran tools",
        "a reply whose claim lines all carry [unverified] still passes",
        "a backticked JSON fragment in a Sources line is never reported as command not run",
        "every existing session_close test stays green"
      ],
      "artifacts": [
        {
          "path": "packages/bee-rs/crates/bee/src/hooks/session_close/claims.rs",
          "substantive": "uncited_checked_reply_warning"
        }
      ],
      "key_links": [],
      "prohibitions": [
        "no code comments",
        "no full cargo test suite run inside this cell"
      ],
      "why": "Pattern 20260729: an author-written marker switched the whole check off; the JSON-fragment false block was a recorded mailbox reflect on the same Stop hook.",
      "out_of_scope": [
        "write_guard",
        "unverified_agreement_warning"
      ]
    },
    "behavior_change": true,
    "tester_rule": true
  },
  {
    "id": "mgc-1t",
    "feature": "memory-guard-set-coverage",
    "title": "Test the memory-note guard across every write path",
    "lane": "standard",
    "role": "test",
    "deps": [
      "mgc-1"
    ],
    "decisions": [
      "818ada0c"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/write_guard/tests.rs"
    ],
    "read_first": [],
    "affects_skills": [],
    "affects_specs": [],
    "action": "You are the tester for mgc-1, separate from its implementer. Read mgc-1's commit diff and its must_haves. Check each truth against the code by test, not by reading: add any test the implementer missed (at least one adversarial case per truth that the implementer did not write), run the verify, and report any truth that fails. Do not change product code; if a truth fails, stop and report it as BLOCKED with the failing test. No full-suite run inside this cell.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- write_guard",
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "must_haves": {
      "truths": [
        "a memory note write with no Home: line is refused whatever its type: frontmatter says",
        "every write tool (Write, Edit, MultiEdit, apply_patch, Bash/exec) that would leave a memory note without Home: is refused",
        "a shell write into a memory note whose result the guard cannot read is refused with a FIX naming the Write tool",
        "reads of memory notes and writes to MEMORY.md stay allowed",
        "every existing write_guard test stays green"
      ],
      "artifacts": [],
      "key_links": [],
      "prohibitions": [
        "no code comments",
        "no product code change",
        "no full cargo test suite run inside this cell"
      ],
      "why": "rule agents-never-zero-execution-workers: a code cell never certifies itself.",
      "out_of_scope": [
        "product code"
      ]
    },
    "behavior_change": false,
    "tester_rule": true
  },
  {
    "id": "mgc-2t",
    "feature": "memory-guard-set-coverage",
    "title": "Test the scoped unverified marker and JSON-fragment sources",
    "lane": "standard",
    "role": "test",
    "deps": [
      "mgc-2"
    ],
    "decisions": [
      "e0b43ca2"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/session_close/tests.rs"
    ],
    "read_first": [],
    "affects_skills": [],
    "affects_specs": [],
    "action": "You are the tester for mgc-2, separate from its implementer. Read mgc-2's commit diff and its must_haves. Check each truth against the code by test, not by reading: add any test the implementer missed (at least one adversarial case per truth that the implementer did not write), run the verify, and report any truth that fails. Do not change product code; if a truth fails, stop and report it as BLOCKED with the failing test. No full-suite run inside this cell.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- session_close",
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "must_haves": {
      "truths": [
        "one [unverified] marker no longer exempts the other lines of a long uncited reply that ran tools",
        "a reply whose claim lines all carry [unverified] still passes",
        "a backticked JSON fragment in a Sources line is never reported as command not run",
        "every existing session_close test stays green"
      ],
      "artifacts": [],
      "key_links": [],
      "prohibitions": [
        "no code comments",
        "no product code change",
        "no full cargo test suite run inside this cell"
      ],
      "why": "rule agents-never-zero-execution-workers: a code cell never certifies itself.",
      "out_of_scope": [
        "product code"
      ]
    },
    "behavior_change": false,
    "tester_rule": true
  }
]
```

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The guard fires only on a `type: feedback` note | read | packages/bee-rs/crates/bee/src/hooks/write_guard/memory_note.rs:18 | `is_feedback_note(text) && !has_home_line(text)` |
| 2 | The memory check runs only in the single-target harness-allowlist branch | read | packages/bee-rs/crates/bee/src/hooks/write_guard/main.rs:704 | `} else if harness_allowlisted_target(harness_roots, &root, &cwd, &raw_v)? {` |
| 3 | One `[unverified]` anywhere skips the uncited check | read | packages/bee-rs/crates/bee/src/hooks/session_close/claims.rs:54 | `(long && !is_cited(&text) && !text.contains("[unverified")).then(` |
| 4 | Any backticked span in a source line is read as a command | read | packages/bee-rs/crates/bee/src/hooks/session_close/citations.rs:233 | `if let Some(start) = rest.find('`') {` |
| 5 | Shell heredoc writes are already extracted with target, body and append | read | packages/bee-rs/crates/bee/src/hooks/write_guard/main.rs:868 | `for write in heredoc_writes(&command) {` |

## Out of scope

Other write-guard refusals; `unverified_agreement_warning`.
