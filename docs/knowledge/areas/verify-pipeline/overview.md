---
type: bee.area
title: "Verify Pipeline — purpose, test execution, and proof discipline"
description: "The verification pipeline that proves correctness: running declared test commands, managing concurrency, ensuring hermetic runs, and validating skill pointer integrity."
timestamp: 2027-01-01
bee:
  id: verify-pipeline-overview
  lifecycle: active
  areas: [verify-pipeline]
  required_context: []
  decisions: [contention-split D1-D6 (decision 1ce777d9), "verify-scoping D1/D2 (decisions e39d3f89, 20534ea9)", 412e9b3a (commands.test is the one declared test path), "full-suite-once D1/D2 (decisions dc19f610, 82a5bff7)", nightly-product-drive D2, nightly-product-drive D4, nightly-product-drive D7]
  sources: [docs/history/release-smoke/CONTEXT.md, docs/history/test-economy/CONTEXT.md, "docs/specs/verify-pipeline.md#R1", "docs/specs/verify-pipeline.md#R2", docs/history/full-suite-once/plan.md, docs/history/pstack-guide-gaps/CONTEXT.md, docs/history/nightly-product-drive/CONTEXT.md]
  authoritative_for: "verify-pipeline: purpose, test execution, and proof discipline"
  owns.code: [packages/bee-rs/crates/bee/src/verbs/test_runner.rs, packages/bee-rs/crates/bee/src/verbs/test_impact.rs]
  owns.skills: []
  owns.tests: []
  anchors: [.bee/config.json, packages/bee-rs/crates/bee/tests/test_impact_map.rs, packages/bee-rs/crates/bee/tests/repository_text_rules.rs, .bee/verify/verify-app/control-bee, scripts/release.sh, skills/bee-verifying/SKILL.md, skills/bee-formal-verifying/SKILL.md, skills/bee-formal-upkeep/SKILL.md, skills/bee-deploying/references/deploy.sh.template, skills/bee-deploying/references/nightly-drive.sh.template, packages/bee/LEADER.md, packages/bee-rs/crates/bee/src/verbs/test_runner.rs, packages/bee-rs/crates/bee/src/verbs/test_impact.rs, packages/bee-rs/crates/bee/src/verbs/cells/validate.rs, packages/bee-rs/crates/bee/src/verbs/cells/proof.rs, packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs, packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs, packages/bee-rs/crates/bee/src/verbs/cells/cell_run.rs, packages/bee-rs/crates/bee/src/verbs/test_inputs.rs, packages/bee-rs/crates/bee/src/hooks/worker_guard.rs, packages/bee/prompts/worker-cell.md, expertise/behavior-acceptance.md, packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs, packages/bee-rs/crates/bee/src/verbs/drivers/feature_page.rs]
  verified_at: 2026-12-24
  verified_commit: 8fd23cd852967d056c252c055e3ca92c67184f80
---

# Verify Pipeline — Purpose, Test Execution, and Proof Discipline

## Separate tester before close and merge

Read when: `bee close` or `bee worktree merge` refuses a feature naming a stamped cell with no capped tester, or an inline cap on a code cell is refused.

`cells add` stamps every new cell `tester_rule: true` and never refuses when a code cell, or a docs cell, has no dependent role-test cell: it warns, or for small work that a worktree merge can cover it prints a short note. Which changes owe that tester is in [per-task route, tester pairing and proof floors](../doctrine-layer/per-task-route-tester-pairing-and-proof-floors.md). The refusal waits for the boundary (`feature_proof_check`) so a plan can add its tester cells in any order. Unstamped older cells are exempt, which keeps pre-rule features closeable. An inline cap (`--inline-reason`) on a code cell is refused, because the writer must never certify itself. Rejected: refusing at `cells add`, which would block a plan whose tester cell is added second. Find the stamp and the pairing check by searching `tester_rule`.

## What the removed tests left

Read when: you ask what still checks a behavior that an old test or end-to-end run held.

No automatic end-to-end run exists (undo-storage-budget D3), so none checks the guards against data loss, a leaked secret or a wrong merge. The contract tests and the static repository rules stay.

