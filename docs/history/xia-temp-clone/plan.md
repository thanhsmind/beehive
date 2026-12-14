---
artifact_contract: bee-plan/v2
mode: standard
---

# Plan: Xia can read its temp clone

## Summary

A xia session clones a public repo into the system temp dir to read it.
Today the cross-project guard refuses that clone. After this plan, the
guard allows a plain git clone under the temp dir and still refuses a bee
project there.

Mode: `standard` — 1 risk flag: machine-guard source (judge-required root).
Why this is the least workflow that protects the work: one predicate in
one guard file, with its tests and one knowledge bullet.

## Requirements (from CONTEXT.md)

- D1: a `.git`-only, unregistered root strictly below the temp dir is not another project.
- D2: a bee-onboarded root in temp and a `.git`-only root outside temp stay refused; refusal text and D4 exemptions stay unchanged.
- D3: no new process spawn for paths outside temp.

## Load-bearing claims

Labels: `read` = opened at that line. Evidence is a verbatim substring of the anchored line.

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The guard already knows the canonical temp dir | read | packages/bee-rs/crates/bee/src/hooks/write_guard/cross_project.rs:147 | `let temp = dunce::canonicalize(std::env::temp_dir()).ok();` |
| 2 | The temp dir itself is a boundary, not a root | read | packages/bee-rs/crates/bee/src/hooks/write_guard/cross_project.rs:164 | `|| self.temp.as_deref() == Some(dir)` |
| 3 | The ancestor walk returns the other root here | read | packages/bee-rs/crates/bee/src/hooks/write_guard/cross_project.rs:181 | `return if self.is_this_project(dir) { None } else { Some(dir.to_path_buf()) };` |
| 4 | The direct-child scan returns the other root here | read | packages/bee-rs/crates/bee/src/hooks/write_guard/cross_project.rs:186 | `if holds_root_marker(&child) && !self.is_this_project(&child) {` |

## Discovery

The leader read `cross_project.rs` lines 107-193 directly. `other_root`
has two return sites, and both need the new predicate.

## Approach

One pure predicate on `Scope`, used at both return sites (D1-D3), decision 03c0d662.

Rejected: allow every root under temp (opens bee sandboxes in temp);
a bee-owned xia dir only (a magic path; other clones still refuse).

