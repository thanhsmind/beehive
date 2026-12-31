# Coverage: prompt shrink

Base `9f253eb96`. Words are from `.bee/spikes/prompt-shrink/compare.py` at the tree of cell ps-12. The row for each file, with its reason, is in the linked files of `coverage/`.

## The 234 inventory files

The inventory is each Markdown and template file under `packages/bee/` (design packs not included), `skills/` and `expertise/`, with `AGENTS.md` and `CLAUDE.md`. At the base it has 234 files and 244,779 words. Each file has a row. No gap.

| Group | Read | Changed | Kept | Words before | Words after | Reason for the group | Rows |
|---|---|---|---|---|---|---|---|
| Prompts | 5 | 1 | 4 | 2,373 | 2,336 | `worker-cell.md` loses a repeat. The other four are limits that a reader gets from no other file. | [ps-1](coverage/ps-1.md) |
| Agent templates | 6 | 5 | 1 | 1,720 | 1,538 | The output format leaves a template, because the paired prompt states it. Role limits stay, because Codex sends a prompt without its template. | [ps-1](coverage/ps-1.md) |
| Leader text and playbooks | 13 | 2 | 11 | 7,779 | 7,624 | Short, marked rules. Only the two supervisor playbooks had repeats. | [ps-2](coverage/ps-2.md) |
| Skills | 40 | 37 | 3 | 47,545 | 43,601 | Repeats, general knowledge and history leave. Gates, limits, triggers and rights stay. | [ps-2](coverage/ps-2.md), [ps-4](coverage/ps-4.md), [ps-5](coverage/ps-5.md), [ps-7](coverage/ps-7.md), [ps-8](coverage/ps-8.md), [ps-9](coverage/ps-9.md) |
| References | 67 | 44 | 23 | 94,870 | 86,674 | A reference opens by section, so many are kept. The changed ones lose a second copy of their home rule or a story. | [ps-1](coverage/ps-1.md), [ps-2](coverage/ps-2.md), [ps-4](coverage/ps-4.md), [ps-5](coverage/ps-5.md), [ps-7](coverage/ps-7.md), [ps-8](coverage/ps-8.md), [ps-9](coverage/ps-9.md) |
| Principles | 38 | 34 | 4 | 9,825 | 8,644 | A principle keeps its trigger and its rule. Explanation that gives no rule leaves. | [ps-10](coverage/ps-10.md) |
| Planning playbooks | 36 | 25 | 11 | 21,739 | 17,459 | Steps that the planning skill already orders leave. Each situation line stays. | [ps-6](coverage/ps-6.md) |
| Expertise | 29 | 26 | 3 | 58,928 | 46,186 | The guides stay universal. Repeats, background knowledge and reasons leave. Rules and thresholds stay. | [ps-10](coverage/ps-10.md), [ps-11](coverage/ps-11.md) |
| Total | 234 | 174 | 60 | 244,779 | 214,062 | | |

## Outside the inventory

| Group | Read | Changed | Kept | Words before | Words after | Reason for the group | Rows |
|---|---|---|---|---|---|---|---|
| Rust text | 12 | 3 | 9 | not counted | not counted | `compare.py` reads no Rust. The worker brief and two hook files lose repeats. The other messages hold one command, limit or right each. | [ps-3](coverage/ps-3.md) |
| Design text that bee owns | 11 | 5 | 6 | 8,946 | 7,936 | The six `SKILL.md` files and `additions/`. Files that the sync script writes are not bee text. | [ps-11](coverage/ps-11.md) |

The other 148 files under `packages/bee/design` were not read. The reason is in [ps-11](coverage/ps-11.md).

The inventory holds no `agents/openai.yaml` file. There are 13. The writer cells have rows for 11. This cell read the other two:

| path | changed or kept | reason |
|---|---|---|
| `skills/bee-planning/agents/openai.yaml` | kept | The interface text of the skill. Its description is a trigger. |
| `skills/bee-swarming/agents/openai.yaml` | kept | The interface text of the skill. Its description is a trigger. |

## Checks on the assembled tree

- The generator ran one time after the last writer. No source that it renders changed after that run.
- The contract tests of the cell's verify command read the assembled tree.
- A search of prompts, agent templates, expertise, the five playbooks, design text that bee owns and Rust strings found no citation of a missing file or heading that this feature made. No heading that left a file is cited.
