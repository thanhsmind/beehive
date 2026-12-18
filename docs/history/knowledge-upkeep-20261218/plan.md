# knowledge-upkeep-20261218 — plan

## Why

The knowledge upkeep run of 2026-12-18 sent one read-only source reader to each of five picked concepts. Two concepts drifted from their sources. A third concept holds a guess that the code now proves. CONTEXT.md D1 to D4 lock the corrections.

## Scope

One tiny docs cell, `kup1218-1`. It edits only `docs/knowledge/`.

- `docs/knowledge/areas/decision-memory/audit-log.md`: apply D1, D2 and D3.
- `docs/knowledge/areas/okf-profile/freshness-and-document-homes.md`: apply D4.
- `docs/knowledge/areas/verify-pipeline/ci-check-release-and-merge-gate.md`: apply D3.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The closed audit kind set has 27 kinds. | read | packages/bee-rs/crates/bee/src/audit.rs:6 | `pub(crate) const KINDS: [&str; 27] = [` |
| 2 | `cap-proof-would-refuse` is the 27th kind. | read | packages/bee-rs/crates/bee/src/audit.rs:33 | `"cap-proof-would-refuse",` |
| 3 | `bee upkeep due` has six kinds, and `ci` is the sixth. | read | packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs:36 | `const ALL_KINDS: [Kind; 6] = [Kind::Knowledge, Kind::Verify, Kind::FixAt, Kind::Curator, Kind::Eval, Kind::Ci];` |
| 4 | The `ci` kind reads the `ci-upkeep` audit kind. | read | packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs:75 | `Kind::Ci => "ci-upkeep",` |
| 5 | `bee audit log` refuses a kind that is not in `KINDS`. | read | packages/bee-rs/crates/bee/src/verbs/audit.rs:40 | `if !audit::KINDS.contains(&kind) {` |
| 6 | Confirm loads patterns as well as areas. | read | packages/bee-rs/crates/bee/src/verbs/knowledge/freshness.rs:599 | `let mut concepts = load_concepts(&dir, &["areas/", "patterns/"])?;` |

## Cells — current slice (preview)

| id | title | files | deps | you see | proof |
|---|---|---|---|---|---|
| kup1218-1 | Correct drift in the audit log, freshness and CI check concepts | the three concepts | — | 27 kinds, six upkeep kinds, the ci-upkeep gap as a fact, patterns that confirm can stamp | knowledge check --strict; index --check |
| kup1218-2 | Check the corrected concepts against their sources | the three concepts | kup1218-1 | a held or drift verdict per concept | knowledge check --strict; index --check |

```json
[
  {
    "id": "kup1218-1",
    "feature": "knowledge-upkeep-20261218",
    "lane": "tiny",
    "title": "Correct drift in the audit log, freshness and CI check concepts",
    "action": "In audit-log.md, state 27 kinds with cap-proof-would-refuse, six upkeep kinds with ci as the sixth (audit kind ci-upkeep), and that ci-upkeep is not in KINDS so bee audit log refuses it. In freshness-and-document-homes.md, state that a pattern has no grade and is never seeded, but can carry bee.anchors and confirm stamps it. In ci-check-release-and-merge-gate.md, change the ci-upkeep allowlist guess into a fact. Revise in place. Regenerate the knowledge index.",
    "must_haves": {
      "truths": [
        "audit-log.md says the closed kind set has 27 kinds and names cap-proof-would-refuse (audit.rs:6, audit.rs:33)",
        "audit-log.md names ci as the sixth upkeep kind with audit kind ci-upkeep (upkeep_group.rs:36, upkeep_group.rs:75)",
        "audit-log.md and ci-check-release-and-merge-gate.md state that ci-upkeep is not in KINDS and bee audit log refuses it (verbs/audit.rs:40)",
        "freshness-and-document-homes.md says confirm can stamp a pattern that carries bee.anchors (freshness.rs:599)",
        "bee knowledge check --strict and bee knowledge index --check pass"
      ]
    },
    "files": [
      "docs/knowledge/areas/decision-memory/audit-log.md",
      "docs/knowledge/areas/okf-profile/freshness-and-document-homes.md",
      "docs/knowledge/areas/verify-pipeline/ci-check-release-and-merge-gate.md"
    ],
    "verify": ".bee/bin/bee knowledge index --check",
    "slice": 1,
    "deps": [],
    "decisions": [],
    "read_first": [],
    "role": "docs",
    "affects_skills": [],
    "affects_specs": [
      "docs/knowledge/areas/decision-memory/audit-log.md",
      "docs/knowledge/areas/okf-profile/freshness-and-document-homes.md",
      "docs/knowledge/areas/verify-pipeline/ci-check-release-and-merge-gate.md"
    ]
  },
  {
    "id": "kup1218-2",
    "feature": "knowledge-upkeep-20261218",
    "lane": "tiny",
    "title": "Check the corrected concepts against their sources",
    "action": "Read the three edited concepts against audit.rs:6 and 33, upkeep_group.rs:36 and 75, verbs/audit.rs:40 and knowledge/freshness.rs:599. Run bee knowledge check --strict and bee knowledge index --check. Report held or drift per concept.",
    "must_haves": {
      "truths": [
        "each edited claim matches its cited source line",
        "bee knowledge check --strict and bee knowledge index --check pass"
      ]
    },
    "files": [
      "docs/knowledge/areas/decision-memory/audit-log.md",
      "docs/knowledge/areas/okf-profile/freshness-and-document-homes.md",
      "docs/knowledge/areas/verify-pipeline/ci-check-release-and-merge-gate.md"
    ],
    "verify": ".bee/bin/bee knowledge index --check",
    "slice": 1,
    "deps": ["kup1218-1"],
    "decisions": [],
    "read_first": [],
    "role": "test",
    "affects_skills": [],
    "affects_specs": []
  }
]
```

## Proof

`bee knowledge check --strict` and `bee knowledge index --check` pass. kup1218-2 checks the edited claims against their sources.
