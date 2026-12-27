---
name: bee-writing-skills
description: >-
  Write and edit bee skills to one standard. Use when creating a new bee skill, editing an existing one, or fixing the triggers of a skill. Do NOT use for project-specific AGENTS.md conventions or one-off instructions.
metadata:
  version: '0.1'
  ecosystem: bee
  dependencies: []
---

# Writing Bee Skills (comb building)

Rules stated bare — decision IDs: `references/provenance.md`; quoted
headings resolve in the named reference.

## Write and check

1. Name the behavior the edit changes. When it changes none (wording, a
   deletion, a pointer), read the diff for consistency: each cited file and
   heading exists, and no other text still states the old rule.
2. Write the smallest text that gives the behavior. Text for a problem nobody
   saw bloats the skill and gets skipped.
3. When behavior changes, take the smallest check that shows the criterion of
   the edit. A changed permission, data or safety rule also shows its refusal.
4. Walk the checklist below; `node --check` any shipped script. Report a part
   you did not check as unverified.

## SKILL.md checklist (bee conventions)

- [ ] YAML frontmatter starts on line 1 (`---`); `name` hyphen-case with the `bee-` prefix, matches the directory exactly
- [ ] `description`: one purpose clause, then "Use when..." triggers — NEVER a workflow/step summary (agents follow the description and skip the body); third person, ≤300 chars, enforced by the budget fence in tests/skill_triggers.rs
- [ ] Trigger cases: a new or renamed skill adds at least 3 briefs that open it and 2 near misses that must not, to `packages/bee-rs/crates/bee/tests/fixtures/skill-triggers.json` (`brief`/`expect`/`near`; a brief never names its skill) — the suite's `skill_triggers` test refuses a skill with none; `BEE_SKILL_TRIGGER_EVAL="claude -p" cargo test --test skill_triggers -- --ignored` asks a real agent, only when the user wants that run (per skill-trigger-cases D7)
- [ ] `metadata.version: '0.1'`, `metadata.ecosystem: bee`, `metadata.dependencies` mapping or `[]` (never a YAML array of objects — `references/checklist-examples.md` ("Dependency metadata style"))
- [ ] Information density, not length: overflow to exactly one level of `references/`; a body line earns its place only by changing agent behavior — a line that doesn't belongs in `references/`
- [ ] Prose follows the instruction-spec standard — imperative rules, trigger framing, constraint first, one word one meaning, token economy: `references/prompt-style.md` ("The seven laws"); edits to existing skills also honor its frozen-heading and protocol-vocabulary guardrails
- [ ] **Regrowth law:** a new learning lands in the knowledge bundle or `references/` by default; edit the body itself only for a load-bearing invariant
- [ ] **Per-turn rules (chat shape, communication) are never exiled to references** — they live in the always-loaded layer; a reference nothing forces open is a rule nothing follows
- [ ] Commands quoted in the body match the `.bee/bin` CLI surface in `docs/07-contracts.md` ("CLI surface") verbatim
- [ ] Short `Headless` section; every irreversible stop stated once, at normal volume, with its reason in the same sentence (`references/checklist-examples.md` ("Stating a rule"))
- [ ] Ends with the handoff sentence: `[Outcome]. Invoke bee-<next-skill> skill.`
- [ ] Cross-references other skills by name (`Invoke bee-planning`), never inlines their content

Description-trap example: `references/checklist-examples.md` ("Description trap").

## Headless

`mode:headless`: ambiguous design choices (scope, naming) go to an
`Outstanding Questions` section of the terminal report, never guessed.

## Handoff

Skill written and checked. Invoke bee-hive skill.

| Reference | When to Load |
|---|---|
| `references/prompt-style.md` | the seven prompt-style laws and the edit guardrails, load before writing any skill prose |
| `references/checklist-examples.md` | description trap, dependency-metadata YAML, stating a rule |
| `references/provenance.md` | decision IDs + rationale behind each body rule |
