#!/usr/bin/env python3
import json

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
    root = case.project
    case.start("k1-push")
    tree = case.worktree("k1-push")
    case.cell("k1-push-1", "k1-push")
    case.agents.add("k1-w1")
    case.cli(root, "cells", "claim", "--id", "k1-push-1", "--worker", "k1-w1", "--session-id", "k1-worker", "--json", session="k1-worker")

    def ask(place, tool, key, command, session="k1-worker"):
        return case.hook(place, "write-guard", {"tool_name": tool, "tool_input": {key: command}}, session=session)

    for command in REFUSED:
        case.refused(command, ask(tree, "Bash", "command", command), "bee worker-outward guard denied")
    case.refused("codex exec tool: git push", ask(tree, "exec", "cmd", "git push"), "bee worker-outward guard denied")
    for command in ALLOWED:
        case.allowed(command, ask(tree, "Bash", "command", command))
    case.allowed("claude -p x by the leader, who holds no cell", ask(tree, "Bash", "command", "claude -p x", "k1-leader"))
    case.refused(
        "git push by the leader", ask(tree, "Bash", "command", "git push origin main", "k1-leader"),
        "bee worker-outward guard denied",
    )

    def unnamed(command):
        payload = json.dumps({"tool_name": "Bash", "tool_input": {"command": command}, "cwd": str(tree)})
        return case.run([case.bee, "hook", "write-guard"], root, stdin=payload, session=None)

    for command in ("git push origin main", "claude -p x"):
        case.refused(f"{command} by a session with no name", unnamed(command), "bee worker-outward guard denied")
    case.allowed("gh pr view 1 by a session with no name", unnamed("gh pr view 1"))
    case.allowed("git push from the main checkout", ask(root, "Bash", "command", "git push origin main"))
    own = tree / ".bee/config.json"
    kept = own.read_bytes()
    case.set("guards.worker_outward", "false", tree)
    case.refused(
        "git push after the worktree turns its own guard off",
        ask(tree, "Bash", "command", "git push origin main"), "bee worker-outward guard denied",
    )
    own.write_bytes(kept)
    case.set("guards.worker_outward", "false")
    case.allowed("git push after the main checkout turns the guard off", ask(tree, "Bash", "command", "git push origin main"))
    case.end("k1-push")
    case.prune(tree)


main("a worker in a worktree cannot push, write to GitHub or start an agent, and can read and work", journey)
