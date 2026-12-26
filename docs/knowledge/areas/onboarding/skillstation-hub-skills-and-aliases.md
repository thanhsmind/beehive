---
type: bee.area
title: Onboarding — Skillstation hub skills and the /<id> alias
description: "Why a hub skill served over MCP cannot be started with /<id>, what bee skillstation install and bee skillstation alias write to make it startable, the ownership rule that protects a project's own skill folders, and why content approval stays with the hub owner."
timestamp: 2026-12-23
bee:
  id: onboarding-skillstation-hub-skills-and-aliases
  lifecycle: active
  areas: [onboarding]
  required_context: [areas/onboarding/overview.md]
  decisions: [skillstation-aliases D1-D9 (a bee skillstation verb group checks the hub skills bee relies on and writes a small alias skill so /<id> works; CONTEXT.md), skillstation-onboard-aliases D1-D7 (install and onboard write the aliases by default; the hub changes only behind --skillstation; CONTEXT.md), "skillstation-principles D1-D5, D8-D10, D12-D14 (skillstation.principles hub serves the bee-principle skills to Claude Code; CONTEXT.md)", skillstation-human-skills D1-D5 (five human-started bee skills join the hub-served set and get /<id> aliases; CONTEXT.md), skillstation-more-skills D1-D3 (nine more engine skills join the set; an alias keeps disable-model-invocation; bee-deploying publishes once; CONTEXT.md), onboard-upgrade-safety D1 (a failed hub read keeps the installed hub layout; CONTEXT.md), keep-edited-skills D4 and D6 (an edited hub link stays, also in a shared skill folder; CONTEXT.md)]
  sources: [skillstation-aliases cell ssa-1 (2026-11-14; the verb group), skillstation-aliases cell ssa-2 (2026-11-14; this concept and the README section), skillstation-onboard-aliases cells sooa-1 and sooa-2 (2026-11-14; onboard and install write the aliases), "skillstation-principles cells ssp-1 to ssp-3, ssp-6, ssp-7, ssp-9 (2026-11-14; hub-served principles)", keep-edited-skills cells kes-2 and kes-5 (2026-12-23; kept hub links)]
  authoritative_for: "onboarding: the bee skillstation verb group"
  anchors: [packages/bee-rs/crates/bee/src/verbs/skillstation_group.rs, packages/bee-rs/crates/bee/src/principles.rs, packages/bee-rs/crates/bee/src/onboard/agents.rs, packages/bee-rs/crates/bee/src/onboard/apply.rs, packages/bee-rs/crates/bee/src/onboard/plan.rs, packages/bee-rs/crates/bee/src/onboard/skills.rs, packages/bee-rs/crates/bee/src/onboard/unmarked.rs, scripts/install.sh]
  verified_at: 2026-12-13
  verified_commit: da5b78d6c80702038b71b4cd9144255ed56a417c
---

# Onboarding — Skillstation Hub Skills and the /<id> Alias

Read when: a hub skill cannot be started with `/<id>`, a skill marked
`disable-model-invocation` is unreachable, an edited hub link is kept (`it stays
untouched`) or refused (`is an edited skillstation alias`), you are changing what
`bee skillstation install` or `bee skillstation alias` writes or refuses, or
the `skillstation.principles` key (hub-served principles) behaves unexpectedly.

## Why the verb group exists

Skillstation serves hub skills to agents over MCP. A hub skill is not in the
host's own skill list, so the user cannot start it with `/<id>`. A skill that
agents may not trigger on their own is then unreachable (skillstation-aliases
D4). `skillstation skill checkout` was rejected: it copies the whole skill for
editing, so it is not an alias and leaves a second copy of the skill in the
project (skillstation-aliases D5).

## Behaviors & Operations

**Check and add the related skills.** `bee skillstation install` reports, for
each skill bee relies on, whether the hub has it. It previews by default, like
`bee onboard`; only `--apply` adds a missing skill (skillstation-aliases D1,
D3). The list is one constant in the verb module; `bee-deploying` is not on it
because `bee onboard --skillstation` owns that one (skillstation-aliases D2).

**Write an alias.** An alias is one small `.claude/skills/<id>/SKILL.md` that
tells the agent to load the real skill from the hub with
`skillstation skill show <id> --json` first (its `content` field when
`manifest.status` is `active`) and to call the MCP `skill_get` tool as the
fallback when the content sends it to a relative file of the skill, when the
status is not active, or when the CLI is missing or fails; when neither works,
it tells the user to run `skillstation connect -g` (cli-before-mcp D3, D4). The hub stays the only copy (skillstation-aliases D5).
`install --apply` aliases the listed skills that agents may not trigger
themselves; `alias <id>` aliases any active hub skill (skillstation-aliases
D4).

