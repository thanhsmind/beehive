---
artifact_contract: bee-plan/v2
mode: standard
---

# agent-text-checks — plan

## Summary
Fix the stale agent-facing claims the audit found, add ratchet checks so
they cannot come back, and count which files past sessions opened.
Decisions: docs/history/agent-text-checks/CONTEXT.md (D1-D4).

## Shape
Nine independent cells, one slice. atc-7 depends on atc-3 and atc-6
because it seeds its baseline from their result. Files are disjoint.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The reviewer prompt asks for a frozen review head | read | packages/bee/prompts/reviewer.md:3 | check that HEAD equals the frozen review head |
| 2 | The spec fence reads only the top level | read | packages/bee-rs/crates/bee/tests/specs_fence.rs:155 | for entry in std::fs::read_dir(&specs).unwrap() |
| 3 | Knowledge check already emits dangling_md_link | read | packages/bee-rs/crates/bee/src/verbs/knowledge/check.rs:839 | "dangling_md_link", |
| 4 | The worker prompt names a 65% handoff mark | read | packages/bee/prompts/worker-cell.md:89 | [HANDOFF] (at ~65% context |
| 5 | The handoff playbook names a 120000 token mark | read | packages/bee/playbooks/handoff.md:17 | Default context mark: 120000 |
| 6 | Spec stubs claim okf_migrate checks coverage | read | docs/specs/workflow-state.md:40 | Coverage is machine-checked by |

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
      "reason": "atc-4 to atc-8 change Rust tests and the prompt driver."
    },
    {
      "stage": "test-and-live-proof",
      "classification": "required",
      "role": "test",
      "reason": "Each code cell gets a separate tester worker."
    },
    {
      "stage": "documentation-and-capture",
      "classification": "required",
      "role": "docs",
      "reason": "atc-1 to atc-3 and atc-9 change docs and skills."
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
      "reason": "A release is a separate user ask."
    },
    {
      "stage": "read-only-gather",
      "classification": "conditional",
      "role": "read",
      "condition": "a worker report needs a multi-file check",
      "reason": "Discovery is done; gathers only on demand."
    },
    {
      "stage": "fact-extraction",
      "classification": "not-applicable",
      "role": "extraction",
      "reason": "Discovery is done."
    },
    {
      "stage": "generation-fallback",
      "classification": "not-applicable",
      "role": "generation",
      "reason": "Every job has a specific role."
    },
    {
      "stage": "independent-review",
      "classification": "not-applicable",
      "role": "review",
      "reason": "Review is user-invoked."
    },
    {
      "stage": "generic-advisor",
      "classification": "not-applicable",
      "role": "advisor",
      "reason": "The hat wave is the plan consult."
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
      "stage": "hat-facts-gaps",
      "classification": "required",
      "role": "hat-facts-gaps",
      "reason": "Standard plan check."
    },
    {
      "stage": "hat-risks",
      "classification": "not-applicable",
      "role": "hat-risks",
      "reason": "Three seats on standard work."
    },
    {
      "stage": "hat-value",
      "classification": "not-applicable",
      "role": "hat-value",
      "reason": "Three seats on standard work."
    },
    {
      "stage": "hat-alternatives",
      "classification": "required",
      "role": "hat-alternatives",
      "reason": "Standard plan check."
    },
    {
      "stage": "hat-user-impact",
      "classification": "required",
      "role": "hat-user-impact",
      "reason": "Standard plan check."
    },
    {
      "stage": "design",
      "classification": "not-applicable",
      "role": "design",
      "reason": "No rendered UI changes."
    },
    {
      "stage": "writing",
      "classification": "not-applicable",
      "role": "writer",
      "reason": "Docs cells use the docs role."
    }
  ]
}
```

## Cells — current slice (preview)

```json
[
  {
    "id": "atc-1",
    "feature": "agent-text-checks",
    "lane": "standard",
    "role": "docs",
    "slice": 1,
    "title": "Correct the stale and conflicting claims in LLM.md and README and drop the retired second-runtime agent files",
    "action": "An audit found five LLM.md claims that conflict with the shipped doctrine. Correct each one against its doctrine home; do not trim other text. (1) LLM.md:74 and :133 tell the agent to run commands.test before the first cells claim; .bee/LEADER.md rule agents-proof-at-cap and agents-never-build-on-red say the full suite runs once per feature via bee test, never as a pre-claim order. (2) LLM.md:47 says the cell id goes in the commit message; the rule agents-one-commit-per-cell says a `cell: <id>` trailer on the last body line. (3) LLM.md:41 and :132 name a separate Gate 2 execution; the gate is the merged shape+execution gate (bee gate --merge). (4) LLM.md:112-113 names only .claude/skills and .agents/skills; add .opencode/skills (onboard/templates.rs:465-469). (5) LLM.md:83-85 says both that the installer fetches a checksum-verified release binary and that it is built per machine from source; read scripts/install.sh and keep the one that is true. Then README.md:590 sums up LLM.md as read the spec before the code; make it match what LLM.md says. Last, delete the five retired agent files .codex/agents/bee-build.toml, bee-design.toml, bee-gather.toml, bee-extract.toml, bee-review.toml: packages/bee-rs/crates/bee/src/onboard/templates.rs:512-518 lists those names as retired, and no renderer or test reads them (confirm with rg before you delete). Write in ASD-STE100 style.",
    "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test pointer_integrity --test agents_block_render_parity",
    "files": [
      "LLM.md",
      "README.md",
      ".codex/agents/bee-build.toml",
      ".codex/agents/bee-design.toml",
      ".codex/agents/bee-gather.toml",
      ".codex/agents/bee-extract.toml",
      ".codex/agents/bee-review.toml"
    ],
    "read_first": [
      ".bee/LEADER.md",
      "scripts/install.sh",
      "packages/bee-rs/crates/bee/src/onboard/templates.rs"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "deps": [],
    "decisions": [],
    "must_haves": {
      "why": "LLM.md is what an agent fetches to install and run bee; a claim that conflicts with the doctrine makes that agent do the wrong thing.",
      "out_of_scope": [
        "Shortening LLM.md or README beyond the named claims",
        "Rendering .codex/agents from templates"
      ],
      "truths": [
        "No LLM.md line orders a full-suite run before a claim",
        "LLM.md names the cell trailer, the merged gate and all three local skill trees",
        "LLM.md states one install mechanism that matches scripts/install.sh",
        "The five retired .codex agent files are gone and nothing references them"
      ],
      "prohibitions": [
        "No edit to .bee/LEADER.md or packages/bee/LEADER.md"
      ]
    }
  },
  {
    "id": "atc-2",
    "feature": "agent-text-checks",
    "lane": "standard",
    "role": "docs",
    "slice": 1,
    "title": "Correct stale skill claims about the skill validator, a contracts path and a hand edit of state",
    "action": "Fix four stale claims in canonical skills/ only (never the rendered mirror trees). (1) skills/bee-writing-skills/SKILL.md:29 says no automated skill validator exists; packages/bee-rs/crates/bee/tests/skill_triggers.rs and src/devtools/skill_trees.rs validate_skill_markers exist. Name what they check. (2) skills/bee-writing-skills/SKILL.md:45 cites bee/docs/07-contracts.md; locate the real file with fd and fix the path (or drop the citation when no such file exists). (3) skills/bee-reflect/SKILL.md:77 says if your environment ships a SKILL.md validator; point at the same real checks. (4) skills/bee-hive/references/go-mode.md:57-58 tells the agent to update .bee/state.json directly; replace it with the bee CLI verb that sets feature, phase and mode (find it with bee state set --help --brief and bee intent/feature verbs). Keep every pointer that tests/pointer_integrity.rs resolves.",
    "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test pointer_integrity --test skill_triggers",
    "regen_obligation_ack": "wave-barrier",
    "files": [
      "skills/bee-writing-skills/SKILL.md",
      "skills/bee-reflect/SKILL.md",
      "skills/bee-hive/references/go-mode.md"
    ],
    "read_first": [
      "packages/bee-rs/crates/bee/tests/skill_triggers.rs",
      "packages/bee-rs/crates/bee/src/devtools/skill_trees.rs"
    ],
    "affects_skills": [
      "skills/bee-writing-skills/SKILL.md",
      "skills/bee-reflect/SKILL.md",
      "skills/bee-hive/references/go-mode.md"
    ],
    "affects_specs": [],
    "deps": [],
    "decisions": [],
    "must_haves": {
      "why": "A skill that says no validator exists, cites a dead path, or orders a hand edit of state teaches the agent the wrong thing every time it loads.",
      "out_of_scope": [
        "Trimming duplicate text in these skills",
        "Editing .claude/skills or plugin mirror trees by hand"
      ],
      "truths": [
        "No canonical skill claims that no skill validator exists",
        "go-mode.md names a CLI verb, not a direct edit of .bee/state.json",
        "Every path these files cite exists"
      ]
    }
  },
  {
    "id": "atc-3",
    "feature": "agent-text-checks",
    "lane": "standard",
    "role": "docs",
    "slice": 1,
    "title": "Correct stale claims in the handbook register, the spec stubs and two critical patterns",
    "action": "Fix stale claims in docs; trim nothing else. (1) docs/handbook/register.md:562-578 lists bee config get, set and validate as unbuilt, and :7-9 and :577 describe a hand-edit exception for config; bee config get/set/validate run today (check with --help --brief). Remove those entries and the exception; keep entries that are still unbuilt (bee perf report and bee recovery window: check each). (2) In 11 stubs under docs/specs/ (rg -l okf_migrate docs/specs) a sentence says coverage is machine-checked by scripts/okf_migrate.mjs in the verify chain; that script is deleted. Remove the sentence in each stub, or replace it with the test that does check stubs (packages/bee-rs/crates/bee/tests/specs_fence.rs) only where that test really checks what the sentence claims. (3) docs/specs/reading-map.md:156 says docs/specs/system-overview.md does not exist; it exists as a fenced placeholder. Correct it. (4) docs/knowledge/patterns/20260715-shipping-a-lib-file-means-shipping-the-manifest.md names render_plugin_skill_trees.mjs and release_manifest.mjs, which are gone; name the live code (src/devtools/release_manifest.rs, src/verbs/cells/obligation.rs; confirm with rg) and add a bee.areas value. (5) docs/knowledge/patterns/20260821-a-faked-seam-hides-the-parse.md:10 has bee.areas slug herding, which is not an area (ls docs/knowledge/areas); set the real slug. Then run bee knowledge index so the generated indexes stay fresh, and include the regenerated index files in the commit.",
    "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test specs_fence --test pointer_integrity",
    "files": [
      "docs/handbook/register.md",
      "docs/specs",
      "docs/knowledge/patterns/20260715-shipping-a-lib-file-means-shipping-the-manifest.md",
      "docs/knowledge/patterns/20260821-a-faked-seam-hides-the-parse.md",
      "docs/knowledge/index.md",
      "docs/knowledge/areas"
    ],
    "read_first": [
      "packages/bee-rs/crates/bee/tests/specs_fence.rs"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "deps": [],
    "decisions": [],
    "must_haves": {
      "why": "These docs name deleted scripts and say built commands are unbuilt; a critical pattern is injected by title every session and points at code that is gone.",
      "out_of_scope": [
        "The slp-supervisor-lead-peer subdirectory (atc-6 owns it)",
        "Shrinking overviews or concept lists"
      ],
      "truths": [
        "rg okf_migrate docs/specs prints nothing that claims a live check",
        "register.md does not list bee config get/set/validate as unbuilt",
        "Both patterns name only existing code and a real area slug",
        "bee knowledge index --check passes"
      ],
      "prohibitions": [
        "No edit under docs/specs/slp-supervisor-lead-peer/"
      ]
    }
  },
  {
    "id": "atc-4",
    "feature": "agent-text-checks",
    "lane": "standard",
    "role": "code",
    "slice": 1,
    "title": "Carry the frozen review head into every reviewer brief",
    "action": "packages/bee/prompts/reviewer.md:3 tells a reviewer to check that HEAD equals the frozen review head, but no template variable carries that head, so every reviewer brief asks for a check it cannot run. Add a review_head variable: register it in supported_vars_for in packages/bee-rs/crates/bee/src/verbs/drivers/prompt.rs, make the reviewer template print it, and fill it where bee dispatch prepare --kind reviewer renders the brief (find the call site with rg render_prompt or the reviewer kind). The value is the current HEAD sha at prepare time unless the caller passes one; add a --review-head flag to dispatch prepare only if the registry pattern makes that cheap, otherwise use HEAD and say so in the report. When the head is unknown, the brief must say so instead of asking for an impossible check. Keep every_template_carries_the_original_request_block_and_matches_disk green. Also reconcile packages/bee/prompts/worker-cell.md:89 ([HANDOFF] at ~65% context) with packages/bee/playbooks/handoff.md:17 (default mark 120000 tokens, handoff_context_tokens in src/verbs/handoff_door.rs): if both name the same mechanism, make the worker text name the real config key and default; if they are separate mechanisms, leave both and record why in the report. Add tests for the rendered reviewer brief carrying a sha.",
    "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee prompt",
    "regen_obligation_ack": "wave-barrier",
    "files": [
      "packages/bee/prompts/reviewer.md",
      "packages/bee/prompts/worker-cell.md",
      "packages/bee-rs/crates/bee/src/verbs/drivers/prompt.rs",
      "packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs"
    ],
    "read_first": [
      "packages/bee-rs/crates/bee/src/verbs/drivers/prompt.rs"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "deps": [],
    "decisions": [],
    "must_haves": {
      "why": "Every dispatched reviewer reports the head check as skipped because the brief never carries the head.",
      "out_of_scope": [
        "Changing how reviews are recorded"
      ],
      "truths": [
        "A reviewer brief from bee dispatch prepare --kind reviewer carries a concrete review head sha or says plainly that none is known",
        "A test renders the reviewer brief and asserts the head is present",
        "worker-cell.md and handoff.md no longer disagree about the handoff mark"
      ],
      "prohibitions": [
        "No code comments"
      ]
    }
  },
  {
    "id": "atc-5",
    "feature": "agent-text-checks",
    "lane": "standard",
    "role": "code",
    "slice": 1,
    "title": "Fence docs/specs subdirectories and check that every anchor-map target exists",
    "action": "packages/bee-rs/crates/bee/tests/specs_fence.rs:155 uses a top-level read_dir, so docs/specs/slp-supervisor-lead-peer/ (two files, about 58 KB, a draft design discussion) escapes the fence. Make the walk recursive. That draft is not a pointer stub: move docs/specs/slp-supervisor-lead-peer/ to docs/history/slp-supervisor-lead-peer/ with git mv, and update the one knowledge concept that cites it (rg slp-supervisor-lead-peer docs/knowledge) plus any other live citation rg finds. Then add a test in the same file: every link target in each stub's Anchor map section resolves to an existing file. Prove the new checks are not vacuous: a test fixture or assertion must show they fail on a nested non-stub file and on a dead anchor target.",
    "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test specs_fence",
    "files": [
      "packages/bee-rs/crates/bee/tests/specs_fence.rs",
      "docs/specs/slp-supervisor-lead-peer",
      "docs/history/slp-supervisor-lead-peer",
      "docs/knowledge/areas/bee-herding/the-supervisor-observer-and-its-interventions.md"
    ],
    "read_first": [
      "packages/bee-rs/crates/bee/tests/specs_fence.rs"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "deps": [],
    "decisions": [],
    "must_haves": {
      "why": "A fence that reads only the top level lets any nested file bypass it, and anchor-map rows are untested pointers.",
      "out_of_scope": [
        "Rewriting the moved draft"
      ],
      "truths": [
        "specs_fence walks docs/specs recursively",
        "No non-stub file remains under docs/specs",
        "A test fails when an anchor-map target does not exist",
        "Both new checks are shown to fail on a bad input"
      ],
      "prohibitions": [
        "No code comments",
        "No edit to the 11 stub sentences atc-3 owns"
      ]
    }
  },
  {
    "id": "atc-6",
    "feature": "agent-text-checks",
    "lane": "standard",
    "role": "code",
    "slice": 1,
    "title": "Add dangling_code_path and unknown_area findings to bee knowledge check",
    "action": "Add two findings to packages/bee-rs/crates/bee/src/verbs/knowledge/check.rs beside dangling_md_link (around :839). dangling_code_path: a backticked repo-relative path (contains a slash and a file extension, or starts with scripts/, packages/, skills/, docs/) in a concept or pattern body that does not exist on disk; skip lines inside a SUPERSEDED block and skip glob or placeholder forms (*, <, {). unknown_area: a bee.areas frontmatter value that is not a directory under docs/knowledge/areas/. Both are warnings like the others (same severity and JSON shape). Add unit tests: each finding fires on a bad fixture and stays silent on a good one. Then run bee knowledge check --json on the repo and put the per-kind counts for the two new kinds in the cap report; do not fix the hits in this cell.",
    "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee knowledge::check",
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/knowledge/check.rs"
    ],
    "read_first": [
      "packages/bee-rs/crates/bee/src/verbs/knowledge/check.rs"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "deps": [],
    "decisions": [],
    "must_haves": {
      "why": "33 docs name deleted scripts and a pattern carries a fake area slug; no check sees either.",
      "out_of_scope": [
        "Fixing existing hits",
        "Making knowledge check fail the build (atc-7)"
      ],
      "truths": [
        "bee knowledge check reports dangling_code_path for a backticked path that does not exist",
        "bee knowledge check reports unknown_area for a bee.areas slug with no area directory",
        "Glob, placeholder and SUPERSEDED-block paths do not fire"
      ],
      "prohibitions": [
        "No code comments"
      ]
    }
  },
  {
    "id": "atc-7",
    "feature": "agent-text-checks",
    "lane": "standard",
    "role": "code",
    "slice": 1,
    "title": "Run bee knowledge check and the index freshness check in the test suite with a ratchet baseline",
    "action": "bee knowledge check and bee knowledge index --check are warn-only and not in commands.test, so their findings grow unseen. Add an integration test file packages/bee-rs/crates/bee/tests/knowledge_ratchet.rs that runs the knowledge check over the repo's own docs/knowledge (call the library function directly if one is reachable from tests, else run the built bee binary the way other tests in tests/ do) and compares per-kind finding counts to a committed baseline file packages/bee-rs/crates/bee/tests/fixtures/knowledge_ratchet.json. A count above its baseline fails with a message naming the kind, the count and the fix (fix the finding, never raise the baseline by hand). A count below baseline fails too, with a message to lower the baseline, so the ratchet only tightens. Add a second test that index --check reports no stale generated index. Seed the baseline from the current counts after atc-3 and atc-6 have landed.",
    "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test knowledge_ratchet",
    "files": [
      "packages/bee-rs/crates/bee/tests/knowledge_ratchet.rs",
      "packages/bee-rs/crates/bee/tests/fixtures/knowledge_ratchet.json"
    ],
    "read_first": [
      "packages/bee-rs/crates/bee/src/verbs/knowledge/check.rs",
      "packages/bee-rs/crates/bee/tests/specs_fence.rs"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "deps": [
      "atc-3",
      "atc-6"
    ],
    "decisions": [],
    "must_haves": {
      "why": "A warn-only check outside the suite lets drift grow; a ratchet stops new drift without demanding a cleanup first.",
      "out_of_scope": [
        "Fixing existing findings"
      ],
      "truths": [
        "cargo test fails when any knowledge check finding kind rises above its baseline",
        "cargo test fails when a count falls below baseline, asking to lower it",
        "cargo test fails when a generated knowledge index is stale"
      ],
      "prohibitions": [
        "No code comments"
      ]
    }
  },
  {
    "id": "atc-8",
    "feature": "agent-text-checks",
    "lane": "standard",
    "role": "code",
    "slice": 1,
    "title": "Check that every bee command quoted in skills resolves in the command registry",
    "action": "Add a test (new file packages/bee-rs/crates/bee/tests/skill_command_refs.rs) that scans canonical skills/**/*.md and packages/bee/**/*.md for backticked or fenced invocations of the form bee <verb> [<subverb>] [--flag] (also .bee/bin/bee) and checks each verb path and each long flag against the command registry the CLI uses (find how tests/verb_doctrine_home.rs or the cli_shape scanner reads the registry and reuse it). Also check SKILL.md frontmatter: name equals its directory and starts with bee- for skills/bee-*. Placeholders such as <verb> are skipped. Current offenders, if any, go into a committed allowlist fixture with one line each, and the test fails if the allowlist holds an entry that no longer offends, so it only shrinks. Report the offender count in the cap.",
    "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test skill_command_refs",
    "files": [
      "packages/bee-rs/crates/bee/tests/skill_command_refs.rs",
      "packages/bee-rs/crates/bee/tests/fixtures/skill_command_refs_allow.txt"
    ],
    "read_first": [
      "packages/bee-rs/crates/bee/tests/verb_doctrine_home.rs",
      "packages/bee-rs/crates/bee/src/hooks/cli_shape.rs"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "deps": [],
    "decisions": [],
    "must_haves": {
      "why": "Skills quote bee commands by hand; a renamed verb or flag leaves the skill teaching a command that refuses.",
      "out_of_scope": [
        "Fixing offenders found",
        "Prose style lints"
      ],
      "truths": [
        "A skill quoting a nonexistent bee verb or flag fails the test unless allowlisted",
        "A stale allowlist entry fails the test",
        "A SKILL.md whose name differs from its directory fails the test"
      ],
      "prohibitions": [
        "No code comments"
      ]
    }
  },
  {
    "id": "atc-9",
    "feature": "agent-text-checks",
    "lane": "standard",
    "role": "docs",
    "slice": 1,
    "title": "Count which skill, playbook and reference files past sessions actually opened",
    "action": "Write a read-only scan over the Claude Code session transcripts of this project in ~/.claude/projects/-mnt-data-Projects-goglbe-beehive*/ (*.jsonl, about 559 files). For each tool_use whose input names a path (Read file_path; Bash commands with cat, sed -n, head, tail, rg on a single file) count opens per repo-relative path under skills/, .claude/skills/, .bee/playbooks/, packages/bee/playbooks/, .bee/LEADER.md, LEADER.md, docs/specs/, docs/handbook/, docs/knowledge/, .bee/expertise/. Normalize the mirror trees (.claude/skills/x and skills/x count as one file). Also count Skill tool invocations per skill name. Keep the script under .bee/tmp/ (not committed). Write the result to docs/history/agent-text-checks/transcript-read-scan.md: method, date range, session count, a table of every canonical skill/reference/playbook file with open count and byte size, the list of files with zero opens, and the top 20 by opens. Record no transcript content beyond paths and counts.",
    "verify": "test -s docs/history/agent-text-checks/transcript-read-scan.md",
    "files": [
      "docs/history/agent-text-checks/transcript-read-scan.md"
    ],
    "read_first": [],
    "affects_skills": [],
    "affects_specs": [],
    "deps": [],
    "decisions": [],
    "must_haves": {
      "why": "Deleting prose needs evidence of what agents actually open, not byte counts.",
      "out_of_scope": [
        "Deleting any file",
        "Reading transcript message text beyond tool inputs"
      ],
      "truths": [
        "The report lists open counts for every canonical skill, reference and playbook file",
        "The report lists the zero-open files",
        "The report states its method and date range"
      ],
      "prohibitions": [
        "No transcript text, prompts or secrets in the report"
      ]
    }
  },
  {
    "id": "atc-10",
    "feature": "agent-text-checks",
    "lane": "standard",
    "role": "test",
    "slice": 1,
    "title": "Test that reviewer briefs carry the review head",
    "action": "You share no context with the implementer. Read the implementer cell(s) atc-4 (bee cells show --id <id>) and their commit, then check every must_haves truth against the code and a real run. Add a test that drives the reviewer prepare path end to end (not only the template) and asserts the head line. Add any missing edge test (no git repo, detached head).",
    "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee prompt",
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/drivers/prompt.rs",
      "packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs"
    ],
    "read_first": [
      "packages/bee-rs/crates/bee/src/verbs/drivers/prompt.rs",
      "packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "deps": [
      "atc-4"
    ],
    "decisions": [],
    "must_haves": {
      "why": "A cell never certifies itself; a tester that shares no context with the implementer checks the claim.",
      "out_of_scope": [
        "Rewriting the implementation beyond a failing case it finds"
      ],
      "truths": [
        "A rendered reviewer brief from the real prepare path carries a sha or an explicit unknown-head line",
        "The prompt template parity test still passes"
      ],
      "prohibitions": [
        "No code comments"
      ]
    }
  },
  {
    "id": "atc-11",
    "feature": "agent-text-checks",
    "lane": "standard",
    "role": "test",
    "slice": 1,
    "title": "Test the recursive spec fence and the anchor-map check",
    "action": "You share no context with the implementer. Read the implementer cell(s) atc-5 (bee cells show --id <id>) and their commit, then check every must_haves truth against the code and a real run. Run rg slp-supervisor-lead-peer over docs, skills and packages to confirm no dead citation remains. Add a negative test if the implementer's proof of non-vacuity is weak.",
    "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test specs_fence",
    "files": [
      "packages/bee-rs/crates/bee/tests/specs_fence.rs"
    ],
    "read_first": [
      "packages/bee-rs/crates/bee/tests/specs_fence.rs"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "deps": [
      "atc-5"
    ],
    "decisions": [],
    "must_haves": {
      "why": "A cell never certifies itself; a tester that shares no context with the implementer checks the claim.",
      "out_of_scope": [
        "Rewriting the implementation beyond a failing case it finds"
      ],
      "truths": [
        "The fence fails on a nested non-stub file",
        "The anchor-map check fails on a dead target",
        "No live citation points into the moved draft's old path"
      ],
      "prohibitions": [
        "No code comments"
      ]
    }
  },
  {
    "id": "atc-12",
    "feature": "agent-text-checks",
    "lane": "standard",
    "role": "test",
    "slice": 1,
    "title": "Test the new knowledge findings and the ratchet",
    "action": "You share no context with the implementer. Read the implementer cell(s) atc-6 and atc-7 (bee cells show --id <id>) and their commit, then check every must_haves truth against the code and a real run. Also run cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee knowledge::check. Try false positives on real docs: sample 10 dangling_code_path hits from bee knowledge check --json and confirm each path is really missing.",
    "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test knowledge_ratchet",
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/knowledge/check.rs",
      "packages/bee-rs/crates/bee/tests/knowledge_ratchet.rs"
    ],
    "read_first": [
      "packages/bee-rs/crates/bee/src/verbs/knowledge/check.rs",
      "packages/bee-rs/crates/bee/tests/knowledge_ratchet.rs"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "deps": [
      "atc-6",
      "atc-7"
    ],
    "decisions": [],
    "must_haves": {
      "why": "A cell never certifies itself; a tester that shares no context with the implementer checks the claim.",
      "out_of_scope": [
        "Rewriting the implementation beyond a failing case it finds"
      ],
      "truths": [
        "dangling_code_path and unknown_area fire on bad input and stay silent on glob, placeholder and SUPERSEDED cases",
        "The ratchet fails when a count rises and when it falls below baseline",
        "The ratchet baseline equals the live counts at HEAD"
      ],
      "prohibitions": [
        "No code comments"
      ]
    }
  },
  {
    "id": "atc-13",
    "feature": "agent-text-checks",
    "lane": "standard",
    "role": "test",
    "slice": 1,
    "title": "Test the skill command reference check",
    "action": "You share no context with the implementer. Read the implementer cell(s) atc-8 (bee cells show --id <id>) and their commit, then check every must_haves truth against the code and a real run. Add the missing negative cases as tests in the same file.",
    "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test skill_command_refs",
    "files": [
      "packages/bee-rs/crates/bee/tests/skill_command_refs.rs"
    ],
    "read_first": [
      "packages/bee-rs/crates/bee/tests/skill_command_refs.rs"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "deps": [
      "atc-8"
    ],
    "decisions": [],
    "must_haves": {
      "why": "A cell never certifies itself; a tester that shares no context with the implementer checks the claim.",
      "out_of_scope": [
        "Rewriting the implementation beyond a failing case it finds"
      ],
      "truths": [
        "A fixture with a fake verb fails",
        "A fixture with a fake flag on a real verb fails",
        "A stale allowlist line fails",
        "Placeholders such as <verb> do not fail"
      ],
      "prohibitions": [
        "No code comments"
      ]
    }
  },
  {
    "id": "atc-14",
    "feature": "agent-text-checks",
    "lane": "standard",
    "role": "test",
    "slice": 1,
    "title": "Check the docs fixes and the transcript scan report",
    "action": "You share no context with the implementer. Read the implementer cell(s) atc-1, atc-2, atc-3 and atc-9 (bee cells show --id <id>) and their commit, then check every must_haves truth against the code and a real run. Spot-check five counts in the scan report by re-counting them yourself with rg over the transcripts. Fix only clear errors in the report; report anything else.",
    "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test pointer_integrity --test specs_fence",
    "files": [
      "docs/history/agent-text-checks/transcript-read-scan.md"
    ],
    "read_first": [],
    "affects_skills": [],
    "affects_specs": [],
    "deps": [
      "atc-1",
      "atc-2",
      "atc-3",
      "atc-9"
    ],
    "decisions": [],
    "must_haves": {
      "why": "A cell never certifies itself; a tester that shares no context with the implementer checks the claim.",
      "out_of_scope": [
        "Rewriting the implementation beyond a failing case it finds"
      ],
      "truths": [
        "Each stale claim named in atc-1, atc-2 and atc-3 is gone or correct",
        "Every path the edited docs cite exists",
        "The scan report has a method, a date range, zero-open list and no transcript text"
      ],
      "prohibitions": [
        "No code comments"
      ]
    }
  }
]
```