- Before a merge, each non-empty affected selection also runs every unit test of the bee binary, because with the old one-filter entry a selection that was not full left the other unit tests out (verify-gap-repair D1).
- A few small tests came back for the worker guard, the rolling wave, the worker limit, the downgrade guard, the host hook merge and resume; they cover chosen rules, not all of what the removed tests held (verify-gap-repair D2).

- Two groups of tests stayed because they are not tests of a function: the contract tests of the verdict protocol (remove-old-tests D3), and the static rules that read the text and structure of the repository (remove-old-tests D4). The product acts as before the removal (remove-old-tests D6).
- A green run cannot show what the removed tests held, so the feature keeps a list of the behaviors with no automatic check (remove-old-tests D8). That list is `docs/history/remove-old-tests/delivery.md`. It also holds the tested way back, because the removal is one commit of its own (remove-old-tests D9).
- A rule about repository text that lived beside a unit test now runs through the program in `repository_text_rules.rs`. Rules that only a direct function call could check went with the tests.
- The release manifest rule accepts a checkout whose only defect is the unbuilt `.bee/bin/bee`, because git ignores that file and CI has none. While it accepted this only beside changed hashes, each release commit, where the hashes match, turned CI red.

## Purpose

The verify pipeline guarantees that code changes, documentation, and skill definitions
satisfy their declared invariants before landing. It provides hermetic, contention-free
verification across worktrees and enforces proof-of-correctness gates across the bee
lifecycle.

## How this area is split

- Test execution and hermetic runs: `concurrency-and-hermetic-runs.md`.
- Skill reference and pointer verification: `skill-reference-pointer-integrity.md`.
- Historical suite discovery and caching: `suite-topology-and-discovery.md`, `suite-result-cache.md`.

## Entry Points & Triggers

- **Cell verify** — the cell's scoped proof, run by its worker; `bee cells finish` records the proof line and runs nothing. An automated pass needs the run record of `bee test --cell` (next section but one).
- **Cell plan check** — `bee cells add` and `bee cells update` refuse a verify that is the bare declared suite (or a bare `bee test`) with a `FIX:` line naming a scoped form; a non-empty `full_suite_reason` on the cell allows it and stays on the cell (full-suite-once D2).
- **Feature-end run** — the affected tests run once per feature, or the full declared suite when the project has no `test_impact` map, in the worktree; `bee worktree merge` reads that record and runs nothing (see `../worktree-parallelism/returning-and-the-merge-gate.md`). The rule's text lives in `packages/bee/LEADER.md`, rule `agents-proof-at-cap`.
- **Knowledge verification** — runs `bee knowledge check` and `bee knowledge index --check`.

## What a test record and a cell run prove, and what they do not

Read when: you trust a green record, a green cell run or a capped cell, and ask what it still leaves open.

There are two records. `bee test` writes `test-results.json` in the bee log folder of the checkout, and the merge door reads it. `bee test --cell <id>` runs the verify of one cell, writes `.bee/logs/cell-runs/<id>.json` under the control root, and the cap reads it. A new run of the cell replaces it. A cell run does not write the test record, so it proves nothing at the merge door.

A green record says that the recorded commands exited 0 on the named content, in the named checkout, and that no output reported a total of zero tests. When the content tree cannot be made, a record can still be green; it names no content, so it proves nothing at the merge door or the cap. A green record does not say more than that:

- **It is not protected against forging.** Both records are plain JSON files with no signature. A worker with shell access can write or edit one. The checks stop a claim with no run and a run on other content, not a worker that writes a false file.
- **The content tree does not hold everything that a run reads.** Content inside a submodule or a nested repository is not in it, and neither is an ignored file. An ignored `.bee/config.json` is held by its hash; an ignored file under `.bee/verify/` counts for nothing.
- **The machine is not recorded.** Tool versions, environment variables, services and the network can differ on another run. Both records keep the value of `CARGO_TARGET_DIR` as `target_dir`, null when it is absent, and do not judge it.
- **Only the start and the end of a run are compared.** An edit that is made and undone during the run is not seen. A file that is new at the end does not count as a changed input.
- **A test count exists only for runners that bee can read.** Without one, `tests_run` is null and green means exit 0 only.
- **Green says nothing about what the tests check.** An affected record says nothing about the commands that were not selected.
- **A cell run looks at less.** A change during the run counts only in the files of the cell. The cap compares the listed files and the inputs of every trailer commit of the cell.
- **`green:red-first` has a record of the green run only.** No record shows that the test was red before the repair.
- **`green:static` has no run record, and `green:live` has only a file.** A named evidence file must exist and must not be empty. bee does not judge what it says, and it does not open a URL.

