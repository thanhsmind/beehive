# Harness v3.2 — Context

**Feature slug:** harness-v32
**Date:** 2026-12-25
**Shaping session:** complete
**Scope:** Deep (acceptance runner, acceptance plan, agent prompts for all host projects)
**Request:** waggledance corr beehive-harness-v32-20261225-087d115d, run-f6023b88f52157c8. The owner gave the PRD v3.2 and 39 cases (H01 to H32, P01 to P07).
**Base:** main and origin/main at 7c45c56b1. That commit already holds behavior-acceptance and remove-old-tests.

## Feature Boundary

A project that installs bee gets the same proof policy in the prompts and in the program. The program refuses proof that does not show the result, names each entry point that did not run, and reclaims only its own scratch space. No merge, push, release or change to a real user project is part of this work. No heavy end-to-end suite comes back to this repository.

## What exists already and stays

`bee verdict plan lock|submit|run|decide|check|show|report|revoke`, the modes `off`, `observe` and `enforce`, the merge door, the feature map of `bee-verifying`, `drive --fast` and `drive --full`, `bee-verify-upkeep`, the judge record and the core journeys. This work adds no second map, driver, verdict store or schedule.

## Locked Decisions

| ID | Decision | Rationale |
|----|----------|-----------|
| D1 | A `pass` with no stored evidence does not count. | The open limit of behavior-acceptance D5; H04, H20. |
| D2 | A criterion about a write sets `read_back: true`. A pass then also names a second evidence file, from a read-only view after the write. | PRD 5; H04, H24. |
| D3 | The plan links to the feature map through `scope`. The map stays the only source. Bee reads the page and refuses a plan that is silent about one of its entry points. | PRD 5; H22, H23, H24. |
| D4 | Bee compares the files that changed since the first lock with the paths of `scope`. A file outside them makes the build unverified, and the verdict names the file. A confirmed failure still gives rejected. | PRD 5; H09, H10. |
| D5 | A new lock that only adds proof needs no approval. A lock that removes, weakens or excuses anything needs it. | PRD 5: the scope can only grow by itself; H13, H30. |
| D6 | The run and the verdict carry the policy version. A pass from an older policy must run again. An old failure stays a failure. | PRD 11.4; P06. |
| D7 | The runner owns one scratch folder for each run, with an owner record in the store. Only a run id can select what to reclaim, never a path. | PRD 6.2 and 7; H17, H18, H29, H32. |
| D8 | Limits are optional project config. Without them bee measures and reports, and does not invent a limit. | PRD 7: the figures of this repo are not a common limit; H16. |
| D9 | The prompts stop asking for new tests by default, in every acceptance mode. A project that requires tests keeps its rule. | PRD 1, 11; P01, P02, P05. |
| D10 | The rule about unlikely risks has one home: `expertise/behavior-acceptance.md` ("Which risks count"). Other texts give one line and a pointer. The worker, tester and reviewer prompts carry the short rule itself, because a worker can skip a pointer. | PRD 6.1, 6.3; H27 to H30. |
| D11 | A cap line `green:live <feature>@<entry> — <path>` whose path does not exist is refused. | PRD 5; H31. |
| D13 | In a bug fix, a test cell can cap with `green:live` or `green:red-first`. | Baseline P02: a tester with sufficient live proof cannot cap today, because the floor of the class bugfix asks for a red that the tester has no build to show. |
| D14 | A test cell can cap with an empty file list and no commit, in every lane, when its proof meets the floor. Each other cell still needs a file. | Baseline P02 and the worker of hv32-4: the cap refuses `files_changed` that is empty, so a tester with sufficient proof must make a file. |
| D15 | The changed files are read from the merge base of `base` and the candidate. Since contract:trusted-target the base of the plan only adds: bee also reads from each merge base of the candidate and HEAD of the main checkout and from the base of the default branch, and without a base of the default branch the build is `unverified` (`target_unreadable`). | Matrix H22: main moved after the branch of the build was cut, so `base` was no ancestor. The build could then never be verified, and no legal step could correct it. |
| D16 | An upgrade replaces a role description in `.bee/team.json` or in the config when it is equal to a default text that bee shipped before. Each other description stays. The plan of a tester cell names no test file as an artifact that must change. | Case P06: after the upgrade `bee team show` still told the leader that the role `test` authors tests red-first. Case P02: agents added a test because the cell listed `tests/*` as a real change. |
| D17 | A `pass` counts only while each stored evidence file is there and has the recorded sha256. A new lock refuses `read_back` on an `artifact` criterion and a journey that covers one. The changed files include a changed submodule, whatever the git settings say. The verdict and the report name the harness files that replaced files of the build. | The independent tester got `verified` with a hidden submodule change, with a `read_back` that nothing read, and after the evidence was removed. |
| D12 | The acceptance matrix lives outside the repository tree that ships. No check runs it. Only narrow contract cases enter `verdict_acceptance_contract.rs`. | The owner decision of 2026-12-25 on light core journeys. |

