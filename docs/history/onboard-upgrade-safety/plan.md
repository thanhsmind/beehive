---
artifact_contract: bee-plan/v2
mode: standard
---

# Plan: Onboard upgrade safety

## Summary

A second bee upgrade changes nothing. An upgrade that cannot write files fails loudly. A project with a missing skill marker file can upgrade and keeps its own skills.

Mode: `standard` — 2 risk flags: external-systems, public-contracts.
Why this is the least workflow that protects the work: three defects in one code area, each with a red test, one independent tester, one knowledge cell.

Playbook: `skills/bee-planning/playbooks/bugfix/bug-fix.md` (class index `skills/bee-planning/playbooks/bugfix.md`).

## Requirements (from CONTEXT.md)

- D1: a failed hub read keeps the installed hub layout.
- D2: the marker files are plan items and applied items.
- D3: a failed project write gives exit 1 and `write_failed`.
- D4: a missing marker upgrades only skills proven unchanged.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | One call decides hub or local sources | read | packages/bee-rs/crates/bee/src/onboard/plan.rs:1657 | `match principles_served_by_hub(engine, &*hub_runner(repo_root), &design_packs) {` |
| 2 | Apply drops write errors | read | packages/bee-rs/crates/bee/src/onboard/apply.rs:637 | `let _ = write_file_atomic(&target, merged.text.as_bytes());` |
| 3 | The status is always applied | read | packages/bee-rs/crates/bee/src/onboard/mod.rs:647 | `payload.insert("status".into(), json!("applied"));` |
| 4 | The marker files are written outside the item loop | read | packages/bee-rs/crates/bee/src/onboard/apply.rs:1157 | `&t.target_root.join(T::SKILLS_VERSION_STAMP),` |
| 5 | A missing marker falls back to the retired state.mjs | read | packages/bee-rs/crates/bee/src/onboard/skills.rs:527 | `read_version_strict(` |
| 6 | The skill renderer did not change since 2.129.0, so the tag proves an old install | ran | `git diff --stat v2.129.0 v2.136.0 -- packages/bee-rs/crates/bee/src/onboard/render.rs` | (no output) |
| 7 | The hub read fails without the workspace variable | ran | `env -u SKILLSTATION_WORKSPACE skillstation skill show bee-how --json` | `This folder is not a hub or a connected project.` |

## Discovery

The leader reproduced all three defects on the released binary; CONTEXT.md holds the numbers.

## Approach

Fix each fault where it starts: the source choice (D1), the plan list (D2), the write calls (D3), the version read (D4).

