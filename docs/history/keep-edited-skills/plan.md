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
- D6: a shared skill folder is managed one time.
- D7: an installer clone fetches the installed release tag.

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

Slice 1 (kes-1 to kes-4, and the tests of kes-3) is done. Its tester found two false keeps: a shared skill folder, and design skills with a tagless engine. Slice 2 fixes both, and a release-gate test that fails by chance.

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
   "reason": "kes-1, kes-2 and kes-5 fix the defect."
  },
  {
   "stage": "test-and-live-proof",
   "classification": "required",
   "role": "test",
   "reason": "kes-3 and kes-7 verify the contracts independently; kes-6 repairs a test."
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
| kes-5 | Manage a shared skill folder one time and fetch the installed release tag | unmarked.rs, skills.rs, plan.rs, apply.rs, mod.rs, tests.rs, install.sh, install.ps1, installer_contracts.rs, installer_invocations.rs, skillstation-hub-skills-and-aliases.md, release-identity-and-version-parity.md, delivery.md | kes-3 | With two skill roots on one real folder, only an edited skill is named and a second apply is empty | `cargo test` |
| kes-6 | Give each release-gate test its own folder | proof_gate.rs | kes-3 | Two parallel release-gate tests never share a folder | `cargo test` |
| kes-7 | Verify the shared folder and the installer tag independently | tests.rs, installer_contracts.rs | kes-5, kes-6 | D6 and D7 each have at least one test that fails when the contract breaks | `cargo test` |

```json
[
 {
  "id": "kes-5",
  "feature": "keep-edited-skills",
  "title": "Manage a shared skill folder one time and fetch the installed release tag",
  "lane": "standard",
  "role": "code",
  "deps": [
   "kes-3"
  ],
  "decisions": [
   "54a92784-1d44-46a5-ad7a-46a7f9d5e3d3",
   "398567e4-abb2-4e1b-b9c7-973c97bc64a0",
   "2502913d-b01f-4e12-950b-bd122f61f8b4"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/onboard/unmarked.rs",
   "packages/bee-rs/crates/bee/src/onboard/skills.rs",
   "packages/bee-rs/crates/bee/src/onboard/plan.rs",
   "packages/bee-rs/crates/bee/src/onboard/apply.rs",
   "packages/bee-rs/crates/bee/src/onboard/mod.rs",
   "packages/bee-rs/crates/bee/src/onboard/tests.rs",
   "scripts/install.sh",
   "scripts/install.ps1",
   "packages/bee-rs/crates/bee/tests/installer_contracts.rs",
   "packages/bee-rs/crates/bee/tests/installer_invocations.rs",
   "docs/knowledge/areas/onboarding/skillstation-hub-skills-and-aliases.md",
   "docs/knowledge/areas/onboarding/release-identity-and-version-parity.md",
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
  "action": "Implement contracts D6 and D7 of CONTEXT.md. D6: today .claude/skills linked to .agents/skills (or the other way, or .opencode/skills) gives two targets on one real folder in packages/bee-rs/crates/bee/src/onboard/skills.rs fn compute_skill_sync and fn compute_design_sync; each writes its own runtime to the shared .bee-render.json, so the other one finds no proof. Resolve each repo root with realpath and keep only the last target of one real folder; the earlier ones plan nothing: no items, stamps, kept rows, hub aliases, principle removals or withheld names (plan.rs fn compute_plan, hub mode and --skillstation included). The links and edited_links rows go in the sidecar of that folder, also when its runtime is not claude, so an edited related hub link there stays kept and named, and a written one stays unedited. First put the exact kept rows in the test a_skill_root_linked_to_another_root_keeps_an_edit_and_upgrades_the_rest in tests.rs and see it fail: only the edited skill, one time, for the surviving target. Add: a second apply is empty; a deleted kept folder comes back with no row; the reverse link; a shared root in hub mode. A root that links outside the project keeps its present refusal. D7: in the clone branch of scripts/install.sh, and the same place in scripts/install.ps1, after the clone read bee_version from .bee/onboarding.json of the target project; when it is x.y.z in digits, fetch only refs/tags/v<version> with depth 1 into the clone; a failure is silent and does not stop the install. Do not use a value that is not x.y.z in a command. Test it in the installer tests with the pattern they already use. Docs, in the same commit: state D6 and D7 in docs/knowledge/areas/onboarding/release-identity-and-version-parity.md and D6 for the links rows in docs/knowledge/areas/onboarding/skillstation-hub-skills-and-aliases.md, each cited as `keep-edited-skills D<n>` on one line. In docs/knowledge/areas/onboarding/skillstation-hub-skills-and-aliases.md correct the rule for a link with no row: when the engine tag has the skill, the description must equal the tag text or the present engine text; and the limit covers the related hub skills also when the engine has a tag. In delivery.md add both changes, and these limits: an unedited design skill stays kept when the tag fetch fails; an unedited alias with a hub description and no row is kept. Write docs in Simplified Technical English. Write the regression tests first, see them fail for the reported reason, and report the red output (green:red-first). Write no code comments.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee --test installer_contracts --test installer_invocations -- onboard skillstation install",
  "must_haves": {
   "why": "An unedited skill must upgrade and must not be named as kept.",
   "out_of_scope": [
    "The legacy global skill home"
   ],
   "truths": [
    "With two skill roots on one real folder, only an edited skill is named and a second apply is empty",
    "An installer clone fetches the release tag that the target project records, and a failed fetch does not stop the install",
    "The onboarding concepts state D6 and D7"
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
  "id": "kes-6",
  "feature": "keep-edited-skills",
  "title": "Give each release-gate test its own folder",
  "lane": "standard",
  "role": "test",
  "deps": [
   "kes-3"
  ],
  "decisions": [
   "2502913d-b01f-4e12-950b-bd122f61f8b4"
  ],
  "files": [
   "packages/bee-rs/crates/bee/tests/proof_gate.rs"
  ],
  "read_first": [
   "docs/history/keep-edited-skills/CONTEXT.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "In packages/bee-rs/crates/bee/tests/proof_gate.rs fn run_release_test_gate names its folder from the process id and the clock, so two parallel tests can share one folder (seen: doubled trace lines and a getcwd error). Use a unique folder: tempfile::tempdir when the crate tests already use tempfile, else a static atomic counter in the name. Change nothing else. Run the target 20 times in a loop and report the count.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test proof_gate",
  "must_haves": {
   "why": "The release runs this suite and must not fail by chance.",
   "out_of_scope": [
    "scripts/release.sh"
   ],
   "truths": [
    "Two parallel release-gate tests never share a folder"
   ],
   "prohibitions": [
    "No code comments",
    "No edit outside the listed files"
   ]
  },
  "behavior_change": false
 },
 {
  "id": "kes-7",
  "feature": "keep-edited-skills",
  "title": "Verify the shared folder and the installer tag independently",
  "lane": "standard",
  "role": "test",
  "deps": [
   "kes-5",
   "kes-6"
  ],
  "decisions": [
   "54a92784-1d44-46a5-ad7a-46a7f9d5e3d3",
   "398567e4-abb2-4e1b-b9c7-973c97bc64a0",
   "2502913d-b01f-4e12-950b-bd122f61f8b4"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/onboard/tests.rs",
   "packages/bee-rs/crates/bee/tests/installer_contracts.rs"
  ],
  "read_first": [
   "docs/history/keep-edited-skills/CONTEXT.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "You did not write the code. Read D6 and D7 in CONTEXT.md and the diff of kes-5. Add only the missing cases. Look at least for: three roots on one folder; a shared root with an edit, over two releases with a tagless engine; hub mode and --skillstation on a shared root; a design-only sync on a shared root; a normal project with three separate roots that did not change; a bee_version value with shell characters or a pre-release suffix in the installer. Break each contract one time in a copy under /tmp and see a test go red. Run the declared verify and clippy with -D warnings. Fix nothing outside the test files. Report a contract gap as [BLOCKED] with the failing test. Write no code comments.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee --test installer_contracts --test installer_invocations -- onboard skillstation install",
  "must_haves": {
   "why": "A code cell never certifies itself.",
   "out_of_scope": [
    "Changing product code"
   ],
   "truths": [
    "D6 and D7 each have at least one test that fails when the contract breaks"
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
