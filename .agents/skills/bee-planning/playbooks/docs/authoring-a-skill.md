# authoring-a-skill

You own the skill's voice. In agent-facing prose an unhelpful sentence becomes
an instruction.

1. Author the skill through `bee-writing-skills`.
2. Validate the skill: the frontmatter has `name` and `description`, every
   file the skill references exists, and every cross-skill link resolves.
3. Add test cases when the skill is structural; skip them when it is
   subjective.
4. Land the capped work with `bee worktree merge`
   (`playbooks/session/opening-a-pr.md` step 6); the `uat` acceptance at
   `bee close` stays the owner's.

When in doubt, delete. Tell the agent to do the thing and skip the reason;
explain only when the rule is confusing without one. Point at structural
sources (types, READMEs, config), not hardcoded details
(`bee-principle-encode-lessons-in-structure`). Delegate to other skills by
path and do not restate them. A workflow you keep hitting that no skill
captures is a new skill to propose.

Reply: summary of the skill, key design decisions, validation notes.

Proof line: the validation that ran (frontmatter, referenced files, links) and
its output.
