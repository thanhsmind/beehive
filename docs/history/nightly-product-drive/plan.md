---
artifact_contract: bee-plan/v2
mode: small
---

# nightly-product-drive — plan

## Summary
Take the full product drive out of the host deploy that bee-deploying
writes, and run it each evening from a scheduled script. Decisions:
docs/history/nightly-product-drive/CONTEXT.md (D1-D7).

## Shape
Four cells, one slice, disjoint files. npd-1 and npd-4 are docs; npd-2
is code; npd-3 is the separate tester for npd-2 and also drives the
nightly script template from npd-1 as a real program. npd-1, npd-2 and
npd-4 run in parallel. npd-3 waits for npd-1 and npd-2.
Playbook: skills/bee-planning/playbooks/feature/feature.md.
architect skipped: one data shape (a log folder and a one-line status
file), no competing design.
tutorial skipped: no other code calls this feature.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The deploy template runs the drive before going live | read | skills/bee-deploying/references/deploy.sh.template:61 | bash "${CONTROLS[0]}" drive --full \|\| rc=$? |
| 2 | Replay adds the drive step back | read | skills/bee-deploying/SKILL.md:35 | 2. Check that the record and `scripts/deploy.sh` both carry the product |
| 3 | Onboard pushes the deploy notice | read | packages/bee-rs/crates/bee/src/onboard/notices.rs:500 | if deploy_drives_no_product(repo_root) { |
| 4 | Host logs are ignored by git | read | .gitignore:5 | .bee/logs/ |

## Role assignments

```json
{
  "schema_version": "1.0",
  "runtime": "claude",
  "roster_sha256": "d4e696dbde7989d6388dacce3fd7057cb3a6935b46024b79698596a46f6f41d3",
  "stages": [
    {"stage": "implementation", "classification": "required", "role": "code", "reason": "npd-2 removes the onboard notice in Rust."},
    {"stage": "test-and-live-proof", "classification": "required", "role": "test", "reason": "npd-3 is the separate tester for npd-2 and drives the nightly script."},
    {"stage": "documentation-and-capture", "classification": "required", "role": "docs", "reason": "npd-1 rewrites the deploy skill and templates; npd-4 syncs knowledge and the verify skills."},
    {"stage": "planning", "classification": "not-applicable", "role": "plan", "reason": "The leader wrote this plan."},
    {"stage": "deployment", "classification": "not-applicable", "role": "deploy", "reason": "A release is a separate user ask."},
    {"stage": "read-only-gather", "classification": "not-applicable", "role": "read", "reason": "The leader read every changed file during exploring."},
    {"stage": "fact-extraction", "classification": "not-applicable", "role": "extraction", "reason": "Discovery is done."},
    {"stage": "generation-fallback", "classification": "not-applicable", "role": "generation", "reason": "Every job has a specific role."},
    {"stage": "independent-review", "classification": "not-applicable", "role": "review", "reason": "Review is user-invoked."},
    {"stage": "generic-advisor", "classification": "not-applicable", "role": "advisor", "reason": "Small lane: no consult."},
    {"stage": "supervision", "classification": "not-applicable", "role": "supervisor", "reason": "No unattended loop runs here."},
    {"stage": "blind-lane-1", "classification": "not-applicable", "role": "lane-1", "reason": "One shape."},
    {"stage": "blind-lane-2", "classification": "not-applicable", "role": "lane-2", "reason": "One shape."},
    {"stage": "blind-lane-3", "classification": "not-applicable", "role": "lane-3", "reason": "One shape."},
    {"stage": "hat-facts-gaps", "classification": "not-applicable", "role": "hat-facts-gaps", "reason": "Small lane: no hat wave."},
    {"stage": "hat-risks", "classification": "not-applicable", "role": "hat-risks", "reason": "Small lane: no hat wave."},
    {"stage": "hat-value", "classification": "not-applicable", "role": "hat-value", "reason": "Small lane: no hat wave."},
    {"stage": "hat-alternatives", "classification": "not-applicable", "role": "hat-alternatives", "reason": "Small lane: no hat wave."},
    {"stage": "hat-user-impact", "classification": "not-applicable", "role": "hat-user-impact", "reason": "Small lane: no hat wave."},
    {"stage": "design", "classification": "not-applicable", "role": "design", "reason": "No rendered UI changes."},
    {"stage": "writing", "classification": "not-applicable", "role": "writer", "reason": "Docs cells use the docs role."}
  ]
}
```

## Cells — current slice (preview)

```json
[
  {
    "id": "npd-1",
    "feature": "nightly-product-drive",
    "lane": "small",
    "role": "docs",
    "slice": 1,
    "title": "Take the product drive out of the deploy templates and add a nightly drive script",
    "action": "Apply docs/history/nightly-product-drive/CONTEXT.md D1-D5 to the bee-deploying skill, in ASD-STE100 English. (1) skills/bee-deploying/references/DEPLOY.template.md: remove the drive row 3 and the paragraph about it; renumber the rows; add a short '## Nightly drive' section that names scripts/nightly-drive.sh, the 22:00 schedule and .bee/logs/nightly-drive/latest. (2) skills/bee-deploying/references/deploy.sh.template: remove the '== product drive' block, SKIP_DRIVE and --skip-product-drive from usage and parsing; before the first live step add a block that prints the line in .bee/logs/nightly-drive/latest prefixed with 'last nightly drive: ' when that file exists, and continues in every case (D4). (3) New skills/bee-deploying/references/nightly-drive.sh.template: a complete bash script with no placeholders, set -euo pipefail, cd to the repo root with git rev-parse --show-toplevel, LOG_DIR=.bee/logs/nightly-drive, mkdir -p; collect .bee/verify/verify-app/control-* files; with zero or more than one, write '<stamp> FAIL <reason>' to LOG_DIR/latest, print the reason to stderr and exit 1; otherwise run bash <control> drive --full with stdout and stderr into LOG_DIR/<stamp>.log, where stamp is date -u +%Y%m%dT%H%M%SZ; write '<stamp> ok <log path>' on exit 0, '<stamp> FAIL exit <rc> <log path>' otherwise, to LOG_DIR/latest; exit with the drive exit code (D2, D7). (4) skills/bee-deploying/SKILL.md: replace Replay step 2 with D5 (remove the drive step from the record and the script when present and report the edit; a project release script or deploy skill is told and asked, never edited; offer the nightly script and schedule); B4 writes scripts/nightly-drive.sh from the new template and the record row text no longer names a drive before LIVE; add a 'Nightly drive' subsection that gives the systemd user unit pair (bee-nightly-drive.service with WorkingDirectory=<repo> and ExecStart=/usr/bin/env bash scripts/nightly-drive.sh; bee-nightly-drive.timer with OnCalendar=*-*-* 22:00:00 and Persistent=true; enable with systemctl --user enable --now bee-nightly-drive.timer) and the crontab line '0 22 * * * cd <repo> && bash scripts/nightly-drive.sh' for other systems; installing it waits for an explicit yes (D3); in Hard rules replace the --skip-product-drive rule with that schedule rule. Do not touch other skills.",
    "verify": "bash -n skills/bee-deploying/references/nightly-drive.sh.template",
    "files": [
      "skills/bee-deploying/SKILL.md",
      "skills/bee-deploying/references/DEPLOY.template.md",
      "skills/bee-deploying/references/deploy.sh.template",
      "skills/bee-deploying/references/nightly-drive.sh.template"
    ],
    "read_first": [
      "docs/history/nightly-product-drive/CONTEXT.md"
    ],
    "affects_skills": ["bee-deploying"],
    "affects_specs": [],
    "deps": [],
    "decisions": [],
    "must_haves": {
      "why": "The full drive before each deploy makes every deploy slow; the owner runs it each evening instead.",
      "out_of_scope": [
        "scripts/release.sh and its control-bee smoke",
        "The control script exit code contract"
      ],
      "truths": [
        "No bee-deploying file runs drive --full before a LIVE step",
        "The nightly script template runs drive --full and writes .bee/logs/nightly-drive/latest",
        "Replay removes an old drive step instead of adding it"
      ],
      "prohibitions": [
        "No code comments in the script templates other than the #! line"
      ]
    }
  },
  {
    "id": "npd-2",
    "feature": "nightly-product-drive",
    "lane": "small",
    "role": "code",
    "slice": 1,
    "title": "Remove the onboard notice that a deploy drives no product",
    "action": "Apply docs/history/nightly-product-drive/CONTEXT.md D6. In packages/bee-rs/crates/bee/src/onboard/notices.rs remove the deploy_drives_no_product call near line 500, the deploy_drives_no_product function, the DEPLOY_DRIVES_NO_PRODUCT_NOTICE import, and every test whose name starts with deploy_verify plus its helpers deploy_verify_repo and deploy_verify_count. In packages/bee-rs/crates/bee/src/onboard/templates.rs remove DEPLOY_DRIVES_NO_PRODUCT_NOTICE. Keep the design offer and every other notice in its place and order. Run rg for DEPLOY_DRIVES_NO_PRODUCT_NOTICE and deploy_drives_no_product across packages/ and fix any other user. Make clippy -D warnings clean.",
    "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee onboard::notices",
    "judge_obligation_ack": "npd-3 is a separate dispatched tester that drives the real bee onboard binary",
    "files": [
      "packages/bee-rs/crates/bee/src/onboard/notices.rs",
      "packages/bee-rs/crates/bee/src/onboard/templates.rs"
    ],
    "read_first": [
      "docs/history/nightly-product-drive/CONTEXT.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "deps": [],
    "decisions": [],
    "must_haves": {
      "why": "A deploy without the product drive is now the correct shape, so onboard must not ask for the drive.",
      "out_of_scope": [
        "Other onboard notices"
      ],
      "truths": [
        "The bee source has no DEPLOY_DRIVES_NO_PRODUCT_NOTICE and no deploy_drives_no_product",
        "The onboard notices tests pass"
      ],
      "prohibitions": [
        "No code comments"
      ]
    }
  },
  {
    "id": "npd-3",
    "feature": "nightly-product-drive",
    "lane": "small",
    "role": "test",
    "slice": 1,
    "title": "Prove the nightly drive script and the onboard silence through real programs",
    "action": "Independent tester for npd-2 and the npd-1 nightly script; share no context with their authors. Read docs/history/nightly-product-drive/CONTEXT.md D2, D6, D7 and the npd-1 and npd-2 diffs. Add packages/bee-rs/crates/bee/tests/nightly_drive.rs. (1) For skills/bee-deploying/references/nightly-drive.sh.template: in a temp git repo (git init), copy the template to scripts/nightly-drive.sh and run it with bash in four cases: a control script .bee/verify/verify-app/control-x that exits 0 -> script exits 0, .bee/logs/nightly-drive/latest has one line with ' ok ', and the named log file exists and holds the control output; control exits 1 -> script exits 1 and latest has 'FAIL'; no control script -> exit 1 and latest has 'FAIL'; two control scripts -> exit 1 and latest has 'FAIL'. (2) Run the built bee binary (env!(\"CARGO_BIN_EXE_bee\")) as bee onboard in a temp git repo with docs/DEPLOY.md that does not name .bee/verify/verify-app/, following an existing onboard integration test pattern in that directory, and assert stdout and stderr do not contain 'deploy goes live without driving the product'. (3) Run rg -n \"drive --full\" over docs/knowledge skills/bee-verifying skills/bee-verify-upkeep skills/bee-deploying and report any line that still says a deploy runs the drive before going live. Fix nothing in src, skills or docs; report a defect instead.",
    "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test nightly_drive",
    "files": [
      "packages/bee-rs/crates/bee/tests/nightly_drive.rs"
    ],
    "read_first": [
      "docs/history/nightly-product-drive/CONTEXT.md",
      "skills/bee-deploying/references/nightly-drive.sh.template"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "deps": ["npd-1", "npd-2", "npd-4"],
    "decisions": [],
    "must_haves": {
      "why": "A code cell never certifies itself, and the nightly script is a program the owner runs unattended.",
      "out_of_scope": [
        "Editing notices.rs or the skill templates"
      ],
      "truths": [
        "The test runs the real nightly script and fails when latest is not written",
        "The test runs the real bee onboard and fails if the old deploy notice comes back"
      ],
      "prohibitions": [
        "No code comments"
      ]
    }
  },
  {
    "id": "npd-4",
    "feature": "nightly-product-drive",
    "lane": "small",
    "role": "docs",
    "slice": 1,
    "title": "Sync knowledge and the verify skills to the nightly drive",
    "action": "Apply docs/history/nightly-product-drive/CONTEXT.md D1-D7 in ASD-STE100 English. (1) docs/knowledge/areas/onboarding/host-project-artifacts.md section near line 350: rewrite its Read-when line and body so the deploy templates carry no drive step, scripts/nightly-drive.sh runs drive --full each evening and writes .bee/logs/nightly-drive/latest, the deploy prints that line and continues, replay removes an old drive step, and onboard has no deploy notice; cite 'nightly-product-drive D1' to D7 one id per citation on a single line; add docs/history/nightly-product-drive/CONTEXT.md to sources and the ids to bee.decisions front matter. (2) docs/knowledge/areas/verify-pipeline/overview.md lines 72 and 81: the host full drive runs from the nightly script, not before a deploy; same citation rules; anchors list gains skills/bee-deploying/references/nightly-drive.sh.template. (3) skills/bee-verifying/SKILL.md near line 157 and skills/bee-verify-upkeep/SKILL.md near line 120: the reader of the drive --full exit code is the nightly drive script, not a deploy script. Do not rewrite other sections.",
    "verify": ".bee/bin/bee knowledge check",
    "files": [
      "docs/knowledge/areas/onboarding/host-project-artifacts.md",
      "docs/knowledge/areas/verify-pipeline/overview.md",
      "skills/bee-verifying/SKILL.md",
      "skills/bee-verify-upkeep/SKILL.md"
    ],
    "read_first": [
      "docs/history/nightly-product-drive/CONTEXT.md"
    ],
    "affects_skills": ["bee-verifying", "bee-verify-upkeep"],
    "affects_specs": [],
    "deps": [],
    "decisions": [],
    "must_haves": {
      "why": "Knowledge and the verify skills still say a deploy runs the full drive.",
      "out_of_scope": [
        "Other knowledge concepts"
      ],
      "truths": [
        "No knowledge concept or verify skill says a deploy runs drive --full before going live",
        "The concepts cite nightly-product-drive decisions"
      ],
      "prohibitions": [
        "No text outside ASD-STE100 style"
      ]
    }
  }
]
```
