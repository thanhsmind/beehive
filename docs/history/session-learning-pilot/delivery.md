# Session learning pilot: delivery proof

Date: 2027-01-01. Cell: slp-2. Code under test: commit `9f7c84a25`. Compared with main `1fc511c01`.

The tester did not write the code. All data is made data. No row here is a real case, and no row shows that the harness makes learning better. No model ran: a fake shell command took its place.

## Result

Points a, c, d, e, g, h, i, j, k, l and m pass. Points b and f pass in part. Each has one fault below. The affected checks have one red test, and it is green on main.

## How to run it

`python3 .bee/tmp/slp-proof/proof.py <part>` runs the real program on throwaway projects that bee onboards. With no part it runs all parts in about 4 seconds. The script is not in git, because the cell permits no test file. Independent parts use separate projects of the same form, so that they can run at the same time.

In the table, `SL` is `bee session-learning` and `F` is `--feature f1`.

| Point | Command | Result |
|---|---|---|
| a | `SL pack F` | PASS. The packet holds exactly the 9 expected sources. A worker with two job records is there once. Two turns of another feature and one turn before the first activity row are dropped and counted. |
| b | `SL pack`, `recall` and `run`, `upkeep due --kind sessions`, `knowledge context`, `dispatch prepare --kind cell` | PASS for the named forms: `password: value`, a quoted key with a quoted value, a token and an email. They are not in the packet, the prompt, the model input, 9 outputs or a file in `.bee/logs`. |
| b | `SL pack F` with other password forms | **FAIL**. See fault 1. |
| c | `SL save F --from reply.json` | PASS. All five wrong claims are refused, each with its own reason. Two correct claims in the same reply are accepted. |
| d | `SL pack F`, then `SL save F` | PASS. The 14h condition and the 16h exception keep their turn, time and words. The 9h cell has `delivered: yes`, the 14h cell has `no`, and 16h has no delivered source. Two claims that 14h and 16h are in the program are refused. |
| e | `SL pack F` and `SL run F` after a save | PASS. Both give `nothing_new: true` and `model_calls: 0`. The fake command was not called. The store has the same bytes. |
| f | `SL pack F` and `SL save F` after each change of the transcript | PASS. A reopened session gives only the new turn. The mark stops before a half line, and the next pack reads that line when it is complete. A rewritten transcript is named. A lesson becomes `stale` when its quote is nowhere. |
| f | The same, for a business rule | **FAIL**. See fault 2. |
| g | `SL run F` with a fake command: exit 3, no JSON, broken JSON | PASS. `run` ends with exit 1. No store is made, and an existing store keeps its bytes (shown for exit 3). The next pack offers the turn again. |
| h | `knowledge search`, `context`, `list`, `show --id old` and a cell prompt | PASS. The superseded page is not in search, context or the cell prompt. It is in `list` and `show`. |
| i | `SL recall F` | PASS. Only the two sentences of user turns are printed, one typed and one relayed. Seven other rows with `source: user` count as unproven. They quote an agent, a meta turn, a side turn, a tool output, a worker brief and nobody, and one row has no quote. |
| j | `knowledge context` and `dispatch prepare --kind cell`, pilot on | PASS. Both hold the words and their source, also for a holdout cell. That cell has no learned pages. |
| j | The same commands, pilot off, with the program of main and of the branch | PASS. The context text, the context JSON and the cell prompt have the same bytes. With a superseded page, main shows the page and the branch does not (D10). |
| k | `upkeep due`, `upkeep due --kind sessions`, `SL run F` | PASS. The plain list has no `sessions`, also when evidence waits. `last_run` of `knowledge` and the bytes of `audit.jsonl` do not change after a run. |
| l | `SL run F`, then `SL save F` | PASS. `docs/knowledge` and the capture queue keep their bytes. The claim has the status `pending_owner`. |
| m1 | `SL pack F`, limit 3000 bytes, 7 long agent turns | PASS. Five turns are left out. The next pack gives `nothing_new`. |
| m2 | `SL pack F`, limit 3000 bytes, 7 long records | PASS. The packets hold 3, 3 and 1 records. Then pack gives `nothing_new`. |
| m3 | `SL save F` with an agent sentence of a decision row | PASS. Refused: `business_rule needs confirmed owner words`. |
| m4 | `SL pack F` after new evidence | PASS. The pending claim is in the packet with the role `prior`. |

## Faults

The tester repaired nothing.

### 1. Some passwords reach the packet and the prompt

Steps: put one of these texts in a user turn of a finished leader session, then run `bee session-learning pack --feature f1`.

| Text | Expected | Actual |
|---|---|---|
| `{"password": 8123456789}` | dropped | in the packet |
| `"password": made-value` (no quotes around the value) | dropped | in the packet |
| `password: kite5` (5 characters) | dropped | in the packet |

Cause: `quoted_secret` in `filter.rs` needs a quote mark before the value. The shared rule for `password: value` needs 6 characters or more. Effect: `run` sends the password to the model.

### 2. A business rule stays pending after its owner turn is rewritten

Steps: save a business rule that quotes an owner turn. A decision row quotes the same words. Rewrite that turn in the transcript, then run `pack` and `save`.

Expected (point f): the proposal is `stale`. Actual: it stays `pending_owner`, although `recall` no longer confirms the words.

Cause: `gather` in `sources.rs` also looks for the quote in the decision rows. The decision row still holds the words. The plan says "in no bound source any more", so the code follows the plan, but a business rule always has such a row. Thus the rule becomes stale only when the decision row is no longer active.

### 3. The affected checks are red

See the next section. The cause is one line from cell slp-3.

## Affected checks

`bee test --affected --base main` ran one time on `9f7c84a25`. It selected the full suite, because `router.rs` is a shared path.

| Check | Branch | Main |
|---|---|---|
| clippy with `-D warnings` | green | not run |
| cargo test, 139 tests | green | not run |
| `knowledge_check_findings_never_exceed_the_baseline` | **red**: 332 `dangling_code_path` findings, limit 331 | green: 331, the same test on a copy of main |

Cause: `docs/knowledge/areas/decision-memory/audit-log.md` names `areas/workflow-state/session-learning.md`. The check reads this as a path from the root of the repository, where it does not exist. Do not raise the limit.

## Not proven

- A real model turn, its reply and its cost.
- Real project transcripts. The leader does the real trial.
- A popup case. No permitted data holds one.
