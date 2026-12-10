---
artifact_contract: bee-plan/v2
mode: standard
---

# Plan: Policy ladder

## Summary

Each project learns its own policy from its outcomes. `bee policy report`
reads incidents per path (fix-first cells, P1 review findings, Revert
commits) and clean closed features, and gives each `rigor_floor` row a
verdict. `bee policy apply --tighten` raises floors after an incident.
`bee policy apply --loosen` lowers a floor one rank only with the owner's
words. The session start shows the ladder when it has work.

Mode: `standard` — public contracts (a new verb group, new optional
`rigor_floor` fields, a new audit kind, a new preamble block).
Situation followed: `skills/bee-planning/playbooks/feature/feature.md`.
Architect skipped: the data shape extends the existing `rigor_floor` row; the
new logic is one pure verdict function over read-time records.
Statechart: n/a (no event-order flow; each run is a pure read, then one write).
Tutorial: the knowledge concept in pla-4 is the caller page.

## Requirements (from CONTEXT.md)

D1 row fields, D2 incident sources, D3 clean runs, D4 verdicts and `add`,
D5 report, D6 tighten, D7 loosen, D8 preamble block, D9 window and `add` glob.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | Repo policy rows come from the `rigor_floor` config key | read | packages/bee-rs/crates/bee/src/verbs/cells/rigor_floor.rs:94 | `match bstate::read_config_raw(root).get("rigor_floor")` |
| 2 | Today a floor only goes up | read | packages/bee-rs/crates/bee/src/verbs/cells/rigor_floor.rs:220 | `A floor can be raised, never lowered.` |
| 3 | A review finding carries a `severity` of `P1` | read | packages/bee-rs/crates/bee/src/verbs/reviews.rs:1392 | `matches!(f.get("severity"), Some(Value::String(s)) if s == "P1")` |
| 4 | Fix-first cells carry `fixes_feature` | read | packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs:453 | `obj.get("fixes_feature")` |
| 5 | The close record carries `closed_at` | read | packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs:688 | `r.get("closed_at")` |
| 6 | The preamble renders a heading block per debt kind | read | packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs:882 | `lines.push(format!("### Fix-at debt: {}", debt.describe()));` |
| 7 | beehive itself has no repo rigor_floor rows yet | ran | `bee config get --key rigor_floor` | `"rigor_floor" is not set` |

## Role assignments

