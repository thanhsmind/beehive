# ku-1213c-drift — Context

## Feature Boundary

A knowledge-upkeep run on 2026-12-13 read five suspect concepts against their sources. Two concepts have a wrong claim. This feature corrects them in place. It also confirms the three concepts that held. It changes no product code.

## Locked Decisions

- D1: `docs/knowledge/areas/decision-memory/owner-brief-contract.md` says that the check names an unknown `brief.language` value. Only `bee backlog briefs` without `--id` names it (`packages/bee-rs/crates/bee/src/verbs/backlog.rs:1430-1431`). With `--id`, the verb validates with the `vi` labels and names no unknown value (`backlog.rs:1414-1425`). The concept says this.
- D2: `docs/knowledge/areas/project/overview.md` says that it maps the tree at commit `ed537f060`, read on 2026-12-08. Its frontmatter says `verified_commit: 82937fb…` and `verified_at: 2026-12-13`. The body points to `bee.verified_commit` and `bee.verified_at` and names no commit or date of its own, so the two cannot disagree again.
- D3: `close-usage-record`, `skillstation-hub-skills-and-aliases` and `blind-lanes-and-the-convergence-dossier` held. Their suspect grade came from commits that change no claim: f307214af (one line in `blind/mod.rs`, `record_timing` in `verbs/mod.rs`), 22dd55de6 (refactor in `hooks/activity.rs`) and c8c5ad504 (tests in `onboard/apply.rs`). Each gets `bee knowledge confirm`. The two corrected concepts get `bee knowledge confirm` after the edit.

### Agent's Discretion

The exact wording of the corrected sentences, in ASD-STE100.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/decision-memory/owner-brief-contract.md | suspect | The unknown-language claim is wrong. |
| docs/knowledge/areas/project/overview.md | suspect | The body commit and date disagree with the frontmatter. |
| docs/knowledge/areas/workflow-state/close-usage-record.md | suspect | Held; needs confirm. |
| docs/knowledge/areas/onboarding/skillstation-hub-skills-and-aliases.md | suspect | Held; needs confirm. |
| docs/knowledge/areas/advisor-protocol/blind-lanes-and-the-convergence-dossier.md | suspect | Held; needs confirm. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/verbs/backlog.rs` | Which `briefs` view names an unknown language. |

## Canonical References

- Upkeep skill: `bee-knowledge-upkeep` (Revise: in place, headline first, grounded in the concept's own sources).

## Outstanding Questions

None.

<!-- bee:not-a-deferral: template heading; this feature defers nothing -->
## Deferred Ideas

None. The upkeep audit row names the concepts that this run did not pick.
<!-- /bee:not-a-deferral -->
