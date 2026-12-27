---
type: bee.area
title: "Workflow State — bee verdict check, the bee-verdict/1 protocol, its criteria lock and the acceptance runner"
description: "How bee decides one bee-verify-request/1 into bee-verdict/1 without running any command from the request: evidence_ref resolvers, the locked criteria that decide, self-reported never trusted, duplicate and late results, and why CI cancelled is unverified (dangling_evidence, criteria_changed_since_lock, identity_mismatch, ci_requirement_lowered, unknown_schema_version). Also acceptance plans and journey runs (bee verdict plan lock, submit, run; acceptance_off, plan_change_needs_approval, harness_replaced) and the decision from a run record (verdict decide, revoke, report; superseded_candidate, unstable_result, stale_result, criteria_change_unconfirmed, run_record_changed, uat_pending, commit_unreadable, target_unreadable), the policy acceptance.mode off, observe, enforce, the plan scope and the lock that only adds (scope_not_planned, scope_unreadable, case_no_evidence, read_back_missing, state_not_reset, policy_changed), the runner scratch folder and bee verdict reclaim (run_active, not_owner, outside_scratch, not_reclaimed, limit_reached, too_many_runs), the reason codes (case_not_run, case_skipped, runner_error, runner_timeout) and the merge refusal WORKTREE_MERGE_ACCEPTANCE."
timestamp: 2026-12-27
bee:
  id: workflow-state-verdict-protocol
  lifecycle: active
  areas: [workflow-state]
  required_context: [areas/verify-pipeline/ci-check-release-and-merge-gate.md]
  decisions: [verify-results D5, verify-results D6, behavior-acceptance D1-D12, "harness-v32 D1-D8, D12, D15, D17", "behavior-acceptance D13, D14"]
  sources: [docs/history/verify-results/protocol-r3.md (supersedes protocol-r2.md where they differ), docs/history/verify-results/CONTEXT.md, docs/history/behavior-acceptance/CONTEXT.md, docs/history/harness-v32/CONTEXT.md]
  authoritative_for: "workflow-state: the bee-verdict/1 verdict, the request evidence shape, .bee/verdict-criteria.jsonl and .bee/verdicts.jsonl"
  anchors: [packages/bee-rs/crates/bee/src/verbs/verdict/mod.rs, packages/bee-rs/crates/bee/src/verbs/verdict/unclear.rs, packages/bee-rs/crates/bee/src/verbs/verdict/trusted.rs, packages/bee-rs/crates/bee/src/verbs/verify/trust.rs, packages/bee-rs/crates/bee/src/verbs/verify/tree.rs, packages/bee-rs/crates/bee/src/verbs/verify/toml.rs, packages/bee-rs/crates/bee/src/verbs/verify/packages.rs, packages/bee-rs/crates/bee/src/verbs/verify/cost.rs, packages/bee-rs/crates/bee/src/uat.rs, packages/bee-rs/crates/bee/src/verbs/cells/rigor_floor.rs, packages/bee-rs/crates/bee/tests/trust_round_contract.rs, packages/bee-rs/crates/bee/src/verbs/verdict/decide.rs, packages/bee-rs/crates/bee/src/verbs/verdict/evidence.rs, packages/bee-rs/crates/bee/src/verbs/verdict/store.rs, packages/bee-rs/crates/bee/src/verbs/verdict/request.rs, packages/bee-rs/crates/bee/src/verbs/verdict/review.rs, packages/bee-rs/crates/bee/src/verbs/verdict/fields.rs, packages/bee-rs/crates/bee/src/verbs/verdict/plan.rs, packages/bee-rs/crates/bee/src/verbs/verdict/runner.rs, packages/bee-rs/crates/bee/src/verbs/verdict/policy.rs, packages/bee-rs/crates/bee/src/verbs/verdict/acceptance.rs, packages/bee-rs/crates/bee/src/verbs/verdict/report.rs, packages/bee-rs/crates/bee/src/verbs/verdict/scope.rs, packages/bee-rs/crates/bee/src/verbs/verdict/scratch.rs, packages/bee-rs/crates/bee/tests/verdict_protocol.rs, packages/bee-rs/crates/bee/tests/verdict_acceptance_contract.rs, packages/bee-rs/crates/bee/src/verbs/worktree/acceptance_door.rs, packages/bee-rs/crates/bee/src/verbs/verify/mod.rs, packages/bee-rs/crates/bee/src/verbs/verify/record.rs, packages/bee-rs/crates/bee/src/verbs/verify/run.rs, packages/bee-rs/crates/bee/src/verbs/worktree/git.rs, .bee/verify/acceptance-web/run-web-journey]
  verified_at: 2026-12-27
---

# Workflow State — bee verdict check and the bee-verdict/1 protocol

Read when: a waggledance verify request gets `unverified` and you need the reason, a verdict that was `verified` now reads `dangling_evidence`, a planned request is `rejected` or `unverified`, a right build reads `read_back_missing`, `duty_missing`, `duty_failed` or `map_gap`, `scope_unreadable` or `limit_reached`, a merge says `would block`, a killed run left a checkout or temp files behind, `bee verdict reclaim` keeps a folder, you add an evidence kind, profile or reason code, or you rename a protocol field.