```json
{
  "schema_version": "1.0",
  "runtime": "claude",
  "roster_sha256": "d4e696dbde7989d6388dacce3fd7057cb3a6935b46024b79698596a46f6f41d3",
  "stages": [
    {
      "stage": "advisor",
      "classification": "not-applicable",
      "role": "advisor",
      "reason": "not needed: narrow extension of rigor_floor, rejected options recorded in decision d72ba168"
    },
    {
      "stage": "code",
      "classification": "required",
      "role": "code",
      "reason": "three Rust cells in one crate"
    },
    {
      "stage": "deploy",
      "classification": "not-applicable",
      "role": "deploy",
      "reason": "not needed: narrow extension of rigor_floor, rejected options recorded in decision d72ba168"
    },
    {
      "stage": "design",
      "classification": "not-applicable",
      "role": "design",
      "reason": "not needed: narrow extension of rigor_floor, rejected options recorded in decision d72ba168"
    },
    {
      "stage": "docs",
      "classification": "required",
      "role": "docs",
      "reason": "the knowledge concept for the ladder"
    },
    {
      "stage": "extraction",
      "classification": "not-applicable",
      "role": "extraction",
      "reason": "not needed: narrow extension of rigor_floor, rejected options recorded in decision d72ba168"
    },
    {
      "stage": "generation",
      "classification": "not-applicable",
      "role": "generation",
      "reason": "not needed: narrow extension of rigor_floor, rejected options recorded in decision d72ba168"
    },
    {
      "stage": "hat-alternatives",
      "classification": "not-applicable",
      "role": "hat-alternatives",
      "reason": "not needed: narrow extension of rigor_floor, rejected options recorded in decision d72ba168"
    },
    {
      "stage": "hat-facts-gaps",
      "classification": "not-applicable",
      "role": "hat-facts-gaps",
      "reason": "not needed: narrow extension of rigor_floor, rejected options recorded in decision d72ba168"
    },
    {
      "stage": "hat-risks",
      "classification": "not-applicable",
      "role": "hat-risks",
      "reason": "not needed: narrow extension of rigor_floor, rejected options recorded in decision d72ba168"
    },
    {
      "stage": "hat-user-impact",
      "classification": "not-applicable",
      "role": "hat-user-impact",
      "reason": "not needed: narrow extension of rigor_floor, rejected options recorded in decision d72ba168"
    },
    {
      "stage": "hat-value",
      "classification": "not-applicable",
      "role": "hat-value",
      "reason": "not needed: narrow extension of rigor_floor, rejected options recorded in decision d72ba168"
    },
    {
      "stage": "lane-1",
      "classification": "not-applicable",
      "role": "lane-1",
      "reason": "not needed: narrow extension of rigor_floor, rejected options recorded in decision d72ba168"
    },
    {
      "stage": "lane-2",
      "classification": "not-applicable",
      "role": "lane-2",
      "reason": "not needed: narrow extension of rigor_floor, rejected options recorded in decision d72ba168"
    },
    {
      "stage": "lane-3",
      "classification": "not-applicable",
      "role": "lane-3",
      "reason": "not needed: narrow extension of rigor_floor, rejected options recorded in decision d72ba168"
    },
    {
      "stage": "plan",
      "classification": "required",
      "role": "plan",
      "reason": "this plan"
    },
    {
      "stage": "read",
      "classification": "not-applicable",
      "role": "read",
      "reason": "not needed: narrow extension of rigor_floor, rejected options recorded in decision d72ba168"
    },
    {
      "stage": "review",
      "classification": "conditional",
      "role": "review",
      "reason": "review is user-invoked, never automatic",
      "condition": "the user invokes an independent review"
    },
    {
      "stage": "supervisor",
      "classification": "not-applicable",
      "role": "supervisor",
      "reason": "not needed: narrow extension of rigor_floor, rejected options recorded in decision d72ba168"
    },
    {
      "stage": "test",
      "classification": "required",
      "role": "test",
      "reason": "a separate tester proves each code cell and checks the docs cell"
    },
    {
      "stage": "writer",
      "classification": "not-applicable",
      "role": "writer",
      "reason": "not needed: narrow extension of rigor_floor, rejected options recorded in decision d72ba168"
    }
  ]
}
```

## Data shape

- `PolicyRow` — a parsed `rigor_floor` row: glob, min_lane, flags,
  owner_first, permanent, since, reason, source (built-in or repo).
- `Incident` — source (`fix-first` | `review-p1` | `revert`), at, paths, ref.
- `Verdict` — enum `Tighten { to_lane }` | `Loosen { to_lane | remove }` |
  `Hold { clean, needed }` | `NotMeasurable`.
- `AddProposal` — glob, min_lane, incidents.
- `Ladder` — rows with verdicts, adds, source status per incident source.
- One pure fn computes `Ladder` from the parsed inputs and `now`; a thin shell
  reads the stores and git.

## Throughput checkpoint

- Blocking first steps: pla-1 (types, pure verdict, report verb).
- Independent workstreams: pla-2 (apply, `verbs/policy.rs` + audit) and
  pla-3 (preamble, `session_preamble/budget.rs`) run in parallel after pla-1.
- Shared mutable state: `.bee/config.json` `rigor_floor` has one writer
  (`bee policy apply`); a real invariant, so it serializes in that verb.
- Smallest safe decomposition: three code cells with three testers, one docs cell.

## Cells — current slice (preview)