Risk map:
- A bee sandbox in temp becomes readable — MEDIUM — Lands in: xtc-1 — proof: test that a temp root with `.bee/onboarding.json` stays refused.
- A `.git`-only repo outside temp becomes readable — MEDIUM — Lands in: xtc-1 — proof: test that it stays refused.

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
      "reason": "xtc-1 writes the guard predicate, its tests and the knowledge bullet."
    },
    {
      "stage": "test-and-live-proof",
      "classification": "required",
      "role": "test",
      "reason": "A separate tester verifies xtc-1 and adds tests the implementer missed."
    },
    {
      "stage": "documentation-and-capture",
      "classification": "not-applicable",
      "role": "docs",
      "reason": "xtc-1 carries its one knowledge bullet."
    },
    {
      "stage": "writing",
      "classification": "not-applicable",
      "role": "writer",
      "reason": "No delivery consolidation beyond the cell."
    },
    {
      "stage": "deployment",
      "classification": "not-applicable",
      "role": "deploy",
      "reason": "Release runs on the owner's word."
    },
    {
      "stage": "planning",
      "classification": "not-applicable",
      "role": "plan",
      "reason": "The leader wrote this plan."
    },
    {
      "stage": "read-only-gather",
      "classification": "not-applicable",
      "role": "read",
      "reason": "The leader read the guard directly; one file."
    },
    {
      "stage": "fact-extraction",
      "classification": "not-applicable",
      "role": "extraction",
      "reason": "No lookup left."
    },
    {
      "stage": "generation-fallback",
      "classification": "not-applicable",
      "role": "generation",
      "reason": "Every job has a role."
    },
    {
      "stage": "independent-review",
      "classification": "not-applicable",
      "role": "review",
      "reason": "Independent review stays user-invoked."
    },
    {
      "stage": "generic-advisor",
      "classification": "not-applicable",
      "role": "advisor",
      "reason": "One predicate, no hard-gate flag."
    },
    {
      "stage": "supervision",
      "classification": "not-applicable",
      "role": "supervisor",
      "reason": "No unattended loop."
    },
    {
      "stage": "blind-lane-1",
      "classification": "not-applicable",
      "role": "lane-1",
      "reason": "One shape."
    },
    {
      "stage": "blind-lane-2",
      "classification": "not-applicable",
      "role": "lane-2",
      "reason": "One shape."
    },
    {
      "stage": "blind-lane-3",
      "classification": "not-applicable",
      "role": "lane-3",
      "reason": "One shape."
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
      "reason": "Inline plan check below."
    },
    {
      "stage": "hat-risks",
      "classification": "not-applicable",
      "role": "hat-risks",
      "reason": "Not high-risk."
    },
    {
      "stage": "hat-value",
      "classification": "not-applicable",
      "role": "hat-value",
      "reason": "Not high-risk."
    },
    {
      "stage": "hat-alternatives",
      "classification": "not-applicable",
      "role": "hat-alternatives",
      "reason": "Inline SMALLER PATH check below."
    },
    {
      "stage": "hat-user-impact",
      "classification": "not-applicable",
      "role": "hat-user-impact",
      "reason": "Inline plan check."
    }
  ]
}
```

## Shape

One slice, one cell, then a separate tester. Playbook: `skills/bee-planning/playbooks/feature.md` (cited, not copied).
architect skipped: one predicate, one shape. tutorial skipped: no caller API. statechart skipped: no event-order flow.

SMALLER PATH: a config hand edit per clone is cheaper in code, but the owner asked to remove that step. PASS.

Inline plan check — STRUCTURE: D1-D3 land in xtc-1; no deps; the cell has files, read_first, action, must_haves and verify. No BLOCKER.

## Cells — current slice (preview)

| id | title | files | deps | you see | proof |
|---|---|---|---|---|---|
| xtc-1 | Let the cross-project guard allow a plain git clone under the system temp dir | cross_project.rs, tests.rs, write-guard-request-shapes.md | — | `Read /tmp/x/src/README.md` of a plain clone passes; a bee project in temp is still refused | `cargo test … --bin bee -- cross_project` |
| xtc-2 | Independently verify the temp clone exemption of the cross-project guard | tests.rs | xtc-1 | Extra guard cases pass; no self-certified code | `cargo test … --bin bee -- cross_project` |

| xtc-3 | Keep a temp root that holds a .bee directory guarded | cross_project.rs, tests.rs, write-guard-request-shapes.md | xtc-2 | see must_haves | `test --release --manifest-path packages/bee-rs/Cargo.toml --…` |
| xtc-4 | Verify the .bee directory limit and the supervisor contract tests | tests.rs | xtc-3 | see must_haves | `test --release --manifest-path packages/bee-rs/Cargo.toml --…` |

Amendment (plan_rev 1): tester xtc-2 found the onboarding.json key let a .git + .bee/state.json root in temp through and broke `tests/hook_contracts.rs` supervisor tests. xtc-3 keys the limit on any `.bee` dir; xtc-4 verifies.

```json
[
  {
    "id": "xtc-1",
    "feature": "xia-temp-clone",
    "lane": "standard",
    "role": "code",
    "title": "Let the cross-project guard allow a plain git clone under the system temp dir",
    "goal": "A xia/research session can Read, Glob, Grep and shell-read a fresh git clone it made under the system temp dir (e.g. /tmp/xia-x/src) with no guards.cross_project_allow entry, while a bee-onboarded root under temp stays refused.",
    "action": "In packages/bee-rs/crates/bee/src/hooks/write_guard/cross_project.rs, the candidate root found by Scope::other_root (both the ancestor walk and the direct-child scan) is NOT another project when ALL hold: it sits strictly below Scope.temp (canonicalized temp dir), it holds .git, it does NOT hold .bee/onboarding.json, and it is not in the waggledance registry roots when those are already resolved by the caller (managed_roots / waggledance_registry_roots; do not add a new process spawn on the hot path for paths outside temp). Model it as one small pure predicate on Scope (e.g. is_throwaway_clone(dir)) used at both return sites. Everything else (HOME, /, allow list, D4 exemptions, refusal text) stays unchanged. Add tests in packages/bee-rs/crates/bee/src/hooks/write_guard/tests.rs beside the cross_project_* cases: (a) a .git-only repo under a tempdir is allowed for Read and for a Bash cat/cd token; (b) a root under temp holding .bee/onboarding.json is still refused; (c) a .git-only repo outside temp is still refused. Update the 'Cross-project refusal' section of docs/knowledge/areas/hook-runtime/write-guard-request-shapes.md with one bullet stating the temp clone exemption and its limit. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- cross_project",
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/write_guard/cross_project.rs",
      "packages/bee-rs/crates/bee/src/hooks/write_guard/tests.rs",
      "docs/knowledge/areas/hook-runtime/write-guard-request-shapes.md"
    ],
    "deps": [],
    "decisions": [],
    "read_first": [
      "docs/knowledge/areas/hook-runtime/write-guard-request-shapes.md",
      "docs/history/cross-project-guard/CONTEXT.md"
    ],
    "affects_skills": [],
    "affects_specs": [
      "docs/knowledge/areas/hook-runtime/write-guard-request-shapes.md"
    ],
    "must_haves": {
      "truths": [
        "A Read of a file inside a .git-only clone under the system temp dir is allowed with no cross_project_allow entry",
        "A Bash command whose token or cwd is inside that clone is allowed",
        "A root under the temp dir that holds .bee/onboarding.json is still refused with the bee cross-project guard text",
        "A .git-only repo outside the temp dir is still refused"
      ],
      "why": "The owner asked that xia read its temp clone with no hand edit of cross_project_allow (decision 03c0d662).",
      "out_of_scope": [
        "The refusal text",
        "The cross_project_allow route and its governed key",
        "Paths outside the system temp dir"
      ]
    }
  },
  {
    "id": "xtc-2",
    "feature": "xia-temp-clone",
    "lane": "standard",
    "role": "test",
    "deps": [
      "xtc-1"
    ],
    "title": "Independently verify the temp clone exemption of the cross-project guard",
    "goal": "A tester that did not write xtc-1 proves D1-D3 of docs/history/xia-temp-clone/CONTEXT.md hold, and adds any missing case.",
    "action": "Read docs/history/xia-temp-clone/CONTEXT.md and the xtc-1 diff (git log -1 -p on the branch for cross_project.rs and tests.rs). Check each must-have truth of xtc-1 against the code. Add missing test cases to packages/bee-rs/crates/bee/src/hooks/write_guard/tests.rs, at least: a Grep/Glob path into a .git-only temp clone is allowed; a nested path like <temp>/a/b/repo works; a symlink or ../ escape from the temp clone into a real other project outside temp is still refused; a temp root listed in the waggledance registry is refused when a registry is supplied. Fix nothing in cross_project.rs: a defect becomes a failing test and a BLOCKED report. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- cross_project",
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/write_guard/tests.rs"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "decisions": [],
    "read_first": [
      "docs/history/xia-temp-clone/CONTEXT.md",
      "packages/bee-rs/crates/bee/src/hooks/write_guard/cross_project.rs"
    ],
    "must_haves": {
      "truths": [
        "Every xtc-1 must-have truth has a passing test",
        "An escape from a temp clone into a non-temp other project is refused"
      ],
      "why": "A code cell never certifies itself; a separate tester checks the guard change.",
      "out_of_scope": [
        "Changing cross_project.rs"
      ]
    }
  },
  {
    "id": "xtc-3",
    "feature": "xia-temp-clone",
    "lane": "standard",
    "role": "code",
    "deps": [
      "xtc-2"
    ],
    "title": "Keep a temp root that holds a .bee directory guarded",
    "goal": "Is_throwaway_clone in cross_project.rs exempts a temp root only when it holds a .git directory and no .bee directory at all, so the supervisor fixture in tests/hook_contracts.rs (.git + .bee/state.json) is refused again and both supervisor tests run their real path.",
    "action": "In packages/bee-rs/crates/bee/src/hooks/write_guard/cross_project.rs change Scope::is_throwaway_clone so the last condition is that dir.join(\".bee\") is not a directory (instead of onboarding.json not a file). In packages/bee-rs/crates/bee/src/hooks/write_guard/tests.rs add one case: a temp root with .git and .bee/state.json but no onboarding.json is refused. Update the temp clone bullet in docs/knowledge/areas/hook-runtime/write-guard-request-shapes.md: the limit is any .bee directory; drop the 'reasoned guess' sentence about the registry and say a registered project holds .bee. Do not edit tests/hook_contracts.rs. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- cross_project",
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/write_guard/cross_project.rs",
      "packages/bee-rs/crates/bee/src/hooks/write_guard/tests.rs",
      "docs/knowledge/areas/hook-runtime/write-guard-request-shapes.md"
    ],
    "affects_skills": [],
    "affects_specs": [
      "docs/knowledge/areas/hook-runtime/write-guard-request-shapes.md"
    ],
    "decisions": [
      "03c0d662-47d5-4322-8f08-423f3155e7c5",
      "96b5bd56-3532-4176-bc5b-5a7aae7cb938",
      "118414b3-89c0-499e-a23a-a827f03d74bb"
    ],
    "read_first": [
      "docs/history/xia-temp-clone/CONTEXT.md",
      "/mnt/data/Projects/goglbe/beehive/.bee/mailbox/job-1797214719127-1143872-1/report-1.md"
    ],
    "must_haves": {
      "truths": [
        "A temp root with .git and .bee/state.json and no onboarding.json is refused",
        "A temp root with .git and no .bee dir is still allowed",
        "cross_project tests green"
      ],
      "why": "Tester xtc-2 found the onboarding.json key let a bee workspace in temp through and broke the supervisor registry test.",
      "out_of_scope": [
        "tests/hook_contracts.rs",
        "The refusal text"
      ]
    }
  },
  {
    "id": "xtc-4",
    "feature": "xia-temp-clone",
    "lane": "standard",
    "role": "test",
    "deps": [
      "xtc-3"
    ],
    "title": "Verify the .bee directory limit and the supervisor contract tests",
    "goal": "A tester that did not write xtc-3 proves the .bee-dir limit holds and that tests/hook_contracts.rs supervisor tests pass again on real paths.",
    "action": "Read the xtc-3 diff. Run the cell verify, then run cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test hook_contracts -- cross_project_supervisor and confirm both supervisor tests pass and that the registry grant test reaches the registry path (not the temp exemption). Add any missing case to packages/bee-rs/crates/bee/src/hooks/write_guard/tests.rs (e.g. a temp root with an empty .bee dir is refused). Fix nothing in cross_project.rs. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test hook_contracts -- cross_project_supervisor",
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/write_guard/tests.rs"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "decisions": [
      "03c0d662-47d5-4322-8f08-423f3155e7c5",
      "96b5bd56-3532-4176-bc5b-5a7aae7cb938",
      "118414b3-89c0-499e-a23a-a827f03d74bb"
    ],
    "read_first": [
      "docs/history/xia-temp-clone/CONTEXT.md"
    ],
    "must_haves": {
      "truths": [
        "Both cross_project_supervisor tests in hook_contracts.rs pass",
        "A temp root with an empty .bee dir is refused"
      ],
      "why": "A code cell never certifies itself.",
      "out_of_scope": [
        "Changing cross_project.rs"
      ]
    }
  }
]
```

## Test matrix

- Happy: Read and Bash `cat` of a file in a `.git`-only repo under temp. Pass when no denial.
- Edge: a temp root with `.bee/onboarding.json`. Pass when refused.
- Edge: a `.git`-only repo outside temp. Pass when refused.

## Open Questions

(none)

## Out of scope

- The refusal text and the `cross_project_allow` route.
- Release: runs on the owner's word.