## Why

The caller must not be able to talk its way to `verified`. Bee reads evidence it can resolve itself and decides in one pure function; a request only names where evidence lives. Nothing in a request is ever run: `rerun:<cell-id>` names a cell in the cell store, and bee runs that cell's own `verify` in a detached temporary worktree at `expected_revision`.

## Shape

- `bee verdict check --request <file>` prints `bee-verdict/1` and appends it to the store file .bee/verdicts.jsonl. Exit 0 for any computed verdict, 2 for an unreadable request or an unknown schema major (verdict `unverified`, reason `unknown_schema_version`, nothing stored).
- `bee verdict criteria lock --request <file>` appends to the store file .bee/verdict-criteria.jsonl: changed content gets revision+1 and the old row stays; an identical lock writes nothing.
- `bee verdict show --request-id <id> [--task-id <id>]` prints the newest non-stale stored verdict, exit 1 when none.
- The request carries `evidence: [{criterion_id, evidence_ref, executor, runs_file?}]` and an optional `acceptance` approval relayed by the caller. This evidence and approval shape is bee's own choice inside r3, which names the refs but not where they sit in the request; the caller should confirm it. Two more optional pieces are bee's own too: `ci.runs_file` (an offline runs list, as `evidence.runs_file`) and the approval's `scope` and `confirmation_ref` keys. Field names live in `packages/bee-rs/crates/bee/src/verbs/verdict/fields.rs`; one edit renames one.

## Rules that surprise

- Evidence resolves by prefix: `bee-test-record:<path>#<sha>`, `ci:<run_id>@<sha>`, `artifact:<path>@<sha256>`, `rerun:<cell-id>`. Paths are confined to the store root. An unresolved ref is `dangling_evidence`; a resolved ref at another revision is `stale`, never pass.
- The executor must match the ref kind (`bee-test`, `ci:github`, `rerun:isolated-worktree`, `reviewer` for artifacts). `self-reported`, `human` and any mismatch never pass.
- CI uses the `bee ci check` decision: failure or timed_out is `fail` (rejected); cancelled and pending are `missing` (unverified), because a cancelled run says nothing about the sha. A release still refuses on it through `bee ci check`.
- Once criteria are locked for a `request_id`, the locked criteria decide. A changed project, goal, task or expected revision gives `identity_mismatch`; a dropped or lowered required criterion gives `criteria_changed_since_lock`; a `ci` block that drops or lowers a locked required ci block (required off, a locked check no longer named) gives `ci_requirement_lowered`. The lock stores the ci block, so a changed block is a new lock revision. Criteria added after the lock are ignored.
- A request `ci: {required, checks}` with required true adds one required criterion `ci` that passes only when every named check has a success run on `expected_revision`, decided by the `bee ci check` function: failure is `ci_failed` (rejected), cancelled `ci_cancelled`, no run `ci_missing`, a run on another sha `wrong_revision` (unverified). The verdict never carries a field that lowers it.
- `accepted` needs `actor: human`, decision approved, the same request, an approval `scope` equal to the request's goal_id, task_id and expected_revision, and a `confirmation_ref`. The verdict echoes that scope and the ref under `acceptance`; an approval with the old bare `revision` key no longer counts. A declined human stays `declined`; `gate_bypass` never counts. Profiles code, bug and deploy report `pending_human` until then.
- A repeated `(request_id, event_id)` returns the stored verdict with `duplicate: true`. A result issued earlier than a stored one is stored with `stale: true`, reported unverified with `stale_result`, and `show` skips it.
- An open P1 review finding gives `fail` (rejected, reason `open_p1_review`) on every criterion when the request's `task_id` is a cell with an open P1, or on the criterion whose ref is `review:<session-id>` for a session holding one. It reads the review store through the same functions the cap door uses, so closed status and `p1_resolutions` count the same in both places; do not write a second reader.
- The verdict echoes project, goal_id, task_id, request_id, event_id, profile and expected_revision from the request at the top level; the request sets them, so `revision.matches_expected` is a courtesy and the caller compares the sha itself. Exit codes are in the r3 table; one test asserts them.
- X1 and X2 fixtures hold `__MARKER_DIR__`, which the test swaps for its temp dir, so a command that ran would leave a `PWNED*` file the test finds.

## The acceptance policy

- `acceptance.mode` is `off`, `observe` or `enforce`, and an absent key is `off`, so a project changes nothing by taking a new bee release (behavior-acceptance D2). The mode is read in `packages/bee-rs/crates/bee/src/verbs/verdict/policy.rs`; any other value is an error, never a silent `off`.
- This repo observes. Only the owner moves a project to `enforce` or removes a required CI job. Enforcing at once was rejected, because the request asked for an observed trial first.
- `off` stops the verbs that write a new plan, submit, run or decision. Reading, reporting and revoking stay, so a stored verdict is never stranded by a switch.
- The policy changes what counts as proof for new behavior work, not only the merge. The tester side of it is in `docs/knowledge/areas/doctrine-layer/per-task-route-tester-pairing-and-proof-floors.md`; the deep run stays a separate stage (`docs/knowledge/areas/workflow-state/deep-verify.md`).

