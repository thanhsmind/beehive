---
artifact_contract: bee-plan/v2
mode: standard
---

# Plan: Keep edited skills

## Summary

A bee upgrade keeps each skill that the project edited and names it. Skills with no edit still upgrade. A second upgrade changes nothing.

Mode: `standard` — 2 risk flags: public-contracts, changes behavior an existing test asserts.
Why this is the least workflow that protects the work: one check that already exists now covers every root, one cell for links, one independent tester, one knowledge cell.

Playbook: `skills/bee-planning/playbooks/bugfix/bug-fix.md` (class index `skills/bee-planning/playbooks/bugfix.md`).

## Requirements (from CONTEXT.md)

- D1: an edited copy stays and is named, with or without a marker.
- D2: the proof sources for an unchanged skill.
- D3: the marker files match what bee owns on disk.
- D4: an edited hub link stays and is named.
- D5: the owner takes the bee version with a delete and a new run; text output names kept skills.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The proof runs only for a root with no marker | read | packages/bee-rs/crates/bee/src/onboard/unmarked.rs:20 | `for target in targets.iter_mut().filter(\|t\| t.unmarked.is_some()) {` |
| 2 | A root with a kept skill gets no version marker today | read | packages/bee-rs/crates/bee/src/onboard/apply.rs:201 | `if t.kept.is_empty() {` |
| 3 | The sidecar rows come only from the engine skill root, so design skills have none | read | packages/bee-rs/crates/bee/src/onboard/apply.rs:195 | `let entries = source_skill_digest_entries(&skill_sync.source_root, runtime);` |
| 4 | The alias marker line alone is proof today | read | packages/bee-rs/crates/bee/src/onboard/unmarked.rs:68 | `if carries_alias_marker(&read_text_if_exists(&dir.join("SKILL.md")), skill) {` |
| 5 | An alias plan item is dropped for a kept skill | read | packages/bee-rs/crates/bee/src/onboard/plan.rs:1771 | `plan.retain(\|i\| !rewrites_kept_skill(i, &kept));` |
| 6 | The released binary loses an edit with the marker present | ran | `bash .bee/tmp/kes-repro.sh` | `{"status":"applied","recheck":"up_to_date","skipped":[]}` |

## Discovery

The leader reproduced the defect on the released binary; CONTEXT.md holds the numbers. The installer clones with `--depth 1`, so an engine often has no tag; the sidecar is then the only proof.

## Approach

Run the present proof for every root, and make the sidecar complete, so that the proof is right on the next upgrade too.

Rejected: a force flag for all skills (one word loses every edit); a new kept key (waggledance reads `skills.skipped`).

Waves: serial, because the two code cells write the same files. The writer and then the tester follow.

## Role assignments

```json
{
 "schema_version": "1.0",
 "runtime": "claude",
 "roster_sha256": "d4e696dbde7989d6388dacce3fd7057cb3a6935b46024b79698596a46f6f41d3",
 "stages": [
  {
   "stage": "implementation",
   "classification": "required",
   "role": "code",
   "reason": "kes-1 and kes-2 fix the defect."
  },
  {
   "stage": "test-and-live-proof",
   "classification": "required",
   "role": "test",
   "reason": "kes-3 verifies the contracts independently."
  },
  {
   "stage": "writing",
   "classification": "required",
   "role": "writer",
   "reason": "kes-4 consolidates the knowledge."
  },
  {
   "stage": "deployment",
   "classification": "not-applicable",
   "role": "deploy",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "planning",
   "classification": "not-applicable",
   "role": "plan",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "documentation-and-capture",
   "classification": "not-applicable",
   "role": "docs",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "read-only-gather",
   "classification": "not-applicable",
   "role": "read",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "fact-extraction",
   "classification": "not-applicable",
   "role": "extraction",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "generation-fallback",
   "classification": "not-applicable",
   "role": "generation",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "independent-review",
   "classification": "not-applicable",
   "role": "review",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "generic-advisor",
   "classification": "not-applicable",
   "role": "advisor",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "supervision",
   "classification": "not-applicable",
   "role": "supervisor",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "blind-lane-1",
   "classification": "not-applicable",
   "role": "lane-1",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "blind-lane-2",
   "classification": "not-applicable",
   "role": "lane-2",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "blind-lane-3",
   "classification": "not-applicable",
   "role": "lane-3",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "design-ui",
   "classification": "not-applicable",
   "role": "design",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "hat-facts-gaps",
   "classification": "not-applicable",
   "role": "hat-facts-gaps",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "hat-risks",
   "classification": "not-applicable",
   "role": "hat-risks",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "hat-value",
   "classification": "not-applicable",
   "role": "hat-value",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "hat-alternatives",
   "classification": "not-applicable",
   "role": "hat-alternatives",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "hat-user-impact",
   "classification": "not-applicable",
   "role": "hat-user-impact",
   "reason": "The leader did this inline, or this work does not need it."
  }
 ]
}
```

