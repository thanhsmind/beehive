---
artifact_contract: bee-plan/v2
mode: high-risk
---

# Plan: risk-based-verification

## Summary

A test record and a cell run name the content that ran, and the merge door and the cap read them. The worker prompt allows a useful unit test, gives the small scope rule and names the matching feature page. bee lists build folders by owner. One opt-in kind of upkeep folds verification faults into causes, and only later evidence closes a cause.

Mode: `high-risk` — 4 risk flags: audit-security, public-contracts, covered-contract-change, multi-domain
Playbook: skills/bee-planning/playbooks/feature/feature.md
Why this is the least workflow that protects the work: the change decides what counts as proof, so one independent tester attacks it, and no second review wave runs (decision H1).

## Requirements (from CONTEXT.md)

- D1 (`55ca2f16-a04b-47bc-a00f-88b2f133c594`): see CONTEXT.md.
- D2 (`ccae2988-d0ae-4b1b-93db-a5fe9d12b3c8`): see CONTEXT.md.
- D3 (`3d698a12-df24-4a7d-9b23-d6be2f006e68`): see CONTEXT.md.
- D4 (`b2261f97-ad91-4f4f-89bf-52aa868679ce`): see CONTEXT.md.
- D5 (`8730817d-786a-4763-92d6-9f17af975168`): see CONTEXT.md.
- D6 (`c9d8ecd5-9222-49f6-a4be-7d0d64d6a346`): see CONTEXT.md.
- D7 (`de263e5c-0a55-4b33-bf65-7ddeffb5b698`): see CONTEXT.md.
- D8 (`351835fd-1231-40ce-bce1-219428597eb2`): see CONTEXT.md.
- D9 (`862cd727-0dde-4031-8285-bce9526186de`): see CONTEXT.md.

## Load-bearing claims

Each label is `read`: the file was open at that line.

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The zero-test check covers the affected scope only | read | packages/bee-rs/crates/bee/src/verbs/test_runner.rs:618 | `&& matches!(scope, RecordScope::Affected { .. })` |
| 2 | The merge door compares commits | read | packages/bee-rs/crates/bee/src/verbs/worktree/full_suite.rs:157 | `match changed_between(main_root, head, worktree_head) {` |
| 3 | A cap checks the shape of the proof only | read | packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs:474 | `pub(crate) fn parse_tests_proof_for(s: &str, verify: &str) -> Option<(String, String, String)> {` |
| 4 | The worker prompt forbids a new test | read | packages/bee/prompts/worker-cell.md:25 | `- Add no tests, quotas or E2E files unless the user or a project rule asks; never weaken existing checks; report missing evidence.` |
| 5 | The owner file of a build folder is written after the build | read | scripts/own-profile.sh:126 | `> "$target/$profile/checkout-path"` |
| 6 | The due list is one fixed array | read | packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs:40 | `const ALL_KINDS: [Kind; 5] = [Kind::Knowledge, Kind::FixAt, Kind::Curator, Kind::Eval, Kind::Ci];` |
| 7 | The v3.8 reader takes its store as an argument | read | packages/bee-rs/crates/bee/src/verbs/session_learning/sources.rs:596 | `pub(super) fn gather(main: &Path, feature: &str, store: &Store, max_bytes: usize) -> Gathered {` |
| 8 | The round fold reads the records that exist | read | packages/bee-rs/crates/bee/src/herding/rounds.rs:236 | `pub(crate) fn read_rows(root: &Path, cell_id: &str) -> Vec<RoundRow> {` |

## Discovery

The audit run-9ef3dc1ba0bcd943 read the code against the RFC. Its facts are in CONTEXT.md. No outside library is added.

## Approach

architect skipped: the data shapes are fixed by the four contracts of CONTEXT.md and named again in each cell, and the repo has each pattern (the test record, the session learning store, the prune outcome). tutorial skipped: the callers are `bee test`, `bee cells finish` and `bee upkeep due`, and each contract gives its page.

Choices made:
- The content identity is a git tree from a temporary index. Git already knows which files changed, so a run hashes only those. A hash of our own was dropped.
- The cell run has its own file for each cell. A shared record was dropped, because parallel workers replace it.
- Upkeep lives in the session learning module. A new queue or a second reader was dropped.

Throughput checkpoint:
- Blocking first steps: none; each anchor is read.
- Independent workstreams: rbv-1 and rbv-4 run together, then rbv-2, then rbv-3 and rbv-5 run together.
- Shared mutable state: none is added inside the program. Cell runs are one file for each cell, and the upkeep state is one atomic file with a revision. `handlers.rs` is shared by rbv-1 and rbv-4; the catalog payload is shared by rbv-4, rbv-2, rbv-5 and rbv-6, which run one after the other.
- Smallest safe decomposition: seven code cells (rbv-9 came after the first listing missed the worker folders), one tester, one writer.

Waves: rbv-1 with rbv-4; rbv-2 with rbv-9; rbv-3 with rbv-5; rbv-6; rbv-8; rbv-7.

## Smallest check

Start with the smallest scope that keeps the condition that causes the fault. Widen only by the missing factor, when the check did not prove the required behavior.

