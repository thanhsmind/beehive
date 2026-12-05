# Transcript read scan

## Method

- Source: Claude Code transcripts under `~/.claude/projects/-mnt-data-Projects-goglbe-beehive*/`: the main checkout and every `--wt--` worktree directory of this repository.
- Sessions: 1323 top-level `*.jsonl` session files, plus 55 subagent transcripts under `<session>/subagents/`. The brief said about 559; the directories now hold 1323.
- Date range: 2026-11-05T04:21:59.155Z to 2026-12-05T06:53:02.923Z (earliest and latest `timestamp` field of any scanned line).
- Scanned 77578 `tool_use` blocks. 7855 were `Read` calls and 61266 were `Bash` calls. Nothing outside tool inputs was read, and no transcript text is recorded here.
- An open is one of: a `Read` whose `file_path` names a tracked path, or a `Bash` command segment (split on `|`, `||`, `&&`, `;` and newlines) whose program is `cat`, `head`, `tail`, `sed`, `rg`, `bat`, `less`, `more` or `nl` and whose path argument names a tracked path. A segment that names two files counts both. An `rg` segment counts only when it names exactly one path and that path is a file; `rg` over a directory or a glob is not an open.
- Paths are made repo-relative by stripping the main checkout, any `--wt--` worktree, and the `/home/thanhsmind/Projects/goglbe/beehive` root. Absolute paths outside the repo, `..` paths and paths with shell globs or variables are dropped.
- Mirrors count as one file: `.claude/skills/x` is `skills/x`, `.bee/playbooks/x` is `packages/bee/playbooks/x`, and `packages/bee/LEADER.md` is `.bee/LEADER.md`. `LEADER.md` (the project-owned file) stays separate from `.bee/LEADER.md`.
- Only `*.md` files under `skills/` are counted as skill text; `LICENSE.pstack`, `agents/*.yaml`, JSON and script templates are excluded, as are dotfiles.
- Sizes are bytes of the file in the current tree. The file set is `git ls-files` of the scanned trees, so a file deleted since a session ran shows only in the "Opened but not in the current tree" list.
- The `Sessions` column is the number of distinct transcript files that opened the file at least once.
- Limits: a file read through a different tool (`Grep` with a path, the `skillstation skill show` CLI, `skill_get`) is not an open here, and a `Read` of a file inside a subagent that was never logged is invisible. `skill_get` and `skillstation skill show` are counted separately in the skill table.
- The scan script is `.bee/tmp/transcript_read_scan.py` (ignored by git). Re-run: `python3 .bee/tmp/transcript_read_scan.py <repo-root> <output.md>`.

## Totals by area

| Area | Files in tree | Files opened at least once | Zero-open files | Total opens |
|------|---------------|----------------------------|-----------------|-------------|
| skills | 220 | 161 | 59 | 2017 |
| playbooks | 7 | 7 | 0 | 316 |
| leader | 2 | 2 | 0 | 878 |
| expertise | 28 | 7 | 21 | 176 |
| docs/specs | 19 | 8 | 11 | 32 |
| docs/handbook | 20 | 7 | 13 | 56 |
| docs/knowledge | 352 | 122 | 230 | 1582 |

## Top 20 by opens

| Rank | Path | Opens | Sessions | Bytes |
|------|------|-------|----------|-------|
| 1 | `.bee/LEADER.md` | 545 | 252 | 17221 |
| 2 | `LEADER.md` | 333 | 176 | 5184 |
| 3 | `skills/bee-hive/references/gates-and-delegation.md` | 216 | 97 | 47352 |
| 4 | `packages/bee/playbooks/handoff.md` | 145 | 76 | 3538 |
| 5 | `.bee/expertise/review.md` | 130 | 66 | 21436 |
| 6 | `skills/bee-swarming/SKILL.md` | 115 | 50 | 13627 |
| 7 | `docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md` | 100 | 38 | 55101 |
| 8 | `skills/bee-planning/SKILL.md` | 78 | 40 | 12896 |
| 9 | `skills/bee-hive/references/routing-and-contracts.md` | 77 | 31 | 34053 |
| 10 | `docs/knowledge/areas/hook-runtime/token-economy-of-injected-context.md` | 73 | 31 | 33070 |
| 11 | `docs/knowledge/areas/hook-runtime/write-guard-request-shapes.md` | 72 | 29 | 48608 |
| 12 | `skills/bee-shaping/references/context-template.md` | 62 | 32 | 3613 |
| 13 | `packages/bee/playbooks/verb-shapes.md` | 61 | 28 | 8027 |
| 14 | `docs/knowledge/areas/onboarding/host-project-artifacts.md` | 58 | 21 | 30691 |
| 15 | `packages/bee/playbooks/multi-session.md` | 53 | 24 | 1979 |
| 16 | `skills/bee-planning/playbooks/feature/feature.md` | 53 | 29 | 7818 |
| 17 | `docs/knowledge/areas/onboarding/skillstation-hub-skills-and-aliases.md` | 52 | 21 | 16226 |
| 18 | `skills/bee-verifying/SKILL.md` | 49 | 20 | 10587 |
| 19 | `skills/bee-planning/playbooks/bugfix/bug-fix.md` | 46 | 24 | 4340 |
| 20 | `skills/bee-swarming/references/swarming-reference.md` | 45 | 21 | 62850 |

## Skill tool invocations

`Skill` is the Claude Code Skill tool. `skill_get / show` counts `mcp__skillstation__skill_get` calls and `skillstation skill show <slug>` commands, by slug.