## Acceptance plans and runs

The contract is `docs/history/behavior-acceptance/CONTEXT.md`, section Contract: acceptance-cli. These points are the why, and the choices the contract leaves open.

- A second verdict system was rejected: plans and runs extend `bee verdict`, so there is one decision path.
- Proof that cannot be opened is no proof, so a `pass` with a dropped evidence path leaves its criterion at `dangling_evidence` (D5). A `pass` that names no evidence, or only empty files, does not count either (harness-v32 D1).
- A kept evidence or read-back file is compared with its recorded sha256 each time a verdict is made or shown, not only at the run (harness-v32 D17). A check in the run record alone was rejected: the record stays whole while the file it points at is edited or removed, and the verdict kept saying `verified`. A confirmed failure does not depend on the file, so it stays.
- An `artifact` criterion is proven by a cited file and no run is read for it, so a new lock refuses `read_back` on it and a journey that covers it: both were accepted and ignored, which gave `verified` for a journey that never ran. The refusal is a rule of `lock`, never of `parse`, so a stored plan still loads.
- A criterion about a write sets `read_back`, so a pass also needs a file from a read-only view after the write (harness-v32 D2). Bee compares content only, so it cannot tell when the view was taken or that it changed nothing; the journey owns that.
- The comparison is on the bytes before redaction, against each `evidence` file. A refused write leaves the state equal, so a view before it and a view after it can be byte-equal, and a right build then reads `read_back_missing`. A label or the time of the view in each file keeps them apart. A read-back file over `evidence_max_bytes` is not stored and counts as absent.
- The report reads CI states from the stored verdict and does not call CI again, so it shows what was read when the build was judged. That read is separate from the one that decides the `ci` criterion, so a check that changes between the two can show another state.
<!-- bee:not-a-deferral: the text states how the program works now, it promises no later work -->
- The build under test must not supply its own journey. The runner writes the locked bytes over the checkout, and also removes a file that the build added inside a locked harness folder. A planted module there could shadow an import of the journey. Cost: a helper that a later feature puts in that folder needs a new lock. A plan can name a product file as harness, and the run then judges the locked bytes instead of the file of the build. Bee does not refuse this; the verdict and the report name each replaced file so that a person can see it (harness-v32 D17).
<!-- /bee:not-a-deferral -->
- Each journey gets its own checkout, results file and evidence folder, so one journey cannot write the results or evidence of another.
- Logs, results and evidence are first written to a scratch folder outside the store, so unredacted text never lands under `.bee/`.
- Redaction uses `has_secret` on each word, then on two and three words, and hides the last word of a match, because `password: value` is not one word. A private key is hidden as a block. It does not catch what `has_secret` does not catch.
- A journey runs in its own process group, which is killed at the time limit and also after a normal exit. A child that starts a new session gets away. An interrupt of bee itself does not reach the group.

## Scope, the lock that only adds, and the policy version

The contract is `docs/history/harness-v32/CONTEXT.md`, section Contract: acceptance-v32.

- The feature pages stay the only map. A plan quotes the line of a page item, so the page format does not change. A map in a second file was rejected because it would drift from the pages.
- The changed files are read so that git settings cannot hide one (harness-v32 D17): submodules are never ignored, and the history is read both as git shows it and without replace refs and grafts, and the two lists are joined. Reading only the real history was rejected because the checkout follows replace refs, so a file that only the replacement changes would then be run and not listed.
- Page items and `line` values match one to one. A short line that occurs in two items accounts for one of them only, so the plan cannot stay silent about the other (harness-v32 D3).
- The need for `scope` is a rule of `lock`, never of `parse`, so a plan that an older bee stored still loads.
<!-- bee:not-a-deferral: the text states how the program works now, it promises no later work -->
- Later locks keep the first `base`, so a new lock cannot move the start of the compare past work already done.
<!-- /bee:not-a-deferral -->
- The changed files come from the base of the plan and from the trusted base, joined.
- When no change is visible, the answer is `scope_unreadable` and never an empty list, because an empty list reads as nothing outside the plan. This covers no `base`, no common commit, and a merge base that is the build itself.
- Open limit: only files below the store root are compared, because the diff is relative to it. When the bee project is a folder of a larger repository, a change outside that folder is not seen.
- A lock that only adds keeps the case history of the earlier criteria revisions. Without that, a worker could add one trivial case, get a new revision with no approval, and rerun until a case that failed on this build passes. Only a change that is locked with `--reason` and `--approved-by` starts the history again, and after a submit the user confirms it. The report shows the name and the reason of each such later lock as a claim, in a code span with control characters removed and the length cut, because a caller writes both and could otherwise write lines that read as the report's own.
- The comparison for "only adds" reads the raw plan, so a key that bee does not know also needs approval.
<!-- bee:not-a-deferral: the text states how the program works now, it promises no later work -->
- The changed-file check compares the candidate with its merge base with the locked `base`, not with `base` itself. A compare that needed `base` as an ancestor left a build on a branch cut before main moved unverifiable for ever, because a later lock keeps `base`. A merge into the build of main commits that are newer than `base` shows their files as unplanned. When main and the branch merged each other there is more than one merge base, and bee unions the changed files of all of them, because the compare from one alone hides files.
- A feature has one scope item. With two items of one name there is no way to say which one a later lock changed.
<!-- /bee:not-a-deferral -->
- A run of an older acceptance policy still counts where it failed. Only its passes are dropped, because a newer rule cannot turn a seen failure into a pass.
- Open limit: a lock that only adds may add a journey that covers an old criterion, and that journey supplies its own command. It cannot wash out a failure, but it can report a case that no other journey ran.

