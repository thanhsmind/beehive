# Sketch: let the harness do the chores

No solution is chosen here. The seats read this page, `CONTEXT.md` and, where a question needs it, `PRD.md` and the code.

## Goal

A worker gets what it needs to do its cell, reports its judgement one time, and bee collects the facts and hands them over. The first case to repair: a red test that one cell left for the next cell and that did not reach the prompt of that cell. Then: less repeated typing and fewer false refusals, with no proof lost.

## Scope and limits

Decisions D1 to D9 of `CONTEXT.md` are settled. Parts A (hand-over), B (one report), C (false refusals, usage) and D (merge facts, instructions of the finish, wave totals) are all in scope. No new command, store, YAML or policy file. No right, gate or proof gets weaker. Old reports, flags and JSON readers keep working.

## Facts

See `Facts found` in `CONTEXT.md`. Two of them are important for the choice: 717 of 821 stored items name no receiver, and the tokenizer with the fault serves the write guard too.

## Pass criteria

As in `CONTEXT.md`.

## Open questions

- How does a serious item with no named receiver reach somebody, when a word list may not decide how serious it is?
- Which git source says reliably what one cell changed, and what does bee do when the sources differ?
- What can a change of the shared tokenizer open or close in the other guards?
- Which existing view is the place for the merge facts?
- Which text of the worker prompt can go, and who still reads it?
- What is the smallest check for each part?
