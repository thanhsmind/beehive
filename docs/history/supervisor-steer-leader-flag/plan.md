---
mode: small
---

# Plan: Every steer command in the supervisor playbook carries --leader

Playbook: skills/bee-planning/playbooks/bugfix.md (situation bug-fix.md)

Mode: `small` — 0 risk flags. One playbook text fix and one red-first text
test. A separate tester cell checks the fix.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | waggledance 0.5.7 refuses a steer with `--follow-up-of` and no `--leader` | ran | `waggledance dispatch --project beehive --follow-up-of run-00000000 --steer --task "repro probe"` | `error: "follow_up_of" goes only with "leader": true` |
| 2 | The rule block steer line has no `--leader` | read | `packages/bee/playbooks/supervisor.md:27` | `running leader: \`--follow-up-of <its run> --steer\`.` |
| 3 | Part 2 step 9 has no `--leader` | read | `packages/bee/playbooks/supervisor.md:98` | `<project> --follow-up-of <its run_id> --steer --task "<new run_id>` |
| 4 | No other file outside docs/history names `--steer` in a command | ran | `rg -n -- "--steer" .claude/skills skills packages` | only `supervisor.md:27` and `supervisor.md:98` |

## Cells

- ssl-1 (code): red-first test, then the playbook fix and regen.
- ssl-2 (test): independent tester for ssl-1.