## The trusted base of the target and the default branch (`target_unreadable`)

Read when: a verdict or `bee verify affected` says `target_unreadable`, or a duty or an unplanned file appears that the base of the plan does not explain.

A branch can choose the base of its plan: `--base` at a lock, or a late lock while HEAD already holds a weaker map. So `verified` from that base alone proved nothing about main (contract:trusted-target). The verdict, the merge door in `enforce` and `bee verify affected` and `full` therefore also hold the trusted base: each merge base of the candidate and HEAD of the main checkout, the target, joined with the merge bases with the default branch, whatever branch the main checkout stands on. The default branch is the one that `refs/remotes/origin/HEAD` names, else `main`, else `master`. All are read with replace objects and grafts off. The base of the plan or of the caller only adds. No caller, flag, bee config key or variable chooses it.

- Rejected: the target alone, the default branch only for a candidate that the target already holds. A main checkout on a branch that had made the map weaker took a worktree that broke the code: `affected` and the verdict said `verified` and the `enforce` door merged it, and the check of main never ran.
- The local default branch is read first when it lacks the candidate, and the remote-tracking ref only when the local one is absent or holds it: a local main with commits that are not pushed made each verdict fall when the older `origin/` copy came first.
- A candidate that HEAD of the main checkout already holds has itself as merge base, which proves nothing, so bee takes each trusted base that a `submit` or a decision stored for it. The same applies to the default branch when it holds the candidate. Each row also stores, by name, the bases that came from the default branch (`default_bases`), and such a base counts for that branch after the merge, whatever branch the main checkout stood on. A row without the field counts for the default branch only when it names that branch as `target_branch`. A base of another branch adds duties and never stands for the default one.
- Rejected: only the name of the target branch in the row. A right verdict of one checkout on a branch fell to `unverified` after its own merge, and the way out that the text named stored nothing, because an equal `submit` answers `unchanged`.
- With no `refs/remotes/origin/HEAD` and both `main` and `master`, one name is a guess that a new branch can take, so bee holds the bases of both and needs one of each. When a configured `origin` tracks exactly one of them, that one is the default. A remote-tracking ref with no `origin` remote decides nothing, because `git update-ref` writes one.
- No default name is left out. Rejected: leaving out a name that shares no history with the candidate. After main was started anew, with the old `master` still there and the main checkout on a branch of it, main was the name without shared history, so a broken build was `verified` and no duty of main counted. The price: an old orphan branch beside the default gives `unverified` until a person records the default with `git remote set-head origin --auto`, or removes or renames that branch.
- `bee verify` without `--base` uses the same default branch. Rejected: the fixed list `main`, `origin/HEAD`, `master`, which compared with an old `main` in a repository whose default is `master`. `git remote set-head origin --auto` is the way out for an old unused branch.
- With no default branch, or no base of it, the answer is `unverified` with `target_unreadable`, never `rejected` for this alone. The bases of the target still hold their duties. A row then stores no base when the target already holds the candidate, because a later row on the default branch would pass the base of another branch off as its own.
- Rejected: the upstream or the `origin/` copy of the branch that is checked out. A branch pushed its own weaker map and then broke the code, and its pushed commit became the trusted base of a false `verified`. The same rule gave `unverified` for ever to a branch that was never pushed, although `main` was there.
- A merge into the branch of the main checkout holds that branch and the default branch. So one checkout on a feature branch is judged against the default branch and can be `verified`. The price: what that branch has ahead of the default one shows as changes of the build from the default base, so a file outside the plan scope is `scope_not_planned` and a check that the branch changed is `map_weakened`.
- After a merge into the default branch, a verdict with no stored base of the default branch reads `unverified`. The way out is a new commit of a change on another branch, then `submit` and `decide`.
- A repository whose default branch has another name than `main` or `master` and has no `origin/HEAD` gets `unverified` for each build. `git remote set-head origin --auto` records it where there is a remote.
- A project that works directly on main with no remote gets `unverified` from the verdict and `affected`. The owner chose this. The way out is to commit on a branch that is not the default one.
- Open limit: `refs/remotes/origin/HEAD` and the branches it names are refs of the local repository, so a person or agent that rewrites them chooses the base. Bee reads no other proof of which branch is the default.
- A passed record counts for a duty only when it ran the same check: the record stores the identity of each check, without the `@base` or `@trusted` suffix. A record from before this counts for a duty of a base only when it names that base. Rejected: match by name, because a weaker check of another base then proved the check of main.
- Where main and the branch merged each other there are several merge bases and bee holds them all. A check that main changed after one of them then reads as `map_weakened` of the branch; a logged decision does not close it, and the build stays unverified.

