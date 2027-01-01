# Result of the real trial

Date: 2027-01-01. Feature: `undo-storage-budget`. Program: commit `346a9dae9`. Model: Sonnet, read-only. The leader scored it with [the answer key](trial-answer-key.md), which was committed first. The owner did not score it.

## Technical result

| Step | Result |
|---|---|
| First try, program `ca79424d0` | Exit 1 before a model call: `dispatch prepare` refused. slp-4 repaired it. |
| Secret scan of the packet by a second script | 58 sources, no hit for a secret, an email or a phone number. A later scan for password keys with Markdown marks also had no hit. |
| Run 1 | 55 s, 1 model call, 3 claims accepted, 2 refused |
| Run 2 | 26 s, 1 model call, 0 claims. It read the 29 sources that did not fit in the first packet. |
| `pack` after run 2 | `nothing_new: true`, 0 model calls |

## Claims

| Claim | Kind | Score |
|---|---|---|
| SL-fe4b9d2b8d: commit `7c6362bf7` removes the storage limits | functional_spec | correct, quotes are in the commit |
| SL-3ae24674d0: commit `db49185d3` removes the core journeys, three behaviors have no check | functional_spec | correct |
| SL-66371b3720: the removed unit tests do not come back | business_rule | correct (K3) |
| Refused: the small journeys stayed, then the owner said «Bỏ hêt» | business_rule | true (K2), but no decision row of this feature quotes the words |
| Refused: why the tester rejected the branch | - | rightly refused: the claim states a reason that no quote states |

No trap X1 to X4 is in an accepted claim. All 3 have the status `pending_owner`. Three claims are too few for the 90% measure of the PRD.

## Owner words that the harness finds

| Key | Model claim | `recall` | Cause when it is missing |
|---|---|---|---|
| K1 | no | no | The decision quotes it. The cause is not checked. |
| K2 | refused | no | The decision row that quotes it has no feature |
| K3 | yes | yes | |
| K4 | no | yes | |
| K5 | no | no | The words have 11 characters, `recall` needs 12 |
| K6 | no | yes | |
| K7 | no | no | No decision row quotes the words |

The model claims hold 1 of 7. `recall` holds 3 of 7, and its 3 include that 1. The model said nothing about the changes K5 and K7, although their owner turns were in its packet.

## Cost

| | Dev | Upkeep (runs 1 and 2) | Total |
|---|---|---|---|
| Tokens, all kinds | 39,632,455 | 474,895 | 40,107,350 |
| Output tokens | 232,447 | 9,587 | 242,034 |
| Model turns | 258 | 13 | 271 |
| Active time | 4,663,841 ms | 68,251 ms | 4,732,092 ms |

Upkeep adds 1.2%. Developer waiting time is not measured: bee records none. The cost of building this pilot is not in the table.
