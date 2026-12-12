---
mode: tiny
---

# Plan: Correct two knowledge concepts and confirm three that held

Playbook: skills/bee-planning/playbooks/docs.md (situation docs.md)

Mode: `tiny` — 0 risk flags. One docs-only cell in docs/knowledge/ and one test cell that checks it.

## Summary

Correct the outcome-scorecard concept and the claude-session-transport concept against their sources, then confirm those two and three concepts that held.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | `cost` sums only non-null `cost_usd` | read | `packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs:811` | `fn job_cost(jobs: &[JobUsage], feature: &str) -> Option<f64> {` |
| 2 | `tokens` sums `total_tokens` | read | `packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs:816` | `fn job_tokens(jobs: &[JobUsage], feature: &str) -> Option<u64> {` |
| 3 | Outliers count only jobs with a role and tokens above zero | read | `packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs:918` | `j.total_tokens.filter(\|t\| *t > 0)` |
| 4 | The outlier minimum is 8 jobs | read | `packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs:901` | `const OUTLIER_MIN_JOBS: usize = 8;` |
| 5 | The door command carries `--role` | read | `packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs:808` | `command.push_str(&format!(" --role \"{role}\""));` |
| 6 | job.json records `role` from the run options | read | `packages/bee-rs/crates/bee/src/herding/run.rs:4096` | `"role": opts.role,` |
| 7 | A run writes usage or usage_unavailable into job.json | read | `packages/bee-rs/crates/bee/src/herding/run.rs:3345` | `fn write_job_usage(bee_dir: &Path, job_id: &str, usage: Result<Map<String, Value>, String>) {` |
| 8 | The scorecard cost rule says any usage | read | `docs/knowledge/areas/workflow-state/outcome-scorecard.md:35` | `when no matching job carries usage` |

## Verify deviation

`bee knowledge check --strict` exits 1 on the base: about 920 profile warnings exist before this feature. Some are `dangling_code_path` rows on the picked concepts that predate this run. The docs verify runs the plain check, the index check, and proves that no `stale_anchor` finding names the five concepts.

## Cells

- ku1212-a (docs): the two in-place corrections, five confirms, and the index regen.
- ku1212-b (test): independent check of ku1212-a.