- `bee verify full` asks only whether each behavior works, so on a commit that a default branch already holds the missing base is no reason, and the run gives main its baseline. A full pass still proves nothing for a verdict. Rejected: one rule for every stage, because with no remote, and right after each push, no full run on main could pass and upkeep stayed due.

## Git that cannot answer (`commit_unreadable`)

Read when: a verdict or `bee verify` says `commit_unreadable`, `git cannot read <path> at <commit>`, `is not UTF-8 text`, `is a link, no file` or `git cannot say where the project stands`, a partial clone is offline, or `core.bare`, `core.worktree` or a `GIT_*` variable is set.

A file that git cannot read must never count as a file that is not there: in a partial clone with the remote out of reach the pages of main read as empty, a broken build was `verified` and the `enforce` door merged it. So one reader of a commit gives three answers, absent, read and unclear, from the listed tree. Only a path that is surely not in the tree is absent; all else is `unverified` with the commit, the path and why, and a failed check still rejects. Unclear is also a page, a config or a manifest that is no UTF-8 or does not parse, and a link or a folder where a file belongs: a single byte that is no UTF-8 in a page of main once merged a broken build. A page whose `bee-map` block is invalid keeps its own rule, `page_invalid`. So is a page whose file name is no text: two such names read as one, and the last one won. An unclear part of the default branch blocks each branch, also the one that would repair it; the way out is that a person repairs it on the default branch. A plan locked before that repair stays `unverified`, also after the repair is merged into the branch, so the second step is a new plan with a new request id. Blobs are read by object id and paths as bytes, so a folder name that is no text refuses nothing. Rejected: the repair of each reported case, because the next reader with `.ok()` lost the next duty.
- Where the project stands comes from the `.git` above it, and git must agree (inside a work tree, the same prefix). Rejected: `rev-parse --show-prefix` alone, whose failure read as "top folder" and gave `verified` with no duties under `core.bare` or `core.worktree`.
- The cost scan reads a script for cost and for commands that go outward; it is no duty. So it follows a link inside the tree of the same commit, one part of the path at a time as the system does, and reads bytes that are no UTF-8 with replacement marks. A name that the scan tries and does not find is absent, also behind a link. A `..` in a command is resolved against the links of the same tree, because the command `sh scripts/../real.sh` behind a linked folder runs another file than the text says. A link that leaves the commit (outside the repository, or to a file that git ignores) is not scanned, like the same path without a link (owner ruling, 2026-12-27). Only an object that git should give and cannot, and a loop of links, stay unclear. Rejected: unclear for each miss behind a link, which refused right builds with `make -C` or an optional sourced file; and `..` in a link target resolved as text, which hid an outward command. The path that the scan reads on has one `..` for each folder of the project that it leaves; the `../` name of a changed file outside the project is no such path, and using it hid an outward command of a project two folders deep. A script with a NUL byte and bytes that are no text is a program and is not scanned. Rejected: the strict rule of a page, which refused right builds with a linked script or Makefile.
- A `Cargo.toml` is unclear when bee cannot read its package name, its workspace members or its dependencies reliably: a line by line reader lost the dependency of a broken or unusually written manifest and a broken build was merged. So the whole text is parsed as TOML and any part that is not understood or not closed makes the file unclear. Rejected: skipping such a line, and a new TOML crate (no new dependency). A file with no package and no workspace, one with dependency tables and no package, and a lone CR as line end are unclear too: Cargo refuses the first two, and bee read all of them as "no dependency". A file that must stay broken takes another name, such as `Cargo.toml.in` (owner ruling, 2026-12-27).
- Each dependency that a manifest names is resolved to a package folder of the commit, surely outside it, or unclear; there is no fourth state, because each silent miss (a `[patch]` path, a named or higher workspace root, a linked folder) let a broken build merge. Outside is a registry or git source, a path that leaves the repository, a folder with no tracked file and a submodule; a Cargo `path` to such a folder is outside only when git ignores it or it is a submodule, and is unclear else, because a member behind a link reads its `..` from the place of the link and lost the dependency. A dependency on an npm name needs each folder with that name, and a `workspace:` name that no `package.json` holds is unclear; a plain version with no local package stays a registry source. For a bee project in a subfolder, the names of the `package.json` files that git tracks outside the project count too, because a plain range on a sibling package was dropped in silence; one of them that bee cannot read is unclear only when a dependency leads to it, so an unrelated broken file elsewhere in the repository blocks nothing. A workspace root is read also above the bee project, from the same commit. `exclude` is followed as Cargo compares it, by plain path prefix; a glob in it that could reach the package is unclear. A patch or replace path is a need of each package of that workspace: this plans a check too much at times and loses none, also when the crate comes in through a registry crate. Rejected: matching the patched name against each dependency, because it misses that registry crate. A local path in npm `overrides`, Yarn `resolutions` or `pnpm.overrides` is treated the same way, for each npm package at or below that `package.json`. Not read: the file `config.toml` in a `.cargo` folder, and a source file of another folder that a target, a build script or an include names.
- The folder of a tracked file that is an npm source, a `link:` folder with no `package.json` and a folder whose `package.json` has no name are nodes of their own: the package above needs the node, and the node needs what that package needs, so a page of the node folder keeps its duties. Rejected: resolving a tarball to the package that holds it, because a package is no need of itself and a changed tarball planned nothing for its own user; unclear, which refused each build of a right project; and a node with no needs, which lost the duties of a page that touches only the linked source folder. `file:`, `portal:` and a Cargo `path` to a folder with no package stay unclear, and so does a Cargo `path` to a file.
- A workflow record that bee cannot read is no user test approval and no free pass for an owner-first file: the user gate, the lane class of that gate and the rigor floor use the store reader that drops a byte order mark, so the lane file does not speak over a live record.
- The merge door refuses while a config layer that can name the mode (global, `.bee/config.json`, and `config.local.json` beside it) is there and is no JSON object, in each mode, because the config reader skips it and `enforce` was lost. Each git call of verify, the verdict and the merge also drops the variables of the caller that choose a repository, a work tree, an index, objects, a shallow file, a namespace, replace refs or grafts, so the folder alone chooses. Rejected: a list of those variables at each call site, because one site kept them all and `GIT_DIR` on a bare copy gave `verified` with no duties.