## The run record behind an automated pass

A cap that says `green:unit` or `green:red-first` is refused with `no run record backs this pass` or another named reason, and `FIX: bee test --cell <id>`.

- Why: a worker could write pass and the cap believed it, because the cap checked only the shape of the proof line. The cap still runs no test; it reads what `bee` itself recorded (risk-based-verification D3).
- The record is held against the commit of the cell (the newest trailer commit, else HEAD), not the working tree. An uncommitted edit after the run does not void it; a listed file that differs in that commit does, and so does a listed file that was tested but never committed.
- Only the listed files and the input paths of every trailer commit of the cell are compared, because workers share a worktree and a whole-tree rule would block each on the edits of the others. The cost: a change outside those paths after the run goes unseen here; the feature-end run and the merge door cover it.
- A cap made before this rule is not judged again.
- `green:live` evidence must be a file with content. A path is read from the entry form, else from each word that holds `evidence/`.
- The worker guard allows `bee test --cell` only for the cell of the job, and refuses it when that verify is the full suite, which the flag would otherwise hide.

## What a worker is told about checks

Read when: a worker prompt names no feature page or an unexpected one, a tester reads the upstream reports first, or a worker refuses a unit test.

- A useful unit test is allowed and no change owes one (risk-based-verification D1). The removed mass of tests stays removed.
- The small scope rule has one home, `expertise/behavior-acceptance.md`; the prompt carries one line of it because a worker can skip a pointer.
- A tester reads the upstream reports after its own risk list, so the conclusions of the implementer do not shape the list (risk-based-verification D5). The implementer keeps the old order.
- The prompt names at most one page of the feature map, and only its path: the page is prose that can be old, so the code and a real run win (risk-based-verification D6).
- A page matches by the commands under its entry heading and by the paths that its text names. Commands from the rest of a page are setup steps and would match most cells. A tie gives no page, so a cell that only says `bee worktree merge` gets none while two pages list that command. A shared path such as a config file is a weak match.

## A project that ignores its bee config

Read when: a record, a merge or a cap names `.bee/config.json` as changed although git shows a clean tree, or a run once said `git ignores the test input`.

- Why a hash beside the tree: an ignored file cannot enter the content tree, and refusing such a tree left each record of the project unproven, so each merge needed a waiver. The config decides what runs, so it is held by its own blob hash instead. The tree and the hash travel as one value, so a reader cannot compare one and forget the other.
- An ignored file under `.bee/verify/` is scratch and counts for nothing.
- Rejected at the cap: comparing only the listed files. An empty or short list then hid a changed input, so the inputs of every trailer commit of the cell are compared too, each against the newest of them: with one commit only, a second round hid the files of the first.

## Data Dictionary

| Element | Meaning |
|---|---|
| declared test command | Configured project test command in `.bee/config.json` (`commands.test`). |
| proof line | Triple `<command> — <result> — <scope reason>` recorded on cell completion. |
| pointer integrity | Verification ensuring all doc and skill cross-references resolve. |

## Actors & Access

- **Orchestrator and workers** — execute scoped verification and record proof lines.
- **CI** — runs the full declared command on each push.
- **Merge door** — reads the recorded test run of the worktree and runs nothing.

## Business Rules

