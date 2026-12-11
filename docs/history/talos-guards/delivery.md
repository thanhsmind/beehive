# talos-guards — Delivery

Feature: three guards from the talos reference repo, built in bee. Decisions D1 to D14 are in `CONTEXT.md` in this folder.

## What shipped

- Cap-landing check at merge (D1 to D4a): `bee worktree merge` refuses with `WORKTREE_MERGE_CAP_NOT_LANDED` when a path that a capped cell lists is not on the branch. `--allow-unlanded "<reason>"` is the escape and writes an audit row.
- Supply-chain hook (D5 to D11a): `bee hook supply-chain` checks package specs in Bash install commands against OSV. It denies only a pinned spec with a `MAL-` id, and it allows on every network failure.
- Persistence audit (D11): the same hook reports a changed git hook, rc file or authorized key after a package-manager command. It never denies.
- Role-brief deny (D12 to D14): the model guard refuses an Agent call that carries a bee role brief and no prepare marker. `guards.role_brief_guard` set to `"off"` disables it.
- Config: `guards.supply_chain`, `guards.supply_chain_allow` and `guards.role_brief_guard`, in `docs/config-reference.md`.

## Concepts changed

- `docs/knowledge/areas/worktree-parallelism/returning-and-the-merge-gate.md`: a cap's listed paths must be on the merging branch, because every other merge signal can read green without them.
- `docs/knowledge/areas/hook-runtime/supply-chain-hook.md` (new): what the hook checks, the outbound call, fail-open, the persistence audit.
- `docs/knowledge/areas/hook-runtime/catalog-projections-and-activation.md`: the supply-chain hook is a command-only catalog entry on Bash.
- `docs/knowledge/areas/hook-runtime/dispatch-guard.md`: the role-brief check runs before the model-param branches.
- `docs/knowledge/areas/doctrine-layer/delegation-threshold.md`: the role-brief deny is a misuse guard, not a security control.
- `docs/knowledge/areas/hook-runtime/overview.md`: the supply-chain section moved to its own concept; the overview keeps the frame only.

## Verdicts on talos ideas 2, 4 and 6

- Idea 2, dispatch intent journal and SessionStart GC: no build. A cell claim is the intent record and a cap is the finalization record. bee already has the dispatch log, claim expiry, `bee recovery scan` and the prune commands. An automatic delete at SessionStart is not safe when several live sessions share one control plane.
- Idea 4, lineage stand-down: no build. bee has one integration model, a named branch per feature. No bee guard conflicts with a second bee lineage, and `guards.write_policy` set to `observe` already exempts a project.
- Idea 6, release fingerprint: no build. `scripts/release.sh` and `bee dev release-manifest --check` already prove a release. "Main changed without a bump" is the normal state between releases.

## After the merge

1. Reinstall `.bee/bin/bee` from the merged build. An older binary does not know the new hook, the refusal or the flag, and it reports the manifests in sync.
2. Rewire this repo's hooks so the rendered manifests run `bee hook supply-chain` on PreToolUse and PostToolUse for Bash.

## Open items

- The worker guard refuses read-only `rg` patterns that hold words such as `prune` or `settings.json`. This is a false refusal for a read-only worker and is in the backlog.
- Deferred, with triggers in `CONTEXT.md`: package age warnings, a postinstall and typosquat scan, a prepare nonce for the role-brief check, and the role-brief check on the Codex spawn path.
