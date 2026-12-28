---
artifact_contract: bee-plan/v2
mode: small
---

# Plan: Release 2.141.0

## Summary

Publish 2.141.0 from `main`. One command does the whole release; this plan exists
so the deployment stage has an approved role plan to authorize against.

Mode: `small` — 0 risk flags: none (two plugin manifests move, and a separate checker reads the published release)
Why this is the least workflow that protects the work: no source changes, one
sanctioned script, and a permit that is validated before a single byte moves.

Playbook: `skills/bee-planning/playbooks/release.md`, situation `skills/bee-planning/playbooks/release/release.md` (the release class's one situation).

## Requirements (from CONTEXT.md)

- D1 (`bd605a12-eeec-4a90-b0f5-11e464f849ef`), C1 (`aff6f945`): the release runs only through `scripts/release.sh` under an
  authorized deployment dispatch, and is done only when that script prints its
  final `OK`.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | A deployment stage needs an approved v2 role plan, as the 2.99.0 lane had | read | docs/history/release-2-99-0/plan.md:69 | `## Role assignments` |
| 2 | The script spends the permit through one guarded call | read | scripts/release.sh:190 | `"$BEE_BIN" dispatch authorize --id "$BEE_DISPATCH_ID" --release-version "$AUTH_VERSION" \` |
| 3 | The version moves from the released 2.140.0 | ran | `rg -n '"version"' .claude-plugin/plugin.json` | `"version": "2.140.0",` |
| 4 | The work this release ships is on main | ran | `git log --oneline --merges v2.140.0..HEAD` | `2d889d549 Merge worktree two-stops (branch wt/two-stops) via bee worktree merge` |

## Cells (current slice)

```json
[
  {
    "id": "rel21410-1",
    "feature": "release-2-141-0",
    "title": "Publish release 2.141.0 through the sanctioned script",
    "lane": "small",
    "role": "deploy",
    "deps": [],
    "decisions": [
      "bd605a12-eeec-4a90-b0f5-11e464f849ef"
    ],
    "files": [
      ".claude-plugin/plugin.json",
      ".codex-plugin/plugin.json",
      "docs/history/codex-harness-hardening/release-manifest.json"
    ],
    "read_first": [
      "docs/history/release-2-141-0/CONTEXT.md",
      "scripts/release.sh"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Run `scripts/release.sh 2.141.0 --wait-ci` one time with BEE_DISPATCH_ID set to the id of your deployment dispatch. Do not set CARGO_TARGET_DIR and do not set VERIFY_HOME: the script puts the smoke folder in the workspace. No other cargo build may run at the same time. The script warns about risky code with no deep run and goes on; that warning is expected. It bumps both plugin manifests, runs the regen chain, runs the affected tests and the live smoke, makes the release commit, pushes main, waits until CI and Windows are green on that commit, and only then tags v2.141.0, pushes the tag and waits for the publish job. It does not wait for macOS. Never walk those steps by hand. When the script ends red, change nothing and report its last lines. The regen obligation on .claude-plugin/plugin.json is discharged inside the script's own regen chain, which is why the release manifest rides this cell's files.",
    "verify": "bash scripts/release.sh 2.141.0 --wait-ci && bee dev release-manifest --check",
    "must_haves": {
      "truths": [
        "both plugin manifests report 2.141.0",
        "tag v2.141.0 exists locally and on the remote",
        "the GitHub release for v2.141.0 is public and carries the Linux and Windows files and SHA256SUMS",
        "CI and Windows were green on the release commit before the tag was made",
        "the script printed its final OK line"
      ],
      "artifacts": [
        {
          "path": ".claude-plugin/plugin.json",
          "substantive": "version 2.141.0"
        },
        {
          "path": ".codex-plugin/plugin.json",
          "substantive": "version 2.141.0"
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
    "id": "rel21410-1c",
    "feature": "release-2-141-0",
    "title": "Check the published 2.141.0 release",
    "lane": "small",
    "role": "test",
    "deps": [
      "rel21410-1"
    ],
    "decisions": [
      "bd605a12-eeec-4a90-b0f5-11e464f849ef",
      "aff6f945-302a-4b86-b51e-befcc3698824"
    ],
    "files": [
      "docs/history/release-2-141-0/reports/rel21410-1c.md"
    ],
    "read_first": [
      "docs/history/release-2-141-0/CONTEXT.md",
      "docs/history/release-2-141-0/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Check the release independently, read-only: (1) both plugin manifests on main report 2.141.0; (2) tag v2.141.0 exists locally and on origin at the same commit (git ls-remote --tags origin v2.141.0); (3) the GitHub release v2.141.0 is public, is Latest, and lists bee-x86_64-unknown-linux-gnu, bee-aarch64-unknown-linux-gnu, bee-x86_64-pc-windows-msvc.exe and SHA256SUMS (gh release view v2.141.0 --json isDraft,assets and gh release view --json tagName); (4) download SHA256SUMS and the Linux x86_64 file into .bee/tmp/rel21410-check, compare the sha256, and run the file with --version; (5) name each macOS file and its .sha256 file as there or not there yet; (6) name each run of CI, Windows, Release binaries and CI result for the tag with its status and conclusion, and list open verify-red issues. CI and Windows of the push to main on the release commit must be green and must have ended before the Release binaries run was created (compare updatedAt and createdAt of gh run list). A macOS run that is not finished is written as not finished, never as passed, and does not fail this cell. Write each check with its command and output to docs/history/release-2-141-0/reports/rel21410-1c.md and commit it with the trailer cell: rel21410-1c. Do not push. Bee commands you may run: bee herding notify; never bee dispatch.",
    "verify": "gh release view v2.141.0 --json assets --jq '.assets | length'",
    "must_haves": {
      "truths": [
        "the report shows each of the six checks with its command and output"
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
    {"stage":"deployment","classification":"required","role":"deploy","reason":"This lane exists to publish 2.141.0; the deploy role owns the release permit."},
    {"stage":"planning","classification":"not-applicable","role":"plan","reason":"The plan is this one page and needs no planning dispatch."},
    {"stage":"implementation","classification":"not-applicable","role":"code","reason":"No source changes ride this release."},
    {"stage":"test-and-live-proof","classification":"required","role":"test","reason":"rel21410-1c reads the published release independently of the deploy cell."},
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

- The script's final `OK` line, with the tag pushed and the published release
  carrying the Linux and Windows files and `SHA256SUMS`. The line gives the CI state
  as it is; a run that is not finished is not a pass.