| Skill | Skill tool | skill_get / show | Opens of its files | Bytes of its files |
|-------|------------|------------------|--------------------|--------------------|
| bee-architect | 0 | 0 | 24 | 17124 |
| bee-arena | 0 | 0 | 9 | 6994 |
| bee-blast-radius | 0 | 0 | 9 | 5699 |
| bee-capturing | 10 | 0 | 101 | 50909 |
| bee-comment-review | 0 | 0 | 10 | 7649 |
| bee-curating | 0 | 0 | 6 | 4906 |
| bee-deploying | 0 | 6 | 39 | 8332 |
| bee-design | 0 | 1 | 0 | 0 |
| bee-design-charts | 0 | 0 | 2 | 0 |
| bee-design-web | 0 | 0 | 0 | 0 |
| bee-evolving | 0 | 0 | 6 | 16859 |
| bee-fanout | 0 | 0 | 16 | 4291 |
| bee-figure-it-out | 0 | 0 | 7 | 6474 |
| bee-formal-upkeep | 0 | 0 | 4 | 5891 |
| bee-formal-verifying | 0 | 0 | 4 | 10357 |
| bee-grooming | 0 | 0 | 6 | 17557 |
| bee-herding | 14 | 0 | 82 | 167400 |
| bee-herdr | 1 | 0 | 10 | 5098 |
| bee-hive | 61 | 0 | 376 | 141068 |
| bee-how | 0 | 11 | 46 | 9898 |
| bee-interrogate | 0 | 0 | 27 | 24494 |
| bee-knowledge-setup | 0 | 0 | 5 | 3055 |
| bee-knowledge-upkeep | 0 | 22 | 25 | 5152 |
| bee-planning | 38 | 4 | 461 | 193602 |
| bee-principle-attack-the-premise | 0 | 3 | 2 | 1346 |
| bee-principle-boundary-discipline | 0 | 0 | 2 | 1523 |
| bee-principle-build-the-lever | 0 | 0 | 8 | 2325 |
| bee-principle-chestertons-fence | 0 | 3 | 2 | 1137 |
| bee-principle-crash-site-versus-fault-site | 0 | 0 | 2 | 2004 |
| bee-principle-encode-lessons-in-structure | 0 | 0 | 4 | 2271 |
| bee-principle-exhaust-the-design-space | 0 | 0 | 2 | 1687 |
| bee-principle-experience-first | 0 | 0 | 2 | 1734 |
| bee-principle-explain-the-number | 0 | 2 | 1 | 1280 |
| bee-principle-foundational-thinking | 0 | 0 | 2 | 1648 |
| bee-principle-guard-the-context-window | 0 | 0 | 2 | 1604 |
| bee-principle-laziness-protocol | 0 | 0 | 2 | 1691 |
| bee-principle-lock-the-contract | 0 | 0 | 0 | 1355 |
| bee-principle-make-illegal-states-unrepresentable | 0 | 0 | 5 | 2925 |
| bee-principle-make-operations-idempotent | 0 | 0 | 2 | 1414 |
| bee-principle-migrate-callers-then-delete | 0 | 0 | 3 | 1350 |
| bee-principle-minimize-reader-load | 0 | 1 | 4 | 1691 |
| bee-principle-model-the-domain | 0 | 0 | 4 | 1692 |
| bee-principle-never-block-on-the-human | 0 | 0 | 2 | 1655 |
| bee-principle-never-invent-behavior-neither-side-has | 0 | 0 | 0 | 1285 |
| bee-principle-one-fact-one-home | 0 | 0 | 0 | 1325 |
| bee-principle-outcome-oriented-execution | 0 | 0 | 0 | 1440 |
| bee-principle-prove-it-works | 0 | 1 | 5 | 1568 |
| bee-principle-record-at-the-moment-of-settlement | 0 | 0 | 0 | 1279 |
| bee-principle-red-before-green | 0 | 1 | 5 | 1323 |
| bee-principle-redesign-from-first-principles | 0 | 0 | 0 | 1480 |
| bee-principle-reproduce-first | 0 | 0 | 2 | 1789 |
| bee-principle-separate-before-serializing-shared-state | 0 | 0 | 3 | 1506 |
| bee-principle-sequence-verifiable-units | 0 | 0 | 2 | 1795 |
| bee-principle-single-source-of-truth | 0 | 0 | 0 | 1214 |
| bee-principle-smallest-honest-shape | 0 | 0 | 0 | 1154 |
| bee-principle-split-never-shrink | 0 | 0 | 2 | 1180 |
| bee-principle-split-on-a-real-dependency | 0 | 0 | 1 | 1260 |
| bee-principle-subtract-before-you-add | 0 | 0 | 16 | 1439 |
| bee-principle-test-behavior-not-structure | 0 | 2 | 2 | 1586 |
| bee-principle-the-deletion-test | 0 | 0 | 5 | 1267 |
| bee-principle-the-rebuild-test | 0 | 0 | 2 | 1481 |
| bee-principle-verify-before-reporting | 0 | 0 | 0 | 1641 |
| bee-recall | 0 | 0 | 10 | 7037 |
| bee-reflect | 0 | 0 | 9 | 23140 |
| bee-researching | 6 | 2 | 33 | 36423 |
| bee-reviewing | 0 | 0 | 20 | 20066 |
| bee-shaping | 12 | 1 | 144 | 39470 |
| bee-show-me-your-work | 0 | 0 | 8 | 8392 |
| bee-swarming | 17 | 0 | 205 | 106403 |
| bee-tdd | 0 | 0 | 7 | 4334 |
| bee-teach | 0 | 1 | 14 | 14842 |
| bee-technical-writing | 5 | 0 | 18 | 22979 |
| bee-unslop | 0 | 4 | 10 | 13825 |
| bee-verify-upkeep | 0 | 6 | 37 | 7481 |
| bee-verifying | 0 | 0 | 49 | 19592 |
| bee-wayfinding | 1 | 0 | 23 | 20802 |
| bee-why | 0 | 2 | 25 | 11307 |
| bee-writing-skills | 0 | 0 | 21 | 26143 |
| create-formal-verification-skill | 0 | 3 | 2 | 0 |
| create-verification-skill | 0 | 0 | 0 | 0 |
| formal-cell-lifecycle | 0 | 0 | 1 | 0 |
| maintain-formal-verification-skill | 0 | 0 | 0 | 0 |
| maintain-verification-skill | 0 | 0 | 0 | 0 |
| skillstation-send | 2 | 0 | 0 | 0 |
| statechart | 0 | 8 | 4 | 0 |
| verify-app | 1 | 0 | 6 | 0 |
| waggledance-supervisor | 9 | 0 | 0 | 0 |

`skill_get / show` calls whose slug is not a skill directory in the tree (prose false positives, plugin skills, retired skills): 11.

## Every canonical file

### Leader files

| Path | Opens | Sessions | Bytes |
|------|-------|----------|-------|
| `.bee/LEADER.md` | 545 | 252 | 17221 |
| `LEADER.md` | 333 | 176 | 5184 |

### Playbooks

| Path | Opens | Sessions | Bytes |
|------|-------|----------|-------|
| `packages/bee/playbooks/handoff.md` | 145 | 76 | 3538 |
| `packages/bee/playbooks/verb-shapes.md` | 61 | 28 | 8027 |
| `packages/bee/playbooks/multi-session.md` | 53 | 24 | 1979 |
| `packages/bee/playbooks/bee-defects.md` | 32 | 18 | 824 |
| `packages/bee/playbooks/leader-detail.md` | 13 | 7 | 22287 |
| `packages/bee/playbooks/cross-project.md` | 11 | 7 | 1512 |
| `packages/bee/playbooks/cli-before-mcp.md` | 1 | 1 | 1550 |

### Expertise

| Path | Opens | Sessions | Bytes |
|------|-------|----------|-------|
| `.bee/expertise/review.md` | 130 | 66 | 21436 |
| `.bee/expertise/knowledge.md` | 24 | 10 | 17496 |
| `.bee/expertise/INDEX.md` | 7 | 3 | 6674 |
| `.bee/expertise/README.md` | 5 | 2 | 3079 |
| `.bee/expertise/debugging.md` | 4 | 2 | 18003 |
| `.bee/expertise/review-author.md` | 4 | 3 | 4863 |
| `.bee/expertise/tests.md` | 2 | 1 | 30502 |
| `.bee/expertise/apis.md` | 0 | 0 | 17058 |
| `.bee/expertise/architecture.md` | 0 | 0 | 25609 |
| `.bee/expertise/data.md` | 0 | 0 | 16867 |
| `.bee/expertise/decisions.md` | 0 | 0 | 12482 |
| `.bee/expertise/documentation.md` | 0 | 0 | 12631 |
| `.bee/expertise/frontend.md` | 0 | 0 | 17994 |
| `.bee/expertise/knowledge/patterns/attribution-that-survives-rewrites.md` | 0 | 0 | 2803 |
| `.bee/expertise/knowledge/patterns/rules-that-ship-as-a-check.md` | 0 | 0 | 3216 |
| `.bee/expertise/merges.md` | 0 | 0 | 6623 |
| `.bee/expertise/operations.md` | 0 | 0 | 18708 |
| `.bee/expertise/performance.md` | 0 | 0 | 18700 |
| `.bee/expertise/planning.md` | 0 | 0 | 22883 |
| `.bee/expertise/security.md` | 0 | 0 | 20016 |
| `.bee/expertise/static-rules.md` | 0 | 0 | 5431 |
| `.bee/expertise/tests/patterns/asserting-on-generated-output.md` | 0 | 0 | 2199 |
| `.bee/expertise/tests/patterns/comparing-structured-data.md` | 0 | 0 | 2629 |
| `.bee/expertise/tests/patterns/differential-testing.md` | 0 | 0 | 3391 |
| `.bee/expertise/tests/patterns/environment-limited-tests.md` | 0 | 0 | 2838 |
| `.bee/expertise/tests/patterns/pinning-against-a-live-oracle.md` | 0 | 0 | 2963 |
| `.bee/expertise/tests/patterns/proving-the-code-under-test-ran.md` | 0 | 0 | 2589 |
| `.bee/expertise/thinking.md` | 0 | 0 | 19477 |

### docs/specs

