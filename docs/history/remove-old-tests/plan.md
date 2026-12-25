---
artifact_contract: bee-plan/v2
mode: high-risk
---

# Plan: Remove the old tests

## Summary

The owner orders that all unit tests and ordinary integration tests go. Today 7691 tests stand in the tree. First, core journeys through the real program take over the behaviors that can lose files, leak a secret or land bad work. Then one commit removes the old tests. Then a separate tester measures what the remaining checks still catch. Nothing lands in main before the owner reads that measure.

Mode: `high-risk` — 5 risk flags: covered-contract-change, audit-security, data-model, public-contracts, multi-domain.
Playbook: skills/bee-planning/playbooks/refactor/refactor.md.
architect skipped: no new shape; code only goes away.

## Requirements

| Decision | Cells |
|---|---|
| D1 unit tests go | rot-2 |
| D2 integration tests go | rot-2 |
| D3 contract tests stay | rot-2, rot-4 |
| D4 static rules stay | rot-2, rot-4 |
| D5 core journeys first | rot-1, rot-5, rot-6, rot-9, rot-10 |
| D6 the product acts the same | rot-2, rot-4 |
| D7 no workflow file changes | rot-2 |
| D8 the owner sees the loss before the merge | rot-3, rot-4 |
| D9 one commit to undo | rot-2 |
| D10 the acceptance journeys leave | rot-7, rot-8 |

## Load-bearing claims

A `read` row quotes the line at its anchor.

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | Test helpers load behind a test flag, so they go with the tests. | read | packages/bee-rs/crates/bee/src/main.rs:42 | mod test_support; |
| 2 | One fixture is product data and must stay. | read | packages/bee-rs/crates/bee/src/verbs/report_context.rs:386 | include_str!("../../tests/fixtures/preamble_probes.json") |
| 3 | CI calls the whole cargo test set, so it runs what remains with no workflow change. | read | .github/workflows/ci.yml:88 | cargo test --release --no-fail-fast --manifest-path packages/bee-rs/Cargo.toml |
| 4 | The release runs the affected tests of the config, so the config must name the core journeys. | read | scripts/release.sh:348 | bee test --affected --committed --base |

## Discovery

- 6896 tests are inside source files and 795 in `tests/` folders. 226 files hold a test flag.
- `.bee/verify/verify-app` and `.bee/verify/acceptance` already drive the real program in throwaway projects.
- The conversion table of behavior-acceptance has no replacement proof for almost all groups.
- A few product functions differ between test and product builds. The product side stays.

## Approach