- A red verification result refuses cell completion and merge unconditionally.
- A cell proves itself with its related tests; the feature-end run happens once per feature, never per cell, and a leader never re-runs a worker's recorded proof.
- Proof lines must name fresh command output and valid scope justifications.
- `bee test --affected` errs to the full suite: any doubt about the map, the base or a changed code path costs run time, and a skipped test would cost a false green (deep-verify-stage D2). A command that exits 0 with zero tests is red in each scope, full, affected, declared and cell run, because a filter that matches nothing proves nothing (D3; risk-based-verification D4). A diff that selects no command runs nothing and writes no record. In `bee test` the count comes from the line shapes of each runner, colour codes removed, and is summed over one output, so zero means that the counts that were found sum to zero, not that no other runner ran a test. A runner with no counter is never called zero, because a log line or a test name can hold the words of an empty run. Not caught: the Node dot reporter, a Node name filter that still counts the file as one test, and `go test -json`; the pytest and jest or vitest line shapes are written from knowledge, not from a run. The finish check of a cell keeps the older, narrower read, because a one-line proof puts its command before the first output line, and the per-line counters refused a green Go proof there. A green record of an affected run says nothing about the rest of the tree, so the claim door reads it as an unknown base, not as a green one.
- A test that drives a POSIX shell script, a Unix symlink or `PermissionsExt` carries `#[cfg(unix)]`, so the Windows lane still compiles (windows-test-build D1). The break came back in 2.123.0 through two sh-fake `waggledance` fixtures; a fixture file whose every test needs the fake takes a file-level `#![cfg(unix)]` (windows-test-build-2 D1). `cargo check --tests --target x86_64-pc-windows-gnu` reproduces the Windows build break on Linux. When a build-red Windows lane compiles again, the test failures it was hiding go to the backlog, not into the build fix (windows-test-build D2).
- The `verify-app` feature map is prose that people and agents keep; no command reads or writes it (lean-like-pstack D5). `bee-verify-upkeep` is the audit that the owner types. The 2026-11-12 pass edits only the `.bee/verify/verify-app/` source and re-renders it with `bee onboard --apply` (verify-map-upkeep-2 D1). It files product defects to the backlog, never into the map change (verify-map-upkeep-2 D2). It ships only corrections proven live or cited from source (verify-map-upkeep-2 D3). Runnable gate fixtures live in `.bee/verify/verify-app/fixtures/`.
- Alongside `verify-app`, bee supports project-local formal verification skills under `.bee/verify/<name>/` (for example `.bee/verify/formal-cell-lifecycle`), created by `bee-formal-verifying` (with `skills/bee-formal-verifying/references/statechart.md` for reading TLA+ and TLC results) and brought back in line after unverified code changes by `bee-formal-upkeep` (pstack-guide-gaps D1, D2; they ship through the plugin skill trees, not the hub, pstack-guide-gaps D6).
- The release runs a live smoke of the built binary after the affected tests and before the release commit (release-smoke D1). The script puts the smoke runs inside the checkout when the caller sets no `VERIFY_HOME`, because a machine whose safe `rm` refuses a delete outside the workspace turns the sandbox cleanup red. It is the `smoke` subcommand of the verify driver: a private run id that never moves `current-run`, the driver's own build, launch and doctor, then a fixed list of first-contact commands; the first failure keeps the sandbox and exits non-zero, a clean run removes the sandbox and keeps the evidence (release-smoke D2). `scripts/release.sh` stops with nothing committed, tagged or pushed on a red smoke, and `--no-test` skips it with one log line; the confirm checklist is unchanged and the idempotent re-run of a committed version does not run it (release-smoke D3). Rejected: a rule for the agent to run verify at release, because a step the script runs cannot be forgotten.
- `scripts/release.sh` tests with `bee test --affected --committed` since the last `v*` tag, not with the whole declared suite (deep-verify-stage D1). `--committed` is there because the version bump and the regen output are the script's own uncommitted files. The script takes `bee test` and `bee deep-verify check` from a build of the release tree, because the installed bee is the last release and does not know a verb that this release adds. A project with no declared test command still stops the release: `bee test` alone exits 0 there.
- beehive's `test_impact` map is coarse on purpose. A code file that no rule names runs the full suite, so a new or widely shared module needs no rule to stay safe. A document that no rule names selects nothing, so the text rules need a rule that names the documents, and a document that the program compiles in also belongs to the rule of the product code; `packages/bee-rs/crates/bee/tests/test_impact_map.rs` turns red for a glob or a test filter that names nothing.
- Every host drives the product the same way: `drive --full` on the generated control script prints one `ok` or `FAIL` line per mapped feature and exits 0 only when every feature passes, 1 when one fails, 2 when the entry point is unknown (deploy-verify-gate D4; nightly-product-drive D7). beehive's own `control-bee` has the same `drive --fast` and `drive --full` entry points (verify-map-upkeep-3 D2); each feature runs in its own fresh sandbox on a private run id that never moves `current-run`, removed on pass and kept on fail, evidence always kept (verify-map-upkeep-3 D3), and no drive starts a paid model, so live-agent features drive their CLI surface only and say so on their `ok` line (verify-map-upkeep-3 D4). Its release still uses the smoke above.
- `control-bee` isolates the user-global config: every bee process it starts gets `BEEHIVE_CONFIG_DIR` set to an empty folder inside the run dir unless the caller already exported it, so a drive never reads the owner's real global config (verify-map-upkeep-3 D1). The cargo tests that start the real bee binary must isolate it the same way, with `BEEHIVE_CONFIG_DIR` set to an empty folder for every child, as the removed `real_bee` helper in `pi_plugin_contracts.rs` did, because a host global config that routes `team.claude` roles to herding agents turned the release suite red (real-bee-global-isolation D1), and `real_bee_ignores_user_global_team_config` pinned it (real-bee-global-isolation C1). On Windows bee reads the home dir from `USERPROFILE`, so `BEEHIVE_CONFIG_DIR` plus `HOME` alone is not enough: the removed `bee()` helper in `agy_belt_contracts.rs` set all three to one temp dir (windows-runtime-tests D2). A test that writes a config slot writes it into the layer `bee config explain` names as the winner: the agy herding-refusal test, also removed, wrote its native `team.agy` slots into `.bee/team.json`, because the team layer overrides a `team` key in the tracked `.bee/config.json`, and its assertion printed `config explain --key team.agy.read` so a red names the layer that won (windows-runtime-tests D2, D3). The two test helpers named here were removed with their test files on 2026-12-25; the rule still holds for each new test that starts bee.

