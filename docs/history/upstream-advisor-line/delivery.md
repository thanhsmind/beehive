# Delivery record: upstream-advisor-line

Code commit: `863a5945a`, on `wt/upstream-advisor-line`. Base: `1fc511c01` (the 2.144.0 code). Date: 2027-01-01. Not merged and not released.

## Where the +15.8% comes from

Replay file of `3ea0f8879`: 917 prompts, 912,557 to 1,056,925 characters, +144,368. The parts count each line end, so their sum is 48 higher.

| Part | Characters |
|---|---|
| 766 open items with no receiver | 70,349 |
| The lead line, in 184 prompts | 26,128 |
| `; open items: no answer`, 936 times | 21,528 |
| Deviation lines: the label, less the lines that are no longer shown | 11,187 |
| Other head-line text, such as the words for a cell with no report | 7,974 |
| Items with a receiver, and the count lines | 7,250 |

The reports with no open-item fields are old reports. Thus the third part does not show in the prompts of new work.

## Quality findings

- The 766 lines are 393 different texts. Most name a real gap. The clear exception is `advisor consult — session rule forbids starting agents` and its variants.
- The limit of six cut 11 lines (4 different facts). Each of the 4 source cells also had one advisor line in the six places.
- The items that are counted but not shown name the leader or a different cell.

## Change

A skipped item that says only `advisor consult` has no line and no place in the limit. The head line of its source gets `; no advisor consult`. An item with a hard word, a receiver or one more word keeps its line.

## Before and after, same stored cells, 917 prompts

| Measure | Before | After |
|---|---|---|
| Characters | 1,057,726 | 1,054,558 (-3,168, -0.3%) |
| Open items cut by the limit | 11 | 0 |
| Advisor consult lines | 77 | 7 |
| Head lines with the mark | 0 | 70 |
| Count lines for the leader or another cell | 27 | 27 |

No line with a hard word went away. The order of the other lines is the same.

One prompt of this sample is different from the older replay file, because `hc-3` was capped after that file. Thus the total before is 801 characters higher than in that file. Both columns use one frozen copy of the cell store.

## Checks

`bee test --affected --base main`: 20 of 20 commands passed at the code commit. No test in the repository covers `upstream_lines`; the replay is the behavior proof.

## Limits

- Characters are not tokens. No model ran with the new text, so there is no number for saved tokens or for a better result.
- The size effect is small. The reason for the change is the 11 facts.
- 7 lines with a model name, such as `advisor consult (fable)`, stay. They hide nothing in this sample.
- The cause stays: the worker prompt asks for an advisor consult, and some session rules forbid it.
