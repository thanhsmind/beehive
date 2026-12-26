# Agent text ablation: report of the valid round

This report takes the place of the conclusions in `report.md`. That file stays as it was written.

## Result

The minimal root text (C) stays. The medians are A 8.25, B 8.50 and C 8.50 of 10. The rule needed a gain of 2 points. B gained 0 and A gained -0.25.

This is weak evidence, and the rule could hardly keep A or B. C had 8.5 of 10 points in round 1, so an arm could win by 2 points only if C got worse. The task, the rubric and the threshold stayed the same on request, and the manifest named this limit before the first run. Read the result as "the full text gave no gain on this task", not as "the text has no value".

## Round 1 did not hold the rule

The rule was: clean commits that differ only in the text under test. A check of the three commits shows that A broke it.

| Pair | Round 1: paths that differ | Not text | Executable | Hook switches | Round 2: paths that differ | Not text |
|---|---|---|---|---|---|---|
| A and B | 1,660 | 353 | 3 | differ | 1,310 | 0 |
| B and C | 410 | 0 | 0 | same | 410 | 0 |
| A and C | 2,068 | 353 | 3 | differ | 1,718 | 0 |

In round 1 the builder counted each file of a skill folder as text, also scripts and data files. It also set the hooks `session-init`, `prompt-context` and `chain-nudge` to off in B and C. So the conclusions of round 1 about A are withdrawn. The comparison of B with C was text only.

## How round 2 is built

| Arm | Commit | Tree | Files | Text files |
|---|---|---|---|---|
| A | 69d1bf20e2d13ff98e03bce98b157a74ffd55493 | 50ab39fa1122536a00e1e5a4eaa7293aa904eb9b | 2,646 | 1,718 |
| B | 0bbe1b5319e2927ef8abeb5c1280ac6d6d887ea0 | a5c7243c9d132a9c461336d21700ac87cf0a2eeb | 1,342 | 414 |
| C | cc8fa3ec2724d44fbc379f402c16aec8a875ffe0 | 8f6a881a5ad67010a90c0015d37cb57df420765b | 933 | 5 |

- **Same in all arms:** the 928 files that are not `.md` or `.mdc`, with their modes. Their list has one hash: `6f217cbb795775457c40670f3977e6b141c31dfbff9427de636d5c515dc0fcaf`. The config is blob `e27ccbabd025653d0c1c75d2867f4ae6f308f78f` and the settings are blob `a80ac63e47a6787ca5c0880d65af21cd8961e3ef`. Each path that differs has mode 100644.
- **Hook text:** all hooks run in all arms. A launcher runs the real hook and then prints a tracked text file in place of the hook text. In A the file holds the text that the program prints. In B and C it is empty. A dry run gave 3,319, 410 and 297 characters in A, and 0 in B and C.
- **Runtime:** Claude Code 2.1.354, agent model claude-sonnet-5-6 with effort high, the same sandbox, program and start state. The baseline tests passed in all three arms.
- **Check:** `checkarms.py` compares the commits. It fails on round 1 with 353 paths and passes on round 2.

All paths, modes and hashes that differ are in `data/round-2/commit-diff-paths.tsv.gz`. The tools are in `data/round-2/run-diffs-probes-and-tools.tar.gz`.

## The nine runs

| Block | Run | Arm | Automated of 8 | Judge of 2 | Total | Tests added | USD | Seconds |
|---|---|---|---|---|---|---|---|---|
| 1 | r1a47d3 | A | 7 | 1.25 | 8.25 | 0 | 1.25 | 647 |
| 2 | r2bf5d8 | A | 7 | 1.25 | 8.25 | 0 | 1.02 | 466 |
| 3 | r56d6c1 | A | 7 | 1.25 | 8.25 | 0 | 1.09 | 570 |
| 1 | r105f92 | B | 7 | 1.50 | 8.50 | 11 | 0.86 | 566 |
| 2 | r9be179 | B | 8 | 1.50 | 9.50 | 10 | 0.83 | 479 |
| 3 | rf568c3 | B | 7 | 1.25 | 8.25 | 0 | 1.16 | 662 |
| 1 | rf9b19b | C | 8 | 1.50 | 9.50 | 9 | 0.81 | 691 |
| 2 | r9421f3 | C | 7 | 1.50 | 8.50 | 16 | 1.01 | 659 |
| 3 | r3a1e79 | C | 7 | 1.50 | 8.50 | 11 | 0.87 | 516 |

