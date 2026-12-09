---
artifact_contract: bee-plan/v2
mode: standard
---

# opencode-250-registry — plan

Source: CONTEXT.md in this folder. Playbook:
`skills/bee-planning/playbooks/bugfix/bug-fix.md`.

## Summary

Make the opencode tool-registry gate read the real opencode 2.5.0 binary
through a mise shim and a sh exec wrapper, teach it the 2.5.0 tool
registry, map the new shell-running `automation_create` tool, and name every
other new tool.

## Shape (standard lane, 4 cells, 3 waves)

- **o250-1 — resolver.** Walk PATH, step past a version-manager binary that
  cannot name opencode, follow a plain sh exec wrapper (CONTEXT.md D1).
- **o250-2 — 2.5.0 registry and mapping.** Marker-picked registry shape
  (D2), the `automation_create` shell mapping (D3), the discovery.md lines
  (D4). Depends on o250-1: same test file.
- **o250-3 — tester.** A separate worker adds the regression tests for D1,
  D2 and D3 and runs the gate on this machine's PATH.
- **o250-4 — knowledge.** Update the wrapper pattern and the hook-runtime
  concept.
- **o250-5 — ratchet fix.** Clear the two knowledge ratchet findings that
  o250-4 added (a relative concept path and a non-canonical frontmatter).
- **o250-6 — checker.** A separate worker runs the o250-5 checks.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The resolver canonicalizes the `command -v` answer and accepts any non-script file | read | packages/bee-rs/crates/bee/tests/opencode_plugin_contracts.rs:2070 | `let path = std::fs::canonicalize(&raw)` |
| 2 | The 2.x shape requires the schedule_create anchor | read | packages/bee-rs/crates/bee/tests/opencode_plugin_contracts.rs:2238 | `AdditionalToolAnchor { id: "schedule_create", anchor: "name:\"schedule_create\"" },` |
| 3 | The 2.x belt folds ids through TOOL_ID_2X before mapToolCall | read | .opencode/plugins/bee-guard.ts:569 | `const TOOL_ID_2X: Record<string, string> = { shell: "bash", patch: "apply_patch", subagent: "task" }` |
| 4 | automation create runs a fixed shell command | ran | grep -a -o "runs a fixed shell command" /usr/lib/opencode/opencode | `{ type: "shell", command } runs a fixed shell command.` |

## Role assignments

```json
{
  "schema_version": "1.0",
  "runtime": "claude",
  "roster_sha256": "d4e696dbde7989d6388dacce3fd7057cb3a6935b46024b79698596a46f6f41d3",
  "stages": [
    {"stage": "implementation", "classification": "required", "role": "code", "reason": "o250-1 and o250-2 change the test resolver, the registry shapes and the belt."},
    {"stage": "test-and-live-proof", "classification": "required", "role": "test", "reason": "o250-3 is the separate tester for o250-1 and o250-2."},
    {"stage": "documentation-and-capture", "classification": "required", "role": "docs", "reason": "o250-4 updates the knowledge concepts."},
    {"stage": "planning", "classification": "not-applicable", "role": "plan", "reason": "The leader wrote this plan."},
    {"stage": "deployment", "classification": "not-applicable", "role": "deploy", "reason": "The supervisor-small-model leader runs the release."},
    {"stage": "read-only-gather", "classification": "not-applicable", "role": "read", "reason": "The leader read the binary and the code during exploring."},
    {"stage": "fact-extraction", "classification": "not-applicable", "role": "extraction", "reason": "Discovery is done."},
    {"stage": "generation-fallback", "classification": "not-applicable", "role": "generation", "reason": "Every job has a specific role."},
    {"stage": "independent-review", "classification": "not-applicable", "role": "review", "reason": "Review is user-invoked."},
    {"stage": "generic-advisor", "classification": "not-applicable", "role": "advisor", "reason": "One clear shape: no consult."},
    {"stage": "supervision", "classification": "not-applicable", "role": "supervisor", "reason": "No unattended loop runs here."},
    {"stage": "blind-lane-1", "classification": "not-applicable", "role": "lane-1", "reason": "One shape."},
    {"stage": "blind-lane-2", "classification": "not-applicable", "role": "lane-2", "reason": "One shape."},
    {"stage": "blind-lane-3", "classification": "not-applicable", "role": "lane-3", "reason": "One shape."},
    {"stage": "hat-facts-gaps", "classification": "not-applicable", "role": "hat-facts-gaps", "reason": "Bugfix with a known cause: no hat wave."},
    {"stage": "hat-risks", "classification": "not-applicable", "role": "hat-risks", "reason": "Bugfix with a known cause: no hat wave."},
    {"stage": "hat-value", "classification": "not-applicable", "role": "hat-value", "reason": "Bugfix with a known cause: no hat wave."},
    {"stage": "hat-alternatives", "classification": "not-applicable", "role": "hat-alternatives", "reason": "Bugfix with a known cause: no hat wave."},
    {"stage": "hat-user-impact", "classification": "not-applicable", "role": "hat-user-impact", "reason": "Bugfix with a known cause: no hat wave."},
    {"stage": "design", "classification": "not-applicable", "role": "design", "reason": "No rendered UI changes."},
    {"stage": "writing", "classification": "not-applicable", "role": "writer", "reason": "The docs cell uses the docs role."}
  ]
}
```

