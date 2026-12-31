# Coverage: ps-1

Base `9f253eb96`. Each file was read in full one time. Words are from `compare.py`: 13 files, 8819 to 7851.

One rule decides what leaves a template: the output format leaves it, because each dispatch pairs the template with a prompt that states the format. A role limit such as "read only" stays in both, because Codex sends the prompt without the template.

| path | changed or kept | reason or what left |
|---|---|---|
| packages/bee/prompts/worker-cell.md | changed, 1622 to 1585 | `Proof rules` joined `Check limits`; the refused-operation rule moved to `Contract`, which each reader also gets. `Prove the requested behavior` and the tester line on rare triggers are now said one time. The herding line no longer names `knowledge_used` and `principles_used`: the herding brief asks for both under "Cap answers". Native inputs list `execute.md`, so the separate "Read execute.md" line left. All readers get the cell's `read_first` paths as an input, because "read these only" hid them. A short file may be read whole. The reasons "unbounded output fills your context" and "why this work matters" left. |
| packages/bee/prompts/advisor.md | kept | No line is said two times in it. The seat line carries the hat rule (D7). "Read-only" must stay for a load without a template. |
| packages/bee/prompts/gather.md | kept | 55 words, no repeat, and it goes alone on Codex. |
| packages/bee/prompts/peer-boot.md | kept | Each bullet is a limit. Its comment rule repeats `worker-cell.md` for a cell peer, but a peer with another brief gets it only here. |
| packages/bee/prompts/reviewer.md | kept | No line is said two times in it. Each rule is a blocking ground, a stop or the head check. |
| packages/bee/agents/bee-comb.md.tmpl | changed, 428 to 343 | "Execute only the assigned cell" (role line and prompt say it). The status token list (the native prompt gives it with payloads). The design gate, Node 20 and missing-skill lines, which the design preamble gives to the same worker; "say so plainly in your report" stays. |
| packages/bee/agents/bee-elder.md.tmpl | changed, 209 to 177 | The digest format with recommendation, confidence and falsifier: `advisor.md` gives it in more detail in the same load. |
| packages/bee/agents/bee-forager.md.tmpl | changed, 266 to 234 | The digest format (the prompt's digest contract; "never paste a file body back" stays). "Accept/reject" and "decide" were one rule. |
| packages/bee/agents/bee-guard.md.tmpl | kept | Its two digest forms (severity findings, verdict) are in no prompt. Its command limits are fuller than the prompt line. |
| packages/bee/agents/bee-scout.md.tmpl | changed, 228 to 200 | The digest format (the prompt's digest contract). |
| packages/bee/agents/bee-worker.md.tmpl | changed, 329 to 324 | "Execute only the assigned cell". The status token list stays: the deployment brief has no other list. |
| skills/bee-swarming/references/execute.md | changed, 1407 to 962 | What `worker-cell.md` already says: inputs, assigned cell, architecture and install stop, locked decisions, open choices, why and out of scope, knowledge delta, commit trailer, token payloads, result form, and the tester steps (now one pointer to the `Tester` block). A missing piece is added only inside the files of the cell. The stale "65%" handoff mark left: the rule uses the token mark that the prompt states. |
| skills/bee-swarming/references/worker-details.md | changed, 3319 to 3015 | Result form pointer now names `worker-cell.md`; the four token reports keep their real home. The gate-time consult name left and its digest form moved into the nudge shape. Repeats inside the file: test record, navigation-aid line, report mirror, "no new report schema". History and reasons in the departure, conformance and red-test text. The pointer to "step 2" of `execute.md` left. A needed file outside `files` is now a question, as in `execute.md`. The leader check stays in place. |

## Lines that `compare.py` prints

| line | why it is safe |
|---|---|
| `bee-comb.md.tmpl`: `[DONE`, `[BLOCKED`, `[HANDOFF`, `[PARKED`, `[NOOP` | A design cell always carries the native status block of `worker-cell.md`. `[BLOCKED]` also stays in the template. |
| `execute.md`: `bee test`, `--affected`, `--base` | The `Tester` block of `worker-cell.md` holds the command, and `execute.md` points to it. |
| `execute.md`: `bee knowledge consolidate` | The knowledge-delta line of `worker-cell.md` holds it. |
| `execute.md`: `[DONE`, `[NOOP` | The native status line of `worker-cell.md` holds both with their payloads. |
| `execute.md`: `AGENTS.md`, `CONTEXT.md` | The inputs list of `worker-cell.md` holds both. |
