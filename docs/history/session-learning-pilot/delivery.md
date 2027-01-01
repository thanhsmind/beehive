# Session learning pilot: delivery proof

Date: 2027-01-01. Cells: slp-2, then slp-5 after the repair of slp-4, then slp-7 after the repair of slp-6. Code under test: commit `be44371db`. Compared with main `1fc511c01`.

The testers did not write the code. All data is made data. No row here is a real case, and no row shows that the harness makes learning better. No model ran: a fake shell command took its place.

## Result

All points, a to n, pass on `be44371db`. Faults 1 to 4 are repaired. slp-7 checked the repair of fault 4 and did not write the code. The affected checks are green on it. The leader ran them.

## How to run it

`python3 .bee/tmp/slp-proof/proof.py <part>` runs the real program on throwaway projects that bee onboards. With no part it runs all parts in less than 10 seconds. The script is not in git, because the cell permits no test file. Independent parts use separate projects of the same form, so that they can run at the same time.

In the table, `SL` is `bee session-learning` and `F` is `--feature f1`.

| Point | Command | Result |
|---|---|---|
| a | `SL pack F` | PASS. The packet holds exactly the 9 expected sources. A worker with two job records is there once. Two turns of another feature and one turn before the first activity row are dropped and counted. |
| b | `SL pack`, `recall` and `run`, `upkeep due --kind sessions`, `knowledge context`, `dispatch prepare --kind cell` | PASS for the named forms: `password: value`, a quoted key with a quoted value, a token and an email. They are not in the packet, the prompt, the model input, 9 outputs or a file in `.bee/logs`. |
| b | `SL pack F` with other password forms | PASS for the three forms of fault 1 and for the 16 forms of slp-5, for example `passwd=ab1`, `DB_PASSWORD=ab12`, `api key: 7`, a URL parameter and a value on the next line. Two of the 16 failed on `346a9dae9`. |
| b | `SL pack F` with Markdown marks around the key | PASS. The three forms of fault 4 and 10 new forms are dropped. See fault 4. |
| b | `SL pack F` with two plain sentences that only name a password, a token and a secret | PASS. Both are in the packet and in the prompt. |
| b | `SL pack F` with four plain sentences that have a marked key word, two of them new | PASS. All four are in the packet and in the prompt. |
| c | `SL save F --from reply.json` | PASS. All five wrong claims are refused, each with its own reason. Two correct claims in the same reply are accepted. |
| d | `SL pack F`, then `SL save F` | PASS. The 14h condition and the 16h exception keep their turn, time and words. The 9h cell has `delivered: yes`, the 14h cell has `no`, and 16h has no delivered source. Two claims that 14h and 16h are in the program are refused. |
| e | `SL pack F` and `SL run F` after a save | PASS. Both give `nothing_new: true` and `model_calls: 0`. The fake command was not called. The store has the same bytes. |
| f | `SL pack F` and `SL save F` after each change of the transcript | PASS. A reopened session gives only the new turn. The mark stops before a half line, and the next pack reads that line when it is complete. A rewritten transcript is named. A lesson becomes `stale` when its quote is nowhere. |
| f | The same, for a business rule that a decision row still quotes | PASS. The proposal is `stale`, and `recall` confirms no words. |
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
| n | `SL run F`, where `f1` has an approved `bee-plan/v2` with a role plan | PASS. The fake command is called one time, it reads the prompt of `f1`, and one claim is saved. Control: `dispatch prepare` for `f1` itself still refuses with `stage_required`. The script wrote the approval into the made project. |

## Faults

The testers repaired nothing. slp-2 found faults 1 to 3 on `9f7c84a25`, and slp-4 repaired them in `346a9dae9`. slp-5 found fault 4 on `346a9dae9`, and slp-6 repaired it in `be44371db`.

| Fault | Before | Now |
|---|---|---|
| 1. `{"password": 8123456789}`, `"password": made-value` and `password: kite5` in a user turn | in the packet | repaired: all three are dropped |
| 2. A business rule after its owner turn is rewritten, with a decision row that quotes the old words | `pending_owner` | repaired: `stale` |
| 3. `knowledge_check_findings_never_exceed_the_baseline` | red: 332 `dangling_code_path` findings, limit 331 | repaired: the test file `knowledge_ratchet` is green, 2 passed |
| 4. A password with Markdown marks around the key | not tested on `9f7c84a25`; in the packet on `346a9dae9` | repaired: dropped |

### 4. A password with Markdown marks around the key

slp-7 repeated the steps with the real program of `be44371db` on a throwaway project.

Steps: put the texts in user turns of a finished leader session, then run `bee session-learning pack --feature f1`.

| Text | `346a9dae9` | `be44371db` |
|---|---|---|
| `**password**: ab12` | in the packet and in the prompt | dropped |
| `` `password`: ab12 `` | in the packet and in the prompt | dropped |
| `***token***= ab1` | in the packet and in the prompt | dropped |
| ``the `token` count is 5`` | in the packet and in the prompt | in the packet and in the prompt |
| `the **password** field is on the second page` | in the packet and in the prompt | in the packet and in the prompt |

slp-7 also tried 10 forms that the coder did not name. All are dropped:

- `__password__: ab12`
- `_secret_ = ab12`
- `~~token~~: ab12`
- ``**`passwd`**: ab12``
- `` `"password"`: "ab12" ``
- `**API key**: 7`
- `**DB_PASSWORD**=ab12`
- `- **Password** : ab12`
- ``**password**: `ab12` ``
- `` `password`: `` with `ab12` on the next line

Two new plain sentences stay in the packet and in the prompt: ``move the `password` box under the name box`` and `show the **secret** page only to an admin, and log each visit`.

Cause: after the key word, `assigned_secret` in `filter.rs` skipped one quote mark and spaces, but not Markdown marks. It now skips any run of `*`, backtick, `_`, `~`, quote marks and spaces before the `:` or `=`.

## Affected checks

The worker guard of bee refuses `bee test --affected` inside a cell, so the leader ran `bee test --affected --base main --committed` one time. The code was that of `be44371db`; slp-7 changed only this page while it ran. Result: exit 0. It selected the full suite, because `router.rs` changed.

| Check | `9f7c84a25` (slp-2) | `be44371db` (leader) |
|---|---|---|
| clippy with `-D warnings` | green | green, 14 s |
| cargo test, all tests | 139 green, 1 red (fault 3) | green, 71 s |

## Not proven

- That the harness makes the next task better. The [real trial](evidence/trial-result.md) has one feature, and the [pair of new sessions](evidence/new-session-pair.md) did not give the expected result.
- A popup case. No permitted data holds one.
- A password form that no row names. The filter is a list of rules.