**Onboard and install write the aliases themselves.** `bee onboard` plans one
`skillstation_alias` item per related skill that is active on the hub, is not
model-triggerable, and whose local alias is missing or differs from a fresh
render; `scripts/install.sh` gets it by running onboard. It runs with no flag
when the Claude runtime is in scope. Planning only a missing or changed alias
keeps the recheck after apply at `up_to_date` (skillstation-onboard-aliases D1).
`--skillstation`, on `install.sh` and on onboard, additionally adds each missing
related skill to the hub as a draft; without it onboard never changes the hub
(skillstation-onboard-aliases D4, D5). Onboard reuses the alias render, the
ownership check and the hub read of the verb module rather than copying them,
and a test of it must inject the hub runner so a machine with skillstation on PATH
cannot change its result (skillstation-onboard-aliases D6). The tests that did
so were removed on 2026-12-25.

## Business Rules

- Content approval stays with the hub owner. `skill add --yes` never approves
  third-party content, so an added skill arrives as a draft and the report names
  `skillstation skill review <id>` as the owner's next step. bee never approves,
  activates or writes a hub file itself (skillstation-aliases D3).
- bee overwrites a `.claude/skills/<id>/` folder as an alias only when its
  SKILL.md carries the alias marker for that id and the link is unchanged. Any
  other folder is a refusal naming it; `--force` overrides. This protects a
  user's own skill and a bee-rendered skill (skillstation-aliases D6).
- The marker line alone does not prove that bee owns the text, because a project can edit a link and keep that line (keep-edited-skills D4).
  An unchanged link folder holds only SKILL.md, and that file matches its
  `links` row in the sidecar or, with no row, equals a known bee alias text.
  With no row, when the engine tag has the skill, the description must also
  equal the tag text or the present engine text.
  An edited link stays and is named, for a hub text change and for the switch in
  each direction. An older bee text stays in the known list, so that an unedited
  old link still upgrades; add the old text there when the alias render changes.
- The sidecar of `.claude/skills` has two optional keys, `links` and `edited_links`.
  `links` records the links that bee owns. `edited_links` remembers a link seen
  as edited, because with no engine tag an edit of the description alone looks
  like a known alias text. Limit: a link with no row cannot show such an edit
  the first time in an engine with no tag. For a related hub skill this limit
  applies also when the engine has a tag, because the tag does not have the skill.
- When skill roots are one real folder, the `links` and `edited_links` rows go in the sidecar of that folder (keep-edited-skills D6).
  That sidecar can name a runtime other than `claude`. A reader that accepts
  only `claude` loses the rows, and then an edit of a related hub link is not
  seen. The other shared-folder rules are in
  [the release concept](release-identity-and-version-parity.md).
- To take the bee version of a kept link, the owner deletes the folder and runs
  the upgrade again, or runs `bee skillstation alias <id> --force`.
- An alias is written only for a skill that is active on the hub. A draft is not
  aliased, because the hub would refuse to serve it (skillstation-aliases D4,
  D7).
- A re-run of the switch rewrites the alias after the removal, even when the file
  already equals the alias render, because the `after_publish` removal before it
  deletes the folder; only a plan without `--skillstation` skips a current alias
  (skillstation-human-skills D3-D4).
- `--skillstation` plans a publish for a skill only when the hub has no such
  skill, the hub copy is not active, or its files differ from the engine skill
  rendered for claude. Files compare as (relative path, raw sha256) sets against
  `skill show --json` `manifest.resources`. A hub read that fails keeps the
  publish, and the `after_publish` removals and `set_principles_hub` are planned
  even when no publish is (skillstation-publish-skip D1-D3).
- The design core `bee-design` and each design pack in the project's pick
  (`design.packs`, the same pick `SkillSources::picks` reads) are hub-served
  like the engine skills: published from the design root, removed from
  repo-claude after the publish, aliased, and dropped from the repo-claude
  target of both `compute_skill_sync` and `compute_design_sync` in hub mode.
  A pack the project did not pick is neither published nor aliased. A publish
  item that carries a `source` root counts as hub-served for the routing flags
  and for the failed-publish gate in apply. Pack files that link a sibling pack
  with `../bee-design-<pack>/` stay byte-equal to the engine render, so those
  links are as unresolved for a reader without that pack as they were before;
  `bee doctor`'s `design_skill` row stays ok because an alias folder is a
  directory (skillstation-more-skills D4-D6).
