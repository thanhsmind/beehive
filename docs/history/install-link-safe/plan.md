---
artifact_contract: bee-plan/v2
mode: small
---

# Plan: install-link-safe

## Summary

Both installers put the binary in place with a copy and a rename, so a linked `.bee/bin/bee` is replaced and never written through.

Mode: `small` — 0 risk flags: none
Playbook: skills/bee-planning/playbooks/bugfix/bug-fix.md
Why this is the least workflow that protects the work: two scripts change by a few lines, and a second worker checks them.

## Requirements (from CONTEXT.md)

- D1 (`ded175e8-25d5-4d80-b8a1-438ec15c4418`)

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | install.sh writes direct to the final name | read | scripts/install.sh:770 | `cp "$BEE_BIN" "$TARGET_DIR/.bee/bin/$HOST_BEE_NAME"` |
| 2 | install.ps1 writes direct to the final name | read | scripts/install.ps1:637 | `Copy-Item $beeBin (Join-Path $hostBinDir $hostBeeName) -Force` |
| 3 | A worktree gets a link to the binary of main | read | packages/bee-rs/crates/bee/src/verbs/worktree/registry.rs:889 | `std::os::unix::fs::symlink(src, dest)` |

## Cells — current slice (preview)

```json
[
  {
    "feature": "install-link-safe",
    "lane": "small",
    "decisions": [
      "ded175e8-25d5-4d80-b8a1-438ec15c4418"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test installer_contracts",
    "id": "ils-1",
    "title": "Replace a linked bee binary instead of writing through it",
    "role": "code",
    "deps": [],
    "files": [
      "scripts/install.sh",
      "scripts/install.ps1",
      "packages/bee-rs/crates/bee/tests/installer_contracts.rs"
    ],
    "read_first": [
      "docs/history/install-link-safe/CONTEXT.md",
      "scripts/install.sh",
      "scripts/install.ps1",
      "packages/bee-rs/crates/bee/tests/installer_contracts.rs"
    ],
    "action": "First add a unix test to installer_contracts.rs with the existing sandbox helpers (prepare_install_sh_sandbox, run_install_sh_args). The target host has .bee/bin/bee as a symlink to a file with known bytes outside the target. Run install.sh with --yes. Expect exit 0, the outside file with the same bytes, and .bee/bin/bee as a regular executable file with the bytes of the built bee. Run it and record that it is red because the outside file changed. Then fix scripts/install.sh at the line cp \"$BEE_BIN\" \"$TARGET_DIR/.bee/bin/$HOST_BEE_NAME\": copy to a new name in the same folder that has the process id in it, make it executable, then mv -f onto the final name. When a step fails, remove only that one new file by its explicit path and call fail with the same message as now. Do the same in scripts/install.ps1 at Copy-Item $beeBin with Copy-Item to a new name and Move-Item -Force. Keep install.ps1 pure ASCII. Add one contract test that reads install.ps1 and fails when Copy-Item writes direct to $hostBeeName. Keep all present tests green. Write no code comments. Never run an installer with a real checkout as the target; use only test sandboxes in a temp folder.",
    "must_haves": {
      "truths": [
        "install.sh leaves the file behind a linked .bee/bin/bee with the same bytes",
        "After the install the target has its own regular executable .bee/bin/bee",
        "install.ps1 copies to a new name and renames it into place"
      ],
      "prohibitions": [
        "No code comment",
        "No change to release.sh or a workflow file"
      ]
    },
    "behavior_change": true,
    "regen_obligation_ack": "wave-barrier"
  },
  {
    "feature": "install-link-safe",
    "lane": "small",
    "decisions": [
      "ded175e8-25d5-4d80-b8a1-438ec15c4418"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test installer_contracts",
    "id": "ils-2",
    "title": "Check the linked binary fix independently",
    "role": "test",
    "deps": [
      "ils-1"
    ],
    "files": [
      "packages/bee-rs/crates/bee/tests/installer_contracts.rs"
    ],
    "read_first": [
      "docs/history/install-link-safe/CONTEXT.md",
      "scripts/install.sh"
    ],
    "action": "You did not write the fix. Read CONTEXT.md, then the diff of ils-1. In throwaway folders, run scripts/install.sh from this branch on: a target with no .bee; a target with a regular .bee/bin/bee; a symlink to a file outside; a hard link to a file outside; a dangling symlink; a read-only .bee/bin folder. After each run compare the outside file, the exit code, the final file type and mode, and look for a left-over new file in .bee/bin. Then put the old cp line back in a scratch copy of the script and see the ils-1 test go red. Add only the missing tests: at least the hard link case. Report a contract gap as [BLOCKED] with the case; do not change product code. State that install.ps1 was not run. Write no code comments. Never run an installer with a real checkout as the target.",
    "must_haves": {
      "truths": [
        "A hard link to an outside file keeps the bytes of that file",
        "No new file stays in .bee/bin after a good install"
      ],
      "prohibitions": [
        "No product code change",
        "No code comment"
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
  {
   "stage": "deployment",
   "classification": "not-applicable",
   "role": "deploy",
   "reason": "A small installer fix does not need this stage."
  },
  {
   "stage": "planning",
   "classification": "not-applicable",
   "role": "plan",
   "reason": "A small installer fix does not need this stage."
  },
  {
   "stage": "implementation",
   "classification": "required",
   "role": "code",
   "reason": "ils-1 changes the installers and adds the failing test."
  },
  {
   "stage": "test-and-live-proof",
   "classification": "required",
   "role": "test",
   "reason": "ils-2 checks the fix with no shared context."
  },
  {
   "stage": "documentation-and-capture",
   "classification": "not-applicable",
   "role": "docs",
   "reason": "A small installer fix does not need this stage."
  },
  {
   "stage": "read-only-gather",
   "classification": "not-applicable",
   "role": "read",
   "reason": "A small installer fix does not need this stage."
  },
  {
   "stage": "fact-extraction",
   "classification": "not-applicable",
   "role": "extraction",
   "reason": "A small installer fix does not need this stage."
  },
  {
   "stage": "generation-fallback",
   "classification": "not-applicable",
   "role": "generation",
   "reason": "A small installer fix does not need this stage."
  },
  {
   "stage": "independent-review",
   "classification": "not-applicable",
   "role": "review",
   "reason": "A small installer fix does not need this stage."
  },
  {
   "stage": "generic-advisor",
   "classification": "not-applicable",
   "role": "advisor",
   "reason": "A small installer fix does not need this stage."
  },
  {
   "stage": "supervision",
   "classification": "not-applicable",
   "role": "supervisor",
   "reason": "A small installer fix does not need this stage."
  },
  {
   "stage": "blind-lane-1",
   "classification": "not-applicable",
   "role": "lane-1",
   "reason": "A small installer fix does not need this stage."
  },
  {
   "stage": "blind-lane-2",
   "classification": "not-applicable",
   "role": "lane-2",
   "reason": "A small installer fix does not need this stage."
  },
  {
   "stage": "blind-lane-3",
   "classification": "not-applicable",
   "role": "lane-3",
   "reason": "A small installer fix does not need this stage."
  },
  {
   "stage": "design-ui",
   "classification": "not-applicable",
   "role": "design",
   "reason": "A small installer fix does not need this stage."
  },
  {
   "stage": "hat-facts-gaps",
   "classification": "not-applicable",
   "role": "hat-facts-gaps",
   "reason": "A small installer fix does not need this stage."
  },
  {
   "stage": "hat-risks",
   "classification": "not-applicable",
   "role": "hat-risks",
   "reason": "A small installer fix does not need this stage."
  },
  {
   "stage": "hat-value",
   "classification": "not-applicable",
   "role": "hat-value",
   "reason": "A small installer fix does not need this stage."
  },
  {
   "stage": "hat-alternatives",
   "classification": "not-applicable",
   "role": "hat-alternatives",
   "reason": "A small installer fix does not need this stage."
  },
  {
   "stage": "hat-user-impact",
   "classification": "not-applicable",
   "role": "hat-user-impact",
   "reason": "A small installer fix does not need this stage."
  },
  {
   "stage": "writing",
   "classification": "not-applicable",
   "role": "writer",
   "reason": "A small installer fix does not need this stage."
  }
 ]
}
```

## Proof

- The new test is red on the old line and green on the new lines.
- `bee test` in the worktree is green.
- The leader refreshes the release manifest at the end with a binary built from this branch, because the installed 2.136.2 still expects the removed OpenCode folders.

## Not covered

- install.ps1 has a text test only. Its first real run is in Windows CI or on a Windows machine.
- A `.bee/bin` folder that is itself a link is not in scope; bee does not make one.