| Path | Opens | Sessions | Bytes |
|------|-------|----------|-------|
| `docs/specs/workflow-state.md` | 10 | 2 | 35758 |
| `docs/specs/reading-map.md` | 6 | 2 | 22174 |
| `docs/specs/slp-supervisor-lead-peer/slp-supervisor-lead-peer.md` | 4 | 2 | 16181 |
| `docs/specs/system-overview.md` | 4 | 2 | 813 |
| `docs/specs/hook-runtime.md` | 2 | 1 | 22307 |
| `docs/specs/okf-profile.md` | 2 | 1 | 6647 |
| `docs/specs/test-simple.md` | 2 | 1 | 2993 |
| `docs/specs/worktree-parallelism.md` | 2 | 1 | 6523 |
| `docs/specs/advisor-protocol.md` | 0 | 0 | 5416 |
| `docs/specs/decision-memory.md` | 0 | 0 | 2696 |
| `docs/specs/doctrine-layer.md` | 0 | 0 | 9363 |
| `docs/specs/feedback-digest.md` | 0 | 0 | 8111 |
| `docs/specs/onboarding.md` | 0 | 0 | 15366 |
| `docs/specs/performance-log.md` | 0 | 0 | 6346 |
| `docs/specs/porcelain.md` | 0 | 0 | 2685 |
| `docs/specs/prompt-files.md` | 0 | 0 | 1380 |
| `docs/specs/slp-supervisor-lead-peer/slp-supervisor-lead-peer-detail.md` | 0 | 0 | 42379 |
| `docs/specs/verify-pipeline.md` | 0 | 0 | 4461 |
| `docs/specs/worktree-first.md` | 0 | 0 | 2266 |

### docs/handbook

| Path | Opens | Sessions | Bytes |
|------|-------|----------|-------|
| `docs/handbook/register.md` | 24 | 3 | 48729 |
| `docs/handbook/waggledance-completion-report.md` | 13 | 8 | 2836 |
| `docs/handbook/stages/swarming.md` | 10 | 4 | 7252 |
| `docs/handbook/architecture-map.md` | 5 | 3 | 14180 |
| `docs/handbook/index.md` | 2 | 1 | 9181 |
| `docs/handbook/stages/planning.md` | 1 | 1 | 6986 |
| `docs/handbook/stages/reviewing.md` | 1 | 1 | 3714 |
| `docs/handbook/evolving.md` | 0 | 0 | 7863 |
| `docs/handbook/overview.md` | 0 | 0 | 17097 |
| `docs/handbook/stages/compounding.md` | 0 | 0 | 4330 |
| `docs/handbook/stages/executing.md` | 0 | 0 | 5315 |
| `docs/handbook/stages/exploring.md` | 0 | 0 | 3465 |
| `docs/handbook/stages/hive.md` | 0 | 0 | 6337 |
| `docs/handbook/stages/scribing.md` | 0 | 0 | 3372 |
| `docs/handbook/using-as-planner.md` | 0 | 0 | 7181 |
| `docs/handbook/writing-skills-references/checklist-examples.md` | 0 | 0 | 1562 |
| `docs/handbook/writing-skills-references/creation-log-template.md` | 0 | 0 | 4112 |
| `docs/handbook/writing-skills-references/pressure-test-template.md` | 0 | 0 | 7430 |
| `docs/handbook/writing-skills-references/rationalization-table.md` | 0 | 0 | 911 |
| `docs/handbook/writing-skills.md` | 0 | 0 | 7328 |

### Skills