## Risk map

- An unedited skill is kept and no longer upgrades — MEDIUM — the one fact: the sidecar holds the digest of what bee wrote — Lands in: kes-1 — proof: two releases in a row with a tagless engine.
- An edit is still lost on a different path — MEDIUM — the one fact: each write or removal under a skill root passes the proof — Lands in: kes-1, kes-2 — proof: the tester looks at each caller.

## Shape

One slice. SMALLER PATH: only the filter change leaves false keeps for design skills and lost link edits. PASS.

Plan check (inline; no hat wave, decision ec18b666): each decision lands in a cell, deps are a chain, no open blocker.

## Cells — current slice (preview)

| id | title | files | deps | you see | proof |
|---|---|---|---|---|---|
| kes-1 | Keep an edited skill copy in every upgrade and name it | unmarked.rs, skills.rs, plan.rs, apply.rs, render.rs, mod.rs, tests.rs | — | With the marker present, an edited skill is byte-identical after an apply and is named in skills.skipped of the plan and of the apply | `cargo test … onboard` |
| kes-2 | Keep an edited hub link and print each kept skill | unmarked.rs, skills.rs, plan.rs, apply.rs, render.rs, mod.rs, tests.rs, skillstation_group.rs, install.sh, install.ps1 | kes-1 | An edited hub link is byte-identical after an apply and is named in the plan and in the apply | `cargo test … onboard` |
| kes-3 | Verify the kept-skill contracts independently | tests.rs | kes-1, kes-2, kes-4 | Each of D1 to D5 has at least one test that fails when the contract breaks | `cargo test … onboard` |
| kes-4 | Consolidate the kept-skill knowledge and write the delivery | skillstation-hub-skills-and-aliases.md, release-identity-and-version-parity.md, index.md, delivery.md | kes-1, kes-2 | The onboarding concepts state D1 to D5 and cite them | `bee knowledge check` |

