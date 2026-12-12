# factory-p0b-error-ledger — Plan

Playbook: skills/bee-planning/playbooks/feature.md (situation skills/bee-planning/playbooks/feature/feature.md)

Lane: standard. Class: feature. Decisions: CONTEXT.md D1–D11.

## Summary

Cell feb-1 builds the walking skeleton: the `errors` module, the writer, CLI refusal rows from `record_timing`, the lane-based feature, and the refusal notes of the 12 top failing verbs. Cell feb-2 adds hook and worker rows. Cell feb-3 adds `bee report errors` and the feedback source. Cell feb-4 writes the knowledge concept. Cell feb-5 is the independent tester. Cells run in series because they build one crate.

architect skipped: the row shape is locked in the plan r2 and CONTEXT.md D1; there is one shape to build.
tutorial skipped: no other code calls the ledger as a library outside this crate.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The timing row has no code and no session. | read | packages/bee-rs/crates/bee/src/verbs/mod.rs:219 | `json!({"ts": ts, "cmd": cmd, "ms": ms, "ok": ok, "feature": timing_feature(root, session_id)})` |
| 2 | Feature resolves only from a bound session. | read | packages/bee-rs/crates/bee/src/verbs/mod.rs:215 | `state_group::store::session_binding(Some(session_id?), root).ok()?.1` |
| 3 | A report member owns its own dispatch. | read | packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs:91 | `if args.first()?.to_str()? != "report" \|\| args.get(1)?.to_str()? != "outcomes" {` |

## Throughput checkpoint

- Blocking first steps: the gate; then feb-1 (the module every later cell calls).
- Independent workstreams: n/a: every cell builds one crate; parallel workers break each other's compile.
- Shared mutable state: `.bee/logs/errors.jsonl` is append-only, one line per write, so many processes can write it.
- Smallest safe decomposition: skeleton, hook writers, reader, docs, tester.

## Cells

