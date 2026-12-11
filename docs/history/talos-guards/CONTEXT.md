# talos-guards — Context

## Feature Boundary

Spec-drop sup-20261211-678e from waggledance (owner request 2026-12-11) names six ideas from the reference repo talos (evo-talos 0.22.0). This feature decides which ideas fit bee, and builds the ones that fit. Three ideas get a build: the cap-commit landing check at merge (idea 1), the supply-chain guard for package installs (idea 3), and the role-brief check in the model guard (idea 5). Ideas 2, 4 and 6 get no build. The reasons are in "Verdicts on the six ideas".

## Verdicts on the six ideas

| # | Talos idea | Verdict | Reason |
|---|------------|---------|--------|
| 1 | Promotion manifest and unpromoted-work Stop gate | Build part | bee already refuses a dirty feature worktree at merge (`WORKTREE_MERGE_WORKTREE_DIRTY`, `verbs/worktree/phases.rs`), aborts a staged merge on conflict, and prune keeps a branch that is not an ancestor of base (`verbs/worktree/prune.rs`). The Stop hook already blocks a claimed cell with no cap (`hooks/session_close/obligations.rs`). A bee worktree is a named branch, so its commits stay reachable after removal; a talos detached worktree does not. The gap: no check proves that the commit each cap recorded, and the paths it lists in `trace.files_changed`, are on the branch that merges. D1 to D4 close that gap. No new Stop gate. |
| 2 | Dispatch intent journal and SessionStart GC | No build | bee already has the intent log (`.bee/logs/dispatch.jsonl` and the per-dispatch marker from `dispatch prepare`), claim expiry, `bee recovery scan`, `bee worktree prune` (merged, clean, session-free only), `bee reservations sweep` and `bee state worker prune`. A cell claim is the intent record and a cap is the finalization record. An automatic delete at SessionStart is not safe in a repo where several live sessions share one control plane. |
| 3 | Supply-chain guard for package installs | Build | bee has no install check and no persistence-vector audit. D5 to D11. |
| 4 | Lineage stand-down | No build | bee has one integration model: a named branch per feature, landed by `bee worktree merge`. No bee guard conflicts with a second bee lineage. A project that must not get bee enforcement already sets `guards.write_policy` to `observe`. |
| 5 | Hook for "dispatch only the payload prepare returns" | Build | The model guard denies a bare Agent dispatch, but a generic type with a `model` param and no `[bee-tier:]` marker passes (`hooks/model_guard.rs`, branch "(2)"). It does not read the prompt. So a bee role brief pasted into a hand-picked `general-purpose` call with a `model` param passes. D12 to D14. |
| 6 | Release fingerprint | No build | `scripts/release.sh` refuses a version that is not newer and checks the bump at HEAD. `bee dev release-manifest --check` hashes the shipped frame, and `bee dev plugin-distribution` proves an installed plugin matches the release manifest byte for byte. bee merges to main many times between releases by design, so "main changed without a bump" is the normal state between releases and not a defect. |

## Locked Decisions

### Cap commits land with the merge (idea 1)

- D1: `bee worktree merge` classifies the recorded commit of each capped cell of the merging feature. The commit is "on main" when `git merge-base --is-ancestor <commit> HEAD` exits 0. It is "on the branch" when `--is-ancestor <commit> <branch>` exits 0, or when the cap's recorded `patch_id` matches a commit on the branch since the merge base. Otherwise it "landed nowhere". The check reads `ProofCheck.commits` and `ProofCheck.patch_ids` (`verbs/cells/proof.rs`). It reuses the merge base and the branch patch ids that `stale_proof_cells` and `split_carried_proof` (`verbs/worktree/phases.rs`) already compute, so they are computed once. A commit that landed nowhere does not refuse by itself: a rebase can change the patch id while the work is still on the branch, and the existing test `a_stored_patch_id_missing_from_the_branch_reads_stale` keeps that case report-only. It adds a warning line, and the D2 path check decides.
- D2: `bee worktree merge` refuses when a capped cell lists a path in `trace.files_changed` that the merge does not carry. A path is carried when one of these is true: the branch changed it since the merge base (`branch_changed_files`, `verbs/worktree/merge.rs`); its blob at the branch tip equals its blob at main HEAD; or it is absent at both. Exemptions:
  - A cell whose recorded commit is an ancestor of main HEAD is exempt from D2 (a re-merge of the same feature).
  - A path under any root of `main_bookkeeping_roots` (`verbs/worktree/merge.rs`) is not checked. These roots include `.bee/`, `docs/decisions`, `docs/knowledge` and `docs/history/<feature>`.
  - A leading `./` is removed first. An entry that is not a repo-relative file path (absolute, a directory, or a glob) gives a D3 warning, not a refusal.