- `skillstation.principles` set to the string `hub` in the merged config
  (config.local.json over config.json) is read by one helper,
  `principles_on_hub`. It makes the hub principle header name
  `skillstation skill show <id> --json` first and `skill_get` as the fallback
  (cli-before-mcp D3, D4). Orient's playbook pointer and the `tools:` line of
  every rendered Claude agent file (`mcp__skillstation__skill_get`) keep
  `skill_get`: a playbook is a relative file, and reader roles have no shell
  (cli-before-mcp D4). Any other value or absence leaves both byte-identical.
  Plan and apply render agent files through the same function, so a hub-mode
  re-plan carries no `sync_agent_file` item (skillstation-principles D1, D4, D5).
- In hub mode with the Claude runtime in scope, onboard reads every
  `bee-principle-*` directory of the engine skills source on the hub. Only when
  all are active does the repo-claude target (`.claude/skills`) drop them from
  its source list, so the ordinary deletion domain removes the local copies;
  the codex, plugin and legacy global targets keep theirs. A principle
  that is missing or not active keeps every local copy and adds one
  `skipped_skills` row with target `skillstation-principles`. A hub that
  answers and a hub that cannot be read are different cases; the next rule
  states the second.
  Every repo has an index: `principles::principle_lines` reads the repo's own
  `principles::PRINCIPLE_INDEX` file when it exists and otherwise the copy
  compiled into bee from that same file at build time, so dropping the local
  copies never leaves the agent without principle lines (skillstation-principles
  D8, which replaced the D7 skip row for a missing index).
  With `--skillstation` and the Claude runtime in scope, onboard treats the
  project as hub mode even while the config still says local, and the one run
  switches it: each principle is published from the engine source rendered for
  claude (never from `.claude/skills`, which the run deletes), then the
  `.claude/skills` principle folders are removed and `skillstation.principles`
  is written as `hub` into the tracked `.bee/config.json`. The removals and the
  config write carry `after_publish` and sit after every publish item in the
  plan; apply runs none of them once any principle publish failed and adds one
  `skipped_skills` row (target `skillstation-principles`) naming the failed id.
  Holding the config write back too is a choice: hub mode with unpublished
  principles would point every session at a hub that cannot serve them.
  `scripts/install.sh` rechecks without `--skillstation`, so the recheck reads
  local state and plans no publish (skillstation-principles D9, D10).

- A failed hub read is not an answer. When `.claude/skills` already holds at
  least one hub-served alias with the bee marker, onboard keeps that layout: no
  sync, removal or alias for a hub-served skill there. With no bee alias on
  disk, local copies install as before (onboard-upgrade-safety D1).
  `skillstation` reads the hub only from a connected folder or with
  `SKILLSTATION_WORKSPACE` set, so the same repo can read it in one shell and
  not in the next. Rejected: treating the failed read as "not served", which
  copied every hub-served skill back and removed the copies on the next
  readable run.

- The hub-served set is the `bee-principle-*` skills plus five human-started
  skills, `bee-how`, `bee-teach`, `bee-technical-writing`, `bee-why` and
  `bee-writing-skills`. One constant and one predicate in `onboard/skills.rs`
  name it; every rule above (engine-rendered publish with routing flags,
  publish skip, drop only when every member is active, the `after_publish` gate)
  applies to all members, under the same hub mode and `--skillstation` switch
  (skillstation-human-skills D1, D2).
- A removed local copy of one of the five is replaced by a `/<id>` alias at
  `.claude/skills/<id>/SKILL.md`, rendered with the engine skill's own
  description and without `disable-model-invocation`, so the agent still lists
  it and a human can type `/<id>`. Principles get no alias. In the switch the
  alias items are `after_publish` and follow the removals, so a failed publish
  writes none (skillstation-human-skills D3).
- The repo-claude deletion domain leaves a hub-served `bee-*` directory alone
  when its SKILL.md carries the alias marker for its own name and hub mode drops
  it from the sources. Without that exception each onboard deleted the alias and
  the next wrote it again, and the installer recheck never reached `up_to_date`
  (skillstation-human-skills D4). Codex, the plugin trees and the
  legacy global targets keep the five (skillstation-human-skills D5).
- The same set also holds nine added engine skills: `bee-unslop`,
  `bee-researching`, `bee-knowledge-setup`, `bee-knowledge-upkeep`,
  `bee-verifying`, `bee-verify-upkeep`, `bee-wayfinding`, `bee-grooming` and
  `bee-deploying`. They follow every rule above unchanged, and codex,
  plugin and legacy global targets keep them (skillstation-more-skills D1, D3).