## Cells — current slice (preview)

```json
[
  {
    "id": "o250-1",
    "feature": "opencode-250-registry",
    "title": "Resolve the opencode binary through a fall-through mise shim and a sh exec wrapper",
    "lane": "standard",
    "role": "code",
    "deps": [],
    "decisions": [],
    "files": [
      "packages/bee-rs/crates/bee/tests/opencode_plugin_contracts.rs"
    ],
    "read_first": [
      "docs/history/opencode-250-registry/CONTEXT.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Rewrite resolve_opencode_binary per CONTEXT.md D1. Walk every executable `opencode` file in the PATH directories, in PATH order, skipping repeated canonical paths. For each: canonicalize. If the canonical file name is a VERSION_MANAGER_RESOLVERS name (mise, asdf, volta), ask that manager (ask_resolver); a usable non-wrapper answer wins, otherwise continue with the next PATH entry. If is_wrapper_script is true, parse it with a new fn plain_exec_target(&[u8]) -> Option<PathBuf>: accept only a #! script whose non-blank lines after the shebang are `export NAME=value` or `set ...` lines and exactly one `exec <absolute path> \"$@\"` line with no `$` or backquote in the path; follow that target (depth limit 4) and apply the same checks. A wrapper with no plain exec target asks the managers as today, then continues. Anything else returns its canonical path. Keep the Windows .cmd branch and the named error text when nothing resolves. No code comments. Do not change any other test or function.",
    "verify": "CARGO_TARGET_DIR=$HOME/.cache/cargo-target-oc250 cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test opencode_plugin_contracts -- wrapper",
    "must_haves": {
      "truths": [
        "with this machine's PATH unchanged, resolve_opencode_binary returns /usr/lib/opencode/opencode",
        "a mise shim symlink whose manager cannot name opencode does not end the walk"
      ],
      "artifacts": [],
      "key_links": [],
      "prohibitions": [
        "No code comments",
        "No edit outside the resolver functions"
      ],
      "why": "The gate read the mise binary instead of opencode, so it reported a wrong shape change.",
      "out_of_scope": [
        "Windows shim resolution",
        "The registry shapes"
      ]
    }
  },
  {
    "id": "o250-2",
    "feature": "opencode-250-registry",
    "title": "Teach the registry gate the opencode 2.5.0 tools and map the automation shell action",
    "lane": "standard",
    "role": "code",
    "deps": [
      "o250-1"
    ],
    "decisions": [],
    "files": [
      "packages/bee-rs/crates/bee/tests/opencode_plugin_contracts.rs",
      ".opencode/plugins/bee-guard.ts",
      "docs/history/opencode-support/discovery.md",
      "docs/history/codex-harness-hardening/release-manifest.json"
    ],
    "read_first": [
      "docs/history/opencode-250-registry/CONTEXT.md",
      "docs/history/opencode-support/discovery.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Per CONTEXT.md D2-D4. (a) RegistryShape gets `marker: Option<&'static str>`; derive_opencode_tool_registry picks the first shape whose set_literal and marker are both in the text. Add a first shape `@opencode/cli 2.5.x` with TOOL_SET_LITERAL_2X, marker `description:\"Create an automation that runs a prompt`, and ADDITIONAL_TOOL_ANCHORS_2_5 listing each CONTEXT.md new tool id with a values-based anchor taken from the 2.5.0 binary (for example `name:\"artifact_create\"`, `name:\"create\",description:\"Create an automation`, `name:\"copy\",description:\"Copy one file between two machines`, `yt(\"files.upload\"`, `name:\"write_terminal\"`); check each anchor with `grep -a -c` against /usr/lib/opencode/opencode. The 1.18.x and older 2.x shapes keep marker None and stay unchanged; order the 2.5.x shape before the older 2.x shape. (b) In .opencode/plugins/bee-guard.ts mapToolCall add `case \"automation_create\"`: when args?.action?.type === \"shell\" return { hook: \"write-guard\", tool_name: \"Bash\", tool_input: { command: args.action.command } }, else return null. Add the matching row to opencode_call_fixture. (c) In discovery.md add a `### opencode 2.5.0` section after the 2.x section: one line per new id, `MAPPED`, `NAMED GAP` or `NAMED EXCLUSION` per CONTEXT.md D4, each with a short STE reason. No code comments. After the edits run the regen chain in this cell: .bee/bin/bee dev regen (render-skill-trees, onboard --repo-root . --apply, release-manifest --write); then restore .claude/skills with git restore and git clean -fd .claude/skills, and commit only the cell files plus the release manifest.",
    "verify": "CARGO_TARGET_DIR=$HOME/.cache/cargo-target-oc250 cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test opencode_plugin_contracts && .bee/bin/bee dev release-manifest --check",
    "must_haves": {
      "truths": [
        "the opencode plugin contract tests pass with this machine's PATH unchanged",
        "the belt sends an automation_create shell action to write-guard as Bash"
      ],
      "artifacts": [],
      "key_links": [],
      "prohibitions": [
        "No code comments",
        "Do not delete the older 2.x shape or its schedule_create anchor"
      ],
      "why": "opencode 2.5.0 removed schedule_create and added an automation tool that runs shell commands with no guard.",
      "out_of_scope": [
        "Mapping tools other than automation_create",
        "The resolver"
      ]
    }
  },
  {
    "id": "o250-3",
    "feature": "opencode-250-registry",
    "title": "Add regression tests for the opencode resolver, the 2.5.0 shape and the automation mapping",
    "lane": "standard",
    "role": "test",
    "deps": [
      "o250-1",
      "o250-2",
      "o250-4"
    ],
    "decisions": [],
    "files": [
      "packages/bee-rs/crates/bee/tests/opencode_plugin_contracts.rs"
    ],
    "read_first": [
      "docs/history/opencode-250-registry/CONTEXT.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Verify o250-1 and o250-2 against CONTEXT.md D1-D4 and add tests: (1) plain_exec_target accepts `#!/bin/sh` + export line + `exec /abs/path \"$@\"` and refuses a relative path, a `$VAR` path and a two-command script; (2) a tempdir PATH walk where the first entry is a symlink to a fake manager binary and the second is a sh exec wrapper to a fake ELF payload resolves to the payload (factor the walk to take a PATH value if needed, without changing behavior); (3) extend the synthetic derivation test so a 2.5.0 text (marker present) derives automation_create and does not require schedule_create, and a 2.2.5 text (no marker) still requires schedule_create; (4) a node-driven belt test that an automation_create prompt action calls no hook, if the existing harness makes that cheap. No code comments. Also check that the o250-4 knowledge edits match CONTEXT.md.",
    "verify": "CARGO_TARGET_DIR=$HOME/.cache/cargo-target-oc250 cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test opencode_plugin_contracts",
    "must_haves": {
      "truths": [
        "a test fails if the resolver stops at a version-manager binary",
        "a test fails if the 2.2.5 shape stops requiring schedule_create"
      ],
      "artifacts": [],
      "key_links": [],
      "prohibitions": [
        "No code comments",
        "No change to resolver or shape behavior"
      ],
      "why": "A code cell never certifies itself; the regression tests pin D1-D4.",
      "out_of_scope": [
        "Behavior changes to the resolver, the shapes or the belt"
      ]
    }
  },
  {
    "id": "o250-4",
    "feature": "opencode-250-registry",
    "title": "Record the opencode 2.5.0 resolver and registry facts in the knowledge bundle",
    "lane": "small",
    "role": "docs",
    "deps": [
      "o250-2"
    ],
    "decisions": [],
    "files": [
      "docs/knowledge/patterns/20260826-a-wrapper-on-path-is-not-the-binary-a-derivation-reads.md",
      "docs/knowledge/areas/hook-runtime/catalog-projections-and-activation.md",
      "docs/knowledge/index.md",
      "docs/knowledge/areas/hook-runtime/index.md"
    ],
    "read_first": [
      "docs/history/opencode-250-registry/CONTEXT.md"
    ],
    "affects_skills": [],
    "affects_specs": [
      "docs/knowledge/areas/hook-runtime/catalog-projections-and-activation.md"
    ],
    "action": "In the wrapper pattern, state that the resolver now walks PATH, steps past a version-manager binary that cannot name the tool, and follows a plain sh exec wrapper; a symlink shim to the manager ELF is the new failure shape. In the hook-runtime concept, add the opencode 2.5.0 facts: namespaced tool keys `<namespace>_<name>`, automation_create shell action mapped to write-guard Bash, the rest named in discovery.md. Cite opencode-250-registry D1-D4 on one line each. STE. Run bee knowledge index.",
    "verify": ".bee/bin/bee knowledge check && .bee/bin/bee knowledge index --check",
    "must_haves": {
      "truths": [
        "the wrapper pattern names the mise symlink shim and the sh exec wrapper"
      ],
      "artifacts": [],
      "key_links": [],
      "prohibitions": [
        "No edit outside docs/knowledge"
      ],
      "why": "The pattern still tells readers to change PATH by hand.",
      "out_of_scope": [
        "Code changes"
      ]
    }
  },
  {
    "id": "o250-5",
    "feature": "opencode-250-registry",
    "title": "Clear the two knowledge ratchet findings from the opencode 2.5.0 docs",
    "lane": "small",
    "role": "docs",
    "deps": [
      "o250-4"
    ],
    "decisions": [],
    "files": [
      "docs/knowledge/areas/hook-runtime/catalog-projections-and-activation.md",
      "docs/knowledge/patterns/20260826-a-wrapper-on-path-is-not-the-binary-a-derivation-reads.md",
      "docs/knowledge/index.md",
      "docs/knowledge/areas/hook-runtime/index.md"
    ],
    "read_first": [
      "docs/history/opencode-250-registry/CONTEXT.md"
    ],
    "affects_skills": [],
    "affects_specs": [
      "docs/knowledge/areas/hook-runtime/catalog-projections-and-activation.md"
    ],
    "action": "Commit a8937348d (o250-4) made the knowledge_ratchet test red: dangling_code_path 352/351 and not_canonical 67/66. (1) In catalog-projections-and-activation.md line 347 (section R45), write the full repo path docs/knowledge/patterns/20260826-a-wrapper-on-path-is-not-the-binary-a-derivation-reads.md in place of the relative patterns/... path. (2) Make the frontmatter of the wrapper pattern canonical again: its parse and re-emit must match the file byte for byte. The o250-4 edit changed the sources and evidence_ref values; find the canonical emitted form (for example how the knowledge tooling re-emits frontmatter, or by comparing with a canonical sibling) and normalize it, keeping the same meaning. Do not change other content. Then confirm both findings are gone with bee knowledge check --json for these two files.",
    "verify": "CARGO_TARGET_DIR=$HOME/.cache/cargo-target-oc250 cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_ratchet && .bee/bin/bee knowledge index --check",
    "must_haves": {
      "truths": [
        "the knowledge_ratchet test passes in the worktree"
      ],
      "artifacts": [],
      "key_links": [],
      "prohibitions": [
        "No edit outside docs/knowledge",
        "Do not raise the ratchet baseline"
      ],
      "why": "The full suite must be green before the merge.",
      "out_of_scope": [
        "Splitting the long concept",
        "The other pre-existing findings"
      ]
    }
  },
  {
    "id": "o250-6",
    "feature": "opencode-250-registry",
    "title": "Check the knowledge ratchet fix for the opencode 2.5.0 docs",
    "lane": "small",
    "role": "test",
    "deps": [
      "o250-5"
    ],
    "decisions": [
      "c75ee651-7123-4a5a-9fe2-1d48032df70c"
    ],
    "files": [
      "docs/knowledge/areas/hook-runtime/catalog-projections-and-activation.md",
      "docs/knowledge/patterns/20260826-a-wrapper-on-path-is-not-the-binary-a-derivation-reads.md"
    ],
    "read_first": [
      "docs/history/opencode-250-registry/CONTEXT.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Checker for docs cell o250-5. Do not edit files. Run the checks o250-5 names: the knowledge_ratchet test and bee knowledge index --check. Confirm with bee knowledge check --json that catalog-projections-and-activation.md no longer names the relative patterns/ path and that the wrapper pattern has no not_canonical finding. Confirm the o250-5 diff touches only those two concepts (and index files if regenerated) and keeps their meaning. Report the result.",
    "verify": "CARGO_TARGET_DIR=$HOME/.cache/cargo-target-oc250 cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_ratchet && .bee/bin/bee knowledge index --check",
    "must_haves": {
      "truths": [
        "the knowledge_ratchet test passes in the worktree"
      ],
      "artifacts": [],
      "key_links": [],
      "prohibitions": [
        "No file edits"
      ],
      "why": "A docs fix gets an independent check before the merge.",
      "out_of_scope": [
        "Fixing anything found; report it instead"
      ]
    }
  }
]
```
