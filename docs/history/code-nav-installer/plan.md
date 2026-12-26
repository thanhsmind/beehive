---
artifact_contract: bee-plan/v2
mode: high-risk
---

# Plan: The installer sets up the SWELSP backend

## Summary

The owner runs the standard install command, and `bee nav` has a backend that works. The function stays off until the owner turns it on. When the setup is not possible, bee is installed and the text says why.

Mode: `high-risk` — 3 risk flags: external-systems, public-contracts, covered-contract-change.
Why this is the least workflow that protects the work: the step downloads programs and writes a file that decides which programs run, so a second person proves it.
Playbook: skills/bee-planning/playbooks/feature/feature.md.
architect skipped: the config contract of v3.5 fixes the result, and one program holds the step.
tutorial skipped: the owner page docs/handbook/code-navigation.md is the page of the caller.

## Requirements (from CONTEXT.md)

- D1: see CONTEXT.md. Cells: cni-1, cni-2
- D2: see CONTEXT.md. Cells: cni-1, cni-2
- D3: see CONTEXT.md. Cells: cni-1, cni-2
- D4: see CONTEXT.md. Cells: cni-1, cni-2
- D5: see CONTEXT.md. Cells: cni-1, cni-2
- D6: see CONTEXT.md. Cells: cni-1, cni-2
- D7: see CONTEXT.md. Cells: cni-1, cni-2
- D8: see CONTEXT.md. Cells: cni-1, cni-2
- D9: see CONTEXT.md. Cells: cni-1, cni-2
- D10: see CONTEXT.md. Cells: cni-1, cni-2
- D11: see CONTEXT.md. Cells: cni-1, cni-2
- D12: see CONTEXT.md. Cells: cni-1, cni-2
- D13: see CONTEXT.md. Cells: cni-1, cni-2
- D14: see CONTEXT.md. Cells: cni-1, cni-2
- D15: see CONTEXT.md. Cells: cni-1, cni-2

## Load-bearing claims