```json
[
 {
  "id": "ku1212-a",
  "title": "Correct the outcome-scorecard and claude-session-transport concepts and confirm three that held",
  "feature": "ku-1212-drift",
  "role": "docs",
  "lane": "tiny",
  "files": [
   "docs/knowledge/areas/workflow-state/outcome-scorecard.md",
   "docs/knowledge/areas/bee-herding/claude-session-transport.md",
   "docs/knowledge/areas/project/overview.md",
   "docs/knowledge/areas/workflow-state/workspace-protocol.md",
   "docs/knowledge/areas/bee-herding/thin-peer-boot.md",
   "docs/knowledge/index.md",
   "docs/knowledge/areas/workflow-state/index.md",
   "docs/knowledge/areas/bee-herding/index.md",
   "docs/knowledge/areas/project/index.md"
  ],
  "action": "Revise in place in ASD-STE100; never append a correction. In docs/knowledge/areas/workflow-state/outcome-scorecard.md: (1) line 35, the cost row rule: replace 'Summed across matching jobs; `not recorded` when no matching job carries usage.' with a rule that `cost_usd` is summed across matching jobs with a non-null `cost_usd` and is `not recorded` when none has one, and that `total_tokens` is summed the same way across jobs with `total_tokens` (source: job_cost and job_tokens, packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs:811-819); keep the rest of the cell. (2) line 38, the jobs with usage / role / cell row: add that `role` is the value of the `--role` flag of `bee herding run`, and a run without the flag writes `role: null` (source: packages/bee-rs/crates/bee/src/herding/run.rs:2678, 3399, 3752, 4096). (3) line 39 and line 41: replace 'fewer than 8 jobs with usage' with 'fewer than 8 jobs that have a role and a total_tokens above zero' (source: report_outcomes.rs:901 and 918). In docs/knowledge/areas/bee-herding/claude-session-transport.md: (4) line 32: the door command reads `bee herding run --task-file - --json … --role \"<role>\" --session-model <model>`, and say `--role` comes after `--feature` and before `--session-model` (source: claude_session_command, packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs:788-810). (5) In the section 'Worker tokens in the completion report', add one bullet: when the round ends, a claude-session run writes the token totals of its transcript into `usage` in its job.json, and writes `usage: null` with a `usage_unavailable` reason when the transcript is missing; link to [job-usage-and-cost-basis.md](job-usage-and-cost-basis.md) for what the values mean (source: write_job_usage and claude_session_usage, packages/bee-rs/crates/bee/src/herding/run.rs:3240, 3345-3360, 4190-4194). Then run .bee/bin/bee knowledge confirm --id for each of workflow-state-outcome-scorecard, bee-herding-claude-session-transport, area-project-overview, workflow-state-workspace-protocol, bee-herding-thin-peer-boot. Regenerate the indexes with .bee/bin/bee knowledge index.",
  "goal": "The two concepts match their sources and all five concepts are confirmed at HEAD.",
  "affects_skills": [],
  "affects_specs": [
   "docs/knowledge/areas/workflow-state/outcome-scorecard.md",
   "docs/knowledge/areas/bee-herding/claude-session-transport.md"
  ],
  "verify": ".bee/bin/bee knowledge check && .bee/bin/bee knowledge index --check && ! .bee/bin/bee knowledge check --strict 2>&1 | rg \"stale_anchor\\] areas/(workflow-state/outcome-scorecard|bee-herding/claude-session-transport|project/overview|workflow-state/workspace-protocol|bee-herding/thin-peer-boot)\"",
  "read_first": [
   "packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs",
   "packages/bee-rs/crates/bee/src/herding/run.rs",
   "docs/knowledge/areas/bee-herding/job-usage-and-cost-basis.md"
  ],
  "must_haves": {
   "why": "A knowledge-upkeep run found two concepts that drifted from or lag their sources and three that held.",
   "out_of_scope": [
    "product code",
    "other concepts",
    "the pre-existing dangling_code_path findings"
   ],
   "truths": [
    "the scorecard cost rule names non-null cost_usd and the outliers rule names jobs with a role and tokens above zero",
    "the scorecard names the --role flag as the source of role",
    "the claude-session-transport door command names --role and the concept names the job.json usage write",
    "no stale_anchor finding names the five concepts"
   ],
   "artifacts": [],
   "key_links": [],
   "prohibitions": [
    "No code comments",
    "Revise in place; never append a correction",
    "Never hand-edit generated index.md files"
   ]
  }
 },
 {
  "id": "ku1212-b",
  "title": "Check the corrected concepts against their sources",
  "feature": "ku-1212-drift",
  "role": "test",
  "lane": "tiny",
  "deps": [
   "ku1212-a"
  ],
  "files": [
   "docs/knowledge/areas/workflow-state/outcome-scorecard.md",
   "docs/knowledge/areas/bee-herding/claude-session-transport.md"
  ],
  "action": "Read the ku1212-a diff. Check each changed sentence against its source: job_cost, job_tokens, OUTLIER_MIN_JOBS and the outliers filter in packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs:811-819, 901, 918; claude_session_command in packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs:788-810; write_job_usage, claude_session_usage and the role field in packages/bee-rs/crates/bee/src/herding/run.rs:2678, 3240, 3345-3360, 4096, 4190-4194. Check that the five concepts carry a verified_commit at the ku1212-a commit or later. Run the verify. Edit nothing unless a sentence is wrong.",
  "goal": "Independent proof that the corrected sentences match the code and the five concepts are confirmed.",
  "affects_skills": [],
  "affects_specs": [],
  "verify": ".bee/bin/bee knowledge check && .bee/bin/bee knowledge index --check && ! .bee/bin/bee knowledge check --strict 2>&1 | rg \"stale_anchor\\] areas/(workflow-state/outcome-scorecard|bee-herding/claude-session-transport|project/overview|workflow-state/workspace-protocol|bee-herding/thin-peer-boot)\"",
  "read_first": [
   "packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs",
   "packages/bee-rs/crates/bee/src/herding/run.rs"
  ],
  "must_haves": {
   "why": "A docs cell never certifies itself.",
   "out_of_scope": [
    "other concepts",
    "product code"
   ],
   "truths": [
    "every changed sentence matches its cited source",
    "no stale_anchor finding names the five concepts"
   ],
   "artifacts": [],
   "key_links": [],
   "prohibitions": [
    "No code comments"
   ]
  }
 }
]
```

## Cells — current slice (preview)

```json
[
 {
  "id": "ku1212-a",
  "role": "docs",
  "lane": "tiny"
 },
 {
  "id": "ku1212-b",
  "role": "test",
  "lane": "tiny"
 }
]
```
