# factory-p0-numbers — Context

## Feature Boundary

This is phase P0 of the factory plan (`docs/history/research/warp-self-improving-factory-plan.md`, PBI `p-0bd55ea1`, spec-drop sup-20261212-098d:r5). The owner asked to build P0 and P0b. P0 makes the cost numbers honest: each herded job records its usage and its dispatch role, and `bee report outcomes --by-feature` shows leader tokens, human interactions and cost outliers. P0b (the error ledger) is a separate feature, `factory-p0b-error-ledger`.

## Root Cause of the missing cost

On 2026-12-12 the store had 2092 job records. 257 carry `usage.cost_usd`; all 257 are paseo jobs from 2026-10-12 to 2026-11-17.

- `round_usage` (`herding/run.rs:3220-3247`) reads paseo `inspect` LastUsage. When LastUsage has no numbers, it reads a session file only for provider `pi`. Every other provider returns an error, and the job gets `usage: null` and `usage_unavailable`.
- After 2026-11-17 the paseo jobs run on provider `claude`. 1198 jobs carry the reason "provider claude has no session usage source".
- The `claude-session` transport (21 jobs) and the pane path (`execute_new`) never call `record_round_usage`. They write no `usage` and no `usage_unavailable`.

## The $19.51 number

The 257 costed jobs hold 1.76 billion tokens and $19.51. 72 jobs ran `antigravity/gemini-3.8-flash`: 655 million tokens, $19.51 (about $0.03 per million tokens, most of them cached reads). 185 jobs ran `hive/deepseek-ai/deepseek-v4.1-flash`: 1110 million tokens, $0.00. So the $19.51 is the cost of one cheap model. The deepseek rows are zero-priced provider rows, not free work. A cost total over mixed providers is not a comparable number; tokens are.

## Locked Decisions

- D1: Usage capture covers every transport bee ships. For provider `claude` (paseo) and for the `claude-session` transport, bee reads the Claude session transcript of the worker and sums its token usage, with the same parser that `bee report usage` uses. The usage row carries `source: "claude-transcript"`. When no transcript resolves, the job still gets `usage_unavailable` with the exact reason. The pane path gets the same capture when its agent is Claude, else an explicit `usage_unavailable` reason.
- D2: bee never invents a price. A transcript gives tokens, not money. For a Claude transcript `cost_usd` is `null` and the row carries `cost_basis: "subscription"`. A provider that reports a billed figure keeps `cost_usd` and gets `cost_basis: "provider"`. A provider row with `cost_usd` 0 and more than zero tokens gets `cost_basis: "zero-priced"`.
- D3: Each herded job records `role`: the dispatch role (`logical_tier`) that `bee dispatch prepare` resolved. Prepare passes `--role <role>` on the herding command it returns; `bee herding run` writes `role` into `job.json` beside `cell_id` and `feature`. A run without `--role` writes `role: null`, never a guess.
- D4: `bee report outcomes --by-feature` adds `leader tokens` from `.bee/usage/<feature>.json` (`totals.main.total` and `totals.subagents.total`, written by `bee close`). A feature with no usage record prints `not recorded`.
- D5: `bee report outcomes --by-feature` adds `human interactions` per feature: gate rows that a human set (audit kind `gate` with an actor that is not `auto`), owner-input audit rows, and waiting-on marks. When waiting-on marks are not kept as history, `bee state waiting-on set` appends one audit row of kind `waiting-on` so the count has a source. The text and JSON name each part of the count.
- D6: `bee report outcomes --outliers` lists jobs whose token use is an outlier for their role: per role, take ln(total_tokens) over jobs with usage; a job above mean + 3 standard deviations is an outlier. A role with fewer than 8 jobs with usage is skipped and named as skipped. Tokens, not dollars, because D2 makes dollars null for most jobs. It is a flag on the existing verb, not a new verb.
- D7: The scorecard counts the share of jobs that carry usage, role and cell, so the P0 exit check (at least 90 % of jobs closed after merge) is a read of one command.
- D8: The cost explanation above goes into a knowledge concept under `docs/knowledge/areas/bee-herding/`.

### Agent's Discretion

Struct names, how the transcript parser is shared, the exact column labels, and test helper names.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/workflow-state/outcome-scorecard.md | confirmed | Owns the scorecard metrics and the "not recorded" rule this feature extends. |
| docs/knowledge/areas/bee-herding/the-paseo-channel.md | suspect | Owns the paseo transport and its usage stamp. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/herding/run.rs` | `round_usage`, `record_round_usage`, the job.json writers per transport, flag parsing. |
| `packages/bee-rs/crates/bee/src/verbs/report_usage.rs` | Claude transcript discovery and token sums. |
| `packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs` | `read_inputs`, `FeatureRow`, `scorecard`, flag parsing. |
| `packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs` | The herding command that prepare returns (`claude_session_command`). |
| `packages/bee-rs/crates/bee/src/verbs/state_group/waiting_on.rs` | The waiting-on mark writer. |

## Outstanding Questions

None.

## Deferred Ideas — triggers `the-owner-gives-a-dollar-budget-that-nee__0f17cc0d`, `the-first-no-pane-herding-job-after-fact__0f17cc0d`, `the-next-feature-that-reads-human-intera__0f17cc0d`

- A price table for Claude models. Trigger: the owner gives a dollar budget that needs a dollar figure for Claude jobs (`the-owner-gives-a-dollar-budget-that-nee__0f17cc0d`).
- Usage capture for no-pane herding jobs. `execute_no_pane` writes the job role, but it writes no `usage` and no `usage_unavailable` field. The store has 0 no-pane jobs since 2026-11-15. Trigger: the first no-pane job after this feature merges (`the-first-no-pane-herding-job-after-fact__0f17cc0d`).
- `audit` kinds `waiting-on` and `owner-input`. `bee state waiting-on set` writes `waiting-on` rows, but `bee audit list --kind waiting-on` refuses the kind, and no command writes `owner-input` rows yet. Trigger: the next feature that reads human interactions (`the-next-feature-that-reads-human-intera__0f17cc0d`).