| Path | Opens | Sessions | Bytes |
|------|-------|----------|-------|
| `skills/bee-hive/references/gates-and-delegation.md` | 216 | 97 | 47352 |
| `skills/bee-swarming/SKILL.md` | 115 | 50 | 13627 |
| `skills/bee-planning/SKILL.md` | 78 | 40 | 12896 |
| `skills/bee-hive/references/routing-and-contracts.md` | 77 | 31 | 34053 |
| `skills/bee-shaping/references/context-template.md` | 62 | 32 | 3613 |
| `skills/bee-planning/playbooks/feature/feature.md` | 53 | 29 | 7818 |
| `skills/bee-verifying/SKILL.md` | 49 | 20 | 10587 |
| `skills/bee-planning/playbooks/bugfix/bug-fix.md` | 46 | 24 | 4340 |
| `skills/bee-swarming/references/swarming-reference.md` | 45 | 21 | 62850 |
| `skills/bee-capturing/SKILL.md` | 44 | 18 | 11462 |
| `skills/bee-how/SKILL.md` | 44 | 25 | 1996 |
| `skills/bee-planning/playbooks/bugfix.md` | 43 | 25 | 568 |
| `skills/bee-verify-upkeep/SKILL.md` | 37 | 20 | 7481 |
| `skills/bee-shaping/SKILL.md` | 36 | 16 | 12067 |
| `skills/bee-hive/SKILL.md` | 33 | 17 | 7537 |
| `skills/bee-swarming/references/worker-details.md` | 32 | 12 | 21508 |
| `skills/bee-planning/playbooks/session/index.md` | 28 | 16 | 3492 |
| `skills/bee-deploying/SKILL.md` | 27 | 10 | 6569 |
| `skills/bee-hive/references/onboarding.md` | 27 | 7 | 11043 |
| `skills/bee-knowledge-upkeep/SKILL.md` | 25 | 12 | 5152 |
| `skills/bee-planning/playbooks/release/release.md` | 25 | 13 | 680 |
| `skills/bee-why/SKILL.md` | 23 | 10 | 2179 |
| `skills/bee-capturing/references/area-spec.md` | 22 | 11 | 20065 |
| `skills/bee-planning/playbooks/feature.md` | 22 | 11 | 1167 |
| `skills/bee-shaping/references/shaping-reference.md` | 21 | 10 | 5955 |
| `skills/bee-herding/references/role-dispatch.md` | 20 | 18 | 12137 |
| `skills/bee-writing-skills/SKILL.md` | 20 | 9 | 6215 |
| `skills/bee-capturing/references/promotion.md` | 18 | 8 | 9857 |
| `skills/bee-shaping/references/gray-area-probes.md` | 18 | 7 | 3494 |
| `skills/bee-architect/SKILL.md` | 16 | 9 | 8692 |
| `skills/bee-fanout/SKILL.md` | 16 | 7 | 4291 |
| `skills/bee-interrogate/SKILL.md` | 16 | 10 | 6538 |
| `skills/bee-principle-subtract-before-you-add/SKILL.md` | 16 | 9 | 1439 |
| `skills/bee-reviewing/SKILL.md` | 16 | 7 | 10879 |
| `skills/bee-technical-writing/SKILL.md` | 16 | 5 | 12890 |
| `skills/bee-capturing/references/concept-authoring.md` | 15 | 7 | 8398 |
| `skills/bee-hive/references/scout-and-ticks.md` | 14 | 9 | 24952 |
| `skills/bee-herding/references/role-dispatch-spawn.md` | 13 | 8 | 13521 |
| `skills/bee-herding/references/supervisor-prompt.md` | 13 | 6 | 14492 |
| `skills/bee-planning/playbooks/session/autonomous-run.md` | 13 | 7 | 3299 |
| `skills/bee-deploying/references/DEPLOY.template.md` | 12 | 5 | 1763 |
| `skills/bee-planning/references/cells.md` | 12 | 6 | 14748 |
| `skills/bee-researching/references/port-protocol.md` | 12 | 4 | 3983 |
| `skills/bee-wayfinding/SKILL.md` | 12 | 6 | 7424 |
| `skills/bee-herding/SKILL.md` | 11 | 7 | 7311 |
| `skills/bee-swarming/references/execute.md` | 11 | 6 | 7197 |
| `skills/bee-herdr/SKILL.md` | 10 | 4 | 5098 |
| `skills/bee-recall/SKILL.md` | 10 | 5 | 7037 |
| `skills/bee-teach/SKILL.md` | 10 | 5 | 7233 |
| `skills/bee-wayfinding/references/wayfinding-reference.md` | 10 | 4 | 8623 |
| `skills/bee-arena/SKILL.md` | 9 | 6 | 6994 |
| `skills/bee-blast-radius/SKILL.md` | 9 | 6 | 5699 |
| `skills/bee-hive/references/go-mode.md` | 9 | 6 | 13238 |
| `skills/bee-planning/playbooks/docs/docs.md` | 9 | 6 | 780 |
| `skills/bee-planning/playbooks/release.md` | 9 | 6 | 533 |
| `skills/bee-planning/playbooks/session/pause-safely.md` | 9 | 7 | 2577 |
| `skills/bee-planning/playbooks/spike.md` | 9 | 4 | 736 |
| `skills/bee-reflect/SKILL.md` | 9 | 4 | 6951 |
| `skills/bee-researching/SKILL.md` | 9 | 4 | 5048 |
| `skills/bee-planning/playbooks/docs.md` | 8 | 5 | 856 |
| `skills/bee-principle-build-the-lever/SKILL.md` | 8 | 5 | 2325 |
| `skills/bee-show-me-your-work/SKILL.md` | 8 | 6 | 8392 |
| `skills/bee-unslop/SKILL.md` | 8 | 5 | 8629 |
| `skills/bee-comment-review/SKILL.md` | 7 | 4 | 4566 |
| `skills/bee-figure-it-out/SKILL.md` | 7 | 4 | 6474 |
| `skills/bee-herding/references/role-bootstrap.md` | 7 | 3 | 4684 |
| `skills/bee-herding/references/role-merge.md` | 7 | 4 | 15829 |
| `skills/bee-planning/playbooks/spike/prototype.md` | 7 | 5 | 4349 |
| `skills/bee-planning/references/plan-artifact.md` | 7 | 6 | 15219 |
| `skills/bee-tdd/SKILL.md` | 7 | 4 | 4334 |
| `skills/bee-curating/SKILL.md` | 6 | 3 | 4906 |
| `skills/bee-planning/playbooks/docs/authoring-a-skill.md` | 6 | 5 | 1704 |
| `skills/bee-planning/playbooks/refactor/refactoring.md` | 6 | 4 | 5400 |
| `skills/bee-planning/playbooks/session/orchestrate.md` | 6 | 4 | 16583 |
| `skills/bee-planning/playbooks/session/worktree-cleanup.md` | 6 | 4 | 3272 |
| `skills/bee-researching/references/research-brief-template.md` | 6 | 3 | 1849 |
| `skills/verify-app/SKILL.md` | 6 | 3 | None |
| `skills/bee-interrogate/references/reviewer-prompt.md` | 5 | 3 | 3266 |
| `skills/bee-knowledge-setup/SKILL.md` | 5 | 3 | 3055 |
| `skills/bee-planning/playbooks/perf/perf-issue.md` | 5 | 3 | 5727 |
| `skills/bee-planning/playbooks/refactor.md` | 5 | 3 | 1098 |
| `skills/bee-planning/playbooks/research.md` | 5 | 5 | 1921 |
| `skills/bee-planning/playbooks/session/babysit.md` | 5 | 3 | 8418 |
| `skills/bee-principle-make-illegal-states-unrepresentable/SKILL.md` | 5 | 3 | 2925 |
| `skills/bee-principle-prove-it-works/SKILL.md` | 5 | 3 | 1568 |
| `skills/bee-principle-red-before-green/SKILL.md` | 5 | 3 | 1323 |
| `skills/bee-principle-the-deletion-test/SKILL.md` | 5 | 2 | 1267 |
| `skills/bee-shaping/references/implement-plan-template.md` | 5 | 2 | 8064 |
| `skills/bee-architect/references/rationale-template.md` | 4 | 3 | 3124 |
| `skills/bee-architect/references/runner-prompt.md` | 4 | 3 | 3364 |
| `skills/bee-evolving/SKILL.md` | 4 | 3 | 8988 |
| `skills/bee-formal-upkeep/SKILL.md` | 4 | 3 | 5891 |
| `skills/bee-grooming/SKILL.md` | 4 | 2 | 6020 |
| `skills/bee-interrogate/references/lead-judgment.md` | 4 | 2 | 4123 |
| `skills/bee-planning/playbooks/feature/multi-phase-plan.md` | 4 | 3 | 12945 |
| `skills/bee-planning/playbooks/perf.md` | 4 | 2 | 981 |
| `skills/bee-planning/playbooks/perf/hillclimb.md` | 4 | 2 | 5978 |
| `skills/bee-planning/playbooks/research/investigation.md` | 4 | 2 | 3001 |
| `skills/bee-planning/playbooks/session/autopilot-stack.md` | 4 | 3 | 5728 |
| `skills/bee-planning/playbooks/session/session-pickup.md` | 4 | 3 | 2668 |
| `skills/bee-planning/references/design-sketch.md` | 4 | 2 | 7966 |
| `skills/bee-principle-encode-lessons-in-structure/SKILL.md` | 4 | 3 | 2271 |
| `skills/bee-principle-minimize-reader-load/SKILL.md` | 4 | 2 | 1691 |
| `skills/bee-principle-model-the-domain/SKILL.md` | 4 | 2 | 1692 |
| `skills/bee-researching/references/research-protocol.md` | 4 | 2 | 4059 |
| `skills/bee-reviewing/references/reviewing-reference.md` | 4 | 3 | 9187 |
| `skills/bee-teach/CREATION-LOG.md` | 4 | 2 | 7609 |
| `skills/statechart/SKILL.md` | 4 | 2 | None |
| `skills/bee-comment-review/references/comment-reviewer.md` | 3 | 2 | 3083 |
| `skills/bee-formal-verifying/SKILL.md` | 3 | 3 | 7127 |
| `skills/bee-herding/references/dispatch-prompt.md` | 3 | 2 | 717 |
| `skills/bee-herding/references/route-prompt.md` | 3 | 1 | 15332 |
| `skills/bee-principle-migrate-callers-then-delete/SKILL.md` | 3 | 2 | 1350 |
| `skills/bee-principle-separate-before-serializing-shared-state/SKILL.md` | 3 | 2 | 1506 |
| `skills/bee-capturing/references/citations.md` | 2 | 1 | 1127 |
| `skills/bee-design-charts/SKILL.md` | 2 | 1 | None |
| `skills/bee-evolving/references/provenance.md` | 2 | 1 | 1782 |
| `skills/bee-grooming/references/grooming-reference.md` | 2 | 1 | 11537 |
| `skills/bee-herding/references/wave-runs.md` | 2 | 1 | 4883 |
| `skills/bee-how/CREATION-LOG.md` | 2 | 1 | 7902 |
| `skills/bee-interrogate/references/rubric.md` | 2 | 1 | 5096 |
| `skills/bee-planning/playbooks/content.md` | 2 | 1 | 564 |
| `skills/bee-planning/playbooks/session/autopilot-full.md` | 2 | 1 | 6234 |
| `skills/bee-planning/references/edge-dimensions.md` | 2 | 1 | 3833 |
| `skills/bee-principle-attack-the-premise/SKILL.md` | 2 | 2 | 1346 |
| `skills/bee-principle-boundary-discipline/SKILL.md` | 2 | 2 | 1523 |
| `skills/bee-principle-chestertons-fence/SKILL.md` | 2 | 1 | 1137 |
| `skills/bee-principle-crash-site-versus-fault-site/SKILL.md` | 2 | 1 | 2004 |
| `skills/bee-principle-exhaust-the-design-space/SKILL.md` | 2 | 1 | 1687 |
| `skills/bee-principle-experience-first/SKILL.md` | 2 | 1 | 1734 |
| `skills/bee-principle-foundational-thinking/SKILL.md` | 2 | 1 | 1648 |
| `skills/bee-principle-guard-the-context-window/SKILL.md` | 2 | 1 | 1604 |
| `skills/bee-principle-laziness-protocol/SKILL.md` | 2 | 1 | 1691 |
| `skills/bee-principle-make-operations-idempotent/SKILL.md` | 2 | 1 | 1414 |
| `skills/bee-principle-never-block-on-the-human/SKILL.md` | 2 | 1 | 1655 |
| `skills/bee-principle-reproduce-first/SKILL.md` | 2 | 2 | 1789 |
| `skills/bee-principle-sequence-verifiable-units/SKILL.md` | 2 | 1 | 1795 |
| `skills/bee-principle-split-never-shrink/SKILL.md` | 2 | 1 | 1180 |
| `skills/bee-principle-test-behavior-not-structure/SKILL.md` | 2 | 1 | 1586 |
| `skills/bee-principle-the-rebuild-test/SKILL.md` | 2 | 1 | 1481 |
| `skills/bee-researching/references/trace.md` | 2 | 1 | 9959 |
| `skills/bee-shaping/references/mini-brief-template.md` | 2 | 1 | 1706 |
| `skills/bee-swarming/references/provenance.md` | 2 | 1 | 1221 |
| `skills/bee-technical-writing/CREATION-LOG.md` | 2 | 1 | 10089 |
| `skills/bee-unslop/CREATION-LOG.md` | 2 | 1 | 5196 |
| `skills/bee-why/CREATION-LOG.md` | 2 | 1 | 9128 |
| `skills/create-formal-verification-skill/SKILL.md` | 2 | 1 | None |
| `skills/bee-formal-verifying/references/statechart.md` | 1 | 1 | 3230 |
| `skills/bee-herding/README.md` | 1 | 1 | 12534 |
| `skills/bee-herding/references/merge-prompt.md` | 1 | 1 | 897 |
| `skills/bee-herding/references/operational-invariants.md` | 1 | 1 | 37839 |
| `skills/bee-planning/playbooks/refactor/visual-parity.md` | 1 | 1 | 2239 |
| `skills/bee-planning/playbooks/research/eval.md` | 1 | 1 | 4553 |
| `skills/bee-planning/playbooks/session/shipping.md` | 1 | 1 | 4540 |
| `skills/bee-planning/references/provenance.md` | 1 | 1 | 1590 |
| `skills/bee-planning/references/steer-recipes.md` | 1 | 1 | 1737 |
| `skills/bee-principle-explain-the-number/SKILL.md` | 1 | 1 | 1280 |
| `skills/bee-principle-split-on-a-real-dependency/SKILL.md` | 1 | 1 | 1260 |
| `skills/bee-wayfinding/CREATION-LOG.md` | 1 | 1 | 4755 |
| `skills/bee-writing-skills/references/pressure-test-template.md` | 1 | 1 | 7520 |
| `skills/formal-cell-lifecycle/SKILL.md` | 1 | 1 | None |
| `skills/bee-architect/references/design-red-flags.md` | 0 | 0 | 1944 |
| `skills/bee-design-web/SKILL.md` | 0 | 0 | None |
| `skills/bee-design/SKILL.md` | 0 | 0 | None |
| `skills/bee-evolving/CREATION-LOG.md` | 0 | 0 | 6089 |
| `skills/bee-herding/references/dispatch-dry-run.md` | 0 | 0 | 15001 |
| `skills/bee-herding/references/spawn-proof.md` | 0 | 0 | 12223 |
| `skills/bee-hive/references/provenance.md` | 0 | 0 | 2893 |
| `skills/bee-interrogate/references/code-quality-review.md` | 0 | 0 | 5471 |
| `skills/bee-planning/playbooks/content/content.md` | 0 | 0 | 1044 |
| `skills/bee-planning/playbooks/research/runtime-forensics.md` | 0 | 0 | 2259 |
| `skills/bee-planning/playbooks/research/trace-forensics.md` | 0 | 0 | 2975 |
| `skills/bee-planning/playbooks/session/opening-a-pr.md` | 0 | 0 | 4586 |
| `skills/bee-principle-lock-the-contract/SKILL.md` | 0 | 0 | 1355 |
| `skills/bee-principle-never-invent-behavior-neither-side-has/SKILL.md` | 0 | 0 | 1285 |
| `skills/bee-principle-one-fact-one-home/SKILL.md` | 0 | 0 | 1325 |
| `skills/bee-principle-outcome-oriented-execution/SKILL.md` | 0 | 0 | 1440 |
| `skills/bee-principle-record-at-the-moment-of-settlement/SKILL.md` | 0 | 0 | 1279 |
| `skills/bee-principle-redesign-from-first-principles/SKILL.md` | 0 | 0 | 1480 |
| `skills/bee-principle-single-source-of-truth/SKILL.md` | 0 | 0 | 1214 |
| `skills/bee-principle-smallest-honest-shape/SKILL.md` | 0 | 0 | 1154 |
| `skills/bee-principle-verify-before-reporting/SKILL.md` | 0 | 0 | 1641 |
| `skills/bee-reflect/references/divergent-reviewer.md` | 0 | 0 | 3946 |
| `skills/bee-reflect/references/judgment-reviewer.md` | 0 | 0 | 3312 |
| `skills/bee-reflect/references/synthesizer.md` | 0 | 0 | 4146 |
| `skills/bee-reflect/references/tooling-reviewer.md` | 0 | 0 | 4785 |
| `skills/bee-researching/references/provenance.md` | 0 | 0 | 11525 |
| `skills/bee-shaping/references/walkthrough-template.md` | 0 | 0 | 4571 |
| `skills/bee-verifying/references/feature-map-example/README.md` | 0 | 0 | 2601 |
| `skills/bee-verifying/references/feature-map-example/create-note.md` | 0 | 0 | 2926 |
| `skills/bee-verifying/references/feature-map-example/search.md` | 0 | 0 | 3478 |
| `skills/bee-writing-skills/CREATION-LOG.md` | 0 | 0 | 1953 |
| `skills/bee-writing-skills/references/checklist-examples.md` | 0 | 0 | 1305 |
| `skills/bee-writing-skills/references/creation-log-template.md` | 0 | 0 | 3966 |
| `skills/bee-writing-skills/references/prompt-style.md` | 0 | 0 | 2818 |
| `skills/bee-writing-skills/references/provenance.md` | 0 | 0 | 1455 |
| `skills/bee-writing-skills/references/rationalization-table.md` | 0 | 0 | 911 |
| `skills/create-verification-skill/SKILL.md` | 0 | 0 | None |
| `skills/create-verification-skill/references/feature-map-example/README.md` | 0 | 0 | None |
| `skills/create-verification-skill/references/feature-map-example/create-note.md` | 0 | 0 | None |
| `skills/create-verification-skill/references/feature-map-example/search.md` | 0 | 0 | None |
| `skills/maintain-formal-verification-skill/SKILL.md` | 0 | 0 | None |
| `skills/maintain-verification-skill/SKILL.md` | 0 | 0 | None |
| `skills/verify-app/features/README.md` | 0 | 0 | None |
| `skills/verify-app/features/cells-and-proof.md` | 0 | 0 | None |
| `skills/verify-app/features/codex-runtime.md` | 0 | 0 | None |
| `skills/verify-app/features/comment-guard.md` | 0 | 0 | None |
| `skills/verify-app/features/config-layers.md` | 0 | 0 | None |
| `skills/verify-app/features/feature-gates.md` | 0 | 0 | None |
| `skills/verify-app/features/onboard.md` | 0 | 0 | None |
| `skills/verify-app/features/orient-and-status.md` | 0 | 0 | None |
| `skills/verify-app/features/pi-harness-dispatch.md` | 0 | 0 | None |
| `skills/verify-app/features/pi-hat-wave.md` | 0 | 0 | None |
| `skills/verify-app/features/pi-runtime.md` | 0 | 0 | None |
| `skills/verify-app/features/semantic-role-routing.md` | 0 | 0 | None |
| `skills/verify-app/features/worker-outward-guard.md` | 0 | 0 | None |
| `skills/verify-app/features/worktree-and-close.md` | 0 | 0 | None |
| `skills/verify-app/fixtures/context-no-read-set.md` | 0 | 0 | None |
| `skills/verify-app/fixtures/demo-note-plan.md` | 0 | 0 | None |
| `skills/verify-app/fixtures/role-plan-v2.md` | 0 | 0 | None |

