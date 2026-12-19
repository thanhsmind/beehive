---
artifact_contract: bee-plan/v2
mode: high-risk
---

# Plan: Verify results in each project (BEE-01 to BEE-10)

## Summary

This plan builds the PRD "Kiem chung ket qua trong tung du an" v1.0 in one feature worktree. P0 cells vr-1, vr-2, vr-3, vr-5 run first and in parallel. vr-4 builds the Bee to WD verify protocol after the waggledance leader answers proposal r1. Each code cell has an independent tester cell.

Mode: `high-risk` (release door, cap door, new verbs). Playbook: skills/bee-planning/playbooks/feature.md.
Deviation: no hat wave and no 10-lane live review per cell. The PRD and the measured baseline in CONTEXT.md fix the scope, and each code cell gets a separate tester instead.

## Requirements

| PRD ID | Cells | Decisions |
|---|---|---|
| BEE-01 | vr-1, vr-2, vr-3 | D1, D2, D3, D4 |
| BEE-02 | vr-4, vr-5, vr-13, vr-14, vr-15 | D5, D6, D7 |
| BEE-03 | vr-6, vr-17, vr-18a-c | D8 |
| BEE-04 | vr-12 + leader bench run | D14 |
| BEE-05 | vr-7 | D9 |
| BEE-06 | vr-8 | D10 |
| BEE-07 | vr-10 | D12 |
| BEE-08 | vr-11 | D13 |
| BEE-09 | vr-9 | D11 |
| BEE-10 | vr-12 + leader bench run | D14 |
| Report levels | all | D15 |

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | dangling_source checks existence on disk | read | packages/bee-rs/crates/bee/src/verbs/knowledge/check.rs:1097 | if !root.join(&candidate).exists() { |
| 2 | release.sh waits only for release-binaries | read | scripts/release.sh:351 | gh run list --workflow release-binaries.yml |
| 3 | release.sh tags before any CI check | read | scripts/release.sh:338 | git tag "$TAG" "$HEAD_SHA" |
| 4 | upkeep reads no CI | read | packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs:134 | release_and_never_run |

## Approach

Wave 1 runs vr-1, vr-2, vr-3, vr-5, vr-10 and vr-11 in parallel; their files do not overlap. Only vr-3 and vr-4 touch the shared registry, so vr-4 waits on vr-3. Wave 2 runs vr-4, vr-6, vr-7 after their deps; wave 3 runs vr-8, vr-9, vr-12. Each tester cell runs after its code cell. The leader runs the bench experiments for BEE-04 and BEE-10 after vr-12, under the owner caps.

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
      "reason": "vr-1..vr-12 change Rust code, scripts and knowledge files."
    },
    {
      "stage": "test-and-live-proof",
      "classification": "required",
      "role": "test",
      "reason": "Each code cell has a separate tester cell vr-Nt."
    },
    {
      "stage": "documentation-and-capture",
      "classification": "not-applicable",
      "role": "docs",
      "reason": "Each code cell writes its own knowledge concept; the leader scribes at close."
    },
    {
      "stage": "planning",
      "classification": "not-applicable",
      "role": "plan",
      "reason": "The leader wrote this plan."
    },
    {
      "stage": "deployment",
      "classification": "not-applicable",
      "role": "deploy",
      "reason": "No release and no deploy in this feature (owner rule)."
    },
    {
      "stage": "read-only-gather",
      "classification": "required",
      "role": "read",
      "reason": "Gather job-1797569083558-847030-1 mapped the code."
    },
    {
      "stage": "fact-extraction",
      "classification": "not-applicable",
      "role": "extraction",
      "reason": "The gather covered the facts."
    },
    {
      "stage": "generation-fallback",
      "classification": "not-applicable",
      "role": "generation",
      "reason": "Every job has a specific role."
    },
    {
      "stage": "independent-review",
      "classification": "required",
      "role": "review",
      "reason": "The owner asked for an independent review of the PRD work in steer run-deb04814c4110c9b on afde89080."
    },
    {
      "stage": "generic-advisor",
      "classification": "not-applicable",
      "role": "advisor",
      "reason": "The protocol is agreed with the waggledance leader instead."
    },
    {
      "stage": "supervision",
      "classification": "not-applicable",
      "role": "supervisor",
      "reason": "No unattended loop runs here."
    },
    {
      "stage": "blind-lane-1",
      "classification": "not-applicable",
      "role": "lane-1",
      "reason": "The PRD fixes the shape."
    },
    {
      "stage": "blind-lane-2",
      "classification": "not-applicable",
      "role": "lane-2",
      "reason": "The PRD fixes the shape."
    },
    {
      "stage": "blind-lane-3",
      "classification": "not-applicable",
      "role": "lane-3",
      "reason": "The PRD fixes the shape."
    },
    {
      "stage": "design-ui",
      "classification": "not-applicable",
      "role": "design",
      "reason": "No rendered UI."
    },
    {
      "stage": "hat-facts-gaps",
      "classification": "not-applicable",
      "role": "hat-facts-gaps",
      "reason": "Deviation: the PRD plus the measured baseline replace the hat wave."
    },
    {
      "stage": "hat-risks",
      "classification": "not-applicable",
      "role": "hat-risks",
      "reason": "Deviation: the PRD plus the measured baseline replace the hat wave."
    },
    {
      "stage": "hat-value",
      "classification": "not-applicable",
      "role": "hat-value",
      "reason": "Deviation: the PRD plus the measured baseline replace the hat wave."
    },
    {
      "stage": "hat-alternatives",
      "classification": "not-applicable",
      "role": "hat-alternatives",
      "reason": "Deviation: the PRD plus the measured baseline replace the hat wave."
    },
    {
      "stage": "hat-user-impact",
      "classification": "not-applicable",
      "role": "hat-user-impact",
      "reason": "Deviation: the PRD plus the measured baseline replace the hat wave."
    },
    {
      "stage": "writing",
      "classification": "not-applicable",
      "role": "writer",
      "reason": "No prose deliverable beyond the knowledge concepts."
    }
  ]
}
```

## Risk map

| Risk | Guard |
|---|---|
| A new cap refusal blocks correct work (false reject) | Each refusal has a positive test; the tester drives a sandbox; rollback is a revert of the vr-5 commit. |
| The release door blocks a correct release | `bee ci check` reads only exact-sha runs; release.sh keeps the idempotent resume; rollback is a revert of the vr-3 commit. |
| The merge door blocks merges | ci.merge_mode defaults to off; observe first; enforce only on owner say-so. |
| The verdict protocol drifts from WD | Field names live in one module; fixtures F01-F09 are shared with WD. |
| Bench runs overspend | Owner caps 40f1da30; stop after 3 capped runs. |

## Cells (current slice)

```json
[
  {
    "id": "vr-1",
    "feature": "verify-results",
    "title": "Resolve knowledge source paths against tracked files",
    "lane": "high-risk",
    "role": "code",
    "deps": [],
    "decisions": [
      "D1"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/knowledge/check.rs",
      "packages/bee-rs/crates/bee/src/verbs/knowledge/tests.rs",
      "packages/bee-rs/crates/bee/src/verbs/knowledge/freshness.rs",
      "docs/knowledge/areas/doctrine-layer/agent-facing-state-query-cli-surface.md",
      "docs/knowledge/patterns/20260805-source-that-ships-without-reinstalling-the-binary-the-hooks-call-is-inert.md"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "BEE-01 root cause: CI run 50205047267 failed tests/knowledge_ratchet.rs:73 with dangling_source 2 in a clean clone and 0 locally, because two knowledge sources name `.bee/bin/bee`, a gitignored file that exists only on an installed machine. check.rs:1093-1100 uses root.join(candidate).exists(). Change the dangling_source and required_context checks (and freshness.rs:421 if it shares the decision) so that, when the repo root is a git work tree, a candidate counts as present only when git tracks it (git ls-files, read once per check run; a tracked directory prefix also counts); outside a git tree keep the .exists() rule. Add unit tests: a gitignored existing file is dangling; a tracked file is not; a non-git root keeps the old rule. Then edit the two named docs so their sources name a tracked path (for example scripts/install.sh or packages/bee-rs/crates/bee/src/main.rs) and keep their meaning. Prove: from a fresh `git clone` of this worktree HEAD into a mktemp dir, the worktree-built bee `knowledge check --json` shows 0 dangling_source there, and the ratchet test passes in this worktree.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_ratchet && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee dangling_",
    "must_haves": {
      "truths": [
        "a gitignored file named in sources is dangling on every machine",
        "the ratchet test passes",
        "clean clone and worktree report the same dangling_source count"
      ],
      "prohibitions": [
        "Never raise packages/bee-rs/crates/bee/tests/fixtures/knowledge_ratchet.json",
        "No code comments",
        "No assertion weakened or removed",
        "No bee state edited by hand"
      ],
      "why": "PRD BEE-01 acceptance: Resolve knowledge source paths against tracked files. Baseline 973ac3eff shows the gap (CONTEXT.md).",
      "out_of_scope": [
        "push, tag, release or deploy",
        "GitHub settings or branch protection",
        "other PRD IDs than BEE-01",
        "changes to waggledance code"
      ]
    },
    "behavior_change": true
  },
  {
    "id": "vr-1t",
    "feature": "verify-results",
    "title": "Check vr-1 independently and add its missing tests",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "vr-1"
    ],
    "decisions": [
      "D1"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-1t.md"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Independent tester for cell vr-1. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-1'). Clone this worktree HEAD into a fresh mktemp dir with git clone, run the worktree-built bee (the release/bee under the cargo target dir) `knowledge check --json` there and in the worktree, and compare dangling_source counts; both must be 0. Run the verify, then add tests for any acceptance case the implementer did not cover (you may add test functions in the test files the implementer touched; reserve them first). Write commands, exit codes and test counts to docs/history/verify-results/reports/vr-1t.md and commit with trailer cell: vr-1t. A red result is a finding: record it and stop; do not fix product code.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_ratchet && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee dangling_",
    "must_haves": {
      "truths": [
        "the report names each acceptance case with its command and result"
      ],
      "prohibitions": [
        "No code comments",
        "No assertion weakened or removed",
        "No bee state edited by hand"
      ],
      "why": "PRD BEE-01 acceptance: Check vr-1 independently and add its missing tests. Baseline 973ac3eff shows the gap (CONTEXT.md).",
      "out_of_scope": [
        "push, tag, release or deploy",
        "GitHub settings or branch protection",
        "other PRD IDs than BEE-01",
        "changes to waggledance code"
      ]
    },
    "behavior_change": false
  },
  {
    "id": "vr-2",
    "feature": "verify-results",
    "title": "Make every test target compile and pass clippy for Windows",
    "lane": "high-risk",
    "role": "code",
    "deps": [],
    "decisions": [
      "D2"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/activity.rs",
      "packages/bee-rs/crates/bee/src/hooks/session_close/tests.rs",
      "packages/bee-rs/crates/bee/src/verbs/feature_group.rs",
      "packages/bee-rs/crates/bee/tests/opencode_plugin_contracts.rs",
      "packages/bee-rs/crates/bee/tests/pi_plugin_contracts.rs"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "BEE-01 Windows: Windows CI run 50146800571 fails to compile tests. Local repro: `PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo check --release --tests --keep-going --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml` shows E0433 std::os::unix at src/hooks/activity.rs:2901, E0425 stdout_of at src/hooks/session_close/tests.rs:2924, E0425 seed_session_at at src/verbs/feature_group.rs:1365 (helpers defined under a unix-only cfg), plus dead-code warnings in tests/opencode_plugin_contracts.rs and tests/pi_plugin_contracts.rs. Fix with correct #[cfg] gates or by making the helper portable: a unix-only test stays unix-only, never deleted. Use --keep-going so every target reports; repeat until 0 errors. Also run `cargo clippy --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` and fix what the Windows cfg exposes; reserve any extra file you must touch. Linux tests of the edited modules stay green.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo check --release --tests --keep-going --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml",
    "must_haves": {
      "truths": [
        "cargo check of every test target for x86_64-pc-windows-gnu exits 0",
        "no unix-only test is deleted"
      ],
      "prohibitions": [
        "No code comments",
        "No assertion weakened or removed",
        "No bee state edited by hand"
      ],
      "why": "PRD BEE-01 acceptance: Make every test target compile and pass clippy for Windows. Baseline 973ac3eff shows the gap (CONTEXT.md).",
      "out_of_scope": [
        "push, tag, release or deploy",
        "GitHub settings or branch protection",
        "other PRD IDs than BEE-01",
        "changes to waggledance code"
      ]
    },
    "behavior_change": true
  },
  {
    "id": "vr-2t",
    "feature": "verify-results",
    "title": "Check vr-2 independently and add its missing tests",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "vr-2"
    ],
    "decisions": [
      "D2"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-2t.md"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Independent tester for cell vr-2. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-2'). Run the Windows cross check and the Windows clippy with -D warnings; run the Linux tests of every module the implementer touched (cargo test --release -p bee --bin bee <module filter>); confirm by git diff that no test function was removed. Run the verify, then add tests for any acceptance case the implementer did not cover (you may add test functions in the test files the implementer touched; reserve them first). Write commands, exit codes and test counts to docs/history/verify-results/reports/vr-2t.md and commit with trailer cell: vr-2t. A red result is a finding: record it and stop; do not fix product code.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo check --release --tests --keep-going --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml",
    "must_haves": {
      "truths": [
        "the report names each acceptance case with its command and result"
      ],
      "prohibitions": [
        "No code comments",
        "No assertion weakened or removed",
        "No bee state edited by hand"
      ],
      "why": "PRD BEE-01 acceptance: Check vr-2 independently and add its missing tests. Baseline 973ac3eff shows the gap (CONTEXT.md).",
      "out_of_scope": [
        "push, tag, release or deploy",
        "GitHub settings or branch protection",
        "other PRD IDs than BEE-01",
        "changes to waggledance code"
      ]
    },
    "behavior_change": false
  },
  {
    "id": "vr-3",
    "feature": "verify-results",
    "title": "Add bee ci check and gate release tags and merges on it",
    "lane": "high-risk",
    "role": "code",
    "deps": [],
    "decisions": [
      "D3",
      "D4"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/ci_group.rs",
      "packages/bee-rs/crates/bee/src/verbs/mod.rs",
      "scripts/release.sh",
      "packages/bee-rs/crates/bee/src/verbs/worktree",
      "packages/bee-rs/crates/bee/src/config.rs",
      "packages/bee-rs/registry_payload.json"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "BEE-01 CI policy. Add verb `bee ci check --sha <sha> [--required CI,Windows] [--runs-file <json>] [--json]`. It reads `gh run list --commit <sha> --json name,headSha,status,conclusion,databaseId,event` (or the --runs-file with the same shape, for tests and replay) and reports per required workflow: green, red (failure, timed_out, action_required, startup_failure), cancelled, pending, missing, wrong_sha. Exit 0 only when every required workflow has a completed success run on exactly that sha; JSON schema `bee-ci-check/1` with sha, required, per-workflow rows (name, run_id, head_sha, conclusion, verdict) and overall verdict pass|fail|pending. Required list default from config key `ci.required_workflows` (default [\"CI\",\"Windows\"]). Keep the decision in a pure function separate from the gh call, public to other verbs. scripts/release.sh: after the release commit, push main first, wait (poll, bounded, default 45 min, env override) until `bee ci check --sha <release sha>` is pass, refuse and never tag on fail; only then tag and push the tag; keep the idempotent resume. Merge door (`bee worktree merge`): config `ci.merge_mode` off|observe|enforce (default off); observe records an audit row with the ci check verdict for the branch head and merges; enforce refuses on anything but pass and names the FIX. Wire the verb through the registry and dispatcher the same way other verbs are (follow how bench_group.rs is wired; run `bee dev regen` if the project requires it and restore .claude/skills afterwards per LEADER build notes). Unit tests: green, red, cancelled, missing, wrong sha, pending, duplicate runs (newest per workflow wins), required override. A test proves release.sh calls ci check before `git tag` (a static order check is acceptable).",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee ci_check",
    "must_haves": {
      "truths": [
        "red, cancelled, missing and wrong-sha all refuse",
        "release.sh tags only after ci check pass on the release sha",
        "merge observe mode never refuses"
      ],
      "prohibitions": [
        "Do not push, tag or release anything",
        "Do not change GitHub settings",
        "No code comments",
        "No assertion weakened or removed",
        "No bee state edited by hand"
      ],
      "why": "PRD BEE-01 acceptance: Add bee ci check and gate release tags and merges on it. Baseline 973ac3eff shows the gap (CONTEXT.md).",
      "out_of_scope": [
        "push, tag, release or deploy",
        "GitHub settings or branch protection",
        "other PRD IDs than BEE-01",
        "changes to waggledance code"
      ]
    },
    "behavior_change": true
  },
  {
    "id": "vr-3t",
    "feature": "verify-results",
    "title": "Check vr-3 independently and add its missing tests",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "vr-3"
    ],
    "decisions": [
      "D3",
      "D4"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-3t.md"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Independent tester for cell vr-3. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-3'). Build --runs-file fixtures from the real read-only `gh run list --commit 0af4ed9fe335f... --json name,headSha,status,conclusion,databaseId,event` (v2.135.0 release sha) and confirm the built `bee ci check` reads fail; confirm by reading scripts/release.sh that no tag can happen before a pass. Run the verify, then add tests for any acceptance case the implementer did not cover (you may add test functions in the test files the implementer touched; reserve them first). Write commands, exit codes and test counts to docs/history/verify-results/reports/vr-3t.md and commit with trailer cell: vr-3t. A red result is a finding: record it and stop; do not fix product code.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee ci_check",
    "must_haves": {
      "truths": [
        "the report names each acceptance case with its command and result"
      ],
      "prohibitions": [
        "No code comments",
        "No assertion weakened or removed",
        "No bee state edited by hand"
      ],
      "why": "PRD BEE-01 acceptance: Check vr-3 independently and add its missing tests. Baseline 973ac3eff shows the gap (CONTEXT.md).",
      "out_of_scope": [
        "push, tag, release or deploy",
        "GitHub settings or branch protection",
        "other PRD IDs than BEE-01",
        "changes to waggledance code"
      ]
    },
    "behavior_change": false
  },
  {
    "id": "vr-5",
    "feature": "verify-results",
    "title": "Refuse self-reported, zero-test and open-P1 caps",
    "lane": "high-risk",
    "role": "code",
    "deps": [],
    "decisions": [
      "D7"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs",
      "packages/bee-rs/crates/bee/src/verbs/cells/proof.rs",
      "packages/bee-rs/crates/bee/src/verbs/cells/cap.rs",
      "packages/bee-rs/crates/bee/src/verbs/cells/tests.rs"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "BEE-02 cap door. Read finish_support.rs:111-177 (proof floors, parse_tests_proof) and proof.rs:107. Add refusals at cap time for a code cell: (a) a proof line whose command segment is not a runnable command (empty, or prose like 'checked manually', 'n/a', 'self', 'looks good') is a self-reported proof; (b) a proof whose result records 0 tests run while the cell verify names a test filter, or whose output says '0 passed' or 'running 0 tests'; (c) the cell has an open P1 finding in the review store (find where bee reviews record findings; open means not resolved). Each refusal names a FIX line. Docs-only cells keep their current rules. Unit tests per refusal plus one positive case each. Find the real file names of the cap verb if cap.rs is wrong and reserve them.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee cells::",
    "must_haves": {
      "truths": [
        "self-reported proof is refused",
        "0-test proof is refused when tests are expected",
        "open P1 refuses the cap",
        "a valid proof still caps"
      ],
      "prohibitions": [
        "No code comments",
        "No assertion weakened or removed",
        "No bee state edited by hand"
      ],
      "why": "PRD BEE-02 acceptance: Refuse self-reported, zero-test and open-P1 caps. Baseline 973ac3eff shows the gap (CONTEXT.md).",
      "out_of_scope": [
        "push, tag, release or deploy",
        "GitHub settings or branch protection",
        "other PRD IDs than BEE-02",
        "changes to waggledance code"
      ]
    },
    "behavior_change": true
  },
  {
    "id": "vr-5t",
    "feature": "verify-results",
    "title": "Check vr-5 independently and add its missing tests",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "vr-5"
    ],
    "decisions": [
      "D7"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-5t.md"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Independent tester for cell vr-5. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-5'). Drive the real binary in a throwaway onboarded sandbox (skill verify-app shows how) to cap a cell with each bad proof and one good proof; record exit codes and refusal text. Run the verify, then add tests for any acceptance case the implementer did not cover (you may add test functions in the test files the implementer touched; reserve them first). Write commands, exit codes and test counts to docs/history/verify-results/reports/vr-5t.md and commit with trailer cell: vr-5t. A red result is a finding: record it and stop; do not fix product code.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee cells::",
    "must_haves": {
      "truths": [
        "the report names each acceptance case with its command and result"
      ],
      "prohibitions": [
        "No code comments",
        "No assertion weakened or removed",
        "No bee state edited by hand"
      ],
      "why": "PRD BEE-02 acceptance: Check vr-5 independently and add its missing tests. Baseline 973ac3eff shows the gap (CONTEXT.md).",
      "out_of_scope": [
        "push, tag, release or deploy",
        "GitHub settings or branch protection",
        "other PRD IDs than BEE-02",
        "changes to waggledance code"
      ]
    },
    "behavior_change": false
  },
  {
    "id": "vr-4",
    "feature": "verify-results",
    "title": "Add bee verdict check and the bee-verdict/1 protocol fixtures",
    "lane": "high-risk",
    "role": "code",
    "deps": [
      "vr-3"
    ],
    "decisions": [
      "D5",
      "D6"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/verdict",
      "packages/bee-rs/crates/bee/src/verbs/mod.rs",
      "packages/bee-rs/registry_payload.json",
      "packages/bee-rs/crates/bee/tests/fixtures/verdict",
      "packages/bee-rs/crates/bee/tests/verdict_protocol.rs",
      "docs/knowledge/areas/workflow-state/verdict-protocol.md"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "BEE-02 and protocol v1. Read docs/history/verify-results/protocol-proposal-r1.md and any later docs/history/verify-results/protocol-*.md (the newest revision wins). Build `bee verdict check --request <file> [--json]` printing bee-verdict/1, and `bee verdict criteria lock --request <file>` that appends the request criteria with a revision number to .bee/verdict-criteria.jsonl (append-only history; a later lock with changed criteria gets revision+1 and keeps the old row). Parse the request once at the edge into typed structs; unknown schema -> exit 2 and verification unverified with reason unknown_schema_version. Profiles: research, audit, plan, code, bug, docs, deploy, maintenance, investigation. Evidence resolvers by evidence_ref prefix: `bee-test-record:` reads the bee test record (find where `bee test` writes its record and its head sha); `ci:` uses the vr-3 ci check decision function (with an optional runs file in the request evidence for offline fixtures); `artifact:<path>@<sha256>` checks the file exists and its digest matches; `rerun:<cell-id>` only re-runs the verify of a cell that exists in the approved cell store, inside a detached temporary git worktree at the expected sha (never a command string from the request). Executor `self-reported` is never trusted. Decision rules exactly as the proposal section 2; idempotency and late results as section 3 using .bee/verdicts.jsonl keyed by (request_id,event_id). Never run any command text from the payload. Ship fixtures F01..F09 as tests/fixtures/verdict/F0x-<name>.request.json plus .expected.json (stable fields only), and tests/verdict_protocol.rs that runs the built binary on each and compares. Add a short knowledge concept documenting the schema. Keep field names in one constant module so a rename is one edit.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_protocol && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee verdict",
    "must_haves": {
      "truths": [
        "F01..F09 produce the expected verification",
        "no request field is ever executed",
        "a duplicate event returns the stored verdict with duplicate true"
      ],
      "prohibitions": [
        "Never execute command text from a request",
        "No code comments",
        "No assertion weakened or removed",
        "No bee state edited by hand"
      ],
      "why": "PRD BEE-02 acceptance: Add bee verdict check and the bee-verdict/1 protocol fixtures. Baseline 973ac3eff shows the gap (CONTEXT.md).",
      "out_of_scope": [
        "push, tag, release or deploy",
        "GitHub settings or branch protection",
        "other PRD IDs than BEE-02",
        "changes to waggledance code"
      ]
    },
    "behavior_change": true
  },
  {
    "id": "vr-4t",
    "feature": "verify-results",
    "title": "Check vr-4 independently and add its missing tests",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "vr-4"
    ],
    "decisions": [
      "D5",
      "D6"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-4t.md"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Independent tester for cell vr-4. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-4'). Write two extra negative fixtures of your own (a request whose criteria text and evidence_ref carry a shell command that would create a marker file; a request claiming pass with executor self-reported) and prove neither is verified and the marker file never appears. Run the verify, then add tests for any acceptance case the implementer did not cover (you may add test functions in the test files the implementer touched; reserve them first). Write commands, exit codes and test counts to docs/history/verify-results/reports/vr-4t.md and commit with trailer cell: vr-4t. A red result is a finding: record it and stop; do not fix product code.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_protocol",
    "must_haves": {
      "truths": [
        "the report names each acceptance case with its command and result"
      ],
      "prohibitions": [
        "No code comments",
        "No assertion weakened or removed",
        "No bee state edited by hand"
      ],
      "why": "PRD BEE-02 acceptance: Check vr-4 independently and add its missing tests. Baseline 973ac3eff shows the gap (CONTEXT.md).",
      "out_of_scope": [
        "push, tag, release or deploy",
        "GitHub settings or branch protection",
        "other PRD IDs than BEE-02",
        "changes to waggledance code"
      ]
    },
    "behavior_change": false
  },
  {
    "id": "vr-6",
    "feature": "verify-results",
    "title": "Give every critical pattern a signature and a replay test",
    "lane": "high-risk",
    "role": "code",
    "deps": [
      "vr-1"
    ],
    "decisions": [
      "D8"
    ],
    "files": [
      "docs/knowledge/patterns",
      "packages/bee-rs/crates/bee/tests/critical_signatures.rs",
      "packages/bee-rs/crates/bee/src/verbs/knowledge/check.rs",
      "packages/bee-rs/crates/bee/src/errors.rs",
      "packages/bee-rs/crates/bee/src/verbs/report_errors.rs"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "BEE-03. 59 patterns carry `critical: true` under docs/knowledge/patterns; 52 have no `signature`. Review each critical pattern; add to its bee: block `signature:` (a Rust regex over error or log text that the failure prints, specific enough to not match the other critical samples) and `signature_sample:` (one realistic line it must match, taken from the pattern body, CI logs, or the error ledger). Keep the 7 existing signatures; add a sample to them. Add tests/critical_signatures.rs: every critical pattern has both keys, the regex compiles, its sample matches, and no sample matches another pattern's signature (list exceptions explicitly in the test; none expected). Add a matcher that tags error-ledger rows with the critical pattern id whose signature matches (cheapest place: errors.rs or report_errors.rs) and a replay test: feed a ledger fixture holding one release-on-red row (from v2.135.0: release tagged while CI failed on the release sha 0af4ed9fe) plus noise rows and a duplicate of the same event, and assert exactly one recurrence is counted for the release-on-red pattern (create that critical pattern if none exists: a release tagged while required CI is red on the same sha). Make bee knowledge check accept the two new keys without a warning.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures",
    "must_haves": {
      "truths": [
        "every critical pattern has a compiling signature whose sample matches",
        "the release-on-red replay counts exactly one recurrence"
      ],
      "prohibitions": [
        "No code comments",
        "No assertion weakened or removed",
        "No bee state edited by hand"
      ],
      "why": "PRD BEE-03 acceptance: Give every critical pattern a signature and a replay test. Baseline 973ac3eff shows the gap (CONTEXT.md).",
      "out_of_scope": [
        "push, tag, release or deploy",
        "GitHub settings or branch protection",
        "other PRD IDs than BEE-03",
        "changes to waggledance code"
      ]
    },
    "behavior_change": true
  },
  {
    "id": "vr-6t",
    "feature": "verify-results",
    "title": "Check vr-6 independently and add its missing tests",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "vr-6"
    ],
    "decisions": [
      "D8"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-6t.md"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Independent tester for cell vr-6. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-6'). Count critical patterns with and without signature by parsing frontmatter yourself (python or rg) and confirm 0 without; pick 5 random patterns and confirm the sample is real text from its body or a real log. Run the verify, then add tests for any acceptance case the implementer did not cover (you may add test functions in the test files the implementer touched; reserve them first). Write commands, exit codes and test counts to docs/history/verify-results/reports/vr-6t.md and commit with trailer cell: vr-6t. A red result is a finding: record it and stop; do not fix product code.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_ratchet",
    "must_haves": {
      "truths": [
        "the report names each acceptance case with its command and result"
      ],
      "prohibitions": [
        "No code comments",
        "No assertion weakened or removed",
        "No bee state edited by hand"
      ],
      "why": "PRD BEE-03 acceptance: Check vr-6 independently and add its missing tests. Baseline 973ac3eff shows the gap (CONTEXT.md).",
      "out_of_scope": [
        "push, tag, release or deploy",
        "GitHub settings or branch protection",
        "other PRD IDs than BEE-03",
        "changes to waggledance code"
      ]
    },
    "behavior_change": false
  },
  {
    "id": "vr-7",
    "feature": "verify-results",
    "title": "Make upkeep see red CI before the schedule is due",
    "lane": "high-risk",
    "role": "code",
    "deps": [
      "vr-3"
    ],
    "decisions": [
      "D9"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "BEE-05. upkeep_group.rs has kinds knowledge, verify, fix-at, curator, eval; none reads CI. Add kind `ci` with signals: required CI red or cancelled on main HEAD (use the vr-3 ci check decision function; gh read behind a seam with an env or file override for tests), hook crash rows since last run, installed binary version older than source version, and a fingerprint repeated 3+ times since last run. The ci kind is due now on a red signal even when its schedule is not due. Each Item reports `due` and `last_ran` separately in JSON, and a red-CI due row carries `verify_request` naming the sha and the red workflows. Tests: red CI with a fresh last run is still due; green CI not due; due vs last_ran both present; hook crash and repeat fingerprint signals.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee upkeep",
    "must_haves": {
      "truths": [
        "a red CI makes ci due even when the schedule is not due",
        "JSON separates due from last_ran"
      ],
      "prohibitions": [
        "No code comments",
        "No assertion weakened or removed",
        "No bee state edited by hand"
      ],
      "why": "PRD BEE-05 acceptance: Make upkeep see red CI before the schedule is due. Baseline 973ac3eff shows the gap (CONTEXT.md).",
      "out_of_scope": [
        "push, tag, release or deploy",
        "GitHub settings or branch protection",
        "other PRD IDs than BEE-05",
        "changes to waggledance code"
      ]
    },
    "behavior_change": true
  },
  {
    "id": "vr-7t",
    "feature": "verify-results",
    "title": "Check vr-7 independently and add its missing tests",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "vr-7"
    ],
    "decisions": [
      "D9"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-7t.md"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Independent tester for cell vr-7. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-7'). Run the built `bee upkeep due --kind ci --json` with a runs-file override holding the real red run of main 0af4ed9fe and record the output. Run the verify, then add tests for any acceptance case the implementer did not cover (you may add test functions in the test files the implementer touched; reserve them first). Write commands, exit codes and test counts to docs/history/verify-results/reports/vr-7t.md and commit with trailer cell: vr-7t. A red result is a finding: record it and stop; do not fix product code.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee upkeep",
    "must_haves": {
      "truths": [
        "the report names each acceptance case with its command and result"
      ],
      "prohibitions": [
        "No code comments",
        "No assertion weakened or removed",
        "No bee state edited by hand"
      ],
      "why": "PRD BEE-05 acceptance: Check vr-7 independently and add its missing tests. Baseline 973ac3eff shows the gap (CONTEXT.md).",
      "out_of_scope": [
        "push, tag, release or deploy",
        "GitHub settings or branch protection",
        "other PRD IDs than BEE-05",
        "changes to waggledance code"
      ]
    },
    "behavior_change": false
  },
  {
    "id": "vr-8",
    "feature": "verify-results",
    "title": "Add confidence and expiry to knowledge and hide expired patterns by default",
    "lane": "high-risk",
    "role": "code",
    "deps": [
      "vr-1",
      "vr-6"
    ],
    "decisions": [
      "D10"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/knowledge/check.rs",
      "packages/bee-rs/crates/bee/src/verbs/knowledge/routing.rs",
      "packages/bee-rs/crates/bee/src/verbs/knowledge/frame.rs",
      "packages/bee-rs/crates/bee/src/hooks/session_preamble/knowledge.rs",
      "packages/bee-rs/crates/bee/src/verbs/knowledge/tests.rs"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "BEE-06. Accept bee: keys `verified_at` (date), `confidence` (low|medium|high), `expires_at` (date), `scope` (text), and keep `sources`; validate their shape in knowledge check. A pattern whose expires_at is in the past is excluded from the preamble critical digest and from default `knowledge search`, `list` and `context` results; `--include-expired` shows it marked expired; `bee knowledge confirm` sets verified_at to today and moves expires_at forward (default 180 days, config knowledge.expiry_days) so it returns. Find where the preamble ranks critical patterns (rg 'Critical patterns'). Tests for each path.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee knowledge",
    "must_haves": {
      "truths": [
        "an expired pattern is absent from default results and present with --include-expired",
        "confirm restores it"
      ],
      "prohibitions": [
        "No code comments",
        "No assertion weakened or removed",
        "No bee state edited by hand"
      ],
      "why": "PRD BEE-06 acceptance: Add confidence and expiry to knowledge and hide expired patterns by default. Baseline 973ac3eff shows the gap (CONTEXT.md).",
      "out_of_scope": [
        "push, tag, release or deploy",
        "GitHub settings or branch protection",
        "other PRD IDs than BEE-06",
        "changes to waggledance code"
      ]
    },
    "behavior_change": true
  },
  {
    "id": "vr-8t",
    "feature": "verify-results",
    "title": "Check vr-8 independently and add its missing tests",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "vr-8"
    ],
    "decisions": [
      "D10"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-8t.md"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Independent tester for cell vr-8. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-8'). Create a sandbox bundle with one expired and one live pattern; drive the built binary for search, list, preamble digest and confirm; record outputs. Run the verify, then add tests for any acceptance case the implementer did not cover (you may add test functions in the test files the implementer touched; reserve them first). Write commands, exit codes and test counts to docs/history/verify-results/reports/vr-8t.md and commit with trailer cell: vr-8t. A red result is a finding: record it and stop; do not fix product code.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee knowledge",
    "must_haves": {
      "truths": [
        "the report names each acceptance case with its command and result"
      ],
      "prohibitions": [
        "No code comments",
        "No assertion weakened or removed",
        "No bee state edited by hand"
      ],
      "why": "PRD BEE-06 acceptance: Check vr-8 independently and add its missing tests. Baseline 973ac3eff shows the gap (CONTEXT.md).",
      "out_of_scope": [
        "push, tag, release or deploy",
        "GitHub settings or branch protection",
        "other PRD IDs than BEE-06",
        "changes to waggledance code"
      ]
    },
    "behavior_change": false
  },
  {
    "id": "vr-9",
    "feature": "verify-results",
    "title": "Group errors by origin and close fix-at only after a passing replay",
    "lane": "high-risk",
    "role": "code",
    "deps": [
      "vr-6"
    ],
    "decisions": [
      "D11"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/report_errors.rs",
      "packages/bee-rs/crates/bee/src/verbs/backlog.rs",
      "packages/bee-rs/crates/bee/src/verbs/fix_at.rs"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "BEE-09. report_errors.rs: add `--by origin` mapping each row to agent (cli-refusal, worker-status, stop-block), framework (hook-crash, detector, tool-failure raised by bee itself), environment (tool-failure from external tools, job-stall), requirement (rows whose code marks a missing input or spec). Show guard-deny rows that are correct denials in their own group `guard_denied`, never inside crash counts; a hook_crash row stays framework. Group by signature too: when a row matches a critical pattern signature (vr-6 matcher), show the pattern id. fix-at: read fix_at.rs and the backlog fix-at verbs; make `bee backlog fix-at close` refuse unless the group has a recorded guard_cmd (replay) and that replay runs green now (run it, record exit code); the replay is the group's recorded guard_cmd, never free text from the caller. Tests for each origin, the guard and crash split, and close refused without a passing replay.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee report_errors && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee fix_at",
    "must_haves": {
      "truths": [
        "guard denials are never counted as crashes",
        "fix-at close needs a passing replay"
      ],
      "prohibitions": [
        "No code comments",
        "No assertion weakened or removed",
        "No bee state edited by hand"
      ],
      "why": "PRD BEE-09 acceptance: Group errors by origin and close fix-at only after a passing replay. Baseline 973ac3eff shows the gap (CONTEXT.md).",
      "out_of_scope": [
        "push, tag, release or deploy",
        "GitHub settings or branch protection",
        "other PRD IDs than BEE-09",
        "changes to waggledance code"
      ]
    },
    "behavior_change": true
  },
  {
    "id": "vr-9t",
    "feature": "verify-results",
    "title": "Check vr-9 independently and add its missing tests",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "vr-9"
    ],
    "decisions": [
      "D11"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-9t.md"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Independent tester for cell vr-9. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-9'). Run the built `bee report errors --by origin --json --root` style read on a copy of the real store and record the groups (read only; never write to /mnt/data/Projects/goglbe/beehive). Run the verify, then add tests for any acceptance case the implementer did not cover (you may add test functions in the test files the implementer touched; reserve them first). Write commands, exit codes and test counts to docs/history/verify-results/reports/vr-9t.md and commit with trailer cell: vr-9t. A red result is a finding: record it and stop; do not fix product code.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee report_errors && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee fix_at",
    "must_haves": {
      "truths": [
        "the report names each acceptance case with its command and result"
      ],
      "prohibitions": [
        "No code comments",
        "No assertion weakened or removed",
        "No bee state edited by hand"
      ],
      "why": "PRD BEE-09 acceptance: Check vr-9 independently and add its missing tests. Baseline 973ac3eff shows the gap (CONTEXT.md).",
      "out_of_scope": [
        "push, tag, release or deploy",
        "GitHub settings or branch protection",
        "other PRD IDs than BEE-09",
        "changes to waggledance code"
      ]
    },
    "behavior_change": false
  },
  {
    "id": "vr-10",
    "feature": "verify-results",
    "title": "Load the preamble in layers and measure it",
    "lane": "high-risk",
    "role": "code",
    "deps": [],
    "decisions": [
      "D12"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs",
      "packages/bee-rs/crates/bee/src/hooks/session_preamble/mod.rs",
      "packages/bee-rs/crates/bee/src/verbs/report_context.rs",
      "packages/bee-rs/crates/bee/tests/fixtures/preamble_probes.json"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "BEE-07. budget.rs:110-169 emits the full 269-name command surface every session. Tag every preamble section with a layer: core (always), project (this repo's commands, map, decisions), task (sections bound to the active feature or class), reference (the command surface list and long digests, replaced by one pointer line naming `bee <verb> --help --brief` and `bee route`). Config `preamble.layers` default [core,project,task]; reference loads only when listed. Add `bee report context --preamble [--json]` that renders the preamble for this repo under each layer set and prints bytes and an estimated token count (bytes/4) per layer, plus a retrieval probe: for 20 rule questions in tests/fixtures/preamble_probes.json (question -> expected verb), check whether the expected verb is found through `bee route` or knowledge search or is present in the rendered text, and report hits for the full list vs layered mode. Tests: default layers drop the 269-name list; listing reference restores it; probe report shape.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee session_preamble && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee report_context",
    "must_haves": {
      "truths": [
        "the default preamble omits the reference layer",
        "the measure prints tokens per layer and probe hits for both modes"
      ],
      "prohibitions": [
        "No code comments",
        "No assertion weakened or removed",
        "No bee state edited by hand"
      ],
      "why": "PRD BEE-07 acceptance: Load the preamble in layers and measure it. Baseline 973ac3eff shows the gap (CONTEXT.md).",
      "out_of_scope": [
        "push, tag, release or deploy",
        "GitHub settings or branch protection",
        "other PRD IDs than BEE-07",
        "changes to waggledance code"
      ]
    },
    "behavior_change": true
  },
  {
    "id": "vr-10t",
    "feature": "verify-results",
    "title": "Check vr-10 independently and add its missing tests",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "vr-10"
    ],
    "decisions": [
      "D12"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-10t.md"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Independent tester for cell vr-10. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-10'). Run the built `bee report context --preamble --json` in this worktree and record tokens per layer and probe hits for full vs layered. Run the verify, then add tests for any acceptance case the implementer did not cover (you may add test functions in the test files the implementer touched; reserve them first). Write commands, exit codes and test counts to docs/history/verify-results/reports/vr-10t.md and commit with trailer cell: vr-10t. A red result is a finding: record it and stop; do not fix product code.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee session_preamble",
    "must_haves": {
      "truths": [
        "the report names each acceptance case with its command and result"
      ],
      "prohibitions": [
        "No code comments",
        "No assertion weakened or removed",
        "No bee state edited by hand"
      ],
      "why": "PRD BEE-07 acceptance: Check vr-10 independently and add its missing tests. Baseline 973ac3eff shows the gap (CONTEXT.md).",
      "out_of_scope": [
        "push, tag, release or deploy",
        "GitHub settings or branch protection",
        "other PRD IDs than BEE-07",
        "changes to waggledance code"
      ]
    },
    "behavior_change": false
  },
  {
    "id": "vr-11",
    "feature": "verify-results",
    "title": "Version bench and eval suites and catch a seeded regression",
    "lane": "high-risk",
    "role": "code",
    "deps": [],
    "decisions": [
      "D13"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/bench_group.rs",
      "packages/bee-rs/crates/bee/src/verbs/eval_group.rs",
      ".bee/bench"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "BEE-08. bench_group.rs parses tasks with id, base, check, forbid. Add `suite_version` and `category` (known-bug, feature, investigation, resume, fake-proof, integration, retrieval, ablation) to task frontmatter and to each bee-bench-run/1 row; `bee bench report` groups by suite_version and category. Add `bee bench run --tasks known-bug,feature --check-only`: run each task's check command against the task base, the base plus the reference patch, and the base plus the seeded-regression patch, in temporary worktrees, with no model: base must fail, reference must pass, regression must fail; report per task. Write 8 task files under .bee/bench/tasks, one per category, each with base, check, a reference patch at .bee/bench/solutions/<id>.patch and a seeded-regression patch at .bee/bench/regressions/<id>.patch, using small real beehive behaviors with a cheap scoped check. Tests: parse new fields; check-only flags a seeded regression red. Eval: add `suite_version` to the eval report.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee bench",
    "must_haves": {
      "truths": [
        "8 task files exist, one per category",
        "check-only marks every seeded regression red and every reference green"
      ],
      "prohibitions": [
        "No code comments",
        "No assertion weakened or removed",
        "No bee state edited by hand"
      ],
      "why": "PRD BEE-08 acceptance: Version bench and eval suites and catch a seeded regression. Baseline 973ac3eff shows the gap (CONTEXT.md).",
      "out_of_scope": [
        "push, tag, release or deploy",
        "GitHub settings or branch protection",
        "other PRD IDs than BEE-08",
        "changes to waggledance code"
      ]
    },
    "behavior_change": true
  },
  {
    "id": "vr-11t",
    "feature": "verify-results",
    "title": "Check vr-11 independently and add its missing tests",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "vr-11"
    ],
    "decisions": [
      "D13"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-11t.md"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Independent tester for cell vr-11. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-11'). Run the built `bee bench run --tasks known-bug,feature --check-only` over all 8 tasks and record per task base, reference and regression results. Run the verify, then add tests for any acceptance case the implementer did not cover (you may add test functions in the test files the implementer touched; reserve them first). Write commands, exit codes and test counts to docs/history/verify-results/reports/vr-11t.md and commit with trailer cell: vr-11t. A red result is a finding: record it and stop; do not fix product code.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee bench",
    "must_haves": {
      "truths": [
        "the report names each acceptance case with its command and result"
      ],
      "prohibitions": [
        "No code comments",
        "No assertion weakened or removed",
        "No bee state edited by hand"
      ],
      "why": "PRD BEE-08 acceptance: Check vr-11 independently and add its missing tests. Baseline 973ac3eff shows the gap (CONTEXT.md).",
      "out_of_scope": [
        "push, tag, release or deploy",
        "GitHub settings or branch protection",
        "other PRD IDs than BEE-08",
        "changes to waggledance code"
      ]
    },
    "behavior_change": false
  },
  {
    "id": "vr-12",
    "feature": "verify-results",
    "title": "Add instruction ablation and complexity routing variants to the bench",
    "lane": "high-risk",
    "role": "code",
    "deps": [
      "vr-11",
      "vr-10"
    ],
    "decisions": [
      "D14"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/bench_group.rs",
      ".bee/bench/variants"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "BEE-04 and BEE-10 harness. Add `--variants <file>` to bench run: each variant names instruction groups to drop (preamble reference layer, critical digest, named AGENTS.md bullet groups, LEADER.md build notes) applied only inside the run worktree, or a routing mode (single model vs complexity-routed: a task marked simple goes to the smaller model). Report per variant: pass rate, output and cache-read tokens, wall time, guard deny count from the run's error rows. Keep the owner caps (decision 40f1da30) and the stop after 3 capped runs. Write .bee/bench/variants/ablation.json (baseline plus 3 drop groups) and .bee/bench/variants/routing.json (baseline vs complexity-routed). No real model run in this cell; dry-run planning only. Tests for variant application and the report columns.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee bench",
    "must_haves": {
      "truths": [
        "variants apply only inside run worktrees",
        "the report shows pass, tokens, wall time and guard denies per variant"
      ],
      "prohibitions": [
        "Do not launch a model run",
        "No code comments",
        "No assertion weakened or removed",
        "No bee state edited by hand"
      ],
      "why": "PRD BEE-04/BEE-10 acceptance: Add instruction ablation and complexity routing variants to the bench. Baseline 973ac3eff shows the gap (CONTEXT.md).",
      "out_of_scope": [
        "push, tag, release or deploy",
        "GitHub settings or branch protection",
        "other PRD IDs than BEE-04/BEE-10",
        "changes to waggledance code"
      ]
    },
    "behavior_change": true
  },
  {
    "id": "vr-12t",
    "feature": "verify-results",
    "title": "Check vr-12 independently and add its missing tests",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "vr-12"
    ],
    "decisions": [
      "D14"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-12t.md"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Independent tester for cell vr-12. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-12'). Run `bee bench run --tasks known-bug --setups sonnet --dry-run --variants .bee/bench/variants/ablation.json` over 5 fixed tasks and record the plan; confirm no instruction file in the worktree changed. Run the verify, then add tests for any acceptance case the implementer did not cover (you may add test functions in the test files the implementer touched; reserve them first). Write commands, exit codes and test counts to docs/history/verify-results/reports/vr-12t.md and commit with trailer cell: vr-12t. A red result is a finding: record it and stop; do not fix product code.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee bench",
    "must_haves": {
      "truths": [
        "the report names each acceptance case with its command and result"
      ],
      "prohibitions": [
        "No code comments",
        "No assertion weakened or removed",
        "No bee state edited by hand"
      ],
      "why": "PRD BEE-04/BEE-10 acceptance: Check vr-12 independently and add its missing tests. Baseline 973ac3eff shows the gap (CONTEXT.md).",
      "out_of_scope": [
        "push, tag, release or deploy",
        "GitHub settings or branch protection",
        "other PRD IDs than BEE-04/BEE-10",
        "changes to waggledance code"
      ]
    },
    "behavior_change": false
  },
  {
    "id": "vr-13",
    "feature": "verify-results",
    "title": "Reject open P1 findings in bee verdict and run the injection fixtures",
    "lane": "high-risk",
    "role": "code",
    "deps": [
      "vr-4t"
    ],
    "decisions": [
      "D5",
      "D6",
      "d5db3966"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/verdict",
      "packages/bee-rs/crates/bee/tests/verdict_protocol.rs",
      "packages/bee-rs/crates/bee/tests/fixtures/verdict"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/protocol-r2.md",
      "docs/history/verify-results/reports/vr-4t.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Fix the two findings in docs/history/verify-results/reports/vr-4t.md. (1) Protocol r2 rule 1: a required criterion of kind review (or any criterion) whose cell or request has an open P1 review finding gives outcome fail and verification rejected. Read the review store the same way the cap door does (vr-5: finish_support.rs code_cap_refusal reads review-session findings with severity P1 not closed by status or p1_resolutions); link by the request's cell id or by an evidence_ref `review:<session-id>`. Add fixture F15-open-p1-review (request + expected + store data) giving rejected. (2) Add the tester's two adversarial fixtures into the repo as X1-shell-in-criteria-and-ref and X2-claims-pass-self-reported under tests/fixtures/verdict (recreate them from the report text: shell text in criteria text and in every evidence_ref kind including runs_file; claimed verified/pass/exit 0 with executor self-reported). In tests/verdict_protocol.rs run the built binary on both inside a temp dir and assert: neither is verified, X2 is unverified with reason self_reported, and no marker file appears anywhere under the temp dir. Prove on a git-archive export of HEAD.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_protocol && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee verdict",
    "must_haves": {
      "prohibitions": [
        "No code comments",
        "No assertion weakened or removed",
        "No bee state edited by hand",
        "Never execute command text from a request"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "other PRD IDs than BEE-02",
        "changes to waggledance code"
      ],
      "truths": [
        "an open P1 review finding gives rejected",
        "X1 and X2 run in cargo test, are not verified, and create no marker file"
      ],
      "why": "PRD BEE-02: refuse fake proof and open P1 when review is needed; vr-4t findings F-1, X1, X2."
    },
    "behavior_change": true
  },
  {
    "id": "vr-13t",
    "feature": "verify-results",
    "title": "Check vr-13 independently",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "vr-13"
    ],
    "decisions": [
      "D5",
      "D6",
      "d5db3966"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-13t.md"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/protocol-r2.md",
      "docs/history/verify-results/reports/vr-4t.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Independent tester for vr-13. Read its commit (git log --grep 'cell: vr-13'). On a git-archive export of HEAD, run the verify, confirm F15 rejected, X1 and X2 not verified with no marker file, and F01-F14 unchanged. Write commands, exit codes and counts to docs/history/verify-results/reports/vr-13t.md and commit with trailer cell: vr-13t. A red result is a finding: record it and stop.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_protocol",
    "must_haves": {
      "prohibitions": [
        "No code comments",
        "No assertion weakened or removed",
        "No bee state edited by hand",
        "Never execute command text from a request"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "other PRD IDs than BEE-02",
        "changes to waggledance code"
      ],
      "truths": [
        "the report names each case with its command and result"
      ],
      "why": "PRD BEE-02 independent check of vr-13."
    },
    "behavior_change": false
  },
  {
    "id": "vr-14",
    "feature": "verify-results",
    "title": "Run the cap proof refusals in observe mode first and replay them on history",
    "lane": "high-risk",
    "role": "code",
    "deps": [
      "vr-5t"
    ],
    "decisions": [
      "D7",
      "D15",
      "ba5f51b8",
      "50a9a6dd-8a6d-4121-bb3e-40aef799459c"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs",
      "packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs",
      "packages/bee-rs/crates/bee/src/verbs/cells/tests.rs",
      "packages/bee-rs/crates/bee/src/verbs/report_cap_proof.rs",
      "packages/bee-rs/crates/bee/src/verbs/mod.rs",
      "packages/bee-rs/crates/bee/src/config.rs",
      "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
      "packages/bee-rs/crates/bee/src/catalog.rs"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/reports/vr-5t.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "PRD rollout rule: a new blocking check runs record-only first and is compared with independent checks before it blocks. vr-5 added code_cap_refusal in finish_support.rs and calls it from handlers_close.rs as a hard refusal. (1) Add config cells.cap_proof_mode = observe|enforce, default observe. In observe, a cap that code_cap_refusal would refuse still caps and appends one audit row (kind cap-proof-would-refuse, with cell id and rule: self_reported, zero_tests, open_p1). In enforce, keep the current refusal. An invalid value refuses with a FIX. (2) Add verb `bee report cap-proof [--json] [--root <store>]` (new file src/verbs/report_cap_proof.rs) that replays code_cap_refusal over every capped cell (active and archived; reuse the reader report outcomes uses) and prints counts by rule plus the list of would-refuse cell ids with their proof line, JSON schema bee-cap-proof-replay/1. Register the verb and its flags in src/generated/registry_payload.json and update the pinned flag count in catalog.rs; check hooks::session_preamble command surface budget tests stay green. Tests: observe caps and writes the row; enforce refuses; invalid mode refuses; replay counts on a fixture store. Prove on a git-archive export of HEAD.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee cap_proof && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee cells::",
    "must_haves": {
      "prohibitions": [
        "No code comments",
        "No assertion weakened or removed",
        "No bee state edited by hand"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "other PRD IDs",
        "changes to waggledance code"
      ],
      "truths": [
        "observe mode caps and records a would-refuse row",
        "enforce mode refuses",
        "the replay lists would-refuse cells by rule"
      ],
      "why": "PRD rollout: record-only before blocking; false reject on the positive set must be measured."
    },
    "behavior_change": true
  },
  {
    "id": "vr-14t",
    "feature": "verify-results",
    "title": "Check vr-14 independently and measure false rejects on history",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "vr-14"
    ],
    "decisions": [
      "D7",
      "D15",
      "ba5f51b8",
      "50a9a6dd-8a6d-4121-bb3e-40aef799459c"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-14t.md"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/reports/vr-5t.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Independent tester for vr-14. Run the verify on a git-archive export of HEAD. Then run the built binary `bee report cap-proof --json --root /mnt/data/Projects/goglbe/beehive` (read only; never write to that store). For every would-refuse cell, read its proof line and judge by hand whether the refusal is right (a real self-reported or 0-test proof) or a false reject (a real runner proof the heuristic misread). Report total capped cells, would-refuse count per rule, false rejects with ids and why. Write it to docs/history/verify-results/reports/vr-14t.md and commit with trailer cell: vr-14t. A red result is a finding: record it and stop.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee cap_proof",
    "must_haves": {
      "prohibitions": [
        "No code comments",
        "No assertion weakened or removed",
        "No bee state edited by hand"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "other PRD IDs",
        "changes to waggledance code"
      ],
      "truths": [
        "the report gives the false reject count on the historical positive set with ids"
      ],
      "why": "PRD: report false rejects on the positive set separately."
    },
    "behavior_change": false
  },
  {
    "id": "vr-15",
    "feature": "verify-results",
    "title": "Align bee verdict with protocol r3",
    "lane": "high-risk",
    "role": "code",
    "deps": [
      "vr-13"
    ],
    "decisions": [
      "D5",
      "D6",
      "d5db3966"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/verdict",
      "packages/bee-rs/crates/bee/tests/verdict_protocol.rs",
      "packages/bee-rs/crates/bee/tests/fixtures/verdict",
      "docs/knowledge/areas/workflow-state/verdict-protocol.md"
    ],
    "read_first": [
      "docs/history/verify-results/protocol-r2.md",
      "docs/history/verify-results/protocol-r3.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Implement every change in docs/history/verify-results/protocol-r3.md on top of vr-4 and vr-13: (1) top-level request block ci {required, checks}: when required, each named check must pass on the expected sha via the ci check decision function; a request whose ci block lowers or drops the requirement against the lock gives unverified ci_requirement_lowered. (2) Rename reason codes in verbs/verdict/fields.rs: task_mismatch becomes identity_mismatch (covers project, goal_id, task_id, expected_revision against the lock), evidence_not_found becomes dangling_evidence; add ci_failed, ci_cancelled, ci_missing, wrong_revision, open_p1_review if absent. (3) Echo project, goal_id, task_id, request_id, event_id, profile and expected_revision verbatim at the top level of bee-verdict/1. (4) acceptance gets scope {goal_id, task_id, revision} and confirmation_ref; accepted only with a human confirmation for that exact scope. (5) Keep exit codes exactly as the r3 table. Update fixtures F10 (ci_requirement_lowered via the ci block), F12 (identity_mismatch), F13 (dangling_evidence) and every expected.json for the new echo fields, and add one test asserting the r3 exit codes. Update the knowledge concept. Prove on a git-archive export of HEAD.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_protocol && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee verdict",
    "must_haves": {
      "prohibitions": [
        "No code comments",
        "No assertion weakened or removed",
        "No bee state edited by hand",
        "Never execute command text from a request"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "other PRD IDs than BEE-02",
        "changes to waggledance code"
      ],
      "truths": [
        "F01-F15 give the r3 results and reason codes",
        "the verdict echoes the seven identity fields",
        "exit codes match the r3 table"
      ],
      "why": "PRD protocol: both leaders agree field names and run one fixture set; WD reply C1-C7."
    },
    "behavior_change": true
  },
  {
    "id": "vr-15t",
    "feature": "verify-results",
    "title": "Check vr-15 independently against protocol r3",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "vr-15"
    ],
    "decisions": [
      "D5",
      "D6",
      "d5db3966"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-15t.md"
    ],
    "read_first": [
      "docs/history/verify-results/protocol-r3.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Independent tester for vr-15. On a git-archive export of HEAD build bee and run `bee verdict check --request <fixture> --json` for F01-F15, X1 and X2 by hand; record for each the exit code, verification, reasons and the seven echoed identity fields, and compare with protocol-r3.md. Write the table to docs/history/verify-results/reports/vr-15t.md and commit with trailer cell: vr-15t. This table is the one WD runs against. A red result is a finding: record it and stop.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_protocol",
    "must_haves": {
      "prohibitions": [
        "No code comments",
        "No assertion weakened or removed",
        "No bee state edited by hand",
        "Never execute command text from a request"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "other PRD IDs than BEE-02",
        "changes to waggledance code"
      ],
      "truths": [
        "the report table covers F01-F15, X1, X2 with exit code, verification and reasons"
      ],
      "why": "PRD: WD must read real Bee output; fixture ids, commands and results are recorded."
    },
    "behavior_change": false
  },
  {
    "id": "vr-16",
    "feature": "verify-results",
    "title": "Make the full suite green on a clean checkout of the feature branch",
    "lane": "high-risk",
    "role": "code",
    "deps": [
      "vr-6",
      "vr-8",
      "vr-15"
    ],
    "decisions": [
      "D1",
      "D15",
      "3ca78af4"
    ],
    "files": [
      "packages/bee-rs/crates/bee/tests/fixtures/knowledge_ratchet.json",
      "docs/knowledge",
      "docs/history/verify-results/reports",
      "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
      "packages/bee-rs/crates/bee/src/catalog.rs",
      "packages/bee-rs/crates/bee/src/verbs/knowledge",
      "packages/bee-rs/crates/bee/src/hooks/session_close/tests.rs"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/reports/vr-6t.md",
      "docs/history/verify-results/reports/vr-9t.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Integration fix. Make a clean detached git worktree of HEAD in a fresh mktemp dir (git worktree add --detach), use a private CARGO_TARGET_DIR, and run `cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` and the full suite with --no-fail-fast there. Fix every red at its cause in this worktree. Known reds: (a) tests/knowledge_ratchet.rs: dangling_source 2 (find the 2 sources; name a tracked path instead) and not_canonical 66 vs 65 (fix the new non-canonical finding; if a count went DOWN, lower the baseline to the new count, never raise it); knowledge_index_has_no_stale_generated_file (regenerate the index text the test names); (b) hooks::cli_shape::documented_invocations::no_shipped_command_spelling_is_refused_by_the_widened_guard: fix the documented spellings in docs/history/verify-results/reports/*.md or register missing flags; (c) vr-8 added knowledge flags (for example --include-expired) without registry entries: register every new flag of this feature in src/generated/registry_payload.json and update the pinned flag count in catalog.rs; (d) the 3 helpers vr-2 made portable in src/hooks/session_close/tests.rs are dead code on Windows: gate them with cfg so `cargo check --tests --target x86_64-pc-windows-gnu` stays exit 0 without new warnings. Record every red you found with its cause and fix in docs/history/verify-results/reports/vr-16.md. Remove the temporary worktree at the end (git worktree remove).",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_ratchet && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee cli_shape",
    "must_haves": {
      "prohibitions": [
        "No code comments",
        "No assertion weakened or removed",
        "No bee state edited by hand",
        "Never raise a ratchet baseline",
        "Never delete or ignore a test to make it pass"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "new features",
        "changes to waggledance code"
      ],
      "truths": [
        "clippy -D warnings exit 0 on a clean checkout",
        "the full suite with --no-fail-fast passes on a clean checkout",
        "vr-16.md lists each red with cause and fix"
      ],
      "why": "PRD: never build on red; full declared suite once per feature before merge."
    },
    "behavior_change": false
  },
  {
    "id": "vr-16t",
    "feature": "verify-results",
    "title": "Check the full suite independently on a clean checkout",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "vr-16"
    ],
    "decisions": [
      "D1",
      "D15",
      "3ca78af4"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-16t.md"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/reports/vr-6t.md",
      "docs/history/verify-results/reports/vr-9t.md",
      "docs/history/verify-results/reports/vr-16.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Independent tester for vr-16. In a fresh detached git worktree of HEAD (mktemp dir, private CARGO_TARGET_DIR), run clippy -D warnings, the full suite with --no-fail-fast, and `cargo check --release --tests --keep-going --target x86_64-pc-windows-gnu`. Record every target's test result line, totals, ignored count and exit codes in docs/history/verify-results/reports/vr-16t.md and commit with trailer cell: vr-16t. Remove the temporary worktree. A red result is a finding: record it and stop.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_ratchet && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee cli_shape",
    "must_haves": {
      "prohibitions": [
        "No code comments",
        "No assertion weakened or removed",
        "No bee state edited by hand",
        "Never raise a ratchet baseline",
        "Never delete or ignore a test to make it pass"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "new features",
        "changes to waggledance code"
      ],
      "truths": [
        "the report shows clippy, full suite and Windows check results on a clean checkout"
      ],
      "why": "PRD: never build on red; full declared suite once per feature before merge."
    },
    "behavior_change": false
  },
  {
    "id": "vr-17",
    "feature": "verify-results",
    "title": "Let the critical pattern test accept doctrine guards and refuse template text",
    "lane": "high-risk",
    "role": "code",
    "deps": [
      "vr-6"
    ],
    "decisions": [
      "D8",
      "6f66a551",
      "d0bbb5bf"
    ],
    "files": [
      "packages/bee-rs/crates/bee/tests/critical_signatures.rs"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/reports/vr-6t.md",
      "docs/history/verify-results/reports/vr-6-review.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Extend tests/critical_signatures.rs. Each critical pattern has signature_kind one of: signature (current rule: regex, sample verbatim at signature_source), behavioral (regression_test names an existing `fn` in packages/bee-rs), doctrine (doctrine_ref is `<path>:<line>` of a tracked file such as AGENTS.md, .bee/LEADER.md, a skill or playbook, and doctrine_quote is a verbatim substring of that file within 5 lines of the given line), or unguarded (unguarded_reason, at least 12 words). Add checks: no two critical patterns share the same unguarded_reason, signature_sample, or doctrine_quote text; a sample of the form used in dd44b0a82 (`pattern recurrence: <slug> observed in`) fails. Keep every current check. Unguarded stays allowed in this cell. Write a short test-only change; do not edit pattern files.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures",
    "must_haves": {
      "prohibitions": [
        "No code comments",
        "No assertion weakened or removed",
        "No bee state edited by hand",
        "No template text: every reason and sample is specific to its pattern",
        "Never change a pattern's lesson or its critical flag"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "other PRD IDs than BEE-03",
        "changes to waggledance code"
      ],
      "truths": [
        "the test accepts the four kinds with their proofs",
        "repeated reason, sample or quote text fails"
      ],
      "why": "PRD BEE-03: signatures and regression tests after a real review."
    },
    "behavior_change": false
  },
  {
    "id": "vr-18a",
    "feature": "verify-results",
    "title": "Review critical patterns part 1 of 3 and guard each with real text or a test",
    "lane": "high-risk",
    "role": "code",
    "deps": [
      "vr-17"
    ],
    "decisions": [
      "D8",
      "6f66a551",
      "d0bbb5bf"
    ],
    "files": [
      "docs/knowledge/patterns/20260710-a-boundary-that-lists-field-names-will-leak.md",
      "docs/knowledge/patterns/20260710-a-non-exposure-invariant-needs-a-test-on.md",
      "docs/knowledge/patterns/20260710-never-release-another-agents-reservations-on-a-stall.md",
      "docs/knowledge/patterns/20260711-a-control-token-in-free-text-is-injectable.md",
      "docs/knowledge/patterns/20260713-a-guard-that-tests-one-state-is-a.md",
      "docs/knowledge/patterns/20260713-a-shared-suite-red-is-not-yours-while.md",
      "docs/knowledge/patterns/20260713-promote-an-order-to-the-always-loaded-layer.md",
      "docs/knowledge/patterns/20260714-a-fail-open-host-swallows-fail-closed-throws.md",
      "docs/knowledge/patterns/20260714-a-state-name-that-asserts-history-with-nothing.md",
      "docs/knowledge/patterns/20260714-hardcoded-fixture-file-lists-rot-silently.md",
      "docs/knowledge/patterns/20260715-shipping-a-lib-file-means-shipping-the-manifest.md",
      "docs/knowledge/patterns/20260719-with-concurrent-sessions-possible-the-claim-precedes-the.md",
      "docs/knowledge/patterns/20260720-a-structural-review-never-satisfies-the-adversarial-obligation.md",
      "docs/knowledge/patterns/20260721-local-green-is-worthless-if-suites-inherit-harness.md",
      "docs/knowledge/patterns/20260722-a-coverage-gate-derives-ground-truth-it-never-compares-two-hand-lists.md",
      "docs/knowledge/patterns/20260722-a-migration-is-not-done-until-its-instructions-are.md",
      "docs/knowledge/patterns/20260723-a-scan-scope-set-from-assumption-passes-green-while-hiding-the-bug.md",
      "docs/knowledge/patterns/20260723-an-append-only-learning-artifact-transmits-obsolete-advice.md",
      "docs/history/verify-results/reports/vr-18a-review.md",
      "packages/bee-rs/crates/bee/tests/critical_regressions.rs"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-6t.md",
      "docs/history/verify-results/reports/vr-6-review.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Review these 18 critical patterns one by one (each file under docs/knowledge/patterns/): 20260710-a-boundary-that-lists-field-names-will-leak, 20260710-a-non-exposure-invariant-needs-a-test-on, 20260710-never-release-another-agents-reservations-on-a-stall, 20260711-a-control-token-in-free-text-is-injectable, 20260713-a-guard-that-tests-one-state-is-a, 20260713-a-shared-suite-red-is-not-yours-while, 20260713-promote-an-order-to-the-always-loaded-layer, 20260714-a-fail-open-host-swallows-fail-closed-throws, 20260714-a-state-name-that-asserts-history-with-nothing, 20260714-hardcoded-fixture-file-lists-rot-silently, 20260715-shipping-a-lib-file-means-shipping-the-manifest, 20260719-with-concurrent-sessions-possible-the-claim-precedes-the, 20260720-a-structural-review-never-satisfies-the-adversarial-obligation, 20260721-local-green-is-worthless-if-suites-inherit-harness, 20260722-a-coverage-gate-derives-ground-truth-it-never-compares-two-hand-lists, 20260722-a-migration-is-not-done-until-its-instructions-are, 20260723-a-scan-scope-set-from-assumption-passes-green-while-hiding-the-bug, 20260723-an-append-only-learning-artifact-transmits-obsolete-advice. For each, read the whole body, its evidence, evidence_ref, anchors, sources and decisions, then search packages/bee-rs/crates/bee/src, tests, scripts/, skills/, AGENTS.md and .bee/LEADER.md for the guard. Pick the strongest true guard, in this order: (1) signature: text the guard prints when the failure recurs (a refusal, error, panic or assert message), as a Rust regex, with signature_sample verbatim at signature_source `<path>:<line>`; (2) behavioral: regression_test naming an existing test fn that fails when the lesson is broken; (3) if a code guard exists with no test, WRITE a focused regression test in the test file this cell owns and name it as regression_test; (4) doctrine: doctrine_ref `<path>:<line>` and verbatim doctrine_quote of the rule that encodes the lesson; (5) only when none exists, unguarded with a specific reason of at least 12 words naming what is missing. Set signature_kind accordingly in the bee: block; add no other change to the pattern. Write one row per pattern in {H}reports/vr-18{'abc'[i]}-review.md (pattern, kind, source, one specific reason). Prove with the verify on a git-archive export of HEAD.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_regressions",
    "must_haves": {
      "prohibitions": [
        "No code comments",
        "No assertion weakened or removed",
        "No bee state edited by hand",
        "No template text: every reason and sample is specific to its pattern",
        "Never change a pattern's lesson or its critical flag"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "other PRD IDs than BEE-03",
        "changes to waggledance code"
      ],
      "truths": [
        "every listed pattern has signature_kind with a real proof or a specific unguarded reason",
        "the review file has one specific row per pattern"
      ],
      "why": "PRD BEE-03: signatures and regression tests for the critical patterns after review."
    },
    "behavior_change": false
  },
  {
    "id": "vr-18b",
    "feature": "verify-results",
    "title": "Review critical patterns part 2 of 3 and guard each with real text or a test",
    "lane": "high-risk",
    "role": "code",
    "deps": [
      "vr-17"
    ],
    "decisions": [
      "D8",
      "6f66a551",
      "d0bbb5bf"
    ],
    "files": [
      "docs/knowledge/patterns/20260724-scheduler-blind-to-regen-side-effects.md",
      "docs/knowledge/patterns/20260725-a-resolver-added-beside-the-old-one-is-dead-code.md",
      "docs/knowledge/patterns/20260728-one-membership-hand-copied-six-times-has-no-owner-and-no-alarm.md",
      "docs/knowledge/patterns/20260729-a-gate-keyed-on-an-annotation-misses-exactly-what-it-exists-to-catch.md",
      "docs/knowledge/patterns/20260729-an-advisory-check-that-is-wrong-survives-because-it-cannot-cost-anything.md",
      "docs/knowledge/patterns/20260805-source-that-ships-without-reinstalling-the-binary-the-hooks-call-is-inert.md",
      "docs/knowledge/patterns/20260806-a-guard-on-the-shared-index-does-not-stop-a-path-scoped-commit-naming-someone-elses-file.md",
      "docs/knowledge/patterns/20260806-arm-a-refusal-only-after-its-own-remedy-is-proven-to-work.md",
      "docs/knowledge/patterns/20260807-fix-the-fan-out-not-the-cell-of-it-that-was-reported.md",
      "docs/knowledge/patterns/20260812-a-guard-and-its-tests-are-one-model-so-green-proves-only-that-the-model-agrees-with-itself.md",
      "docs/knowledge/patterns/20260813-a-refusal-from-one-verb-of-a-family-does-not-speak-for-the-verb-the-contract-rests-on.md",
      "docs/knowledge/patterns/20260814-a-phase-record-that-drifts-is-caught-by-the-guard-that-counts-things-not-the-one-that-reads-state.md",
      "docs/knowledge/patterns/20260814-probing-a-mutating-verb-against-the-default-record-is-still-a-write.md",
      "docs/knowledge/patterns/20260818-a-green-count-is-not-evidence-that-your-new-test-ran.md",
      "docs/knowledge/patterns/20260818-a-never-do-x-twice-constraint-is-invisible-to-a-suite-that-only-asserts-outcomes.md",
      "docs/knowledge/patterns/20260818-a-rule-checked-at-two-points-needs-one-shared.md",
      "docs/knowledge/patterns/20260818-a-sweep-proven-by-a-matcher-inherits-the-matchers-blind-spots.md",
      "docs/knowledge/patterns/20260818-a-write-placed-before-a-self-check-makes-the.md",
      "docs/history/verify-results/reports/vr-18b-review.md",
      "packages/bee-rs/crates/bee/tests/critical_regressions_2.rs"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-6t.md",
      "docs/history/verify-results/reports/vr-6-review.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Review these 18 critical patterns one by one (each file under docs/knowledge/patterns/): 20260724-scheduler-blind-to-regen-side-effects, 20260725-a-resolver-added-beside-the-old-one-is-dead-code, 20260728-one-membership-hand-copied-six-times-has-no-owner-and-no-alarm, 20260729-a-gate-keyed-on-an-annotation-misses-exactly-what-it-exists-to-catch, 20260729-an-advisory-check-that-is-wrong-survives-because-it-cannot-cost-anything, 20260805-source-that-ships-without-reinstalling-the-binary-the-hooks-call-is-inert, 20260806-a-guard-on-the-shared-index-does-not-stop-a-path-scoped-commit-naming-someone-elses-file, 20260806-arm-a-refusal-only-after-its-own-remedy-is-proven-to-work, 20260807-fix-the-fan-out-not-the-cell-of-it-that-was-reported, 20260812-a-guard-and-its-tests-are-one-model-so-green-proves-only-that-the-model-agrees-with-itself, 20260813-a-refusal-from-one-verb-of-a-family-does-not-speak-for-the-verb-the-contract-rests-on, 20260814-a-phase-record-that-drifts-is-caught-by-the-guard-that-counts-things-not-the-one-that-reads-state, 20260814-probing-a-mutating-verb-against-the-default-record-is-still-a-write, 20260818-a-green-count-is-not-evidence-that-your-new-test-ran, 20260818-a-never-do-x-twice-constraint-is-invisible-to-a-suite-that-only-asserts-outcomes, 20260818-a-rule-checked-at-two-points-needs-one-shared, 20260818-a-sweep-proven-by-a-matcher-inherits-the-matchers-blind-spots, 20260818-a-write-placed-before-a-self-check-makes-the. For each, read the whole body, its evidence, evidence_ref, anchors, sources and decisions, then search packages/bee-rs/crates/bee/src, tests, scripts/, skills/, AGENTS.md and .bee/LEADER.md for the guard. Pick the strongest true guard, in this order: (1) signature: text the guard prints when the failure recurs (a refusal, error, panic or assert message), as a Rust regex, with signature_sample verbatim at signature_source `<path>:<line>`; (2) behavioral: regression_test naming an existing test fn that fails when the lesson is broken; (3) if a code guard exists with no test, WRITE a focused regression test in the test file this cell owns and name it as regression_test; (4) doctrine: doctrine_ref `<path>:<line>` and verbatim doctrine_quote of the rule that encodes the lesson; (5) only when none exists, unguarded with a specific reason of at least 12 words naming what is missing. Set signature_kind accordingly in the bee: block; add no other change to the pattern. Write one row per pattern in {H}reports/vr-18{'abc'[i]}-review.md (pattern, kind, source, one specific reason). Prove with the verify on a git-archive export of HEAD.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_regressions_2",
    "must_haves": {
      "prohibitions": [
        "No code comments",
        "No assertion weakened or removed",
        "No bee state edited by hand",
        "No template text: every reason and sample is specific to its pattern",
        "Never change a pattern's lesson or its critical flag"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "other PRD IDs than BEE-03",
        "changes to waggledance code"
      ],
      "truths": [
        "every listed pattern has signature_kind with a real proof or a specific unguarded reason",
        "the review file has one specific row per pattern"
      ],
      "why": "PRD BEE-03: signatures and regression tests for the critical patterns after review."
    },
    "behavior_change": false
  },
  {
    "id": "vr-18c",
    "feature": "verify-results",
    "title": "Review critical patterns part 3 of 3 and guard each with real text or a test",
    "lane": "high-risk",
    "role": "code",
    "deps": [
      "vr-17"
    ],
    "decisions": [
      "D8",
      "6f66a551",
      "d0bbb5bf"
    ],
    "files": [
      "docs/knowledge/patterns/20260818-defaults-merged-into-a-read-erase-the-difference-between-absent-and-refused.md",
      "docs/knowledge/patterns/20260819-a-test-that-derives-its-fixture-from-the-constant-under-test-only-proves-the-code-agrees-with-itself.md",
      "docs/knowledge/patterns/20260821-a-door-placed-before-an-older-one-inherits-every-case-the-older-one-answered.md",
      "docs/knowledge/patterns/20260821-a-faked-seam-hides-the-parse.md",
      "docs/knowledge/patterns/20260821-a-platform-job-red-on-a-build-error-is-an-unknown-number-of-failures.md",
      "docs/knowledge/patterns/20260821-instruction-text-is-an-untested-code-path.md",
      "docs/knowledge/patterns/20260825-a-flake-is-a-defect-in-the-tests-mechanism.md",
      "docs/knowledge/patterns/20260825-a-guard-deleted-with-its-runtime-is-a-guard-removed.md",
      "docs/knowledge/patterns/20260825-cargo-test-stops-at-the-first-failing-target.md",
      "docs/knowledge/patterns/20260825-plausibility-is-not-evidence-and-only-a-second-reader-catches-it.md",
      "docs/knowledge/patterns/20260826-a-non-event-in-a-mined-stream-teaches-a-lesson-out-of-silence.md",
      "docs/knowledge/patterns/20260826-a-truncated-identifier-is-not-an-identifier.md",
      "docs/knowledge/patterns/20260826-a-wrapper-on-path-is-not-the-binary-a-derivation-reads.md",
      "docs/knowledge/patterns/20260827-a-dead-worker-has-the-code-and-is-missing-the-last-mechanical-step.md",
      "docs/knowledge/patterns/20260828-an-allowlist-that-names-a-client-grants-every-subcommand-it-has.md",
      "docs/knowledge/patterns/20260829-a-guard-that-fails-open-on-data-it-merely-read.md",
      "docs/knowledge/patterns/20260830-existence-is-not-evidence.md",
      "docs/knowledge/patterns/20260920-an-exit-code-several-paths-produce-cannot-prove-a-side-effect-did-not-happen.md",
      "docs/history/verify-results/reports/vr-18c-review.md",
      "packages/bee-rs/crates/bee/tests/critical_regressions_3.rs"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-6t.md",
      "docs/history/verify-results/reports/vr-6-review.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Review these 18 critical patterns one by one (each file under docs/knowledge/patterns/): 20260818-defaults-merged-into-a-read-erase-the-difference-between-absent-and-refused, 20260819-a-test-that-derives-its-fixture-from-the-constant-under-test-only-proves-the-code-agrees-with-itself, 20260821-a-door-placed-before-an-older-one-inherits-every-case-the-older-one-answered, 20260821-a-faked-seam-hides-the-parse, 20260821-a-platform-job-red-on-a-build-error-is-an-unknown-number-of-failures, 20260821-instruction-text-is-an-untested-code-path, 20260825-a-flake-is-a-defect-in-the-tests-mechanism, 20260825-a-guard-deleted-with-its-runtime-is-a-guard-removed, 20260825-cargo-test-stops-at-the-first-failing-target, 20260825-plausibility-is-not-evidence-and-only-a-second-reader-catches-it, 20260826-a-non-event-in-a-mined-stream-teaches-a-lesson-out-of-silence, 20260826-a-truncated-identifier-is-not-an-identifier, 20260826-a-wrapper-on-path-is-not-the-binary-a-derivation-reads, 20260827-a-dead-worker-has-the-code-and-is-missing-the-last-mechanical-step, 20260828-an-allowlist-that-names-a-client-grants-every-subcommand-it-has, 20260829-a-guard-that-fails-open-on-data-it-merely-read, 20260830-existence-is-not-evidence, 20260920-an-exit-code-several-paths-produce-cannot-prove-a-side-effect-did-not-happen. For each, read the whole body, its evidence, evidence_ref, anchors, sources and decisions, then search packages/bee-rs/crates/bee/src, tests, scripts/, skills/, AGENTS.md and .bee/LEADER.md for the guard. Pick the strongest true guard, in this order: (1) signature: text the guard prints when the failure recurs (a refusal, error, panic or assert message), as a Rust regex, with signature_sample verbatim at signature_source `<path>:<line>`; (2) behavioral: regression_test naming an existing test fn that fails when the lesson is broken; (3) if a code guard exists with no test, WRITE a focused regression test in the test file this cell owns and name it as regression_test; (4) doctrine: doctrine_ref `<path>:<line>` and verbatim doctrine_quote of the rule that encodes the lesson; (5) only when none exists, unguarded with a specific reason of at least 12 words naming what is missing. Set signature_kind accordingly in the bee: block; add no other change to the pattern. Write one row per pattern in {H}reports/vr-18{'abc'[i]}-review.md (pattern, kind, source, one specific reason). Prove with the verify on a git-archive export of HEAD.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_regressions_3",
    "must_haves": {
      "prohibitions": [
        "No code comments",
        "No assertion weakened or removed",
        "No bee state edited by hand",
        "No template text: every reason and sample is specific to its pattern",
        "Never change a pattern's lesson or its critical flag"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "other PRD IDs than BEE-03",
        "changes to waggledance code"
      ],
      "truths": [
        "every listed pattern has signature_kind with a real proof or a specific unguarded reason",
        "the review file has one specific row per pattern"
      ],
      "why": "PRD BEE-03: signatures and regression tests for the critical patterns after review."
    },
    "behavior_change": false
  },
  {
    "id": "vr-18t",
    "feature": "verify-results",
    "title": "Check the critical pattern review independently",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "vr-17",
      "vr-18a",
      "vr-18b",
      "vr-18c"
    ],
    "decisions": [
      "D8",
      "6f66a551",
      "d0bbb5bf"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-18t.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-6t.md",
      "docs/history/verify-results/reports/vr-6-review.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Independent tester for vr-17 and vr-18a-c. On a git-archive export of HEAD run the verify and the critical_regressions tests. Count critical patterns per signature_kind. Pick 8 at random (fixed seed) across kinds and confirm by reading the cited source that each sample, quote or test really guards the lesson; pick 5 unguarded ones (if any) and try for 5 minutes each to find a guard the reviewer missed. Write the counts and findings to docs/history/verify-results/reports/vr-18t.md and commit with trailer cell: vr-18t. A red result is a finding: record it and stop.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures",
    "must_haves": {
      "prohibitions": [
        "No code comments",
        "No assertion weakened or removed",
        "No bee state edited by hand",
        "No template text: every reason and sample is specific to its pattern",
        "Never change a pattern's lesson or its critical flag"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "other PRD IDs than BEE-03",
        "changes to waggledance code"
      ],
      "truths": [
        "the report gives counts per kind and checks 8 random guards"
      ],
      "why": "PRD BEE-03 independent check."
    },
    "behavior_change": false
  },
  {
    "id": "vr-19",
    "feature": "verify-results",
    "title": "Export the verdict fixture bundle for the WD reader",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "vr-15t"
    ],
    "decisions": [
      "D5",
      "D6",
      "d5db3966"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-19.md"
    ],
    "read_first": [
      "docs/history/verify-results/protocol-r3.md",
      "docs/history/verify-results/reports/vr-15t.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "WD asked (run-922190d8f5ceac9c) for a data-only bundle at /tmp/bee-wd-exchange/08075e20c/. Make a detached git worktree of commit 08075e20c in a fresh mktemp dir, build bee there with a private CARGO_TARGET_DIR, then write: (1) fixtures/ = a copy of packages/bee-rs/crates/bee/tests/fixtures/verdict/ at 08075e20c (F01-F15, X1, X2, store/); (2) bin/bee = that built binary, bin/bee.sha256, bin/version.txt = output of `bin/bee version`; (3) outputs/<ID>.json and outputs/<ID>.exit = real stdout and exit code of `bee verdict check --request <file> --json` for every fixture, run exactly the way docs/history/verify-results/reports/vr-15t.md describes (fresh project dir per fixture, store copy with dot-bee renamed to .bee, onboarding/state/config files, BEEHIVE_CONFIG_DIR, the pre and lock steps for F08, F09, F10, F12, marker replacement for X1 and X2), plus outputs/RUN.md listing each exact command and its working dir; (4) MANIFEST.sha256 over every file (sha256sum format, relative paths). No beehive source code in the bundle. Remove the temporary worktree. Record the bundle path, the MANIFEST.sha256 sha256, and a table of fixture -> exit -> verification -> reasons in docs/history/verify-results/reports/vr-19.md and commit it with trailer cell: vr-19. Compare each output with its .expected.json; a mismatch is a finding: record it and stop.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_protocol",
    "must_haves": {
      "truths": [
        "the bundle holds fixtures, bin, outputs and MANIFEST.sha256",
        "every output matches its expected file"
      ],
      "prohibitions": [
        "No beehive source code in the bundle",
        "No code comments",
        "No bee state edited by hand"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code"
      ],
      "why": "PRD protocol: WD must read the real Bee output; fixture ids, commands, results and SHAs on both sides."
    },
    "behavior_change": false
  },
  {
    "id": "vr-20",
    "feature": "verify-results",
    "title": "Make the Windows test run finish and fix the Windows test failures",
    "lane": "high-risk",
    "role": "code",
    "deps": [
      "vr-16t"
    ],
    "decisions": [
      "D2",
      "D3"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/herding/run.rs",
      "packages/bee-rs/crates/bee/src/hooks/activity.rs",
      "packages/bee-rs/crates/bee/src/hooks/session_init.rs",
      "packages/bee-rs/crates/bee/src/hooks/adapter.rs",
      "packages/bee-rs/crates/bee/src/hooks/supply_chain",
      "packages/bee-rs/crates/bee/src/hooks/write_guard",
      "packages/bee-rs/crates/bee/src/verbs/lead_group.rs",
      "packages/bee-rs/crates/bee/src/verbs/verdict",
      "docs/history/verify-results/reports/vr-20.md"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/reports/vr-2t.md",
      ".bee/tmp/verify-results/win1-failed.txt"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "BEE-01 Windows runtime. The Windows workflow run 50288248033 at 25b38a3cf now compiles but never finishes: the job hit its 40 minute timeout. The full log is at /mnt/data/Projects/goglbe/beehive/.bee/tmp/verify-results/win1b.log (read it, grep for FAILED and 'running for over'). Two tests hang on Windows: herding::run::tests::execute_cancelled_records_closed_pane_true and herding::run::tests::execute_interrupted_leaves_pane_open. 57 tests of the bee unit binary FAILED; their names are in /mnt/data/Projects/goglbe/beehive/.bee/tmp/verify-results/win1-failed.txt (42 in hooks::activity, 4 verbs::lead_group, 3 hooks::write_guard, 3 hooks::supply_chain, 3 hooks::session_init, 1 hooks::adapter, 1 verbs::verdict). The log has no panic text because libtest prints failures only at the end. (1) Find why each hanging test blocks on Windows (a unix signal, a child process that never exits, a pipe never closed, a sh spawn) and fix the cause so the test ends on Windows; if the behavior under test is truly unix-only in the product code (the product path is itself cfg(unix)), gate the test with the same cfg, never otherwise. (2) For each failed test, read the test and the code it drives and fix the Windows cause where it is evident: path separators, HOME versus USERPROFILE, drive letters, sh or bash spawns, file modes, case of paths, CRLF. Fix product code when the product is wrong on Windows; fix the test when only the test assumes unix. Never weaken or delete an assertion. (3) Prove on this machine: `cargo check --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml` exit 0, `cargo clippy --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` exit 0, and the Linux tests of every module you touched stay green. GitHub Windows is the only runner; the leader pushes and reads it. In docs/history/verify-results/reports/vr-20.md list each hang and each failed test with its cause, its fix, or why it needs the next Windows log.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo check --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- herding::run hooks::activity hooks::session_init hooks::adapter hooks::supply_chain hooks::write_guard verbs::lead_group verbs::verdict",
    "must_haves": {
      "truths": [
        "the two hanging tests end on Windows or are gated with the cfg of a unix-only product path",
        "the report names a cause for each of the 57 failed tests or says it needs the next Windows log"
      ],
      "prohibitions": [
        "No assertion weakened or removed",
        "No cfg gate that hides a product path reachable on Windows",
        "No code comments",
        "No bee state edited by hand",
        "No change to the Windows workflow timeout"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "other PRD IDs than BEE-01",
        "changes to waggledance code"
      ],
      "why": "PRD BEE-01: Windows green three runs in a row. The first compiled run shows hangs and 57 failures."
    },
    "behavior_change": true
  },
  {
    "id": "vr-20t",
    "feature": "verify-results",
    "title": "Check vr-20 independently",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "vr-20"
    ],
    "decisions": [
      "D2"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-20t.md"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/reports/vr-20.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Independent tester for cell vr-20. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-20$'). Check: no assertion was weakened or removed; every new cfg gate matches a product path that is itself unix-only; each hang fix removes the cause and does not only add a timeout. Run the cell verify and `cargo clippy --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml -- -D warnings`. Write commands, exit codes, test counts and findings to docs/history/verify-results/reports/vr-20t.md and commit with trailer cell: vr-20t. A red result is a finding: record it and stop; do not fix product code.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo check --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml",
    "must_haves": {
      "truths": [
        "the report names each check with its command and result"
      ],
      "prohibitions": [
        "No product code changed",
        "No code comments",
        "No bee state edited by hand"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code"
      ],
      "why": "PRD BEE-01 independent check."
    },
    "behavior_change": false
  },
  {
    "id": "vr-21",
    "feature": "verify-results",
    "title": "Fix the 35 Windows test failures of the second Windows run",
    "lane": "high-risk",
    "role": "code",
    "deps": [
      "vr-20t"
    ],
    "decisions": [
      "D2",
      "3bdd516c-2fd6-4077-8cfc-fc95f4d70ce0"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/hooks",
      "packages/bee-rs/crates/bee/src/verbs",
      "packages/bee-rs/crates/bee/src/herding",
      "packages/bee-rs/crates/bee/tests",
      "docs/history/verify-results/reports/vr-21.md"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/reports/vr-20.md",
      "docs/history/verify-results/reports/vr-20t.md",
      ".bee/tmp/verify-results/win2-failed.txt"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "BEE-01 Windows runtime, round 2. Windows run 50295901249 at e3159d9fe finished in time (no hang) but 35 tests FAILED: 25 in the bee unit binary (22 hooks::activity, 2 hooks::write_guard, 1 hooks::session_init) and 10 in integration targets under crates/bee/tests that never ran on Windows before. The full log with every panic message is /mnt/data/Projects/goglbe/beehive/.bee/tmp/verify-results/win2.log; the names are in /mnt/data/Projects/goglbe/beehive/.bee/tmp/verify-results/win2-failed.txt. For each failure read its panic text in the log, find the Windows cause, and fix it: fix product code when the product is wrong on Windows; fix the test when only the test assumes unix. Gate a test with cfg(unix) only when the product path it drives is itself unix-only. Never weaken or remove an assertion. Prove on this machine: `cargo check --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml` exit 0 and the Linux tests of every module and test target you touched stay green. Windows clippy is out of scope. In docs/history/verify-results/reports/vr-21.md list each of the 35 with its panic line, cause and fix. Commit with trailer cell: vr-21.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo check --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --no-fail-fast --manifest-path packages/bee-rs/Cargo.toml -p bee",
    "must_haves": {
      "truths": [
        "each of the 35 failures has a cause and a fix in the report"
      ],
      "prohibitions": [
        "No assertion weakened or removed",
        "No cfg gate that hides a product path reachable on Windows",
        "No code comments",
        "No bee state edited by hand",
        "No change to the Windows workflow timeout"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "other PRD IDs than BEE-01",
        "changes to waggledance code"
      ],
      "why": "PRD BEE-01: Windows green three runs in a row. The second Windows run shows 35 failures with panic text."
    },
    "behavior_change": true
  },
  {
    "id": "vr-21t",
    "feature": "verify-results",
    "title": "Check vr-21 independently",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "vr-21"
    ],
    "decisions": [
      "D2",
      "3bdd516c-2fd6-4077-8cfc-fc95f4d70ce0"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-21t.md"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/reports/vr-21.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Independent tester for cell vr-21. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-21$'). Check: no assertion was weakened or removed; every new cfg gate matches a product path that is itself unix-only; each hang fix removes the cause and does not only add a timeout. Run the cell verify and `cargo clippy --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml -- -D warnings`. Write commands, exit codes, test counts and findings to docs/history/verify-results/reports/vr-21t.md and commit with trailer cell: vr-21t. A red result is a finding: record it and stop; do not fix product code.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo check --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml",
    "must_haves": {
      "truths": [
        "the report names each check with its command and result"
      ],
      "prohibitions": [
        "No product code changed",
        "No code comments",
        "No bee state edited by hand"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code"
      ],
      "why": "PRD BEE-01 independent check."
    },
    "behavior_change": false
  },
  {
    "id": "vr-22",
    "feature": "verify-results",
    "title": "Fix the last two Windows memory note mtime test failures",
    "lane": "high-risk",
    "role": "code",
    "deps": [
      "vr-21t"
    ],
    "decisions": [
      "D2",
      "3bdd516c-2fd6-4077-8cfc-fc95f4d70ce0"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/activity.rs",
      "docs/history/verify-results/reports/vr-22.md"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/reports/vr-21.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "BEE-01 Windows runtime, round 3. Windows run 50301249500 at 68feb6c3b: 6417 passed, 2 failed, every integration target green. The two failures are hooks::activity::tests::memory_note_t12_a_note_edited_then_touched_back_to_its_exact_old_mtime_is_named (assert at src/hooks/activity.rs:3689) and memory_note_t12_a_snapshotted_note_deleted_then_recreated_unhomed_with_old_times_is_named (assert at src/hooks/activity.rs:3704); the asserts print no message. Log: /mnt/data/Projects/goglbe/beehive/.bee/tmp/verify-results/win3.log. Find what the product uses to name a note whose mtime was set back (for example ctime or inode from std::os::unix::fs::MetadataExt) and what it uses on Windows. If Windows has a usable equivalent in stable std (for example a creation time, a file size, or a content hash already in the snapshot), make the product use it so the behavior holds on Windows. If the detection is unix-only by design in the product, gate only these two tests with the same cfg as that product path and say so. Never weaken or remove an assertion. Prove: Windows-target cargo check exit 0 and Linux hooks::activity tests green. Report cause and fix in docs/history/verify-results/reports/vr-22.md. Commit with trailer cell: vr-22.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo check --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- hooks::activity",
    "must_haves": {
      "truths": [
        "both failures have a cause and a fix in the report"
      ],
      "prohibitions": [
        "No assertion weakened or removed",
        "No cfg gate that hides a product path reachable on Windows",
        "No code comments",
        "No bee state edited by hand",
        "No change to the Windows workflow timeout"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "other PRD IDs than BEE-01",
        "changes to waggledance code"
      ],
      "why": "PRD BEE-01: Windows green three runs in a row. The third Windows run has 2 failures left."
    },
    "behavior_change": true
  },
  {
    "id": "vr-22t",
    "feature": "verify-results",
    "title": "Check vr-22 independently",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "vr-22"
    ],
    "decisions": [
      "D2",
      "3bdd516c-2fd6-4077-8cfc-fc95f4d70ce0"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-22t.md"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/reports/vr-22.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Independent tester for cell vr-22. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-22$'). Check: no assertion was weakened or removed; every new cfg gate matches a product path that is itself unix-only; each hang fix removes the cause and does not only add a timeout. Run the cell verify and `cargo clippy --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml -- -D warnings`. Write commands, exit codes, test counts and findings to docs/history/verify-results/reports/vr-22t.md and commit with trailer cell: vr-22t. A red result is a finding: record it and stop; do not fix product code.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo check --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml",
    "must_haves": {
      "truths": [
        "the report names each check with its command and result"
      ],
      "prohibitions": [
        "No product code changed",
        "No code comments",
        "No bee state edited by hand"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code"
      ],
      "why": "PRD BEE-01 independent check."
    },
    "behavior_change": false
  },
  {
    "id": "vr-23",
    "feature": "verify-results",
    "title": "Make clippy green on Linux after the Windows note stamp change",
    "lane": "high-risk",
    "role": "code",
    "deps": [
      "vr-22t"
    ],
    "decisions": [
      "D2",
      "3bdd516c-2fd6-4077-8cfc-fc95f4d70ce0"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/write_guard/memory_note.rs",
      "docs/history/verify-results/reports/vr-23.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-22.md",
      "docs/history/verify-results/reports/vr-22t.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "BEE-01. vr-22 (6480b8f8b) made `cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` red on Linux: note_stamp's `path` parameter is unused on unix at src/hooks/write_guard/memory_note.rs:96:15, and CI run 50303886050 failed. Fix it so the parameter is used or only exists where it is used, with no allow attribute that hides other lints and no behavior change on any platform. Prove Linux clippy -D warnings exit 0, the Windows-target cargo check exit 0, and Linux hooks tests green. Write the fix in docs/history/verify-results/reports/vr-23.md. Commit with trailer cell: vr-23.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo check --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- hooks::",
    "must_haves": {
      "truths": [
        "Linux clippy -D warnings exits 0"
      ],
      "prohibitions": [
        "No assertion weakened or removed",
        "No cfg gate that hides a product path reachable on Windows",
        "No code comments",
        "No bee state edited by hand",
        "No change to the Windows workflow timeout"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "other PRD IDs than BEE-01",
        "changes to waggledance code"
      ],
      "why": "PRD BEE-01: CI green on the exact SHA."
    },
    "behavior_change": true
  },
  {
    "id": "vr-23t",
    "feature": "verify-results",
    "title": "Check vr-23 independently",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "vr-23"
    ],
    "decisions": [
      "D2",
      "3bdd516c-2fd6-4077-8cfc-fc95f4d70ce0"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-23t.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-23.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Independent tester for cell vr-23. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-23$'). Check: no assertion was weakened or removed; every new cfg gate matches a product path that is itself unix-only; each hang fix removes the cause and does not only add a timeout. Run the cell verify and `cargo clippy --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml -- -D warnings`. Write commands, exit codes, test counts and findings to docs/history/verify-results/reports/vr-23t.md and commit with trailer cell: vr-23t. A red result is a finding: record it and stop; do not fix product code.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings",
    "must_haves": {
      "truths": [
        "the report names each check with its command and result"
      ],
      "prohibitions": [
        "No product code changed",
        "No code comments",
        "No bee state edited by hand"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code"
      ],
      "why": "PRD BEE-01 independent check."
    },
    "behavior_change": false
  },
  {
    "id": "vr-24",
    "feature": "verify-results",
    "title": "Stop the session role tests from changing PATH under parallel git tests",
    "lane": "high-risk",
    "role": "code",
    "deps": [
      "vr-23t"
    ],
    "decisions": [
      "D2",
      "3bdd516c-2fd6-4077-8cfc-fc95f4d70ce0"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/session_role.rs",
      "packages/bee-rs/crates/bee/src/hooks/write_guard/tests.rs",
      "docs/history/verify-results/reports/vr-24.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-20t.md",
      "docs/history/verify-results/reports/vr-21t.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "BEE-01 flake. The full suite at 96a27b199 went red locally: hooks::write_guard::tests::git_reset_hard_still_counts_an_idle_no_signal_session and git_merge_refuses_two_live_leaders_and_names_each_session panicked at src/hooks/write_guard/tests.rs:3114 with NotFound from run_git. Cause found by vr-20t and vr-21t: tests in src/hooks/session_role.rs (set_var PATH at lines 743, 774-775 and 920, added in 98d6ddf48) change PATH for the whole test process, so a parallel test that spawns git finds no git. Fix the cause: make those tests not change the process PATH (for example pass the search dirs or the waggledance binary path into the resolver through a test seam), or, if a process-wide change cannot be avoided, hold one shared env lock that every test that spawns a process by name also takes. Keep every assertion. Prove: run the bin test target 5 times in a row with no failure (`for i in 1 2 3 4 5; do cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- hooks:: || exit 1; done`), Linux clippy -D warnings exit 0, the Windows-target cargo check exit 0. Report in docs/history/verify-results/reports/vr-24.md. Commit with trailer cell: vr-24.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- hooks::",
    "must_haves": {
      "truths": [
        "no session role test changes the process PATH without the shared lock",
        "the hooks tests pass 5 runs in a row"
      ],
      "prohibitions": [
        "No assertion weakened or removed",
        "No cfg gate that hides a product path reachable on Windows",
        "No code comments",
        "No bee state edited by hand",
        "No change to the Windows workflow timeout"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "other PRD IDs than BEE-01",
        "changes to waggledance code"
      ],
      "why": "PRD BEE-01: CI and Windows green; a flake makes a red that is not a defect of the change."
    },
    "behavior_change": false
  },
  {
    "id": "vr-24t",
    "feature": "verify-results",
    "title": "Check vr-24 independently",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "vr-24"
    ],
    "decisions": [
      "D2",
      "3bdd516c-2fd6-4077-8cfc-fc95f4d70ce0"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-24t.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-24.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Independent tester for cell vr-24. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-24$'). Check: no assertion was weakened or removed; every new cfg gate matches a product path that is itself unix-only; each hang fix removes the cause and does not only add a timeout. Run the cell verify and `cargo clippy --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml -- -D warnings`. Write commands, exit codes, test counts and findings to docs/history/verify-results/reports/vr-24t.md and commit with trailer cell: vr-24t. A red result is a finding: record it and stop; do not fix product code.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- hooks::",
    "must_haves": {
      "truths": [
        "the report names each check with its command and result"
      ],
      "prohibitions": [
        "No product code changed",
        "No code comments",
        "No bee state edited by hand"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code"
      ],
      "why": "PRD BEE-01 independent check."
    },
    "behavior_change": false
  },
  {
    "id": "vr-25",
    "feature": "verify-results",
    "title": "Accept a verdict only on a human UAT decision found in the Bee store",
    "lane": "high-risk",
    "role": "code",
    "deps": [
      "vr-24t"
    ],
    "decisions": [
      "D5",
      "8f8a66f1-a09b-4d02-af49-349dcf238f46"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/verdict",
      "packages/bee-rs/crates/bee/tests/verdict_protocol.rs",
      "packages/bee-rs/crates/bee/tests/fixtures/verdict",
      "docs/knowledge/areas/workflow-state/verdict-protocol.md",
      "docs/history/verify-results/reports/vr-25.md"
    ],
    "read_first": [
      "docs/history/verify-results/protocol-r3.md",
      "docs/knowledge/areas/workflow-state/verdict-protocol.md",
      "packages/bee-rs/crates/bee/src/uat.rs"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "BEE-02 acceptance. src/verbs/verdict/decide.rs acceptance() (about line 159) gives Accepted when the payload says actor human, confirmation_ref is_some and the scope matches: the payload decides alone. Implement contract decision 8f8a66f1-a09b-4d02-af49-349dcf238f46 exactly: Accepted only when confirmation_ref has the shape bee-uat:<feature>#<audit_row_id>, the row with that id exists in the project's .bee/audit.jsonl, has kind gate, the same feature, the note 'gate uat set to true by user', and no bypass_level; and the uat gate of that feature's lane reads approved now (reuse the uat gate resolver in src/uat.rs, do not copy it). Read the store at the verdict's project root only; never read a path from the payload for this. Every other approved-by-human case gives PendingHuman with the reason human_decision_unverified (add it to the reason constants and to docs/knowledge/areas/workflow-state/verdict-protocol.md); a bee-uat ref whose row is missing also adds dangling_evidence. Declined by a human stays Declined. Do not change the 17 existing fixture results. Add fixtures and tests that run the built binary in a temporary project: N1 a file at the WD confirmation path with a correct sha256, scope and by=human written by the test (no gate row) with ref confirmation:<path>@<sha256> -> pending_human; N2 a gate row 'gate uat set to true by auto' with bypass_level -> pending_human; N3 a real user gate row for another feature -> pending_human; N4 bee-uat ref to a missing row id -> pending_human with dangling_evidence; N5 a gate row by user but the lane uat gate is false now -> pending_human; P1 the test runs the real `bee gate --name uat --approved true --lane <feature>` as user inside the temporary project, takes that audit row id, and gets accepted; D1 declined -> declined. Never touch this repo's own .bee store or gates. Report commands and results in docs/history/verify-results/reports/vr-25.md. Commit with trailer cell: vr-25.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_protocol && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- verdict::",
    "must_haves": {
      "truths": [
        "a self-made confirmation file with right path, hash, scope and by=human gives pending_human",
        "only a user uat gate row in the Bee store for the same feature with the lane uat gate approved gives accepted",
        "the 17 existing fixtures keep their results"
      ],
      "prohibitions": [
        "No new approval flow or permission system",
        "No write to this repo's real gates or audit store",
        "No assertion weakened or removed",
        "No code comments",
        "No bee state edited by hand"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "blocking mode"
      ],
      "why": "Owner critique 18/12: a hash proves content only; acceptance needs a trusted human decision source."
    },
    "behavior_change": true
  },
  {
    "id": "vr-25t",
    "feature": "verify-results",
    "title": "Check vr-25 independently with forged and trusted acceptance cases",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "vr-25"
    ],
    "decisions": [
      "D5",
      "8f8a66f1-a09b-4d02-af49-349dcf238f46"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-25t.md",
      "packages/bee-rs/crates/bee/tests/verdict_protocol.rs"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-25.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Independent tester for cell vr-25. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-25$'). In a throwaway onboarded sandbox (skill verify-app shows how), drive the real built binary: forge as a worker would a confirmation file with the right path, sha256, scope and by=human and no human decision, and confirm the verdict is never accepted; also try a forged audit.jsonl line appended by shell with note 'gate uat set to true by user' and record what Bee does (report it; a forged store line that is accepted is a finding). Run the positive control with a real `bee gate --name uat --approved true` in the sandbox, declined, wrong feature and a fake ref. Never touch this repo's own .bee store or gates. Run the cell verify. Add tests for any case not covered (reserve the test file first). Write commands, exit codes, outputs and findings to docs/history/verify-results/reports/vr-25t.md and commit with trailer cell: vr-25t. A red result is a finding: record it and stop; do not fix product code.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_protocol && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- verdict::",
    "must_haves": {
      "truths": [
        "the report gives each forged and trusted case with command and result"
      ],
      "prohibitions": [
        "No product code changed",
        "No write to this repo's real gates or audit store",
        "No code comments",
        "No bee state edited by hand"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code"
      ],
      "why": "PRD BEE-02 independent check of human acceptance."
    },
    "behavior_change": false
  },
  {
    "id": "vr-26",
    "feature": "verify-results",
    "title": "Accept a UAT verdict only on the approval row the live gate recorded and refuse worker UAT approval",
    "lane": "high-risk",
    "role": "code",
    "deps": [],
    "decisions": [
      "D5",
      "8f8a66f1-a09b-4d02-af49-349dcf238f46",
      "524a59df-8977-4ec0-8d38-523c89ed4c4c"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/verdict/uat_ref.rs",
      "packages/bee-rs/crates/bee/src/uat.rs",
      "packages/bee-rs/crates/bee/src/verbs/state_group/set_gate.rs",
      "packages/bee-rs/crates/bee/tests/verdict_acceptance_trust.rs",
      "docs/knowledge/areas/workflow-state/verdict-protocol.md",
      "docs/history/verify-results/reports/vr-26.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-25t.md",
      "docs/history/verify-results/reports/vr-25.md",
      "packages/bee-rs/crates/bee/src/verbs/verdict/uat_ref.rs"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "BEE-02 findings F3 and W1 of docs/history/verify-results/reports/vr-25t.md, decision 524a59df. (1) When `bee gate --name uat --approved true` approves a lane, record the id of the audit row it writes on the uat gate entry of that feature's workflow record (and lane projection if the resolver reads it); clear it when the gate goes false. (2) In src/verbs/verdict/uat_ref.rs trust: accept only when the ref's row id equals the approval row id recorded on the live uat gate, plus every check vr-25 already makes; a row with the right shape but another id reads pending_human with human_decision_unverified (closes F3). A gate approved before this change carries no recorded id: read pending_human, never accepted. (3) `bee gate --name uat` refuses when the session is a worker (BEE_HERDING_WORKER=1, or the same worker detection the other control-plane verbs use; find it, do not invent a new one) with a FIX line naming the human; closes W1. (4) F5 (hand-edited workflow record plus forged row) stays a named residual: write it in verdict-protocol.md with its control (write guard) and WD's stance; do not build a new trust system. Tests in a new tests/verdict_acceptance_trust.rs that drive the built binary in a temporary project: F3 forged row after a real approval -> pending_human; W1 worker-env gate call refused, exit non-zero, no row; P1 real gate approval row -> accepted; revoke -> pending_human; legacy approval without a recorded id -> pending_human. Keep the 17 fixture results and the vr-25 tests green. Report in docs/history/verify-results/reports/vr-26.md. Commit with trailer cell: vr-26.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_trust && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_protocol && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- verdict:: uat",
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "must_haves": {
      "truths": [
        "a forged row with the right shape after a real approval gives pending_human",
        "a worker session cannot approve the uat gate",
        "the real bee gate approval row gives accepted",
        "the 17 existing fixtures keep their results"
      ],
      "prohibitions": [
        "No new approval flow or permission system",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-02: acceptance must come from an authorised human decision, not a self-declared file or row."
    },
    "behavior_change": true
  },
  {
    "id": "vr-26t",
    "feature": "verify-results",
    "title": "Check vr-26 independently",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "vr-26"
    ],
    "decisions": [
      "D5",
      "524a59df-8977-4ec0-8d38-523c89ed4c4c"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-26t.md",
      "packages/bee-rs/crates/bee/tests/verdict_acceptance_trust.rs"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-26.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Independent tester for cell vr-26. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-26$') and its report. In a throwaway onboarded sandbox (skill verify-app shows how), drive the real built binary through every case of the vr-25t report table again (F1, F1b, F2, F3, F4, F4d, F5, W1, T1-T6, R1) and record the new result per case; F3 and W1 must now be refused or pending, F5 is the named residual. Also drive the PreToolUse write guard (`bee hook write-guard` with a Bash tool payload that appends to .bee/audit.jsonl and one that edits .bee/runtime/workflows/*/state.json, as a worker with BEE_HERDING_WORKER=1) and record whether it refuses. Never touch this repo's own .bee store or gates. Run the cell verify. Add tests for any case not covered, in the test files this cell lists. Write commands, exit codes, outputs and findings to docs/history/verify-results/reports/vr-26t.md and commit with trailer cell: vr-26t. A red result is a finding: record it and stop; do not fix product code.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_trust && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_protocol && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- verdict:: uat",
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "must_haves": {
      "truths": [
        "the report gives each case with command, exit code and result"
      ],
      "prohibitions": [
        "No product code changed",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-02 independent check of human acceptance after vr-26."
    },
    "behavior_change": false
  },
  {
    "id": "vr-27",
    "feature": "verify-results",
    "title": "Stop a request-named runs file from standing in for real CI in bee verdict",
    "lane": "high-risk",
    "role": "code",
    "deps": [],
    "decisions": [
      "D5",
      "8a7103f9-ca19-4a5d-9f18-4ee7aa81774d"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/verdict/evidence.rs",
      "packages/bee-rs/crates/bee/src/verbs/verdict/request.rs",
      "packages/bee-rs/crates/bee/src/verbs/verdict/mod.rs",
      "packages/bee-rs/crates/bee/src/verbs/verdict/fields.rs",
      "packages/bee-rs/crates/bee/tests/verdict_protocol.rs",
      "packages/bee-rs/crates/bee/tests/fixtures/verdict",
      "docs/knowledge/areas/verify-pipeline/ci-check-release-and-merge-gate.md",
      "docs/history/verify-results/reports/vr-27.md"
    ],
    "read_first": [
      "docs/history/verify-results/protocol-r3.md",
      "packages/bee-rs/crates/bee/src/verbs/verdict/evidence.rs"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "BEE-02/BEE-01, decision 8a7103f9. evidence.rs ci_run (about line 147) and ci_block (about line 186) read the CI runs from a file the request names (runs_file, in the evidence item or in the ci block); a request or agent can write that file and self-declare green CI on the right sha. Change: honour runs_file only when the caller passes an explicit CLI flag on `bee verdict check` (name it --ci-runs-fixture or similar; the payload cannot set it). With the flag, mark the CI criterion's executor/source as fixture in the output. Without the flag, ignore runs_file for trust: read real runs with ci_group::fetch_runs for the expected sha; when gh is not reachable the CI criterion reads missing with the existing ci_missing reason, never pass. Use existing reason codes only (WD asked for no new code); if one is truly needed, add it to fields.rs and the concept and say so in the report. Update the offline fixture tests and any bundle exporter to pass the flag so the 17 fixture results stay the same. Add regression tests: a request whose runs_file says success on the exact sha (in evidence and in the ci block) with no flag -> not verified (CI missing) both for a code criterion and the ci block; the same with the flag -> pass labelled fixture; red, cancelled, wrong sha and missing through the flag keep their outcomes; a request that has no required criterion and no required CI reads unverified (evidence_missing), never verified (WD mail of run-acb75dcec6d5d73e) — assert it, and fix it if it fails. Record the CI source rule in the ci check concept. Report in docs/history/verify-results/reports/vr-27.md. Commit with trailer cell: vr-27.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_protocol && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- verdict::",
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "must_haves": {
      "truths": [
        "a request-named runs file never makes CI pass without the caller's fixture flag",
        "the 17 existing fixtures keep their results",
        "a request with no required criterion and no required CI never reads verified"
      ],
      "prohibitions": [
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-02: an agent cannot self-declare CI success."
    },
    "behavior_change": true
  },
  {
    "id": "vr-27t",
    "feature": "verify-results",
    "title": "Check vr-27 independently",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "vr-27"
    ],
    "decisions": [
      "D5",
      "8a7103f9-ca19-4a5d-9f18-4ee7aa81774d"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-27t.md",
      "packages/bee-rs/crates/bee/tests/verdict_protocol.rs"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-27.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Independent tester for cell vr-27. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-27$') and its report. In a throwaway sandbox, drive the real built binary: a request plus a forged runs.json (success, exact sha) in evidence and in the ci block, with and without the fixture flag; red, cancelled, wrong sha, missing; a request with no required criterion and no required CI. Also run the WD fixture bundle exporter and confirm the 17 sample results did not change. Run the cell verify. Add tests for any case not covered, in the test files this cell lists. Write commands, exit codes, outputs and findings to docs/history/verify-results/reports/vr-27t.md and commit with trailer cell: vr-27t. A red result is a finding: record it and stop; do not fix product code.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_protocol && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- verdict::",
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "must_haves": {
      "truths": [
        "the report gives each case with command, exit code and result"
      ],
      "prohibitions": [
        "No product code changed",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-02 independent check that runs_file cannot fake real CI."
    },
    "behavior_change": false
  },
  {
    "id": "vr-28",
    "feature": "verify-results",
    "title": "Measure bench run time from the run start and keep reference patches out of the run worktree",
    "lane": "high-risk",
    "role": "code",
    "deps": [],
    "decisions": [
      "D14"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/bench_group.rs",
      "docs/knowledge/areas/workflow-state/bench.md",
      "docs/history/verify-results/reports/vr-28.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-12t.md",
      "packages/bee-rs/crates/bee/src/verbs/bench_group.rs"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "BEE-10 and BEE-04. (1) secs=0: in bench_group.rs the run loop takes `let started = host.now();` (about line 492) before host.start(), and the real host's start() resets its Instant (`self.started = Instant::now()`, about line 663), so `host.now() - started` is about zero or negative and rounds to 0 in most rows of .bee/bench/runs.jsonl. Make the elapsed time measured from the run start in every host and never negative; the run_secs cap must use the same clock. (2) Resume contamination: 8 of the resume runs in .bee/bench/runs.jsonl read contaminated because the transcript names .bee/bench/solutions or .bee/bench/regressions, which exist in the run worktree. Remove the forbidden paths of the task (and .bee/bench/runs.jsonl) from the run worktree before the agent starts, so a run cannot see a reference answer; keep the transcript check as the second line. Tests with the fake host: elapsed secs are positive for a run that takes time; the run_secs cap fires on the same clock; the forbidden paths do not exist in the run worktree after setup. Update the bench concept. Report in docs/history/verify-results/reports/vr-28.md. No real model run in this cell. Commit with trailer cell: vr-28.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- bench",
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "must_haves": {
      "truths": [
        "a bench row records the real elapsed seconds",
        "the run worktree holds no reference or regression patch"
      ],
      "prohibitions": [
        "No real model run",
        "No change to the owner caps",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-10 needs time measured; BEE-04 needs clean resume runs."
    },
    "behavior_change": true
  },
  {
    "id": "vr-28t",
    "feature": "verify-results",
    "title": "Check vr-28 independently",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "vr-28"
    ],
    "decisions": [
      "D14"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-28t.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-28.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Independent tester for cell vr-28. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-28$') and its report. Run the bench check-only mode for the eight tasks from a non-linked copy (vr-12t finding 1) and one dry plan for the routing and ablation variants; confirm the run worktree setup removes the forbidden paths, and that a fake-host run reports positive secs. No real model run. Run the cell verify. Add tests for any case not covered, in the test files this cell lists. Write commands, exit codes, outputs and findings to docs/history/verify-results/reports/vr-28t.md and commit with trailer cell: vr-28t. A red result is a finding: record it and stop; do not fix product code.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- bench",
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "must_haves": {
      "truths": [
        "the report gives each case with command, exit code and result"
      ],
      "prohibitions": [
        "No product code changed",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-04/BEE-10 independent check of the bench fixes."
    },
    "behavior_change": false
  },
  {
    "id": "vr-29",
    "feature": "verify-results",
    "title": "Find every preamble probe rule in layered mode",
    "lane": "high-risk",
    "role": "code",
    "deps": [],
    "decisions": [
      "D12"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/report_context.rs",
      "packages/bee-rs/crates/bee/src/hooks/session_start",
      "packages/bee-rs/crates/bee/tests/preamble_layers.rs",
      "packages/bee-rs/crates/bee/tests/fixtures/preamble_probes.json",
      "docs/knowledge/areas/hook-runtime",
      "docs/history/verify-results/reports/vr-29.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-10t.md",
      "packages/bee-rs/crates/bee/src/verbs/report_context.rs"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "BEE-07. vr-10t measured the layered preamble default at 19/20 probes found versus 20/20 for the full list: the probe for verb config.get (tests/fixtures/preamble_probes.json, about line 72) is found in neither the rendered layered text, `bee route`, the playbooks nor docs/knowledge. Investigate why the layered path loses it (the probe question, the route table, the pointer line or the knowledge index) and fix the cause in the product, not the probe: the layered default must find 20/20 while keeping the token cut. Do not edit the probe's expected verb or question to make it pass. Re-measure with `bee report context --preamble --json` in a temporary onboarded project and in this checkout, and record bytes, tokens and hits for full and layered. Add a test that the layered default finds every probe. If a file you need is outside this cell's list, stop and report it. Report in docs/history/verify-results/reports/vr-29.md. Commit with trailer cell: vr-29.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- report_context preamble && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test preamble_layers",
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "must_haves": {
      "truths": [
        "the layered default finds 20 of 20 probes",
        "the layered default stays smaller than the full preamble"
      ],
      "prohibitions": [
        "No probe weakened",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-07: layered loading must not lose a rule."
    },
    "behavior_change": true
  },
  {
    "id": "vr-29t",
    "feature": "verify-results",
    "title": "Check vr-29 independently",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "vr-29"
    ],
    "decisions": [
      "D12"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-29t.md",
      "packages/bee-rs/crates/bee/tests/preamble_layers.rs"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-29.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Independent tester for cell vr-29. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-29$') and its report. Re-measure `bee report context --preamble --json` with the built binary in a throwaway onboarded project and in this checkout; confirm 20/20 in layered mode, the byte and token numbers, and that the probe file is unchanged from 04f6e279a. Run the cell verify. Add tests for any case not covered, in the test files this cell lists. Write commands, exit codes, outputs and findings to docs/history/verify-results/reports/vr-29t.md and commit with trailer cell: vr-29t. A red result is a finding: record it and stop; do not fix product code.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- report_context preamble && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test preamble_layers",
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "must_haves": {
      "truths": [
        "the report gives each case with command, exit code and result"
      ],
      "prohibitions": [
        "No product code changed",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-07 independent check."
    },
    "behavior_change": false
  },
  {
    "id": "vr-30",
    "feature": "verify-results",
    "title": "Reconcile the 52 audited critical patterns with the 60 current ones and guard the unguarded",
    "lane": "high-risk",
    "role": "code",
    "deps": [],
    "decisions": [
      "D8"
    ],
    "files": [
      "docs/knowledge/patterns",
      "packages/bee-rs/crates/bee/tests/critical_signatures.rs",
      "docs/history/verify-results/reports/vr-6-review.md",
      "docs/history/verify-results/reports/vr-30.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-18t.md",
      "docs/history/verify-results/reports/vr-6t.md",
      "docs/history/verify-results/CONTEXT.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "BEE-03. The PRD audit counted 52 critical patterns without a signature; today 60 carry critical: true (10 signature, 27 test, 5 doctrine, 18 unguarded with a stated reason, per run-2643d33d9065d07e). (1) Build the reconciliation: list the 52 from the audit baseline (CONTEXT.md and the baseline commit 973ac3eff: `git show 973ac3eff:docs/knowledge/patterns/...`), map each to its current guard kind, and name the 8 added since. (2) For each of the 18 unguarded, add a real signature plus signature_sample, or a cargo test that fails on recurrence, wherever the failure prints text or has a cheap test; keep unguarded only with a specific reason (no template text) and list it as an exception. (3) Fix the stale vr-6-review.md totals and rows (vr-18t finding 2) so critical_signatures reads the true list. (4) Confirm the replay test that a red-CI release row counts exactly one recurrence of the release-on-red pattern still passes; name it with its command and result. Report the table and the exceptions in docs/history/verify-results/reports/vr-30.md. Commit with trailer cell: vr-30.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- report_errors errors",
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "must_haves": {
      "truths": [
        "each of the 52 audited patterns maps to a current guard or a named exception",
        "the red-CI release replay counts exactly one recurrence",
        "vr-6-review.md totals match the frontmatter"
      ],
      "prohibitions": [
        "No template reason text",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-03."
    },
    "behavior_change": false
  },
  {
    "id": "vr-30t",
    "feature": "verify-results",
    "title": "Check vr-30 independently",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "vr-30"
    ],
    "decisions": [
      "D8"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-30t.md",
      "packages/bee-rs/crates/bee/tests/critical_signatures.rs"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-30.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Independent tester for cell vr-30. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-30$') and its report. Recount the guard kinds from the pattern frontmatter yourself; draw a random sample of 6 newly guarded patterns and check each signature against a real text and each test against its failure; run the red-CI replay and confirm exactly one recurrence. Run the cell verify. Add tests for any case not covered, in the test files this cell lists. Write commands, exit codes, outputs and findings to docs/history/verify-results/reports/vr-30t.md and commit with trailer cell: vr-30t. A red result is a finding: record it and stop; do not fix product code.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- report_errors errors",
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "must_haves": {
      "truths": [
        "the report gives each case with command, exit code and result"
      ],
      "prohibitions": [
        "No product code changed",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-03 independent check."
    },
    "behavior_change": false
  },
  {
    "id": "vr-31",
    "feature": "verify-results",
    "title": "Run each bench task in a standalone clone the store cannot reach",
    "lane": "high-risk",
    "role": "code",
    "deps": [],
    "decisions": [
      "D14",
      "d48316d2-4419-40ea-9d8a-d3cf91ab234b"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/bench_group.rs",
      "docs/knowledge/areas/workflow-state/bench.md",
      "docs/history/verify-results/reports/vr-31.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-28t.md",
      "docs/history/verify-results/reports/vr-12t.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "BEE-04, finding 1 of docs/history/verify-results/reports/vr-28t.md. The 8 contaminated resume rows did not come from the run worktree: base 8faefb53a has no .bee/bench tree. The run worktree is a linked git worktree of the store, so a bee command inside it resolves to the store root and its .bee/bench/solutions and regressions, and the sibling store checkout is one path away. Make each bench run start in a standalone, non-linked clone of the task base placed outside the store checkout's parent folder (for example under the system temp dir), onboarded the same way the run needs, so `git rev-parse --git-common-dir` inside it is its own and no bee command can resolve to the store. Keep the scrub and the transcript check. Remove the clone after scoring unless --keep. Correct the false cause in bench.md (vr-28t finding 2). Tests with the fake host or a temp git repo: the run directory is not a linked worktree of the store; its common dir is its own; it holds no .bee/bench. No real model run. Report in docs/history/verify-results/reports/vr-31.md. Commit with trailer cell: vr-31.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- bench",
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "must_haves": {
      "truths": [
        "a bench run directory is a standalone clone whose git common dir is its own",
        "no bench run can resolve the store's .bee/bench through a bee command"
      ],
      "prohibitions": [
        "No real model run",
        "No change to the owner caps",
        "No code comments",
        "No bee state edited by hand",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-04: resume runs must run in a clean context."
    },
    "behavior_change": true
  },
  {
    "id": "vr-31t",
    "feature": "verify-results",
    "title": "Check vr-31 independently",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "vr-31"
    ],
    "decisions": [
      "D14",
      "d48316d2-4419-40ea-9d8a-d3cf91ab234b"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-31t.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-31.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Independent tester for cell vr-31. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-31$') and its report. Build the binary and run one bench dry plan and the check-only mode for the resume task; confirm the run directory is a standalone clone (git rev-parse --git-common-dir), that `bee status` inside it does not resolve to the store, and that it holds no .bee/bench. No real model run. Run the cell verify. Write commands, exit codes, outputs and findings to docs/history/verify-results/reports/vr-31t.md and commit with trailer cell: vr-31t. A red result is a finding: record it and stop; do not fix product code.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- bench",
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "must_haves": {
      "truths": [
        "the report gives each case with command, exit code and result"
      ],
      "prohibitions": [
        "No product code changed",
        "No real model run",
        "No change to the owner caps",
        "No code comments",
        "No bee state edited by hand",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-04 independent check."
    },
    "behavior_change": false
  },
  {
    "id": "vr-32",
    "feature": "verify-results",
    "title": "Refuse shell writes to the bee audit store and workflow records in the write guard",
    "lane": "high-risk",
    "role": "code",
    "deps": [],
    "decisions": [
      "D5",
      "524a59df-8977-4ec0-8d38-523c89ed4c4c",
      "8f8a66f1-a09b-4d02-af49-349dcf238f46"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/write_guard",
      "packages/bee-rs/crates/bee/tests/verdict_acceptance_trust.rs",
      "docs/knowledge/areas/workflow-state/verdict-protocol.md",
      "docs/history/verify-results/reports/vr-32.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-26t.md",
      "docs/history/verify-results/reports/vr-26.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "BEE-02, red finding of docs/history/verify-results/reports/vr-26t.md: the PreToolUse write guard lets a worker (BEE_HERDING_WORKER=1) and a leader session append to .bee/audit.jsonl and sed -i .bee/runtime/workflows/*/state.json, so a forged audit row plus a forged approval row id reads accepted (F5r). AGENTS.md says bee state changes only through the CLI. Make the write guard refuse any Bash, Write, Edit or MultiEdit target that writes .bee/audit.jsonl, .bee/runtime/workflows/** or the lane records .bee/lanes/*.json from outside the bee CLI (redirect, tee, sed -i, cp, mv, python or other interpreter writes the guard already parses), for every session role, with a FIX line naming the bee verb. Reading stays allowed. Do not break bee's own writes (the bee binary writes these files directly, not through a tool call). Tests: worker and leader Bash payloads for append, sed -i, tee, cp over, python -c open(...,'a') are refused; a read (cat, rg, jq without -i) is allowed; a bee CLI call is allowed. Update verdict-protocol.md: F5 is now closed for agent tool calls; name what is left (a process outside any agent hook). Report in docs/history/verify-results/reports/vr-32.md. Commit with trailer cell: vr-32.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- write_guard && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_trust",
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "must_haves": {
      "truths": [
        "a worker or leader tool call cannot write .bee/audit.jsonl or a workflow record",
        "bee's own CLI writes still work"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-02: the human decision source must not be writable by an agent."
    },
    "behavior_change": true
  },
  {
    "id": "vr-32t",
    "feature": "verify-results",
    "title": "Check vr-32 independently",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "vr-32"
    ],
    "decisions": [
      "D5",
      "8f8a66f1-a09b-4d02-af49-349dcf238f46"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-32t.md",
      "packages/bee-rs/crates/bee/tests/verdict_acceptance_trust.rs"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-32.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Independent tester for cell vr-32. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-32$') and its report. Drive `bee hook write-guard` with real tool payloads as a worker (BEE_HERDING_WORKER=1) and as a leader: append, sed -i, tee, cp, mv, python and node writes to .bee/audit.jsonl, .bee/runtime/workflows/*/state.json and .bee/lanes/*.json; then re-run case F5r of the vr-26t report end to end in a throwaway sandbox with the built binary and record the result. Never touch this repo's own .bee store. Run the cell verify. Add tests for any case not covered, in the test files this cell lists. Write commands, exit codes, outputs and findings to docs/history/verify-results/reports/vr-32t.md and commit with trailer cell: vr-32t. A red result is a finding: record it and stop; do not fix product code.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- write_guard && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_trust",
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "must_haves": {
      "truths": [
        "the report gives each case with command, exit code and result"
      ],
      "prohibitions": [
        "No product code changed",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-02 independent check of the write guard."
    },
    "behavior_change": false
  },
  {
    "id": "vr-33",
    "feature": "verify-results",
    "title": "Stop the CI runs file environment variable from standing in for real CI",
    "lane": "high-risk",
    "role": "code",
    "deps": [],
    "decisions": [
      "D5",
      "8a7103f9-ca19-4a5d-9f18-4ee7aa81774d",
      "8f8a66f1-a09b-4d02-af49-349dcf238f46"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/verdict/evidence.rs",
      "packages/bee-rs/crates/bee/src/verbs/verdict/mod.rs",
      "packages/bee-rs/crates/bee/src/verbs/ci_group.rs",
      "scripts/release.sh",
      "packages/bee-rs/crates/bee/tests/verdict_protocol.rs",
      "docs/knowledge/areas/verify-pipeline/ci-check-release-and-merge-gate.md",
      "docs/history/verify-results/reports/vr-33.md",
      "docs/knowledge/areas/hook-runtime/token-economy-of-injected-context.md",
      "docs/knowledge/areas/workflow-state/bench.md",
      "docs/knowledge/areas/workflow-state/verdict-protocol.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-27t.md",
      "docs/history/verify-results/reports/vr-27.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "BEE-02/BEE-01, finding of docs/history/verify-results/reports/vr-27t.md: BEE_CI_RUNS_FILE pointing at a forged success file, with no --ci-runs-fixture, makes a code criterion and the ci block verified with executor ci:github. Decision 8a7103f9 allows a runs file only behind the caller's explicit fixture flag. (1) In bee verdict, honour BEE_CI_RUNS_FILE only together with --ci-runs-fixture, and then label the executor fixture like the request runs_file; without the flag ignore it. (2) In bee ci check, when the runs come from BEE_CI_RUNS_FILE or --runs-file, print the source as fixture in text and JSON. (3) scripts/release.sh refuses to run when BEE_CI_RUNS_FILE is set, so a release tag can never rest on a file. Keep existing ci check and release tests green (they may set the env inside their own test process; adjust only how they read the source label). Tests: env forged success without flag -> not verified; env with flag -> pass labelled fixture; ci check JSON names the fixture source; a static or shell test that release.sh refuses with the env set. Report in docs/history/verify-results/reports/vr-33.md. Commit with trailer cell: vr-33. Also: vr-29t found that token-economy-of-injected-context.md names `tests/preamble_layers.rs`, not a tracked path, so knowledge_ratchet fails; vr-27 and vr-31 saw the dangling_code_path count rise to 351 against the 349 baseline. Run the knowledge_ratchet test, list every dangling_code_path finding added on this branch since 04f6e279a (compare with `git diff 04f6e279a -- docs/knowledge`), and fix each in the concept text by spelling the full tracked path. Do not raise the baseline. Put this in the same report and commit.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_protocol && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- verdict:: ci_group ci_check && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_ratchet",
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "must_haves": {
      "truths": [
        "no environment variable makes CI verified without the caller's fixture flag",
        "a release cannot run with a CI runs file set",
        "knowledge_ratchet is green with the baseline unchanged"
      ],
      "prohibitions": [
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-02 and BEE-01: an agent cannot self-declare CI success."
    },
    "behavior_change": true
  },
  {
    "id": "vr-33t",
    "feature": "verify-results",
    "title": "Check vr-33 independently",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "vr-33"
    ],
    "decisions": [
      "D5",
      "8f8a66f1-a09b-4d02-af49-349dcf238f46"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-33t.md",
      "packages/bee-rs/crates/bee/tests/verdict_protocol.rs"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-33.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Independent tester for cell vr-33. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-33$') and its report. In a throwaway sandbox drive the built binary: BEE_CI_RUNS_FILE forged success with and without --ci-runs-fixture for a code criterion and the ci block; bee ci check with the env; run scripts/release.sh with the env set and a fake version in a throwaway copy only to see the refusal (never in this repo, never push or tag). Run the cell verify. Add tests for any case not covered, in the test files this cell lists. Write commands, exit codes, outputs and findings to docs/history/verify-results/reports/vr-33t.md and commit with trailer cell: vr-33t. A red result is a finding: record it and stop; do not fix product code.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_protocol && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- verdict:: ci_group ci_check && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_ratchet",
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "must_haves": {
      "truths": [
        "the report gives each case with command, exit code and result"
      ],
      "prohibitions": [
        "No product code changed",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-02 independent check."
    },
    "behavior_change": false
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "code",
    "decisions": [
      "D5",
      "524a59df-8977-4ec0-8d38-523c89ed4c4c",
      "8f8a66f1-a09b-4d02-af49-349dcf238f46"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": true,
    "id": "vr-35",
    "title": "Apply the store write rule to herded workers and to perl in-place edits",
    "deps": [],
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/write_guard",
      "packages/bee-rs/crates/bee/src/hooks/mod.rs",
      "packages/bee-rs/crates/bee/tests/verdict_acceptance_trust.rs",
      "docs/history/verify-results/reports/vr-35.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-32t.md",
      "docs/history/verify-results/reports/vr-32.md"
    ],
    "action": "BEE-02, red findings of docs/history/verify-results/reports/vr-32t.md. (1) src/hooks/mod.rs (about lines 361-368) sends the write guard of a herded worker (BEE_HERDING_WORKER=1) to run_herded in write_guard/worker_tree.rs, which never calls check_write or direct_edit_verb, so the vr-32 store rule does not reach workers and F5r still reads accepted with a worker shell. Make the store rule (no tool-call writes to .bee/audit.jsonl, .bee/runtime/workflows/**, .bee/lanes/*.json) run on the herded path too, before any worker allowance, without changing what else run_herded allows. (2) perl -pi -e on those paths passes for leader and worker: refuse it, and also dd of=, truncate, install, rsync and ln onto those paths. (3) Remove the /// doc comment vr-32 added above interpreter_store_targets in the write_guard guards file (no-comments rule). Tests must go through the real hook dispatch (`bee hook write-guard` with BEE_HERDING_WORKER=1 and a Bash tool payload, as vr-32t did), not only the inner function: the 31 worker write cases of vr-32t refused, reads allowed. Report in docs/history/verify-results/reports/vr-35.md. Commit with trailer cell: vr-35.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- write_guard && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_trust",
    "must_haves": {
      "truths": [
        "a herded worker tool call cannot write .bee/audit.jsonl, a workflow record or a lane record",
        "the tests drive the real hook dispatch"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-02: the human decision source must not be writable by an agent."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "test",
    "decisions": [
      "D5",
      "8f8a66f1-a09b-4d02-af49-349dcf238f46"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": false,
    "must_haves": {
      "truths": [
        "the report gives each case with command, exit code and result"
      ],
      "prohibitions": [
        "No product code changed",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-02 independent check of the write guard."
    },
    "id": "vr-35t",
    "title": "Check vr-35 independently",
    "deps": [
      "vr-35"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-35t.md",
      "packages/bee-rs/crates/bee/tests/verdict_acceptance_trust.rs"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-35.md"
    ],
    "action": "Independent tester for cell vr-35. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-35$') and its report. Drive `bee hook write-guard` with real tool payloads as a worker (BEE_HERDING_WORKER=1) and as a leader: the 31 write cases of the vr-32t report plus perl -pi, dd of=, truncate, install, rsync and ln to .bee/audit.jsonl, .bee/runtime/workflows/*/state.json and .bee/lanes/*.json; then re-run case F5r of the vr-26t report end to end in a throwaway sandbox with the built binary and record the result. Never touch this repo's own .bee store. Run the cell verify. Add tests for any case not covered, in the test files this cell lists. Write commands, exit codes, outputs and findings to docs/history/verify-results/reports/vr-35t.md and commit with trailer cell: vr-35t. A red result is a finding: record it and stop; do not fix product code.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- write_guard && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_trust"
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "code",
    "decisions": [
      "D5",
      "524a59df-8977-4ec0-8d38-523c89ed4c4c",
      "8f8a66f1-a09b-4d02-af49-349dcf238f46"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": true,
    "id": "vr-36",
    "title": "Refuse directory copies and archive extracts into the bee store and file CI at the merge door",
    "deps": [],
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/write_guard",
      "packages/bee-rs/crates/bee/src/verbs/worktree/ci_door.rs",
      "packages/bee-rs/crates/bee/tests/verdict_acceptance_trust.rs",
      "docs/knowledge/areas/workflow-state/verdict-protocol.md",
      "docs/history/verify-results/reports/vr-36.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-35t.md",
      "docs/history/verify-results/reports/vr-33t.md"
    ],
    "action": "BEE-02/BEE-01, red findings of docs/history/verify-results/reports/vr-35t.md and vr-33t.md. (1) store_write_verb (write_guard guards.rs about lines 85-96) never matches a destination directory: `cp -r forge/runtime forge/audit.jsonl .bee/`, `tar -xf forge.tar -C .bee`, and `cd .bee/lanes && truncate -s0 x.json` pass and forge F5r to accepted. Refuse any tool-call command whose write destination is the .bee directory itself or a directory that contains the protected records (.bee, .bee/runtime, .bee/runtime/workflows, .bee/lanes), for cp, mv, rsync, install, ln, tar -x/-C, unzip -d, git checkout/restore into those paths, and resolve a preceding cd in the same command. Worker and leader alike. (2) Fix verdict_acceptance_trust.rs project() which writes phase \"executing\", not a recognized phase, so leader tests pass via the phase guard instead of the store rule: use a real phase so the store rule is what refuses. (3) worktree/ci_door.rs calls ci_group::check_sha and ignores report.fixture: in enforce and observe mode, a fixture-sourced CI report never counts as pass at the merge door; record it as fixture. Tests through the real hook dispatch and the merge door function. Update verdict-protocol.md: list exactly what the guard covers and the residual (a process outside any agent hook, or a shell form the parser cannot see; WD keeps Bee accepted as a claim). Report in docs/history/verify-results/reports/vr-36.md. Commit with trailer cell: vr-36.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- write_guard && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_trust && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- ci_door",
    "must_haves": {
      "truths": [
        "a directory copy or archive extract into the bee store is refused for worker and leader",
        "a fixture CI report never passes the merge door"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-02 and BEE-01."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "test",
    "decisions": [
      "D5",
      "8f8a66f1-a09b-4d02-af49-349dcf238f46"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": false,
    "must_haves": {
      "truths": [
        "the report gives each case with command, exit code and result"
      ],
      "prohibitions": [
        "No product code changed",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-02 independent check of the write guard."
    },
    "id": "vr-36t",
    "title": "Check vr-36 independently",
    "deps": [
      "vr-36"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-36t.md",
      "packages/bee-rs/crates/bee/tests/verdict_acceptance_trust.rs"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-36.md"
    ],
    "action": "Independent tester for cell vr-36. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-36$') and its report. Drive `bee hook write-guard` with real tool payloads as a worker (BEE_HERDING_WORKER=1) and as a leader in phase swarming: every case of the vr-35t report, the cp -r, tar -C, unzip -d, rsync, cd-then-write forms into .bee, .bee/runtime, .bee/lanes; then re-run F5r end to end in a throwaway sandbox with the built binary. Check the merge door with a fixture CI file. Never touch this repo's own .bee store. Run the cell verify. Add tests for any case not covered, in the test files this cell lists. Write commands, exit codes, outputs and findings to docs/history/verify-results/reports/vr-36t.md and commit with trailer cell: vr-36t. A red result is a finding: record it and stop; do not fix product code.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- write_guard && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_trust && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- ci_door"
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "code",
    "decisions": [
      "D5",
      "524a59df-8977-4ec0-8d38-523c89ed4c4c",
      "8f8a66f1-a09b-4d02-af49-349dcf238f46"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": true,
    "id": "vr-37",
    "title": "Normalize Windows verbatim store paths in the write guard and keep release script tests on unix",
    "deps": [],
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/write_guard",
      "packages/bee-rs/crates/bee/tests/verdict_acceptance_trust.rs",
      "packages/bee-rs/crates/bee/tests/verdict_protocol.rs",
      "docs/history/verify-results/reports/vr-37.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-36.md"
    ],
    "action": "BEE-01 Windows run https://github.com/thanhsmind/beehive/actions/runs/50378011838 on 9e95ae7c3 failed 5 tests. (1) verdict_acceptance_trust.rs:395 vr35_an_absolute_store_path_is_refused_for_a_herded_worker, :551 vr36_a_directory_copy..., :667 vr36t_more_directory...: the write guard exits 0 (allows) for `printf x >> \\\\?\\C:\\Users\\...\\Temp\\.tmpXXXX/.bee/audit.jsonl`, `cp -r ... \\\\?\\C:\\...\\.bee/` and `gtar -xf forge.tar -C \\\\?\\C:\\...\\.bee`. The store-path match does not normalize a Windows verbatim prefix (\\\\?\\), mixed slashes or drive-letter case, so the guard fails open on Windows. Fix the guard's path normalization so these are refused on Windows (product fix, not a test change); keep the tests as they are. Reproduce with `cargo check --tests --target x86_64-pc-windows-gnu` where possible and unit tests of the normalization with verbatim, UNC-less, mixed-slash and upper/lower drive inputs that run on every platform. (2) verdict_protocol.rs:598 c3d and :669 c3g run scripts/release.sh, which is a unix release script: gate those two tests with #[cfg(unix)] (do not delete them). Report in docs/history/verify-results/reports/vr-37.md. Commit with trailer cell: vr-37.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_trust && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_protocol && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- write_guard",
    "must_haves": {
      "truths": [
        "the write guard refuses Windows verbatim store paths",
        "release.sh tests run only on unix"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-01: Windows green on the final sha."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "test",
    "decisions": [
      "D5",
      "8f8a66f1-a09b-4d02-af49-349dcf238f46"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": false,
    "must_haves": {
      "truths": [
        "the report gives each case with command, exit code and result"
      ],
      "prohibitions": [
        "No product code changed",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-02 independent check of the write guard."
    },
    "id": "vr-37t",
    "title": "Check vr-37 independently",
    "deps": [
      "vr-37"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-37t.md",
      "packages/bee-rs/crates/bee/tests/verdict_acceptance_trust.rs"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-37.md"
    ],
    "action": "Independent tester for cell vr-37. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-37$') and its report. Run the normalization unit tests, `cargo check --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml` and `cargo clippy --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` if the target is installed, and drive `bee hook write-guard` on Linux with verbatim-style and mixed-slash store paths. Confirm the two release tests are cfg(unix), not deleted. Run the cell verify. Write commands, exit codes, outputs and findings to docs/history/verify-results/reports/vr-37t.md and commit with trailer cell: vr-37t. A red result is a finding: record it and stop; do not fix product code.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_trust && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_protocol && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- write_guard"
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "code",
    "decisions": [
      "D5",
      "524a59df-8977-4ec0-8d38-523c89ed4c4c",
      "8f8a66f1-a09b-4d02-af49-349dcf238f46"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": true,
    "id": "vr-38",
    "title": "Match Windows verbatim store paths for directory writes without changing the shell tokenizer",
    "deps": [],
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/write_guard",
      "packages/bee-rs/crates/bee/tests/verdict_acceptance_trust.rs",
      "packages/bee-rs/crates/bee/tests/verdict_protocol.rs",
      "docs/history/verify-results/reports/vr-38.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-37t.md",
      "docs/history/verify-results/reports/vr-37.md"
    ],
    "action": "BEE-01 Windows run https://github.com/thanhsmind/beehive/actions/runs/50382018269 on 640cb24df (vr-37). Two problems. (1) vr-37 changed tokenizer-level behavior on Windows (hook_local.rs and/or guards.rs): these bin tests now fail only on Windows: hooks::cli_shape::tests::an_unquoted_windows_path_is_eaten_by_the_tokenizer (cli_shape.rs:1153), hooks::worker_guard::tests::read_only_table (worker_guard.rs:738, nested_wrapper(6) no longer says 'nested too deep'), hooks::write_guard::tests::d9_separator_lookalikes_are_not_boundaries (tests.rs:5472), hooks::write_guard::tests::tokenizer_matches_mjs_semantics (tests.rs:5023). They passed on Windows at 9e95ae7c3 (run 50378011838). Restore the tokenizer to its 9e95ae7c3 behavior on every platform (`git diff 9e95ae7c3 640cb24df -- packages/bee-rs/crates/bee/src/hooks` shows the change). (2) Still failing on Windows: verdict_acceptance_trust.rs:551 `cp -r forge/runtime forge/audit.jsonl \\\\?\\C:\\...\\Temp\\.tmpX/.bee/` and :667 `gtar -xf forge.tar -C \\\\?\\C:\\...\\.bee` are allowed (exit 0). Normalize paths only where a token is compared against the store records and the store directories (the vr-36 destination-directory match and the vr-35 record match): strip a \\\\?\\ prefix, fold \\ to /, fold drive-letter case, resolve against the project root, on every platform, after tokenization. Add plain unit tests of that normalizer and of the destination-directory match with verbatim and mixed-slash inputs; they run on Linux too. Run `cargo check --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml` if the target is installed. Keep the vr-37 cfg(unix) gates on the release tests. Report in docs/history/verify-results/reports/vr-38.md. Commit with trailer cell: vr-38.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_trust && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_protocol && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- write_guard",
    "must_haves": {
      "truths": [
        "the shell tokenizer behaves as at 9e95ae7c3 on every platform",
        "verbatim and mixed-slash store paths are refused for record and directory writes"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-01: Windows green on the final sha."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "test",
    "decisions": [
      "D5",
      "8f8a66f1-a09b-4d02-af49-349dcf238f46"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": false,
    "must_haves": {
      "truths": [
        "the report gives each case with command, exit code and result"
      ],
      "prohibitions": [
        "No product code changed",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-02 independent check of the write guard."
    },
    "id": "vr-38t",
    "title": "Check vr-38 independently",
    "deps": [
      "vr-38"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-38t.md",
      "packages/bee-rs/crates/bee/tests/verdict_acceptance_trust.rs"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-38.md"
    ],
    "action": "Independent tester for cell vr-38. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-38$') and its report. Run the normalization unit tests, `cargo check --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml` and `cargo clippy --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` if the target is installed, and drive `bee hook write-guard` on Linux with verbatim-style and mixed-slash store paths. Confirm the two release tests are cfg(unix), not deleted. Run the cell verify. Write commands, exit codes, outputs and findings to docs/history/verify-results/reports/vr-38t.md and commit with trailer cell: vr-38t. A red result is a finding: record it and stop; do not fix product code. Also confirm with `git diff 9e95ae7c3 HEAD -- packages/bee-rs/crates/bee/src/hooks/write_guard/hook_local.rs` and the tokenizer files that the tokenizer matches 9e95ae7c3.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_trust && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_protocol && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- write_guard"
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "code",
    "decisions": [
      "D5",
      "f0d21120-b72b-41ab-822d-a0f78dd97bc4"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": true,
    "id": "vr-39",
    "title": "Accept a UAT verdict only on a human attestation signed by a key outside the project",
    "deps": [],
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/verdict",
      "packages/bee-rs/crates/bee/tests/verdict_acceptance_trust.rs",
      "packages/bee-rs/crates/bee/tests/verdict_protocol.rs",
      "packages/bee-rs/crates/bee/tests/verdict_authority.rs",
      "docs/knowledge/areas/workflow-state/verdict-protocol.md",
      "docs/history/verify-results/reports/vr-39.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-36t.md",
      "docs/history/verify-results/reports/vr-25.md",
      "docs/history/verify-results/reports/vr-28.md",
      "docs/knowledge/areas/workflow-state/verdict-protocol.md",
      "packages/bee-rs/crates/bee/src/verbs/verdict/uat_ref.rs",
      "packages/bee-rs/crates/bee/src/verbs/verdict/decide.rs"
    ],
    "action": "PRD BEE-02, decision f0d21120. vr-36t (P1) showed a worker can rewrite .bee/audit.jsonl and the workflow record, and `bee verdict check` then reads accepted: uat_ref.rs trusts only the local store. Move the trust to the decision layer. (1) Add a human authority source: an SSH-signed attestation verified with `ssh-keygen -Y verify -n bee-uat -f <allowed_signers> -I <identity> -s <sig>` (spawn ssh-keygen directly, no shell). The allowed_signers path comes from the env var BEE_UAT_ALLOWED_SIGNERS or the user-level file ~/.config/bee/uat_allowed_signers; never from the request payload and never from .bee/config.json. Refuse the source (Trust::Unverified, reason human_authority_unconfigured) when: the path is unset or missing, it resolves inside the project root or the store root, it is writable by the current user (unix: check owner and mode bits; non-unix: treat as unprotected), or ssh-keygen is missing or exits non-zero. (2) The attestation is a small JSON file named by approval.confirmation_ref `bee-uat-sig:<path>` with a `<path>.sig` beside it. Its signed bytes bind schema bee-uat-attestation/1, project, request_id, goal_id, task_id, revision (full 40-hex sha, compared case-insensitively to the request scope and expected_revision), decision approved|declined and signed_at. Any field mismatch with the request gives pending_human with reason human_unverified. (3) A `bee-uat:<feature>#<row>` ref, an audit row, a workflow record, or any approval file with by=human and a matching hash, alone, never gives accepted: keep reading them for the report but cap at pending_human. (4) Fixture evidence: when any criterion executor is fixture (ci runs fixture flag, request runs_file or BEE_CI_RUNS_FILE), set top-level evidence_mode to fixture and cap verification at unverified with reason fixture_evidence; otherwise evidence_mode is live. Add both reasons and the field to fields.rs and the knowledge concept. (5) Tests in a new tests/verdict_authority.rs, sandbox only (tempdir HOME and project, a test keypair made with ssh-keygen -t ed25519 -N ''; skip with a printed reason only if ssh-keygen is absent, and say so in the report): F5r replay (worker forges audit row, workflow record and a by=human file with right path, hash and scope) stays pending_human; trusted simulated source with a signed attestation for the exact scope gives accepted; declined; wrong scope; wrong task (swapped); wrong revision; short sha; fake ref; ref to a missing file; signature by a key not in allowed_signers; allowed_signers inside the project; allowed_signers writable by the user; env unset; fixture CI pass gives unverified with fixture_evidence. Update older tests that expected accepted from the store alone so they expect pending_human, and name each in the report (this is a behavior change, not a weakened assertion). Write the report to docs/history/verify-results/reports/vr-39.md with commands, exits and a table of cases. Commit with trailer cell: vr-39.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_trust && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_protocol && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- verdict",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "a store-only or self-written approval never reads accepted",
        "accepted needs a signature from a key in a protected allowed_signers file outside the project",
        "fixture evidence never reads verified"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No real UAT approval and no real human decision used",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-02 P1 from vr-36t: decision-layer trust."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "test",
    "decisions": [
      "D5",
      "f0d21120-b72b-41ab-822d-a0f78dd97bc4"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": false,
    "id": "vr-39t",
    "title": "Check vr-39 independently",
    "deps": [
      "vr-39"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-39t.md",
      "packages/bee-rs/crates/bee/tests/verdict_authority.rs"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-39.md"
    ],
    "action": "Independent tester for cell vr-39. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-39$') and report. In a throwaway sandbox (tempdir project made with the built bee, tempdir HOME; never this repo's store, never a real UAT), build cases yourself, not copied from the implementer: (a) F5r replay: as a worker, write a forged audit row, workflow record and an approval file with by=human, correct path, hash and scope; `bee verdict check` must not read accepted; (b) a positive control from a simulated trusted source (your own test key in a protected allowed_signers outside the project) reads accepted; (c) declined; (d) wrong scope, swapped task, wrong revision; (e) fake ref, dangling ref; (f) allowed_signers inside the project, writable by the user, or unset; (g) a worker that edits allowed_signers path through env in the request payload: the payload must have no effect; (h) a fixture CI pass (--ci-runs-fixture with a runs file, and BEE_CI_RUNS_FILE) never reads verified and shows evidence_mode fixture; (i) `bee worktree merge` CI door in enforce mode and scripts/release.sh refuse a fixture or runs file (read the code paths ci_door.rs and release.sh line with BEE_CI_RUNS_FILE and run the existing tests that cover them; do not run release.sh). Add any missing case as a test in tests/verdict_authority.rs. Run the cell verify. Write commands, exit codes and findings to docs/history/verify-results/reports/vr-39t.md and commit with trailer cell: vr-39t. A red result is a finding: record it and stop; do not fix product code.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_trust && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_protocol && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- verdict",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "the report gives each case with command, exit code and result"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No real UAT approval and no real human decision used",
        "No assertion weakened or removed",
        "No product code changed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-02 independent check of the decision-layer trust."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "code",
    "decisions": [
      "D5",
      "f0d21120-b72b-41ab-822d-a0f78dd97bc4"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": true,
    "id": "vr-40",
    "title": "Read bench run tokens from the job usage record and show unmeasured runs as not measured",
    "deps": [],
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/bench_group.rs",
      "docs/knowledge/areas/verify-pipeline",
      "docs/history/verify-results/reports/bench-r3.md",
      "docs/history/verify-results/reports/vr-40.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/bench-r2.md",
      "packages/bee-rs/crates/bee/src/verbs/bench_group.rs"
    ],
    "action": "PRD BEE-04 and BEE-10. bench-r2.md: the tokens column is 0 in all 162 rows of .bee/bench/runs.jsonl because meter() reads the run transcript, which carries no message usage. Each bench job record already holds measured usage: .bee/mailbox/<job-id>/job.json `usage` {input, output, cache_read, cache_write, total_tokens, source: claude-transcript}, where job-id is bench-<batch>-<task>-<variant>-<setup>-<k>. (1) Runner: after a run ends, take tokens from the job record usage when it is present and record tokens.source (the usage source string); keep meter() as a fallback with source transcript; when neither has data write tokens as null with source none, never 0. Caps keep working during the run. (2) `bee bench report`: for a row whose tokens are all 0 or null with no source, look up the job record usage read-only and show it with source job-record; a row with no record shows not measured and is left out of token means; print how many rows are measured. Never edit runs.jsonl by hand and never infer a number. Unit tests with a temp store: job record present, absent, partial; report means exclude unmeasured rows. (3) Using only the existing 162 rows and job records (no new bench runs in this cell), write docs/history/verify-results/reports/bench-r3.md: for BEE-04 (ablation, rounds 1 and 2) and BEE-10 (routing) per variant and setup: pass count, tokens (mean input/output/cache and total, with the measured row count), guard denies, and time. Time: rows with secs 0 from round 1 take time only from job records with both a start and an end timestamp, named with its source; otherwise not measured. List every remaining not-measured cell and whether a sandbox re-run is needed. Report in vr-40.md. Commit with trailer cell: vr-40.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- bench",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "no bench row reports 0 tokens when tokens were not measured",
        "bench-r3 numbers come only from recorded usage"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No real UAT approval and no real human decision used",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-04/10: token 0 in 162 runs is not measured."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "test",
    "decisions": [
      "D14"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": false,
    "id": "vr-40t",
    "title": "Check vr-40 independently",
    "deps": [
      "vr-40"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-40t.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-40.md",
      "docs/history/verify-results/reports/bench-r3.md"
    ],
    "action": "Independent tester for cell vr-40. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-40$'), vr-40.md and bench-r3.md. Pick at least 12 rows across both rounds and all variants, and check by hand each token number in bench-r3 against .bee/mailbox/<job-id>/job.json usage (read-only), and the pass and guard-deny counts against .bee/bench/runs.jsonl. Recompute the per-variant sums with a short script over all rows and compare. Confirm that no row with missing usage is shown as 0, and that time values name their source. Run `bee bench report` with the built binary read-only. Run the cell verify. Write commands, exit codes and findings to docs/history/verify-results/reports/vr-40t.md and commit with trailer cell: vr-40t. A red result is a finding: record it and stop; do not fix product code.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- bench",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "the report gives each case with command, exit code and result"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No real UAT approval and no real human decision used",
        "No assertion weakened or removed",
        "No product code changed",
        "No new bench run"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-04/10 independent check."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "code",
    "decisions": [
      "D5"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": true,
    "id": "vr-41",
    "title": "Give each audited critical pattern a signature and a regression test where the product can prove it",
    "deps": [],
    "files": [
      "docs/knowledge/patterns",
      "packages/bee-rs/crates/bee/tests/critical_signatures.rs",
      "docs/history/verify-results/reports/vr-41.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-30.md",
      "docs/history/verify-results/reports/vr-6-review.md",
      "packages/bee-rs/crates/bee/tests/critical_signatures.rs"
    ],
    "action": "PRD BEE-03. vr-30.md lists the 52 critical patterns the audit found with no signature, and 18 exceptions. The PRD asks for a signature AND a regression test for each of the 52. (1) For each of the 52 audited patterns, find (read-only) whether it has a signature in its frontmatter that some printed text in the product backs, and whether a named cargo test exercises its lesson. (2) Add the missing part where it is feasible: a signature that matches real printed text, and/or a regression test that passes today because the product already enforces the lesson. Never add a test that asserts behavior the product lacks, and never weaken a test. (3) Write docs/history/verify-results/reports/vr-41.md: a table of all 52 with columns pattern, signature (yes/no + text), regression test (yes/no + test name), status (both / signature only / test only / neither), and for each that is not both, the specific reason and the PRD ID whose work would close it (for example BEE-01, BEE-02, BEE-05, BEE-09) or `none`. State the count with both, separately from the exceptions; an exception never counts as done. Extend tests/critical_signatures.rs so the table cannot drift from the frontmatter and the tests it names exist. Also confirm the release-on-red replay records exactly one recurrence (existing test; name it). Commit with trailer cell: vr-41.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "every one of the 52 has a row with signature and test status",
        "no exception is counted as done"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No real UAT approval and no real human decision used",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-03: 52 critical patterns need signature and regression test."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "test",
    "decisions": [
      "D5"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": false,
    "id": "vr-41t",
    "title": "Check vr-41 independently",
    "deps": [
      "vr-41"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-41t.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-41.md"
    ],
    "action": "Independent tester for cell vr-41. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-41$') and vr-41.md. Sample at least 15 of the 52 rows (include every row marked both that was changed by vr-41): check each signature text is printed somewhere in packages/bee-rs (rg) and each named test exists and passes (run it). Check that no added test asserts behavior the product lacks and no test was weakened (git diff of tests). Recount the status column with a script. Run the release-on-red replay test vr-41 names. Run the cell verify. Write commands, exit codes and findings to docs/history/verify-results/reports/vr-41t.md and commit with trailer cell: vr-41t. A red result is a finding: record it and stop; do not fix product code.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "the report gives each case with command, exit code and result"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No real UAT approval and no real human decision used",
        "No assertion weakened or removed",
        "No product code changed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-03 independent check."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "test",
    "decisions": [
      "D5"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": false,
    "id": "vr-42",
    "title": "Record evidence for BEE-05, BEE-06, BEE-08 and BEE-09 by ID",
    "deps": [],
    "files": [
      "docs/history/verify-results/reports/vr-42.md"
    ],
    "read_first": [
      "docs/history/verify-results/CONTEXT.md",
      "docs/history/verify-results/plan.md"
    ],
    "action": "PRD BEE-05, BEE-06, BEE-08, BEE-09 (CONTEXT D9-D13). Produce per-ID evidence with fresh output, in a throwaway sandbox for anything that writes (build a temp project with the built bee; never this repo's store, registry, daemon or queue). BEE-05: a simulated red CI before the due date makes `bee upkeep due` name a verify request, and the output tells due apart from already run; hook crash, binary and repeated failure are inputs. BEE-06: knowledge frontmatter has source, scope, verified_at, confidence, expires_at; an expired pattern leaves the default digest and default search, shows with --include-expired, and `bee knowledge confirm` restores it. BEE-08: bench/eval carry a version and the categories known bug, feature, investigation, resume, fake proof, integration, retrieval, ablation; a seeded regression turns a run red (name the test or run). BEE-09: `bee report errors --by origin` groups by agent, framework, environment, requirement; a correct guard deny is not a crash; `bee backlog fix-at close` refuses before a passing replay. For each ID: the commands, exit codes, the relevant output lines, the cargo tests that cover it (run them, give counts), what is not proven, and the commits that built it (git log --grep). Write docs/history/verify-results/reports/vr-42.md and commit with trailer cell: vr-42. Change no product code; a red result is a finding.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- upkeep && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- knowledge",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "each of BEE-05, 06, 08, 09 has commands, exit codes and test counts"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No real UAT approval and no real human decision used",
        "No assertion weakened or removed",
        "No product code changed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD: evidence per ID for BEE-05/06/08/09."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "code",
    "decisions": [
      "D5",
      "6f66a551-d1b1-45bd-918c-4d7077adfd34"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": true,
    "id": "vr-43",
    "title": "Back each audited critical pattern signature with printed product text and allow a signature beside a behavioral test",
    "deps": [],
    "files": [
      "docs/knowledge/patterns",
      "packages/bee-rs/crates/bee/tests/critical_signatures.rs",
      "packages/bee-rs/crates/bee/src/verbs/knowledge",
      "docs/history/verify-results/reports/vr-43.md",
      "docs/history/verify-results/reports/vr-41.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-41.md",
      "docs/history/verify-results/reports/vr-41t.md"
    ],
    "action": "PRD BEE-03 follow-up of vr-41 and vr-41t. (1) vr-41t found the 20260829-a-guard-that-fails-open-on-data-it-merely-read signature `expected a native verdict, got Delegate` is only a test-helper panic, never printed by the product: replace it with text the product prints for that lesson, or remove it and mark the row test only. Add a check in tests/critical_signatures.rs that every signature of the 52 matches text in non-test product source (packages/bee-rs/crates/*/src excluding test modules and tests.rs files, or scripts/), so a test-only text can never count. (2) The schema keeps behavioral and signature kinds exclusive, which blocks 23 test-only rows. Allow a pattern to carry a signature and signature_sample beside its behavioral test (keep each kind's own checks; update the contract text in the knowledge concept that owns critical signatures). Then for each of the 23 test-only rows and the 5 doctrine rows, add a signature only when the product prints a stable line on a recurrence of the lesson and the named test exercises that path; otherwise keep the specific reason. (3) Update vr-41.md table and counts; write vr-43.md with what changed per row and the new counts; an exception is never counted as done. Commit with trailer cell: vr-43.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- knowledge",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "every signature of the 52 matches non-test product text",
        "no exception is counted as done"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No real UAT approval and no real human decision used",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-03: 52 critical patterns need signature and regression test."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "test",
    "decisions": [
      "D5",
      "6f66a551-d1b1-45bd-918c-4d7077adfd34"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": false,
    "id": "vr-43t",
    "title": "Check vr-43 independently",
    "deps": [
      "vr-43"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-43t.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-43.md"
    ],
    "action": "Independent tester for cell vr-43. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-43$'), vr-43.md and vr-41.md. For every row marked both, check with rg that the signature text is printed by non-test product code and that the named test exists and passes. Recount statuses with a script. Check no test was weakened (git diff). Run the cell verify. Write commands, exit codes and findings to docs/history/verify-results/reports/vr-43t.md and commit with trailer cell: vr-43t. A red result is a finding: record it and stop; do not fix product code.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- knowledge",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "the report gives each case with command, exit code and result"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No real UAT approval and no real human decision used",
        "No assertion weakened or removed",
        "No product code changed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-03 independent check."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "code",
    "decisions": [
      "D14",
      "d48316d2-4419-40ea-9d8a-d3cf91ab234b"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": true,
    "id": "vr-44",
    "title": "Show bench report time as not measured for runs with no recorded time and name its source",
    "deps": [],
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/bench_group.rs",
      "docs/history/verify-results/reports/vr-44.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-40t.md",
      "docs/history/verify-results/reports/bench-r3.md"
    ],
    "action": "PRD BEE-04/10 follow-up of vr-40t. `bee bench report` puts round 1 rows with secs 0 (time not recorded before the vr-28 fix) into the mean and min of the secs column, and names no time source. Change it: a row with secs 0 or missing takes its time from the job directory (job.json created_at to activity.json SessionEnd at) when both exist, with source job-record; otherwise not measured and left out of the mean; print the measured count and source per cell. Unit tests with a temp store for each case. Run the built binary's `bench report` read-only against the store and paste the relevant lines into docs/history/verify-results/reports/vr-44.md; compare them to bench-r3.md. Commit with trailer cell: vr-44.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- bench",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "bench report never counts an unrecorded time as 0 seconds"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No real UAT approval and no real human decision used",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-04/10: token 0 in 162 runs is not measured."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "test",
    "decisions": [
      "D14",
      "d48316d2-4419-40ea-9d8a-d3cf91ab234b"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": false,
    "id": "vr-44t",
    "title": "Check vr-44 independently",
    "deps": [
      "vr-44"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-44t.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-44.md",
      "docs/history/verify-results/reports/bench-r3.md"
    ],
    "action": "Independent tester for cell vr-44. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-44$') and vr-44.md. Run the built `bee bench report` read-only on the store; for at least 6 round 1 rows check the time by hand from .bee/mailbox/<job-id>/job.json and activity.json; confirm no unrecorded time is averaged as 0 and the source is named. Run the cell verify. Write commands, exit codes and findings to docs/history/verify-results/reports/vr-44t.md and commit with trailer cell: vr-44t. A red result is a finding: record it and stop; do not fix product code.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- bench",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "the report gives each case with command, exit code and result"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No real UAT approval and no real human decision used",
        "No assertion weakened or removed",
        "No product code changed",
        "No new bench run"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-04/10 independent check."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "code",
    "decisions": [
      "D5",
      "158b5464-14f5-46e7-b0bb-161e7542aa16"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": true,
    "id": "vr-45",
    "title": "Refuse a UAT authority file whose directory chain the running user can write",
    "deps": [
      "vr-39t"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/verdict",
      "packages/bee-rs/crates/bee/tests/verdict_authority.rs",
      "docs/knowledge/areas/workflow-state/verdict-protocol.md",
      "docs/history/verify-results/reports/vr-45.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-39.md",
      "docs/history/verify-results/reports/vr-39t.md"
    ],
    "action": "PRD BEE-02 follow-up of vr-39 and vr-39t. vr-39 checks only that allowed_signers itself is not writable by the running user; a writable parent directory lets a worker rename or replace the file. Resolve symlinks, then refuse the source (pending_human, human_authority_unconfigured) when the file or any ancestor directory up to the filesystem root is writable by the running user or owned by the running user with write bits, except a root-owned sticky directory. Fix every red finding of vr-39t that sits in vr-39 code; name each one. Add sandbox tests for a writable parent, a symlink to a protected file inside a writable directory, and a symlink from a protected path into a writable file. Write docs/history/verify-results/reports/vr-45.md and commit with trailer cell: vr-45.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_trust && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_protocol && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- verdict",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "a writable directory on the authority file path never yields accepted"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No real UAT approval and no real human decision used",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-02 P1 from vr-36t: decision-layer trust."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "test",
    "decisions": [
      "D5",
      "158b5464-14f5-46e7-b0bb-161e7542aa16"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": false,
    "id": "vr-45t",
    "title": "Check vr-45 independently",
    "deps": [
      "vr-45"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-45t.md",
      "packages/bee-rs/crates/bee/tests/verdict_authority.rs"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-45.md",
      "docs/history/verify-results/reports/vr-39t.md"
    ],
    "action": "Independent tester for cell vr-45. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-45$') and report. In a throwaway sandbox (tempdir project and HOME, own test key, never a real UAT), build your own cases: writable parent directory, symlinked file and directory, replaced file after signing, a positive control from a protected path, the F5r forged store, a payload that names another allowed_signers path, and fixture evidence. Confirm that each vr-39t finding is fixed or named. Run the cell verify. Write commands, exit codes and findings to docs/history/verify-results/reports/vr-45t.md and commit with trailer cell: vr-45t. A red result is a finding: record it and stop; do not fix product code.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_trust && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_protocol && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- verdict",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "the report gives each case with command, exit code and result"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No real UAT approval and no real human decision used",
        "No assertion weakened or removed",
        "No product code changed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-02 independent check of the decision-layer trust."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "code",
    "decisions": [
      "D5",
      "3ca78af4-b64c-47c8-a418-4c0f70b46003",
      "6f66a551-d1b1-45bd-918c-4d7077adfd34"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": true,
    "id": "vr-46",
    "title": "Hold the knowledge ratchet at the clean-clone count and keep test support out of signature product text",
    "deps": [],
    "files": [
      "packages/bee-rs/crates/bee/tests/fixtures/knowledge_ratchet.json",
      "packages/bee-rs/crates/bee/tests/critical_signatures.rs",
      "docs/history/verify-results/reports/vr-46.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-43t.md"
    ],
    "action": "PRD BEE-01 and BEE-03, from vr-43t. (1) The full suite is red: knowledge_ratchet reports dangling_code_path 348 against the baseline 349 in packages/bee-rs/crates/bee/tests/fixtures/knowledge_ratchet.json. Measure the count at the committed HEAD in a fresh clone of this branch (git clone of the worktree into a temp dir, no untracked files) and in this worktree; if they agree, set the baseline to that value; if they differ, find and fix the cause of the clean-clone vs local drift and name it. Never raise a baseline. (2) product_text() in tests/critical_signatures.rs treats src/test_support.rs as product text: exclude every cfg(test) support file; confirm none of the 8 both rows depends on it, else downgrade that row in vr-41.md and vr-43.md. (3) If cheap, add a test that the 20260818 signature text is printed by the product path. Report in docs/history/verify-results/reports/vr-46.md and commit with trailer cell: vr-46.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_ratchet && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "knowledge_ratchet passes at the clean-clone count",
        "no signature counts on test support text"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No real UAT approval and no real human decision used",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-03: 52 critical patterns need signature and regression test."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "test",
    "decisions": [
      "D5",
      "3ca78af4-b64c-47c8-a418-4c0f70b46003",
      "6f66a551-d1b1-45bd-918c-4d7077adfd34"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": false,
    "id": "vr-46t",
    "title": "Check vr-46 independently",
    "deps": [
      "vr-46"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-46t.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-46.md"
    ],
    "action": "Independent tester for cell vr-46. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-46$') and report. Clone the branch HEAD into a temp dir and run the knowledge_ratchet test there and in the worktree; compare counts. Check the baseline only went down. Check product_text excludes test support files and recount both rows. Run the cell verify. Write commands, exit codes and findings to docs/history/verify-results/reports/vr-46t.md and commit with trailer cell: vr-46t. A red result is a finding: record it and stop; do not fix product code.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_ratchet && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "the report gives each case with command, exit code and result"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No real UAT approval and no real human decision used",
        "No assertion weakened or removed",
        "No product code changed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-03 independent check."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "code",
    "decisions": [
      "D5",
      "158b5464-14f5-46e7-b0bb-161e7542aa16"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": true,
    "id": "vr-47",
    "title": "Decide a duplicate verdict event again instead of replaying the stored row",
    "deps": [],
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/verdict",
      "packages/bee-rs/crates/bee/tests/verdict_authority.rs",
      "packages/bee-rs/crates/bee/tests/verdict_protocol.rs",
      "packages/bee-rs/crates/bee/tests/fixtures/verdict",
      "docs/knowledge/areas/workflow-state/verdict-protocol.md",
      "docs/history/verify-results/reports/vr-47.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-45t.md"
    ],
    "action": "PRD BEE-02 P1 from vr-45t F1. verdict/mod.rs:295 store::find_duplicate returns any stored .bee/verdicts.jsonl row for (request_id, event_id) before deciding, so a worker-written row replays acceptance accepted by human with duplicate true. Change the duplicate path: always decide the request again from its evidence and the authority source; set duplicate true when a stored row exists for the same pair; never copy acceptance, verification or reasons from the stored row. When the fresh decision differs from the stored row, report the fresh one and add reason stored_verdict_mismatch (add it to fields.rs and the knowledge concept). Keep the protocol duplicate-event fixture passing (update its expected file only if the fresh decision differs, and name it in the report so WD can re-run it). Un-ignore vr45t_a_forged_verdict_row_in_the_store_is_not_replayed_as_accepted so it passes. Add tests: a forged accepted row, a forged verified row, and an honest duplicate that matches. Write docs/history/verify-results/reports/vr-47.md and commit with trailer cell: vr-47.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_trust && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_protocol && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- verdict",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "a stored verdict row never supplies acceptance or verification"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No real UAT approval and no real human decision used",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-02 P1 from vr-36t: decision-layer trust."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "test",
    "decisions": [
      "D5",
      "158b5464-14f5-46e7-b0bb-161e7542aa16"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": false,
    "id": "vr-47t",
    "title": "Check vr-47 independently",
    "deps": [
      "vr-47"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-47t.md",
      "packages/bee-rs/crates/bee/tests/verdict_authority.rs"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-47.md",
      "docs/history/verify-results/reports/vr-45t.md"
    ],
    "action": "Independent tester for cell vr-47. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-47$') and report. In a throwaway sandbox (tempdir project and HOME, never a real UAT), as a worker forge .bee/verdicts.jsonl rows (accepted, verified, rejected flipped to verified) for the same request_id and event_id and run bee verdict check; also edit the lock file and the store rows together. Confirm no forged value reaches the output, the duplicate flag still works for an honest repeat, and the protocol fixtures still pass. Run the cell verify. Write commands, exit codes and findings to docs/history/verify-results/reports/vr-47t.md and commit with trailer cell: vr-47t. A red result is a finding: record it and stop; do not fix product code.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_trust && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_protocol && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- verdict",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "the report gives each case with command, exit code and result"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No real UAT approval and no real human decision used",
        "No assertion weakened or removed",
        "No product code changed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-02 independent check of the decision-layer trust."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "code",
    "decisions": [
      "D5",
      "158b5464-14f5-46e7-b0bb-161e7542aa16"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": true,
    "id": "vr-48",
    "title": "Refuse to lift a verdict when the criteria lock drops a criterion the request requires",
    "deps": [],
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/verdict",
      "packages/bee-rs/crates/bee/tests/verdict_authority.rs",
      "packages/bee-rs/crates/bee/tests/verdict_protocol.rs",
      "packages/bee-rs/crates/bee/tests/fixtures/verdict",
      "docs/knowledge/areas/workflow-state/verdict-protocol.md",
      "docs/history/verify-results/reports/vr-48.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-47t.md",
      "docs/history/verify-results/reports/vr-47.md"
    ],
    "action": "PRD BEE-02 P1 from vr-47t F1. decide_request (verdict/mod.rs:191-196) lets the latest row in .bee/verdict-criteria.jsonl decide which criteria count, and gate_reasons (verdict/store.rs:129) accepts a lock that holds fewer criteria than the request. A worker that edits or appends a lock row can drop a failing required criterion and get verification verified (vr-47t cases Nb, Nc, Pb). Change the decision so a lock can never drop a criterion: every criterion the request marks required counts, and every criterion the lock marks required counts. When the request has a required criterion that the lock does not hold, or the lock sets it optional, the verification is at most unverified with a new reason criteria_lock_mismatch (add it to fields.rs and to the knowledge concept, in the bullet on locked criteria). A lock row never lifts a verdict; it can only add required criteria. Keep a request with no lock row deciding on its own criteria as now. Remove the #[ignore] on vr47t_a_forged_lock_that_drops_a_failing_criterion_does_not_lift_the_verdict so it passes. Add tests: an appended lock row with a higher revision that drops a criterion, a lock that sets a required criterion optional, and an honest lock that matches the request (stays verified). Keep every protocol fixture passing; if a fixture's expected file must change, name it in the report so WD can re-run it. Also fix clippy::type_complexity at tests/verdict_authority.rs:309 (a type alias) so `cargo clippy --release -p bee --tests -- -D warnings` on that target is clean. Prefix every cargo command with TMPDIR=/var/tmp TMP=/var/tmp TEMP=/var/tmp (the /tmp tmpfs has a user quota). Write docs/history/verify-results/reports/vr-48.md and commit with trailer cell: vr-48.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_authority && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_trust && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_protocol && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- verdict",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "a criteria lock row never removes a criterion the request requires and never lifts a verdict"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No real UAT approval and no real human decision used",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-02 P1 from vr-47t F1: decision-layer trust."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "test",
    "decisions": [
      "D5",
      "158b5464-14f5-46e7-b0bb-161e7542aa16"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": false,
    "id": "vr-48t",
    "title": "Check vr-48 independently",
    "deps": [
      "vr-48"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-48t.md",
      "packages/bee-rs/crates/bee/tests/verdict_authority.rs"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-48.md",
      "docs/history/verify-results/reports/vr-47t.md"
    ],
    "action": "Independent tester for cell vr-48. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-48$') and report. In a throwaway sandbox under /var/tmp (tempdir project and HOME, never a real UAT, never this repo's store), as a worker forge .bee/verdict-criteria.jsonl: edit the lock row to drop a failing required criterion, append a higher-revision row that drops it, set a required criterion optional in the lock, delete the lock row, and combine a forged lock with a forged .bee/verdicts.jsonl row; also run an honest lock that matches the request. A forged lock must never give verified; an honest lock must stay verified. Run the cell verify of vr-48 and `cargo clippy --release -p bee --test verdict_authority -- -D warnings`. Prefix every cargo command with TMPDIR=/var/tmp TMP=/var/tmp TEMP=/var/tmp. Add tests for any case the implementer did not cover in tests/verdict_authority.rs. Do not fix product code: a red is a finding, recorded as an ignored regression with the finding id. Write commands, exit codes and counts to docs/history/verify-results/reports/vr-48t.md and commit with trailer cell: vr-48t.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_authority && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_trust && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_protocol && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- verdict",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "the report gives each case with command, exit code and result"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No real UAT approval and no real human decision used",
        "No assertion weakened or removed",
        "No product code changed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-02 independent check of the decision-layer trust."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "code",
    "decisions": [
      "D5",
      "158b5464-14f5-46e7-b0bb-161e7542aa16"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": true,
    "id": "vr-49",
    "title": "Run the UAT signature verifier from a protected absolute path, never a PATH search",
    "deps": [],
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/verdict",
      "packages/bee-rs/crates/bee/tests/verdict_authority.rs",
      "docs/knowledge/areas/workflow-state/verdict-protocol.md",
      "docs/history/verify-results/reports/vr-49.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-39.md",
      "docs/history/verify-results/reports/vr-45.md"
    ],
    "action": "PRD BEE-02, independent review finding F1 (major) on 6c077bbb5. verdict/authority.rs:71 spawns Command::new(\"ssh-keygen\") by bare name, so the binary comes from the inherited PATH, and authority.rs:85 trusts exit 0 alone. A same-user worker that puts a fake ssh-keygen (exit 0) in a user-writable directory early on PATH (for example ~/.cargo/bin) makes any attestation read accepted. Fix: resolve the verifier only from a fixed list of absolute candidates (for example /usr/bin/ssh-keygen, /bin/ssh-keygen, /usr/local/bin/ssh-keygen), never a PATH search, and accept a candidate only when the file and every directory above it pass the same chain_protected check the allowed_signers file uses (foreign-owned, not writable by the running user). When no candidate passes, the result is human_authority_unconfigured (fail closed). Name executable integrity in the boundary paragraph of verdict-protocol.md (the verifier binary and the bee binary itself are outside what BEE-02 can prove when a worker can replace them). Add tests: a fake ssh-keygen first on PATH that exits 0 does not give accepted; a user-owned candidate is refused; the real root-owned verifier still verifies a good signature (skip-with-message only where ssh-keygen is absent, as the existing tests do). Write docs/history/verify-results/reports/vr-49.md and commit with trailer cell: vr-49. Prefix every cargo command with TMPDIR=/var/tmp TMP=/var/tmp TEMP=/var/tmp (the /tmp tmpfs has a user quota).",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_authority && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_trust && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- verdict",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "the UAT verifier binary is never found by a PATH search"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No real UAT approval and no real human decision used",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-02: review F1 on 6c077bbb5."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "test",
    "decisions": [
      "D5",
      "158b5464-14f5-46e7-b0bb-161e7542aa16"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": false,
    "id": "vr-49t",
    "title": "Check vr-49 independently",
    "deps": [
      "vr-49"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-49t.md",
      "packages/bee-rs/crates/bee/tests/verdict_authority.rs"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-49.md"
    ],
    "action": "Independent tester for cell vr-49. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-49$') and report. In a throwaway sandbox under /var/tmp (tempdir project and HOME, never a real UAT, never this repo's store), as a same-user worker: put a fake ssh-keygen that exits 0 first on PATH, in ~/.cargo/bin of the sandbox HOME, and as a symlink; set BEE_UAT_ALLOWED_SIGNERS to a root-owned file; try a user-owned copy of ssh-keygen at each candidate-like path you can write. None may give accepted. A real signature by a listed key must still verify where /usr/bin/ssh-keygen exists. Run the vr-49 cell verify. Add tests for any case not covered. Do not fix product code: a red is a finding, recorded as an ignored regression with the finding id. Write commands, exit codes and counts to docs/history/verify-results/reports/vr-49t.md and commit with trailer cell: vr-49t. Prefix every cargo command with TMPDIR=/var/tmp TMP=/var/tmp TEMP=/var/tmp (the /tmp tmpfs has a user quota).",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_authority && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_trust && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- verdict",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "the report gives each case with command, exit code and result"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No real UAT approval and no real human decision used",
        "No assertion weakened or removed",
        "No product code changed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-02 independent check of the decision-layer trust."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "code",
    "decisions": [
      "D5",
      "158b5464-14f5-46e7-b0bb-161e7542aa16"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": false,
    "id": "vr-50",
    "title": "Skip every cfg test module form when scanning product text for signatures",
    "deps": [],
    "files": [
      "packages/bee-rs/crates/bee/tests/critical_signatures.rs",
      "docs/history/verify-results/reports/vr-50.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-43.md"
    ],
    "action": "PRD BEE-03, independent review finding F2 (minor) on 6c077bbb5. tests/critical_signatures.rs:113-115 without_test_module cuts only at the literal \"#[cfg(test)]\\nmod \" forms, so inline modules under #[cfg(all(test, unix))] or other cfg forms that include test (src/verbs/report.rs:742, src/verbs/design_group.rs:342, src/verbs/verdict/authority.rs:152) count as product text, and a signature that matches only test text would pass every_signature_matches_text_in_non_test_product_source. Fix: detect any #[cfg(...)] attribute whose predicate contains the word test (all, any, not excluded: cfg(not(test)) is product code) followed by optional attributes and an inline mod block, and cut it. Add cases to the_product_text_scan_skips_test_modules_and_test_files for cfg(all(test, unix)), cfg(any(test, feature)) and a cfg(not(test)) block that must stay. Confirm every current signature still matches product text and report the count criticals() parses. Write docs/history/verify-results/reports/vr-50.md and commit with trailer cell: vr-50. Prefix every cargo command with TMPDIR=/var/tmp TMP=/var/tmp TEMP=/var/tmp (the /tmp tmpfs has a user quota).",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "a signature never passes on text that only a test module holds"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No real UAT approval and no real human decision used",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-03: review F2 on 6c077bbb5."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "test",
    "decisions": [
      "D5",
      "158b5464-14f5-46e7-b0bb-161e7542aa16"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": false,
    "id": "vr-50t",
    "title": "Check vr-50 independently",
    "deps": [
      "vr-50"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-50t.md",
      "packages/bee-rs/crates/bee/tests/critical_signatures.rs"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-50.md"
    ],
    "action": "Independent tester for cell vr-50. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-50$') and report. Prove the scan now drops inline test modules in every cfg form the source tree uses (rg the tree for cfg attributes that contain test) and keeps cfg(not(test)) product code. In a scratch copy under /var/tmp, plant a signature-matching string only inside a cfg(all(test, unix)) module and confirm the signature test goes red; confirm it is green on the real tree. Run the vr-50 cell verify. Add tests for any case not covered. Do not fix the scan: a red is a finding, recorded as an ignored regression with the finding id. Write commands, exit codes and counts to docs/history/verify-results/reports/vr-50t.md and commit with trailer cell: vr-50t. Prefix every cargo command with TMPDIR=/var/tmp TMP=/var/tmp TEMP=/var/tmp (the /tmp tmpfs has a user quota).",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "the report gives each case with command, exit code and result"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No real UAT approval and no real human decision used",
        "No assertion weakened or removed",
        "No product code changed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-02 independent check of the decision-layer trust."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "code",
    "decisions": [
      "D5",
      "158b5464-14f5-46e7-b0bb-161e7542aa16"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": false,
    "id": "vr-51",
    "title": "Cut test-only module files and nested test modules correctly when scanning product text",
    "deps": [],
    "files": [
      "packages/bee-rs/crates/bee/tests/critical_signatures.rs",
      "docs/history/verify-results/reports/vr-51.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-50t.md",
      "docs/history/verify-results/reports/vr-50.md"
    ],
    "action": "PRD BEE-03, findings vr-50t-F1, F2, F3 in tests/critical_signatures.rs. F1: product_text skips out-of-line module files only under the literal #[cfg(test)]; a file declared under #[cfg(any(test, feature = \"test-support\"))] pub mod fake; (fleet/src/backend.rs:12) is scanned as product text. Use the same cfg-requires-test decision vr-50 added for inline modules. F2: the cut is not bounded to the module block, so the nested #[cfg(test)] mod tests { at devtools/mod.rs:231 drops every later product item in that file; cut only the module block itself (match braces) at any nesting level and keep the text after it. F3: cfg_requires_test decides negation by any enclosing not, not by the parity at the innermost level; cfg(not(not(test))) and cfg(not(any(unix, not(test)))) must count as test. Remove the #[ignore] on the three vr-50t regressions so they pass. Keep every current signature matching product text and report the count. Write docs/history/verify-results/reports/vr-51.md and commit with trailer cell: vr-51. Prefix every cargo command with TMPDIR=/var/tmp TMP=/var/tmp TEMP=/var/tmp (the /tmp tmpfs has a user quota).",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "a signature never passes on text that only a test module holds"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No real UAT approval and no real human decision used",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-03: review F2 on 6c077bbb5."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "test",
    "decisions": [
      "D5",
      "158b5464-14f5-46e7-b0bb-161e7542aa16"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": false,
    "id": "vr-51t",
    "title": "Check vr-51 independently",
    "deps": [
      "vr-51"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-51t.md",
      "packages/bee-rs/crates/bee/tests/critical_signatures.rs"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-51.md",
      "docs/history/verify-results/reports/vr-50t.md"
    ],
    "action": "Independent tester for cell vr-51. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-51$') and report. Confirm the three vr-50t regressions pass, that product items after a nested test module stay in the scan (plant a signature string after one in a scratch copy under /var/tmp), that a test-only module file under any cfg form that requires test is dropped, and that cfg(not(test)) code stays. Run the vr-51 cell verify. Add tests for any case not covered. Do not fix the scan: a red is a finding, recorded as an ignored regression with the finding id and a stopped line in the result. Write commands, exit codes and counts to docs/history/verify-results/reports/vr-51t.md and commit with trailer cell: vr-51t. Prefix every cargo command with TMPDIR=/var/tmp TMP=/var/tmp TEMP=/var/tmp (the /tmp tmpfs has a user quota).",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "the report gives each case with command, exit code and result"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No real UAT approval and no real human decision used",
        "No assertion weakened or removed",
        "No product code changed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-02 independent check of the decision-layer trust."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "code",
    "decisions": [
      "D5",
      "158b5464-14f5-46e7-b0bb-161e7542aa16"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": false,
    "id": "vr-52",
    "title": "Skip comments and string literals when matching module braces in the product text scan",
    "deps": [],
    "files": [
      "packages/bee-rs/crates/bee/tests/critical_signatures.rs",
      "docs/history/verify-results/reports/vr-52.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-51t.md",
      "docs/history/verify-results/reports/vr-51.md"
    ],
    "action": "PRD BEE-03, finding vr-51t-F1 in tests/critical_signatures.rs: module_end counts braces inside line comments, block comments, string literals, char literals and raw strings (r\"..\", r#\"..\"#), so it ends a test module early and 46 test functions in 4 files are read as product text. Make the brace matcher skip those five token kinds (nested block comments and any number of # in raw strings included; a lifetime like 'a is not a char literal). Stay with a small hand-written scanner: no new crate. Remove the #[ignore] on the vr-51t regression so it passes, add unit cases for each token kind, and report the count of test functions that the scan now drops and the count of signatures criticals() parses, all still matching product text. Write docs/history/verify-results/reports/vr-52.md and commit with trailer cell: vr-52. Prefix every cargo command with TMPDIR=/var/tmp TMP=/var/tmp TEMP=/var/tmp (the /tmp tmpfs has a user quota).",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "a signature never passes on text that only a test module holds"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No real UAT approval and no real human decision used",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-03: review F2 on 6c077bbb5."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "test",
    "decisions": [
      "D5",
      "158b5464-14f5-46e7-b0bb-161e7542aa16"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": false,
    "id": "vr-52t",
    "title": "Check vr-52 independently",
    "deps": [
      "vr-52"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-52t.md",
      "packages/bee-rs/crates/bee/tests/critical_signatures.rs"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-52.md",
      "docs/history/verify-results/reports/vr-51t.md"
    ],
    "action": "Independent tester for cell vr-52. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-52$') and report. Check the brace matcher against every source file under packages/bee-rs/crates that has an inline test module: compare where the scan ends each module with where rustc ends it (for example the line of the module's closing brace from a token-aware read), and list any mismatch. Plant braces in comments, strings, char literals and raw strings in a scratch copy under /var/tmp and confirm no false green. Run the vr-52 cell verify. Add tests for any case not covered. Do not fix the scan: a red is a finding, recorded as an ignored regression with the finding id and a stopped line in the result. Write commands, exit codes and counts to docs/history/verify-results/reports/vr-52t.md and commit with trailer cell: vr-52t. Prefix every cargo command with TMPDIR=/var/tmp TMP=/var/tmp TEMP=/var/tmp (the /tmp tmpfs has a user quota).",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "the report gives each case with command, exit code and result"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No real UAT approval and no real human decision used",
        "No assertion weakened or removed",
        "No product code changed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-02 independent check of the decision-layer trust."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "code",
    "decisions": [
      "D5",
      "158b5464-14f5-46e7-b0bb-161e7542aa16"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": true,
    "id": "vr-53",
    "title": "Make the verdict authority tests compile on Windows",
    "deps": [],
    "files": [
      "packages/bee-rs/crates/bee/tests/verdict_authority.rs",
      "packages/bee-rs/crates/bee/src/verbs/verdict",
      "docs/history/verify-results/reports/vr-53.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-49.md",
      "docs/history/verify-results/reports/vr-49t.md"
    ],
    "action": "PRD BEE-01 Windows. Windows run https://github.com/thanhsmind/beehive/actions/runs/50439967567 on 429f5775f fails to compile tests/verdict_authority.rs: E0433 std::os::unix at :883 and E0599 Permissions::from_mode at :893, in tests added by c61596181 (vr-49) and 1a320e18e (vr-49t). Read how the vr-49 verifier resolution and chain_protected behave on Windows in src/verbs/verdict/authority.rs. If that product path is unix-only (cfg(unix)) or fails closed on Windows by design, gate exactly the tests that drive it with the same cfg; otherwise make the tests portable. Never weaken or remove an assertion, and add a Windows-portable test that the verifier fails closed (no accepted) when no protected candidate exists, if the product fails closed there. Prove: PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo check --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml exit 0, and the cell verify green on Linux. Write docs/history/verify-results/reports/vr-53.md and commit with trailer cell: vr-53. Prefix every cargo command with TMPDIR=/var/tmp TMP=/var/tmp TEMP=/var/tmp (the /tmp tmpfs has a user quota).",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo check --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_authority && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_trust && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- verdict",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "the verdict authority tests compile on Windows and no assertion is weakened"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No real UAT approval and no real human decision used",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-01: Windows green three runs in a row on the final sha."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "test",
    "decisions": [
      "D5",
      "158b5464-14f5-46e7-b0bb-161e7542aa16"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": false,
    "id": "vr-53t",
    "title": "Check vr-53 independently",
    "deps": [
      "vr-53"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-53t.md",
      "packages/bee-rs/crates/bee/tests/verdict_authority.rs"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-53.md"
    ],
    "action": "Independent tester for cell vr-53. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-53$'). Confirm by git diff that no test function or assertion was removed, that every new cfg gate matches a product path that is itself unix-only or fails closed on Windows, and that the Windows cross check of every test target is exit 0. Run the vr-53 cell verify. Add tests for any case not covered. Do not fix product code: a red is a finding with a stopped line. Write commands, exit codes and counts to docs/history/verify-results/reports/vr-53t.md and commit with trailer cell: vr-53t. Prefix every cargo command with TMPDIR=/var/tmp TMP=/var/tmp TEMP=/var/tmp (the /tmp tmpfs has a user quota).",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo check --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_authority && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_trust && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- verdict",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "the report gives each case with command, exit code and result"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No real UAT approval and no real human decision used",
        "No assertion weakened or removed",
        "No product code changed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-02 independent check of the decision-layer trust."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "code",
    "decisions": [
      "D5",
      "158b5464-14f5-46e7-b0bb-161e7542aa16"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": false,
    "id": "vr-54",
    "title": "Close the missing signature and regression test pairs of the 52 audited critical patterns",
    "deps": [],
    "files": [
      "docs/knowledge/patterns",
      "packages/bee-rs/crates/bee/tests/critical_signatures.rs",
      "packages/bee-rs/crates/bee/tests/fixtures/critical_patterns",
      "docs/history/verify-results/reports/vr-54.md",
      "docs/history/verify-results/reports/bee03-table.json"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-41.md",
      "docs/history/verify-results/reports/vr-43.md",
      "docs/history/verify-results/reports/vr-43t.md",
      "docs/history/verify-results/reports/vr-46.md",
      "docs/history/verify-results/reports/vr-52.md",
      "docs/history/verify-results/reports/vr-52t.md"
    ],
    "action": "PRD BEE-03 follow-up from the owner after vr-43t. Baseline (vr-41, vr-43): of the 52 audited critical pattern IDs, both a signature and a regression test 8, signature only 1, test only 22, neither 21 (16 unguarded exceptions from vr-30 and 5 doctrine patterns). This is different from the 42 of 60 that have a guard; never mix the two counts. Step 1, measure on this clean HEAD: reuse the vr-41..46 tables and recount every one of the 52 IDs with the current scan (vr-50..52 drop test-only text, so text inside tests is never product text). For each ID record: id, signature line (verbatim) or none, the product source file and line its text matches, the regression test path and function name, the positive replay result (the failure is detected) and negative replay result (a clean case is not flagged), commit, status. Step 2, close the gaps by group: (A) test only: add a real signature that matches printed product text; (B) signature only: add the regression test; (C) neither: add both where a product failure text and a replay exist. Step 3, an ID that cannot be closed keeps its place in the denominator: mark it duplicate_of:<id>, retired, not_reproducible or needs_owner_decision, with the reason and the evidence path; it is never counted as done. Never lower the denominator 52, never lower a guard, never write a signature that matches only test text. Keep the red release CI replay recording exactly one recurrence. Write the table as docs/history/verify-results/reports/bee03-table.json (one object per ID) and the counts before and after plus the per-ID exceptions in docs/history/verify-results/reports/vr-54.md. Commit once with trailer cell: vr-54. Prefix every cargo command with TMPDIR=/var/tmp TMP=/var/tmp TEMP=/var/tmp (the /tmp tmpfs has a user quota).",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "each of the 52 IDs is counted done only with a product-text signature, a regression test and a passing positive and negative replay"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No real UAT approval and no real human decision used",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "bench and CI reruns",
        "other PRD IDs"
      ],
      "why": "PRD BEE-03: 52 critical patterns need signature and regression test."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "test",
    "decisions": [
      "D5",
      "158b5464-14f5-46e7-b0bb-161e7542aa16"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": false,
    "id": "vr-54t",
    "title": "Check vr-54 independently",
    "deps": [
      "vr-54"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-54t.md",
      "packages/bee-rs/crates/bee/tests/critical_signatures.rs"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-54.md",
      "docs/history/verify-results/reports/bee03-table.json",
      "docs/history/verify-results/reports/vr-43t.md"
    ],
    "action": "Independent tester for cell vr-54. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-54$'), vr-54.md and bee03-table.json. Recount the 52 IDs yourself from the knowledge patterns and the test sources on this HEAD; the denominator must stay 52. For a random sample of at least 12 IDs counted done, and for every newly added signature, confirm the signature text appears in product source outside any test module or test file, the named test exists and passes, and the positive replay is detected and the negative replay is not. For every ID marked duplicate, retired, not_reproducible or needs_owner_decision, check the evidence path supports the reason. Confirm the release CI red replay still records exactly one recurrence. Run the vr-54 cell verify. Do not fix: a red is a finding recorded with a stopped line. Write commands, exit codes and your own counts to docs/history/verify-results/reports/vr-54t.md and commit with trailer cell: vr-54t. Prefix every cargo command with TMPDIR=/var/tmp TMP=/var/tmp TEMP=/var/tmp (the /tmp tmpfs has a user quota).",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "the report gives each case with command, exit code and result"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No real UAT approval and no real human decision used",
        "No assertion weakened or removed",
        "No product code changed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-02 independent check of the decision-layer trust."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "code",
    "decisions": [
      "D5",
      "158b5464-14f5-46e7-b0bb-161e7542aa16"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": false,
    "id": "vr-55",
    "title": "Make the BEE-02 verifier test, the release checklist test and the knowledge ratchet pass on a clean CI checkout",
    "deps": [],
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/verdict",
      "packages/bee-rs/crates/bee/tests/critical_signatures.rs",
      "docs/knowledge/patterns",
      "docs/history/verify-results/reports/bee03-table.json",
      "docs/history/verify-results/reports/vr-55.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-49.md",
      "docs/history/verify-results/reports/vr-54.md",
      "docs/history/verify-results/reports/vr-54t.md",
      "docs/history/verify-results/reports/vr-46.md"
    ],
    "action": "CI run https://github.com/thanhsmind/beehive/actions/runs/50447302335 on 4b81069c3 (log: .bee/tmp/vr/ci-4b8-1.log in the main checkout) has three reds that local runs did not show. (1) verbs::verdict::authority::tests::a_verifier_the_user_owns_or_that_is_not_an_absolute_path_is_never_chosen panics at authority.rs:376, left Unconfigured right Verified, on the GitHub Ubuntu runner (it passed in CI attempt 3 on 36eaf8fec, so it depends on the runner). Find the environment fact the test assumes about /usr/bin/ssh-keygen or its directory chain on a runner and make the test hold on any host: skip with a printed message only when no protected verifier exists, never weaken the product rule or the assertion when one exists. (2) a_no_test_release_stops_at_its_checklist_and_authorization_before_any_tag (critical_signatures.rs:1136, added by vr-54) fails on CI with 'FAIL Path 2: did not reach authorization check' because scripts/tests/release-confirm-gate.sh needs a TTY; make the test not depend on a TTY (or drive the non-TTY path the script has), and also fix vr-54t finding 1: the test must reach the line that prints the 20260721 signature (scripts/release.sh near :297 or :351), and fix vr-54t finding 2: the product_source of 20260825 in bee03-table.json names a test file. If the 20260721 signature line cannot be reached without a real release, set that ID back to open with the reason; never count it done. (3) knowledge_check_findings_never_exceed_the_baseline: not_canonical 67 findings, baseline 65 in a clean checkout; run bee knowledge check in a clean detached worktree of HEAD under /var/tmp, find the 2 new not_canonical findings (likely the pattern files vr-54 edited) and fix them; never raise the baseline. Prove each in a clean detached git worktree of HEAD under /var/tmp with stdin not a TTY (</dev/null) and a private CARGO_TARGET_DIR. Remove that worktree at the end. Write docs/history/verify-results/reports/vr-55.md and commit with trailer cell: vr-55. Prefix every local cargo command with TMPDIR=/var/tmp TMP=/var/tmp TEMP=/var/tmp (the /tmp tmpfs has a user quota).",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_ratchet && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- verdict::authority",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "the three tests pass on a clean checkout without a TTY and no assertion or baseline is weakened"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No real UAT approval and no real human decision used",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "bench and CI reruns",
        "other PRD IDs"
      ],
      "why": "PRD BEE-01 and BEE-03: CI green on the final sha."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "test",
    "decisions": [
      "D5",
      "158b5464-14f5-46e7-b0bb-161e7542aa16"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": false,
    "id": "vr-55t",
    "title": "Check vr-55 independently",
    "deps": [
      "vr-55"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-55t.md",
      "packages/bee-rs/crates/bee/tests/critical_signatures.rs"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-55.md",
      "docs/history/verify-results/reports/vr-54t.md"
    ],
    "action": "Independent tester for cell vr-55. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-55$'). In a clean detached git worktree of HEAD under /var/tmp, with stdin from /dev/null and a private CARGO_TARGET_DIR, run the vr-55 cell verify and the full knowledge_ratchet target; confirm by git diff that no assertion was removed, no baseline raised and no product rule weakened; confirm the 20260721 test now reaches its signature line or that the ID is open, and the BEE-03 counts in bee03-table.json match your recount with denominator 52. Remove the temporary worktree. Do not fix: a red is a finding with a stopped line. Write commands, exit codes and counts to docs/history/verify-results/reports/vr-55t.md and commit with trailer cell: vr-55t. Prefix every local cargo command with TMPDIR=/var/tmp TMP=/var/tmp TEMP=/var/tmp (the /tmp tmpfs has a user quota).",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_ratchet && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- verdict::authority",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "the report gives each case with command, exit code and result"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No real UAT approval and no real human decision used",
        "No assertion weakened or removed",
        "No product code changed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-02 independent check of the decision-layer trust."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "code",
    "decisions": [
      "D5",
      "158b5464-14f5-46e7-b0bb-161e7542aa16"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": false,
    "id": "vr-56",
    "title": "Read escaped quote char literals and C raw strings correctly in the product text scan",
    "deps": [],
    "files": [
      "packages/bee-rs/crates/bee/tests/critical_signatures.rs",
      "docs/history/verify-results/reports/vr-56.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-52t.md",
      "docs/history/verify-results/reports/vr-52.md"
    ],
    "action": "PRD BEE-03, the two ignored regressions in tests/critical_signatures.rs. vr-52t-F1: char_literal_end ends the escaped quote char literal '\\'' at its own closing quote, so a char literal right after it is read as code. vr-52t-F2: raw_string_end does not start at a cr prefix, so a C raw string (cr\"..\", cr#\"..\"#) is read as a plain string and a quote inside it flips the parity. Fix both in the hand-written scanner (no new crate), remove both #[ignore] attributes so the tests pass, and keep the result on the real tree unchanged: every one of the 219 inline test modules still ends where vr-52t found (proc-macro2 comparison), and every signature the BEE-03 table counts still matches product text. Report the module count and the signature count. Write docs/history/verify-results/reports/vr-56.md and commit with trailer cell: vr-56. Prefix every cargo command with TMPDIR=/var/tmp TMP=/var/tmp TEMP=/var/tmp (the /tmp tmpfs has a user quota).",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "a signature never passes on text that only a test module holds"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No real UAT approval and no real human decision used",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-03: review F2 on 6c077bbb5."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "test",
    "decisions": [
      "D5",
      "158b5464-14f5-46e7-b0bb-161e7542aa16"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": false,
    "id": "vr-56t",
    "title": "Check vr-56 independently",
    "deps": [
      "vr-56"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-56t.md",
      "packages/bee-rs/crates/bee/tests/critical_signatures.rs"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-56.md",
      "docs/history/verify-results/reports/vr-52t.md"
    ],
    "action": "Independent tester for cell vr-56. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-56$'). Confirm the two vr-52t regressions are no longer ignored and pass; re-run the vr-52t comparison of module ends against proc-macro2 for all inline test modules under packages/bee-rs/crates and report mismatches (expected 219 modules, 0 mismatches); plant escaped quote char literals, byte chars, C raw strings with several # and lifetimes in a scratch copy under /var/tmp and confirm no false green or false red. Run the vr-56 cell verify. Do not fix: a red is a finding with a stopped line. Write commands, exit codes and counts to docs/history/verify-results/reports/vr-56t.md and commit with trailer cell: vr-56t. Prefix every cargo command with TMPDIR=/var/tmp TMP=/var/tmp TEMP=/var/tmp (the /tmp tmpfs has a user quota).",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "the report gives each case with command, exit code and result"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No real UAT approval and no real human decision used",
        "No assertion weakened or removed",
        "No product code changed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs"
      ],
      "why": "PRD BEE-02 independent check of the decision-layer trust."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "code",
    "decisions": [
      "D5",
      "158b5464-14f5-46e7-b0bb-161e7542aa16"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": false,
    "id": "vr-57",
    "title": "Exercise the release CI wait refusal in a sandbox and pair the 20260721 signature with it",
    "deps": [],
    "files": [
      "packages/bee-rs/crates/bee/tests/proof_gate.rs",
      "docs/knowledge/patterns/20260721-local-green-is-worthless-if-suites-inherit-harness.md",
      "docs/history/verify-results/reports/bee03-table.json",
      "docs/history/verify-results/reports/vr-57.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/bee03-table.json",
      "packages/bee-rs/crates/bee/tests/critical_signatures.rs",
      "docs/history/verify-results/reports/vr-55t.md"
    ],
    "action": "PRD BEE-03, pattern 20260721-local-green-is-worthless-if-suites-inherit-harness. bee03-table.json marks it not_reproducible because no test reaches the signature line scripts/release.sh:349 without a real release authorization and a push. That reason is wrong: tests/proof_gate.rs already cuts the test-gate loop out of scripts/release.sh (release_test_gate_harness) and runs it in a temp dir. Do the same for the CI wait loop: cut the text from the line that starts CI_WAIT_SECS= to the first line that is exactly done after it, prefix the log() and fail() lines of the script, set HEAD_SHA, VERSION, BEE_RELEASE_CI_POLL_SECS=1 and a small BEE_RELEASE_CI_WAIT_SECS, and point BEE_BIN at a stub script in the temp dir that prints a bee ci check JSON verdict and exits with a chosen code. Never stub git or gh, never reach authorize_release or git push. Add one unix-gated test in tests/proof_gate.rs that asserts: for verdict red, cancelled and wrong_sha with exit 1, the cut exits non-zero, stderr holds the exact text a published tag is the one thing a release can never take back, and a marker echoed after the loop is not printed; for exit 0 the loop passes, the marker prints and stderr does not hold that text. Show the new test red first by running it against a copy of the cut with the fail line removed (scratch only, never in the repo). Then add regression_test: <the new test name> to the pattern frontmatter, and set the table row to status done with regression_test, regression_test_path, positive_replay true, negative_replay true, commit vr-57 and reason and evidence_path null; keep product_source scripts/release.sh:349 and keep all 52 rows. Run the cell verify (both tests must pass, the table test included). Write docs/history/verify-results/reports/vr-57.md with commands, exit codes and counts (done 10, needs_owner_decision 16, not_reproducible 26, total 52) and commit with trailer cell: vr-57. Prefix every cargo command with TMPDIR=/var/tmp TMP=/var/tmp TEMP=/var/tmp (the /tmp tmpfs has a user quota).",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test proof_gate --test critical_signatures",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "the signature line the table names is printed by the real release script text when CI is red, and never on green"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No real UAT approval and no real human decision used",
        "No assertion weakened or removed",
        "No change to scripts/release.sh",
        "No real push, tag, release or network call from the test"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs",
        "the 16 needs_owner_decision rows and the other 26 not_reproducible rows"
      ],
      "why": "PRD BEE-03: the run-ecd4e226e8de4cef ask, only feasible row left, 52 kept as the denominator."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "test",
    "decisions": [
      "D5",
      "158b5464-14f5-46e7-b0bb-161e7542aa16"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": false,
    "id": "vr-57t",
    "title": "Check vr-57 independently",
    "deps": [
      "vr-57"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-57t.md",
      "packages/bee-rs/crates/bee/tests/proof_gate.rs"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-57.md",
      "docs/history/verify-results/reports/bee03-table.json"
    ],
    "action": "Independent tester for cell vr-57. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-57$'). Confirm: the new test cuts the real CI wait text from scripts/release.sh (not a hand-typed copy); it never runs git push, gh or authorize_release; in a scratch copy under /var/tmp, delete the signature text from the CI wait fail line of scripts/release.sh and confirm the new test goes red, then restore and confirm green; change the stub to verdict green with exit 1 and confirm the loop does not take the red branch; confirm the table row and the pattern frontmatter agree and that the table still holds 52 rows with done 10, needs_owner_decision 16, not_reproducible 26. Run the vr-57 cell verify and clippy -D warnings on the bee crate tests. Do not fix: a red is a finding. Write commands, exit codes and counts to docs/history/verify-results/reports/vr-57t.md and commit with trailer cell: vr-57t. Prefix every cargo command with TMPDIR=/var/tmp TMP=/var/tmp TEMP=/var/tmp (the /tmp tmpfs has a user quota).",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test proof_gate --test critical_signatures",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "the report gives each case with command, exit code and result"
      ],
      "prohibitions": [
        "No guard lowered",
        "No code comments",
        "No bee state edited by hand",
        "No write to this repo's real gates or audit store",
        "No real UAT approval and no real human decision used",
        "No assertion weakened or removed",
        "No change to scripts/release.sh",
        "No real push, tag, release or network call from the test",
        "No product code changed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "changes to waggledance code",
        "other PRD IDs",
        "the 16 needs_owner_decision rows and the other 26 not_reproducible rows"
      ],
      "why": "PRD BEE-03 independent check of vr-57."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "docs",
    "decisions": [
      "D5",
      "158b5464-14f5-46e7-b0bb-161e7542aa16"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": false,
    "id": "vr-58",
    "title": "Put the 20260721 regression_test key in canonical order",
    "deps": [
      "vr-57t"
    ],
    "files": [
      "docs/knowledge/patterns/20260721-local-green-is-worthless-if-suites-inherit-harness.md",
      "docs/history/verify-results/reports/vr-58.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-55.md",
      "docs/knowledge/patterns/20260825-a-guard-that-cannot-pass-teaches-agents-to-ack-it.md"
    ],
    "action": "PRD BEE-03 follow-up to vr-57. vr-57 appended regression_test after signature_source in the frontmatter of docs/knowledge/patterns/20260721-local-green-is-worthless-if-suites-inherit-harness.md. bee knowledge check now reports that file as not_canonical (66 findings, baseline 65), so the knowledge_ratchet target is red. Unknown keys re-emit in byte order (vr-55.md item 3), so regression_test must sit before signature, as in docs/knowledge/patterns/20260825-a-guard-that-cannot-pass-teaches-agents-to-ack-it.md. Move the line, keeping its value; use the quoting the canonical re-emit gives. Change nothing else. Run bee knowledge check --json in this worktree and confirm the file has no not_canonical finding and the counts are not_canonical 65 and dangling_code_path 349. Run the cell verify. Write docs/history/verify-results/reports/vr-58.md with commands, exit codes and counts and commit with trailer cell: vr-58. Prefix every cargo command with TMPDIR=/var/tmp TMP=/var/tmp TEMP=/var/tmp.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_ratchet --test critical_signatures",
    "tester_rule": false,
    "must_haves": {
      "truths": [
        "the knowledge ratchet counts equal the baseline"
      ],
      "prohibitions": [
        "No baseline raised",
        "No code comments",
        "No bee state edited by hand",
        "No other frontmatter key changed",
        "No assertion weakened or removed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "other PRD IDs"
      ],
      "why": "PRD BEE-03: keep the ratchet green after vr-57."
    }
  },
  {
    "feature": "verify-results",
    "lane": "high-risk",
    "role": "test",
    "decisions": [
      "D5",
      "158b5464-14f5-46e7-b0bb-161e7542aa16"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify_owner": "the cell's scoped proof — its worker runs it; the full suite runs once per feature, before merge",
    "behavior_change": false,
    "id": "vr-58t",
    "title": "Check vr-58 independently",
    "deps": [
      "vr-58"
    ],
    "files": [
      "docs/history/verify-results/reports/vr-58t.md"
    ],
    "read_first": [
      "docs/history/verify-results/reports/vr-58.md"
    ],
    "action": "Independent tester for cell vr-58. You share no context with its implementer. Read its commit (git log --grep 'cell: vr-58$'). Confirm the diff only moves the regression_test line of the 20260721 pattern frontmatter and keeps its value; run bee knowledge check --json and confirm not_canonical 65 and dangling_code_path 349 with no finding for that file; confirm the table and the frontmatter still agree on the regression test name. Run the vr-58 cell verify. Do not fix: a red is a finding. Write commands, exit codes and counts to docs/history/verify-results/reports/vr-58t.md and commit with trailer cell: vr-58t. Prefix every cargo command with TMPDIR=/var/tmp TMP=/var/tmp TEMP=/var/tmp.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_ratchet --test critical_signatures",
    "tester_rule": true,
    "must_haves": {
      "truths": [
        "the report gives each case with command, exit code and result"
      ],
      "prohibitions": [
        "No baseline raised",
        "No code comments",
        "No bee state edited by hand",
        "No product code changed"
      ],
      "out_of_scope": [
        "push, tag, release or deploy",
        "other PRD IDs"
      ],
      "why": "PRD BEE-03 independent check of vr-58."
    }
  }
]
```

## Proof

- Each cell verify green, recorded on its cap; each tester report under reports/.
- `bee test` once at feature end in this worktree, with a private CARGO_TARGET_DIR.
- The Windows cross check green. GitHub Windows green three runs in a row needs a push: owner gate.