| Surface | Start with | Widen when |
|---|---|---|
| Installer | a made folder with the files of the case | the fault needs a real upgrade or a real host |
| Worktree | a small repository that also tracks `.bee/cells/` | the fault needs two live checkouts or a merge |
| CLI | the real command on made data, with exit code and output | the fault needs state that other commands write |
| Resume and dispatch | two real callers at the same time | the fault needs a real transport or a restart |
| Parser | a unit test in memory with the real bad input | the fault is in how the text reaches the parser |
| UI | one action in the running app | the fault needs a second view, a size or a slow network |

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
   "reason": "rbv-1 to rbv-6 change the program and its guidance."
  },
  {
   "stage": "independent-test",
   "classification": "required",
   "role": "test",
   "reason": "rbv-7 checks the feature with no shared context."
  },
  {
   "stage": "documentation",
   "classification": "required",
   "role": "writer",
   "reason": "rbv-8 records the behavior."
  },
  {
   "stage": "no-read",
   "classification": "not-applicable",
   "role": "read",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-docs",
   "classification": "not-applicable",
   "role": "docs",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-deploy",
   "classification": "not-applicable",
   "role": "deploy",
   "reason": "No job of this feature needs this role."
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
   "reason": "No job of this feature needs this role."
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
   "stage": "no-hat-facts-gaps",
   "classification": "not-applicable",
   "role": "hat-facts-gaps",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-risks",
   "classification": "not-applicable",
   "role": "hat-risks",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-value",
   "classification": "not-applicable",
   "role": "hat-value",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-alternatives",
   "classification": "not-applicable",
   "role": "hat-alternatives",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-user-impact",
   "classification": "not-applicable",
   "role": "hat-user-impact",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-design",
   "classification": "not-applicable",
   "role": "design",
   "reason": "No job of this feature needs this role."
  }
 ]
}
```

## Risk map

| Component | Risk | Reason | Lands in | Proof |
|---|---|---|---|---|
| The merge door refuses good work | HIGH | the one fact: tested content that is committed without a change has the same tree | rbv-1 | a run on uncommitted content, a commit, then an accepted verdict |
| The merge door accepts old content | HIGH | the one fact: the tree holds staged, unstaged and untracked files | rbv-1, rbv-7 | the same HEAD with two diffs |
| The cap blocks workers that share a worktree | HIGH | the one fact: only the files of the cell are compared | rbv-2, rbv-7 | two workers in one worktree |
| Old cells cannot close | MEDIUM | the one fact: only a new cap reads the record | rbv-2 | a cell capped before the change closes |
| Upkeep loses evidence | MEDIUM | the one fact: marks move in the same atomic save as the causes | rbv-5, rbv-7 | a stopped model turn, then a second run |
| Upkeep grows a backlog | MEDIUM | the one fact: a waiting cause stops the reading | rbv-5 | no model call while a cause waits |
| A build folder in use is called gone | MEDIUM | the one fact: the owner path must be absent and the hash must fit | rbv-4 | the state table on made folders |

## Shape

| Phase | What changes | Why now | Demo | Unlocks |
|---|---|---|---|---|
| 1 | The test record, the merge door, the build folders | wrong evidence comes first | two diffs on one HEAD | phase 2 |
| 2 | The cell run, the cap, the guidance | the prompt names the new command | a cap with no run is refused | phase 3 |
| 3 | Upkeep with its causes | it reads the records of phases 1 and 2 | `bee upkeep verification run` | phase 4 |
| 4 | The check, the pages, one real background run | the proof and the record | the report | — |

One slice.

## Test matrix

| Case | Expected | Cells |
|---|---|---|
| One HEAD, two uncommitted diffs | the first record does not prove the second | rbv-1 |
| A run with zero tests, a pass that the worker wrote | not accepted | rbv-1, rbv-2 |
| The program of another checkout | the record is not used | rbv-1, rbv-2 |
| A new session asks for a cell prompt | the small scope rule, unit tests allowed, at most one page path | rbv-3 |
| A source that grows, fails or is read again | nothing lost, nothing twice, other work goes on | rbv-5 |
| No new source | no model call, no proposal | rbv-5, rbv-6 |
| Many sessions with one cause | one cause and one change at the source | rbv-5, rbv-6 |
| A build folder in use or unclear | kept and not counted as reclaimable | rbv-4 |

After the cells the leader runs `bee test --affected --base main` with the built program, one real background upkeep run with its start and end rows, and one repair of a confirmed cause at its source.

## Rollback

`verification_upkeep.enabled` set to false stops upkeep. `--full-suite-waiver` passes the merge door with a reason. A revert of the merge commit removes the rest; the new record fields are ignored by older programs.

## Cells — current slice (preview)

```json
[
 {
  "id": "rbv-1",
  "feature": "risk-based-verification",
  "title": "Name the content that ran in the test record and check it at the merge door",
  "lane": "high-risk",
  "role": "code",
  "deps": [],
  "decisions": [
   "ccae2988-d0ae-4b1b-93db-a5fe9d12b3c8",
   "b2261f97-ad91-4f4f-89bf-52aa868679ce"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/test_inputs.rs",
   "packages/bee-rs/crates/bee/src/verbs/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/test_runner.rs",
   "packages/bee-rs/crates/bee/src/verbs/test_impact.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/full_suite.rs"
  ],
  "read_first": [
   "docs/history/risk-based-verification/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/test_runner.rs",
   "packages/bee-rs/crates/bee/src/verbs/test_impact.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/full_suite.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Build contract:rbv-test-record of CONTEXT.md exactly. Put the shared parts in the new verbs/test_inputs.rs: a pure is_input(path, impact) that is the only rule for an input path, a content_tree(root) that makes the git tree through a temporary index file, and a changed_inputs(root, tree_a, tree_b) that lists input paths which differ or are gone. full_suite.rs uses the same is_input in place of its own is_bookkeeping rule. Place the temporary index file inside the git dir of the checkout or .bee/tmp and remove that one file after use, also on failure. Do not hash files yourself and do not touch the real index. Ignored files stay out, except that a config or input path that git ignores and that the contract names is reported as unknown, which makes the record not proven. Apply the zero-test check to every scope, and keep it silent for output with no test count. Keep all existing fields and refusal codes; each new refusal uses an existing WORKTREE_MERGE_FULL_SUITE_ code and a FIX that names the command to run. When check() cannot read HEAD or the demand, it now refuses with the same waiver, and only a merge with no test command stays exempt. Tests: small unit tests in the changed file are allowed (D1); write only those that protect a listed truth, prefer pure functions, and give each a name that holds the word of the verify filter. First show one red on the present code. Run clippy one time at the end with -- -D warnings.",
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- test_inputs",
  "must_haves": {
   "why": "A run on uncommitted content counts today for the commit under it, so a wrong green can pass the merge door.",
   "truths": [
    "The same HEAD with two different uncommitted diffs gives two content trees, and the record of the first does not prove the second",
    "Tested uncommitted content that is then committed without a change stays proven",
    "A tracked input that changes or is gone during the run makes the record not green",
    "A full or declared run that ran zero tests is not green",
    "A record of another checkout, an old record without the new fields, and an unreadable tree ask for a new run",
    "A change of a prompt that the program compiles in makes the record old; a change of a file in docs/ does not"
   ],
   "out_of_scope": [
    "bee test --cell",
    "The cap of a cell"
   ],
   "prohibitions": [
    "No code comments in any language",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run the full suite",
    "No build folder, worktree or cache deleted",
    "No change to a gate, a guard limit, the tester rule or the attempt budget beyond the contract"
   ]
  },
  "behavior_change": true
 },
 {
  "id": "rbv-4",
  "feature": "risk-based-verification",
  "title": "List build folders by owner and name the one a closed checkout leaves",
  "lane": "high-risk",
  "role": "code",
  "deps": [],
  "decisions": [
   "de263e5c-0a55-4b33-bf65-7ddeffb5b698",
   "ccda818d-0048-46e6-a0c5-d46030080ca0"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/worktree/caches.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/handlers.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/merge.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/prune.rs",
   "packages/bee-rs/crates/bee/src/router.rs",
   "packages/bee-rs/crates/bee/src/catalog.rs",
   "scripts/own-profile.sh",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "packages/bee-rs/crates/bee/tests/verb_doctrine_home_allowlist.txt"
  ],
  "read_first": [
   "docs/history/risk-based-verification/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/worktree/prune.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/merge.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/mod.rs",
   "scripts/own-profile.sh"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Build contract:rbv-build-caches of CONTEXT.md exactly. Data shape in the new verbs/worktree/caches.rs: an enum State {Active, Gone, Unknown(reason)}, a struct Folder (path, owner, state, files, bytes) and a pure classify(name, owner_text, facts) where facts are values read one time at the edge. Resolve the target folder from CARGO_TARGET_DIR, else from cargo metadata --no-deps; when neither is readable say so and exit 0 with an empty list. Wire bee worktree caches [--json] the way bee worktree prune is wired, with its catalog row, and regenerate with the program of this worktree. A lock counts as open only when it can be seen; when /proc cannot be read, the lock state is unknown and the folder stays listed by its other facts with the field lock_known false. In the cleanup of a merge and in the prune outcome add one line and one JSON field for the left folder, and compute it before the checkout goes away. In scripts/own-profile.sh write checkout-path before the build starts (make the profile folder when it is absent) and keep the write after the build. Never delete or move a folder, also not in a test: a test makes its own folders in a temp dir and leaves them to the temp dir guard. Coordination: rbv-1 edits verbs/worktree/handlers.rs at the merge door at the same time; keep your edit there small, or do without it. Tests: small unit tests in the changed file are allowed (D1); write only those that protect a listed truth, prefer pure functions, and give each a name that holds the word of the verify filter. First show one red on the present code. Run clippy one time at the end with -- -D warnings.",
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- build_caches",
  "must_haves": {
   "why": "Orphan folders grow because nothing names them when a checkout closes.",
   "truths": [
    "A folder whose owner path exists is active",
    "A folder inside this repository whose owner path is gone and whose hash fits is gone",
    "No owner file, a wrong hash, a link or an owner outside the repository is unknown and never counts as reclaimable",
    "A cleanup names the folder and its bytes and the folder is still there after it",
    "A build that fails leaves checkout-path"
   ],
   "out_of_scope": [
    "Deletion of any folder",
    "A new config key"
   ],
   "prohibitions": [
    "No code comments in any language",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run the full suite",
    "No build folder, worktree or cache deleted",
    "No change to a gate, a guard limit, the tester rule or the attempt budget beyond the contract"
   ]
  },
  "behavior_change": true
 },
 {
  "id": "rbv-2",
  "feature": "risk-based-verification",
  "title": "Record the run of a cell verify and make the cap read it",
  "lane": "high-risk",
  "role": "code",
  "deps": [
   "rbv-1",
   "rbv-4"
  ],
  "decisions": [
   "3d698a12-df24-4a7d-9b23-d6be2f006e68",
   "b2261f97-ad91-4f4f-89bf-52aa868679ce",
   "65457e11-3fef-4788-8726-dc684566c40a",
   "609286ee-d1cf-463b-b17b-ee713c194b65"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/test_runner.rs",
   "packages/bee-rs/crates/bee/src/verbs/test_inputs.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/cell_run.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/proof.rs",
   "packages/bee-rs/crates/bee/src/hooks/worker_guard.rs",
   "packages/bee-rs/crates/bee/src/catalog.rs",
   "packages/bee-rs/crates/bee/src/router.rs",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "packages/bee-rs/crates/bee/tests/verb_doctrine_home_allowlist.txt"
  ],
  "read_first": [
   "docs/history/risk-based-verification/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/test_inputs.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/proof.rs",
   "packages/bee-rs/crates/bee/src/hooks/worker_guard.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Build contract:rbv-cell-run of CONTEXT.md exactly. Data shape first, in the new verbs/cells/cell_run.rs: a struct CellRun with the contract fields, a pure judge(run, verify, checkout, committed_files_equal) that returns accepted or one named reason, and one reader and one atomic writer. Reuse the spawn, excerpt and zero-test code of test_runner.rs; do not copy it. Every path that caps with green:unit or green:red-first goes through judge: cells finish, cells cap, and --from-job; find each of them by reading the callers of parse_report_flag and of the cap writer. Each refusal names the reason and FIX: bee test --cell <id>. Check green:live paths with the evidence_bases that exist; an http URL stays legal. In the worker guard permit bee test --cell for the cell of the job and keep the refusal of the full suite; a cell verify that is itself the full suite stays refused. An already capped cell is never judged again, and bee close reads old caps as before. Tests: small unit tests in the changed file are allowed (D1); write only those that protect a listed truth, prefer pure functions, and give each a name that holds the word of the verify filter. First show one red on the present code. Run clippy one time at the end with -- -D warnings. Add the field target_dir to both the test record and the cell run, as CONTEXT.md says.",
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- cell_run",
  "must_haves": {
   "why": "A worker can write pass and the cap believes it.",
   "truths": [
    "A cap with green:unit and no run record is refused and names bee test --cell",
    "A record with another command, another checkout, a red result, zero tests or changed cell files is refused with its reason",
    "A true record lets the cap pass and the cap stores proof_run",
    "green:live with a path that does not exist or is empty is refused",
    "An edit of another worker outside the files of the cell does not void the record",
    "A cell capped before this change still reads as capped and can close"
   ],
   "out_of_scope": [
    "Judging old caps again",
    "A storage of whole output logs"
   ],
   "prohibitions": [
    "No code comments in any language",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run the full suite",
    "No build folder, worktree or cache deleted",
    "No change to a gate, a guard limit, the tester rule or the attempt budget beyond the contract"
   ]
  },
  "behavior_change": true
 },
 {
  "id": "rbv-3",
  "feature": "risk-based-verification",
  "title": "Bring the small scope rule, unit tests and the feature page to the worker",
  "lane": "high-risk",
  "role": "code",
  "deps": [
   "rbv-2"
  ],
  "decisions": [
   "55ca2f16-a04b-47bc-a00f-88b2f133c594",
   "3d698a12-df24-4a7d-9b23-d6be2f006e68",
   "8730817d-786a-4763-92d6-9f17af975168",
   "c9d8ecd5-9222-49f6-a4be-7d0d64d6a346",
   "65457e11-3fef-4788-8726-dc684566c40a"
  ],
  "files": [
   "packages/bee/prompts/worker-cell.md",
   ".bee/bin/prompts/worker-cell.md",
   "packages/bee/prompts/reviewer.md",
   "expertise/behavior-acceptance.md",
   ".bee/expertise/behavior-acceptance.md",
   "expertise/tests.md",
   ".bee/expertise/tests.md",
   "skills/bee-planning/SKILL.md",
   ".claude/skills/bee-planning/SKILL.md",
   ".agents/skills/bee-planning/SKILL.md",
   "skills/bee-planning/references/cells.md",
   ".claude/skills/bee-planning/references/cells.md",
   ".agents/skills/bee-planning/references/cells.md",
   "skills/bee-swarming/references/worker-details.md",
   ".claude/skills/bee-swarming/references/worker-details.md",
   ".agents/skills/bee-swarming/references/worker-details.md",
   "skills/bee-tdd/SKILL.md",
   ".claude/skills/bee-tdd/SKILL.md",
   ".agents/skills/bee-tdd/SKILL.md",
   "packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/feature_page.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/mod.rs",
   "docs/knowledge/areas/verify-pipeline/overview.md",
   "docs/history/codex-harness-hardening/release-manifest.json"
  ],
  "read_first": [
   "docs/history/risk-based-verification/CONTEXT.md",
   "packages/bee/prompts/worker-cell.md",
   "expertise/behavior-acceptance.md",
   "expertise/tests.md",
   "packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs",
   ".bee/verify/verify-app/features/README.md"
  ],
  "affects_skills": [
   "skills/bee-planning/SKILL.md",
   "skills/bee-planning/references/cells.md",
   "skills/bee-swarming/references/worker-details.md",
   "skills/bee-tdd/SKILL.md"
  ],
  "affects_specs": [],
  "action": "Four parts, by contract of D1, D3, D5 and D6 of CONTEXT.md. (1) Unit tests: change the active guidance that forbids a new test to one rule: a test that protects a behavior worth keeping is allowed, most of all a unit test of pure logic in memory; no change must add one; no quota, stress test, restored old test or new test layer unless the user or a project rule asks. Search packages/bee/prompts, expertise, skills and docs/knowledge/areas for each active sentence that says otherwise and change only those; history and decisions stay. (2) Small scope: put this rule in the home expertise/behavior-acceptance.md, section Three times to verify, with the table of six surfaces from plan.md section Smallest check, and one line in the worker prompt that gives the rule: start with the smallest scope that keeps the condition that causes the fault, and widen only by the factor that is missing when the check did not prove the required behavior. (3) Proof: the prompt tells each worker to run bee test --cell <id> before it reports green:unit or green:red-first. The tester text says to write the risks from the request and the diff before it reads the implementer report, allows each check again, and no longer orders bee test --affected inside a cell when the guard refuses it: the leader runs that one time before the merge. In the rendered tester prompt the block of upstream reports comes after the tester block, with one line that says to read it after the risk list; the implementer prompt keeps its order. (4) Feature page: a pure match in the new drivers/feature_page.rs that takes the titles and ids of .bee/verify/verify-app/features/README.md and the page names, plus the title, action, files and verify of the cell, and returns at most one page; a page matches when a command name of the page (two words after bee) is in the cell text or a page names a path of the cell; a tie or no match returns none. prepare adds one line: the page path, and that the code and a real run win over a page that differs, which the worker then reports in found. Only the path is added, never the content. Keep vendored copies byte-equal by running dev regen with the program you build from this worktree (this worktree has no .bee/bin/bee), check with git status that it changed only files of this worktree, and edit the source file, not the copy. Tests: small unit tests in the changed file are allowed (D1); write only those that protect a listed truth, prefer pure functions, and give each a name that holds the word of the verify filter. First show one red on the present code. Run clippy one time at the end with -- -D warnings.",
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- feature_page && bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- dev release-manifest --check",
  "must_haves": {
   "why": "The prompt forbids the unit test that the owner allows and never names the recipe that exists.",
   "truths": [
    "No active guidance forbids a valuable unit test, and none asks for one per change",
    "A rendered implementer prompt holds the small scope rule and bee test --cell",
    "A rendered tester prompt puts the risk list before the upstream reports",
    "A cell about worktrees gets the worktree page, a cell that matches no page gets no line, and no prompt holds the content of a page"
   ],
   "out_of_scope": [
    "A new skill",
    "The text of feature pages",
    "Restored old tests"
   ],
   "prohibitions": [
    "No code comments in any language",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run the full suite",
    "No build folder, worktree or cache deleted",
    "No change to a gate, a guard limit, the tester rule or the attempt budget beyond the contract"
   ]
  },
  "behavior_change": true,
  "regen_obligation_ack": "The verify runs the same check with the program of this worktree, because .bee/bin/bee is absent there."
 },
 {
  "id": "rbv-5",
  "feature": "risk-based-verification",
  "title": "Read new verification evidence one time and keep causes, not tickets",
  "lane": "high-risk",
  "role": "code",
  "deps": [
   "rbv-2",
   "rbv-4",
   "rbv-9"
  ],
  "decisions": [
   "351835fd-1231-40ce-bce1-219428597eb2",
   "862cd727-0dde-4031-8285-bce9526186de",
   "db2e507d-59fa-47d1-add0-7013ce94fe81"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/session_learning/verification.rs",
   "packages/bee-rs/crates/bee/src/verbs/session_learning/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/session_learning/store.rs",
   "packages/bee-rs/crates/bee/src/verbs/session_learning/sources.rs",
   "packages/bee-rs/crates/bee/src/verbs/session_learning/claims.rs",
   "packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs",
   "packages/bee-rs/crates/bee/src/herding/rounds.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/caches.rs",
   "packages/bee-rs/crates/bee/src/verbs/fix_at.rs",
   "packages/bee-rs/crates/bee/src/catalog.rs",
   "packages/bee-rs/crates/bee/src/router.rs",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "packages/bee-rs/crates/bee/tests/verb_doctrine_home_allowlist.txt"
  ],
  "read_first": [
   "docs/history/risk-based-verification/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/session_learning/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/session_learning/sources.rs",
   "packages/bee-rs/crates/bee/src/verbs/session_learning/store.rs",
   "packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs",
   "packages/bee-rs/crates/bee/src/herding/rounds.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Build the config, run, packet, claim, store and never parts of contract:rbv-verification-upkeep of CONTEXT.md exactly, as the new module verbs/session_learning/verification.rs, so it can call the v3.8 reader directly. Data shape first: an enum CauseState {Confirmed, Fixed, Checked}, a struct Cause (id, locus, kind, title, behavior_kept, refuter, evidence, needs, question, state, fix_commit, check), a struct State (schema, revision, marks by feature, causes, runs) and an enum Next {Repair(cause), Nothing, Read(feature)}. Pure functions: next(state, facts), check_claims(items, packet, facts) and merge(state, accepted). The model turn is the one that session learning already uses, through the same dispatch door and filter; take the prompt text in this module. Wire bee upkeep verification run and bee upkeep verification status; the cell after this one adds the due row and the two state verbs. Write state one time at the start (a started row, with no mark moved) and one time at the end, each a short lock; never hold the lock across the model turn. A newer revision at the end means another run was faster: keep its state, save nothing, and say so. Two runs on the same evidence give the same causes. A test uses a fake model turn through the seam the module already has for its tests, or a small trait that you add. Tests: small unit tests in the changed file are allowed (D1); write only those that protect a listed truth, prefer pure functions, and give each a name that holds the word of the verify filter. First show one red on the present code. Run clippy one time at the end with -- -D warnings. Also correct the catalog text of worktree caches: it now reads the siblings of the target folder.",
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- verification_upkeep",
  "must_haves": {
   "why": "Repeated verification faults are found again in each session and only pile up as reports.",
   "truths": [
    "No new evidence gives zero model calls and zero writes",
    "A confirmed code cause stops the reading and prints its repair order with zero model calls",
    "Appended, failed and repeated reads lose nothing and add no second cause",
    "Five sessions with one locus give one cause",
    "A claim with a wrong quote, an unknown path or one source only is refused and only counted",
    "A failed or interrupted model turn moves no mark, and the next run reads the same evidence",
    "No lock file exists while the model turn runs",
    "No write to the backlog, the capture queue, the deferred queue or docs/knowledge"
   ],
   "out_of_scope": [
    "The due row and the state verbs",
    "A schedule",
    "The dispatch of a repair"
   ],
   "prohibitions": [
    "No code comments in any language",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run the full suite",
    "No build folder, worktree or cache deleted",
    "No change to a gate, a guard limit, the tester rule or the attempt budget beyond the contract"
   ]
  },
  "behavior_change": true
 },
 {
  "id": "rbv-6",
  "feature": "risk-based-verification",
  "title": "Make verification upkeep a due kind and let only evidence close a cause",
  "lane": "high-risk",
  "role": "code",
  "deps": [
   "rbv-5"
  ],
  "decisions": [
   "351835fd-1231-40ce-bce1-219428597eb2",
   "862cd727-0dde-4031-8285-bce9526186de",
   "db2e507d-59fa-47d1-add0-7013ce94fe81"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/session_learning/verification.rs",
   "packages/bee-rs/crates/bee/src/verbs/session_learning/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs",
   "packages/bee-rs/crates/bee/src/verbs/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/feature_group.rs",
   "packages/bee-rs/crates/bee/src/catalog.rs",
   "packages/bee-rs/crates/bee/src/router.rs",
   "docs/config-reference.md",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "packages/bee-rs/crates/bee/tests/verb_doctrine_home_allowlist.txt"
  ],
  "read_first": [
   "docs/history/risk-based-verification/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/session_learning/verification.rs",
   "packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs",
   "packages/bee-rs/crates/bee/src/verbs/session_learning/mod.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Build the due and states parts of contract:rbv-verification-upkeep of CONTEXT.md exactly. Add the kind verification to the plain list of bee upkeep due: not present when verification_upkeep.enabled is not true, due for one of the three reasons of the contract with that reason in the text, and the invoke bee upkeep verification run. Due reads state and file sizes only and calls no model. Add bee upkeep verification fixed --cause <id> --commit <sha>: the commit exists and touches the locus path, else a refusal with a FIX. Add bee upkeep verification checked --cause <id> --job <job> --held yes|no --note <text>: the fix commit is reachable from main, and the job started after that commit landed, has ended and belongs to this repository; --held no opens the cause again and keeps the history of the try. An owner cause gets its state by the same verbs. Nothing in cells finish, cells cap, close, worktree merge or a hook calls this module; prove it with a search in your report. Document the config keys in docs/config-reference.md with the default off and the way to switch off. Tests: small unit tests in the changed file are allowed (D1); write only those that protect a listed truth, prefer pure functions, and give each a name that holds the word of the verify filter. First show one red on the present code. Run clippy one time at the end with -- -D warnings. The states part of CONTEXT.md now also says when new evidence opens a cause again and that a run prints the check order of a fixed cause: build both, in merge and in run of verification.rs. A comparable job is one of this repository that ended after the fix landed in main and whose cell shares a path, a verify command or a role with a job of the evidence of the cause; say this rule in the help text.",
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- verification_due",
  "must_haves": {
   "why": "The leader needs one switch and one due row that the existing schedule can use, and a report must never count as a repair.",
   "truths": [
    "With the switch absent or false the kind is not present and bee upkeep due behaves as before",
    "With nothing new the kind is not due",
    "A cause is checked only with a fix commit in main and an ended job that started after it",
    "fixed with a commit that does not touch the locus is refused",
    "--held no makes the cause confirmed again",
    "New evidence dated after the repair landed opens a fixed or checked cause again; older evidence does not"
   ],
   "out_of_scope": [
    "A change to waggledance or its config",
    "Switching the kind on in this repository"
   ],
   "prohibitions": [
    "No code comments in any language",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run the full suite",
    "No build folder, worktree or cache deleted",
    "No change to a gate, a guard limit, the tester rule or the attempt budget beyond the contract"
   ]
  },
  "behavior_change": true
 },
 {
  "id": "rbv-7",
  "feature": "risk-based-verification",
  "title": "Check the four contracts on the built program",
  "lane": "high-risk",
  "role": "test",
  "deps": [
   "rbv-1",
   "rbv-2",
   "rbv-3",
   "rbv-4",
   "rbv-5",
   "rbv-6",
   "rbv-8",
   "rbv-9",
   "rbv-10",
   "rbv-11",
   "rbv-12",
   "rbv-13",
   "rbv-14"
  ],
  "decisions": [
   "55ca2f16-a04b-47bc-a00f-88b2f133c594",
   "ccae2988-d0ae-4b1b-93db-a5fe9d12b3c8",
   "3d698a12-df24-4a7d-9b23-d6be2f006e68",
   "b2261f97-ad91-4f4f-89bf-52aa868679ce",
   "8730817d-786a-4763-92d6-9f17af975168",
   "c9d8ecd5-9222-49f6-a4be-7d0d64d6a346",
   "de263e5c-0a55-4b33-bf65-7ddeffb5b698",
   "351835fd-1231-40ce-bce1-219428597eb2",
   "862cd727-0dde-4031-8285-bce9526186de",
   "609286ee-d1cf-463b-b17b-ee713c194b65",
   "65457e11-3fef-4788-8726-dc684566c40a",
   "d6feb8bb-10ad-47fc-ab66-dcc13db42870",
   "db2e507d-59fa-47d1-add0-7013ce94fe81",
   "f344cb57-be09-48b1-b9da-6d55c18e8ca6"
  ],
  "files": [
   "docs/history/risk-based-verification/reports/rbv-7.md",
   "docs/history/risk-based-verification/evidence/rbv-7-runs.md"
  ],
  "read_first": [
   "docs/history/risk-based-verification/CONTEXT.md",
   "docs/history/risk-based-verification/plan.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "You did not write the code. Write your risk list and cases from CONTEXT.md, the Test matrix of plan.md and the diff against main before you read a report of an implementer; commit that list first or put its time in the report. Build the program of this checkout one time. Use one throwaway repository that control-bee launch makes, and keep its use small. Run each row of the Test matrix with the real program, and save the commands and short outputs in the evidence file. Include attacks: the same HEAD with two uncommitted diffs, a commit of tested content, a prompt file changed after the run, a run of another checkout, a cap with green:unit and no run, a hand-written run record, a feature with two workers in one worktree, an upkeep run that is stopped in the model turn. State plainly that a local file can be forged by a worker with shell access when that is true. Then the paper check of section 3 of the PRD: take five to ten past bugs of this repository from docs/knowledge/patterns, git log and capped cells, and for each write the condition that caused it, the smallest check that keeps it, and whether the six-row table would have picked a check that misses it. Read the pages that rbv-8 changed against the program and name each sentence that is not true. Repair no product code. Never run the full suite, no second clone, no load test. Commit the report. Also check the sync door repair of rbv-12 with two cells in one worktree, and that a worker brief made by the built program allows bee test --cell.",
  "verify": "bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- upkeep verification status --json",
  "must_haves": {
   "why": "The writer of the code must not be the one who says it works.",
   "truths": [
    "Each row of the Test matrix has a command, a result and a verdict",
    "Each wrong or unproven row is named",
    "The paper check holds five to ten real past bugs with their source"
   ],
   "out_of_scope": [
    "A repair of the code"
   ],
   "prohibitions": [
    "No code comments in any language",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run the full suite",
    "No build folder, worktree or cache deleted",
    "No change to a gate, a guard limit, the tester rule or the attempt budget beyond the contract"
   ]
  },
  "behavior_change": false
 },
 {
  "id": "rbv-8",
  "feature": "risk-based-verification",
  "title": "Record the behavior in the knowledge pages",
  "lane": "high-risk",
  "role": "writer",
  "deps": [
   "rbv-1",
   "rbv-2",
   "rbv-3",
   "rbv-4",
   "rbv-5",
   "rbv-6",
   "rbv-9",
   "rbv-10",
   "rbv-11"
  ],
  "decisions": [
   "55ca2f16-a04b-47bc-a00f-88b2f133c594",
   "ccae2988-d0ae-4b1b-93db-a5fe9d12b3c8",
   "3d698a12-df24-4a7d-9b23-d6be2f006e68",
   "b2261f97-ad91-4f4f-89bf-52aa868679ce",
   "8730817d-786a-4763-92d6-9f17af975168",
   "c9d8ecd5-9222-49f6-a4be-7d0d64d6a346",
   "de263e5c-0a55-4b33-bf65-7ddeffb5b698",
   "351835fd-1231-40ce-bce1-219428597eb2",
   "862cd727-0dde-4031-8285-bce9526186de"
  ],
  "files": [
   "docs/knowledge/areas/verify-pipeline/overview.md",
   "docs/knowledge/areas/verify-pipeline/what-a-test-record-proves.md",
   "docs/knowledge/areas/okf-profile/overview.md",
   "docs/knowledge/areas/worktree-parallelism/pruning-dead-worktrees.md",
   "docs/knowledge/index.md"
  ],
  "read_first": [
   "docs/history/risk-based-verification/CONTEXT.md",
   "docs/history/risk-based-verification/plan.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Write for a reader who was not here. Bring the knowledge pages in line with the program: what a test record and a cell run prove and do not prove, the three states of a build folder, and verification upkeep with its switch, its states and its failure behavior. Use bee knowledge consolidate for the pages where it applies, and regenerate the index with the bee verb. Name the limits: what a local record cannot prove, and that the kind is off by default. Read the program for each sentence and claim nothing that it does not do. Simplified English, no code comments.",
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test pointer_integrity --test knowledge_ratchet --test repository_text_rules",
  "must_haves": {
   "why": "The next session needs the rule, not this conversation.",
   "truths": [
    "Each page matches the program of this branch",
    "The pages name what a record does not prove"
   ],
   "out_of_scope": [
    "A change of the program"
   ],
   "prohibitions": [
    "No code comments in any language",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run the full suite",
    "No build folder, worktree or cache deleted",
    "No change to a gate, a guard limit, the tester rule or the attempt budget beyond the contract"
   ]
  },
  "behavior_change": false
 },
 {
  "id": "rbv-9",
  "feature": "risk-based-verification",
  "title": "List the build folders of workers beside the main one",
  "lane": "high-risk",
  "role": "code",
  "deps": [
   "rbv-4"
  ],
  "decisions": [
   "de263e5c-0a55-4b33-bf65-7ddeffb5b698",
   "d6feb8bb-10ad-47fc-ab66-dcc13db42870"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/worktree/caches.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/merge.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/prune.rs"
  ],
  "read_first": [
   "docs/history/risk-based-verification/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/worktree/caches.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Bring verbs/worktree/caches.rs in line with the changed section rbv-build-caches of CONTEXT.md: the siblings of CARGO_TARGET_DIR, the field target on each row, the note, and a cleanup that can name more than one left folder. Keep classify as it is. One function gives the list of places for both the listing and the cleanup. Read the owner file before you measure a sibling folder, so that a folder of another project is never walked or named. When the JSON field of the cleanup becomes a list, name it left_build_folders and change both callers. Then run the built program on the real host folders, read-only, and report the totals for each state and the time it took. Delete nothing. Keep the two present tests true, and add one small test for a sibling inside and a sibling outside the repository, with build_caches in its name. Run clippy one time with -- -D warnings.",
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- build_caches",
  "must_haves": {
   "why": "The first listing misses most of the folders that workers leave on this host.",
   "truths": [
    "A worker folder beside the main target folder is listed with its owner and state",
    "A folder of another project is neither walked nor named",
    "A cleanup names each folder that the closed checkout leaves"
   ],
   "out_of_scope": [
    "Deletion of any folder",
    "A new config key"
   ],
   "prohibitions": [
    "No code comments in any language",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run the full suite",
    "No build folder, worktree or cache deleted",
    "No change to a gate, a guard limit, the tester rule or the attempt budget beyond the contract"
   ]
  },
  "behavior_change": true
 },
 {
  "id": "rbv-10",
  "feature": "risk-based-verification",
  "title": "Keep a project that ignores its bee config able to prove its content",
  "lane": "high-risk",
  "role": "code",
  "deps": [
   "rbv-2"
  ],
  "decisions": [
   "ccae2988-d0ae-4b1b-93db-a5fe9d12b3c8",
   "609286ee-d1cf-463b-b17b-ee713c194b65",
   "65457e11-3fef-4788-8726-dc684566c40a"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/test_inputs.rs",
   "packages/bee-rs/crates/bee/src/verbs/test_runner.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/full_suite.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/cell_run.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs"
  ],
  "read_first": [
   "docs/history/risk-based-verification/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/test_inputs.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/cell_run.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Build the part Ignored files of contract:rbv-test-record of CONTEXT.md. Today content_tree in verbs/test_inputs.rs fails when git ignores .bee/config.json or any file under .bee/verify, so each record of such a project is unproven and its merge needs a waiver. Give the content one small type that holds the tree and the optional hash of an ignored config, and let the record, the merge door and the cell run use it, so no caller handles the hash alone. Use git hash-object for the hash. Replace the test that expects the refusal by one that shows the new rule: this contract change is the named decision for it. Names hold the word ignored_config. First show one red. Run clippy one time with -- -D warnings. Also close one gap in cells/cell_run.rs: committed_files_equal accepts an empty file list and trusts a short one. Compare the listed files together with the input paths that the trailer commit changed; with no trailer commit and no listed file, refuse with a reason. Show it with one small test.",
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- ignored_config",
  "must_haves": {
   "why": "A project that ignores its bee config would need a waiver for each merge.",
   "truths": [
    "With an ignored bee config a green run proves its content",
    "A change of the ignored config after the run asks for a new run",
    "An ignored scratch file under .bee/verify does not void a record",
    "A cap with an empty or short file list is still compared with the files of its trailer commit"
   ],
   "out_of_scope": [
    "A change of the gitignore block"
   ],
   "prohibitions": [
    "No code comments in any language",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run the full suite",
    "No build folder, worktree or cache deleted",
    "No change to a gate, a guard limit, the tester rule or the attempt budget beyond the contract"
   ]
  },
  "behavior_change": true
 },
 {
  "id": "rbv-11",
  "feature": "risk-based-verification",
  "title": "Let a herded worker run the cell check that its cap needs",
  "lane": "high-risk",
  "role": "code",
  "deps": [
   "rbv-3",
   "rbv-2"
  ],
  "decisions": [
   "55ca2f16-a04b-47bc-a00f-88b2f133c594",
   "3d698a12-df24-4a7d-9b23-d6be2f006e68",
   "65457e11-3fef-4788-8726-dc684566c40a"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/herding/mailbox.rs",
   "packages/bee-rs/crates/bee/src/herding/run.rs",
   "skills/bee-principle-red-before-green/SKILL.md",
   ".claude/skills/bee-principle-red-before-green/SKILL.md",
   ".agents/skills/bee-principle-red-before-green/SKILL.md",
   ".claude-plugin/skills/bee-principle-red-before-green/SKILL.md",
   ".codex-plugin/skills/bee-principle-red-before-green/SKILL.md",
   ".claude/skills/.bee-render.json",
   ".agents/skills/.bee-render.json",
   ".claude-plugin/skills/.bee-render.json",
   ".codex-plugin/skills/.bee-render.json",
   "docs/history/codex-harness-hardening/release-manifest.json",
   ".bee/onboarding.json"
  ],
  "read_first": [
   "docs/history/risk-based-verification/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/herding/mailbox.rs",
   "packages/bee/prompts/worker-cell.md"
  ],
  "affects_skills": [
   "skills/bee-principle-red-before-green/SKILL.md"
  ],
  "affects_specs": [],
  "action": "The brief of a herding job (herding/mailbox.rs, near line 431 and the bee_commands text near line 533) bars each bee command but notify and principle show, while the worker prompt and the cap now ask for bee test --cell. For a job that has a cell id, add that one command to the allowed list, with the program path that works from the worktree: the .bee/bin/bee of the control root, because a worktree has none. A job with no cell keeps the old text. Read how the worker guard and the other texts of the brief name the path, and use the same source. Say in the brief that the command writes one run record and that this is allowed beside the mailbox files. Check in herding/run.rs that the settle after a run tells the leader the same command when the cap refuses for a missing record; change it only when it does not. Then correct one sentence of skills/bee-principle-red-before-green/SKILL.md, which still allows a new test only when no path exists or someone asks: say it as expertise/tests.md says it. Run dev regen with the program you build from this worktree, and check with git status that it changed only files of this worktree. Another worker edits verbs/session_learning at the same time: never stage its files. Names of new tests hold cell_check_command. Run clippy one time with -- -D warnings.",
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- cell_check_command && bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- dev release-manifest --check",
  "must_haves": {
   "why": "A worker that is told to run the check and barred from it can never cap its cell.",
   "truths": [
    "The brief of a job with a cell allows bee test --cell for that cell, with a path that exists",
    "The brief of a job with no cell is unchanged",
    "No active skill sentence forbids a test that protects a behavior"
   ],
   "out_of_scope": [
    "Any other bee command for a worker"
   ],
   "prohibitions": [
    "No code comments in any language",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run the full suite",
    "No build folder, worktree or cache deleted",
    "No change to a gate, a guard limit, the tester rule or the attempt budget beyond the contract"
   ]
  },
  "behavior_change": true,
  "regen_obligation_ack": "The verify runs the same check with the program of this worktree, because .bee/bin/bee is absent there."
 },
 {
  "id": "rbv-12",
  "feature": "risk-based-verification",
  "title": "Judge a cap by the commits of its own cell",
  "lane": "high-risk",
  "role": "code",
  "deps": [
   "rbv-2"
  ],
  "decisions": [
   "862cd727-0dde-4031-8285-bce9526186de",
   "f344cb57-be09-48b1-b9da-6d55c18e8ca6"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs"
  ],
  "read_first": [
   "docs/history/risk-based-verification/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/sync_door.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Repair cause UC-527e129372 at its source. In cap_cell_with_origin of cells/handlers_close.rs the sync door fills touched_set from head_commit_numstat(&history_root), the HEAD commit of the shared worktree, so a cell is refused for the files of another cell that committed later. Take the files from the commits that carry the trailer of this cell instead; cell_commit_files of finish_support.rs reads them already, so reuse it and add no second reader. The listed files still count. A cell with no commit of its own is judged on its listed files. Do not loosen a check of sync_door.rs. Read the other caller of head_commit_numstat: it already asks for the trailer on HEAD; leave it. Show one red first: two cells in one repository, the second commits after the first, and the cap of the first is refused for a file of the second. The name of the test holds own_commit. Another worker edits docs/knowledge at the same time: never stage its files. Run clippy one time with -- -D warnings.",
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- own_commit",
  "must_haves": {
   "why": "Each wave of parallel cells pays for wrong refusals with a sync-ack that hides the true ones.",
   "truths": [
    "A later commit of another cell does not refuse a cap",
    "A file of an own commit that the cap does not list is still judged",
    "A cell with no commit is judged on its listed files"
   ],
   "out_of_scope": [
    "A change of the rules in sync_door.rs"
   ],
   "prohibitions": [
    "No code comments in any language",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run the full suite",
    "No build folder, worktree or cache deleted",
    "No change to a gate, a guard limit, the tester rule or the attempt budget beyond the contract"
   ]
  },
  "behavior_change": true
 },
 {
  "id": "rbv-13",
  "feature": "risk-based-verification",
  "title": "Keep the build folder in the test record and correct two stale pages",
  "lane": "high-risk",
  "role": "code",
  "deps": [
   "rbv-10",
   "rbv-8"
  ],
  "decisions": [
   "ccae2988-d0ae-4b1b-93db-a5fe9d12b3c8",
   "609286ee-d1cf-463b-b17b-ee713c194b65"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/test_runner.rs",
   "docs/knowledge/areas/verify-pipeline/overview.md",
   "docs/knowledge/areas/verify-pipeline/ci-check-release-and-merge-gate.md",
   "docs/knowledge/areas/workflow-state/session-learning.md"
  ],
  "read_first": [
   "docs/history/risk-based-verification/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/test_runner.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/cell_run.rs",
   "packages/bee-rs/crates/bee/src/verbs/session_learning/verification.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Three gaps that rbv-8 found. (1) contract:rbv-test-record asks for the field target_dir in the record of bee test, and only the cell run has it: add it in run_recorded of verbs/test_runner.rs, from the same source as cells/cell_run.rs, and correct the sentence in verify-pipeline/overview.md that says the test record does not keep it. (2) ci-check-release-and-merge-gate.md still says that an ignored config or verify file makes a record prove nothing; since rbv-10 an ignored config is held by its hash and an ignored file under .bee/verify counts for nothing. (3) workflow-state/session-learning.md still says that new evidence never opens a fixed or checked cause again; merge in session_learning/verification.rs does it for evidence dated after the repair landed. Put the check of the new field in a test that exists for the record, or in one small test, with record_target in its name. Another worker edits verbs/cells at the same time: never stage its files. Run clippy one time with -- -D warnings.",
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- record_target",
  "must_haves": {
   "why": "A page or a contract that the program does not follow misleads the next session.",
   "truths": [
    "The test record holds target_dir, null when the variable is absent",
    "The three pages match the program"
   ],
   "out_of_scope": [
    "A judgment on target_dir"
   ],
   "prohibitions": [
    "No code comments in any language",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run the full suite",
    "No build folder, worktree or cache deleted",
    "No change to a gate, a guard limit, the tester rule or the attempt budget beyond the contract"
   ]
  },
  "behavior_change": true
 },
 {
  "id": "rbv-14",
  "feature": "risk-based-verification",
  "title": "Read the changed words of the own commits in the freshness check",
  "lane": "high-risk",
  "role": "code",
  "deps": [
   "rbv-12"
  ],
  "decisions": [
   "862cd727-0dde-4031-8285-bce9526186de",
   "f344cb57-be09-48b1-b9da-6d55c18e8ca6"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/cells/sync_door.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/leader_check.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs"
  ],
  "read_first": [
   "docs/history/risk-based-verification/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/cells/sync_door.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/leader_check.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Finish the repair of cause UC-527e129372. freshness_refusal in cells/sync_door.rs takes the changed words from HEAD^..HEAD. When another cell committed later, the words are those of that cell: a page that the own change made suspect is missed, or a page is blamed for words of the other cell. Take the words of each commit that carries the trailer of this cell (its parent to the commit) and join them. Use the one reader of trailer commits that cells/leader_check.rs has; when it must give the hashes too, split it, do not copy it. A cell with no own commit gives no words, as today for an unreadable diff. Keep every other rule and text of the door. Show one red first: a cell whose own commit changes a name that a page cites, then a later commit of another cell, and the cap still names the page. The name of the test holds own_words. Run clippy one time with -- -D warnings.",
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- own_words",
  "must_haves": {
   "why": "Each wave of parallel cells pays for wrong refusals with a sync-ack that hides the true ones.",
   "truths": [
    "A page that the own commit made suspect is named after a later commit of another cell",
    "Words of another cell never make a page suspect for this cell"
   ],
   "out_of_scope": [
    "A change of the grade rules"
   ],
   "prohibitions": [
    "No code comments in any language",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run the full suite",
    "No build folder, worktree or cache deleted",
    "No change to a gate, a guard limit, the tester rule or the attempt budget beyond the contract"
   ]
  },
  "behavior_change": true
 },
 {
  "id": "rbv-15",
  "feature": "risk-based-verification",
  "title": "Compare the files of every commit of a cell and correct what the tester found",
  "lane": "high-risk",
  "role": "code",
  "deps": [
   "rbv-14",
   "rbv-10"
  ],
  "decisions": [
   "3d698a12-df24-4a7d-9b23-d6be2f006e68",
   "c9d8ecd5-9222-49f6-a4be-7d0d64d6a346",
   "65457e11-3fef-4788-8726-dc684566c40a"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/cells/cell_run.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/leader_check.rs",
   "docs/knowledge/areas/verify-pipeline/overview.md",
   "docs/knowledge/areas/okf-profile/overview.md",
   ".bee/verify/verify-app/features/cells-and-proof.md",
   "expertise/behavior-acceptance.md",
   ".bee/expertise/behavior-acceptance.md",
   "docs/history/codex-harness-hardening/release-manifest.json",
   ".bee/onboarding.json"
  ],
  "read_first": [
   "docs/history/risk-based-verification/CONTEXT.md",
   "docs/history/risk-based-verification/reports/rbv-7.md",
   "packages/bee-rs/crates/bee/src/verbs/cells/cell_run.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/leader_check.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Repair finding F1 of docs/history/risk-based-verification/reports/rbv-7.md. committed_files_equal in cells/cell_run.rs takes one commit from commit_with_trailer, so a file of an older commit of the same cell hides behind a short list. Compare the listed files together with the input paths of every commit that cell_commits of cells/leader_check.rs returns, all against the newest of them; keep the refusal for no listed file and no commit. First show the red of F1 in a test whose name holds every_commit. Then correct the two sentences of verify-pipeline/overview.md and the one of okf-profile/overview.md that the report names under The pages, and the recipe .bee/verify/verify-app/features/cells-and-proof.md lines 88 and 109, which cap green:unit with no bee test --cell before it; keep the recipe small. Last, the paper check of that report: below the table of Small scope first in expertise/behavior-acceptance.md add one sentence that the caller is part of the condition, so keep the same stdin, environment variables, ignore rules and parallel threads when the fault can depend on them. Run dev regen with the program you build from this worktree and check with git status that it changed only files of this worktree. Run clippy one time with -- -D warnings.",
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- every_commit && bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- dev release-manifest --check",
  "must_haves": {
   "why": "A cell with a second round could claim a pass on a file that never ran.",
   "truths": [
    "With two commits of one cell a short list is refused and the refusal names the untested file",
    "A cell whose tested content equals its newest commit still caps",
    "The recipe and the three sentences match the program"
   ],
   "out_of_scope": [
    "A signature on the records"
   ],
   "prohibitions": [
    "No code comments in any language",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run the full suite",
    "No build folder, worktree or cache deleted",
    "No change to a gate, a guard limit, the tester rule or the attempt budget beyond the contract"
   ]
  },
  "behavior_change": true,
  "regen_obligation_ack": "The verify runs the same check with the program of this worktree, because .bee/bin/bee is absent there."
 },
 {
  "id": "rbv-16",
  "feature": "risk-based-verification",
  "title": "Check the repair of F1 on the built program",
  "lane": "high-risk",
  "role": "test",
  "deps": [
   "rbv-15"
  ],
  "decisions": [
   "3d698a12-df24-4a7d-9b23-d6be2f006e68",
   "65457e11-3fef-4788-8726-dc684566c40a"
  ],
  "files": [
   "docs/history/risk-based-verification/reports/rbv-16.md",
   "docs/history/risk-based-verification/evidence/rbv-16-runs.md"
  ],
  "read_first": [
   "docs/history/risk-based-verification/CONTEXT.md",
   "docs/history/risk-based-verification/reports/rbv-7.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "You did not write the code. Check only the repair of F1 and what it touches. Build the program of this checkout one time and use one throwaway repository of control-bee launch. Repeat the steps of F1 in reports/rbv-7.md and show the refusal that names the file. Then the opposite: two commits of one cell, bee test --cell after the second, a short list, and the cap passes. Then a cell with one commit, and two cells in one worktree where the other commits later. Follow the corrected recipe .bee/verify/verify-app/features/cells-and-proof.md at the changed lines and say if it works as written. Read the corrected sentences against the program. Run nothing else again. Write the report and the commands with their outputs, and commit them. Never run the full suite.",
  "verify": "bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- test --help",
  "must_haves": {
   "why": "The repair of a rejected point needs a tester that did not write it.",
   "truths": [
    "F1 is refused on the built program and the refusal names the file",
    "A true record with two commits caps",
    "The corrected recipe works as written, or the report names the line that does not"
   ],
   "out_of_scope": [
    "A repair of the code",
    "The rest of the Test matrix"
   ],
   "prohibitions": [
    "No code comments in any language",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run the full suite",
    "No build folder, worktree or cache deleted",
    "No change to a gate, a guard limit, the tester rule or the attempt budget beyond the contract"
   ]
  },
  "behavior_change": false
 },
 {
  "id": "rbv-17",
  "feature": "risk-based-verification",
  "title": "Repair the drive script that stops before the cap and the merge close",
  "lane": "high-risk",
  "role": "test",
  "deps": [
   "rbv-16"
  ],
  "decisions": [
   "3d698a12-df24-4a7d-9b23-d6be2f006e68",
   "862cd727-0dde-4031-8285-bce9526186de",
   "65457e11-3fef-4788-8726-dc684566c40a"
  ],
  "files": [
   ".bee/verify/verify-app/control-bee",
   ".claude/skills/verify-app/control-bee",
   ".agents/skills/verify-app/control-bee",
   ".bee/verify/verify-app/features/cells-and-proof.md",
   ".bee/verify/verify-app/features/feature-gates.md",
   ".bee/verify/verify-app/features/worktree-and-close.md",
   ".claude/skills/verify-app/features/cells-and-proof.md",
   ".claude/skills/verify-app/features/feature-gates.md",
   ".claude/skills/verify-app/features/worktree-and-close.md",
   ".agents/skills/verify-app/features/cells-and-proof.md",
   ".agents/skills/verify-app/features/feature-gates.md",
   ".agents/skills/verify-app/features/worktree-and-close.md"
  ],
  "read_first": [
   "docs/history/risk-based-verification/CONTEXT.md",
   ".bee/verify/verify-app/control-bee"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "This cell repairs a check, no product code. control-bee drive --full fails at three features, on main and on this branch in the same way: feature-gates, cells-and-proof and worktree-and-close. Cause, read from the saved outputs: bee gate --merge now runs the preview again and adds the cells of the packet, so the step that expects a refusal for an old preview passes, and the step that adds demo-note-1 by hand is refused as a duplicate. The script then never reaches the cap and the close. Repair the script at these steps so that it checks the behavior the program has now: read docs/knowledge/areas/workflow-state/gates.md for what the gate promises, and keep each other assertion. After that the caps of green:live name an evidence directory, which the cap now refuses: name a file with content. Add one cap of green:unit to cells-and-proof: refused with no run record, then bee test --cell, then capped. Do not weaken an assertion to get a green; name each one that you change and why in the report of the job. Correct the same sentences in the three feature pages when they are wrong, also the green:live line of the self-cap step that names no evidence. Keep the copies equal with dev regen of the program built from this worktree, and check with git status that only files of this worktree changed. Use VERIFY_HOME inside .bee/tmp of this worktree. Run drive --full and report its lines.",
  "verify": "bash .bee/verify/verify-app/control-bee build && VERIFY_HOME=\"$PWD/.bee/tmp/vh-rbv-17\" bash .bee/verify/verify-app/control-bee drive --full",
  "must_haves": {
   "why": "A drive that stops early hides the cap and the merge from each later check.",
   "truths": [
    "drive --full prints no FAIL line on this branch",
    "A cap of green:unit with no run record is refused in the drive, and it caps after bee test --cell",
    "Each changed assertion is named with its reason"
   ],
   "out_of_scope": [
    "A change of the program",
    "New drive features"
   ],
   "prohibitions": [
    "No code comments in any language",
    "No assertion weakened or removed without a named decision",
    "No bee state edited by hand",
    "Never run the full suite",
    "No build folder, worktree or cache deleted",
    "No change to a gate, a guard limit, the tester rule or the attempt budget beyond the contract"
   ]
  },
  "behavior_change": false
 }
]
```