## Contract: acceptance-v32

All fields are additions. `bee-verdict/1`, `bee-verify-request/1`, `bee-acceptance-plan/1` and `bee-acceptance-run/1` keep their names. A stored plan without the new fields still loads.

**Plan field `scope`.** A list. Each item has one of two forms:

```json
{"feature":"approve","paths":["src/review/**"],"entry_points":[
  {"id":"list","line":"Approve button in the list","cases":["approve-list"]},
  {"id":"detail","line":"Approve button on the detail page","out_of_scope":"the detail page does not call this rule"}]}
{"paths":["docs/**"],"no_effect":"text only, no program reads it"}
```

- A new lock with the profile `code`, `bug` or `deploy` and at least one journey needs `scope`. Without it: exit 2, kind `invalid_plan`. Relocking an unchanged older plan stays `unchanged`.
- `paths` has one glob or more. `**` crosses folders and `*` does not.
- An entry point has a unique `id` in its feature and exactly one of `cases` or `out_of_scope`. Each case exists in the plan and belongs to a required criterion. Each feature item has at least one entry point with cases.
- The page is `.bee/verify/verify-app/features/<feature>.md` in the project that the lock reads the harness from. When it exists, each list item below the heading that starts with `How to get to it` must contain the `line` of an entry point of its own: one entry point accounts for one item. Bee compares without regard to case and joins wrapped lines and repeated spaces. If an item has none, the lock is `invalid_plan` and the problem quotes the item. `line` is necessary when the page exists.
- No page is not an error. The verdict then says `mapped: false` for that feature.
<!-- bee:not-a-deferral: the text states how the program works now, it promises no later work -->
- The first lock stores `base`, the HEAD commit of the project. Later locks keep it. Bee compares `base` with the candidate, and also the trusted base of the target (contract:trusted-target): each merge base of the candidate and HEAD of the main checkout, joined with the base from the default branch of the repository (`refs/remotes/origin/HEAD`, else main, else master; the local branch first, then the remote-tracking ref when the local one is absent or holds the candidate). When the checkout or the default branch already holds the candidate, bee takes the bases stored at its submit or decision; each row also stores by name the bases that came from the default branch (`default_bases`), and such a base counts for it after the merge; a row without that list counts for the default branch only when it was recorded with that branch as its `target_branch`. With no `origin/HEAD` and both main and master, the one that a configured `origin` tracks alone is the default; else the bases of both hold and no name is left out, so a name that gives no base leaves `target_unreadable` (snav-24, which ends the rule of snav-23 that left out a name with no shared history). `bee verify full` on a commit that the default branch already holds needs no such base. A part of a commit that git cannot read gives `unverified` with `commit_unreadable`, never an empty result (snav-22). So does a part that is there and unclear (no UTF-8, does not parse, a link or a folder where a file belongs) and a project whose place git cannot say (snav-23). The upstream of a feature branch is never read. Without a base of the default branch the reason is `target_unreadable`. The compare starts at the merge base of `base` and the candidate, so a build on a branch that is older than the locked HEAD still shows all of its own changes. When the two have no common commit, when that commit is the candidate itself, or when an older plan has no `base`, the reason is `scope_unreadable`. An older plan that gets `scope` in a later lock stores the HEAD of that lock as `base` only when no build was submitted yet; after a submit the lock needs `--base <commit>`, and refuses without it. A lock with `--base` always needs approval, and is refused when a `base` exists. When `base` equals the candidate, the reason is `scope_unreadable`, because no change is visible.
<!-- /bee:not-a-deferral -->