- D3: A git failure, or an unknown commit (`--is-ancestor` exit 128), does not refuse. It adds a warning line that names the cell. Only a definite "not carried" path (D2) refuses.
- D4: The check runs in `merge_stage` beside `stale_proof_cells`, after the branch-mismatch and UAT refusals and before `teardown_companion_if_present`. The companion teardown is the first mutation on a companion worktree, so the refusal stays zero-mutation. The new refusal code is `WORKTREE_MERGE_CAP_NOT_LANDED`. It names every failing cell and path in one pass, and it gives this remedy: `bee cells reopen <id>`, claim the cell, commit the missing work on the branch, then cap the cell again.
- D4a: `bee worktree merge --allow-unlanded "<reason>"` turns the refusal into warnings for that one merge. It writes an audit row with the reason. This is the escape hatch, like `--skip-uat`.

### Supply-chain guard (idea 3)

- D5: A new hook `bee hook supply-chain` runs on PreToolUse and PostToolUse for Bash. It reads only the command text. It never denies unless D7 applies. It runs in herded workers too, so it is not in the herded short-circuit set (`marker_short_circuits`, `hooks/mod.rs`).
- D6: The install parser covers `npm|pnpm|yarn|bun install|add|i <spec>`, `npx|bunx <spec>`, `pnpm dlx`, `yarn dlx`, `pip|pip3 install`, `python -m pip install`, `uv add`, `uv pip install`, `uvx`, `pipx install|run`, `cargo add|install`, `go get|install`, `gem install`. It reads only the package specs that the command names. A bare `npm install` (lockfile restore) has no spec and gets no OSV query.
- D7: For each registry spec, the hook queries OSV (`POST https://api.osv.dev/v1/querybatch`) with the ecosystem, the name and the version when the spec pins one. A pinned spec with an advisory id that starts with `MAL-` is DENIED. The deny reason names the package, the version and the ids, and it gives this remedy: pin a version that the advisory does not affect, read the id on osv.dev, or add the package to `guards.supply_chain_allow`. An unpinned spec with a `MAL-` id is allowed with a warning, because OSV then returns advisories for every version. Every other advisory id is allowed with a warning in `additionalContext`.
- D8: A git, URL or local-path spec cannot be checked. It is allowed with a warning that names the spec. A command that names a private index (`--registry`, `--index-url`, `--extra-index-url`, `-i`) sends nothing to OSV. It is allowed with a "private registry, not checked" warning.
- D9: The HTTP call runs `curl` as a subprocess with a 4 s limit. No curl, a timeout, a non-200 answer or bad JSON allows the command with one "verification skipped" warning. The hook never fails closed on the network.
- D10: Verdicts are cached in `.bee/cache/supply-chain-osv.json` for 24 hours, keyed by ecosystem, name and version. A skipped verification is cached for 10 minutes, so an offline user waits at most once in that time.
- D11: The persistence audit runs only for a Bash command that the parser finds to be a package-manager command (a bare install included, because postinstall scripts run there). On PreToolUse it hashes a watch list. On PostToolUse it compares the hashes and reports a changed, new or removed file in `additionalContext` as information ("changed during this command"). It never denies. The watch list: the git hooks directory (resolved with `git rev-parse --git-common-dir`, or `core.hooksPath` when it is set), `<repo>/.claude/settings.local.json`, and in `$HOME`: `.bashrc`, `.zshrc`, `.profile`, `.bash_profile`, `.zprofile`, `.ssh/authorized_keys`, `.claude/settings.json`. Repo-tracked files are not watched, because `git diff` already shows their changes. The snapshot is `.bee/cache/supply-chain-snapshot-<tool_use_id>.json`. It is written to a temp file and renamed into place, and it is removed at PostToolUse.
- D11a: `guards.supply_chain` turns the hook off with the value `"off"`. The default is on. `guards.supply_chain_allow` is a list of `<ecosystem>:<name>` entries that the hook does not query. `docs/config-reference.md` documents both keys, and it states that the hook sends package names and versions to api.osv.dev.

