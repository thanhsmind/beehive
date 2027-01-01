# Hat synthesis: runtime-drift

Scope consulted: D1 to D6 of `CONTEXT.md` at `f808b44dd`, before a solution existed. One round, 2027-01-01. Answered: all five seats (facts-gaps, alternatives, user-impact, risks, value). Silent: none.

## Taken

- Regen does not write the Codex agent files (facts-gaps, alternatives, value). The owner wants them in step through regen, so regen gets a small render step. Cell rd-2.
- The guard goes into both phases, under the exact name `supply-chain`, so that a herded pane keeps it (risks, alternatives). Cell rd-1.
- `hooks_wiring.rs` stays as it is: its other lists serve only programs without `pre-tool` (alternatives, value). No settings file changes.
- The `execute.md` lookup follows `playbook_ref` and has a fallback that needs no tool (user-impact, alternatives, facts-gaps). Cell rd-2.
- Each old limit clause maps to a new bullet before the cut (risks). Cell rd-2.
- The reflect example uses a sample id and no `<ids>`, because a shell reads `<` as a redirect. It has one call for a mistake and one for a clean run (user-impact). Cell rd-2.
- The recorded `--force` result stays as history. Only the command changes, with a note (alternatives, facts-gaps, value). Cell rd-2.

## Dismissed

- Ask the owner before D2 (value): the owner asked for these files to be in step through regen, and the step is the direct way.
- Copy the TOML files one time by script (value): the drift comes back at the next template edit.
- A sweeper for old snapshots (risks): the Codex entry has the same limit, and the owner did not ask for it.
- Remove the repeat of plugin plus settings (risks, user-impact): each guard has it today. It is named as a limit.
- `CODEX_THREAD_ID` for letters (user-impact): outside the scope.
