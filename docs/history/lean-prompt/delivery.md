# Lean prompt: delivery

## lp-1: one hook process before a tool and one after it

Commits `a75467529`, `463b49f2b`, `37ae6b5f5`. For one Bash call, 5 bee processes started before and 2 start now. The time was 19.8 ms before and 19.1 ms after, median of three rounds. The gain comes from two fewer git runs. The join itself costs about 1.3 ms.

## lp-2: a default model for a bare Agent call

Commit `17b5b8652`. A bare Agent or Task call runs on a configured cheaper role, and two notes print only when they apply.

## lp-4: four skills that only the user starts

`bee-reviewing`, `bee-deploying`, `bee-herding` and `bee-evolving` have `disable-model-invocation: true`. Claude Code then does not list them to the agent, and the Skill tool refuses them. The one home of the rule is `bee-hive`, "Skills that only the user starts". The user types `/<name>` or asks in words, and for words the agent reads the `SKILL.md` by its path.

| Runtime | Effect |
|---|---|
| Claude Code | The flag in `SKILL.md` stops the start by the agent. |
| Codex | It does not use that flag. `agents/openai.yaml` of the four now has `allow_implicit_invocation: false`. |
| A runtime that reads neither | The skill stays open to the agent. Only the text of `bee-hive` and the description of the skill hold it back. |

The dispatch and merge prompts of the unattended loop now name the files to read. The route and supervisor prompts already held their whole contract. `bee-eval-upkeep` reads `bee-evolving/SKILL.md` by its path. For the phase `reviewing`, the program no longer prints `Continue bee-reviewing` as next action.

`render_openai_metadata.mjs` now writes `false` for a skill with the flag.

A dry run used the built program in a sandbox repo under `/tmp`, with a stub as `control_command`, one `--once` pass each for dispatch, merge and route. No tool list held `Skill`. Each file that the dispatch and merge prompts name was readable. No model ran.

Knowledge pages: `verify-pipeline-skill-trigger-cases.md`, `bee-herding/overview.md`. Tests changed: `agent_context_surface/mod.rs` has one row for each file that still names a flagged skill.

## lp-3: one home for each rule

Short names: `LEADER` is `packages/bee/LEADER.md`. `gates`, `routing` and `ticks` are `gates-and-delegation.md`, `routing-and-contracts.md` and `scout-and-ticks.md` in `skills/bee-hive/references/`. `swarm-ref` is `skills/bee-swarming/references/swarming-reference.md`. `index` is `docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md`.

| Row | Rule | Home now |
|---|---|---|
| L1 | Playbook index | `LEADER` Playbooks |
| L2 | Lifecycle and sizes | `bee-hive`, `bee-planning`; `LEADER` Work says to load `bee-hive` |
| L3 | `agents-review-user-invoked` | `LEADER` Work; user-only start is cell lp-4 |
| L4 | No source edit before the gate | gate and intake guards; `LEADER` Boundaries |
| L5 | `agents-gates-never-self-approved` | `LEADER` Boundaries; scope message and commands in `gates` |
| L6 | State through the CLI | `AGENTS.md`, write guard; `LEADER` keeps "every bee command is yours to run" |
| L7 | Form of `bee decisions log` | `LEADER` Boundaries, `bee-capturing/references/promotion.md` |
| L8 | `agents-worktree-first` | `LEADER` Boundaries; `uat_stop` and staging in `gates` |
| L9 | Boundary and form rules | `LEADER` Boundaries, `gates` (Judgment contract) |
| L10 | A spoken rule id | `index`; `LEADER` Close says to find the `rule: <id>` marker in `LEADER` or the playbooks |
| L11 | `agents-name-applied-principles` | `LEADER` Close |
| L12 | Act, do not ask | `LEADER` |
| L13 | A question is a question | `LEADER` |
| L14 | Start a session | session preamble, `bee-hive` Start |
| L15 | Nine task classes | `routing` (Lane ceremony in full); pointer line in `bee-hive` |
| L16 | Triage of a PBI | `bee-shaping` Qualify, step 5; `bee-hive` Route says to judge each PBI when it arrives |
| L17 | Trigger index | skill descriptions, `bee-figure-it-out` |
| L18 | `WORKSPACE_PROTOCOL.md` | `bee-hive` Start; scope message in `gates`. The old copy was not in `bee-hive`. |
| L19 | `agents-knowledge-before-code` | `LEADER` Work, `knowledge_first` hook |
| L20 | `agents-proof-at-cap` | `LEADER` Work; details in `swarm-ref` (Proof at finish and close) |
| L21 | Deep run and test map | `bee-deep-verify`, `docs/config-reference.md` |
| L22 | `agents-never-build-on-red` | `LEADER` Work, cap refusal, `swarm-ref` |
| L23 | Triage line | `LEADER` Work, `routing` |
| L24 | Citations and `[unverified]` | `LEADER` Work, `routing` (Claim labels), Stop hook |
| L25 | Agree after the check | `LEADER` Work, Stop hook |
| L26 | Conflict of user and code | `LEADER` Work, `routing` (Pushback) |
| L27 | Cheapest proof first | `swarm-ref` (Proof habits) |
| L28 | Report what is missing | `AGENTS.md`, `routing` rule 7 |
| L29 | Parallel work | `LEADER` Work, `bee-swarming`, `swarm-ref` |
| L30 | One dispatch door | `LEADER` Work, `AGENTS.md`, model guard |
| L31 | Claim, waves, reroute, reservations | `bee-swarming`, `swarm-ref`, `worker-details.md`, CLI refusals |
| L32 | Hat wave | `gates` (Hat wave), `bee-planning` points to it |
| L33 | `agents-never-zero-execution-workers` | `LEADER` Work, same text |
| L34 | Watch a worker | `bee-swarming` step 4, `swarm-ref` |
| L35 | Work of another project | write guard, `cross-project.md` |
| L36 | Supervised leader note | `hooks/session_init.rs` (`SUPERVISED_LEADER_NOTE`) |
| L37 | CLI before MCP | `cli-before-mcp.md`, index line |
| L38 | `agents-capture-line-at-close` | `LEADER` Close, `bee-capturing`; the feature page goes to a brief by `bee-swarming` step 2 |
| L39 | `agents-feedback-changes-framework` | `LEADER` Close, `cross-project.md`, memory-note refusal (`Home:` form) |
| L40 | `agents-reply-in-owner-language` | `LEADER` Talk |
| L41 | `agents-one-next-action` | `LEADER`; forms in `routing` rules 4 to 6, `ticks` |
| L42 | Mark a wait | `routing` rule 1, Stop hook |
| L43 | `agents-hold-handed-out-work` | `multi-session.md`; `session_init.rs` prints the full text |
| L44 | Pre-send check and plain replies | `LEADER` Plain replies, `routing` rule 8 |
| L45 | Group calls | `LEADER` Work |
| L46 | `agents-one-commit-per-cell` | `LEADER` Close, worker prompt |
| L47 | `agents-no-code-comments` | `LEADER` Close, comment guard, `concept-authoring.md` |
| L48 | Record a mistake | `LEADER` Close, `promotion.md` (Recording a mistake) |
| L49 | Clean end of work | Stop hook (claimed cell, reservations), SessionEnd closes the session record, `swarm-ref` |
| L50 | Privacy marker | privacy guard (`hooks/write_guard/guards.rs`, `check_read`); `LEADER` keeps the secret-file rule |
| L51 | Deep contract pointers | skill descriptions |