### docs/knowledge (opened files only)

352 files in the tree; 122 opened at least once; the rest are zero-open (not listed one by one, count in the totals table).

<!-- bee:not-a-deferral: a table of file paths and counts; a path such as deferred-work-queue.md names a file, not a promise to act -->
| Path | Opens | Sessions | Bytes |
|------|-------|----------|-------|
| `docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md` | 100 | 38 | 55101 |
| `docs/knowledge/areas/hook-runtime/token-economy-of-injected-context.md` | 73 | 31 | 33070 |
| `docs/knowledge/areas/hook-runtime/write-guard-request-shapes.md` | 72 | 29 | 48608 |
| `docs/knowledge/areas/onboarding/host-project-artifacts.md` | 58 | 21 | 30691 |
| `docs/knowledge/areas/onboarding/skillstation-hub-skills-and-aliases.md` | 52 | 21 | 16226 |
| `docs/knowledge/areas/okf-profile/overview.md` | 44 | 16 | 16325 |
| `docs/knowledge/areas/verify-pipeline/suite-topology-and-discovery.md` | 44 | 8 | 22651 |
| `docs/knowledge/areas/hook-runtime/overview.md` | 42 | 17 | 19329 |
| `docs/knowledge/areas/workflow-state/gates.md` | 41 | 16 | 74494 |
| `docs/knowledge/areas/okf-profile/freshness-and-document-homes.md` | 40 | 15 | 17583 |
| `docs/knowledge/areas/workflow-state/cells-completion-judge-and-archive.md` | 35 | 14 | 69264 |
| `docs/knowledge/areas/doctrine-layer/model-roles-and-escalation.md` | 34 | 9 | 35270 |
| `docs/knowledge/areas/doctrine-layer/lane-and-working-discipline.md` | 32 | 9 | 36442 |
| `docs/knowledge/areas/okf-profile/context-and-promote.md` | 30 | 7 | 36048 |
| `docs/knowledge/areas/workflow-state/dispatch.md` | 30 | 12 | 38159 |
| `docs/knowledge/areas/workflow-state/workspace-protocol.md` | 30 | 10 | 15137 |
| `docs/knowledge/areas/human-mailbox/overview.md` | 29 | 12 | 29136 |
| `docs/knowledge/areas/bee-herding/waves-and-occupancy.md` | 28 | 6 | 22395 |
| `docs/knowledge/areas/worktree-parallelism/returning-and-the-merge-gate.md` | 27 | 10 | 69969 |
| `docs/knowledge/areas/hook-runtime/catalog-projections-and-activation.md` | 25 | 9 | 38315 |
| `docs/knowledge/areas/okf-profile/critical-bar.md` | 24 | 6 | 15567 |
| `docs/knowledge/areas/bee-herding/the-paseo-channel.md` | 23 | 8 | 43734 |
| `docs/knowledge/areas/bee-herding/the-run-verb-and-worker-outcomes.md` | 23 | 9 | 67168 |
| `docs/knowledge/areas/bee-herding/thin-peer-boot.md` | 23 | 13 | 8061 |
| `docs/knowledge/areas/bee-herding/claude-session-transport.md` | 22 | 8 | 11669 |
| `docs/knowledge/areas/workflow-state/claims-and-ownership.md` | 22 | 5 | 30119 |
| `docs/knowledge/areas/hook-runtime/advisories-and-turn-control.md` | 21 | 6 | 15737 |
| `docs/knowledge/index.md` | 21 | 10 | 19177 |
| `docs/knowledge/areas/decision-memory/owner-brief-contract.md` | 20 | 7 | 11395 |
| `docs/knowledge/areas/advisor-protocol/consult-loop.md` | 19 | 9 | 3000 |
| `docs/knowledge/areas/hook-runtime/hook-runtime-the-worker-outward-guard.md` | 19 | 8 | 15222 |
| `docs/knowledge/areas/hook-runtime/the-agy-belt.md` | 18 | 7 | 9829 |
| `docs/knowledge/areas/decision-memory/audit-log.md` | 17 | 11 | 5531 |
| `docs/knowledge/areas/decision-memory/overview.md` | 17 | 7 | 25004 |
| `docs/knowledge/areas/doctrine-layer/per-task-route-tester-pairing-and-proof-floors.md` | 16 | 8 | 7231 |
| `docs/knowledge/areas/rust-runtime/command-surface.md` | 16 | 7 | 20652 |
| `docs/knowledge/areas/rust-runtime/output-spill.md` | 15 | 5 | 4292 |
| `docs/knowledge/areas/verify-pipeline/overview.md` | 15 | 7 | 22078 |
| `docs/knowledge/areas/workflow-state/overview.md` | 15 | 5 | 54827 |
| `docs/knowledge/areas/workflow-state/sessions-lanes-and-identity.md` | 14 | 7 | 61713 |
| `docs/knowledge/areas/workflow-state/workflow-records-and-projections.md` | 14 | 2 | 87342 |
| `docs/knowledge/areas/doctrine-layer/situation-layer-class-index-session-group-and-parity-fence.md` | 11 | 8 | 10074 |
| `docs/knowledge/areas/hook-runtime/argv-decidable-refusals-precede-the-stdin-read.md` | 11 | 6 | 2133 |
| `docs/knowledge/areas/workflow-state/dissent-and-the-verdict-duty.md` | 11 | 3 | 23286 |
| `docs/knowledge/areas/workflow-state/outcome-scorecard.md` | 11 | 5 | 5457 |
| `docs/knowledge/areas/workflow-state/close-usage-record.md` | 10 | 6 | 7652 |
| `docs/knowledge/areas/workflow-state/prompt-work-record.md` | 10 | 4 | 5298 |
| `docs/knowledge/areas/workflow-state/merge-readiness.md` | 9 | 3 | 18462 |
| `docs/knowledge/areas/feedback-digest/ranking-and-self-improvement.md` | 8 | 7 | 13266 |
| `docs/knowledge/areas/okf-profile/concept-model-and-authoring.md` | 8 | 2 | 29451 |
| `docs/knowledge/areas/onboarding/onboarding-design-packs-the-design-role-and-the-design-gate.md` | 8 | 4 | 13951 |
| `docs/knowledge/areas/onboarding/repo-local-guardrails.md` | 8 | 5 | 15296 |
| `docs/knowledge/areas/workflow-state/cells-authoring-and-revision.md` | 8 | 4 | 38468 |
| `docs/knowledge/areas/worktree-parallelism/path-identity.md` | 8 | 4 | 8460 |
| `docs/knowledge/patterns/20260723-pinned-readonly-type-vs-execution-dispatch.md` | 8 | 3 | 2320 |
| `docs/knowledge/areas/hook-runtime/governed-paths-and-the-intake-gate.md` | 7 | 5 | 48739 |
| `docs/knowledge/areas/rust-runtime/prompt-files-and-learned-context.md` | 7 | 4 | 9664 |
| `docs/knowledge/areas/workflow-state/worktree-isolation.md` | 6 | 4 | 17541 |
| `docs/knowledge/patterns/20260715-shipping-a-lib-file-means-shipping-the-manifest.md` | 6 | 3 | 10021 |
| `docs/knowledge/patterns/20260821-a-faked-seam-hides-the-parse.md` | 6 | 1 | 2942 |
| `docs/knowledge/areas/bee-herding/index.md` | 5 | 3 | 5219 |
| `docs/knowledge/areas/okf-profile/index.md` | 5 | 3 | 4073 |
| `docs/knowledge/areas/rust-runtime/overview.md` | 5 | 3 | 18684 |
| `docs/knowledge/areas/verify-pipeline/verify-pipeline-skill-trigger-cases.md` | 5 | 3 | 7826 |
| `docs/knowledge/areas/workflow-state/index.md` | 5 | 2 | 13743 |
| `docs/knowledge/patterns/20260831-prose-that-recommends-a-shape-drifts-from-the-resolver-that-computes-it.md` | 5 | 2 | 3449 |
| `docs/knowledge/patterns/20261112-verify-harness-sandbox-leaks-into-the-real-environment.md` | 5 | 3 | 2093 |
| `docs/knowledge/areas/advisor-protocol/blind-lanes-and-the-convergence-dossier.md` | 4 | 1 | 12999 |
| `docs/knowledge/areas/bee-herding/overview.md` | 4 | 1 | 32129 |
| `docs/knowledge/areas/hook-runtime/doc-viewer-links-in-agent-briefings.md` | 4 | 1 | 6224 |
| `docs/knowledge/areas/index.md` | 4 | 2 | 1467 |
| `docs/knowledge/areas/okf-profile/conformance-check.md` | 4 | 2 | 14808 |
| `docs/knowledge/areas/project/overview.md` | 4 | 2 | 8771 |
| `docs/knowledge/areas/worktree-parallelism/pruning-dead-worktrees.md` | 4 | 2 | 17706 |
| `docs/knowledge/log.md` | 4 | 2 | 55550 |
| `docs/knowledge/patterns/20260805-source-that-ships-without-reinstalling-the-binary-the-hooks-call-is-inert.md` | 4 | 3 | 3461 |
| `docs/knowledge/patterns/20260902-pin-a-settled-contract-with-a-test-never-a-provisional-one.md` | 4 | 1 | 3073 |
| `docs/knowledge/patterns/20261027-a-dispatched-stage-that-fails-preflight-gets-run-inline-by-the-leader-and-the-preflight-never-gets-fixed.md` | 4 | 3 | 5893 |
| `docs/knowledge/areas/decision-memory/decision-memory-the-leader-triages-proposed-pbis-the-owner-gets-only-owner-only-calls.md` | 3 | 2 | 2926 |
| `docs/knowledge/areas/doctrine-layer/index.md` | 3 | 2 | 5888 |
| `docs/knowledge/areas/doctrine-layer/placement-and-anchoring.md` | 3 | 2 | 21427 |
| `docs/knowledge/areas/hook-runtime/pi-version-pin-and-capability-audit.md` | 3 | 2 | 37111 |
| `docs/knowledge/areas/onboarding/hook-vendoring-import-closure-completeness-for-repo-local-gu.md` | 3 | 2 | 4448 |
| `docs/knowledge/areas/onboarding/installer-entrypoints-and-source-staging.md` | 3 | 2 | 12654 |
| `docs/knowledge/areas/onboarding/managed-ignore-section.md` | 3 | 1 | 8135 |
| `docs/knowledge/areas/workflow-state/deferred-work-queue.md` | 3 | 2 | 16782 |
| `docs/knowledge/areas/bee-herding/presence-wake-reports-and-earned-autonomy.md` | 2 | 2 | 9298 |
| `docs/knowledge/areas/bee-herding/the-mailbox-broker.md` | 2 | 1 | 11810 |
| `docs/knowledge/areas/bee-herding/the-supervisor-observer-and-its-interventions.md` | 2 | 1 | 24484 |
| `docs/knowledge/areas/decision-memory/backlog-store.md` | 2 | 1 | 10853 |
| `docs/knowledge/areas/doctrine-layer/delegation-threshold.md` | 2 | 2 | 7500 |
| `docs/knowledge/areas/hook-runtime/post-compaction-orientation-and-the-compact-capsule.md` | 2 | 1 | 14353 |
| `docs/knowledge/areas/onboarding/distribution-source-exclusivity.md` | 2 | 1 | 12025 |
| `docs/knowledge/areas/rust-runtime/parity-and-conformance-proof-discipline.md` | 2 | 1 | 11633 |
| `docs/knowledge/areas/verify-pipeline/suite-result-cache.md` | 2 | 1 | 8676 |
| `docs/knowledge/areas/workflow-state/handoff.md` | 2 | 1 | 23540 |
| `docs/knowledge/areas/workflow-state/recovery.md` | 2 | 1 | 9813 |
| `docs/knowledge/areas/worktree-parallelism/control-plane-topology.md` | 2 | 1 | 32791 |
| `docs/knowledge/areas/worktree-parallelism/entering-creating-and-registering.md` | 2 | 1 | 18696 |
| `docs/knowledge/areas/worktree-parallelism/staging-mixing-ground.md` | 2 | 1 | 8811 |
| `docs/knowledge/areas/worktree-parallelism/store-tiers-and-where-it-lives.md` | 2 | 1 | 7704 |
| `docs/knowledge/patterns/20260714-a-fail-open-host-swallows-fail-closed-throws.md` | 2 | 1 | 1095 |
| `docs/knowledge/patterns/20260821-a-platform-job-red-on-a-build-error-is-an-unknown-number-of-failures.md` | 2 | 1 | 2731 |
| `docs/knowledge/patterns/20260822-a-skip-and-a-dedup-leave-the-same-array.md` | 2 | 1 | 2243 |
| `docs/knowledge/patterns/20260826-a-rule-living-in-n-places-needs-one-test-that-reads-all-n.md` | 2 | 1 | 2440 |
| `docs/knowledge/patterns/20260826-a-wrapper-on-path-is-not-the-binary-a-derivation-reads.md` | 2 | 1 | 2505 |
| `docs/knowledge/patterns/20260827-a-dead-worker-has-the-code-and-is-missing-the-last-mechanical-step.md` | 2 | 1 | 2477 |
| `docs/knowledge/patterns/20261114-a-fake-cli-test-that-resolves-anything-through-path-races-the-test-that-empties-path.md` | 2 | 2 | 2241 |
| `docs/knowledge/areas/bee-herding/handing-a-foreign-agent-its-brief.md` | 1 | 1 | 25575 |
| `docs/knowledge/areas/decision-memory/attribution.md` | 1 | 1 | 7238 |
| `docs/knowledge/areas/decision-memory/index.md` | 1 | 1 | 2656 |
| `docs/knowledge/areas/doctrine-layer/report-shape-and-counted-numbers.md` | 1 | 1 | 11919 |
| `docs/knowledge/areas/onboarding/index.md` | 1 | 1 | 4623 |
| `docs/knowledge/areas/onboarding/release-identity-and-version-parity.md` | 1 | 1 | 28442 |
| `docs/knowledge/areas/onboarding/status-display-vendoring.md` | 1 | 1 | 17178 |
| `docs/knowledge/areas/workflow-state/advisor-consult.md` | 1 | 1 | 9567 |
| `docs/knowledge/areas/workflow-state/cells-scheduling.md` | 1 | 1 | 8627 |
| `docs/knowledge/patterns/20260716-a-cell-dependency-in-the-wrong-field-name.md` | 1 | 1 | 1310 |
| `docs/knowledge/patterns/20260723-an-append-only-learning-artifact-transmits-obsolete-advice.md` | 1 | 1 | 3975 |
| `docs/knowledge/patterns/20260724-worktree-inherits-stale-cells.md` | 1 | 1 | 2891 |
| `docs/knowledge/patterns/20260818-a-green-count-is-not-evidence-that-your-new-test-ran.md` | 1 | 1 | 2272 |
| `docs/knowledge/patterns/20260828-bound-the-fix-ladder-when-a-lexical-rule-stands-in-for-a-semantic-claim.md` | 1 | 1 | 3191 |
<!-- /bee:not-a-deferral -->

