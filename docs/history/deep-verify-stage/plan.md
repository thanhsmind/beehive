---
artifact_contract: bee-plan/v2
mode: high-risk
---

# Plan: Deep verify stage

## Summary

A normal change is tested only where it has an effect. Heavy checks become a separate job for a scheduled bot. The bot knows which commits it did not check yet. No deep check blocks a release by default. A release warns about risky code with no deep check, and the next deep run takes that code first. GitHub CI keeps the full suite, but the bee release waits neither for it nor for the macOS files. A red run files one bug with the version and the failed tests.

Mode: `high-risk` — 4 risk flags: public contracts, covered contract change, proof weakening, multi-domain.
Playbook: skills/bee-planning/playbooks/feature/feature.md.
architect skipped: the data shapes copy two patterns of this repo, the `ci_group.rs` verb and the `eval` upkeep kind.

## Requirements

| Decision | Cells |
|---|---|
| D1 affected tests | dvs-1, dvs-2, dvs-4, dvs-5 |
| D2 fall back to the full suite | dvs-1, dvs-2 |
| D3 zero tests is red | dvs-1 |
| D4 one light tester for each feature | dvs-5, dvs-6 |
| D5 separate deep job with a range | dvs-3, dvs-5 |
| D6 warn at the release, risky code first later | dvs-3, dvs-4, dvs-5 |
| D7 faults go first | dvs-5 |
| D8 no CI wait in the bee release | dvs-8, dvs-5, dvs-7 |
| D10 a red run files one bug | dvs-8 |
| D11 no wait for macOS | dvs-8, dvs-9, dvs-5 |
| D12 an upgrade does not wait for CI | dvs-5, dvs-7 |
| Shared build folder (supervisor) | dvs-10, dvs-4 |

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The merge refuses a record whose commands are not the declared suite. | read | packages/bee-rs/crates/bee/src/verbs/worktree/full_suite.rs:58 | if recorded != declared.iter().map(String::as_str).collect::<Vec<_>>() { |
| 2 | One capped test cell can pair with many code cells: the check asks only that a test cell depends on the id. | read | packages/bee-rs/crates/bee/src/verbs/cells/proof.rs:96 | && c.get("deps").and_then(Value::as_array).is_some_and( |
| 3 | The upkeep signal has one fixed list of kinds. | read | packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs:36 | const ALL_KINDS: [Kind; 6] = |
| 4 | The release runs the declared suite itself and does not read a record. | read | scripts/release.sh:326 | bash -c "$TEST_CMD" >&2 </dev/null |
| 6 | The release exists only after all builds pass. | read | .github/workflows/release-binaries.yml:118 | needs: build |
| 8 | Today the issue step runs only for schedule and manual runs. | read | .github/workflows/ci.yml:107 | (github.event_name == 'schedule' |
| 7 | The upkeep loop reads its last run from the audit rows, so the deep kind needs its own reader. | read | packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs:99 | let row = audit::rows(root, Some(kind.audit_kind()), None).pop()?; |
| 5 | A zero-test detector exists. | read | packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs:204 | pub(crate) fn proof_ran_zero_tests(verify: &str, proof: &str) -> bool { |

## Discovery

- An old impacted run read the diff after the commit, selected 0 suites and capped false green. An explicit base (D1) and D3 answer it.
- bee had a generated impact registry and retired it with the Node runtime. A short map in the config is the first choice now, and a test proves that it has no hole in this repo.
- The pairing check needs no code change for D4. The change is in the rule text.
- The version bump of a release touches manifests. `--committed` keeps that dirt out of the selection.

- The waggledance leader answered (run-44bc424a98625ce1): each leader dispatch starts a fresh agent, there is no built-in schedule for one kind, and an outside timer with a small script works today. Its general loop hands over each due kind, also an unknown one.
- The owner changed D6 after the plan review: no block by default. That removed the waive verb.
- Four of five plan reviewers reported. `hat-alternatives` did not start, because the installed binary was replaced at that moment. Their findings are in the contracts and cells.
- Main has no map yet, so the merge of this feature needs one full `bee test`. The leader runs it after dvs-6. dvs-10 changes commands.test in the branch, and the merge door reads commands.test from main. So this one merge uses --full-suite-waiver with that reason, and only with a green full record of the branch.
- The second consult (hat-risks, 2026-12-24) said NO-GO for the text of revision 1 and named eleven points. Revision 2 holds all of them. The report is reports/plan-review-2.md.

## Approach

The selection is one pure function that three callers share: `bee test`, the merge door and the release script. The deep range is one append-only file and one pure fold with two marks. CONTEXT.md has the table of the marks. `range` starts at the schedule mark and `range --risk` starts at the risk mark, so each form can always move its own mark.

Waves: dvs-10 first, because each later proof needs it. Then dvs-1 and dvs-9 together. Then dvs-2 and dvs-3 together. Then dvs-4 and dvs-5 together. Then dvs-8, because it changes release.sh after dvs-4. Then dvs-7, then dvs-6, because the one tester reads the final documents too. No cargo work starts while a release runs its suite. The branch takes the new main before dvs-4.

Rejected: a stage that runs at once after each release, because the owner wants a schedule. A mark in time, because it can skip or repeat code. A dependency graph from the compiler, because other projects use other languages. One mark for both uses, because a risk-only run must not hide the other code from the bot.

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
   "reason": "dvs-1 to dvs-4 and dvs-8 to dvs-10 change Rust code, the release script and the config."
  },
  {
   "stage": "no-read",
   "classification": "not-applicable",
   "role": "read",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "independent-test",
   "classification": "required",
   "role": "test",
   "reason": "dvs-6 is the one tester of the feature (D4)."
  },
  {
   "stage": "rules-and-skills",
   "classification": "required",
   "role": "docs",
   "reason": "dvs-5 writes the skill and the rule text."
  },
  {
   "stage": "no-deploy",
   "classification": "not-applicable",
   "role": "deploy",
   "reason": "The owner did not approve a release for this job."
  },
  {
   "stage": "no-plan",
   "classification": "not-applicable",
   "role": "plan",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-extraction",
   "classification": "not-applicable",
   "role": "extraction",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-generation",
   "classification": "not-applicable",
   "role": "generation",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-review",
   "classification": "not-applicable",
   "role": "review",
   "reason": "Independent review is user-invoked."
  },
  {
   "stage": "no-advisor",
   "classification": "not-applicable",
   "role": "advisor",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-supervisor",
   "classification": "not-applicable",
   "role": "supervisor",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-lane-1",
   "classification": "not-applicable",
   "role": "lane-1",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-lane-2",
   "classification": "not-applicable",
   "role": "lane-2",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-lane-3",
   "classification": "not-applicable",
   "role": "lane-3",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "hat-facts-gaps",
   "classification": "required",
   "role": "hat-facts-gaps",
   "reason": "High-risk work opens all five seats."
  },
  {
   "stage": "hat-risks",
   "classification": "required",
   "role": "hat-risks",
   "reason": "High-risk work opens all five seats."
  },
  {
   "stage": "hat-value",
   "classification": "required",
   "role": "hat-value",
   "reason": "High-risk work opens all five seats."
  },
  {
   "stage": "hat-alternatives",
   "classification": "required",
   "role": "hat-alternatives",
   "reason": "High-risk work opens all five seats."
  },
  {
   "stage": "hat-user-impact",
   "classification": "required",
   "role": "hat-user-impact",
   "reason": "High-risk work opens all five seats."
  },
  {
   "stage": "no-design",
   "classification": "not-applicable",
   "role": "design",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "consolidation",
   "classification": "required",
   "role": "writer",
   "reason": "dvs-7 writes the knowledge and the delivery."
  }
 ]
}
```

## Risk map

| Component | Risk | Reason | Lands in | Proof needed |
|---|---|---|---|---|
| Selection misses a test | MEDIUM | the one fact: an unmapped code file gives the full suite, and CI runs the full suite on the tag and files a bug | dvs-1, dvs-4 | unit tests for each arm and the map test |
| Merge door gets weaker for a project with no map | MEDIUM | the one fact: with no map the selection is Full and today's rule holds | dvs-2 | the existing worktree tests stay green |
| The release check stops a release by mistake | LOW | the one fact: with the default gate the check exits 0 in each case, also for an unreadable range | dvs-3, dvs-4 | unit test and live run in a throwaway repo |
| Risky code ships with no deep check | MEDIUM | the one fact: the owner chose it, and the risk list comes from the rows, so it stays until a run covers it | dvs-3, dvs-4 | a test that the list survives a release |
| A release ships with a fault that only CI or Windows shows | MEDIUM | the one fact: the owner chose it; the bug and the release notes show the state, and the older release files stay on GitHub | dvs-8 | a run of the script with a fake gh for each result |
| A release becomes Latest with a missing file | LOW | the one fact: publish needs the three Linux and Windows builds, and the draft goes public only after the name check | dvs-8 | read of the workflow by a test |
| A Mac user installs before the file is there | MEDIUM | the one fact: a missing file or checksum always goes to the source build of the same tag or to a stop | dvs-9 | script runs with a fake uname and curl |
| A local proof comes from another checkout | HIGH | the one fact: the profile name holds the checkout path, so cargo writes to a different folder | dvs-10 | two crates with one name in one target folder |
| A wrong row or a rewritten history locks the release | MEDIUM | the one fact: void and start --again are audited ways out | dvs-3 | unit tests |
| The first release needs a binary with the new verbs | LOW | the leader installs the new binary after the merge | — | bee deep-verify range in main |
| No bot is set up, so deep debt grows | LOW | upkeep due --kind deep shows it when enabled | dvs-3 | upkeep test |

## Shape

Epic map: affected tests (dvs-1, dvs-2, dvs-4), deep range and doors (dvs-3, dvs-4), rules and skill (dvs-5), proof (dvs-6), knowledge (dvs-7). One slice.

## Cells (current slice)

```json
[
 {
  "id": "dvs-10",
  "feature": "deep-verify-stage",
  "title": "Give each checkout its own build profile",
  "lane": "high-risk",
  "role": "code",
  "deps": [],
  "decisions": [
   "3e91b1dd-608d-4136-937a-b2b4bf9c8eb2"
  ],
  "files": [
   "scripts/own-profile.sh",
   "packages/bee-rs/crates/bee/tests/own_profile.rs",
   ".bee/config.json",
   ".bee/verify/verify-app/control-bee",
   "scripts/codex-parity-canary.sh",
   "packages/bee-rs/crates/bee/src/test_support.rs"
  ],
  "read_first": [
   "docs/history/deep-verify-stage/CONTEXT.md",
   "docs/history/deep-verify-stage/plan.md",
   ".bee/verify/verify-app/control-bee"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Build scripts/own-profile.sh as CONTEXT.md states. It takes a full command such as cargo test --release --manifest-path X, drops --release, and puts --config profile.<name>.inherits=\"release\" and --profile <name> after the cargo verb and before any -- separator. It works for test, build, run and clippy, keeps each other argument and the exit code, and never sets CARGO_TARGET_DIR. It works on Linux, on macOS with shasum, and in Git Bash. Put the script in front of the two commands of commands.test with the config set verb of bee. If a guard refuses that key, stop and report. Make control-bee and codex-parity-canary.sh build with it and take the program from --dir, so that no caller reads the shared release folder. Change test_support.rs only if a test needs the folder name release. tests/own_profile.rs makes two small crates with one name in two folders and one shared target folder in a temp dir, runs the script in both, and proves that each runs its own program and its own test; it also proves argument and exit code handling. The profile key is the real path of the parent of the folder of the script, so the test copies the script into each temp checkout. Write the checkout-path file. --dir reads target_directory from cargo metadata.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test own_profile",
  "must_haves": {
   "why": "A test proof from the build of another checkout is a false green.",
   "truths": [
    "Two checkouts with one target folder each run their own test program",
    "CARGO_TARGET_DIR stays as the machine sets it",
    "The declared test commands and the live smoke use the own profile"
   ],
   "out_of_scope": [
    "scripts/release.sh",
    "GitHub workflows",
    "Deletion of old build folders"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand"
   ]
  },
  "behavior_change": true
 },
 {
  "id": "dvs-1",
  "feature": "deep-verify-stage",
  "title": "Run only the tests of the changed code",
  "lane": "high-risk",
  "role": "code",
  "deps": [
   "dvs-10"
  ],
  "decisions": [
   "3e91b1dd-608d-4136-937a-b2b4bf9c8eb2",
   "ba9ce6b8-bb7e-4ceb-9fe0-b47ace9f71ce",
   "eae6feb4-9085-43e2-a196-5ea35d267fdc"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/test_impact.rs",
   "packages/bee-rs/crates/bee/src/verbs/test_runner.rs",
   "packages/bee-rs/crates/bee/src/verbs/mod.rs",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "docs/config-reference.md",
   "packages/bee-rs/crates/bee/src/verbs/cells/handlers_write.rs",
   "packages/bee-rs/crates/bee/src/catalog.rs",
   "packages/bee-rs/crates/bee/tests/verb_doctrine_home_allowlist.txt"
  ],
  "read_first": [
   "docs/history/deep-verify-stage/CONTEXT.md",
   "docs/history/deep-verify-stage/plan.md",
   "docs/knowledge/patterns/20260727-an-impacted-run-computed-after-the-commit-selects-nothing.md",
   "packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Build the test_impact config and the bee test --affected contract of CONTEXT.md. Put parsing, file listing and selection in the new test_impact.rs as a pure select(config, declared, files) function that returns an enum: Nothing, Affected{commands}, Full{reason}. A thin git layer feeds it. Use glob_match and glob_tokens from hooks/write_guard. A malformed test_impact is Full with a reason, never a silent skip. test_runner.rs parses the new flags, runs the selection and writes scope, base, files and full_reason in the record. For an affected command that names a test runner, reuse proof_ran_zero_tests from cells/finish_support.rs on the output; zero tests is red with a clear excerpt. A plain bee test keeps its behavior. Update the registry payload and docs/config-reference.md. Update only the existing tests that the change forces, plus one smoke test for each enum arm. In cells/handlers_write.rs classify_red_base, a green record with scope affected is Unknown, not Green. A new flag name raises PINNED_FLAG_COUNT in catalog.rs with its reason in the commit message.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- test_impact test_runner red_base",
  "must_haves": {
   "why": "The owner wants tests only for affected code before a release.",
   "truths": [
    "A change in one mapped area runs only its commands and always",
    "An unmapped code file runs the full suite and the record names the file",
    "A command that runs zero tests is red"
   ],
   "out_of_scope": [
    "The merge door",
    "The release script"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand"
   ]
  },
  "behavior_change": true
 },
 {
  "id": "dvs-9",
  "feature": "deep-verify-stage",
  "title": "Tell a Mac user when the macOS file is not there yet",
  "lane": "high-risk",
  "role": "code",
  "deps": [
   "dvs-10"
  ],
  "decisions": [
   "21d422f7-3485-4cb0-afd8-1e8468c133f1"
  ],
  "files": [
   "scripts/install.sh",
   "packages/bee-rs/crates/bee/tests/installer_contracts.rs",
   "INSTALL.md",
   "README.md"
  ],
  "read_first": [
   "docs/history/deep-verify-stage/CONTEXT.md",
   "docs/history/deep-verify-stage/plan.md",
   "scripts/install.sh"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Build the contract \"Installer on a Mac\" of CONTEXT.md in scripts/install.sh. Keep each other platform as it is. The stop with no cargo must come before the first write into the target; for a missing Darwin file, stop before the clone. Read a 404 from the curl or wget result, never from an empty reason. Add tests to installer_contracts.rs that run the real script with a fake uname, curl and cargo on PATH and a throwaway target: file there, 404 with cargo, 404 with no cargo, a checksum that differs, no checksum file at all, and an older release with only SHA256SUMS. Each test asserts the message and that no wrong file is in the target. Change the requirement lines of INSTALL.md and README.md: on a Mac the file of a new release can come after the release. INSTALL.md says that an old copy of install.sh builds from source on a Mac, and to download the script again.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test installer_contracts",
  "must_haves": {
   "why": "A release is public before its macOS files, so a Mac user meets the gap.",
   "truths": [
    "A Mac with cargo and no published file gets a clear message and a source build of the same version",
    "A Mac with no cargo stops with three choices and an unchanged target",
    "A file with a missing or different checksum is never installed"
   ],
   "out_of_scope": [
    "install.ps1",
    "The release workflow"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand"
   ]
  },
  "behavior_change": true
 },
 {
  "id": "dvs-2",
  "feature": "deep-verify-stage",
  "title": "Let the merge accept an affected test record",
  "lane": "high-risk",
  "role": "code",
  "deps": [
   "dvs-1"
  ],
  "decisions": [
   "3e91b1dd-608d-4136-937a-b2b4bf9c8eb2",
   "ba9ce6b8-bb7e-4ceb-9fe0-b47ace9f71ce"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/worktree/full_suite.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/tests.rs",
   "packages/bee-rs/crates/bee/tests/merge_full_suite.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs",
   "packages/bee-rs/crates/bee/src/hooks/worker_guard.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/validate.rs"
  ],
  "read_first": [
   "docs/history/deep-verify-stage/CONTEXT.md",
   "docs/history/deep-verify-stage/plan.md",
   "packages/bee-rs/crates/bee/src/verbs/worktree/handlers.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Change full_suite::check so it computes the selection for the diff from the merge base to the worktree HEAD, with the config of the main checkout and select() of test_impact.rs. Full: today's rule holds, and only a scope full record passes. Affected: accept a green record when its commands contain each selected command, or when it is a green full record. Keep the head and later-code-change checks as they are. Nothing: no record is needed. A record with no scope field counts as full. Each refusal keeps its code and its FIX line; the FIX names bee test --affected --base with the merge base when that is enough, and bee test when the full suite is needed. With a map, the two early returns for an unreadable merge base or diff become Full instead of a pass; with no map they stay. Extend tests/merge_full_suite.rs. Then change the four strings that tell agents that the full suite runs once per feature (budget.rs TEST_COMMAND_NOTE, the worker_guard.rs denial, cells/mod.rs VERIFY_OWNER_ANNOTATION, the cells/validate.rs refusal) to say: the affected tests run once per feature, or the full suite when the project has no test_impact map. The worker guard still refuses both inside a cell. Update the tests that pin those strings.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- worktree worker_guard budget validate && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test merge_full_suite",
  "must_haves": {
   "why": "A merge that still demands the full suite would undo D1.",
   "truths": [
    "A feature with a covering affected record merges",
    "A record for a smaller selection is refused with the exact command to run",
    "A project with no test_impact map sees no change"
   ],
   "out_of_scope": [
    "The CI door"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand"
   ]
  },
  "behavior_change": true
 },
 {
  "id": "dvs-3",
  "feature": "deep-verify-stage",
  "title": "Record which commits had a deep run",
  "lane": "high-risk",
  "role": "code",
  "deps": [
   "dvs-1"
  ],
  "decisions": [
   "c34b9bb9-b722-4965-ada4-8a1a2a03b7c6",
   "10fdb241-aad7-4c14-bcd4-50894ffb8ac0"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/deep_verify.rs",
   "packages/bee-rs/crates/bee/src/verbs/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs",
   "packages/bee-rs/crates/bee/src/audit.rs",
   "packages/bee-rs/crates/bee/src/router.rs",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "docs/config-reference.md",
   ".gitattributes",
   "packages/bee-rs/crates/bee/src/onboard/templates.rs",
   "packages/bee-rs/crates/bee/src/catalog.rs",
   "packages/bee-rs/crates/bee/tests/verb_doctrine_home_allowlist.txt"
  ],
  "read_first": [
   "docs/history/deep-verify-stage/CONTEXT.md",
   "docs/history/deep-verify-stage/plan.md",
   "packages/bee-rs/crates/bee/src/verbs/ci_group.rs",
   "docs/knowledge/areas/workflow-state/eval-upkeep.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Build bee deep-verify start, range, record, void and check, the deep_verify config and the upkeep kind deep, all as CONTEXT.md states. deep_verify.rs holds one pure function that folds the rows into the two marks of the CONTEXT.md table; an ancestor test is passed in, so the fold needs no git. record refuses: a from or to that is not a full reachable sha, a to that is not on main, serious above faults, clean with faults above 0, and clean or filed with no report file. All verbs write to the store of the main checkout, also when they run in a worktree. check follows release_gate as CONTEXT.md states: after_release is the default, warns and exits 0; before_release refuses. An unknown release_gate value reads as after_release with a warning. The text names the count and names of the paths, the from and to, and the next command. Add audit kind deep-verify, used by void, start --again and record. Add Kind::Deep to upkeep_group.rs with skill bee-deep-verify; it reads its last run from the store, uses the shared apply_cadence, and shows only with --kind deep. upkeep due stays read-only. Add .bee/deep-verify.jsonl merge=union to .gitattributes and to its onboarding template. Update the registry payload and docs/config-reference.md. A new flag name raises PINNED_FLAG_COUNT in catalog.rs with its reason in the commit message.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- deep_verify upkeep_group audit",
  "must_haves": {
   "why": "A bot that runs on a schedule must not skip or repeat commits.",
   "truths": [
    "A finished all run moves the schedule mark, and the next range starts there",
    "A risky path with no covering run stays in risk_first through any number of releases",
    "A serious fault takes the risk mark back, and a clean risk run from range --risk moves it again",
    "With the default gate check exits 0 and warns; with before_release it exits 1",
    "A blocked run or a hole leaves the marks",
    "upkeep due with no --kind does not list deep"
   ],
   "out_of_scope": [
    "The skill text",
    "Any waggledance code"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand"
   ]
  },
  "behavior_change": true
 },
 {
  "id": "dvs-4",
  "feature": "deep-verify-stage",
  "title": "Use both doors in the bee release and map this repo",
  "lane": "high-risk",
  "role": "code",
  "deps": [
   "dvs-1",
   "dvs-3"
  ],
  "decisions": [
   "3e91b1dd-608d-4136-937a-b2b4bf9c8eb2",
   "10fdb241-aad7-4c14-bcd4-50894ffb8ac0",
   "8c32a518-a756-435b-bfec-c642abc614a1"
  ],
  "files": [
   "scripts/release.sh",
   ".bee/config.json",
   "packages/bee-rs/crates/bee/tests/test_impact_map.rs",
   "packages/bee-rs/crates/bee/tests/proof_gate.rs",
   "scripts/release-dirt.sh",
   "docs/history/deep-verify-stage/reports/timing.md"
  ],
  "read_first": [
   "docs/history/deep-verify-stage/CONTEXT.md",
   "docs/history/deep-verify-stage/plan.md",
   "scripts/release.sh"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "In scripts/release.sh, before any file is written, run bee deep-verify check --base <last v* tag reachable from HEAD> print its text, and stop on a non-zero exit. With the default gate it only warns. Print the warning again beside the final OK line. In the test gate, replace the loop over commands.test with bee test --affected --committed --base <the same tag>; --committed is needed because the bump and the regen output are the script's own dirt. Keep --no-test, the live smoke, the CI wait and the resume path. The resume path also runs the check when the tag does not exist yet. The two tests in tests/proof_gate.rs that pin the old jq block and the TEST_CMDS loop change with D1: they must now prove that a red affected run stops the release before the commit. Do not add the deep store to release-dirt.sh; the dirt refusal names .bee/deep-verify.jsonl with the hint to commit it. Add test_impact to .bee/config.json through bee config set. Keep it coarse: about one rule for each large area (onboard and installers, hooks, cells, worktree, herding, knowledge, decisions, state, drivers, other verbs, fleet, skills and packages/bee text, scripts and workflows, docs that tests read), always holds clippy, shared holds the Cargo files, build.rs, main.rs, router.rs, registry.rs, roots.rs, state.rs, fsutil.rs and test_support.rs. Write no rule that names an OpenCode file or test, because another job removes them. Find the tests that read each area with rg, never by guess. One command names one test target. An unmapped file is legal: it gives the full suite. test_impact_map.rs asserts that the map parses, that each glob matches a tracked file and that each filter names an existing test module. Add deep_verify with enabled true, cadence_hours 24, release_gate after_release and risk_paths globs for: onboard and the installers, the release scripts and workflows, the write guard and the worker guard, worktree merge and prune, cross-project writers and store migrations. Time one affected run against one full run and write both numbers to docs/history/deep-verify-stage/reports/timing.md. Run each cargo call of scripts/release.sh through scripts/own-profile.sh, also the regen call and its copy step, and take the built program from scripts/own-profile.sh --dir. The commands in the map use the same script.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test test_impact_map --test proof_gate",
  "must_haves": {
   "why": "The bee release itself must use the new rule, and a map with a hole must show at once.",
   "truths": [
    "The release warns about risky code with no covering deep run and goes on",
    "The release runs the selected tests only",
    "The map parses and has no dead glob or filter"
   ],
   "out_of_scope": [
    "CI workflows",
    "A real release"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run scripts/release.sh for real"
   ]
  },
  "behavior_change": true
 },
 {
  "id": "dvs-5",
  "feature": "deep-verify-stage",
  "title": "Write the deep verify skill and change the rules",
  "lane": "high-risk",
  "role": "docs",
  "deps": [
   "dvs-3"
  ],
  "decisions": [
   "3e91b1dd-608d-4136-937a-b2b4bf9c8eb2",
   "09488a83-da3a-4edc-9607-1ac26cc09b8f",
   "c34b9bb9-b722-4965-ada4-8a1a2a03b7c6",
   "10fdb241-aad7-4c14-bcd4-50894ffb8ac0",
   "d45be5cc-9418-47cd-bfe0-395a65095fef",
   "8c32a518-a756-435b-bfec-c642abc614a1",
   "788ba520-7662-4caf-a4e3-68a67c815be9",
   "21d422f7-3485-4cb0-afd8-1e8468c133f1",
   "543c31bf-b453-4655-ac45-405afa7b791a"
  ],
  "files": [
   "skills/bee-deep-verify/SKILL.md",
   "skills/bee-deep-verify/CREATION-LOG.md",
   "packages/bee/LEADER.md",
   "packages/bee/playbooks/leader-detail.md",
   "skills/bee-planning/SKILL.md",
   "skills/bee-planning/references/cells.md",
   "skills/bee-swarming/SKILL.md",
   "skills/bee-swarming/references/execute.md",
   "skills/bee-swarming/references/swarming-reference.md",
   "skills/bee-hive/references/routing-and-contracts.md",
   "skills/bee-hive/references/gates-and-delegation.md",
   "skills/bee-tdd/SKILL.md",
   "skills/bee-herding/references/role-merge.md",
   "skills/bee-deploying/SKILL.md",
   "packages/bee-rs/crates/bee/tests/fixtures/skill-triggers.json",
   "packages/bee-rs/crates/bee/tests/verb_doctrine_home_allowlist.txt",
   "expertise/tests/patterns/proving-the-code-under-test-ran.md",
   "skills/bee-deep-verify/scripts/schedule.sh",
   "docs/history/codex-harness-hardening/release-manifest.json",
   "LEADER.md"
  ],
  "read_first": [
   "docs/history/deep-verify-stage/CONTEXT.md",
   "docs/history/deep-verify-stage/plan.md",
   "skills/bee-eval-upkeep/SKILL.md",
   "skills/bee-writing-skills/SKILL.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Write the skill bee-deep-verify on the model of bee-eval-upkeep: disable-model-invocation, outcomes clean, filed and blocked, and one bounded pass. The pass: read bee deep-verify range --json and take risk_first before the rest (add --risk for a short run on the risky code only); work in a fresh clone or worktree at the to commit and never in main; take the angles contracts, data loss and rollback, security, upgrade and migration, writes into other projects, races, and wrong or missing input; break each contract one time in the copy and see a test go red; reproduce each suspect fault with a real command; write one report under docs/history/deep-verify/<to-sha>.md in the main checkout; file one PBI for each fault with bee backlog pbi add, with the title prefix deep-verify, the severity and the commit, after a search for an item that already names it; send a serious fault to the project leader at once with waggledance mail; close with bee deep-verify record, then commit only the report, .bee/deep-verify.jsonl, .bee/audit.jsonl and .bee/backlog.jsonl on main, because an uncommitted row stops a release. The skill needs no session of the feature leader: a person or any bot can start it at any time. The bot fixes nothing and approves no gate. The mail of a serious fault asks the leader to tell the owner at once; with no waggledance, the skill names the fault in its final reply and in the item. Add scripts/schedule.sh: arguments project id, project root and extra dispatch flags; it runs bee upkeep due --kind deep --json, stops on exit 0, and on exit 10 runs exec waggledance dispatch --project <id> --leader <flags> --request-id deep-verify-<id>-<UTC date> --task \"/bee-deep-verify\". Show one cron line for it with --provider and --thinking. Say that each such run is a fresh agent, that the default turn limit is one hour, and that the slash command starts a run by hand. Then change the rules: affected tests before a merge and a release (D1, D2), one light tester for each feature with no breaking on purpose (D4), a tester never runs the full suite, no deep check before a release by default, the warning and risky code first (D6), deep faults before new work (D7), CI keeps the full suite, and a project sets test_impact only when its CI runs the full suite. In the root LEADER.md, section Release, say that the release does not wait for CI and Windows (D8), what the OK line means now, that a red run files a bug (D10), and what to do when a build fails. In expertise/tests/patterns/proving-the-code-under-test-ran.md, the advice to break the code on purpose now belongs to the deep stage and to the red-first proof of a bug fix. Change each place that states the old rule; find them with rg for full suite, tester cell and certifies. Keep every rule id. Follow bee-writing-skills for the new skill. Then run bee dev regen and keep only the tracked output that this change needs. Run bee dev release-manifest --write inside this cell and commit the manifest with it. In the root LEADER.md also state D11 and D12, and replace the build notes that ask for a private CARGO_TARGET_DIR with scripts/own-profile.sh, because the machine policy forbids to change that variable.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test skill_triggers --test verb_doctrine_home && .bee/bin/bee knowledge check && .bee/bin/bee dev release-manifest --check",
  "must_haves": {
   "why": "Agents follow the rule text, not the plan.",
   "truths": [
    "No rule text still demands a full local suite for each feature when a map exists",
    "The skill can run from a cold start by any bot",
    "Each rule id still exists"
   ],
   "out_of_scope": [
    "Rust source",
    "Knowledge concepts"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never activate a hub skill"
   ]
  },
  "behavior_change": true
 },
 {
  "id": "dvs-8",
  "feature": "deep-verify-stage",
  "title": "Release with no CI wait and no macOS wait",
  "lane": "high-risk",
  "role": "code",
  "deps": [
   "dvs-4"
  ],
  "decisions": [
   "8c32a518-a756-435b-bfec-c642abc614a1",
   "788ba520-7662-4caf-a4e3-68a67c815be9",
   "21d422f7-3485-4cb0-afd8-1e8468c133f1"
  ],
  "files": [
   "scripts/release.sh",
   "scripts/ci-result.sh",
   ".github/workflows/ci-result.yml",
   ".github/workflows/ci.yml",
   ".github/workflows/release-binaries.yml",
   "packages/bee-rs/crates/bee/tests/proof_gate.rs",
   "packages/bee-rs/crates/bee/tests/ci_result.rs",
   "scripts/publish-assets.sh",
   "packages/bee-rs/crates/bee/tests/publish_assets.rs"
  ],
  "read_first": [
   "docs/history/deep-verify-stage/CONTEXT.md",
   "docs/history/deep-verify-stage/plan.md",
   "docs/knowledge/areas/verify-pipeline/ci-check-release-and-merge-gate.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Build the contracts \"Release with no CI wait\", \"macOS files\" and \"CI result workflow\" of CONTEXT.md. In scripts/release.sh remove the CI wait loop and its two environment settings, keep the order push main, tag, push tag, and add the one read of the CI check verb after the file check. Update the header text of the script. The test that pins the order push main, ci check, tag changes with D8: it must now prove that no CI read stands between the push and the tag, that the wait for the publish job stays and does not wait for a Mac job, and that an unfinished run never prints as green. In release-binaries.yml keep three targets in the build job, create a draft, upload, check the three names and SHA256SUMS, then publish. Keep the three release states and the --latest rule of CONTEXT.md; a public release never gets a new SHA256SUMS or a new copy of a file that is there. Put the publish and the Mac upload steps in scripts/publish-assets.sh, so a test can run them with a fake gh. Add the Mac matrix job that needs publish, with fail-fast false, and uploads its checksum file and then its binary. In release.sh replace gh run watch with a poll of the publish job that has a time limit, and ends red when a counted build or publish job fails. Put the poll in a form that a test can run with a fake gh. Add ci-result.yml with permissions actions read, issues write and contents write, one concurrency group for each head branch, and a checkout of the default branch. Write scripts/ci-result.sh for bash with gh and jq only. Remove the old issue step and its permission from ci.yml, and touch nothing else in that file, because another job removes the OpenCode parts. tests/ci_result.rs runs the script with a fake gh on PATH for: red with tests, red with no test, timed out, the same fingerprint again, the same run id again, a closed issue, a normal push, green on a tag, cancelled, and a release that is not there yet (make the wait time a setting). A test pins the job names that the poll reads against the workflow file. Test the resume when the release is already public, an older tag that must not take Latest, and a Mac rerun after a half upload.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test ci_result && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test proof_gate && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test publish_assets",
  "must_haves": {
   "why": "The owner wants a release with no CI wait, and a bug when CI is red.",
   "truths": [
    "The release tags with no CI read before it",
    "The release output never shows an unfinished run as passed",
    "One set of failed tests has one open issue, with the version and the test names",
    "A failed build leaves the older release as Latest",
    "A release is public while both Mac jobs still wait for a runner",
    "A failed Mac build files a bug and leaves the release public",
    "A rerun never changes a public Linux or Windows file or SHA256SUMS",
    "A run for an older tag never takes Latest",
    "A resume ends green when the release is already complete"
   ],
   "out_of_scope": [
    "The OpenCode parts of the workflows",
    "The release gate of other projects",
    "A real release or a real issue"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run scripts/release.sh for real",
    "Never create a real GitHub issue or release"
   ]
  },
  "behavior_change": true
 },
 {
  "id": "dvs-7",
  "feature": "deep-verify-stage",
  "title": "Consolidate the knowledge and write the delivery",
  "lane": "high-risk",
  "role": "writer",
  "deps": [
   "dvs-1",
   "dvs-2",
   "dvs-3",
   "dvs-4",
   "dvs-5",
   "dvs-8",
   "dvs-9",
   "dvs-10"
  ],
  "decisions": [
   "3e91b1dd-608d-4136-937a-b2b4bf9c8eb2",
   "ba9ce6b8-bb7e-4ceb-9fe0-b47ace9f71ce",
   "eae6feb4-9085-43e2-a196-5ea35d267fdc",
   "09488a83-da3a-4edc-9607-1ac26cc09b8f",
   "c34b9bb9-b722-4965-ada4-8a1a2a03b7c6",
   "10fdb241-aad7-4c14-bcd4-50894ffb8ac0",
   "d45be5cc-9418-47cd-bfe0-395a65095fef",
   "8c32a518-a756-435b-bfec-c642abc614a1",
   "788ba520-7662-4caf-a4e3-68a67c815be9",
   "21d422f7-3485-4cb0-afd8-1e8468c133f1",
   "543c31bf-b453-4655-ac45-405afa7b791a"
  ],
  "files": [
   "docs/knowledge/**",
   "docs/history/deep-verify-stage/delivery.md"
  ],
  "read_first": [
   "docs/history/deep-verify-stage/CONTEXT.md",
   "docs/history/deep-verify-stage/plan.md",
   "docs/knowledge/areas/verify-pipeline/overview.md",
   "docs/knowledge/areas/doctrine-layer/per-task-route-tester-pairing-and-proof-floors.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Run bee knowledge consolidate --feature deep-verify-stage. Update the verify-pipeline, doctrine-layer, worktree-parallelism and workflow-state concepts that state the old rule, and add one concept for the deep stage: the two marks, why a hole does not move a mark, and why the map lives in the config. Never restate code. Write docs/history/deep-verify-stage/delivery.md with each changed concept, one line each, and the exact steps to set the schedule. Rewrite the release order part of ci-check-release-and-merge-gate.md for D8 and D10. Retire the pattern 20261218-a-release-tagged-while-required-ci-is-red-on-the-same-sha for this repo with the owner decision as the reason; keep its facts. Record D11, D12 and the reason for one build profile for each checkout. Name for the owner that each checkout keeps about 1 GB of build files that nothing deletes.",
  "verify": ".bee/bin/bee knowledge check",
  "must_haves": {
   "why": "A concept that lags the code misleads the next reader.",
   "truths": [
    "The concepts match the shipped behavior",
    "delivery.md names the schedule steps"
   ],
   "out_of_scope": [
    "Code",
    "Skills"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand"
   ]
  },
  "behavior_change": false
 },
 {
  "id": "dvs-6",
  "feature": "deep-verify-stage",
  "title": "Check the whole feature independently",
  "lane": "high-risk",
  "role": "test",
  "deps": [
   "dvs-1",
   "dvs-2",
   "dvs-3",
   "dvs-4",
   "dvs-5",
   "dvs-7",
   "dvs-8",
   "dvs-9",
   "dvs-10"
  ],
  "decisions": [
   "3e91b1dd-608d-4136-937a-b2b4bf9c8eb2",
   "ba9ce6b8-bb7e-4ceb-9fe0-b47ace9f71ce",
   "eae6feb4-9085-43e2-a196-5ea35d267fdc",
   "09488a83-da3a-4edc-9607-1ac26cc09b8f",
   "c34b9bb9-b722-4965-ada4-8a1a2a03b7c6",
   "10fdb241-aad7-4c14-bcd4-50894ffb8ac0",
   "d45be5cc-9418-47cd-bfe0-395a65095fef",
   "8c32a518-a756-435b-bfec-c642abc614a1",
   "788ba520-7662-4caf-a4e3-68a67c815be9",
   "21d422f7-3485-4cb0-afd8-1e8468c133f1"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/test_impact.rs",
   "packages/bee-rs/crates/bee/src/verbs/deep_verify.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/tests.rs",
   "packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs",
   "packages/bee-rs/crates/bee/tests/deep_verify_stage.rs",
   "docs/history/deep-verify-stage/reports/dvs-6.md",
   "packages/bee-rs/crates/bee/tests/merge_full_suite.rs"
  ],
  "read_first": [
   "docs/history/deep-verify-stage/CONTEXT.md",
   "docs/history/deep-verify-stage/plan.md",
   ".bee/verify/verify-app/SKILL.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "You did not write the code. Read CONTEXT.md and the commits of the other cells. Judge the tests that exist, then add only the missing cases, as unit tests in the listed test modules or in tests/deep_verify_stage.rs with the built binary. Cover: rename, delete and untracked files; a shared path with a mapped path; a malformed map; an unreadable base; a commit made before the run; a record for a smaller selection at the merge; each row of the marks table, with these orders: serious then clean all, clean risk then serious all, blocked, a hole, void, start with a risky commit after the tag, start --again after a rewritten history; a risky path at the release check with each release_gate value, with and without a baseline; risk_first after two releases with no deep run; a rewritten history; upkeep due with enabled false. Read the two workflows and scripts/ci-result.sh against D8 and D10. Drive the built binary in one throwaway repo through: start, a change, upkeep due, range, record, upkeep due again, check. Do not break product code on purpose. Do not run the full suite. Read the rule text against the binary: each command and flag that it names must exist. Write the commands and results to the report. Return [BLOCKED] with the red output for a fault; fix no product code. Check the installer on a simulated Mac: file there, file missing with cargo, file missing with no cargo, wrong checksum, and an older release with only SHA256SUMS. Check that two checkouts never run the test program of each other.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- test_impact deep_verify upkeep_group worktree && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test deep_verify_stage && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test merge_full_suite && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test ci_result",
  "must_haves": {
   "why": "The writer of the code does not certify it.",
   "truths": [
    "Each contract of CONTEXT.md has a test that names it",
    "The live run in a throwaway repo has its output in the report"
   ],
   "out_of_scope": [
    "Product code changes",
    "The full suite"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand"
   ]
  },
  "behavior_change": false
 }
]
```

## Test matrix

| Dimension | Probe | Pass when |
|---|---|---|
| Input | malformed map, unknown glob, empty command | full suite runs and the record names the reason |
| Timing | run after the commit | the committed files are still in the selection |
| State | blocked run, hole, two runs, serious fault | the marks are as CONTEXT.md states |
| Environment | no git, no tag, shallow clone | full suite for tests, a warning for the check, or exit 2 with before_release |
| Error cascade | base sha not reachable | never a pass |
| Compatibility | a record with no scope, a project with no map | the result is the same on main and on head |
| Data integrity | record called two times with one range | the mark does not move back |

## Open Questions

- The supervisor reported its reading of owner words 3 to the owner. A correction changes only the default of `release_gate`.

- Answered on 2026-12-24: an upgrade of all projects does not wait for green CI (D12).

## Out of scope

- The Windows CI time, the sandbox write to `.bee/mailbox`, a release of this job, and any waggledance code.