## A store file that is there and unclear (`store_unreadable`)

Read when: a verdict or the merge door says `store_unreadable`, or a cell file, `state.json`, a workflow state, a run record or a verdict row is cut in half, is `[]` or cannot be opened.

The store readers skip what they cannot parse, so a broken cell file or record hid a failed check or a promise and the verdict read `verified`. Each print of a verdict therefore looks at the files it rests on and lowers `verified` to `unverified`, with one `map_gaps` row for each file; `rejected` stays. A file that is not there stays absent, also a run folder with no record. A file that parses and names another feature or commit belongs elsewhere; one that does not parse counts, because bee cannot tell whose it is.

- One function reads the JSON of a store file for this check and for the readers, and it takes a byte order mark away: an editor on Windows adds it, and a check that stripped it called a file clear that the reader then skipped, which hid an open P1 (fourth trust round).
- `bee verify affected` and `full` do not judge the store (ruling 2026-12-27); the verdict and the door do.
- Open limit: a deleted store file reads as absent, and so does `.bee/cells` or `.bee/reviews` that is a file, not a folder.
- After a person repairs the file, run `bee verdict decide` again, because the stored row keeps the reason.

## Scratch folder, reclaim and limits

The contract is `docs/history/harness-v32/CONTEXT.md`, section Contract: acceptance-v32, part Runner.

- Only an owner record and a run id select what is removed. A sweep by folder name was rejected: it would remove a folder of another store or of a user.
- One type owns the folder and its drop is the only removal of a run folder, so a normal end, an error and a reclaim cannot differ.
- The marker file is removed last, so a removal that stops halfway can run again. An empty folder at the recorded path counts as owned, because a kill between the creation of the folder and of the marker leaves exactly that, and it holds nothing to lose.
- When an entry cannot be removed, the cleanup does not go on by path (ci-red-2-139 C2), so other entries and the git checkout can stay; the run reads `not_reclaimed`, and `bee verdict reclaim` removes the rest once the entry is free. Rejected: a walk by path that went on after the error. A surviving journey process could swap a folder for a link during the walk, and files outside the scratch folder were deleted in 22 of 800 real runs (16 of 400 with a 20 us swap gap, 6 of 400 with 300 us), against 0 of 800 with the standard recursive removal.
- Files go first and the git worktree entries after, by path, only for checkouts that are gone. So git never deletes through a path that a journey replaced with a link.
- A bare `git worktree prune` is not used, because it also drops stale entries of the user.
- The kernel says who is alive: a run holds an exclusive lock on `alive.lock` in its run folder from before the owner record until its scratch folder is gone, and a run is dead only when a reclaim, a sweep or the `max_runs` count can take that lock. Reading `/proc` for the recorded pid was rejected: workers of one machine run in separate PID namespaces and share the store and the temp folder, so a live run of one sandbox read as dead in another and lost its scratch folder and worktree entry. A lock error keeps the run with `run_active`. So does a missing lock file, unless pid, start time and PID namespace prove that the process ended. The reclaimer holds the lock while it removes, so two reclaims cannot meet. A run that is kept for this also takes a `max_runs` slot; `bee verdict reclaim` lists it in `kept` with the reason.
- Pid and start time only decide whether the group of an orphan journey is ended, and only in the PID namespace that the record names, so a pid of another sandbox or a reused pid is never signalled. A reclaim from another namespace removes the files and leaves that journey alive. When the first process of a journey is gone, its group cannot be proved and nothing is signalled, so a child of it can live on.
- Limits are off until a project sets them, because the figures of one repository are no common limit (harness-v32 D8).
- The checkout of a journey is inside the measured folder. A `max_entries` or `max_bytes` below the size of one checkout therefore stops the run before a journey starts, and each case reads `limit_reached`.
- The journey that passes a limit keeps no evidence and only the end of each log, so read `limit_hit` in the run record first.
- Limits are sampled while the journey runs, so a fast write can pass a limit before the stop, and a file that lives shorter than one sample is not counted in the peak.
- `evidence_max_bytes` holds for each file, not for the sum.
- A confirmed failure in a run that hit a limit or left its folder stays a failure. Only the other cases become missing.

