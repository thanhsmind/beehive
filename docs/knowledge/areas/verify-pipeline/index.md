<!--
GENERATED FILE — do not hand-edit.
Rendered by `bee knowledge index` from concept frontmatter inside docs/knowledge/ (okf-foundation D21).
Regenerate: `bee knowledge index`. Check freshness: `bee knowledge index --check`.
Deterministic: byte-identical for the same bundle contents — path-sorted entries, LF endings,
never a generation timestamp or any other wall-clock value.
-->

# areas/verify-pipeline/

## Concepts

- [Verify Pipeline — bee ci check, the release with no CI wait by default, the red-CI bug and the merge door](ci-check-release-and-merge-gate.md) — One CI reader decides whether the required workflows are green on an exact commit. scripts/release.sh tags with no CI wait unless --wait-ci is given, and waits for the publish job; a red tag, nightly or manual run files one verify-red issue per set of failures; bee worktree merge consults the reader per ci.merge_mode.
- [Verify Pipeline — concurrency safety and hermetic runs](concurrency-and-hermetic-runs.md) — Keeping whole-tree regeneration lock-serialized and atomic-swapped, keeping every child suite hermetic to session identity, and the deterministic race/isolation proofs that backed both claims before they were removed.
- [Verify Pipeline — the life cycle of the feature map: bee writes it from the approved work](feature-map-lifecycle.md) — Why bee writes the verify-app map itself and when it refuses a value: bee verify map, needs_decision, blocked, discovered, stale, feature map pending at a cap, a merge that aborts on a map file, feature_map.write off, upkeep record clean refused, blocked_pending.
- [Verify Pipeline — the plan and the stages of a change from the feature map: bee verify](feature-map-plan.md) — Why bee verify quick, affected and full select, defer or refuse a check: the json bee-map block, cost_high, cost_contradicted, over_budget, unmapped, map_weakened, no_check, local_incomplete, and this repository's own map with map-check.
- [Verify Pipeline — purpose, test execution, and proof discipline](overview.md) — The verification pipeline that proves correctness: running declared test commands, managing concurrency, ensuring hermetic runs, and validating skill pointer integrity.
- [Verify Pipeline — skill reference pointer integrity](skill-reference-pointer-integrity.md) — The gate that proves every pointer an instruction document makes to a reference document still resolves, why it checks named sections and not just files, why a citation naming several headings points at every one of them, and why its negative controls are the part that matters.
- [Verify Pipeline — suite-result cache](suite-result-cache.md) — Retired: the local content-hash cache that skipped a suite whose green result is already proven for the exact bytes of its dependency closure — why red is never cached, why CI never uses it, and how it degrades open on corruption.
- [Verify Pipeline — suite topology and discovery](suite-topology-and-discovery.md) — Archived, the retired Node runner: keeping full-repo verification fast and contention-free by giving every module its own suite file, discovering suites by convention instead of a hand-registry, failing loudly the moment a curated suite goes missing, and capping the transitive impacted run so a hot-file fan-out never quietly balloons back into a full run.
- [Verify Pipeline — skill trigger cases](verify-pipeline-skill-trigger-cases.md) — The gate that gives every routable skill a set of user briefs that must open it and near misses that must not, judged without a model inside the declared suite, plus the opt-in eval that asks a real agent the same briefs.