## Pointers (implementation)

- Test runner invocation: `packages/bee-rs/crates/bee/src/verbs/test_runner.rs`.
- Selection of the tests of a change: `select` in `packages/bee-rs/crates/bee/src/verbs/test_impact.rs`; the config key is in `docs/config-reference.md`.
- Cell plan check: `full_suite_verify_problem` in `packages/bee-rs/crates/bee/src/verbs/cells/validate.rs`.
- beehive drive: the `drive` subcommand in `.bee/verify/verify-app/control-bee`, one recipe per file under `.bee/verify/verify-app/features/`.
- The map test: `packages/bee-rs/crates/bee/tests/test_impact_map.rs`; the map itself is the key `test_impact` in `.bee/config.json`.
- Release smoke: `cmd_smoke` in `.bee/verify/verify-app/control-bee`, called from the test gate block of `scripts/release.sh`.
- Host full drive: the script `scripts/nightly-drive.sh` that `bee-deploying` writes runs `drive --full` on the project's `control-*` each evening, not before a deploy; exit 0 passes, 1 is red, 2 means no entry point (nightly-product-drive D2; nightly-product-drive D7). The deploy script only prints the last result line and continues (nightly-product-drive D4). Contract in `skills/bee-verifying/SKILL.md`, script in `skills/bee-deploying/references/nightly-drive.sh.template`.

## Concepts in this area

- [Verify Pipeline — concurrency safety and hermetic runs](concurrency-and-hermetic-runs.md) — Keeping whole-tree regeneration lock-serialized and atomic-swapped, keeping every child suite hermetic to session identity, and the deterministic race/isolation proofs that backed both claims before they were removed.


## Patterns in this area