## The decision of a planned request

- `decide` builds a request and `check` receives one; both reach one judging function. A second path was rejected because a caller could then pick the softer one.
<!-- bee:not-a-deferral: the text states how the program works now, it promises no later work -->
- A planned request is ordered by arrival, not by `issued_at`. A caller sets `issued_at`, so a time from the future would have made each later decision `stale_result`. The candidate build does the work that time did.
<!-- /bee:not-a-deferral -->
- A result that cites a run of another build is stored stale even when the request names the current build, so an old result cannot replace the current verdict.
<!-- bee:not-a-deferral: the text states how the program works now, it promises no later work -->
- A gate record names no build. A uat approval counts only when it is later than the submit of the current candidate; a context approval confirms a criteria change only when it is later than that change. Cost: an approval given before the submit must be given again.
- `--approved-by` of `plan lock` is a claim. After the first submit only a newer context gate of the user confirms a changed plan. A lock that gives a base to a plan with none counts as a change even when it only adds, because the caller picks that base and can pick one behind a weakening; without that rule the name alone turned `scope_unreadable` into `verified`. Before the first submit a changed plan needs only the two flags: no verdict exists yet, and a first lock under a new request id needs no name at all.
- A stored verdict is judged again each time it is printed: superseded build, older criteria, revocation, unconfirmed change, changed or missing run record, and a run newer than the one it rests on. The last one reads `stale_result`: a failing run must not sit unread under an old `verified`. The uat gate and CI are read only by `decide` and `check`, so `show` does not see a later change of them.
<!-- /bee:not-a-deferral -->
- A broken run record of any run of the same build blocks that build, because the lost run may hold the other half of an unstable case. The way out is a build with another tree or a new criteria revision.
<!-- bee:not-a-deferral: the text states how the program works now, it promises no later work -->
- `decide` reads no decline. A user decline reaches a verdict only through a `check` request, and a later `decide` shows the gate state again.
<!-- /bee:not-a-deferral -->
- An artifact criterion with no case has no proof that `decide` can build; only a `check` request can cite the file.

## The duties of the feature map

Read this part when a verdict reads `duty_missing`, `duty_failed` or `map_gap`, or a merge prints open duties. The contract is `docs/history/feature-map-dev/CONTEXT.md`, section Contract: verify-v33.

- The duties are computed for the commit of the verdict each time it is made or printed, from the pages of that commit and of the locked base. A copy kept only in the stored verdict was rejected, because a verdict made before a failed run of the same commit would then hide it.
- A later print can only lower a stored verdict. After a passed `bee verify affected`, run `bee verdict decide` again; `show` alone keeps the old reasons while its `duties` already read `passed`.
- The map counts when a page of the commit or of the base has a block, also an invalid one. Without that the verdict has no `duties` key and nothing changes, also when the config has `verify.required` items. Reading only the commit was rejected: a build that removes the map would remove its own duties.
- A failed item or red tests of any affected or full run of the commit reject, also for a behavior that journeys cover, and a later green run of the same commit does not clear it. An item that failed only because the verdict case failed is not counted: the case history of the verdict already judges it, and a confirmed change of the criteria must be able to start that history again.
- A pass of an affected run counts only with its evidence files unchanged and its scratch folder reclaimed. So an item that a journey case proved, which has no evidence of its own, never counts as a second proof.
- `verify` of the config is read from the store checkout with the committed `.bee/config.json` of the candidate laid over it. The candidate alone was rejected because a local setting of the store would be lost.
- A verdict counts no approval of a map change, also not from a `map_approval` that an older bee stored in an affected record, and it takes that key out of a stored verdict. The record is written from the flags of a caller, so it proves no person. See `docs/knowledge/areas/verify-pipeline/feature-map-plan.md`.
- An affected run with `--request-id` does not run a duty that journey cases cover, so it records no failure of a kept base check for that behavior.