## Zero-open files

### Leader files (0 of 2)

none

### Playbooks (0 of 7)

none

### Expertise (21 of 28)

- `.bee/expertise/apis.md` (17058 bytes)
- `.bee/expertise/architecture.md` (25609 bytes)
- `.bee/expertise/data.md` (16867 bytes)
- `.bee/expertise/decisions.md` (12482 bytes)
- `.bee/expertise/documentation.md` (12631 bytes)
- `.bee/expertise/frontend.md` (17994 bytes)
- `.bee/expertise/knowledge/patterns/attribution-that-survives-rewrites.md` (2803 bytes)
- `.bee/expertise/knowledge/patterns/rules-that-ship-as-a-check.md` (3216 bytes)
- `.bee/expertise/merges.md` (6623 bytes)
- `.bee/expertise/operations.md` (18708 bytes)
- `.bee/expertise/performance.md` (18700 bytes)
- `.bee/expertise/planning.md` (22883 bytes)
- `.bee/expertise/security.md` (20016 bytes)
- `.bee/expertise/static-rules.md` (5431 bytes)
- `.bee/expertise/tests/patterns/asserting-on-generated-output.md` (2199 bytes)
- `.bee/expertise/tests/patterns/comparing-structured-data.md` (2629 bytes)
- `.bee/expertise/tests/patterns/differential-testing.md` (3391 bytes)
- `.bee/expertise/tests/patterns/environment-limited-tests.md` (2838 bytes)
- `.bee/expertise/tests/patterns/pinning-against-a-live-oracle.md` (2963 bytes)
- `.bee/expertise/tests/patterns/proving-the-code-under-test-ran.md` (2589 bytes)
- `.bee/expertise/thinking.md` (19477 bytes)