```json
[
  {
    "id": "feb-1",
    "title": "Record CLI refusals as bee-error/1 rows with a code, a fingerprint and the worktree feature",
    "feature": "factory-p0b-error-ledger",
    "lane": "standard",
    "role": "code",
    "files": [
      "packages/bee-rs/crates/bee/src/errors.rs",
      "packages/bee-rs/crates/bee/src/main.rs",
      "packages/bee-rs/crates/bee/src/verbs/mod.rs",
      "packages/bee-rs/crates/bee/src/verbs/cells/util.rs",
      "packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs",
      "packages/bee-rs/crates/bee/src/verbs/cells/handlers_meta.rs",
      "packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs",
      "packages/bee-rs/crates/bee/src/verbs/state_group/set_gate.rs",
      "packages/bee-rs/crates/bee/src/verbs/drivers/close.rs",
      "packages/bee-rs/crates/bee/src/verbs/worktree/merge.rs",
      "packages/bee-rs/crates/bee/src/verbs/decisions/verbs_write.rs"
    ],
    "read_first": [
      "docs/history/factory-p0b-error-ledger/CONTEXT.md",
      "docs/history/factory-p0b-error-ledger/plan.md"
    ],
    "decisions": ["D1", "D2", "D3", "D4", "D5", "D6", "D7"],
    "affects_skills": [],
    "affects_specs": ["workflow-state"],
    "deps": [],
    "must_haves": {
      "truths": [
        "a new crate module errors owns ErrorEvent with a Source enum of the eight sources, errors::record appends one JSON line to .bee/logs/errors.jsonl, and a write error never changes the caller's exit code",
        "fingerprint is the first 12 hex of sha256 over source, code and surface joined by NUL, and two events with the same triple share it",
        "detail keeps at most 200 characters and replaces a secret-shaped token with [redacted]",
        "a bee verb that fails after note_refusal writes one cli-refusal row whose code is the first [snake_code] in the text, else a slug of at most 6 words from the refused clause with ids, numbers, quotes and paths removed, else unclassified",
        "a failing verb with no noted refusal still writes a cli-refusal row with code unclassified",
        "the timing row carries code and session, and feature resolves from the granted worktree lane when no session is bound",
        "the refusal emitters reached by cells finish, cells add, dispatch prepare, state gate, close, worktree merge, state route, dispatch authorize, cells leader-check, decisions log, gate preview and state set call note_refusal; a test drives at least cells finish, cells add and state gate refusals to a classified code"
      ],
      "why": "5817 refused verb runs carry no code and 99.8 percent carry no feature, so no one can count the same failure twice (factory plan P0b).",
      "out_of_scope": ["hook rows", "bee report errors", "feedback collect"],
      "prohibitions": ["No code comments", "Never store tool input or file content in a row"]
    },
    "action": "Create errors.rs per D1 to D5 (pure fns for code extraction, fingerprint and redaction; thin writer). Reuse crate::verbs::feedback::has_secret and an existing sha256 helper. Add the process-wide refusal slot and note_refusal. In verbs/mod.rs make record_timing take the slot when ok is false, write the cli-refusal row, and add code and session to the timing row; resolve feature per D6 (find the worktree lane resolver that bee already uses for a granted worktree; reuse it). Find the refusal emit points of the 12 verbs in D7 (Fail::Thrown printing sites, refuse helpers, emit_unsupported_root, emit_no_root_error) and call note_refusal there; prefer the shared emit helpers over each call site. Tests red-first. The files list names the likely files; touch another emitter file when the verb's refusal lives there and name it in the report. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- errors",
    "acceptance": "All truths hold with named tests; errors tests green; clippy clean."
  },
  {
    "id": "feb-2",
    "title": "Record guard denials, tool failures, Stop blocks and non-done worker results in the error ledger",
    "feature": "factory-p0b-error-ledger",
    "lane": "standard",
    "role": "code",
    "files": [
      "packages/bee-rs/crates/bee/src/errors.rs",
      "packages/bee-rs/crates/bee/src/hooks/worker_guard.rs",
      "packages/bee-rs/crates/bee/src/hooks/supply_chain/mod.rs",
      "packages/bee-rs/crates/bee/src/hooks/write_guard/main.rs",
      "packages/bee-rs/crates/bee/src/hooks/activity.rs",
      "packages/bee-rs/crates/bee/src/hooks/session_close/mod.rs",
      "packages/bee-rs/crates/bee/src/herding/mailbox.rs"
    ],
    "read_first": [
      "docs/history/factory-p0b-error-ledger/CONTEXT.md",
      "docs/history/factory-p0b-error-ledger/plan.md"
    ],
    "decisions": ["D1", "D3", "D4", "D8"],
    "affects_skills": [],
    "affects_specs": ["hook-runtime", "bee-herding"],
    "deps": ["feb-1"],
    "must_haves": {
      "truths": [
        "a write-guard deny, a worker-guard deny and a supply-chain deny each write one guard-deny row with surface the hook name and a stable code",
        "a PostToolUseFailure payload writes one tool-failure row with surface the tool name and detail from the error string only, never tool_input",
        "a Stop hook block writes one stop-block row with a code naming the block kind",
        "a herded worker result with status blocked or question, or a HANDOFF, PARKED or NOOP token, writes one worker-status row with job, cell, feature and role when the job record has them",
        "an allowed tool call and a done result write no row"
      ],
      "why": "Guard denials, tool failures and Stop blocks leave no row today, so repeated friction is invisible (factory plan P0b).",
      "out_of_scope": ["bee report errors", "rows for stores that exist (hooks.jsonl crash and model-guard deny, detector events, job stalls)"],
      "prohibitions": ["No code comments", "Never store tool input or file content in a row", "A ledger write never changes a hook decision"]
    },
    "action": "Call errors::record at each site in D8. Find the single deny-emit return in write_guard main.rs (run_native_with_roots returns Emit) rather than each deny. For PostToolUseFailure read the payload error field (check the Claude Code hook payload shape in the existing tests or fixtures; when absent, code tool-error and detail null). For worker results find where the mailbox result status and the HANDOFF/PARKED/NOOP tokens are parsed (rg the tokens across herding/ and verbs/cells) and write there once per result. Tests red-first in the existing test modules of each hook. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- hooks",
    "acceptance": "All truths hold with named tests; hooks tests green; clippy clean."
  },
  {
    "id": "feb-3",
    "title": "Add bee report errors and read the error ledger in feedback collect",
    "feature": "factory-p0b-error-ledger",
    "lane": "standard",
    "role": "code",
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/report_errors.rs",
      "packages/bee-rs/crates/bee/src/verbs/mod.rs",
      "packages/bee-rs/crates/bee/src/verbs/feedback.rs",
      "packages/bee-rs/crates/bee/src/generated/registry_payload.json"
    ],
    "read_first": [
      "docs/history/factory-p0b-error-ledger/CONTEXT.md",
      "packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs"
    ],
    "decisions": ["D9", "D10", "D11"],
    "affects_skills": [],
    "affects_specs": ["workflow-state"],
    "deps": ["feb-2"],
    "must_haves": {
      "truths": [
        "bee report errors lists the top 10 fingerprints by count with first seen, last seen, features touched, code, surface and recovered count, in text and --json",
        "bee report errors reads hooks.jsonl crash and model-guard deny rows, supervisor detector events and stalled job records as bee-error/1 rows at read time without writing any store",
        "a cli-refusal followed by an ok timing row of the same cmd and session inside 10 minutes counts as recovered; one after 11 minutes does not",
        "--since, --by fingerprint|feature|role|source and --limit work, and the output prints the unclassified share and the share of cli-refusal rows with a feature",
        "bee report errors with no errors.jsonl and no other source exits 0 and says no error events recorded",
        "bee feedback collect lists one candidate per fingerprint with source errors.jsonl#<fingerprint> and frequency equal to its row count, and lists .bee/logs/errors.jsonl in sources_scanned or sources_absent",
        "bee report errors is in the command registry and its help lists its flags"
      ],
      "why": "Rows without a reader repeat the 1536 unseen hook crashes (factory plan P0b).",
      "out_of_scope": ["new writers", "LLM clustering"],
      "prohibitions": ["No code comments", "Read-only: the verb writes only timings"]
    },
    "action": "Model report_errors.rs on report_outcomes.rs (own try_native for report errors, hand parser, pure build fn over parsed rows, thin shell). Register it in verbs/mod.rs try_native. Add the registry entry the way report outcomes has one (find the generator; regenerate when one exists; then run the registry and command-count tests). Add the ledger source to feedback collect per D11 and update the hard-coded sources lists in its tests. Tests red-first. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- report_errors",
    "acceptance": "All truths hold with named tests; report_errors and feedback tests green; clippy clean."
  },
  {
    "id": "feb-4",
    "title": "Document the error ledger in a knowledge concept",
    "feature": "factory-p0b-error-ledger",
    "lane": "standard",
    "role": "docs",
    "files": [
      "docs/knowledge/areas/workflow-state/error-ledger.md"
    ],
    "read_first": [
      "docs/history/factory-p0b-error-ledger/CONTEXT.md",
      "docs/knowledge/areas/workflow-state/outcome-scorecard.md"
    ],
    "decisions": ["D1", "D2", "D5", "D9", "D10"],
    "affects_skills": [],
    "affects_specs": ["workflow-state"],
    "deps": ["feb-3"],
    "must_haves": {
      "truths": [
        "docs/knowledge/areas/workflow-state/error-ledger.md states the bee-error/1 row, the eight sources and which are written versus read-time, the fingerprint rule, the code extraction rule and bee report errors, citing factory-p0b-error-ledger D-numbers one per line"
      ],
      "why": "The next reader of errors.jsonl needs the rules without reading the code.",
      "out_of_scope": ["code"],
      "prohibitions": ["ASD-STE100 prose"]
    },
    "action": "Write the concept with the frontmatter shape of outcome-scorecard.md; anchors list errors.rs, report_errors.rs and verbs/mod.rs. Run bee knowledge check.",
    "verify": ".bee/bin/bee knowledge check",
    "acceptance": "The truth holds; knowledge check reports no new error for the file."
  },
  {
    "id": "feb-5",
    "title": "Pin the error ledger rows, code extraction and bee report errors with independent tests",
    "feature": "factory-p0b-error-ledger",
    "lane": "standard",
    "role": "test",
    "files": [
      "packages/bee-rs/crates/bee/src/errors.rs",
      "packages/bee-rs/crates/bee/src/verbs/report_errors.rs"
    ],
    "read_first": [
      "docs/history/factory-p0b-error-ledger/CONTEXT.md",
      "docs/history/factory-p0b-error-ledger/plan.md"
    ],
    "decisions": ["D2", "D3", "D5", "D6", "D10"],
    "affects_skills": [],
    "affects_specs": ["workflow-state"],
    "deps": ["feb-1", "feb-2", "feb-3", "feb-4"],
    "must_haves": {
      "truths": [
        "a refusal text with an id, a path and a number yields the same code as the same refusal with other values",
        "an AKIA-shaped token in a refusal text never reaches errors.jsonl",
        "the built binary run in a temp onboarded repo: a refused bee cells add writes a cli-refusal row with a classified code and the worktree feature",
        "bee report errors --json on the real store at /mnt/data/Projects/goglbe/beehive exits 0 and lists hook-crash rows",
        "bee knowledge check reports no error for docs/knowledge/areas/workflow-state/error-ledger.md"
      ],
      "why": "A code cell never certifies itself.",
      "out_of_scope": ["production code changes"],
      "prohibitions": ["No code comments", "Do not change production code"]
    },
    "action": "You are the independent tester for feb-1 to feb-4. Read their diffs (git log -p on this branch). Add tests for each truth in the existing test modules. Run the built binary against the real store read-only with --root or from that directory without writing it. If a truth fails, stop and report [BLOCKED] with the failing output. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- errors",
    "acceptance": "All truths hold with named tests; errors and report_errors tests green."
  }
]
```

## Proof

- Cells: the verify line of each cell.
- Feature: `bee test` once in the worktree with a private `CARGO_TARGET_DIR`.
- Live: the built binary refuses a verb in a sandbox and `bee report errors` lists it.