## Reason codes

The whole set is the `reason_codes!` table in `packages/bee-rs/crates/bee/src/verbs/verdict/fields.rs`. The plain sentence and next step that `verdict report` prints for each code is in `report.rs`.

- `rejected` means a confirmed failure. A gap (a case not run or skipped, a runner error or timeout, a wrong build or criteria revision) is only `unverified`, because it says nothing about the build. A failure beside a gap is `rejected` and lists both (behavior-acceptance D6).
- `unstable_result` has no retry that clears it. One case that failed and passed on the same git tree and criteria revision stays `unverified`, so an empty commit or a second run cannot wash out a failure (D7). Only a new tree or a new criteria revision does.
- `verified` is not release eligibility. UAT and release state are separate fields, so read `release` before you treat a build as shippable (D8).

## The merge door

Read this part when `bee worktree merge` refuses with `WORKTREE_MERGE_ACCEPTANCE` or prints `would block`.

- Observe looks before the full suite door and the CI door and writes its row after them, so a merge that an old door refuses still leaves evidence of what the new policy would have done. Enforce looks only after them, because a full suite run takes long and an earlier look would be old.
- In observe the door has no way to stop a merge, also when the audit row cannot be written. In enforce it refuses what it cannot read. This differs from the CI door, which passes a worktree with no readable head.
- The verdict readers skip a line they cannot parse. The door does not: a skipped line can hide a newer submit, a revocation or a rejected verdict, so an unreadable line makes the store unreadable.
- In `off` the door only names the open duties of the worktree head against the head of the main checkout. Journey cases are not counted there, and anything it cannot read prints nothing, because `off` must never stop a merge.
- The door asks for `verified` on the worktree head, not for release eligibility. A pending UAT does not stop the merge.
- The door looks once, before the merge queue. A commit that lands in the worktree while the merge waits is not judged.
- A direct edit of a verdict store file is refused by the write guard. This stops an agent's edit tool, not a process that writes the file.

## What the policy does not prove

- With `core.preferSymlinkRefs` and packed refs a right build reads `unverified`.
- Bee and the worker run as one system user. The digest and the write guard catch an edit of a run record; they do not stop a process that writes both the record and its index row.
- `bee gate` defaults to `--actor user`, so a record says that a user approval was entered, not that a person typed it.
- Bee cannot prove who wrote a plan. The dispatch record shows the worker, and keeping the Verifier and the code worker apart is a rule, not a check.
- The acceptance journeys left the repository, because one run made too many files (remove-old-tests D10). The kept checks are `verdict_protocol.rs` and `verdict_acceptance_contract.rs`. Their journeys print lines that the test wrote, so no kept check judges a build by what a user of that build sees.
- No automatic check: `verdict report` and `verdict revoke`; the `release` field, and a user approval that makes a build `eligible`; the refusals of `off`, and a merge in `observe`; a plan that changes with no approver, a build that changes its own journey, and one case with two different results. The harm of each one is in `docs/history/remove-old-tests/reports/acceptance-removal.md`.
- The unit tests of the verdict code that covered some of these points are gone (remove-old-tests D1).
- The four sample tasks of the plan template were planned by an agent that had only the template, and the binary locked the four plans (behavior-acceptance D14). The web trial is an isolated sample application in this repo with a real browser; it proves nothing about a real application project (behavior-acceptance D13).
- The harness-v32 case matrix is not part of the repository and no check runs it; only narrow cases went into `verdict_acceptance_contract.rs` (harness-v32 D12).
- The kept checks read CI from a stored list or a fake `gh`, so they prove what bee decides from a CI answer and not that GitHub gives it.
- The web journey under `.bee/verify/acceptance-web/` drives a sample application. It is no proof about a real application project (D13).

## No text asks an agent for a green word

A hint that said to close each open gap, beside a guide that gave `--approved-by <name>`, led an agent to write its own approval (session h64-4, 2026-12). Each hint for an open result therefore says what the agent may do, what only the owner can confirm, and that the run may end as `unverified` with the list of what is missing. Rejected: removing the flags, because an old command would then break. A text rule in `packages/bee-rs/crates/bee/tests/repository_text_rules.rs` refuses a shipped sentence that names `--approved-by` outside a usage line without naming the owner, and one that says what value to put there, also when it names the owner. Rejected: a hint that says the flag takes the name of the owner after their answer, because the agent that reads it then fills in the name itself. It reads words only, so it does not prove that a new text presses on nobody.

A judge record has `PASS` and `FAIL` checks only (`bee cells judge-record`). A judge that cannot run a check has no `unverified` value there.

## Not done, and guesses

- "Ran 0 tests when tests were expected" is covered only for a test record with no commands, not from a per-criterion expected count. Guess: the caller's expectation belongs in the criterion if it is needed.
- The `rerun:` run has no timeout. Find the fixtures with `ls packages/bee-rs/crates/bee/tests/fixtures/verdict`.
