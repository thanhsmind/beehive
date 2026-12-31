# Coverage: ps-8, craft skills

| path | changed or kept | reason or what left |
|---|---|---|
| skills/bee-architect/LICENSE.pstack | kept | License text of the ported skill. It gives no order and must stay whole. |
| skills/bee-architect/SKILL.md | changed | Left: repeats of later phases and of the red flags file, reasons that give no rule, template headings listed twice, the converge and no-answer rules that the named section Blind lanes and convergence holds. Fixed: Phase E no longer orders lanes again, which Phase B forbids without the owner. |
| skills/bee-architect/references/design-red-flags.md | kept | Short and dense. It is the source of the grading criteria: one for each screen. |
| skills/bee-architect/references/rationale-template.md | changed | Left: three closing reasons in the italic notes. Each instruction and heading stays. |
| skills/bee-architect/references/runner-prompt.md | kept | The brief of a design lane goes out as one unit, so it stays whole. |
| skills/bee-arena/LICENSE.pstack | kept | License text of the ported skill. It gives no order and must stay whole. |
| skills/bee-arena/SKILL.md | changed | Left: the intro that listed the phases, explanations after rules, a second statement of the judge timing. Gates for opening runners and each dispatch command stay. |
| skills/bee-blast-radius/LICENSE.pstack | kept | License text of the ported skill. It gives no order and must stay whole. |
| skills/bee-blast-radius/SKILL.md | changed | Left: the comparison with bee-how and bee-why, persuasion, and the dispatch commands that bee-arena Phase A holds. The proof ladder and the owner condition for bee-arena stay. |
| skills/bee-comment-review/LICENSE.pstack | kept | License text of the ported skill. It gives no order and must stay whole. |
| skills/bee-comment-review/SKILL.md | changed | Left: two repeats in steps 3 and 4. The allowlisted step 2 line is unchanged. |
| skills/bee-comment-review/references/comment-reviewer.md | kept | Reviewer prompt that goes out alone, with allowlisted lines. It stays whole, the persona lines also. |
| skills/bee-fanout/LICENSE.pstack | kept | License text of the ported skill. It gives no order and must stay whole. |
| skills/bee-fanout/SKILL.md | changed | Left: the list of shapes said twice, the description of swarming, the result table said twice, reasons after rules. |
| skills/bee-figure-it-out/LICENSE.pstack | kept | License text of the ported skill. It gives no order and must stay whole. |
| skills/bee-figure-it-out/SKILL.md | changed | Left: persuasion, the plan.md line said twice, trail rules that bee-show-me-your-work holds. Fixed: fan-out work that changes files goes to bee-swarming, as bee-fanout already says. |
| skills/bee-how/LICENSE.pstack | kept | License text of the ported skill. It gives no order and must stay whole. |
| skills/bee-how/SKILL.md | kept | Short. It only scopes the question and points at Trace; each line is a routing or reply rule. |
| skills/bee-interrogate/LICENSE.pstack | kept | License text of the ported skill. It gives no order and must stay whole. |
| skills/bee-interrogate/SKILL.md | changed | Left: background on model differences, generic merge steps, severity definitions that the reviewer prompt holds. The intent question to the user, P1 blocking and the output shape stay. |
| skills/bee-interrogate/references/code-quality-review.md | kept | Part of the reviewer prompt that goes out alone, so it stays whole. |
| skills/bee-interrogate/references/lead-judgment.md | changed | Left: reasons and flourishes around each filter, and the Dismissed rationale that the output format of the skill already gives. Each filter, the P1 rule and each heading stay. |
| skills/bee-interrogate/references/reviewer-prompt.md | kept | Reviewer prompt that goes out alone, with placeholders. It stays whole. |
| skills/bee-interrogate/references/rubric.md | kept | Part of the reviewer prompt that goes out alone, so it stays whole. |
| skills/bee-show-me-your-work/LICENSE.pstack | kept | License text of the ported skill. It gives no order and must stay whole. |
| skills/bee-show-me-your-work/SKILL.md | changed | Left: reasons for the TSV form, two of four example rows, repeats about rendering. The columns, the formula guard, the audit and the required reviewer stay. |
| skills/bee-show-me-your-work/references/decision-log-template.tsv | kept | Header row of the log schema. |
| skills/bee-show-me-your-work/scripts/log.sh | kept | Runtime script, out of scope (D4). It holds no instruction text. |
| skills/bee-teach/LICENSE.pstack | kept | License text of the ported skill. It gives no order and must stay whole. |
| skills/bee-teach/SKILL.md | changed | Left: the port note, a second statement of the two procedures, the diagram series rule said several times, style rules that bee-unslop holds and that this skill orders the writer through. |
| skills/bee-technical-writing/LICENSE.pstack | kept | License text of the ported skill. It gives no order and must stay whole. |
| skills/bee-technical-writing/SKILL.md | changed | Left: the port note, fetch history, reasons after rules, rules said in two layers, the review checklist that repeated the layers, the commentary after the worked example. Each writing rule and heading stays. |
| skills/bee-unslop/LICENSE.pstack | kept | License text of the ported skill. It gives no order and must stay whole. |
| skills/bee-unslop/SKILL.md | changed | Left: the port note, the Voice line that repeated Scope, reasons inside rules 13, 14 and 26. Rule numbers and word lists stay. |
| skills/bee-why/LICENSE.pstack | kept | License text of the ported skill. It gives no order and must stay whole. |
| skills/bee-why/SKILL.md | kept | Short. It only scopes the question and points at Provenance sweep; each line is a routing or reply rule. |
| skills/bee-writing-skills/SKILL.md | changed | Left: the header note and the example pointer that the reference table holds, the law names that prompt-style holds, two reasons. Each checklist item stays. |
| skills/bee-writing-skills/agents/openai.yaml | kept | Generated from the frontmatter, which did not change. |
| skills/bee-writing-skills/references/checklist-examples.md | changed | Fixed: the dependency example named a Node runtime that bee no longer uses; it now shows the bee-cli form. Left: repeats of the checklist and of law 5. |
| skills/bee-writing-skills/references/prompt-style.md | changed | Left: one example that restated law 1, which law 3 calls bloat. The laws and guardrails stay. |
| skills/bee-writing-skills/references/provenance.md | changed | Fixed: `bee.mjs decisions search` is now `bee decisions search`. Left: one history phrase. Each decision id stays. |
| skills/bee-writing-skills/scripts/render_openai_metadata.mjs | kept | Runtime script, out of scope (D4). It holds no instruction text. |
| skills/bee-writing-skills/scripts/test_openai_metadata.mjs | kept | Test file. No test changes in this cell. |

## Lines that compare.py reports as gone

| file | line | where it is now |
|---|---|---|
| skills/bee-blast-radius/SKILL.md | `bee dispatch prepare`, `--runtime`, `--kind`, `--role`, `--json`, `bee team table` | `bee-arena` Phase A step 3, which step 6 now points at. |
| skills/bee-figure-it-out/SKILL.md | `bee decisions log` | `bee-show-me-your-work`, second paragraph, which Phase D runs through. |
| skills/bee-writing-skills/references/checklist-examples.md | `bee records via the`, `bee skills` | Not commands. They were prose words of the old Node example. |