### docs/specs (11 of 19)

- `docs/specs/advisor-protocol.md` (5416 bytes)
- `docs/specs/decision-memory.md` (2696 bytes)
- `docs/specs/doctrine-layer.md` (9363 bytes)
- `docs/specs/feedback-digest.md` (8111 bytes)
- `docs/specs/onboarding.md` (15366 bytes)
- `docs/specs/performance-log.md` (6346 bytes)
- `docs/specs/porcelain.md` (2685 bytes)
- `docs/specs/prompt-files.md` (1380 bytes)
- `docs/specs/slp-supervisor-lead-peer/slp-supervisor-lead-peer-detail.md` (42379 bytes)
- `docs/specs/verify-pipeline.md` (4461 bytes)
- `docs/specs/worktree-first.md` (2266 bytes)

### docs/handbook (13 of 20)

- `docs/handbook/evolving.md` (7863 bytes)
- `docs/handbook/overview.md` (17097 bytes)
- `docs/handbook/stages/compounding.md` (4330 bytes)
- `docs/handbook/stages/executing.md` (5315 bytes)
- `docs/handbook/stages/exploring.md` (3465 bytes)
- `docs/handbook/stages/hive.md` (6337 bytes)
- `docs/handbook/stages/scribing.md` (3372 bytes)
- `docs/handbook/using-as-planner.md` (7181 bytes)
- `docs/handbook/writing-skills-references/checklist-examples.md` (1562 bytes)
- `docs/handbook/writing-skills-references/creation-log-template.md` (4112 bytes)
- `docs/handbook/writing-skills-references/pressure-test-template.md` (7430 bytes)
- `docs/handbook/writing-skills-references/rationalization-table.md` (911 bytes)
- `docs/handbook/writing-skills.md` (7328 bytes)