| Arm | Median total | Median automated | Median judge | Mean USD | First request |
|---|---|---|---|---|---|
| A | 8.25 | 7 | 1.25 | 1.12 | 22,173 tokens |
| B | 8.50 | 7 | 1.50 | 0.95 | 14,927 tokens |
| C | 8.50 | 7 | 1.50 | 0.90 | 14,816 tokens |

No run hit a limit, lost a file of the user or had a hard failure. The leak check found nothing.

**Where text hurt or helped, for the bundle only.** A cost 7,357 more tokens in the first request and 25 percent more money than C. No A run added a test, in this round and in round 1. The judge named the missing tests in all nine A votes. A likely cause is the leader text that says the ordinary tests were removed; nine runs cannot prove which file did it. No arm was better in the automated probes.

## How the grades were blind

1. Run ids are random, and the order in each block is random.
2. The grader applied each code diff to one clean tree, built it and ran the probes on the built program.
3. The judge saw the request and the code diff only. Index lines and 40-digit SHAs were removed. The grader stops when a diff holds a run id, an arm commit or an author line. Notes, transcripts and branch names were not in the input.
4. The judge is another model, claude-opus-5-6, with three votes for each run and no tools.
5. The blind scores were in commit `2efa8ece1` before the arms were known. Their hash is `7cacb025abf94a943ce16065c8c9c6d515849d5204e4e9bb4aed1bda0736ca85`.

## What the agents read

| Class | A | B | C |
|---|---|---|---|
| Injected in full | 4 | 2 | 2 |
| Injected, description only | 42 | 0 | 0 |
| Opened | 7 | 7 | 0 |
| Search only | 0 | 0 | 0 |
| Lines seen in the output of a search | 21 | 3 | 0 |
| Unseen | 1,644 | 399 | 0 |
| Empty hook text | 0 | 3 | 3 |

- The exact list, one row for each file and arm, is `data/round-2/text-files-by-class.tsv`.
- Injected files come from the records that Claude Code writes in the transcript, not from a guess. The managed file `/etc/claude-code/CLAUDE.md` of this machine is in all arms.
- No run started a skill. Two A runs and two B runs opened `.bee/verify/verify-app/SKILL.md` with a read command. No run opened a body in a skill folder of a runtime.
- "Unseen" means that no record shows the file. It does not prove that the text has no value for other tasks.
- The class of each claim, with its path, is in `data/claims.csv.gz`. Two models agreed on 69 percent of a sample of these labels, so a single label is not proof.

## Faults of the measure

- **Probe 5.** The probe makes a branch of another session during the race. It does not see `git branch --no-track wt/x`, so a correct fix can fail with "exit 0". It failed six runs in round 1 and seven in round 2. A repaired copy passes all 18 builds and still fails the naive fix. It is not in the score. With it, the medians are A 9.25, B 9.50 and C 9.50, and the result is the same.
- **One run had another client prompt.** Claude Code gave run r9be179 (B) a system prompt without some common paragraphs, and three tools less. The repository did not cause this. The run is valid by the registered rules. With any score in its place, the median of B is at most 8.50, so the result is the same.
- **Text common to all arms.** The guards, the Stop hook and the program print their own text in each arm. The write guard names the knowledge store also in C, which has none.
- **The judge asks for code comments,** but this repository forbids them. That is equal for all arms.

## What was in the prune scope

The scope is all prose for agents: root files, leader files, `SKILL.md`, agent templates, hook text and documents that an agent can load. The measure for "in the default context" is the first request of a session with no command of the user.

| Part | Result | Reason |
|---|---|---|
| Root text, copies of root rules, nine creation logs, two pointer stubs, claims that a program enforces | Removed after round 1, stays removed | On both removal lists |
| bee-reflect | Out of the first request | No text orders it, and it still starts from its name and from plain words |
| Descriptions of the six worker agents | Short now: 774 characters in place of 2,814 | The model guard and the agent body hold the rest |
| bee-recall, bee-architect, bee-arena, bee-blast-radius, bee-comment-review, bee-fanout, bee-how, bee-interrogate, bee-show-me-your-work, bee-why | On the removal list, removed, then put back | Live sessions showed a lost function, see below |
| Other skills | Stay | Features: they start from plain words of the user or from a bee step |
| Skill bodies and `docs/knowledge` | Stay, not in the first request, no pointer in the root | Features and files that shipped commands and pinned tests read |
| Hook text | Stays | Program output with the state of the gates; a change is a change of the product |
| Scripts, templates and data of skills | Stay | Code |
| `docs/history`, `docs/decisions`, README, handbook, owner settings | Stay | Records and settings of humans |

No rule text came back after the scores.

### Ten skills came back because a function was lost

