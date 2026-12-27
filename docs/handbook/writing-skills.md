# Writing bee skills (comb building)

> Maintainer guide — bee development, not shipped product.

Quoted headings resolve in the named reference.

## The constitution (what a skill body may contain)

Before the cycle, the placement question. Skills are the **craft** layer; the
CLI and hooks are the **machine**; `docs/` is **memory**. Six rules follow, and
a body that breaks one is fixed by moving content, not by rewording it:

- **Flow lives in the CLI.** A skill step invokes at most one flow verb. If a
  step must sequence three or more CLI calls to express one intent, that
  sequence is a missing verb — file it, don't narrate it.
- **The machine teaches at the point of contact.** Every refusal and flow-verb
  output names the next action. Prose never pre-explains what the machine
  will say anyway.
- **Single source for every rule.** A rule the machine enforces is *deleted*
  from prose. Prose keeps the intent ("cap with proof; the CLI refuses
  otherwise and tells you how to fix it").
- **Provenance exile.** No decision IDs, no deleted-rule changelogs, no
  bee-source `file:line` citations in a skill body or in CLI help. That map
  lives in `docs/decisions/`; provenance and old creation logs live in
  `docs/decisions/skills/`.
- **Portability litmus.** Every skill must make sense dropped into a foreign
  repo. A sentence that only means something to someone developing bee itself
  belongs in `docs/`, not in the product.
- **Craft over choreography.** Bodies teach judgment — what makes a good cell,
  a good plan, a good finding — and delegate mechanics to the CLI. Depth that
  is craft rather than flow goes to `expertise/`, referenced as
  `.bee/expertise/<guide>.md`.

## Write and check

1. Name the behavior the edit changes. When it changes none (wording, a
   deletion, a pointer), read the diff for consistency: each cited file and
   heading exists, and no other text still states the old rule.
2. Write the smallest text that gives the behavior. Text for a problem nobody
   saw bloats the skill and gets skipped.
3. When behavior changes, take the smallest check that shows the criterion of
   the edit. A changed permission, data or safety rule also shows its refusal.
4. Walk the checklist below; `bash -n` any shipped script. Report a part you
   did not check as unverified.

## SKILL.md checklist (bee conventions)

- [ ] YAML frontmatter starts on line 1 (`---`); `name` hyphen-case with the `bee-` prefix, matches the directory exactly
- [ ] `description`: one purpose clause, then "Use when..." triggers — NEVER a workflow/step summary (agents follow the description and skip the body); third person, ≤1024 chars
- [ ] `metadata.version`, `metadata.ecosystem: bee`, and `metadata.dependencies` as a **mapping** (never a YAML array of objects — `writing-skills-references/checklist-examples.md` ("Dependency metadata style")). A skill that drives state declares the `bee-cli` dependency on `.bee/bin/bee` with its `missing_effect`
- [ ] Information density, not length: overflow to exactly one level of `references/`; a body line earns its place only by changing agent behavior — a line that doesn't belongs in `references/` or `expertise/`
- [ ] **Regrowth law:** a new learning lands in the knowledge bundle, `expertise/`, or `references/` by default; edit the body itself only for a load-bearing invariant
- [ ] **Per-turn rules (chat shape, communication) are never exiled to references** — they live in the always-loaded layer; a reference nothing forces open is a rule nothing follows
- [ ] Commands quoted in the body match the **live** surface — `bee --help --json` for porcelain, `--help --all --json` for everything — and use the flow spelling where one exists (`bee gate`, not `bee state gate`)
- [ ] Short `Headless` section; every irreversible stop stated once, at normal volume, with its reason in the same sentence (`writing-skills-references/checklist-examples.md` ("Stating a rule"))
- [ ] Ends with a **References table**: one row per `references/` file and per `.bee/expertise/` guide, each with a *when to load* trigger — the routing surface is the skill's last section
- [ ] Cross-references other skills by name (`Invoke bee-planning`), never inlines their content

Description-trap example: `writing-skills-references/checklist-examples.md` ("Description trap").

## Headless

`mode:headless`: ambiguous design choices (scope, naming) go to an
`Outstanding Questions` section of the terminal report, never guessed.

## Shipping the edit

A skill body is not the only copy. Regenerate the rendered trees
(`bee dev render-skill-trees`) so `.claude/skills/`, `.claude-plugin/skills/`,
and `.codex-plugin/skills/` move in lockstep — never hand-edit a render — and
run the text tests that read the skill before the cap. The affected tests run
before the merge.

## Handoff

Skill written and checked. Invoke bee-hive skill.

| Reference | When to Load |
|---|---|
| `writing-skills-references/checklist-examples.md` | description trap, dependency-metadata YAML, stating a rule |