```json
[
 {
  "id": "kes-1",
  "feature": "keep-edited-skills",
  "title": "Keep an edited skill copy in every upgrade and name it",
  "lane": "standard",
  "role": "code",
  "deps": [],
  "decisions": [
   "65cb694b-c385-4ccc-8d08-2c6ee357332a",
   "c39d1647-95e6-4384-b509-d04092805567",
   "e5b58b05-a823-4702-b904-dd78bf430fe1"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/onboard/unmarked.rs",
   "packages/bee-rs/crates/bee/src/onboard/skills.rs",
   "packages/bee-rs/crates/bee/src/onboard/plan.rs",
   "packages/bee-rs/crates/bee/src/onboard/apply.rs",
   "packages/bee-rs/crates/bee/src/onboard/render.rs",
   "packages/bee-rs/crates/bee/src/onboard/mod.rs",
   "packages/bee-rs/crates/bee/src/onboard/tests.rs"
  ],
  "read_first": [
   "docs/history/keep-edited-skills/CONTEXT.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Implement contracts D1, D2 and D3 of CONTEXT.md for skill copies. Cause: packages/bee-rs/crates/bee/src/onboard/unmarked.rs fn protect filters targets with t.unmarked.is_some(), so a root with a version marker has no proof step. D1: run the proof for each target that has sync_skill or remove_skill items on an existing folder, marker or not, also for the targets of fn compute_design_sync in skills.rs. Keep the kept row keys skill, target, reason and their place in skills.skipped of plan and apply. Keep the words `differs from bee <version>`, `it stays untouched` and `delete the folder and run the upgrade again to take the bee copy` in the reason; keep `while the version marker is missing` only for a root with no marker. A bee-* folder that the project made itself is kept too. D2: the version for the tag proof is the version that the root marker records; for a root with no marker it is the recorded host version as today. Read each tag at most one time in a run, and only when a differing skill has no sidecar match. Add the mixed proof for a half-finished sync: each installed file equals the tag file or the new source file (both rendered for the runtime), and each path that both have is present. Treat a CRLF copy of a proven file as equal. With a marker and no proof source, keep and name each differing skill and do not block; with no marker and no proof source, keep the present blocked_downgrade refusal. D3: apply.rs fn wanted_skill_stamps writes .bee-skills-version.json also for a root with a kept skill. The sidecar has rows for the source skills and for the picked design skills (rendered for the runtime), no row for a kept skill or a skill with a blocked_* item, and the proven installed digest for a skill whose sync item plan.rs withholds (keep_hub_layout and fn rewrites_hub_layout). A design-only sync updates only the design rows of an existing sidecar and does not touch the version marker. A plan after an apply is empty, and a failed root still gets no stamp. Tests with the marker present: an edited skill in one root is byte-identical after the apply and is named in the plan and in the apply, while the same skill in the other roots and the other skills upgrade; over two releases in a row; with only the sidecar, with only the tag, with neither; an added file and a deleted file count as an edit; an edited skill that the new release removed stays; a project-made bee-* folder stays; an unedited design skill upgrades with no tag after one apply of the new code; the second apply has an empty applied list; deleting the folder and a new apply gives the bee version and no kept row; a half-finished sync finishes; the switch from copy to link (--skillstation, and a project already in hub mode) keeps and names an edited copy, writes no link over it, and turns an unedited copy into a link. Write the regression tests first and run them to see them fail for the reported reason; keep that red output for the cap report (proof result green:red-first). Then fix. Follow the test style of onboard/tests.rs (Fixture, run_with_root, set_test_hub, mod unmarked_marker). Write no code comments. Do not edit docs. An existing test that asserts the old behavior changes only where the contract requires it; name each one in the report.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- onboard",
  "must_haves": {
   "why": "A normal upgrade destroyed the edits of a project and did not say so.",
   "out_of_scope": [
    "Hub link text proof (kes-2)",
    "The legacy global skill home"
   ],
   "truths": [
    "With the marker present, an edited skill is byte-identical after an apply and is named in skills.skipped of the plan and of the apply",
    "An unedited skill upgrades in the same run",
    "A second apply changes nothing",
    "A deleted kept folder comes back as the bee version on the next apply",
    "The switch to hub links keeps an edited copy and names it"
   ],
   "prohibitions": [
    "No code comments",
    "No edit outside the listed files"
   ]
  },
  "behavior_change": true
 },
 {
  "id": "kes-2",
  "feature": "keep-edited-skills",
  "title": "Keep an edited hub link and print each kept skill",
  "lane": "standard",
  "role": "code",
  "deps": [
   "kes-1"
  ],
  "decisions": [
   "8d5da2fa-bc39-4522-a6f4-560c12f3be43",
   "ec436070-5eab-4923-b4e7-26ec18fdb489"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/onboard/unmarked.rs",
   "packages/bee-rs/crates/bee/src/onboard/skills.rs",
   "packages/bee-rs/crates/bee/src/onboard/plan.rs",
   "packages/bee-rs/crates/bee/src/onboard/apply.rs",
   "packages/bee-rs/crates/bee/src/onboard/render.rs",
   "packages/bee-rs/crates/bee/src/onboard/mod.rs",
   "packages/bee-rs/crates/bee/src/onboard/tests.rs",
   "packages/bee-rs/crates/bee/src/verbs/skillstation_group.rs",
   "scripts/install.sh",
   "scripts/install.ps1"
  ],
  "read_first": [
   "docs/history/keep-edited-skills/CONTEXT.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Implement contracts D4 and D5 of CONTEXT.md. Today carries_alias_marker alone counts as proof in packages/bee-rs/crates/bee/src/onboard/unmarked.rs fn proven, in plan.rs fn hub_alias_items and fn skillstation_items, in the skillstation_alias arm of apply.rs fn apply_plan, and in packages/bee-rs/crates/bee/src/verbs/skillstation_group.rs fn write_alias, so an edited link is overwritten. D4: add one function that answers whether a link folder is unchanged and use it at each of those places. The folder holds only SKILL.md. When the repo-claude sidecar has a row {name, sha256} for it in a new optional `links` array, the SKILL.md bytes must match that row. With no row, the text must equal a known bee alias text rendered from its own frontmatter description and disable flag; the known texts are the present one of render_alias and the older ones that git history shows (git log -p -G\"skill_get\" on packages/bee-rs/crates/bee/src/verbs/skillstation_group.rs, commits efc1408fe, 1e1f47cc6, 8073461ca), and when the tag of the installed version has the skill, the description must equal the tag description or the present engine description. The CRLF rule of D2 holds here too. An edited link that differs from the wanted text stays, with one {skill, target, reason} row that names the folder and the delete step; use target repo-claude for a skill of the bee engine and keep skillstation-alias for the related hub skills. This holds for a hub text change, for the switch (--skillstation) and for the switch back from link to copy. A folder with no alias marker keeps its present row. The sidecar of repo-claude records the links that bee owns on disk after the apply; a proven link that is not rewritten keeps a row; an edited link has none. write_alias without --force refuses an edited link with a FIX line that names --force, and a written link refreshes its links row when a sidecar exists. D5: fn emit in mod.rs prints, in plan and apply text output, one line `  kept  <target>/<skill> - <reason>` for each kept row (rows for a skill that differs, not other skipped rows). scripts/install.sh prints those lines after a successful apply and in its preview; scripts/install.ps1 already prints the text dry run, and prints the kept lines after its apply. Tests: an unedited link with an old description is rewritten, with a row, without a row, and with an older known text; an edited link body, an edited description with a row or a tag, and a link folder with one more file each stay byte-identical and are named, in plan and apply; the same for the switch and for the switch back; the second apply is empty; the text output has the kept line; bee skillstation alias refuses an edited link, and --force replaces it and the next onboard plan is empty. Write the regression tests first and run them to see them fail for the reported reason; keep that red output for the cap report (proof result green:red-first). Then fix. Follow the test style of onboard/tests.rs (Fixture, run_with_root, set_test_hub, mod unmarked_marker). Write no code comments. Do not edit docs. An existing test that asserts the old behavior changes only where the contract requires it; name each one in the report.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- onboard skillstation",
  "must_haves": {
   "why": "A link to the hub is also a file that a project can edit.",
   "out_of_scope": [
    "The hub content itself",
    "The legacy global skill home"
   ],
   "truths": [
    "An edited hub link is byte-identical after an apply and is named in the plan and in the apply",
    "An unedited hub link still gets the new text",
    "The switch in each direction keeps an edited link and names it",
    "The text output prints one kept line for each kept skill",
    "bee skillstation alias replaces an edited link only with --force"
   ],
   "prohibitions": [
    "No code comments",
    "No edit outside the listed files"
   ]
  },
  "behavior_change": true,
  "regen_obligation_ack": "wave-barrier"
 },
 {
  "id": "kes-3",
  "feature": "keep-edited-skills",
  "title": "Verify the kept-skill contracts independently",
  "lane": "standard",
  "role": "test",
  "deps": [
   "kes-1",
   "kes-2",
   "kes-4"
  ],
  "decisions": [
   "65cb694b-c385-4ccc-8d08-2c6ee357332a",
   "c39d1647-95e6-4384-b509-d04092805567",
   "e5b58b05-a823-4702-b904-dd78bf430fe1",
   "8d5da2fa-bc39-4522-a6f4-560c12f3be43",
   "ec436070-5eab-4923-b4e7-26ec18fdb489"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/onboard/tests.rs"
  ],
  "read_first": [
   "docs/history/keep-edited-skills/CONTEXT.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "You did not write the code. Read the contracts in CONTEXT.md and the diffs of kes-1 and kes-2. Judge the coverage of their tests, then add only the missing cases in packages/bee-rs/crates/bee/src/onboard/tests.rs. Look at least for: a way to still lose an edit (each caller that writes or removes under a skill root); a false keep of an unedited skill, over three releases in a row with a tagless engine; a failed write and then a new run; an unreadable hub at one upgrade and a readable hub at the next; a design-only sync and then a full upgrade; a kept bee-hive; a target with symlinks; the sidecar after a kept skill. Break each contract in the code one time, see a test go red, and restore the code. Run the declared verify, and cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings. Check that the concepts changed by kes-4 match the code. Fix nothing outside the test file. Report a contract gap as [BLOCKED] with the failing test. Write no code comments.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- onboard",
  "must_haves": {
   "why": "A code cell never certifies itself.",
   "out_of_scope": [
    "Changing product code"
   ],
   "truths": [
    "Each of D1 to D5 has at least one test that fails when the contract breaks",
    "The onboard tests and clippy are green"
   ],
   "prohibitions": [
    "No code comments",
    "No edit outside the listed files"
   ]
  },
  "behavior_change": false
 },
 {
  "id": "kes-4",
  "feature": "keep-edited-skills",
  "title": "Consolidate the kept-skill knowledge and write the delivery",
  "lane": "standard",
  "role": "writer",
  "deps": [
   "kes-1",
   "kes-2"
  ],
  "decisions": [
   "65cb694b-c385-4ccc-8d08-2c6ee357332a",
   "c39d1647-95e6-4384-b509-d04092805567",
   "e5b58b05-a823-4702-b904-dd78bf430fe1",
   "8d5da2fa-bc39-4522-a6f4-560c12f3be43",
   "ec436070-5eab-4923-b4e7-26ec18fdb489"
  ],
  "files": [
   "docs/knowledge/areas/onboarding/skillstation-hub-skills-and-aliases.md",
   "docs/knowledge/areas/onboarding/release-identity-and-version-parity.md",
   "docs/knowledge/index.md",
   "docs/history/keep-edited-skills/delivery.md"
  ],
  "read_first": [
   "docs/history/keep-edited-skills/CONTEXT.md"
  ],
  "affects_skills": [],
  "affects_specs": [
   "docs/knowledge/areas/onboarding/skillstation-hub-skills-and-aliases.md",
   "docs/knowledge/areas/onboarding/release-identity-and-version-parity.md"
  ],
  "action": "Run .bee/bin/bee knowledge consolidate --feature keep-edited-skills. In release-identity-and-version-parity.md state D1, D2, D3 and D5, and correct R31, R33 and each older sentence that they change. In skillstation-hub-skills-and-aliases.md state D4 and correct the sentence that lets the alias marker line alone prove ownership. State how an owner takes the bee version of a kept skill. Cite each one as `keep-edited-skills D<n>` on one line. Anchor to the code, do not restate it. Write docs/history/keep-edited-skills/delivery.md: one line for each changed concept and why. Write in Simplified Technical English. Run .bee/bin/bee knowledge check green.",
  "verify": ".bee/bin/bee knowledge check",
  "must_haves": {
   "why": "The knowledge layer must match the new behavior.",
   "out_of_scope": [
    "Code"
   ],
   "truths": [
    "The onboarding concepts state D1 to D5 and cite them",
    "delivery.md lists each changed concept"
   ],
   "prohibitions": [
    "No code comments",
    "No edit outside the listed files"
   ]
  },
  "behavior_change": false
 }
]
```

## Test matrix

- Happy: marker present, no edit. Pass when each changed skill upgrades and no row is kept.
- Edge: marker present, one edited copy. Pass when the copy is byte-identical and the plan and the apply name it.
- Edge: an edited link, and the switch in each direction. Pass when the folder is byte-identical and named.
- Edge: a second apply. Pass when the applied list is empty.
- Error: a half-finished sync. Pass when the next run finishes it.
- Main and head: the same script on 2.136.1 and on the fix. Pass when 2.136.1 loses both edits and the fix keeps both.

## Open Questions

(none)

## Out of scope

- An edit in the waggledance repo or in any other project.
- The legacy skill home of the user.
- A release.
