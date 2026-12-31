# Coverage: ps-7, herding skills

Base `9f253eb96`. 17 source files. Each was read one time, in full.

| path | changed or kept | reason or what left |
|---|---|---|
| `skills/bee-herding/SKILL.md` | changed | A clause that "Role boundary" says again on the same page; the "zero behavior change" history of the runtime adapter. |
| `skills/bee-herding/README.md` | changed | Same-page repeats: the merge proof check, the enable marker, the containment list (three times), the running-agent stop advice. The "start the skill" paragraph moved from the merge section to "Turn it on". The pointer to a missing heading "Accepted risk" now names "Safety boundaries". |
| `skills/bee-herding/agents/openai.yaml` | kept | Six lines of runtime metadata: display name, description and invocation policy. |
| `skills/bee-herding/references/dispatch-dry-run.md` | changed | The section "Why the real dispatchable set is empty today" repeated §5 and held status of an old backlog. Its rule stays under the §5 conclusion. The transcripts are recorded evidence and stay as they are. |
| `skills/bee-herding/references/dispatch-prompt.md` | kept | Prompt of a cold process. Its repeats stay, and `agent_context_surface` pins its copied paragraph. |
| `skills/bee-herding/references/merge-prompt.md` | kept | Prompt of a cold process, pinned the same way. |
| `skills/bee-herding/references/operational-invariants.md` | changed | History of herdr 0.8.0, of retired delivery rules and of dated smoke runs; design praise; same-page repeats about the tmux allowlist, the cockpit transport key, the lane filter, the herding slot route and the stop file. Each failure record keeps its limit and one short reason. All headings and the "Spawn resilience" handle stay. |
| `skills/bee-herding/references/role-bootstrap.md` | changed | A line about the structure of the document and a sentence that repeated "one-shot". |
| `skills/bee-herding/references/role-dispatch.md` | changed | Explanations around the chat pane, the fallback occupancy answer, the worktree path and the interlock. The `touch` of the enable marker now names the owner as its actor, as `README.md` does. |
| `skills/bee-herding/references/role-dispatch-spawn.md` | changed | Failure records and repeats shortened. "An unrecognised token 0 is a typed error" contradicted `operational-invariants.md` and the code (bee does not check the token), and now says so. |
| `skills/bee-herding/references/role-merge.md` | changed | "Merge quick reference" repeated the whole page. Also gone: two repeats of the proof check and the essay on retries. Fixed: two pointers to sections of the dispatch role that the merge agent does not read, "the four conditions read the uat gate" (the merge reads it), and "dispatch repairs tail-stuck" (it only reports). |
| `skills/bee-herding/references/route-prompt.md` | changed | Three line-number pointers into `role-merge.md`; two already pointed at the wrong lines. They are section pointers now. Prompt of a cold process, so all else stays. |
| `skills/bee-herding/references/spawn-proof.md` | changed | Pre-0.8.0 history and explanations that the takeaways repeat. The wrong pointer `role-dispatch.md` §8 is now `role-dispatch-spawn.md` §8. Step numbers, takeaway numbers, commands and observed values stay, because `fleet` comments cite them. |
| `skills/bee-herding/references/supervisor-prompt.md` | changed | "Ten signals" is now "nine": the page lists nine, and so does the code (nine and `none`). "The other three signals" is now "No other signal". Prompt of a cold process, so all else stays. |
| `skills/bee-herding/references/wave-runs.md` | changed | The split example used the retired `--ratio 0.5` and pointed at the wrong file for §8. The token 0 claim is corrected as above. Two filler sentences. |
| `skills/bee-herding/scripts/bootstrap-cockpit.sh` | kept | Executable script, not prompt text. The shrink makes no change to code. |
| `skills/bee-herdr/SKILL.md` | changed | "Red Flags" quoted back six rules of the same page: no Enter into a composer, no `send-keys`, the screen is no proof, outcomes come from the result file, resolve the pane id, the envelope wrap. Also one metaphor, one repeat and one "observed live". |

## Lines that `compare.py` prints

| line | why it left |
|---|---|
| `bee automation`, `bee chain`, `bee has no run-until-`, `bee workers running concurrently` | Prose that the pattern reads as a command. No verb left. |
| `bee herding control-loop` in `role-dispatch-spawn.md` | A contrast in parentheses. Other herding files still name the verb. |
| `--help`, `--tab` | Parts of removed history and failure detail. |
| `docs/history/<slug>/CONTEXT.md` in `dispatch-dry-run.md` | It was in the removed section. `role-dispatch-spawn.md` §5 holds the rule. |
| `role-dispatch.md` in `wave-runs.md` | Wrong pointer, now `role-dispatch-spawn.md`. |
| Three headings | "Merge quick reference" and "Red Flags" are repeats; the dry-run section is a repeat. No file cites them. |
| "exactly ten signals" heading | Renamed to "nine". No file cites it. |