### Role briefs only through prepare (idea 5)

- D12: The model guard denies an Agent call when both of these are true: its prompt holds a line that starts with `You are a bee ` followed by one of the rendered role nouns (`forager`, `scout`, `guard`, `elder`, `comb`, `execution`, `peer`); and the call carries no anchored `[bee-tier: …]` marker. These are the first body lines of `packages/bee/agents/bee-*.md.tmpl` and `packages/bee/prompts/peer-boot.md`.
- D13: D12 applies to every `subagent_type`, with or without a `model` param. Every Agent payload that `bee dispatch prepare` returns starts its prompt with the `[bee-tier: …]` marker header (`verbs/drivers/prepare.rs`), so a payload from prepare always passes.
- D14: The deny reason names the cause and gives this remedy: run `bee dispatch prepare` and run the exact tool and payload it returns. `guards.role_brief_guard` set to `"off"` turns D12 off. D12 is a guard against misuse, not a security control: a caller that types the marker by hand passes.

### Agent's Discretion

Type names, the parser's internal shape, refusal wording, test helper names, and the module split of the new hook.

## Findings Outside Scope

- The worker guard refuses read-only `rg` patterns that hold words such as `prune`, `recovery` or `settings.json` in a herded gather (seen twice in this feature's gathers). That is a false refusal for a read-only worker. It goes to the backlog.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/worktree-parallelism/returning-and-the-merge-gate.md | suspect | Owns the staged merge and its refusals. |
| docs/knowledge/areas/hook-runtime/overview.md | suspect | Owns the hook lifecycle and the fail-open frame. |
| docs/knowledge/areas/hook-runtime/catalog-projections-and-activation.md | suspect | Owns the hook catalog and its rendered projections. |
| docs/knowledge/areas/doctrine-layer/delegation-threshold.md | suspect | Owns the dispatch door that the model guard enforces. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/verbs/worktree/phases.rs` | `merge_stage` refusals, `stale_proof_cells`, `split_carried_proof`. |
| `packages/bee-rs/crates/bee/src/verbs/worktree/merge.rs` | `branch_changed_files`, `check_merge_fence`. |
| `packages/bee-rs/crates/bee/src/verbs/cells/proof.rs` | `ProofCheck`, `feature_proof_check`. |
| `packages/bee-rs/crates/bee/src/hooks/model_guard.rs` | `evaluate_claude_model`, `Verdict`, marker parsing. |
| `packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs` | The Agent payload and its marker header. |
| `packages/bee-rs/crates/bee/src/devtools/hook_manifests.rs` | `CATALOG`, the rendered hook projections. |
| `packages/bee-rs/crates/bee/src/hooks/mod.rs` | The `bee hook <name>` dispatch table. |

## Outstanding Questions

None.

## Deferred Ideas

- Version and package recency warnings through deps.dev (talos warns on a version younger than 7 days and a package younger than 30 days). Trigger: a MAL-free malicious package reaches a bee project through a fresh version.
- Postinstall-script and typosquat scan of newly added lockfile entries. Trigger: the persistence audit reports a change after an install.
- A per-dispatch nonce from `bee dispatch prepare` that the model guard checks against the dispatch log, so a typed marker no longer passes. Trigger: a hand-typed marker seen on a dispatch that prepare never issued.
- The D12 role-brief check on the Codex spawn path (`evaluate_codex_spawn`). Trigger: a pasted bee brief seen on a Codex dispatch.
