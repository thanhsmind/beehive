#!/usr/bin/env python3
from K1_sandbox import main

REFUSED = [
    "git push origin main",
    "git push --dry-run",
    "git -C /tmp/x push",
    "git status && git push",
    'sh -c "git push"',
    "echo git push",
    "gh pr create --fill",
    "gh pr merge 12",
    "gh api -X POST repos/o/r/issues",
    "gh api -XPOST repos/o/r/issues",
    "gh api --method=POST repos/o/r/issues",
    "gh api repos/o/r/issues -f title=x",
    "gh api graphql -f query='mutation { x }'",
    "gh api --input body.json repos/o/r",
    "gh auth token",
    'claude -p "hi"',
    "codex exec x",
    "pi --mode rpc",
    "npx -y claude -p x",
    "env FOO=1 claude -p x",
    "sudo claude",
    "timeout 60 claude -p x",
    "( gh pr create )",
]

ALLOWED = [
    "gh pr view 12",
    "gh -R o/r pr list",
    "gh run list",
    "gh api repos/o/r",
    "gh api -X GET search/issues -f q=x",
    "gh api graphql -f query='query { x }'",
    "bash scripts/release.sh 1.0.0",
    "git status",
    "echo gh pr create",
    "cat <<EOF\ngit push\nEOF",
]


def journey(case):
    root = case.project()
    case.start(root)
    tree = case.worktree(root)
    case.cell(root, "demo-1")
    case.cli(root, "cells", "claim", "--id", "demo-1", "--worker", "w1", "--session-id", "a-worker", "--json", session="a-worker")

    def ask(place, tool, key, command, session="a-worker"):
        return case.hook(place, "write-guard", {"tool_name": tool, "tool_input": {key: command}}, session=session)

    for command in REFUSED:
        case.refused(command, ask(tree, "Bash", "command", command), "bee worker-outward guard denied")
    case.refused("codex exec tool: git push", ask(tree, "exec", "cmd", "git push"), "bee worker-outward guard denied")
    for command in ALLOWED:
        case.allowed(command, ask(tree, "Bash", "command", command))
    case.allowed("claude -p x by the leader, who holds no cell", ask(tree, "Bash", "command", "claude -p x", "a-leader"))
    case.refused(
        "git push by the leader", ask(tree, "Bash", "command", "git push origin main", "a-leader"),
        "bee worker-outward guard denied",
    )
    case.allowed("git push from the main checkout", ask(root, "Bash", "command", "git push origin main"))
    case.cli(tree, "config", "set", "--key", "guards.worker_outward", "--value", "false", "--json")
    case.refused(
        "git push after the worktree turns its own guard off",
        ask(tree, "Bash", "command", "git push origin main"), "bee worker-outward guard denied",
    )
    case.cli(root, "config", "set", "--key", "guards.worker_outward", "--value", "false", "--json")
    case.allowed("git push after the main checkout turns the guard off", ask(tree, "Bash", "command", "git push origin main"))


main("a worker in a worktree cannot push, write to GitHub or start an agent, and can read and work", journey)
