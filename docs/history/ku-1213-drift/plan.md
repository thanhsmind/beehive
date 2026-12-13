---
mode: tiny
---

# Plan: Correct two drifted knowledge concepts and confirm the concepts that held

Playbook: skills/bee-planning/playbooks/docs/docs.md (situation docs.md)

Mode: `tiny` — 0 risk flags. One docs-only cell in docs/knowledge/ and one test cell that checks it.

## Summary

Correct three drifted claims in two concepts in place, then confirm the corrected area concept and the area concept that held.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The run ends as died only after three absent reads | read | `packages/bee-rs/crates/bee/src/herding/run.rs:1355` | `let liveness_died = if absent_reads >= 3 {` |
| 2 | An Alive or Unknown read sets the count to zero | read | `packages/bee-rs/crates/bee/src/herding/run.rs:1345` | `absent_reads = 0;` |
| 3 | The concept says one Gone read ends the run | read | `docs/knowledge/areas/bee-herding/claude-session-transport.md:82` | `or no row for the session id, is` |
| 4 | A test ties PROOF_RESULT_VALUES to teaching-site examples | read | `packages/bee-rs/crates/bee/tests/proof_gate.rs:412` | `fn every_site_teaching_the_proof_line_shows_a_qualified_result()` |
| 5 | The steer test floor is four spans | read | `packages/bee-rs/crates/bee/src/hooks/session_init.rs:1668` | `assert!(checked.len() >= 4, "checked only {checked:?}");` |

## Verify deviation

`bee knowledge check --strict` exits 1 on the base: about 920 profile warnings exist before this feature. The docs verify runs the plain check, the index check, and proves that no `stale_anchor` finding names the two area concepts.

## Cells

- ku1213-a (docs): the in-place corrections, the confirms, and the index regen.
- ku1213-b (test): independent check of ku1213-a.

```json
[
 {
  "id": "ku1213-a",
  "title": "Correct two drifted knowledge concepts and confirm the concepts that held",
  "feature": "ku-1213-drift",
  "role": "docs",
  "lane": "tiny",
  "files": [
   "docs/knowledge/areas/bee-herding/claude-session-transport.md",
   "docs/knowledge/patterns/20260821-instruction-text-is-an-untested-code-path.md",
   "docs/knowledge/areas/advisor-protocol/blind-lanes-and-the-convergence-dossier.md",
   "docs/knowledge/index.md",
   "docs/knowledge/areas/bee-herding/index.md",
   "docs/knowledge/areas/advisor-protocol/index.md"
  ],
  "action": "Revise in place in ASD-STE100; never append a correction. (1) claude-session-transport.md line 82: a missing row, or a row with state `failed` or `stopped`, is `Gone`; the run ends as `died` only after three absent reads in a row, and an `Alive` or `Unknown` read sets the count to zero (run.rs:1340-1359, test run_poll_loop_reports_died_after_three_consecutive_absent_reads). Keep 'bee does not stop a session that is already gone'. Change the 'Unknown never counts toward died' line only if it now contradicts. (2) 20260821-instruction-text-is-an-untested-code-path.md lines 84-86: replace 'No test ties PROOF_RESULT_VALUES to the prose that lists its values' with: the test every_site_teaching_the_proof_line_shows_a_qualified_result in packages/bee-rs/crates/bee/tests/proof_gate.rs reads the constant as text and requires each listed teaching site's example proof line to hold one of its values; no test checks prose that lists the values themselves, such as the verify map, so that list still rots unless someone drives it. Add packages/bee-rs/crates/bee/tests/proof_gate.rs to bee.sources. (3) Same file line 102: 'it asserts that it checked more than zero' becomes 'it asserts that it checked at least four spans' (session_init.rs:1668); keep the rule that a scan that finds nothing fails. Check each description frontmatter and 'Read when:' line; change them only if they state a corrected fact. Then run .bee/bin/bee knowledge confirm --id bee-herding-claude-session-transport and .bee/bin/bee knowledge confirm on blind-lanes-and-the-convergence-dossier (use its bee.id from frontmatter). Regenerate the indexes with .bee/bin/bee knowledge index.",
  "goal": "The two concepts state their facts as the code has them and the two area concepts are confirmed at HEAD.",
  "affects_skills": [],
  "affects_specs": [
   "docs/knowledge/areas/bee-herding/claude-session-transport.md",
   "docs/knowledge/patterns/20260821-instruction-text-is-an-untested-code-path.md"
  ],
  "verify": ".bee/bin/bee knowledge check && .bee/bin/bee knowledge index --check && ! .bee/bin/bee knowledge check --strict 2>&1 | rg \"stale_anchor\\] areas/(bee-herding/claude-session-transport|advisor-protocol/blind-lanes-and-the-convergence-dossier)\"",
  "read_first": [
   "packages/bee-rs/crates/bee/src/herding/run.rs",
   "packages/bee-rs/crates/bee/tests/proof_gate.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_init.rs"
  ],
  "must_haves": {
   "why": "A knowledge-upkeep run found three drifted claims in two concepts and two concepts that held.",
   "out_of_scope": [
    "product code",
    "other concepts",
    "the pre-existing profile warnings"
   ],
   "truths": [
    "claude-session-transport says died needs three absent reads in a row",
    "the instruction-text pattern names the proof_gate.rs fence and says what it does not cover",
    "the instruction-text pattern says the steer test needs at least four spans",
    "no stale_anchor finding names the two area concepts"
   ],
   "artifacts": [],
   "key_links": [],
   "prohibitions": [
    "No code comments",
    "Revise in place; never append a correction",
    "Never hand-edit generated index.md files"
   ]
  }
 },
 {
  "id": "ku1213-b",
  "title": "Check the two corrected concepts against their sources",
  "feature": "ku-1213-drift",
  "role": "test",
  "lane": "tiny",
  "deps": ["ku1213-a"],
  "files": [
   "docs/knowledge/areas/bee-herding/claude-session-transport.md",
   "docs/knowledge/patterns/20260821-instruction-text-is-an-untested-code-path.md"
  ],
  "action": "Read the ku1213-a diff. Check each new sentence against its source: run.rs absent_reads and liveness_died, claude_session.rs seen_in, tests/proof_gate.rs every_site_teaching_the_proof_line_shows_a_qualified_result and TEACHING_SITES, session_init.rs the_supervisor_playbook_gives_every_steer_command_the_leader_flag. Check that the two area concepts carry a verified_commit at the ku1213-a commit or later. Run the verify. Edit nothing unless a sentence is wrong.",
  "goal": "Independent proof that the new sentences match the code and the two area concepts are confirmed.",
  "affects_skills": [],
  "affects_specs": [],
  "verify": ".bee/bin/bee knowledge check && .bee/bin/bee knowledge index --check && ! .bee/bin/bee knowledge check --strict 2>&1 | rg \"stale_anchor\\] areas/(bee-herding/claude-session-transport|advisor-protocol/blind-lanes-and-the-convergence-dossier)\"",
  "read_first": [
   "packages/bee-rs/crates/bee/src/herding/run.rs",
   "packages/bee-rs/crates/bee/tests/proof_gate.rs"
  ],
  "must_haves": {
   "why": "A docs cell never certifies itself.",
   "out_of_scope": ["other concepts", "product code"],
   "truths": ["the new sentences match their cited source", "no stale_anchor finding names the two area concepts"],
   "artifacts": [],
   "key_links": [],
   "prohibitions": ["No code comments"]
  }
 }
]
```