| id | title | files | deps | you see | proof |
|---|---|---|---|---|---|
| pla-1 | Add the policy ladder report | policy.rs, mod.rs, router.rs, rigor_floor.rs, registry_payload.json | — | `bee policy report` prints a verdict per policy row | `policy` |
| pla-1t | Test the policy ladder verdicts | policy.rs | pla-1 | — | `policy_ladder_` |
| pla-2 | Apply policy ladder steps to the rigor floor | policy.rs, audit.rs, router.rs, registry_payload.json | pla-1t | `bee policy apply --tighten` raises floors; loosen needs owner words | `policy` |
| pla-2t | Test policy apply | policy.rs | pla-2 | — | `policy_apply_` |
| pla-3 | Show the policy ladder at session start | budget.rs | pla-1t | session start shows `### Policy ladder` when work is open | `preamble` |
| pla-3t | Test the policy ladder preamble block | budget.rs, tests.rs | pla-3 | — | `policy_preamble_` |
| pla-4 | Document the policy ladder | policy-ladder.md, index.md, gates.md, outcome-scorecard.md | pla-2t, pla-3t | the knowledge bundle explains the ladder | `.bee/bin/bee knowledge check` |
| pla-4c | Check the policy ladder concept | policy-ladder.md | pla-4 | — | `.bee/bin/bee knowledge check` |
| pla-5 | Record the active feature on policy audit rows | policy.rs | pla-2 | a policy audit row names the active feature | `policy` |
| pla-5t | Test the feature on policy audit rows | policy.rs | pla-5 | — | `policy_audit_feature_` |

