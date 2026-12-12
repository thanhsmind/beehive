---
mode: tiny
---

# Plan: Name the prompt_file_unreadable refusal in the workspace-protocol verify rule and confirm four concepts that held

Playbook: skills/bee-planning/playbooks/docs.md (situation docs.md)

Mode: `tiny` — 0 risk flags. One docs-only cell in docs/knowledge/ and one test cell that checks it.

## Summary

Correct the verify exit rule in the workspace-protocol concept, then confirm that concept and four concepts that held.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | Every verify refusal exits 1 | read | `packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs:5632` | `(Value::Object(r), 1u8)` |
| 2 | An unreadable prompt file is a refusal after the record is found | read | `packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs:5663-5665` | `Err(e) => {` / `"prompt_file_unreadable",` |
| 3 | The concept says verify exits 0 whenever it finds the record | read | `docs/knowledge/areas/workflow-state/workspace-protocol.md:149` | `Verify exits 0 whenever it finds the record.` |
| 4 | R7 repeats the same rule | read | `docs/knowledge/areas/workflow-state/workspace-protocol.md:196-197` | `It exits 0 for every` / `record it finds (D8).` |

## Verify deviation

`bee knowledge check --strict` exits 1 on the base: about 920 profile warnings exist before this feature. The docs verify runs the plain check, the index check, and proves that no `stale_anchor` finding names the five concepts.

## Cells

- kuw1212-a (docs): the in-place correction, five confirms, and the index regen.
- kuw1212-b (test): independent check of kuw1212-a.

```json
[
 {
  "id": "kuw1212-a",
  "title": "Name the prompt_file_unreadable refusal in the workspace-protocol verify rule and confirm four concepts that held",
  "feature": "ku-1212-wsp",
  "role": "docs",
  "lane": "tiny",
  "files": [
   "docs/knowledge/areas/workflow-state/workspace-protocol.md",
   "docs/knowledge/areas/bee-herding/claude-session-transport.md",
   "docs/knowledge/areas/bee-herding/thin-peer-boot.md",
   "docs/knowledge/areas/project/overview.md",
   "docs/knowledge/areas/workflow-state/outcome-scorecard.md",
   "docs/knowledge/index.md",
   "docs/knowledge/areas/workflow-state/index.md",
   "docs/knowledge/areas/bee-herding/index.md",
   "docs/knowledge/areas/project/index.md"
  ],
  "action": "Revise in place in ASD-STE100; never append a correction. In docs/knowledge/areas/workflow-state/workspace-protocol.md: (1) in the '**`bee dispatch verify` (D8).**' paragraph, replace the sentence 'Verify exits 0 whenever it finds the record.' with sentences that say: when --prompt-file is given, the record has a prompt_sha256, and the file cannot be read, verify returns the typed refusal prompt_file_unreadable and exits 1; its fix tells the leader to save the carried prompt field byte-exact and run again; in every other case where it finds the record, verify exits 0. (2) Replace R7 ('`bee dispatch verify` reports and never gates. It exits 0 for every record it finds (D8).') so it says verify reports and never gates, and exits 0 for every record it finds, except the prompt_file_unreadable refusal, which exits 1 (D8). Source: verify_dispatch in packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs:5625-5681 (refuse returns exit 1 at :5632; the unreadable branch at :5663-5668). Check the description frontmatter line and the 'Read when:' line; change them only if they state the exit rule. Then run .bee/bin/bee knowledge confirm --id for each of workflow-state-workspace-protocol, bee-herding-claude-session-transport, bee-herding-thin-peer-boot, area-project-overview, workflow-state-outcome-scorecard. Regenerate the indexes with .bee/bin/bee knowledge index.",
  "goal": "The workspace-protocol concept states every verify exit path and all five concepts are confirmed at HEAD.",
  "affects_skills": [],
  "affects_specs": [
   "docs/knowledge/areas/workflow-state/workspace-protocol.md"
  ],
  "verify": ".bee/bin/bee knowledge check && .bee/bin/bee knowledge index --check && ! .bee/bin/bee knowledge check --strict 2>&1 | rg \"stale_anchor\\] areas/(workflow-state/workspace-protocol|bee-herding/claude-session-transport|bee-herding/thin-peer-boot|project/overview|workflow-state/outcome-scorecard)\"",
  "read_first": [
   "packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs"
  ],
  "must_haves": {
   "why": "A knowledge-upkeep run found one concept whose verify exit rule misses a refusal and four that held.",
   "out_of_scope": [
    "product code",
    "other concepts",
    "the pre-existing dangling_code_path findings"
   ],
   "truths": [
    "the D8 paragraph and R7 name the prompt_file_unreadable refusal and its exit 1",
    "no stale_anchor finding names the five concepts"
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
  "id": "kuw1212-b",
  "title": "Check the corrected workspace-protocol concept against its source",
  "feature": "ku-1212-wsp",
  "role": "test",
  "lane": "tiny",
  "deps": [
   "kuw1212-a"
  ],
  "files": [
   "docs/knowledge/areas/workflow-state/workspace-protocol.md"
  ],
  "action": "Read the kuw1212-a diff. Check the new sentences against verify_dispatch in packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs:5625-5681. Check that the five concepts carry a verified_commit at the kuw1212-a commit or later. Run the verify. Edit nothing unless a sentence is wrong.",
  "goal": "Independent proof that the new sentences match the code and the five concepts are confirmed.",
  "affects_skills": [],
  "affects_specs": [],
  "verify": ".bee/bin/bee knowledge check && .bee/bin/bee knowledge index --check && ! .bee/bin/bee knowledge check --strict 2>&1 | rg \"stale_anchor\\] areas/(workflow-state/workspace-protocol|bee-herding/claude-session-transport|bee-herding/thin-peer-boot|project/overview|workflow-state/outcome-scorecard)\"",
  "read_first": [
   "packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs"
  ],
  "must_haves": {
   "why": "A docs cell never certifies itself.",
   "out_of_scope": [
    "other concepts",
    "product code"
   ],
   "truths": [
    "the new sentences match their cited source",
    "no stale_anchor finding names the five concepts"
   ],
   "artifacts": [],
   "key_links": [],
   "prohibitions": [
    "No code comments"
   ]
  }
 }
]
```