A `read` row quotes the line at its anchor.

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The global layer is a file of the user, outside the project. | read | packages/bee-rs/crates/bee/src/config_layers.rs:19 | Layer::Global => global_dir.map(|dir| dir.join("config.json")), |
| 2 | Bee has one list of the signs of an agent session. | read | packages/bee-rs/crates/bee/src/verbs/team_profiles.rs:20 | pub(crate) const AGENT_ENV_VARS: [&str; 8] = [ |

## Discovery

- All locked packages have a wheel for Linux (glibc) and macOS on Python 3.12 and 3.13, except `proxy-tools`, which is source only. On Python 3.14 `pyyaml` 6.0.2 is also source only. On musl `psutil` is source only.
- pip cannot check a hash for a git address, so the two git packages are a second pip call with no dependencies.

## Approach

`install.sh` finds a Python and starts one program that does the rest. Rejected: a verb of bee that writes the global config, because an agent then has a new way around the write guard. Shell only, because it has no safe way to change JSON. The install script of SWELSP, because it writes in a project.

## Waves

cni-1, then cni-2.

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
   "reason": "cni-1"
  },
  {
   "stage": "no-read",
   "classification": "not-applicable",
   "role": "read",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "independent-test",
   "classification": "required",
   "role": "test",
   "reason": "cni-2 before the code is seen, cni-2 after it"
  },
  {
   "stage": "agent-prompts",
   "classification": "required",
   "role": "docs",
   "reason": "cni-2"
  },
  {
   "stage": "no-deploy",
   "classification": "not-applicable",
   "role": "deploy",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-plan",
   "classification": "not-applicable",
   "role": "plan",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-extraction",
   "classification": "not-applicable",
   "role": "extraction",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-generation",
   "classification": "not-applicable",
   "role": "generation",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-review",
   "classification": "not-applicable",
   "role": "review",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "advisor-check",
   "classification": "required",
   "role": "advisor",
   "reason": "One read-only consult on the contract before the build"
  },
  {
   "stage": "no-supervisor",
   "classification": "not-applicable",
   "role": "supervisor",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-lane-1",
   "classification": "not-applicable",
   "role": "lane-1",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-lane-2",
   "classification": "not-applicable",
   "role": "lane-2",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-lane-3",
   "classification": "not-applicable",
   "role": "lane-3",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-facts-gaps",
   "classification": "not-applicable",
   "role": "hat-facts-gaps",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-risks",
   "classification": "not-applicable",
   "role": "hat-risks",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-value",
   "classification": "not-applicable",
   "role": "hat-value",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-alternatives",
   "classification": "not-applicable",
   "role": "hat-alternatives",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-user-impact",
   "classification": "not-applicable",
   "role": "hat-user-impact",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-design",
   "classification": "not-applicable",
   "role": "design",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-writer",
   "classification": "not-applicable",
   "role": "writer",
   "reason": "No job of this feature needs this role."
  }
 ]
}
```

## Risk map

| Component | Risk | Lands in | Proof |
|---|---|---|---|
| A program or a pin from the project | HIGH | cni-1 | cni-2 with a hostile project |
| A config of the owner that changes | HIGH | cni-1 | cni-2 compares bytes |
| A build that stops and breaks the backend in use | HIGH | cni-1 | cni-2 stops a build |

## Shape

One slice.

## Cells — current slice (preview)

| id | title | files | deps | you see | proof |
|---|---|---|---|---|---|
| cni-1 | Set up the SWELSP backend in the standard install command | scripts/code-nav/setup.py, scripts/code-nav/build.txt, scripts/code-nav/requirements.txt | — | A first install in an isolated home builds the pinned backend, a real bee nav question gets the state ok, and code_nav.backend is in the global config of that home | core case and real run |
| cni-2 | Prove the setup of the backend by the installer with fakes and with the real SWELSP | .bee/verify/core/cases/K5-code-nav.py, .bee/verify/core/README-install-and-gates.md, .bee/tmp/cni/* | cni-1 | Each scenario of the action has pass, fail or not_run with evidence | core case and real run |

```json
[
 {
  "id": "cni-1",
  "feature": "code-nav-installer",
  "title": "Set up the SWELSP backend in the standard install command",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [],
  "decisions": [
   "D1",
   "D2",
   "D3",
   "D4",
   "D5",
   "D6",
   "D7",
   "D8",
   "D9",
   "D10",
   "D11",
   "D12",
   "D13",
   "D14",
   "D15"
  ],
  "files": [
   "scripts/code-nav/setup.py",
   "scripts/code-nav/build.txt",
   "scripts/code-nav/requirements.txt",
   "scripts/code-nav/gopls-modules.txt",
   "scripts/code-nav/rust-analyzer.txt",
   "scripts/code-nav/package.json",
   "scripts/code-nav/package-lock.json",
   "scripts/install.sh",
   "scripts/install.ps1",
   "packages/bee-rs/crates/bee/src/devtools/release_manifest.rs",
   "docs/history/codex-harness-hardening/release-manifest.json",
   ".bee/verify/core/cases/K5_host.py",
   "INSTALL.md",
   "docs/handbook/code-navigation.md",
   "docs/knowledge/areas/onboarding/installer-entrypoints-and-source-staging.md"
  ],
  "read_first": [
   "docs/history/code-nav-installer/CONTEXT.md",
   "scripts/install.sh",
   "packages/bee-rs/crates/bee/src/verbs/nav/config.rs",
   "packages/bee-rs/crates/bee/src/verbs/nav/model.rs",
   "docs/handbook/code-navigation.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-boundary-discipline",
   "bee-principle-make-operations-idempotent"
  ],
  "action": "Read the brief .bee/tmp/cni/brief.md in full: it has the exact design, the order of the steps, the messages and the prepared lock files. Build scripts/code-nav/setup.py (standard library only), the lock files, the call in scripts/install.sh with --no-code-nav and --code-nav-dir, the -NoCodeNav switch in scripts/install.ps1, and the texts. It sets up TypeScript and JavaScript, Python, Rust and Go, each one alone. Prove it with one real install in an isolated home below .bee/tmp/cni/live. Write no comment in new code. Never delete a folder tree in a script. Never touch the real home, the real global config, sudo or /opt.",
  "must_haves": {
   "why": "An owner must run a second set of commands by hand before bee nav can work.",
   "out_of_scope": [
    "the runtime of bee nav",
    "code_nav.mode",
    "a release"
   ],
   "truths": [
    "A first install in an isolated home builds the pinned backend, a real bee nav question gets the state ok, and code_nav.backend is in the global config of that home",
    "A second install changes no file of the backend and does not change the config",
    "A backend that the owner named is never changed",
    "A failure, an agent session, no network and --no-code-nav each leave bee installed with exit code 0, no backend key and a text that says how to try again",
    "code_nav.mode is never written",
    "A config with only the four TypeScript keys keeps their bytes and gains the keys of the languages that this bee names",
    "An absent Rust or Go toolchain stops only that language and the text names it"
   ],
   "artifacts": [
    {
     "path": "scripts/code-nav/setup.py",
     "substantive": "the whole step, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D15"
   ],
   "prohibitions": [
    "No install or download in bee, in bee onboard or in a hook",
    "No fixed account name, /opt or sudo",
    "No code comment"
   ],
   "open_choices": []
  },
  "regen_obligation_ack": "wave-barrier",
  "verify": "bash .bee/verify/core/run-core --build --only K5-installer --out .bee/tmp/cni/core-1",
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": true
  }
 },
 {
  "id": "cni-2",
  "feature": "code-nav-installer",
  "title": "Prove the setup of the backend by the installer with fakes and with the real SWELSP",
  "lane": "high-risk",
  "role": "test",
  "status": "open",
  "deps": [
   "cni-1"
  ],
  "decisions": [
   "D1",
   "D2",
   "D3",
   "D4",
   "D5",
   "D6",
   "D7",
   "D8",
   "D9",
   "D10",
   "D11",
   "D12",
   "D13",
   "D14",
   "D15"
  ],
  "files": [
   ".bee/verify/core/cases/K5-code-nav.py",
   ".bee/verify/core/README-install-and-gates.md",
   ".bee/tmp/cni/*"
  ],
  "read_first": [
   "docs/history/code-nav-installer/CONTEXT.md",
   ".bee/verify/core/README-install-and-gates.md",
   ".bee/verify/core/cases/K5_host.py"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "On the committed candidate, write the core case K5-code-nav from CONTEXT.md: a fake bee that names five languages, and fakes for python packages, npm, git, go and rustc, no network. Cover a new install, an upgrade, a second run, an existing backend of the owner, a broken backend of the owner, a build that stops and continues, no network, --no-code-nav, --dry-run, an agent session, a python or node inside the project, a project of files that try to choose a program, an upgrade from a backend with only the four TypeScript keys, an absent rustc or go, a wrong checksum of rust-analyzer, a language whose question fails, a config that is not JSON, a config behind a link, and other keys that stay. Then run the real install in an isolated home, with the real builders of rust-analyzer and gopls, and let the candidate bee answer capabilities, overview and references with the real SWELSP, then stop it. Try to break D2, D4, D8 and D10 with your own cases. Run bee verify affected. Report each fault; do not repair product code. Write no comment in code. Never delete a folder tree in a script. Never touch the real home, the real global config, sudo or /opt.",
  "must_haves": {
   "why": "A claim of the writer is not a proof.",
   "out_of_scope": [
    "product code"
   ],
   "truths": [
    "Each scenario of the action has pass, fail or not_run with evidence",
    "The real SWELSP answers the candidate bee from the installed backend"
   ],
   "artifacts": [
    {
     "path": ".bee/verify/core/cases/K5-code-nav.py",
     "substantive": "the scenarios, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D15"
   ],
   "prohibitions": [
    "No product code",
    "No code comment"
   ],
   "open_choices": []
  },
  "verify": "bash .bee/verify/core/run-core --build --only K5-code-nav,K5-installer --out .bee/tmp/cni/core-2",
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": false
  }
 }
]
```