**Lock that only adds.** It needs no `--reason` and no `--approved-by`, its event has `widened: true`, and it does not cause `criteria_change_unconfirmed`. It is true only when each old criterion, journey, harness file, CI rule and scope item is still there with equal content, and the change consists only of: a new criterion with cases; new cases in a criterion; a new journey; a new criterion in `covers`; a new harness path outside each old harness path, when none of its files exists at `base` and none matches a `paths` of the scope; a new feature item; a new entry point with cases; an `out_of_scope` entry point that now has cases. Every other change, also a new file inside an old harness folder, a new `no_effect` item or a new path in an old item, needs approval as before.

**Verdict.**
- `entry_points`: `[{feature, entry_point, mapped, state, cases, reason}]`. `state` is `passed`, `failed`, `missing` or `skipped`. `skipped` is only for `out_of_scope` and carries its text in `reason`. A plan with no `scope` gives an empty list, empty `unplanned_files` and no scope reason.
- `unplanned_files`: the changed files that match no `paths`. Files in `.bee/` do not count, except `.bee/verify/`. Files of the harness do not count. One or more gives `unverified` with the reason `scope_not_planned`. When git cannot give the list, the reason is `scope_unreadable`. A failed case beside it gives `rejected`, and both reasons are listed.
- `policy`: `bee-acceptance-policy/2`.
- `report` prints each entry point with its state, and each unplanned file.

**Result lines.**
- An evidence file counts only when it is not empty. A `pass` with no evidence file that was kept and counts: the criterion is missing with `case_no_evidence`.
- A criterion with `"read_back": true`: each `pass` line also has `"read_back":"<file in the evidence folder>"`, which is not empty and whose content differs from each file in `evidence`. If it is absent, not there, empty or the same content: missing with `read_back_missing`. The case in the record and in the verdict shows `read_back` as `{path, sha256}`.
<!-- bee:not-a-deferral: the text states how the program works now, it promises no later work -->
- A line `{"reset":"failed","after":"<case>","reason":"<text>"}`: this line has no `case` and is a valid line; `after` is information only. Each case on a later line of the same journey is missing with `state_not_reset`, also when it says `fail`. The journey in the record lists `reset_failures`.
<!-- /bee:not-a-deferral -->

**Policy.** The run record, the run event and the verdict carry `policy`. A pass from a run with another or no policy is missing with `policy_changed`. A stored `verified` verdict from another or no policy shows as `unverified` with `policy_changed`. A stored failure stays.