```json
[
  {
    "id": "pla-1",
    "role": "code",
    "deps": [],
    "title": "Add the policy ladder report",
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/policy.rs",
      "packages/bee-rs/crates/bee/src/verbs/mod.rs",
      "packages/bee-rs/crates/bee/src/router.rs",
      "packages/bee-rs/crates/bee/src/verbs/cells/rigor_floor.rs",
      "packages/bee-rs/crates/bee/src/generated/registry_payload.json"
    ],
    "read_first": [
      "docs/history/policy-ladder/CONTEXT.md",
      "docs/history/policy-ladder/plan.md",
      "packages/bee-rs/crates/bee/src/verbs/cells/rigor_floor.rs",
      "packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs",
      "packages/bee-rs/crates/bee/src/verbs/reviews.rs"
    ],
    "action": "Implement CONTEXT.md D1-D5 and D9 in a new module verbs/policy.rs. Data shape (plan.md 'Data shape'): PolicyRow, Incident {source: fix-first|review-p1|revert, at, paths, ref}, Verdict enum Tighten{to_lane}|Loosen{to_lane or remove}|Hold{clean,needed}|NotMeasurable, AddProposal {glob,min_lane,incidents}, Ladder. One pure fn builds Ladder from parsed inputs and now; a thin shell reads: rigor_floor rows (reuse rigor_floor.rs parsing; make repo_row keep permanent/since/reason; built-in and owner_first rows are permanent), cells in .bee/cells and .bee/cells/archive (feature, files, fixes_feature, trace.capped_at), .bee/reviews/*.json findings with severity P1 (flat or nested one level under a findings entry; path = file before the first ':'; time = review created_at), .bee/usage/*.json closed_at, and the version-control log of commits whose subject starts with Revert (changed files, commit time; call the version-control binary the way the crate already does elsewhere; a failure marks that source not recorded). Lane ranks: reuse rigor_lane_rank. Config keys policy_loosen_after (default 10) and policy_window_days (default 30) read from .bee/config.json. Add verb `bee policy report [--json]`: read-only, never refuses on missing data, prints one line per repo row (glob, lane, verdict, clean runs, incidents) then add proposals, then source status (`not recorded` for an absent source). Register the verb the same way `report outcomes` is registered (verbs/mod.rs try_native chain, router.rs usage line, generated/registry_payload.json entry; run `bee dev regen` if the registry needs it and restore .claude/skills per the LEADER build notes before commit). Also export pub(crate) fn ladder(root, now) -> Ladder and a summary for the preamble (counts of tighten, add, loosen). Edit only existing tests the change forces; the tester cell adds new ones. Run the verify and quote the count.",
    "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- policy",
    "must_haves": {
      "why": "The owner wants each project to learn its policy from outcomes; bee had rigor_floor and the scorecard but no link.",
      "out_of_scope": [
        "bee policy apply: pl-2 owns it",
        "the preamble: pl-3 owns it"
      ],
      "truths": [
        "bee policy report prints a verdict for every repo rigor_floor row",
        "an incident outside policy_window_days or before a row since is ignored",
        "a missing source prints not recorded",
        "the command writes nothing"
      ],
      "artifacts": [],
      "key_links": [],
      "prohibitions": [
        "No code comments"
      ],
      "open_choices": []
    },
    "feature": "policy-ladder",
    "lane": "standard",
    "decisions": [
      "d72ba168-8a4b-4598-9a52-ae5ba30463f7"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "status": "open"
  },
  {
    "id": "pla-1t",
    "role": "test",
    "deps": [
      "pla-1"
    ],
    "title": "Test the policy ladder verdicts",
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/policy.rs"
    ],
    "read_first": [
      "docs/history/policy-ladder/CONTEXT.md",
      "docs/history/policy-ladder/plan.md"
    ],
    "action": "Pin CONTEXT.md D1-D5 and D9 with tests whose names start with policy_ladder_, in the test module of verbs/policy.rs. Judge existing coverage first. Cover: tighten on a fix-first incident on a matching path at/after since; incident before since ignored; incident outside the window ignored; loosen at policy_loosen_after clean closed features with no incident; hold below the threshold; not-measurable with no closed feature; permanent row and owner_first row never loosen; built-in rows never get a lowering verdict; P1 review nested and flat both read, P2 ignored; a Revert commit in a temp repository gives an incident; add proposal glob is parent dir /** and a root file is its own glob, lane one rank above the hit feature lane, at least small; missing reviews dir prints not recorded; report --json writes nothing (store bytes unchanged). Run the filter and quote its count.",
    "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- policy_ladder_",
    "must_haves": {
      "why": "A code cell never certifies itself.",
      "out_of_scope": [
        "production code"
      ],
      "truths": [
        "every case in the action has a policy_ladder_ test",
        "the filter matches at least twelve tests and all pass"
      ],
      "artifacts": [],
      "key_links": [],
      "prohibitions": [
        "No code comments",
        "No edit outside test modules"
      ],
      "open_choices": []
    },
    "feature": "policy-ladder",
    "lane": "standard",
    "decisions": [
      "d72ba168-8a4b-4598-9a52-ae5ba30463f7"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "tester_rule": true,
    "status": "open"
  },
  {
    "id": "pla-2",
    "role": "code",
    "deps": [
      "pla-1t"
    ],
    "title": "Apply policy ladder steps to the rigor floor",
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/policy.rs",
      "packages/bee-rs/crates/bee/src/audit.rs",
      "packages/bee-rs/crates/bee/src/router.rs",
      "packages/bee-rs/crates/bee/src/generated/registry_payload.json"
    ],
    "read_first": [
      "docs/history/policy-ladder/CONTEXT.md",
      "docs/history/policy-ladder/plan.md",
      "packages/bee-rs/crates/bee/src/verbs/policy.rs",
      "packages/bee-rs/crates/bee/src/verbs/config.rs",
      "packages/bee-rs/crates/bee/src/audit.rs"
    ],
    "action": "Implement CONTEXT.md D6 and D7. Add `bee policy apply --tighten [--json]`: write every tighten and add proposal from ladder() into the tracked .bee/config.json rigor_floor array (one rank up, capped at high-risk; add rows appended), set since to now and reason to the incident refs, keep every other row and key, write atomically (fsutil::write_json_atomic or the config.rs write path), append one audit row of a new kind `policy` per change (add `policy` to audit.rs KINDS). Running it twice in a row changes nothing the second time. Add `bee policy apply --loosen <glob> --owner-said \"<words>\"`: refuse without a non-blank --owner-said, refuse a permanent, owner_first or built-in row, refuse unless the row verdict is loosen, never honor gate_bypass; on success lower one rank (at tiny remove the row), set since=now, log a decision through the same store `bee decisions log` writes, with the owner words in the text, and an audit row. Each refusal names the reason and a FIX line, and writes nothing. --tighten with --loosen refuses. Register flags as pl-1 registered report. Edit only existing tests the change forces. Run the verify and quote the count.",
    "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- policy",
    "must_haves": {
      "why": "Raising rigor is safe for the agent; lowering it is the owner's gesture (66c4c251).",
      "out_of_scope": [
        "the preamble: pl-3 owns it"
      ],
      "truths": [
        "apply --tighten is idempotent",
        "apply --loosen without --owner-said refuses and writes nothing",
        "a permanent row never loosens"
      ],
      "artifacts": [],
      "key_links": [],
      "prohibitions": [
        "No code comments"
      ],
      "open_choices": []
    },
    "feature": "policy-ladder",
    "lane": "standard",
    "decisions": [
      "d72ba168-8a4b-4598-9a52-ae5ba30463f7"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "status": "open"
  },
  {
    "id": "pla-2t",
    "role": "test",
    "deps": [
      "pla-2"
    ],
    "title": "Test policy apply",
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/policy.rs"
    ],
    "read_first": [
      "docs/history/policy-ladder/CONTEXT.md",
      "docs/history/policy-ladder/plan.md"
    ],
    "action": "Pin CONTEXT.md D6 and D7 with tests whose names start with policy_apply_. Cover: tighten raises one rank and sets since/reason; add appends a row; a second run is a no-op (config bytes equal); other config keys survive; an audit row of kind policy is written; loosen refuses without --owner-said, with blank words, on permanent, owner_first, built-in, and on a hold verdict, each writing nothing; loosen at tiny removes the row; loosen logs a decision carrying the owner words; --tighten with --loosen refuses; gate_bypass total does not skip the owner-said check. Run the filter and quote its count.",
    "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- policy_apply_",
    "must_haves": {
      "why": "A code cell never certifies itself.",
      "out_of_scope": [
        "production code"
      ],
      "truths": [
        "every case has a policy_apply_ test",
        "the filter matches at least ten tests and all pass"
      ],
      "artifacts": [],
      "key_links": [],
      "prohibitions": [
        "No code comments",
        "No edit outside test modules"
      ],
      "open_choices": []
    },
    "feature": "policy-ladder",
    "lane": "standard",
    "decisions": [
      "d72ba168-8a4b-4598-9a52-ae5ba30463f7"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "tester_rule": true,
    "status": "open"
  },
  {
    "id": "pla-3",
    "role": "code",
    "deps": [
      "pla-1t"
    ],
    "title": "Show the policy ladder at session start",
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs"
    ],
    "read_first": [
      "docs/history/policy-ladder/CONTEXT.md",
      "docs/history/policy-ladder/plan.md",
      "packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs",
      "packages/bee-rs/crates/bee/src/verbs/policy.rs"
    ],
    "action": "Implement CONTEXT.md D8 in hooks/session_preamble/budget.rs, next to the Fix-at debt block (budget.rs:879-884, and its budget table entry at :528). When the ladder summary from verbs::policy has any tighten, add or loosen proposal, push a blank line, `### Policy ladder: <t> tighten, <a> add, <l> ready to loosen`, and one line `- next: bee policy report, then bee policy apply --tighten; a loosen step needs the owner's words`. Print nothing when all counts are zero or the read fails. Register the block in the budget table like Fix-at debt so the trimmer handles it. Keep the preamble fast: at most one version-control log call. Edit only existing tests the change forces. Run the verify and quote the count.",
    "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- preamble",
    "must_haves": {
      "why": "The owner did not feel the learning layer; the session start is where every leader sees it.",
      "out_of_scope": [
        "policy.rs logic beyond a summary accessor"
      ],
      "truths": [
        "the block shows when a proposal is open",
        "nothing shows when the ladder is empty"
      ],
      "artifacts": [],
      "key_links": [],
      "prohibitions": [
        "No code comments"
      ],
      "open_choices": []
    },
    "feature": "policy-ladder",
    "lane": "standard",
    "decisions": [
      "d72ba168-8a4b-4598-9a52-ae5ba30463f7"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "status": "open"
  },
  {
    "id": "pla-3t",
    "role": "test",
    "deps": [
      "pla-3"
    ],
    "title": "Test the policy ladder preamble block",
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs",
      "packages/bee-rs/crates/bee/src/hooks/session_preamble/tests.rs"
    ],
    "read_first": [
      "docs/history/policy-ladder/CONTEXT.md",
      "docs/history/policy-ladder/plan.md"
    ],
    "action": "Pin CONTEXT.md D8 with tests whose names start with policy_preamble_: block present with counts when a fix-first incident exists in the window; absent when no incident; absent when the stores are missing or malformed; the budget trimmer knows the block. Run the filter and quote its count.",
    "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- policy_preamble_",
    "must_haves": {
      "why": "A code cell never certifies itself.",
      "out_of_scope": [
        "production code"
      ],
      "truths": [
        "the filter matches at least four tests and all pass"
      ],
      "artifacts": [],
      "key_links": [],
      "prohibitions": [
        "No code comments",
        "No edit outside test modules"
      ],
      "open_choices": []
    },
    "feature": "policy-ladder",
    "lane": "standard",
    "decisions": [
      "d72ba168-8a4b-4598-9a52-ae5ba30463f7"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "tester_rule": true,
    "status": "open"
  },
  {
    "id": "pla-4",
    "role": "docs",
    "deps": [
      "pla-2t",
      "pla-3t"
    ],
    "title": "Document the policy ladder",
    "files": [
      "docs/knowledge/areas/workflow-state/policy-ladder.md",
      "docs/knowledge/index.md",
      "docs/knowledge/areas/workflow-state/gates.md",
      "docs/knowledge/areas/workflow-state/outcome-scorecard.md"
    ],
    "read_first": [
      "docs/history/policy-ladder/CONTEXT.md",
      "docs/history/policy-ladder/plan.md",
      "docs/knowledge/areas/workflow-state/outcome-scorecard.md",
      "docs/knowledge/areas/workflow-state/gates.md"
    ],
    "action": "Write the knowledge concept docs/knowledge/areas/workflow-state/policy-ladder.md in the format of outcome-scorecard.md (front matter with decision d72ba168 and anchors verbs/policy.rs, verbs/cells/rigor_floor.rs, hooks/session_preamble/budget.rs). Body in ASD-STE100: purpose (the outer loop of the claude.dev post), the row fields, incident sources, clean runs, the verdict table, apply --tighten vs --loosen and why only the owner loosens, the preamble block, config keys, and a caller tutorial with real commands and sample output taken from running the built binary. Add it to docs/knowledge/index.md; add a one-line pointer in gates.md where the rigor floor is described and in outcome-scorecard.md. Proof: bee knowledge check.",
    "verify": ".bee/bin/bee knowledge check",
    "must_haves": {
      "why": "Sync docs/knowledge in the same change when behavior moves.",
      "out_of_scope": [
        "code"
      ],
      "truths": [
        "the concept names every D1-D9 rule",
        "the tutorial output came from a real run"
      ],
      "artifacts": [],
      "key_links": [],
      "prohibitions": [
        "No code comments"
      ],
      "open_choices": []
    },
    "feature": "policy-ladder",
    "lane": "standard",
    "decisions": [
      "d72ba168-8a4b-4598-9a52-ae5ba30463f7"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "status": "open"
  },
  {
    "id": "pla-4c",
    "role": "test",
    "deps": [
      "pla-4"
    ],
    "title": "Check the policy ladder concept",
    "files": [
      "docs/knowledge/areas/workflow-state/policy-ladder.md"
    ],
    "read_first": [
      "docs/history/policy-ladder/CONTEXT.md",
      "docs/history/policy-ladder/plan.md"
    ],
    "action": "Check docs/knowledge/areas/workflow-state/policy-ladder.md against the code in verbs/policy.rs and hooks/session_preamble/budget.rs: every D1-D9 rule is stated and true, every command in the tutorial runs with the built binary and prints what the page shows, every anchor exists. Fix only wrong statements in the page. Run bee knowledge check and quote it.",
    "verify": ".bee/bin/bee knowledge check",
    "must_haves": {
      "why": "A docs cell is checked by a reader who did not write it.",
      "out_of_scope": [
        "code"
      ],
      "truths": [
        "each tutorial command was run",
        "bee knowledge check is green for the page"
      ],
      "artifacts": [],
      "key_links": [],
      "prohibitions": [
        "No code comments",
        "No edit to code"
      ],
      "open_choices": []
    },
    "feature": "policy-ladder",
    "lane": "standard",
    "decisions": [
      "d72ba168-8a4b-4598-9a52-ae5ba30463f7"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "tester_rule": true,
    "status": "open"
  },
  {
    "id": "pla-5",
    "role": "code",
    "deps": [
      "pla-2"
    ],
    "feature": "policy-ladder",
    "lane": "standard",
    "title": "Record the active feature on policy audit rows",
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/policy.rs"
    ],
    "read_first": [
      "docs/history/policy-ladder/CONTEXT.md",
      "packages/bee-rs/crates/bee/src/verbs/policy.rs",
      "packages/bee-rs/crates/bee/src/audit.rs"
    ],
    "action": "audit_change in verbs/policy.rs passes the literal feature \"policy-ladder\" to crate::audit::append, so every repo that runs bee policy apply records this feature name. Pass the active feature from .bee/state.json instead (read it the way an existing verb already does, for example the state reader used by audit log or intent_group.rs active_feature; reuse, never copy a second parser). When no feature is active, pass the literal \"policy\". Change nothing else. Edit only existing tests the change forces; the tester cell adds new ones.",
    "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- policy",
    "decisions": [
      "d72ba168-8a4b-4598-9a52-ae5ba30463f7"
    ],
    "must_haves": {
      "why": "The policy audit trail must name the work that caused the change in the repo that runs it, not the feature that built the verb.",
      "truths": [
        "a policy apply audit row carries the active feature from state",
        "with no active feature the row carries policy",
        "no audit row in any repo carries the literal policy-ladder unless that is the active feature"
      ],
      "out_of_scope": [
        "any other change to policy apply"
      ],
      "prohibitions": [
        "No code comments"
      ],
      "artifacts": [],
      "key_links": [],
      "open_choices": []
    },
    "affects_skills": [],
    "affects_specs": [],
    "status": "open"
  },
  {
    "id": "pla-5t",
    "role": "test",
    "deps": [
      "pla-5"
    ],
    "feature": "policy-ladder",
    "lane": "standard",
    "title": "Test the feature on policy audit rows",
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/policy.rs"
    ],
    "read_first": [
      "docs/history/policy-ladder/CONTEXT.md",
      "packages/bee-rs/crates/bee/src/verbs/policy.rs"
    ],
    "action": "Add tests in the policy.rs test module, named policy_audit_feature_*: in a temporary store with .bee/onboarding.json and a .bee/state.json naming an active feature, run policy apply --tighten so it changes a row and assert the new audit row's feature equals that active feature; with no active feature assert it equals policy. Prove a test goes red when the literal policy-ladder comes back, then restore. Edit only the test module. Run only the verify, never the full suite.",
    "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- policy_audit_feature_",
    "decisions": [
      "d72ba168-8a4b-4598-9a52-ae5ba30463f7"
    ],
    "must_haves": {
      "why": "Pin the audit row feature so the hardcoded name cannot come back.",
      "truths": [
        "a test fails if the audit row feature is hardcoded"
      ],
      "out_of_scope": [
        "production code changes"
      ],
      "prohibitions": [
        "No code comments"
      ],
      "artifacts": [],
      "key_links": [],
      "open_choices": []
    },
    "affects_skills": [],
    "affects_specs": [],
    "status": "open",
    "tester_rule": true
  }
]
```

## Test matrix

- Happy: a fix-first incident on a ruled path gives `tighten`; apply raises one rank. Pass when the row lane moves up one rank.
- Edge: an incident before `since` or outside the window changes no verdict. Pass when the verdict is `hold` or `not-measurable`.
- Error: loosen without owner words refuses. Pass when the refusal names `--owner-said` and the config bytes are unchanged.

## Open Questions

(none)

## Proof at close

`bee test` in the worktree, then a live run of `bee policy report` and
`bee policy apply --tighten` in a throwaway sandbox repo (verify-app) with a
fix-first cell, a P1 review and a Revert commit.
