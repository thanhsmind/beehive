# Writer card: prompt shrink

One standard for each writer cell. Read `CONTEXT.md` first (D1 to D9), then this card.

## Do

1. Read each file of your cell one time, in full.
2. For each paragraph ask: does an agent act differently without it? Remove only:
   - a repeat that the same reader gets at the same moment;
   - an explanation that a model knows and that gives no rule;
   - an order that starts work nobody asked for;
   - history, status and metaphors that carry no rule.
3. Shorten what stays only when each limit keeps its sense.
4. Leave a file that is already short or dense. "Kept" with a reason is finished work. No word number is a goal.
5. Fix a contradiction or a wrong pointer that you meet inside your files. Outside them, name it in `found`.

## The five habits that lose a rule

| Habit | Not | Yes |
|---|---|---|
| "only" or "never" falls off | Reuse recorded proof. | Never re-run a recorded proof. |
| A stop condition goes as filler | Check the changed part. | Check the changed part, then stop. |
| A merge drops the safety half | Skip rare cases. | Skip rare, small, reversible cases. Prove data loss, permissions and acts that cannot be undone also when rare. |
| A named thing becomes an adjective | Keep verify cheap. | Verify is a cheap check, never an end-to-end run or a full suite by default. |
| The actor changes | If the supervisor asked | If the owner asked, in words |

After the edit, read each line that you removed. Each rule in it is still said to the same reader, or it comes back.

## Who reads it

- A herding worker gets only its prompt and its brief. It never gets `execute.md`. A rule for a worker stays in full in `worker-cell.md`, `peer-boot.md`, the agent templates and the brief.
- A leader, a skill reader and a playbook reader may follow a pointer. There one home and one pointer with the file and the heading is enough.
- A cold process (herding role prompts, reflect reviewers) reads no other file first. Its repeats stay.

## Bytes that stay as they are

- Placeholders `{{...}}`, the borders `{{#if}}` and `{{/if}}`, and the block a line is in.
- Status tokens, JSON keys, commands, flags, paths, gate, lane and phase names, decision ids, `cell: <id>`, `REVIEW_HEAD_MISMATCH`, `found a better route` and the three other departure kinds, the proof form `<command> — <result> — <scope reason>`.
- Frontmatter: `name`, `description`, triggers, `disable-model-invocation`, `metadata`.
- Every heading. Do not rename, move to a different level or delete one that any file cites. Search `packages/`, `expertise/`, `skills/`, `docs/knowledge/` and the Rust strings before you remove one.
- `rule:` markers with their text, `bee:only` blocks and `content-boundary:` lines.
- The section "Hat wave" of `gates-and-delegation.md` with its seat table. A different page points there and holds no copy of the procedure.
- A `## Situations` line of a playbook: ``- `name` — triggers — delivers: text``.
- Lines that a test pins: the allowlists in `agent_text_unhobbled.rs` and `agent_context_surface/mod.rs`, the strings in `rule_index_parity.rs`, `instruction_laws.rs` and `critical_signatures.rs`. Search `packages/bee-rs/crates/bee/tests` for the name of your file before you edit it.
- Each `bee` verb that a file names keeps at least one mention in `skills/` or `packages/bee/`.

## Do not

- Change Rust logic, `scripts/`, generated copies (`.bee/LEADER.md`, `.bee/playbooks`, `.bee/expertise`, `.bee/bin/prompts`, `.claude/`, `.agents/`, `.claude-plugin/`, `.codex-plugin/`, `.codex/`) or a file of a different cell.
- Run `bee dev regen` or the full test suite. Cell ps-12 runs the generator one time for all.
- Add a test, a check, a checklist, a size limit or a new rule.
- Put a word in capitals for force, or add a phrase such as "think step by step".

## Prove and hand over

1. Run `python3 .bee/spikes/prompt-shrink/compare.py <your files or folders>`. It prints the words before and after, and each heading, command, placeholder, marker or frontmatter line that left the text. Repair or explain each line it prints.
2. Write `docs/history/prompt-shrink/coverage/<cell>.md`: one row for each source file of your cell, `| path | changed or kept | reason or what left |`. Group no files. A kept file has a real reason, not "fine".
3. Other writers commit in this worktree at the same time. Stage only your own paths, and commit with `git commit -m ... -- <your paths>`. When git reports `index.lock`, wait and try again; never delete the lock.
4. Write prose in ASD-STE100 Simplified Technical English. Text that you do not change stays as it is.
