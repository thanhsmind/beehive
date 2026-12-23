# Remove OpenCode — Delivery

## Release note for the next release

**bee no longer supports OpenCode.** bee runs on Claude, Codex, Pi and agy. The OpenCode runtime key, plugin, skill render and agent files are removed. An upgrade removes the bee files in `.opencode/` that it can prove unchanged and keeps each other file. OpenCode sessions in an upgraded project run without bee guards.

## What a project sees on upgrade

The check run and the apply run print a notice when the project has bee files in `.opencode/`. The installers show it before they ask their question. The check run prints:

```text
bee no longer supports OpenCode. This upgrade will remove <n> file(s) from .opencode/. OpenCode sessions in this project run without bee guards. A file that you restore from git goes again on the next upgrade.
```

The apply run prints `This upgrade removed` in place of `This upgrade will remove`.

Two sentences are added when they apply:

- `bee does not read the team.opencode key in the config.` when `.bee/config.json`, `.bee/team.json` or `.bee/config.local.json` has a `team.opencode` or `models.opencode` key.
- `These stay in .opencode/ because they are not from bee: <names>.` when the folder holds entries that are not from bee.

A second upgrade changes nothing.

## What is removed

A file is removed only when both facts hold: bee proves it unchanged, and the `HEAD` commit of the project holds the same bytes. bee follows no link. A skill is one unit: when one of its files fails a check, the whole skill folder stays. The sidecar `.bee-render.json` and the version stamp go last, and only when no bee skill stays.

## The kept reasons, and what to do

Each kept unit is named in `skills.skipped` with target `retired-opencode`. The reason starts with the names.

| Slug | Printed after the names | What to do |
|---|---|---|
| `not-committed` | `not in the last commit - it stays untouched; commit it and upgrade again, or delete it` | Commit the file and upgrade again, or delete it. |
| `edited` | `edited, or bee cannot prove that it is unchanged - it stays untouched; keep it as your own file, or delete it` | Keep it as your own file, or delete it. |
| `linked` | `behind a link - it stays untouched; remove the link yourself` | Remove the link yourself. A unit that a live skill root links to also has this reason. |
| `no-git` | `no git commit to restore it from - it stays untouched; delete it by hand` | Delete it by hand. |

## Your own setup

- A `team.opencode` or `models.opencode` key stays in the config. bee does not edit it, does not seed it and does not fail on it.
- A `herding.agents` entry or a `cli` slot that names the `opencode` program still works. bee does not guard that session.
- A `<!-- bee:only opencode -->` block in a project skill stays valid. It is dropped from every render.

## Limit

A checkout that git gives other line ends does not hold the `HEAD` bytes on disk, so it keeps its files.