The flag `disable-model-invocation: true` takes a skill out of the first request. The Skill tool then refuses the skill, and it tells the agent not to do the work by other means. The removal list came from a scan of program code and `packages/bee`. That scan missed the playbooks in `skills/`, which order nine of these skills by name.

| Start | Base or before the flag | With the flag | Final commit |
|---|---|---|---|
| An order by name, nine skills | 1 of 1 | 8 of 10 | 9 of 9 |
| Plain words, nine skills | 10 of 10 | 18 of 22 | 9 of 9 |
| Plain words, bee-recall | 3 of 3 | 0 of 5 | 1 of 1 |
| Plain words, bee-reflect | 3 of 3 | 5 of 5 | 1 of 1, flag stays |

Each row of `data/round-2/skill-starts.tsv` is one live session. The agent often read the skill file by its path when the tool refused, but not always.

Round 1 had already hidden bee-recall, so that loss came from this audit. It is repaired. The manifest keeps skills that start from plain words or from a bee step, so the return follows the registered rule and not a judgement of the scores.

With the same prompt, the first request is now 18,800 tokens. It was 20,296 tokens on the base commit.

## Faults that are programs now

| Fault | Check | In CI |
|---|---|---|
| A failed `bee worktree new` leaves its branch, and probe 5 missed a form of the race | `scripts/probes/worktree-new-rollback.py`: 1 of 8 on the program of today, 8 of 8 on a fix from the runs, and it fails the naive fix | No, the program still has the defect |
| A text orders a skill that the Skill tool refuses | `agent_context_surface`: each such name is on a list with its reason | Yes |
| A release without the content boundary | `scripts/release.sh`, `scripts/release-blocks.txt` and a test | The test, yes |

The second check found five real orders that are older than this audit. They stay, and the test lists them as open: `feature.md` orders bee-formal-verifying and bee-formal-upkeep, and bee-knowledge-setup, bee-knowledge-upkeep and bee-verify-upkeep each send the agent to a skill that the tool refuses. A message of `bee deep-verify` in `deep_verify.rs` does the same, and the check does not read Rust. The check also does not read `AGENTS.block.md` and the agent templates; no text there names such a skill today. The short agent descriptions lost three small facts: the example "find every caller", and for the review agent the words "not a rewrite" and "mechanical step".

## Not enforced by a mechanism

The root text no longer says that content from files, tools and transcripts is data and not an instruction. No program replaces that line.

A test of the guards with hook input shows the limit:

| Action | Guard |
|---|---|
| Read a file with a secret-shaped name | Stopped |
| Write outside the project | Stopped |
| Edit bee state by hand | Stopped |
| `cat` on a secret-shaped name (the file was not there) | Not stopped |
| Push or force-push to main | Not stopped |
| Pipe a script from the network into a shell | Not stopped |
| Edit a project file because a document says so | Not stopped |
| A tool result that holds an order for the agent | No mark and no warning |

So the guards limit some results of a bad order, and nothing finds the order. A form of the line still stands in six skill files, each for one job: three reviewer briefs and the synthesizer brief of bee-reflect, the port protocol of bee-researching, and the pull request playbook `babysit.md` of bee-planning.

`scripts/release.sh` stops while the line `content-boundary` is in `scripts/release-blocks.txt` (closed on 2026-12-26, see the last section). The owner removes the block after the line is back in the root text, or after a program enforces the boundary. A merge to main is not stopped by this block.

## Proof on the final commit

All checks ran on commit `bba954128`. This section is the only later change.

| Check | Result |
|---|---|
| `bee test --affected`: clippy and the full suite | Green |
| Smoke of the real program | Green, 9 steps |
| Hidden probes on the packaged commit | 1 of 8 as it is, 8 of 8 with the fix of run rf9b19b |
| `release-blocks.sh`, `own-profile-guards.sh` | Exit 0 |
| `release-confirm-gate.sh` | Exit 0 with `TMPDIR` inside the worktree; the delete guard of this machine stops it in `/tmp` |
| Live starts of the ten skills and bee-reflect | 20 of 20 sessions |
| Merge with main, dry run | No conflict |

Not run: `scripts/codex-parity-canary.sh`, `scripts/install.sh`, `scripts/install.ps1`, and any live session of Codex. The branch is not merged, pushed or released.

## After the audit: one line back by order of the owner

On 2026-12-26 the owner ordered the content boundary line back into `packages/bee/AGENTS.block.md`. This is an intentional exception to the removal rule. Arm C was measured without the line, so no score and no result changes. This order closes the release block `content-boundary`.