- [A test can assert, as intended behavior, the very escape a fix is dispatched to remove](../../patterns/20260806-a-test-can-assert-the-very-escape-a-fix-is-dispatched-to-remove.md) — A guard scoped to one departure path had a test asserting it never fires on any other path — the escape itself, written down as a promise — so closing the hole meant inverting that test's assertion, and a worker that treats a green test as a specification would have concluded the fix was wrong.
- [A platform job red on a build error is an unknown number of failures](../../patterns/20260821-a-platform-job-red-on-a-build-error-is-an-unknown-number-of-failures.md) — A compile error on one platform hides every test behind it, so the visible failure count is one and the real one is unknown until the build is green
- [A guard deleted with its runtime is a guard removed](../../patterns/20260825-a-guard-deleted-with-its-runtime-is-a-guard-removed.md) — A guard deleted with its runtime is a guard removed
- [A rule living in N places needs one test that reads all N](../../patterns/20260826-a-rule-living-in-n-places-needs-one-test-that-reads-all-n.md) — When one command or value must be identical in several files, discipline and docs will not keep them synced — one test that reads every copy and diffs them will, and it catches the drift before it exists.
- [A wrapper on PATH is not the binary a derivation reads](../../patterns/20260826-a-wrapper-on-path-is-not-the-binary-a-derivation-reads.md) — A test that derives facts from an installed binary's own bytes silently derives nothing when PATH resolves to a wrapper script or a versionless shim
- [Verify strings are authored, not just read — two traps](../../patterns/20260708-verify-strings-are-authored-not-just-read.md) — A cell’s verify command must be dry-run once before it reaches a worker, not reviewed as prose
- [A frozen assertion can encode the defect it guards — the worker must stop, not rewrite](../../patterns/20260710-a-frozen-assertion-can-encode-the-defect-it.md) — The worker must stop, not rewrite
- [A non-exposure invariant needs a test on every output surface it crosses](../../patterns/20260710-a-non-exposure-invariant-needs-a-test-on.md) — A non-exposure invariant needs a test on every output surface it crosses
- [A NUL byte in a source file makes grep silently match nothing](../../patterns/20260710-a-nul-byte-in-a-source-file-makes.md) — A NUL byte in a source file makes grep silently match nothing
- [Scope an incident-born check to the defect class, never the first location](../../patterns/20260710-scope-an-incident-born-check-to-the-defect.md) — Scope an incident-born check to the defect class, never the first location
- [A removal is verified by its invariants, not the names it deletes](../../patterns/20260711-a-removal-is-verified-by-its-invariants-not.md) — A removal is verified by its invariants, not the names it deletes
- [A reviewer's cited line is a sample of a class — sweep the diff before re-review](../../patterns/20260711-a-reviewers-cited-line-is-a-sample-of.md) — Sweep the diff before re-review
- [Pre-code gates filter spec defects; only diff review catches implementation defects](../../patterns/20260711-pre-code-gates-filter-spec-defects-only-diff.md) — Pre-code gates filter spec defects; only diff review catches implementation defects
- [Dry-run negative-grep verifies against their own fixtures](../../patterns/20260712-dry-run-negative-grep-verifies-against-their-own.md) — Dry-run negative-grep verifies against their own fixtures
- [Empty child-process output can be a sandbox denial, not a regression](../../patterns/20260712-empty-child-process-output-can-be-a-sandbox.md) — Empty child-process output can be a sandbox denial, not a regression
- [Async assertions under a non-awaiting runner pass vacuously](../../patterns/20260714-async-assertions-under-a-non-awaiting-runner-pass.md) — Async assertions under a non-awaiting runner pass vacuously
- [A freeze fixture's wrapper verify must assert a printed sentinel, not a filename or bare exit](../../patterns/20260715-a-freeze-fixtures-wrapper-verify-must-assert-a.md) — A freeze fixture's wrapper verify must assert a printed sentinel, not a filename or bare exit
- [A cell that changes a shared mutator surface re-runs the sibling suites of that surface — its own new suite is not enough](../../patterns/20260720-a-cell-that-changes-a-shared-mutator-surface.md) — A cell touching a shared guard/dispatch surface must re-run every sibling suite that exercises it, not just its own new suite
- [Local green is worthless if suites inherit harness env — hermeticity must be structural, and the release gate is the exact-tag CI](../../patterns/20260721-local-green-is-worthless-if-suites-inherit-harness.md) — Hermeticity must be structural, and the release gate is the exact-tag CI
- [Race tests assert structure, never scheduler luck — and a race harness that hides the child's stderr is itself a bug](../../patterns/20260721-race-tests-assert-structure-never-scheduler-luck.md) — And a race harness that hides the child's stderr is itself a bug
- [A scan scope set from assumption passes green while hiding the very bug it was built to catch](../../patterns/20260723-a-scan-scope-set-from-assumption-passes-green-while-hiding-the-bug.md) — Three times in one session a hand-chosen scan scope was one directory too narrow and reported clean. The scope is the finding, not the hits — derive it by measurement before you trust a green.
- [A system contradicting itself hides in the seam, because each half passes inspection alone](../../patterns/20260723-a-system-contradicting-itself-hides-in-the-seam.md) — One mechanism produces what another must consume, reclaim or check — and the contradiction survives every green run, because no unit test owns a handoff.
- [Clearing a red by widening the threshold is not the same act as correcting what is measured — prove which one you did](../../patterns/20260723-clearing-a-red-by-widening-the-threshold-is-not-fixing-the-check.md) — Both clear the red, both read identically in a commit summary, and only one leaves the guard able to detect what it exists to detect. A negative control is what separates them.
- [A red-first proof whose oracle can be fed by live-environment detection proves nothing about the code under test](../../patterns/20260724-red-first-oracle-fed-by-live-environment.md) — Reverting a version-pin constant stayed green locally because the machine's live CLI version equals the new pin — the assertion string was satisfied by live detection, not by the constant. A local red-first that can be fed by the environment is not a red floor; require an environment-independent proof.
<!-- bee:not-a-deferral: past-tense summaries of incidents in linked patterns, not promises to act later -->
- [A verify command that is a binary invocation is unowned by CI and rots silently](../../patterns/20260726-a-binary-invocation-verify-is-unowned-by-ci.md) — One cell's verify was a parity binary run; the scheduled build ran only the compiler and the test suite, so nothing re-executed it. A later cell grew the shared fixture, the binary's safety check refused the new shape, and that verify stayed red across an entire slice while build, suite and branch status all stayed green.
- [A harness that inherits ambient environment shrinks its own proof without ever going red](../../patterns/20260726-a-harness-that-inherits-ambient-env-shrinks-its-proof.md) — A parity harness inherited the launching shell's session identifier, which resolved to a session absent from the fixture, so the branch that serializes a full lane record never executed on any developer machine — and a real key-order break lived there. Both legs read the same environment, so correctness was never at risk; only the coverage silently shrank.
- [An empty-collection fall-through silently replaces the branch a test's name claims](../../patterns/20260726-an-empty-collection-fallthrough-replaces-the-branch-a-test-names.md) — A test named for a synchronization step's authoritative rebuild seeded no work records, so every case took the no-records shortcut; the assertions were real, the oracle was real, and the branch the cell existed to port was never executed. The removal proof — neutralize the seeding and require the test to fail — is what separates a named branch from an exercised one.
- [An impacted-test run computed after the commit selects nothing, and caps false-green](../../patterns/20260727-an-impacted-run-computed-after-the-commit-selects-nothing.md) — A worker committed its change, then ran run_verify.mjs --impacted-from-git, which diffed against the now-clean tree and saw only leftover uncommitted bookkeeping files — reporting 0 suites and capping the cell verify_passed:true while the change was in fact red.
- [A derivation the tooling already computes is worthless where doctrine forbids it](../../patterns/20260728-a-derivation-the-tooling-computes-but-doctrine-forbids-where-it-is-needed.md) — The impact registry already maps every source file to the suites that consume it, but a cell's verify is doctrinally forbidden from using it — so sibling-suite selection fell back to human memory, and two cells editing the same file made opposite guesses.
- [A scan set built from the git index crashes the very gate it feeds](../../patterns/20260728-a-scan-set-from-the-git-index-crashes-the-gate-that-guards-it.md) — A coverage gate listed its inputs with git ls-files — the index, not the working tree — so a deferred deletion left it reading a file that no longer existed; the ENOENT killed the process and took every assertion behind it into silence.
<!-- /bee:not-a-deferral -->
- [A contract written by one unit and read by another owes a row that crosses the seam](../../patterns/20260729-a-contract-written-by-one-unit-and-read-by-another-owes-a-row-that-crosses-the-seam.md) — A contract written by one unit and read by another owes a row that crosses the seam
- [A test selector that matches nothing reports green](../../patterns/20260729-a-selector-that-matches-nothing-reports-green.md) — A test selector that matches nothing reports green
- [A test run under a configuration must assert the configuration is live](../../patterns/20260729-a-test-run-under-a-configuration-must-assert-the-configuration-is-live.md) — A test run under a configuration must assert the configuration is live
- [An advisory check that is wrong survives, because it cannot cost anything](../../patterns/20260729-an-advisory-check-that-is-wrong-survives-because-it-cannot-cost-anything.md) — A false-positive matcher reported a reachable pointer as missing for months; two workers in one session read the warning, wrote it off as pre-existing noise, and moved on — a blocking check with the same defect would have been fixed the day it landed.
- [A guard test that has never failed proves only that the guard agrees with itself](../../patterns/lane-model-diversity-lmd-2-pitfall.md) — Falsify a new contract test with a temporary reverted mutation on both the refusal and admit arms before trusting it
