---
mode: small
---

# Plan: A supervisor sees only its own project's board rows

## Summary

Filter the waggledance board where bee reads it, so a supervisor session in a
project other than waggledance gets only its own project's requests and asks
in the SessionStart preamble. Tell the supervisor playbook the same rule.

Playbook: skills/bee-planning/playbooks/bugfix.md (situation bug-fix.md)

Mode: `small` — 0 risk flags: none
Why this is the least workflow that protects the work: one pure filter on
an in-memory struct with red-first tests on the struct and the rendered
preamble, plus one playbook edit; the leader and worker paths do not change.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | waggledance board returns other projects' rows for the beehive cwd | ran | `waggledance board --json --cwd /mnt/data/Projects/goglbe/beehive` (0.5.7) | `"project_id": "beehive"`, requests `goglbe-tools` x8, asks `agent-works`, `resonancecalendar`, `haw-2026-imexpharm`, `haw2026oppo`, `waggledance` |
| 2 | bee renders every board row with no project filter | read | `packages/bee-rs/crates/bee/src/hooks/session_preamble/supervisor.rs:53-76` | `format!("Open requests ({}):", board.requests.len()),` |
| 3 | The supervisor branch is the single place the board reaches the preamble | read | `packages/bee-rs/crates/bee/src/hooks/session_role.rs:114-118` | `Some(b) if b.role == "supervisor" && b.project_id.is_some() => {` |

## Cells (current slice)

```json
[
  {
    "id": "bop-1",
    "title": "Keep only the own project's rows on a supervisor board outside waggledance",
    "feature": "board-own-project",
    "lane": "small",
    "role": "code",
    "files": ["packages/bee-rs/crates/bee/src/hooks/session_role.rs"],
    "read_first": ["docs/history/board-own-project/CONTEXT.md", "packages/bee-rs/crates/bee/src/hooks/session_preamble/supervisor.rs"],
    "decisions": ["D1"],
    "deps": [],
    "affects_skills": [],
    "affects_specs": [],
    "judge_obligation_ack": "small lane: separate tester worker verifies the cell",
    "must_haves": {"truths": [
      "resolve_role returning SessionRole::Supervisor with a board whose project_id is beehive drops every request and ask whose project_id is not beehive",
      "A board whose project_id is waggledance keeps every project's rows",
      "The preamble built from a resolved beehive supervisor board names no other project",
      "The leader and worker paths are unchanged, and a supervisor board with no foreign rows is unchanged"
    ]},
    "action": "Per CONTEXT.md D1: in hooks/session_role.rs add a method on Board that retains only the requests and asks whose project_id equals board.project_id, unless board.project_id is \"waggledance\" (a named const). Call it in resolve_role on the Supervisor branch, so build_supervisor_preamble gets only scoped rows and its counts count the kept rows. No code comments. Add red-first tests in the session_role tests module: a supervisor board for beehive with rows of beehive, goglbe-tools and agent-works keeps only the beehive rows; a supervisor board for waggledance keeps all rows; the preamble rendered from the resolved beehive board contains no goglbe-tools or agent-works text and counts only the kept rows.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- session_role session_preamble::supervisor session_init",
    "acceptance": "All four truths hold with named tests; the scoped tests are green"
  },
  {
    "id": "bop-2",
    "title": "Tell a supervisor outside waggledance to report only its own project",
    "feature": "board-own-project",
    "lane": "small",
    "role": "docs",
    "files": ["packages/bee/playbooks/supervisor.md", "docs/history/codex-harness-hardening/release-manifest.json", ".bee/playbooks/supervisor.md"],
    "read_first": ["docs/history/board-own-project/CONTEXT.md"],
    "decisions": ["D2"],
    "deps": [],
    "affects_skills": [],
    "affects_specs": [],
    "judge_obligation_ack": "docs cell: parity check by bee dev regen and the playbook tests",
    "must_haves": {"truths": [
      "The rule block says: in a project other than waggledance, the supervisor reads and reports only the rows of its own project from waggledance board; only the waggledance supervisor sees every project",
      "Part 1 and Part 3 examples show rows of one project only, the session's own project",
      "The text keeps ASD-STE100 style"
    ]},
    "action": "Per CONTEXT.md D2: edit packages/bee/playbooks/supervisor.md. Add the own-project rule to the rule block and to Part 1 step 2. Change the Part 1 example so every row belongs to one project (the session's own project), and keep the Part 3 example in one project. Then run bee dev regen to update mirrors and commit them with the source.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- supervisor playbook && .bee/bin/bee dev release-manifest --check && .bee/bin/bee onboard --repo-root . --json",
    "acceptance": "All three truths hold; scoped tests green; regen leaves no diff"
  },
  {
    "id": "bop-3",
    "title": "Verify the own-project board scope on every output surface",
    "feature": "board-own-project",
    "lane": "small",
    "role": "test",
    "files": ["packages/bee-rs/crates/bee/src/hooks/session_role.rs", "packages/bee-rs/crates/bee/src/hooks/session_init.rs"],
    "read_first": ["docs/history/board-own-project/CONTEXT.md", "docs/knowledge/patterns/20260710-a-non-exposure-invariant-needs-a-test-on.md"],
    "decisions": ["D1", "D2"],
    "deps": ["bop-1", "bop-2"],
    "affects_skills": [],
    "affects_specs": [],
    "judge_obligation_ack": "small lane: this cell is the independent tester",
    "must_haves": {"truths": [
      "A test drives the SessionStart hook with a fake waggledance binary that prints a beehive supervisor board with rows of other projects, and the hook text names no other project",
      "The same hook test with a waggledance project board keeps every project's rows",
      "bop-2's playbook states the own-project rule and its examples use one project"
    ]},
    "action": "Independent tester for bop-1 and bop-2, sharing no context with their implementers. Read the bop-1 diff and check each of its truths. Add an end-to-end test in session_init.rs (or the session_role fake-binary harness) that runs the SessionStart path with a fake waggledance board for beehive carrying goglbe-tools and agent-works rows, and asserts the hook text has no foreign project; add the waggledance-project counterpart. Read bop-2's playbook diff against its truths. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- session_role session_preamble::supervisor session_init",
    "acceptance": "All three truths hold with named tests; the scoped tests are green"
  }
]
```