Rejected: a force flag for the missing marker (it overwrites a project's own skills); a check in waggledance only (every caller of onboard has the fault).

Waves: serial, because the three code cells write the same files. The writer and then the tester follow.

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
   "reason": "ous-1 to ous-3 fix the three defects."
  },
  {
   "stage": "test-and-live-proof",
   "classification": "required",
   "role": "test",
   "reason": "ous-4 verifies the contracts independently."
  },
  {
   "stage": "writing",
   "classification": "required",
   "role": "writer",
   "reason": "ous-5 consolidates the knowledge."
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

- A new failure path breaks an upgrade that works today — MEDIUM — the one fact: a clean apply keeps exit 0 and an `up_to_date` recheck — Lands in: ous-1 — proof: the onboard suite and the live run on a throwaway repo.
- A changed skill is taken as unchanged — MEDIUM — the one fact: the proof compares whole file digests with the old release — Lands in: ous-3 — proof: a real 2.129.0 install with one edited skill.

## Shape

One slice. SMALLER PATH: a fix of the hub flip alone leaves two reported defects. PASS.

Plan check (inline; no hard-gate flag): each decision lands in a cell, deps are a chain, no open blocker. The sixth file, `unmarked.rs`, is a new module split out of `skills.rs`; the leader kept the check inline for that reason.

## Cells — current slice (preview)

| id | title | files | deps | you see | proof |
|---|---|---|---|---|---|
| ous-1 | Report each failed onboard write instead of a false success | apply.rs, mod.rs, skills.rs, migration.rs, tests.rs | — | An apply that cannot write a project file exits 1 with status write_failed and names the path | `cargo test … onboard` |
| ous-2 | Keep the installed hub layout when the hub cannot be read | plan.rs, skills.rs, apply.rs, mod.rs, tests.rs | ous-1 | With the hub layout installed, a plan or apply with an unreadable hub has no item for a hub-served skill | `cargo test … onboard` |
| ous-3 | Upgrade a project whose skill version marker is missing and keep its own skills | skills.rs, plan.rs, apply.rs, unmarked.rs, mod.rs, tests.rs | ous-2 | A project with no marker files and untouched skills upgrades and gets its marker files | `cargo test … onboard` |
| ous-4 | Verify the three upgrade contracts independently | tests.rs | ous-1, ous-2, ous-3, ous-5 | Each of D1 to D4 has at least one test that fails when the contract breaks | `cargo test … onboard` |
| ous-5 | Consolidate the upgrade safety knowledge and write the delivery | skillstation-hub-skills-and-aliases.md, release-identity-and-version-parity.md, index.md, delivery.md | ous-1, ous-2, ous-3 | The onboarding concepts state D1 to D4 and cite them | `bee knowledge check` |

```json
[
 {
  "id": "ous-1",
  "feature": "onboard-upgrade-safety",
  "title": "Report each failed onboard write instead of a false success",
  "lane": "standard",
  "role": "code",
  "deps": [],
  "decisions": [
   "00cb9fd8-90d7-4b40-b868-eb1f74980991"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/onboard/apply.rs",
   "packages/bee-rs/crates/bee/src/onboard/mod.rs",
   "packages/bee-rs/crates/bee/src/onboard/skills.rs",
   "packages/bee-rs/crates/bee/src/onboard/migration.rs",
   "packages/bee-rs/crates/bee/src/onboard/tests.rs"
  ],
  "read_first": [
   "docs/history/onboard-upgrade-safety/CONTEXT.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Implement contract D3 (store id 00cb9fd8). Today packages/bee-rs/crates/bee/src/onboard/apply.rs fn apply_plan drops the result of every write with `let _ = write_file_atomic(...)`. The same fault is in apply_copy_verify_skill, apply_verify_only, edit_config, the copy_binary_atomic call, the .bak copies, packages/bee-rs/crates/bee/src/onboard/skills.rs fn apply_sync_skill and fn apply_remove_skill, and packages/bee-rs/crates/bee/src/onboard/migration.rs fn apply_worktree_migration. Collect every failed create, write, copy and remove with its real io error. A remove of a file that is already gone is a success. An item with a failure is not in `applied`. A failed skill write is a `failed` row, not only a `skipped` row; a policy refusal (symlink, alias collision, foreign folder) stays a `skipped` row. A skill root with a failure gets no .bee-skills-version.json and no .bee-render.json. When any row failed, do not write .bee/onboarding.json with the new version. Targets in the user home (action refresh_legacy_global_skill, action ensure_codex_statusline) give a skipped row and never a failure. In packages/bee-rs/crates/bee/src/onboard/mod.rs fn run_inner a run with failures prints status `write_failed`, `reason` (count, first path and error, and the fix: make the project writable and run the same command again), `failed` rows with action, path and error, keeps `applied`, `recheck`, `recheck_plan`, `skills` and `notices`, and exits 1. A clean run keeps today's payload with no `failed` key. fn run_verify_only follows the same rule. Test with real filesystem obstacles that also stop root (a directory where a file must go, or a file where a directory must go), not only chmod: a project file that cannot be written; a skill file that cannot be written; an unwritable onboarding.json; a clean run. Write the regression tests first and run them to see them fail for the reported reason; keep that red output for the cap report (proof result green:red-first). Then fix. Follow the test style of onboard/tests.rs (Fixture, run_with_root, set_test_hub). Write no code comments. Do not edit docs. An existing test that asserts the old behavior changes only where the contract requires it; name each one in the report.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- onboard",
  "must_haves": {
   "why": "An upgrade said applied while the project stayed on the old version.",
   "out_of_scope": [
    "The hub layout",
    "The missing version marker"
   ],
   "truths": [
    "An apply that cannot write a project file exits 1 with status write_failed and names the path",
    "The recorded bee_version does not move when a write failed",
    "A failed item is not in applied",
    "A failure in the user home does not fail the run",
    "A clean apply keeps its payload and exit 0"
   ],
   "prohibitions": [
    "No code comments",
    "No edit outside the listed files"
   ]
  },
  "behavior_change": true
 },
 {
  "id": "ous-2",
  "feature": "onboard-upgrade-safety",
  "title": "Keep the installed hub layout when the hub cannot be read",
  "lane": "standard",
  "role": "code",
  "deps": [
   "ous-1"
  ],
  "decisions": [
   "a4aca40f-c649-4c58-8a1b-ac5f71bf2a4b",
   "124c7b36-8b5f-4d7f-bc66-8d0795412dc2"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/onboard/plan.rs",
   "packages/bee-rs/crates/bee/src/onboard/skills.rs",
   "packages/bee-rs/crates/bee/src/onboard/apply.rs",
   "packages/bee-rs/crates/bee/src/onboard/mod.rs",
   "packages/bee-rs/crates/bee/src/onboard/tests.rs"
  ],
  "read_first": [
   "docs/history/onboard-upgrade-safety/CONTEXT.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Implement contracts D1 (store id a4aca40f) and D2 (store id 124c7b36). D1: packages/bee-rs/crates/bee/src/onboard/plan.rs fn principles_served_by_hub returns one Err for a failed read (HubErr::Skip) and for a definite answer (missing, not active); separate them. On a failed read in hub mode, when .claude/skills holds at least one folder whose SKILL.md carries the bee alias marker for its own name and that name is hub-served (skills::HUB_SERVED_SKILLS) or a picked design skill, plan nothing for any hub-served skill (principles, HUB_SERVED_SKILLS, picked design skills) in the repo-claude target: no sync_skill, no remove_skill, no skillstation_alias. Other skills and other targets sync as usual. Keep the skillstation-principles skip row, with the read error and the words that the installed hub layout stays. The same rule holds in fn compute_design_sync. With no alias on disk, and for a definite hub answer, keep today's behavior and its tests. D2: today packages/bee-rs/crates/bee/src/onboard/apply.rs fn apply_plan writes .bee-skills-version.json and .bee-render.json after the item loop, and no list names them. Make one function compute the wanted path and content for both files of each repo skill root (repo-claude, repo-agents, repo-opencode), used by plan and apply. fn compute_plan adds an item {action: write_skill_stamp, path: <repo-relative path>} with no target key when the file content differs, and apply lists the item in `applied` when it wrote the file. No item for a blocked target, a noop target, a global target, or a root whose bee-hive item is blocked. A failed write is a `failed` row as in contract D3 (store id 00cb9fd8). Test cases: the hub layout is installed, then a plan and an apply with an unreadable hub, then a plan with a readable hub: all three have no item and the skill folders are byte-identical; a hub-mode repo with no alias and an unreadable hub installs local copies and the second plan is empty; a non-hub skill still updates while the hub is unreadable; a version bump plans and lists all marker files; the plan after each apply is empty. Write the regression tests first and run them to see them fail for the reported reason; keep that red output for the cap report (proof result green:red-first). Then fix. Follow the test style of onboard/tests.rs (Fixture, run_with_root, set_test_hub). Write no code comments. Do not edit docs. An existing test that asserts the old behavior changes only where the contract requires it; name each one in the report.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- onboard",
  "must_haves": {
   "why": "The same project got 52 skills installed by one run and removed by the next run.",
   "out_of_scope": [
    "What a definite missing or draft hub answer does",
    "The --skillstation switch"
   ],
   "truths": [
    "With the hub layout installed, a plan or apply with an unreadable hub has no item for a hub-served skill",
    "After an unreadable-hub apply, a readable-hub plan is empty",
    "The applied list names each marker file that apply wrote",
    "A second apply in the same conditions has an empty plan and removes no skill"
   ],
   "prohibitions": [
    "No code comments",
    "No edit outside the listed files"
   ]
  },
  "behavior_change": true
 },
 {
  "id": "ous-3",
  "feature": "onboard-upgrade-safety",
  "title": "Upgrade a project whose skill version marker is missing and keep its own skills",
  "lane": "standard",
  "role": "code",
  "deps": [
   "ous-2"
  ],
  "decisions": [
   "3a6a894a-c680-4aa5-8fa1-ae613c186e9d"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/onboard/skills.rs",
   "packages/bee-rs/crates/bee/src/onboard/plan.rs",
   "packages/bee-rs/crates/bee/src/onboard/apply.rs",
   "packages/bee-rs/crates/bee/src/onboard/unmarked.rs",
   "packages/bee-rs/crates/bee/src/onboard/mod.rs",
   "packages/bee-rs/crates/bee/src/onboard/tests.rs"
  ],
  "read_first": [
   "docs/history/onboard-upgrade-safety/CONTEXT.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Implement contract D4 (store id 3a6a894a). Site: packages/bee-rs/crates/bee/src/onboard/skills.rs fn compute_skill_sync_target, where an absent .bee-skills-version.json falls to read_version_strict on the retired state.mjs and gives Unknown, so the target blocks with `version unresolvable`. The new rule applies only when the marker is absent (not when it exists and cannot be read), bee-* folders exist, read_version_strict gives Unknown, and the host version of .bee/onboarding.json is resolved. Then the installed version is the host version, and the older-source guard still applies. Put the proof code in a new module packages/bee-rs/crates/bee/src/onboard/unmarked.rs. A skill folder is proven unchanged when one of these holds: its digest (render::skill_digest over render::walk_skill_tree) equals its row in the root's own .bee-render.json (schema bee-render/2, same runtime); its files equal the skill rendered for the target runtime from git tag v<host version> of the engine checkout, read from skills/<name> or packages/bee/design/<name>; its SKILL.md carries the bee alias marker for its own name (skillstation_group::carries_alias_marker). Read the tag with git in the engine plugin root with a small fixed number of git processes for the whole run (for example one ls-tree and one cat-file --batch), never one process per file, and compute it once for all roots. The git calls must work on Windows and must not write. Filter the planned items: a sync_skill or remove_skill for a folder that exists and is not proven becomes no item plus one skills.skipped row {skill, target, reason}, in plan mode and in apply mode. The reason says that the folder differs from bee <version> while the version marker is missing, that it stays untouched, and that deleting the folder and running the upgrade again takes the bee copy. A skill folder that is absent installs as usual. A root with a kept skill gets no marker file and no sidecar, so the next run protects it again and its plan is empty. A root with no kept skill gets its marker files. With no usable sidecar and no readable tag, refuse with status blocked_downgrade, forceable false, and a reason that names the missing file and the remedy: run the upgrade from a bee git checkout that has tag v<host version>. fn compute_design_sync does not read the marker and does not change. Test cases: tag proof; sidecar proof; one changed skill and one skill that only the project owns stay byte-identical over two applies while the others update; no proof source refuses; a corrupt marker still refuses; a source older than the host still refuses. Build the tag case with a real git repo in the fixture. Write the regression tests first and run them to see them fail for the reported reason; keep that red output for the cap report (proof result green:red-first). Then fix. Follow the test style of onboard/tests.rs (Fixture, run_with_root, set_test_hub). Write no code comments. Do not edit docs. An existing test that asserts the old behavior changes only where the contract requires it; name each one in the report.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- onboard",
  "must_haves": {
   "why": "happinessatwork cannot upgrade, and a blind overwrite could lose its own skills.",
   "out_of_scope": [
    "Any edit in another project",
    "A force flag"
   ],
   "truths": [
    "A project with no marker files and untouched skills upgrades and gets its marker files",
    "A skill the project changed or added stays byte-identical over two applies and has a skipped row",
    "With no proof source onboard refuses and names the remedy",
    "A marker that exists but cannot be read still refuses"
   ],
   "prohibitions": [
    "No code comments",
    "No edit outside the listed files"
   ]
  },
  "behavior_change": true
 },
 {
  "id": "ous-4",
  "feature": "onboard-upgrade-safety",
  "title": "Verify the three upgrade contracts independently",
  "lane": "standard",
  "role": "test",
  "deps": [
   "ous-1",
   "ous-2",
   "ous-3",
   "ous-5"
  ],
  "decisions": [
   "a4aca40f-c649-4c58-8a1b-ac5f71bf2a4b",
   "124c7b36-8b5f-4d7f-bc66-8d0795412dc2",
   "00cb9fd8-90d7-4b40-b868-eb1f74980991",
   "3a6a894a-c680-4aa5-8fa1-ae613c186e9d"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/onboard/tests.rs"
  ],
  "read_first": [
   "docs/history/onboard-upgrade-safety/CONTEXT.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "You did not write the code. Read the contracts in CONTEXT.md and the diffs of ous-1, ous-2 and ous-3. Judge the coverage of the tests they added in packages/bee-rs/crates/bee/src/onboard/tests.rs and in the onboard modules, then add only the missing cases in packages/bee-rs/crates/bee/src/onboard/tests.rs. Look at least for: a remaining dropped write result on a project path in the onboard modules (rg `let _ =`); an unreadable hub with a picked design pack; one kept skill in one root while the other roots get their markers; a write failure in one skill root while the other roots finish; a hub-mode project with a missing marker and alias folders; the verify-only apply. Run the declared verify, and cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings. Check that the two onboarding concepts changed by ous-5 match the code. Fix nothing outside the test file. Report a contract gap as [BLOCKED] with the failing test. Write no code comments.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- onboard",
  "must_haves": {
   "why": "A code cell never certifies itself.",
   "out_of_scope": [
    "Changing product code"
   ],
   "truths": [
    "Each of D1 to D4 has at least one test that fails when the contract breaks",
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
  "id": "ous-5",
  "feature": "onboard-upgrade-safety",
  "title": "Consolidate the upgrade safety knowledge and write the delivery",
  "lane": "standard",
  "role": "writer",
  "deps": [
   "ous-1",
   "ous-2",
   "ous-3"
  ],
  "decisions": [
   "a4aca40f-c649-4c58-8a1b-ac5f71bf2a4b",
   "124c7b36-8b5f-4d7f-bc66-8d0795412dc2",
   "00cb9fd8-90d7-4b40-b868-eb1f74980991",
   "3a6a894a-c680-4aa5-8fa1-ae613c186e9d"
  ],
  "files": [
   "docs/knowledge/areas/onboarding/skillstation-hub-skills-and-aliases.md",
   "docs/knowledge/areas/onboarding/release-identity-and-version-parity.md",
   "docs/knowledge/index.md",
   "docs/history/onboard-upgrade-safety/delivery.md"
  ],
  "read_first": [
   "docs/history/onboard-upgrade-safety/CONTEXT.md"
  ],
  "affects_skills": [],
  "affects_specs": [
   "docs/knowledge/areas/onboarding/skillstation-hub-skills-and-aliases.md",
   "docs/knowledge/areas/onboarding/release-identity-and-version-parity.md"
  ],
  "action": "Run .bee/bin/bee knowledge consolidate --feature onboard-upgrade-safety. In skillstation-hub-skills-and-aliases.md state D1. In release-identity-and-version-parity.md state D2, D3 and D4, and correct each older sentence they change. Cite each one as `onboard-upgrade-safety D<n>` on one line. Anchor to the code, do not restate it. Write docs/history/onboard-upgrade-safety/delivery.md: one line for each changed concept and why. Write in Simplified Technical English. Run .bee/bin/bee knowledge check green.",
  "verify": ".bee/bin/bee knowledge check",
  "must_haves": {
   "why": "The knowledge layer must match the new behavior.",
   "out_of_scope": [
    "Code"
   ],
   "truths": [
    "The onboarding concepts state D1 to D4 and cite them",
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

- Happy: a second upgrade. Pass when the plan is empty and the skill folders are byte-identical.
- Edge: hub unreadable, then readable. Pass when both plans are empty.
- Edge: no marker, one edited skill. Pass when the edited skill is byte-identical and has a skipped row.
- Error: a project path that cannot be written. Pass when the exit code is 1 and status is `write_failed`.
- Main and head: the same script on 2.136.0 and on the fix. Pass when 2.136.0 shows the three defects and the fix shows none.

## Open Questions

(none)

## Out of scope

- An edit in the waggledance repo or in any other project.
- What a definite missing or draft hub answer does.
