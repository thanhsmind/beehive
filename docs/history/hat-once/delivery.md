# Delivery of parts A and B

Base: `c4f619b1b` (release 2.141.0). Candidate: `03c2c6476`. Date: 2026-12-31.
The leader ran these checks. The leader wrote none of the product code. No separate tester ran, and cell `hatonce-3` is still open.

## Commits

| Part | Commit | Content |
|---|---|---|
| A | `134eb19a3` | A cell closes on its proof with no principle answer |
| B | `f8c5ceb96` | One hat round on the sketch; gate and Stop texts |
| B | `03c2c6476` | Two texts that still contradicted part B |

## Checks on the candidate

`bee test --affected --base main`, with the program of this branch: clippy with `-D warnings` passed in 14.1 s. The full cargo test passed in 37.3 s. It took the full suite because no impact rule matches `knowledge_ratchet.json`.

## Behavior in the real program

One throwaway project was used, with the built program and synthetic dispatch rows and transcripts. The control is the installed 2.141.0 on the same data.

| Step | Result |
|---|---|
| Silent cap, arms `full`, `summary`, `principles` | All three capped; the trace has no `principles_used` and no `no_principles_used` |
| Silent cap in 2.141.0 (arm `full`) | Refused: "the cap must answer which principle changed a decision" |
| Principle named, proof is red or empty | Refused; the cell stays claimed |
| `--no-principle-used` | Recorded `no_principles_used: true` |
| `--principle-used` with a real id | Recorded the id and the decision |
| Knowledge report, three silent cells | "3 given cell(s) closed silent"; no "never used" line. 2.141.0 calls the same principle "never used" |
| Knowledge report, one cell that answered none | "given to 5 cell(s), 1 answered" |
| Stop hook, routed reply with no principle | No principle warning; the playbook warning still appears. 2.141.0 gives both |
| High-risk gate with no ref | Refused; the text leads to the hats and to the record |
| High-risk gate after a plan edit | Refused: "plan.md changed since the consult"; the text needs no new run |
| Same digest recorded again | The gate then passes |
| Stop hook with gate bypass; owed-work reply of the hook | Both give the new text |

## Undo

`git merge-tree` tried each undo and changed no file.

- Part A alone: no source file conflicts. Six generated files conflict: four `.bee-render.json`, `.bee/onboarding.json` and `release-manifest.json`. Run `bee dev regen` after the revert.
- Part B alone (both commits): no conflict. The tree is the same as `134eb19a3`.

## Not proven

- Codex and Windows. No run used them.
- That a real leader asks the hats at the correct time, and the time that this saves.
- That a digest came from hats. bee cannot check it, and only the text guards it.
- The owed-work text through a live Pi session. The hook was called directly.

The throwaway project is in `.bee/tmp/hat-once-proof` (16 MB, two runs). It stays there because the machine policy forbids cleanup.