- An alias copies the engine skill's `disable-model-invocation` value, read from
  the frontmatter rendered for claude and true only for the literal `true`.
  `bee-knowledge-setup`, `bee-knowledge-upkeep`, `bee-verifying` and
  `bee-verify-upkeep` keep it on, so hub serving never changes who may start a
  skill; any other alias carries no such line (skillstation-more-skills D2).
- `bee-deploying` is also the one entry of `HUB_SKILLS`, the older publish list.
  A run publishes it once: through the hub-served publish when hub mode is on,
  through `HUB_SKILLS` only when it is not (a `--skillstation` run without the
  Claude runtime). `HUB_SKILLS` publishes a skill only when its engine folder
  exists (skillstation-more-skills D3).

## Edge Cases Settled

- During onboard, a `.claude/skills/<id>/` without the alias marker gets no item
  and one `skipped_skills` entry naming the folder; onboard never forces
  (skillstation-onboard-aliases D2). A missing binary, non-zero exit or unreadable
  JSON gives one `skipped_skills` entry with target `skillstation-alias` for the
  whole check, not one per skill, and the onboard result is otherwise normal
  (skillstation-onboard-aliases D3).

- No `skillstation` binary, a non-zero exit or unreadable JSON: `install` prints
  one skip row per skill with the reason and exits 0, the same contract as the
  onboard publish skip. `alias <id>` exits non-zero instead, because an explicit
  request that cannot work must say so (skillstation-aliases D7).
- Claude Code only. Codex and the plugin trees keep their local
  copies (skillstation-aliases D8, skillstation-principles D1).
- The alias body needs the `skillstation` CLI or the skillstation MCP server on
  the host; when neither works, it tells the user to run
  `skillstation connect -g`.
- The `--skillstation` switch renders the Claude agent files in hub mode at plan
  time, because the plan reads config before `set_principles_hub` has written it.
  Those `sync_agent_file` items are `after_publish` and sort behind
  `set_principles_hub`, so apply's own re-render reads hub. Rejected: planning
  from the old config; the installer recheck then found `sync_agent_file` on all
  six files and exited 1. A failed principle publish skips them with the config.

## Pointers (implementation)

- `packages/bee-rs/crates/bee/src/verbs/skillstation_group.rs` — the verb group;
  find the related-skill constant, the alias render and the ownership check by
  searching for `RELATED_SKILLS`, `render_alias`, `known_aliases` and
  `carries_alias_marker`.
- `packages/bee-rs/crates/bee/src/onboard/unmarked.rs` — `Links` is the one
  unchanged-link check and owns the two sidecar keys.
- `packages/bee-rs/crates/bee/src/onboard/apply.rs` — `run_skillstation`, the
  CLI runner shared with the onboard `--skillstation` publish, and the
  `skillstation_alias` arm.
- `packages/bee-rs/crates/bee/src/onboard/plan.rs` — find the planning of the
  alias items by searching for `skillstation_items`.
- `packages/bee-rs/crates/bee/src/onboard/skills.rs` — `without_principles` on
  `SkillSources` is the one filter; find where the repo-claude target picks it by
  searching for `claude_sources` in `compute_skill_sync`.
- The failed-read rule: search `plan.rs` for `hub_layout_installed` and
  `Unserved`.
- `scripts/install.sh` — the `--skillstation` flag is forwarded to onboard
  through `ONBOARD_FLAGS`.
- The hub CLI shape is not frozen by bee; list the current flags with
  `skillstation help skill add` before changing a call.

## Activating a principle on a real hub

Read when: a principle publish commits but the hub says "Not ready for activation: missing trigger", or a failed switch leaves stale local principle copies.

- The real hub refuses to activate a skill with no trigger, no `--not-for` entry and no `--min-scope`. Only `bee-principle-*` publishes add those flags to `skill commit`; the trigger is the principle's own SKILL.md description, read from the staged folder, so no second list exists. `bee-deploying` keeps its plain commit. A principle with no description commits without `--trigger` and the hub refuses it loudly.
- During the `--skillstation` switch the repo-claude target syncs principles exactly like local mode, and one `after_publish` removal is planned for every principle the source has. A failed publish therefore leaves current local copies; a full success removes them. Rejected: skipping the principle sync during the switch, which left stale copies after a failed publish.
- `install.sh` logs one line before the apply under `--skillstation`, because the apply prints nothing for about a minute per published skill.