Replacement first, removal second, measure third. The removal is one commit, so one revert undoes it. Rejected: removal with no replacement, because PRD P0-04 keeps an old check until a proof takes its place. Rejected: a change of the CI files, because the owner has not approved the switch.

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
   "reason": "rot-2 removes the tests."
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
   "reason": "rot-1 and rot-5 write the core journeys, rot-6 measures them, rot-7 and rot-8 end the acceptance journeys, rot-9 and rot-10 add the missing checks, rot-4 proves the result."
  },
  {
   "stage": "rules-and-records",
   "classification": "required",
   "role": "docs",
   "reason": "rot-3 repairs the documents."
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
   "stage": "no-writer",
   "classification": "not-applicable",
   "role": "writer",
   "reason": "rot-3 writes the records."
  }
 ]
}
```

## Risk map

| Component | Risk | Reason | Lands in | Proof needed |
|---|---|---|---|---|
| A guard fails and nobody sees it | HIGH | the one fact: K1 drives the guard through the hook entry | rot-1 | seeded fault per case |
| Product code goes with the tests | HIGH | the one fact: old and new program are compared on the same commands | rot-2, rot-4 | comparison and journeys |
| Code for Windows breaks unseen | HIGH | the one fact: a local Linux build does not compile it | rot-2, rot-4 | a search over all cfg code; real CI on a branch push before the merge, which needs the owner |
| Quiet loss of cover | HIGH | the one fact: the same faults run against the old and the new checks | rot-6, rot-4 | one row for each fault |

## Shape

Epic map: replacement (rot-1, rot-5), first measure (rot-6), end of the acceptance journeys (rot-7, rot-8), missing checks (rot-9, rot-10), removal (rot-2), records (rot-3), last measure (rot-4). One slice.

## Cells (current slice)

```json
[
 {
  "id": "rot-1",
  "feature": "remove-old-tests",
  "title": "Write the core runner and the journeys for guards, merges, worktrees and cells",
  "lane": "high-risk",
  "role": "test",
  "deps": [],
  "decisions": [
   "3c8f8828-7c4e-4b4f-82e8-2a6530303b1b"
  ],
  "files": [
   ".bee/verify/core/run-core",
   ".bee/verify/core/lib.sh",
   ".bee/verify/core/README.md",
   ".bee/verify/core/cases/K1*",
   ".bee/verify/core/cases/K2*",
   ".bee/verify/core/cases/K3*",
   ".bee/verify/core/cases/K4*",
   ".gitignore"
  ],
  "read_first": [
   "docs/history/remove-old-tests/CONTEXT.md",
   "docs/history/remove-old-tests/plan.md",
   ".bee/verify/verify-app/SKILL.md",
   ".bee/verify/verify-app/control-bee",
   ".bee/verify/acceptance/README.md",
   ".bee/verify/acceptance/lib.sh",
   "docs/history/behavior-acceptance/reports/conversion-table.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-prove-it-works"
  ],
  "regen_obligation_ack": "wave-barrier",
  "judge_obligation_ack": "the leader records a judge verdict",
  "action": "Write `run-core (--bee <binary> | --build) --out <dir> [--only <ids>]`. It runs cases side by side, at most as many as half the cores, and ends in about one minute. Layout, fixed for both writers: each case is one executable file `.bee/verify/core/cases/<id>-<name>.py` or `.sh`. It gets CORE_BEE (the program), CORE_OUT (its own empty folder), CORE_REPO and CORE_RESULTS, and it appends one JSON line `{case, outcome, expected, actual, evidence, reproduce}`. `run-core` finds the files by their names, so no list is edited. Drive the real program through the entry of the user: the CLI, a hook event on stdin, or the installer. Call no internal function. Port the scenarios of the black-box tests in crates/bee/tests that already drive the real program, and call the matching drives of control-bee where they exist; write new ones only for gaps. Use a new global config folder and a throwaway project for each case. Never touch the real ones. Each case also has an allowed side, so that a program that refuses everything fails. Prove each case: seed one fault in the product code of a scratch clone under .bee/tmp, and show that the case fails. Cases: (K1) guards. Feed the existing refusal and bypass spellings of the write guard as rows of data through the hook entry: a read of a secret-shaped file, a write outside the project, a direct edit of a store file, a recursive delete, an outward push from a worktree. Add the refusals of the worker guard, the model guard and the supply-chain guard, and the same events through the pi and agy adapters when they run with no live agent. (K2) a merge lands the exact content; it is refused with a dirty tree, a missing test record and a pending gate, and then no file is lost and main does not move. (K3) a live or dirty worktree is not removed by prune or cleanup. (K4) two processes that claim one cell at the same time give one owner; a cap with a red or no proof is refused; two writers of one store lose no line. The README lists for each case the seeded fault, the result, what it does not cover and if it can run on Windows.",
  "verify": "bash .bee/verify/core/run-core --build --only K1,K2,K3,K4 --out .bee/tmp/rot-1-core",
  "must_haves": {
   "why": "The old tests may go only when the behaviors that can hurt a user have a proof that does not depend on them.",
   "truths": [
    "K1 to K4 pass on the present program",
    "K1 to K4 each fail on a seeded fault",
    "No case calls an internal function"
   ],
   "artifacts": [
    {
     "path": ".bee/verify/core/run-core",
     "substantive": "complete, no stub"
    }
   ],
   "key_links": [],
   "out_of_scope": [
    "Removal of a test"
   ],
   "prohibitions": [
    "No code comments",
    "No bee state edited by hand",
    "No push, no release, no change of a CI workflow",
    "No change of product behavior"
   ]
  },
  "behavior_change": false
 },
 {
  "id": "rot-5",
  "feature": "remove-old-tests",
  "title": "Write the core journeys for install, gates, test records, CI states and secrets",
  "lane": "high-risk",
  "role": "test",
  "deps": [],
  "decisions": [
   "3c8f8828-7c4e-4b4f-82e8-2a6530303b1b"
  ],
  "files": [
   ".bee/verify/core/cases/K5*",
   ".bee/verify/core/cases/K6*",
   ".bee/verify/core/cases/K7*",
   ".bee/verify/core/cases/K8*",
   ".bee/verify/core/cases/K10*",
   ".bee/verify/core/README-install-and-gates.md"
  ],
  "read_first": [
   "docs/history/remove-old-tests/CONTEXT.md",
   "docs/history/remove-old-tests/plan.md",
   ".bee/verify/verify-app/SKILL.md",
   ".bee/verify/verify-app/control-bee",
   ".bee/verify/acceptance/README.md",
   ".bee/verify/acceptance/lib.sh",
   "docs/history/behavior-acceptance/reports/conversion-table.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-prove-it-works"
  ],
  "regen_obligation_ack": "wave-barrier",
  "judge_obligation_ack": "the leader records a judge verdict",
  "action": "Another worker writes run-core and K1 to K4 at the same time. Do not touch those files; run your case files by hand with the variables until run-core exists. Layout, fixed for both writers: each case is one executable file `.bee/verify/core/cases/<id>-<name>.py` or `.sh`. It gets CORE_BEE (the program), CORE_OUT (its own empty folder), CORE_REPO and CORE_RESULTS, and it appends one JSON line `{case, outcome, expected, actual, evidence, reproduce}`. `run-core` finds the files by their names, so no list is edited. Drive the real program through the entry of the user: the CLI, a hook event on stdin, or the installer. Call no internal function. Port the scenarios of the black-box tests in crates/bee/tests that already drive the real program, and call the matching drives of control-bee where they exist; write new ones only for gaps. Use a new global config folder and a throwaway project for each case. Never touch the real ones. Each case also has an allowed side, so that a program that refuses everything fails. Prove each case: seed one fault in the product code of a scratch clone under .bee/tmp, and show that the case fails. Cases: (K5) onboard and upgrade keep the files and the edits of the user, a second run changes nothing, and a broken download or a wrong checksum installs nothing. (K6) an approval by the agent does not count as an approval of the user, and a claim before the gate is refused. (K7) `bee test` records red as red, and a change cannot narrow its own proof. (K8) only the CI states that the acceptance journeys do not cover, through a fake gh. (K10) a secret-shaped text is removed from the decision, backlog and mailbox stores, and the rest of the row comes back as written. The README lists for each case the seeded fault, the result, what it does not cover and if it can run on Windows.",
  "verify": "for f in .bee/verify/core/cases/K5* .bee/verify/core/cases/K6* .bee/verify/core/cases/K7* .bee/verify/core/cases/K8* .bee/verify/core/cases/K10*; do test -x \"$f\" || exit 1; done",
  "must_haves": {
   "why": "The old tests may go only when the behaviors that can hurt a user have a proof that does not depend on them.",
   "truths": [
    "K5, K6, K7, K8 and K10 pass on the present program",
    "Each one fails on a seeded fault",
    "No case calls an internal function"
   ],
   "artifacts": [
    {
     "path": ".bee/verify/core/cases/K5*",
     "substantive": "complete, no stub"
    }
   ],
   "key_links": [],
   "out_of_scope": [
    "Removal of a test"
   ],
   "prohibitions": [
    "No code comments",
    "No bee state edited by hand",
    "No push, no release, no change of a CI workflow",
    "No change of product behavior"
   ]
  },
  "behavior_change": false
 },
 {
  "id": "rot-6",
  "feature": "remove-old-tests",
  "title": "Measure the core journeys with faults before anything is removed",
  "lane": "high-risk",
  "role": "test",
  "deps": [
   "rot-1",
   "rot-5"
  ],
  "decisions": [
   "3c8f8828-7c4e-4b4f-82e8-2a6530303b1b"
  ],
  "files": [
   "docs/history/remove-old-tests/reports/faults-before.md",
   ".bee/spikes/remove-old-tests/faults/**"
  ],
  "read_first": [
   "docs/history/remove-old-tests/CONTEXT.md",
   "docs/history/remove-old-tests/plan.md",
   ".bee/verify/core/README.md",
   ".bee/verify/core/README-install-and-gates.md",
   "docs/history/behavior-acceptance/reports/conversion-table.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-prove-it-works"
  ],
  "regen_obligation_ack": "wave-barrier",
  "judge_obligation_ack": "the leader records a judge verdict",
  "action": "You wrote none of the cases. For each `high` row of the conversion table choose at least one realistic fault in product code that could hurt a user, and store each as a patch file. In scratch clones under .bee/tmp, at most three builds at once, run for each fault the core journeys that can see it, and only the old tests of the faulted module. The acceptance journeys are not run. Write one row per fault: group, harm for the user, caught by the old tests, caught by the core journeys, caught by a check that stays. Do not add the rows into one rate. Name each serious miss as `add a case` with the scenario in one line, and name the groups with no fault. Check also that each case fails for the right reason. When a serious miss can lose files, leak a secret or land bad work, return [BLOCKED] with the list; the leader then opens the work.",
  "verify": "test -s docs/history/remove-old-tests/reports/faults-before.md && bash .bee/verify/core/run-core --build --out .bee/tmp/rot-6-core",
  "must_haves": {
   "why": "A gap that is found after the removal can only be reported; before it, the gap can be closed.",
   "truths": [
    "Each high group has a fault row or is named as not sampled",
    "Each serious miss is named with its scenario"
   ],
   "artifacts": [
    {
     "path": "docs/history/remove-old-tests/reports/faults-before.md",
     "substantive": "complete, no stub"
    }
   ],
   "key_links": [],
   "out_of_scope": [
    "Product code of this branch"
   ],
   "prohibitions": [
    "No code comments",
    "No bee state edited by hand",
    "No push, no release, no change of a CI workflow",
    "No change of product behavior"
   ]
  },
  "behavior_change": false
 },
 {
  "id": "rot-7",
  "feature": "remove-old-tests",
  "title": "Make the core runner stand alone and turn the first install on",
  "lane": "high-risk",
  "role": "test",
  "deps": [
   "rot-1",
   "rot-5"
  ],
  "decisions": [
   "3c8f8828-7c4e-4b4f-82e8-2a6530303b1b",
   "d8610532-f870-419a-b495-26d3c44fa12d",
   "c716efa4-1329-4c89-8988-b6c47a593522"
  ],
  "files": [
   ".bee/verify/core/run-core",
   ".bee/verify/core/lib.sh",
   ".bee/verify/core/README.md",
   ".bee/verify/core/README-install-and-gates.md",
   ".bee/verify/core/exceptions/**",
   "docs/history/remove-old-tests/reports/acceptance-removal.md"
  ],
  "read_first": [
   "docs/history/remove-old-tests/CONTEXT.md",
   "docs/history/remove-old-tests/plan.md",
   ".bee/verify/core/README.md",
   ".bee/verify/acceptance/README.md",
   ".bee/verify/acceptance/lib.sh",
   "docs/history/behavior-acceptance/reports/conversion-table.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-prove-it-works"
  ],
  "regen_obligation_ack": "wave-barrier",
  "judge_obligation_ack": "the leader records a judge verdict",
  "action": "Two parts, one commit. (1) `run-core` loads .bee/verify/acceptance/lib.sh. Move what it needs (`clean_environment`, `isolate_global_config`, `build_bee`) into .bee/verify/core/lib.sh and drop that line, so that the core journeys run when the acceptance folder is gone. The owner allowed one extra small project for K5-first-onboard: run each case of exceptions/ by default, and add `--without-exceptions`, which keeps exit 3. Keep `--with-exceptions` as an accepted word with no effect, because stored commands use it. Correct both READMEs. (2) Write reports/acceptance-removal.md: name each file outside .bee/verify/acceptance that uses it or names it (product text, docs, contract tests, config, scripts, plans), and what must change with the removal. Then one row for each of E01 to E06, P03, P04 and P05: what it proves, which kept check proves the same (`verdict_protocol.rs`, `verdict_acceptance_contract.rs`, a core case; name the test and quote what it asserts), and what nothing else proves, with the harm for a user. Do not remove the folder in this cell and do not run the acceptance journeys.",
  "verify": "! rg -q 'verify/acceptance([^-]|$)' .bee/verify/core && test -s docs/history/remove-old-tests/reports/acceptance-removal.md && bash .bee/verify/core/run-core --build --out .bee/tmp/rot-7-core",
  "must_haves": {
   "why": "The acceptance journeys leave, and the core journeys must not break with them.",
   "truths": [
    "No file of .bee/verify/core reads a file of .bee/verify/acceptance",
    "A run with no option runs K5-first-onboard and gives exit 0",
    "The report names for each of E01 to E06, P03, P04 and P05 what no other check proves"
   ],
   "artifacts": [
    {
     "path": "docs/history/remove-old-tests/reports/acceptance-removal.md",
     "substantive": "complete, no stub"
    }
   ],
   "key_links": [],
   "out_of_scope": [
    "The removal of the acceptance folder"
   ],
   "prohibitions": [
    "No code comments",
    "No bee state edited by hand",
    "No push, no release, no change of a CI workflow",
    "No change of product behavior"
   ]
  },
  "behavior_change": false
 },
 {
  "id": "rot-8",
  "feature": "remove-old-tests",
  "title": "Remove the acceptance journeys",
  "lane": "high-risk",
  "role": "test",
  "deps": [
   "rot-6",
   "rot-7"
  ],
  "decisions": [
   "3c8f8828-7c4e-4b4f-82e8-2a6530303b1b",
   "d8610532-f870-419a-b495-26d3c44fa12d",
   "c716efa4-1329-4c89-8988-b6c47a593522"
  ],
  "files": [
   ".bee/verify/acceptance/**",
   ".bee/verify/core/README-install-and-gates.md",
   "docs/knowledge/**"
  ],
  "read_first": [
   "docs/history/remove-old-tests/CONTEXT.md",
   "docs/history/remove-old-tests/plan.md",
   "docs/history/remove-old-tests/reports/acceptance-removal.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-prove-it-works"
  ],
  "regen_obligation_ack": "wave-barrier",
  "judge_obligation_ack": "the leader records a judge verdict",
  "action": "Remove each tracked file of .bee/verify/acceptance in one commit of its own, so that one `git revert` brings the folder back. That commit holds only the `git rm`. A second commit holds only the edits that the removal forces: the lines that reports/acceptance-removal.md names in live documents. A line that pointed to a journey says that no automatic check covers the behavior, or names the kept check. Keep .bee/verify/acceptance-web, the product feature `acceptance`, its config block and each dated history file. Remove with `git rm` on named paths. Both commits carry the trailer `cell: rot-8`. Prove the undo of the first in a scratch index or with `git revert --no-commit` in an existing clone, never by a change of this branch.",
  "verify": "test -z \"$(git ls-files .bee/verify/acceptance)\" && git diff --quiet HEAD -- .bee/verify docs/knowledge && ! rg -q 'verify/acceptance([^-]|$)' docs/knowledge .bee/verify/core && bash .bee/verify/core/run-core --build --out .bee/tmp/rot-8-core",
  "must_haves": {
   "why": "The owner wants this kind of journey gone, because one run makes too many files for daily work.",
   "truths": [
    "No tracked file is left in .bee/verify/acceptance",
    "The core journeys pass without the folder",
    "One revert of the removal commit brings the folder back"
   ],
   "artifacts": [
    {
     "path": "docs/knowledge/areas/workflow-state/verdict-protocol.md",
     "substantive": "complete, no stub"
    }
   ],
   "key_links": [],
   "out_of_scope": [
    ".bee/verify/acceptance-web",
    "Product code",
    "The branch wt/behavior-acceptance"
   ],
   "prohibitions": [
    "No code comments",
    "No bee state edited by hand",
    "No push, no release, no change of a CI workflow",
    "No change of product behavior"
   ]
  },
  "behavior_change": false
 },
 {
  "id": "rot-9",
  "feature": "remove-old-tests",
  "title": "Add the missing core checks for guards, merges, worktrees, cells and locks",
  "lane": "high-risk",
  "role": "test",
  "deps": [
   "rot-6",
   "rot-7"
  ],
  "decisions": [
   "3c8f8828-7c4e-4b4f-82e8-2a6530303b1b",
   "d8610532-f870-419a-b495-26d3c44fa12d",
   "c716efa4-1329-4c89-8988-b6c47a593522"
  ],
  "files": [
   ".bee/verify/core/cases/K1*",
   ".bee/verify/core/cases/K2*",
   ".bee/verify/core/cases/K3*",
   ".bee/verify/core/cases/K4*",
   ".bee/verify/core/README.md"
  ],
  "read_first": [
   "docs/history/remove-old-tests/CONTEXT.md",
   "docs/history/remove-old-tests/plan.md",
   "docs/history/remove-old-tests/reports/faults-before.md",
   ".bee/verify/core/README.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-prove-it-works"
  ],
  "regen_obligation_ack": "wave-barrier",
  "judge_obligation_ack": "the leader records a judge verdict",
  "action": "Close the gaps M2, M5, P3, X1, S4, B3, Q1, Q2 and Q3 of list 1 in reports/faults-before.md: an old test catches each one today, and nothing catches it after the removal. Add a check to the core case file that list 3 names for the fault. The steps are in .bee/spikes/remove-old-tests/faults/scenarios/; bring them into the shared project and add no new project. Each check drives the real program through an entry of the user and has an allowed side. Prove each one: it is green on the clean program and red, by its own name, on the program with the stored patch of that fault. Do it this way, because the scripts of rot-6 run the old case files: put one stored patch into an existing clone, build it there, write the kept text back, then run `run-core --bee <that program> --only <case>` from this worktree, one fault for each program. The scenarios hold no steps for Q2 and O3; the old tests that faults-before.md names show them. For Q1 use a lock of a program that died, and do not wait 30 seconds for the live side. Do not close the old gaps of list 2; the removal does not lose them. A fault that no user entry can show in a stable way gets no weak check. Write one row for each fault in .bee/verify/core/README.md, in a table with the heading `Faults of list 1`: `| <fault id> | <case file, name of the red check> |` or `| <fault id> | not covered: <reason> |`.",
  "verify": "for f in M2 M5 P3 X1 S4 B3 Q1 Q2 Q3; do rg -q \"^\\| $f \\|\" .bee/verify/core/README.md || exit 1; done && bash .bee/verify/core/run-core --build --out .bee/tmp/rot-9-core",
  "must_haves": {
   "why": "The old tests may go only when a harmful fault that they catch today has another check.",
   "truths": [
    "Each of M2, M5, P3, X1, S4, B3, Q1, Q2 and Q3 turns a named core check red, or its README row says `not covered` with the reason",
    "All core cases pass on the clean program",
    "No case makes a new project"
   ],
   "artifacts": [
    {
     "path": ".bee/verify/core/cases/K2-merge.py",
     "substantive": "complete, no stub"
    }
   ],
   "key_links": [],
   "out_of_scope": [
    "Product code",
    "The old gaps of list 2"
   ],
   "prohibitions": [
    "No code comments",
    "No bee state edited by hand",
    "No push, no release, no change of a CI workflow",
    "No change of product behavior"
   ]
  },
  "behavior_change": false
 },
 {
  "id": "rot-10",
  "feature": "remove-old-tests",
  "title": "Add the missing core checks for upgrades, gates and records, and the skipped-case contract",
  "lane": "high-risk",
  "role": "test",
  "deps": [
   "rot-6",
   "rot-7",
   "rot-8"
  ],
  "decisions": [
   "3c8f8828-7c4e-4b4f-82e8-2a6530303b1b",
   "d8610532-f870-419a-b495-26d3c44fa12d",
   "c716efa4-1329-4c89-8988-b6c47a593522"
  ],
  "files": [
   ".bee/verify/core/cases/K5*",
   ".bee/verify/core/cases/K6*",
   ".bee/verify/core/cases/K7*",
   ".bee/verify/core/README-install-and-gates.md",
   "packages/bee-rs/crates/bee/tests/verdict_acceptance_contract.rs",
   "packages/bee-rs/crates/bee/tests/fixtures/verdict-acceptance/**"
  ],
  "read_first": [
   "docs/history/remove-old-tests/CONTEXT.md",
   "docs/history/remove-old-tests/plan.md",
   "docs/history/remove-old-tests/reports/faults-before.md",
   ".bee/verify/core/README.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-prove-it-works"
  ],
  "regen_obligation_ack": "wave-barrier",
  "judge_obligation_ack": "the leader records a judge verdict",
  "action": "Close the gaps O1, O3, G1, G3, G4 and T2 of list 1 in reports/faults-before.md: an old test catches each one today, and nothing catches it after the removal. Add a check to the core case file that list 3 names for the fault. The steps are in .bee/spikes/remove-old-tests/faults/scenarios/; bring them into the shared project and add no new project. Each check drives the real program through an entry of the user and has an allowed side. Prove each one: it is green on the clean program and red, by its own name, on the program with the stored patch of that fault. Do it this way, because the scripts of rot-6 run the old case files: put one stored patch into an existing clone, build it there, write the kept text back, then run `run-core --bee <that program> --only <case>` from this worktree, one fault for each program. The scenarios hold no steps for Q2 and O3; the old tests that faults-before.md names show them. Add also the small contract cases that reports/acceptance-removal.md proposes for E05 to verdict_acceptance_contract.rs: a skipped case, and zero cases, with no failure beside it stay `unverified`. They meet the three conditions of D3 and copy no project. Prove them with one fault made by hand in a clone (a skipped case counts as a pass): show the red and do not commit the fault. Do not close the old gaps of list 2; the removal does not lose them. A fault that no user entry can show in a stable way gets no weak check. Write one row for each fault in .bee/verify/core/README-install-and-gates.md, in a table with the heading `Faults of list 1`: `| <fault id> | <case file, name of the red check> |` or `| <fault id> | not covered: <reason> |`.",
  "verify": "for f in O1 O3 G1 G3 G4 T2 E05; do rg -q \"^\\| $f \\|\" .bee/verify/core/README-install-and-gates.md || exit 1; done && bash .bee/verify/core/run-core --build --out .bee/tmp/rot-10-core && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_contract",
  "must_haves": {
   "why": "The old tests may go only when a harmful fault that they catch today has another check.",
   "truths": [
    "Each of O1, O3, G1, G3, G4 and T2 turns a named core check red, or its README row says `not covered` with the reason",
    "A skipped case and zero cases stay unverified in a contract test",
    "All core cases pass on the clean program",
    "No case makes a new project"
   ],
   "artifacts": [
    {
     "path": ".bee/verify/core/cases/K6-gates.py",
     "substantive": "complete, no stub"
    }
   ],
   "key_links": [],
   "out_of_scope": [
    "Product code",
    "The old gaps of list 2"
   ],
   "prohibitions": [
    "No code comments",
    "No bee state edited by hand",
    "No push, no release, no change of a CI workflow",
    "No change of product behavior"
   ]
  },
  "behavior_change": false
 },
 {
  "id": "rot-2",
  "feature": "remove-old-tests",
  "title": "Remove the unit tests and the ordinary integration tests",
  "lane": "high-risk",
  "role": "code",
  "deps": [
   "rot-6",
   "rot-8",
   "rot-9",
   "rot-10"
  ],
  "decisions": [
   "3c8f8828-7c4e-4b4f-82e8-2a6530303b1b",
   "c716efa4-1329-4c89-8988-b6c47a593522"
  ],
  "files": [
   "packages/bee-rs/crates/**",
   ".bee/config.json",
   "packages/bee-rs/Cargo.lock",
   ".bee/spikes/remove-old-tests/strip/**",
   "docs/knowledge/patterns/**",
   "docs/history/verify-results/reports/vr-6-review.md"
  ],
  "read_first": [
   "docs/history/remove-old-tests/CONTEXT.md",
   "docs/history/remove-old-tests/plan.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-laziness-protocol"
  ],
  "regen_obligation_ack": "wave-barrier",
  "judge_obligation_ack": "the leader records a judge verdict",
  "action": "Do D1, D2, D6 and D9. Write a small tool under .bee/spikes/remove-old-tests/ that finds each `#[cfg(test)]` item with its full extent. Use the `syn` parser, never a hand-written reader. The tool keeps the one inline rule of D4, the comment baseline. Run it, then review what it did: `git diff` may hold only removals, plus the edits that a removal forces. Where the product has a pair `cfg(test)` and `cfg(not(test))`, keep the product side and remove the attribute. Remove files that only a removed module loads, fixtures that nothing reads, dev-dependencies that nothing uses, and helpers that only tests used. `tests/fixtures/preamble_probes.json` is read by product code and stays. After the removal clippy names product functions that only tests called: remove a function only when `rg` shows no other use, also in macros and other cfg targets such as Windows; list each one in your report. Never add `allow(dead_code)`. Work in two local steps, tests first and product functions second, review the second step line by line, then make one commit of both. In critical_signatures the clause that needs an old regression test loses its subject: a pattern now names `core:<case>` when a core case covers it, the rule checks that this case file exists, and the field goes where nothing covers it. Repair the three patterns that quote a removed tests.rs file. Where hook_manifests.rs, release_manifest.rs or cli_shape.rs hold a rule about repository text, move it to a file under tests/ when it can run through the program, and name it as lost when it cannot. Add `tests/core_journeys.rs`: one test that runs `run-core --bee` on the built program, so that CI runs the journeys with no change of a workflow; on Windows it runs the cases that the READMEs mark as able, and prints the names of the others. When a rule of D4 loses its subject, remove that rule and name it in the report; when a rule is still about something, repair it, never weaken it. In `.bee/config.json` make `commands.test` run clippy and the remaining `cargo test` (it holds the core journeys), and rewrite `test_impact` with one product-path rule for the journeys and the remaining targets under `always`; no removed target name stays. Keep the removal in one commit. Prove that the product did not change: build the release program before and after, and compare the output of a list of read-only commands and hook events, and run the core journeys on the new one. This machine has no Windows and no macOS target and no rustup. So keep each product function that code under a Windows or macOS cfg names, and list in the report each removed function with the search that shows no use on any system.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --no-fail-fast --manifest-path packages/bee-rs/Cargo.toml && bash .bee/verify/core/run-core --build --out .bee/tmp/rot-2-core",
  "must_haves": {
   "why": "The owner orders that both old test levels go.",
   "truths": [
    "No `#[test]` is left outside the files of D3 and D4",
    "Clippy, the remaining tests, and the core journeys pass",
    "The diff of product code holds only removals of test-only code and the edits that they force",
    "One commit can bring all old tests back"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates",
     "substantive": "complete, no stub"
    }
   ],
   "key_links": [],
   "out_of_scope": [
    "CI workflow files",
    "A redesign of product code"
   ],
   "prohibitions": [
    "No code comments",
    "No bee state edited by hand",
    "No push, no release, no change of a CI workflow",
    "No change of product behavior"
   ]
  },
  "behavior_change": false,
  "full_suite_reason": "The cell removes test code from each module of the two crates, so no filter names the related tests. After the removal the full set is only the small set of kept tests."
 },
 {
  "id": "rot-3",
  "feature": "remove-old-tests",
  "title": "Bring the guides and the knowledge in line with the removal",
  "lane": "high-risk",
  "role": "docs",
  "deps": [
   "rot-2"
  ],
  "decisions": [
   "3c8f8828-7c4e-4b4f-82e8-2a6530303b1b",
   "c716efa4-1329-4c89-8988-b6c47a593522"
  ],
  "files": [
   "docs/knowledge/**",
   "docs/history/behavior-acceptance/reports/conversion-table.md",
   "docs/history/remove-old-tests/delivery.md",
   "LEADER.md",
   "expertise/tests.md",
   ".bee/expertise/tests.md"
  ],
  "read_first": [
   "docs/history/remove-old-tests/CONTEXT.md",
   "docs/history/remove-old-tests/plan.md",
   "docs/history/behavior-acceptance/reports/conversion-table.md",
   ".bee/verify/core/README.md",
   "docs/history/remove-old-tests/reports/faults-before.md",
   "docs/history/remove-old-tests/reports/acceptance-removal.md",
   ".bee/verify/core/README-install-and-gates.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-one-fact-one-home"
  ],
  "regen_obligation_ack": "wave-barrier",
  "judge_obligation_ack": "the leader records a judge verdict",
  "action": "Repair each live document that names a removed test file, or tells an agent to run one. Point to the journey that covers the behavior, or say that no automatic check covers it. Do not change a dated history file. Change shipped guides only where they are wrong for this repository; other projects keep their own policy. Write delivery.md: one table with one row for each group of the conversion table. The cover column holds `yes`, `partly` or `no automatic check`, with the case that gives it; the next column names what is no longer checked and the harm for a user. Give the verdict and acceptance groups the cover that is left without the acceptance journeys. Name each fault that the core READMEs mark `not covered`, and each gap of list 2 of faults-before.md. State first what a green CI run means now. Say how to bring the old tests back.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_ratchet --test pointer_integrity --test instruction_laws",
  "must_haves": {
   "why": "The owner decides about the merge from this table.",
   "truths": [
    "No live document tells an agent to run a removed test",
    "delivery.md names each group with no automatic check"
   ],
   "artifacts": [
    {
     "path": "docs/knowledge",
     "substantive": "complete, no stub"
    }
   ],
   "key_links": [],
   "out_of_scope": [
    "History files",
    "Policy of other projects"
   ],
   "prohibitions": [
    "No code comments",
    "No bee state edited by hand",
    "No push, no release, no change of a CI workflow",
    "No change of product behavior"
   ]
  },
  "behavior_change": false
 },
 {
  "id": "rot-4",
  "feature": "remove-old-tests",
  "title": "Prove the program after the removal",
  "lane": "high-risk",
  "role": "test",
  "deps": [
   "rot-1",
   "rot-5",
   "rot-6",
   "rot-2",
   "rot-3",
   "rot-7",
   "rot-8",
   "rot-9",
   "rot-10"
  ],
  "decisions": [
   "3c8f8828-7c4e-4b4f-82e8-2a6530303b1b",
   "d8610532-f870-419a-b495-26d3c44fa12d",
   "c716efa4-1329-4c89-8988-b6c47a593522"
  ],
  "files": [
   "docs/history/remove-old-tests/reports/after-removal.md",
   "docs/history/remove-old-tests/delivery.md"
  ],
  "read_first": [
   "docs/history/remove-old-tests/CONTEXT.md",
   "docs/history/remove-old-tests/plan.md",
   ".bee/verify/core/README.md",
   "docs/history/remove-old-tests/delivery.md",
   ".bee/verify/core/README-install-and-gates.md",
   "docs/history/remove-old-tests/reports/faults-before.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-prove-it-works"
  ],
  "regen_obligation_ack": "wave-barrier",
  "judge_obligation_ack": "the leader records a judge verdict",
  "action": "You wrote none of this. On the exact commit, in a clean checkout: count each `#[test]` that is left and check it against D3 and D4. Take each removed line outside a test item and say if the product used it. Build the program before and after, and compare both on the core journeys and at least 40 read-only commands and hook events of your own choice. Run the stored faults of rot-6 again, now against the checks of CI, one row per fault. Do not run the acceptance journeys or the web sample; name both as not run. This machine cannot build for Windows or macOS: check by reading that no removed item has a use under a Windows or macOS cfg, and say that the build there is not checked. Run the commands of ci.yml by hand, and `bee test --affected --committed` against the last v* tag. In a scratch clone revert the removal commit on the present head: the old tests must build and pass; give the command. Try the revert of the acceptance removal in the same clone, write if it is clean, and run `sample/check_sample.py` there. For each fault that a check catches, name the check that fails; a usage error is no catch. Use the clones that are there, make no new one. Correct delivery.md where a fault shows that `yes` is not true. Write reports/after-removal.md: one Vietnamese page for the owner first. Its first line says what a green CI run means now. Then what is gone, the fault rows, the groups with partial and with no cover, Windows and macOS as not checked, the time of the old and the new check, the tested undo command and that undo gets harder as code changes. End with the choice: merge, add named journeys first, or hold. Link delivery.md, do not copy its table. Change no product code. A product difference is [BLOCKED]. Judge rot-2 with one fenced block `json rot-2` of shape judge-verdict/1 in your report.",
  "verify": "bash .bee/verify/core/run-core --build --out .bee/tmp/rot-4-core",
  "must_haves": {
   "why": "A green run proves little when the red ones were removed, so the loss must be measured.",
   "truths": [
    "The report gives one row for each stored fault, before and after",
    "The first line says what a green CI run means now",
    "The undo was tried on the present head",
    "The product acts the same on the compared commands",
    "The report says how to undo the removal"
   ],
   "artifacts": [
    {
     "path": "docs/history/remove-old-tests/reports/after-removal.md",
     "substantive": "complete, no stub"
    }
   ],
   "key_links": [],
   "out_of_scope": [
    "Product code"
   ],
   "prohibitions": [
    "No code comments",
    "No bee state edited by hand",
    "No push, no release, no change of a CI workflow",
    "No change of product behavior"
   ]
  },
  "behavior_change": false
 }
]
```

## Test matrix

| Dimension | Probe | Pass when |
|---|---|---|
| Replacement | one seeded fault for each core case | the case fails |
| Removal | count of `#[test]` outside D3 and D4 | zero |
| Same product | commands and hook events on both programs | same output |
| Cover | stored faults against old and new checks | one row per fault |
| Undo | revert of the removal commit in a scratch clone | the old tests build again |

## Open Questions

- Do the core journeys stay? The supervisor asks the owner. They stay as long as there is no answer.
- Does the owner accept the groups with no automatic check? Known today: herding, session hooks, reports, status, knowledge and fleet get no journey. The owner decides after rot-4.
- May the leader push the branch, so that real CI and Windows run before the merge?

## Out of scope

- CI workflow files, enforce mode, a release, other projects, and the merge into main.