**Runner.**
- Everything the run creates outside the store is in `<temp>/bee-acceptance-<run_id>/`: one checkout for each journey and one temp folder for each journey. `TMPDIR`, `TMP` and `TEMP` point at that temp folder.
- `.bee/verdict-runs/<run_id>/owner.json` (`bee-acceptance-owner/1`) is written before the scratch folder is made: run id, pid, start time of the pid, store, repository, scratch path, and the pid with start time of the running journey. It also names the PID namespace. The run holds an exclusive lock on `alive.lock` in the same folder until its scratch folder is gone. A run is dead only when that lock can be taken, because workers in separate sandboxes cannot see the processes of each other. A process group is ended only in the same namespace. The scratch folder has a marker file `bee-owner.json` with the run id and the store path, written before anything else in it.
- The run reclaims its scratch before it writes the record. The record has `resources`: `{entries_peak, bytes_peak, entries_left, bytes_left, prepare_ms, run_ms, reclaim_ms}` and `limits` (the config or null). A folder that stays gives the reason `not_reclaimed`, and no case of that run passes. The runner removes the git worktree entries of its own checkouts by path. No path of `bee verdict` runs a bare `git worktree prune`, because that also drops stale entries of the user; this includes the rerun in evidence.rs.
- Config `acceptance.limits`, all optional positive whole numbers: `max_entries`, `max_bytes`, `max_runs`, `evidence_max_bytes`. Another key or value is `invalid_config`. When a run passes `max_entries` or `max_bytes`, bee stops the journey, starts no other journey, reclaims, and records `limit_hit: {name, limit, seen}`; its cases are missing with `limit_reached`. With `max_runs` live runs of this store, `run` refuses with `too_many_runs` before it creates anything. Evidence over `evidence_max_bytes` is not stored, and a case that cites it does not pass.
- `bee verdict reclaim [--run-id <id>]` works in every mode. With an id it reclaims that run, or refuses and changes nothing: `run_active` (the process lives), `not_owner` (this store has no owner record for the run, or the marker is absent or names another run or store), `outside_scratch` (the folder is a link or is not the folder that the record gives). Without an id it reclaims each run of this store whose process is gone, and lists what it kept with the reason. It prints `{reclaimed:[{run_id, entries}], kept:[{run_id, kind, reason}]}`. No option takes a path.
- When bee is dead but its journey still runs, bee ends that process group only when the pid and the start time equal the record, and then reclaims. If they differ, bee ends no process.
- A run folder of an older bee has no owner record. The sweep skips it and lists it in `kept` with `not_owner`. Bee never makes a path from a run id alone.
- `bee verdict run` first does the same sweep for this store.
- A reclaimed run that has no record stays without a verdict.
- Each refusal of `bee verdict` in JSON has `next`: the correct way, or what is missing.

**Cap.** `cells finish` and `cells cap` refuse a `green:live <feature>@<entry> — <path>` proof when the path is not a URL and does not exist in the worktree or the main checkout. The refusal gives the path and the way to correct it. A `green:live` line of another form stays as it is. Where the floor is `green:red-first`, a cell with the role `test` also caps with `green:live` in the form `<feature>@<entry> — <path>`, where the path is a file that is not empty, never a URL. The floor of the implementer and all other floors stay.

**Cap with no file (D14).** For `role: test` the cap accepts an empty `files_changed` when the proof meets the floor and no commit carries the trailer of the cell. When such a commit exists, the empty list is refused and the refusal names the commit. The registered worker rule, the proof floor and the live evidence rule do not change.

## Limits that the report must state

- Bee and the worker are one system user. A worker that wants to can write past every record of the store.
- The runner separates checkout and temp files. It does not separate HOME, the network or services. The journey must do that.
- The prompts guide an agent. Only the verdict, the cap and the merge door enforce.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/workflow-state/verdict-protocol.md | unverified | the present decision rules, the runner and the reason codes |
| docs/knowledge/areas/doctrine-layer/per-task-route-tester-pairing-and-proof-floors.md | unverified | the tester rule that the prompts repeat |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/verbs/verdict/plan.rs` | the plan, the lock and the revisions |
| `packages/bee-rs/crates/bee/src/verbs/verdict/runner.rs` | the checkout, the journeys, the evidence and the scratch folder |
| `packages/bee-rs/crates/bee/src/verbs/verdict/acceptance.rs` | which run counts and why |
| `packages/bee/prompts/worker-cell.md` | what each worker reads first |
| `skills/bee-swarming/references/execute.md` | the tester contract |