`leader-detail.md` is removed. On an update, onboarding plans `remove_playbook .bee/playbooks/leader-detail.md`, as it does for each playbook with no template. A sandbox repo under `/tmp` with a stale copy showed this plan, and `--apply` left no copy.

## Size

| Text | Words before | Words after | Lines before | Lines after |
|---|---|---|---|---|
| `LEADER` | 3019 | 1298 | 366 | 118 |
| All shipped playbooks | 7823 | 5904 | 956 | 688 |
| All of `skills/*.md` | 172247 | 173615 | 17955 | 18061 |

A leader reads `LEADER` in place of 3019 words, and 4888 words with `leader-detail.md`. The sum of `LEADER`, playbooks and skills goes down by 2272 words. The skill numbers include the changes of lp-4.

## lp-3: fix round

The proof of cell lp-5 found five orders of the old texts that were lost or weaker.

| Order | Change |
|---|---|
| Short sentences and short paragraphs; explain a big word | Back in `LEADER` Plain replies |
| A commit subject does not name the process, the counts or the cell | Back in `LEADER` Close |
| Add the feature page to the brief when the worker needs it | The sentence of `bee-swarming` step 2 now says it |
| Judge each proposed PBI when it arrives | New sentence in `bee-hive` Route |
| Look up a spoken rule id | `LEADER` Close names the marker. A host project has no rule index, so the text names no index |

`LEADER` stays at 118 lines. The room came from words that repeat a reason or a refusal, and from two blank lines.

## Knowledge pages changed

`index`, `token-economy-of-injected-context.md`, `decision-memory/audit-log.md`.

## Tests changed

- `rule_index_parity.rs`: the pins on `leader-detail.md` and its pointers are removed. The `LEADER` pins stay.
- `agent_context_surface/mod.rs`: the two checks of the pair of leader files (copied sentence, dead section pointer) and their controls are removed, because the second file is gone. The check of copied paragraphs stays. Two rows of `LISTED_NAMES` are removed.

## Not proven

- No live leader session read the new text. Cell lp-5 does that.
- The full suite did not run. The test map selects it for the two changed test files, and cell lp-5 runs it.
- The verify command of cell lp-3 named `--test agent_context_surface`. No such target exists: the folder is a module of `repository_text_rules`. The leader corrected the command for lp-4.
- No live session proved that a leader reads the file when the user says `review this`, or that the loop runs with a real model. Cell lp-5 reads the live behavior.
- The `bee-deploying` alias of a host reads the hub copy. The hub copy gets the flag only when it is published again.
- `render_openai_metadata.mjs` stops on the `bee-principle-*` descriptions, so the `agents/openai.yaml` files were edited by hand. Its test script imports a file that is not in the repo.
