# Lean prompt: delivery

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
| L10 | A spoken rule id | `index`; `LEADER` Close |
| L11 | `agents-name-applied-principles` | `LEADER` Close |
| L12 | Act, do not ask | `LEADER` |
| L13 | A question is a question | `LEADER` |
| L14 | Start a session | session preamble, `bee-hive` Start |
| L15 | Nine task classes | `routing` (Lane ceremony in full); pointer line in `bee-hive` |
| L16 | Triage of a PBI | `bee-shaping` Qualify, step 5 |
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
| L38 | `agents-capture-line-at-close` | `LEADER` Close, `bee-capturing` |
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
| `LEADER` | 3019 | 1293 | 366 | 118 |
| All shipped playbooks | 7823 | 5904 | 956 | 688 |
| All of `skills/*.md` | 172247 | 173299 | 17955 | 18037 |

A leader reads `LEADER` in place of 3019 words, and 4888 words with `leader-detail.md`. The sum of `LEADER`, playbooks and skills goes down by about 2600 words.

## Knowledge pages changed

`index`, `token-economy-of-injected-context.md`, `decision-memory/audit-log.md`.

## Tests changed

- `rule_index_parity.rs`: the pins on `leader-detail.md` and its pointers are removed. The `LEADER` pins stay.
- `agent_context_surface/mod.rs`: the two checks of the pair of leader files (copied sentence, dead section pointer) and their controls are removed, because the second file is gone. The check of copied paragraphs stays. Two rows of `LISTED_NAMES` are removed.

## Not proven

- No live leader session read the new text. Cell lp-5 does that.
- The full suite did not run. The test map selects it for the two changed test files, and cell lp-5 runs it.
- The verify command of this cell names `--test agent_context_surface`. No such target exists: the folder is a module of `repository_text_rules`.
