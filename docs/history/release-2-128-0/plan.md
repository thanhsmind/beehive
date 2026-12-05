---
artifact_contract: bee-plan/v2
mode: small
---

# Plan: Release 2.128.0

## Summary

Publish 2.128.0 from `main`. One command does the whole release; this plan exists
so the deployment stage has an approved role plan to authorize against.

Mode: `small` — 0 risk flags: none (two plugin manifests move, and a separate checker reads the published release)
Why this is the least workflow that protects the work: no source changes, one
sanctioned script, and a permit that is validated before a single byte moves.

Playbook: `skills/bee-planning/playbooks/release.md`, situation `skills/bee-planning/playbooks/release/release.md` (the release class's one situation).

## Requirements (from CONTEXT.md)

- D1 (`b78c02a4`), C1 (`1878ed10`): the release runs only through `scripts/release.sh` under an
  authorized deployment dispatch, and is done only when that script prints its
  final `OK`.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | A deployment stage needs an approved v2 role plan, as the 2.99.0 lane had | read | docs/history/release-2-99-0/plan.md:69 | `## Role assignments` |
| 2 | The script spends the permit through one guarded call | read | scripts/release.sh:122 | `"$BEE_BIN" dispatch authorize --id "$BEE_DISPATCH_ID" --release-version "$AUTH_VERSION" \` |
| 3 | The version moves from the released 2.127.0 | ran | `rg -n '"version"' .claude-plugin/plugin.json` | `"version": "2.127.0",` |
| 4 | The work this release ships is on main | ran | `git log --oneline v2.127.0..HEAD` | `d9d3ecb7c Merge worktree beehive--wt--agent-text-checks (branch wt/agent-text-checks) via bee worktree merge` |
| 5 | The release suite is red only on the ratchet baseline | ran | `scripts/release.sh 2.128.0` (job-1796458308038-3777419-1) | `not_canonical: 66 findings, baseline 67 — the ratchet only tightens` |

## Cells (current slice)

```json
[
  {
    "id": "rel21280-0",
    "feature": "release-2-128-0",
    "title": "Tighten the not_canonical knowledge ratchet baseline to 66",
    "lane": "small",
    "role": "code",
    "deps": [],
    "decisions": [
      "c633e8a1-7f91-4b43-9179-f138da172296"
    ],
    "files": [
      "packages/bee-rs/crates/bee/tests/fixtures/knowledge_ratchet.json"
    ],
    "read_first": [
      "packages/bee-rs/crates/bee/tests/knowledge_ratchet.rs"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "The release suite for 2.128.0 went red on knowledge_check_findings_never_exceed_the_baseline: not_canonical has 66 findings and the baseline is 67. The ratchet only tightens. Change the not_canonical value in packages/bee-rs/crates/bee/tests/fixtures/knowledge_ratchet.json from 67 to 66. Change no other value and no other file.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" CARGO_TARGET_DIR=$HOME/.cache/cargo-target-rel21280 cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_ratchet",
    "must_haves": {
      "truths": [
        "not_canonical baseline is 66",
        "knowledge_ratchet test target passes"
      ],
      "artifacts": [
        {
          "path": "packages/bee-rs/crates/bee/tests/fixtures/knowledge_ratchet.json",
          "substantive": "\"not_canonical\": 66"
        }
      ],
      "key_links": [
        "release.sh runs the declared suite that includes knowledge_ratchet"
      ],
      "prohibitions": [
        "Do not raise any baseline",
        "Do not edit the test source"
      ]
    },
    "behavior_change": false
  },
  {
    "id": "rel21280-0t",
    "feature": "release-2-128-0",
    "title": "Check the tightened not_canonical ratchet baseline",
    "lane": "small",
    "role": "test",
    "deps": [
      "rel21280-0"
    ],
    "decisions": [
      "c633e8a1-7f91-4b43-9179-f138da172296"
    ],
    "files": [
      "docs/history/release-2-128-0/reports/rel21280-0t.md"
    ],
    "read_first": [
      "packages/bee-rs/crates/bee/tests/knowledge_ratchet.rs",
      "packages/bee-rs/crates/bee/tests/fixtures/knowledge_ratchet.json"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Check rel21280-0 independently, read-only on source: the fixture lowers only not_canonical from 67 to 66 (git show of the rel21280-0 commit), and the knowledge_ratchet test target passes. Write each check with its command and output to docs/history/release-2-128-0/reports/rel21280-0t.md and commit it with the trailer cell: rel21280-0t.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" CARGO_TARGET_DIR=$HOME/.cache/cargo-target-rel21280 cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_ratchet",
    "must_haves": {
      "truths": [
        "the report shows the fixture diff and the passing ratchet test with their commands and output"
      ],
      "prohibitions": [
        "No edit outside the report file"
      ]
    },
    "behavior_change": false
  },
  {
    "id": "rel21280-1",
    "feature": "release-2-128-0",
    "title": "Publish release 2.128.0 through the sanctioned script",
    "lane": "small",
    "role": "deploy",
    "deps": [],
    "decisions": [
      "b78c02a4-5c2f-4b1e-b27b-afeff2236f01"
    ],
    "files": [
      ".claude-plugin/plugin.json",
      ".codex-plugin/plugin.json",
      "docs/history/codex-harness-hardening/release-manifest.json"
    ],
    "read_first": [
      "docs/history/release-2-128-0/CONTEXT.md",
      "scripts/release.sh"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Run `scripts/release.sh 2.128.0` with BEE_DISPATCH_ID set to an authorized deployment dispatch and the CI-pinned opencode 1.18.16 (/mnt/data/Projects/goglbe/beehive/.bee/tmp/oc11816/bin) first on PATH and CARGO_TARGET_DIR=/home/thanhsmind/.cache/cargo-target-rel21280, so the opencode contract tests run green. The script bumps both plugin manifests, runs the regen chain (render-skill-trees, onboard --apply, release-manifest --write), runs the declared test suite before tagging, makes the release commit, tags v2.128.0, pushes main and the tag, waits for the release-binaries workflow and verifies the published assets. Never walk those steps by hand. Re-running at a version already committed is idempotent — it resumes the tail. The regen obligation on .claude-plugin/plugin.json is discharged INSIDE the script's own regen chain, which is why the release manifest rides this cell's files.",
    "verify": "bash scripts/release.sh 2.128.0 && bee dev release-manifest --check",
    "must_haves": {
      "truths": [
        "both plugin manifests report 2.128.0",
        "tag v2.128.0 exists locally and on the remote",
        "the GitHub release for v2.128.0 carries the binaries and SHA256SUMS",
        "the script printed its final OK line"
      ],
      "artifacts": [
        {
          "path": ".claude-plugin/plugin.json",
          "substantive": "version 2.128.0"
        },
        {
          "path": ".codex-plugin/plugin.json",
          "substantive": "version 2.128.0"
        }
      ],
      "key_links": [
        "the pushed tag is what triggers release-binaries.yml"
      ],
      "prohibitions": [
        "Do not hand-walk bump, tag or push",
        "Do not skip the test gate"
      ]
    },
    "behavior_change": false
  },
  {
    "id": "rel21280-1c",
    "feature": "release-2-128-0",
    "title": "Check the published 2.128.0 release",
    "lane": "small",
    "role": "test",
    "deps": [
      "rel21280-1"
    ],
    "decisions": [
      "b78c02a4-5c2f-4b1e-b27b-afeff2236f01",
      "1878ed10-c741-4bf2-a66e-df8c0a46db33"
    ],
    "files": [
      "docs/history/release-2-128-0/reports/rel21280-1c.md"
    ],
    "read_first": [
      "docs/history/release-2-128-0/CONTEXT.md",
      "docs/history/release-2-128-0/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Check the release independently, read-only: both plugin manifests on main report 2.128.0; tag v2.128.0 exists locally and on origin (git ls-remote --tags origin v2.128.0); the GitHub release v2.128.0 lists the five binaries and SHA256SUMS (gh release view v2.128.0 --json assets); the release-binaries run for v2.128.0 concluded success. Write each check with its command and output to docs/history/release-2-128-0/reports/rel21280-1c.md and commit it with the trailer cell: rel21280-1c. Bee commands you may run: bee herding notify; never bee dispatch.",
    "verify": "gh release view v2.128.0 --json assets --jq '.assets | length'",
    "must_haves": {
      "truths": [
        "the report shows each of the four checks with its command and output"
      ],
      "prohibitions": [
        "No edit outside the report file"
      ]
    },
    "behavior_change": false
  }
]
```

## Role assignments

```json
{
  "schema_version": "1.0",
  "runtime": "claude",
  "roster_sha256": "d4e696dbde7989d6388dacce3fd7057cb3a6935b46024b79698596a46f6f41d3",
  "stages": [
    {"stage":"deployment","classification":"required","role":"deploy","reason":"This lane exists to publish 2.128.0; the deploy role owns the release permit."},
    {"stage":"planning","classification":"not-applicable","role":"plan","reason":"The plan is this one page and needs no planning dispatch."},
    {"stage":"implementation","classification":"required","role":"code","reason":"rel21280-0 tightens the not_canonical knowledge ratchet baseline from 67 to 66; the release suite went red on it."},
    {"stage":"test-and-live-proof","classification":"required","role":"test","reason":"rel21280-1c reads the published release independently of the deploy cell."},
    {"stage":"documentation-and-capture","classification":"not-applicable","role":"docs","reason":"No documentation changes ride this release."},
    {"stage":"read-only-gather","classification":"not-applicable","role":"read","reason":"Nothing to survey; the preconditions are the script's own."},
    {"stage":"fact-extraction","classification":"not-applicable","role":"extraction","reason":"No narrow fact lookup is needed."},
    {"stage":"generation-fallback","classification":"not-applicable","role":"generation","reason":"Every job here has a specific role."},
    {"stage":"independent-review","classification":"not-applicable","role":"review","reason":"Independent review stays user-invoked and was not requested."},
    {"stage":"generic-advisor","classification":"not-applicable","role":"advisor","reason":"No high-risk consult is owed for a publish."},
    {"stage":"supervision","classification":"not-applicable","role":"supervisor","reason":"No unattended loop runs here."},
    {"stage":"blind-lane-1","classification":"not-applicable","role":"lane-1","reason":"No competing designs; there is one sanctioned command."},
    {"stage":"blind-lane-2","classification":"not-applicable","role":"lane-2","reason":"No competing designs."},
    {"stage":"blind-lane-3","classification":"not-applicable","role":"lane-3","reason":"No competing designs."},
    {"stage":"design-ui","classification":"not-applicable","role":"design","reason":"No rendered UI changes ride this release."},
    {"stage":"hat-facts-gaps","classification":"not-applicable","role":"hat-facts-gaps","reason":"Tiny lane: no hat wave."},
    {"stage":"hat-risks","classification":"not-applicable","role":"hat-risks","reason":"Tiny lane: no hat wave."},
    {"stage":"hat-value","classification":"not-applicable","role":"hat-value","reason":"Tiny lane: no hat wave."},
    {"stage":"hat-alternatives","classification":"not-applicable","role":"hat-alternatives","reason":"Tiny lane: no hat wave."},
    {"stage":"hat-user-impact","classification":"not-applicable","role":"hat-user-impact","reason":"Tiny lane: no hat wave."},
    {"stage":"writing","classification":"not-applicable","role":"writer","reason":"No prose is written for this release."}
  ]
}
```

## Proof

- The script's final `OK` line, with the tag pushed, `release-binaries` green and
  the published release carrying the binaries and `SHA256SUMS`.