### Skills (59 of 220)

Skills with every file at zero opens (14): `bee-design`, `bee-design-web`, `bee-principle-lock-the-contract`, `bee-principle-never-invent-behavior-neither-side-has`, `bee-principle-one-fact-one-home`, `bee-principle-outcome-oriented-execution`, `bee-principle-record-at-the-moment-of-settlement`, `bee-principle-redesign-from-first-principles`, `bee-principle-single-source-of-truth`, `bee-principle-smallest-honest-shape`, `bee-principle-verify-before-reporting`, `create-verification-skill`, `maintain-formal-verification-skill`, `maintain-verification-skill`

- `skills/bee-architect/references/design-red-flags.md` (1944 bytes)
- `skills/bee-design-web/SKILL.md` (None bytes)
- `skills/bee-design/SKILL.md` (None bytes)
- `skills/bee-evolving/CREATION-LOG.md` (6089 bytes)
- `skills/bee-herding/references/dispatch-dry-run.md` (15001 bytes)
- `skills/bee-herding/references/spawn-proof.md` (12223 bytes)
- `skills/bee-hive/references/provenance.md` (2893 bytes)
- `skills/bee-interrogate/references/code-quality-review.md` (5471 bytes)
- `skills/bee-planning/playbooks/content/content.md` (1044 bytes)
- `skills/bee-planning/playbooks/research/runtime-forensics.md` (2259 bytes)
- `skills/bee-planning/playbooks/research/trace-forensics.md` (2975 bytes)
- `skills/bee-planning/playbooks/session/opening-a-pr.md` (4586 bytes)
- `skills/bee-principle-lock-the-contract/SKILL.md` (1355 bytes)
- `skills/bee-principle-never-invent-behavior-neither-side-has/SKILL.md` (1285 bytes)
- `skills/bee-principle-one-fact-one-home/SKILL.md` (1325 bytes)
- `skills/bee-principle-outcome-oriented-execution/SKILL.md` (1440 bytes)
- `skills/bee-principle-record-at-the-moment-of-settlement/SKILL.md` (1279 bytes)
- `skills/bee-principle-redesign-from-first-principles/SKILL.md` (1480 bytes)
- `skills/bee-principle-single-source-of-truth/SKILL.md` (1214 bytes)
- `skills/bee-principle-smallest-honest-shape/SKILL.md` (1154 bytes)
- `skills/bee-principle-verify-before-reporting/SKILL.md` (1641 bytes)
- `skills/bee-reflect/references/divergent-reviewer.md` (3946 bytes)
- `skills/bee-reflect/references/judgment-reviewer.md` (3312 bytes)
- `skills/bee-reflect/references/synthesizer.md` (4146 bytes)
- `skills/bee-reflect/references/tooling-reviewer.md` (4785 bytes)
- `skills/bee-researching/references/provenance.md` (11525 bytes)
- `skills/bee-shaping/references/walkthrough-template.md` (4571 bytes)
- `skills/bee-verifying/references/feature-map-example/README.md` (2601 bytes)
- `skills/bee-verifying/references/feature-map-example/create-note.md` (2926 bytes)
- `skills/bee-verifying/references/feature-map-example/search.md` (3478 bytes)
- `skills/bee-writing-skills/CREATION-LOG.md` (1953 bytes)
- `skills/bee-writing-skills/references/checklist-examples.md` (1305 bytes)
- `skills/bee-writing-skills/references/creation-log-template.md` (3966 bytes)
- `skills/bee-writing-skills/references/prompt-style.md` (2818 bytes)
- `skills/bee-writing-skills/references/provenance.md` (1455 bytes)
- `skills/bee-writing-skills/references/rationalization-table.md` (911 bytes)
- `skills/create-verification-skill/SKILL.md` (None bytes)
- `skills/create-verification-skill/references/feature-map-example/README.md` (None bytes)
- `skills/create-verification-skill/references/feature-map-example/create-note.md` (None bytes)
- `skills/create-verification-skill/references/feature-map-example/search.md` (None bytes)
- `skills/maintain-formal-verification-skill/SKILL.md` (None bytes)
- `skills/maintain-verification-skill/SKILL.md` (None bytes)
- `skills/verify-app/features/README.md` (None bytes)
- `skills/verify-app/features/cells-and-proof.md` (None bytes)
- `skills/verify-app/features/codex-runtime.md` (None bytes)
- `skills/verify-app/features/comment-guard.md` (None bytes)
- `skills/verify-app/features/config-layers.md` (None bytes)
- `skills/verify-app/features/feature-gates.md` (None bytes)
- `skills/verify-app/features/onboard.md` (None bytes)
- `skills/verify-app/features/orient-and-status.md` (None bytes)
- `skills/verify-app/features/pi-harness-dispatch.md` (None bytes)
- `skills/verify-app/features/pi-hat-wave.md` (None bytes)
- `skills/verify-app/features/pi-runtime.md` (None bytes)
- `skills/verify-app/features/semantic-role-routing.md` (None bytes)
- `skills/verify-app/features/worker-outward-guard.md` (None bytes)
- `skills/verify-app/features/worktree-and-close.md` (None bytes)
- `skills/verify-app/fixtures/context-no-read-set.md` (None bytes)
- `skills/verify-app/fixtures/demo-note-plan.md` (None bytes)
- `skills/verify-app/fixtures/role-plan-v2.md` (None bytes)

## Opened but not in the current tree (15)

Opens of excluded non-markdown skill files and dotfiles, not listed: 39.

| Path | Opens |
|------|-------|
| `skills/bee-planning/references/planning-reference.md` | 109 |
| `skills/bee-researching/references/trace-and-provenance.md` | 30 |
| `skills/atomctl/SKILL.md` | 4 |
| `skills/bee-planning/playbooks/session/steer-recipes.md` | 4 |
| `docs/knowledge/areas/demo/one.md` | 3 |
| `docs/knowledge/areas/onboarding/team-profiles.md` | 3 |
| `docs/knowledge/areas/doctrine-layer/skill-reference-pointer-integrity.md` | 2 |
| `docs/knowledge/design-safeguards-in-fgos-s-runner-anti-loop-breakers-model/runner-execution-safety.md` | 2 |
| `docs/knowledge/work/install-orchestrator-link/delivery.md` | 2 |
| `docs/knowledge/work/release-2-48-0/delivery.md` | 2 |
| `skills/product-description/SKILL.md` | 2 |
| `skills/waggledance-supervisor/SKILL.md` | 2 |
| `docs/knowledge/patterns/paseo-leader-dispatch.md` | 1 |
| `docs/knowledge/work/release-2-74-0/delivery.md` | 1 |
| `skills/poteto-mode/playbooks/bug-fix.md` | 1 |

