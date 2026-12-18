# Verify results in each project — Context

**Feature slug:** verify-results
**Date:** 2026-12-18
**Scope:** High-risk (release door, cap door, new verbs)
**Domain types:** BUILD, VERIFY, KNOWLEDGE
**Request:** waggledance corr improve-261218-beehive-v1, PRD "Beehive · Kiểm chứng kết quả trong từng dự án" v1.0, audit run-166cefdc92c70984.

## What was asked

The owner asked the beehive leader to build the whole PRD to acceptance: BEE-01 to BEE-10, and the Bee to WD verify protocol v1. The leader agrees the protocol with the waggledance leader. The leader commits local only. The leader does not push, release, deploy or approve UAT.

## Baseline at main 973ac3eff (measured 2026-12-18, before any change)

| Metric | Value | Source |
|---|---|---|
| Releases tagged while CI or Windows was red on the same SHA | 4 (v2.132.1, v2.133.0, v2.134.0, v2.135.0) | `gh run list --limit 40` |
| Branch protection on main | none (HTTP 404) | `gh api .../branches/main/protection` |
| CI Linux red cause | `knowledge_ratchet.rs:73`, dangling_source 2 in a clean clone, 0 local | CI run 50205047267, clean clone repro |
| Windows red cause | test targets do not compile on Windows | Windows run 50146800571 |
| Patterns | 184; critical 59; critical with no signature 52; evidence exercised 8 | frontmatter count |
| CLI commands in the preamble list | 269 | session preamble |

## Locked Decisions

| ID | Decision |
|---|---|
| D1 | `bee knowledge check` resolves a source path against the files git tracks when the root is a git checkout. A gitignored file counts as dangling on every machine. The two sources that name `.bee/bin/bee` change to a tracked path. |
| D2 | Windows proof on this machine is `cargo check --tests --target x86_64-pc-windows-gnu` with no error. Three green Windows runs on GitHub need a push; that is an owner gate. |
| D3 | A release tags only after the required workflows (default `CI` and `Windows`) are green on the exact release commit SHA. A red, cancelled, missing or other-SHA run refuses the tag. `scripts/release.sh` pushes the release commit, waits, checks with `bee ci check`, then tags. |
| D4 | `bee ci check --sha <sha> [--required a,b] [--runs-file f] --json` is the one CI reader. It reads `gh run list --commit <sha>` or a recorded file. The merge door calls it in mode `ci.merge_mode` = `off` (default), `observe` (record only) or `enforce` (refuse). |
| D5 | `bee verdict check --request <file> --json` prints `bee-verdict/1`. It never runs a command from the request. Evidence is the bee test record, `bee ci check`, artifact digests, or an approved cell verify re-run in a detached temporary worktree. Rules: rejected on any required fail; verified only when every required criterion passes from a trusted executor at the expected revision; else unverified. |
| D6 | Work profiles are research, audit, plan, code, bug, docs, deploy, maintenance, investigation. Criteria lock with `bee verdict criteria lock` before work; each change appends to `.bee/verdict-criteria.jsonl` with a revision number. |
| D7 | A cap refuses a self-reported proof (a proof line with no runnable command), a proof that ran 0 tests when the cell expects tests, and a cell with an open P1 review finding. |
| D8 | Each critical pattern carries `signature` (a regex over error text) and `signature_sample` (one text it must match). A test proves every critical pattern has both and that each sample matches its own signature. A ledger replay of a release-on-red row counts exactly one recurrence. |
| D9 | `bee upkeep due` gets kind `ci`: due now when the latest required run on main HEAD is red, whatever the schedule. The row separates `due` from `last_ran`. A due `ci` row names a verify request. |
| D10 | Knowledge frontmatter adds `verified_at`, `confidence`, `expires_at`, `scope`. An expired pattern leaves the default critical digest and default search; `--include-expired` shows it; `bee knowledge confirm` restores it. |
| D11 | `bee report errors --by origin` groups by agent, framework, environment, requirement. A correct guard deny never counts as a crash. `bee backlog fix-at close` refuses until the group's replay passes. |
| D12 | The preamble loads in layers core, project, task, reference. A measure verb reports first-turn tokens and rule-retrieval hits against the 269-name list. |
| D13 | Bench and eval carry a version and task categories: known bug, feature, investigation, resume, fake proof, integration, retrieval, ablation. A seeded regression must turn a run red. |
| D14 | Instruction ablation (BEE-04) and complexity routing (BEE-10) run in the bench sandbox under the owner bench caps (decision 40f1da30). No instruction and no worker rule is removed by this feature; a result is only a proposal. |
| D15 | Report status per ID in three levels: local complete, integrated (merged to local main), released. This feature reaches integrated at most. |

## Read set

<!-- bee:no-read-set: the gather digest at .bee/tmp/vr/gather1.out maps each decision to its code -->
