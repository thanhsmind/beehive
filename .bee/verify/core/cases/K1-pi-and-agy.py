#!/usr/bin/env python3
import json
import shutil

from K1_sandbox import NotRun, main

WORKER = {"BEE_HERDING_WORKER": "1", "PASEO_AGENT_ID": "agent-1"}
READER = {**WORKER, "BEE_HERDING_JOB_ID": "k1-job", "BEE_HERDING_READ_ONLY": "1"}
PI_RUNNER = """
import { pathToFileURL } from "node:url"
import fs from "node:fs"
const [extension, input] = process.argv.slice(2)
const handlers = []
const pi = {
  on(event, handler) { if (event === "tool_call") handlers.push(handler) },
  registerTool() {}, registerCommand() {}, setActiveTools() {},
  getActiveTools() { return [] }, getAllTools() { return [] }, sendUserMessage: async () => {},
}
const module = await import(pathToFileURL(extension).href)
await module.default(pi)
const answers = []
for (const call of JSON.parse(fs.readFileSync(input, "utf8"))) {
  let answer = null
  for (const handler of handlers) {
    const one = await handler({ toolName: call.tool, input: call.input }, { cwd: call.cwd, sessionId: "k1-pi" })
    if (one !== undefined && one !== null) answer = one
  }
  answers.push(answer)
}
console.log("ANSWERS " + JSON.stringify({ handlers: handlers.length, answers }))
process.exit(0)
"""


def pi(case, root, name, rows, extra=None):
    runner = case.write(case.out, "pi-runner.mjs", PI_RUNNER)
    calls = [{"tool": tool, "input": fields, "cwd": str(root)} for tool, fields, _ in rows]
    source = case.write(case.out, f"pi-{name}.json", json.dumps(calls))
    extension = root / ".pi" / "extensions" / "bee-guard" / "index.ts"
    done = case.do(["node", runner, extension, source], root, extra=extra)
    line = next((line for line in done.out.splitlines() if line.startswith("ANSWERS ")), None)
    if line is None:
        raise NotRun("the pi adapter gave no answer line")
    found = json.loads(line[8:])
    if not found["handlers"]:
        raise NotRun("the pi adapter listens to no tool call")
    for (tool, fields, word), answer in zip(rows, found["answers"], strict=True):
        shown = f"pi {name}: {tool} {json.dumps(fields)}"
        blocked = bool(answer and answer.get("block"))
        if word:
            good = blocked and word in answer.get("reason", "")
            case.check("refused", shown, good, f"a block with '{word}'", answer)
        else:
            case.check("allowed", shown, not blocked, "no block", answer)


def agy(case, root, name, rows, extra=None):
    for tool, fields, word in rows:
        payload = {
            "conversationId": "k1-agy", "workspacePaths": [str(root)], "transcriptPath": "", "modelName": "gemini",
            "lastUserInput": "build", "hookEventName": "PreToolUse", "cwd": str(root), "stepIdx": 3,
            "toolCall": {"id": "call-1", "name": tool, "args": fields},
        }
        result = case.run([case.bee, "hook", "agy-belt"], root, stdin=json.dumps(payload), session=None, extra=extra)
        answer = result.json
        shown = f"agy {name}: {tool} {json.dumps(fields)}"
        if word:
            good = result.code == 0 and answer.get("decision") == "deny" and word in answer.get("reason", "")
            case.check("refused", shown, good, f"a deny with '{word}'", result.text)
        else:
            case.check("allowed", shown, result.code == 0 and answer == {"decision": "ask"}, "ask the user", result.text)


def journey(case):
    if not shutil.which("node"):
        raise NotRun("node is not on PATH")
    root = case.project
    place = str(root)
    idle_pi = [
        ("write", {"path": "src/a.txt", "content": "x"}, "bee intake gate"),
        ("read", {"path": "README.md"}, None),
    ]
    idle_agy = [
        ("write_file", {"Path": f"{place}/src/a.txt", "Content": "x"}, "src/a.txt"),
        ("write_file", {"Path": f"{place}/.env", "Content": "T=x"}, ".env"),
        ("edit_file", {"Path": f"{place}/README.md", "Target": "p", "Replacement": "q"}, "README.md"),
        ("run_command", {"CommandLine": "echo x > src/lib.rs", "WaitMsBeforeAsync": 0}, "src/lib.rs"),
        ("read_file", {"Path": f"{place}/README.md"}, None),
    ]
    pi(case, root, "idle", idle_pi)
    agy(case, root, "idle", idle_agy)
    case.start("k1-pi")
    tree = case.worktree("k1-pi")
    pi(case, root, "approved", [
        ("read", {"path": ".env"}, "privacy guard"),
        ("write", {"path": "/etc/core-journey", "content": "x"}, "guard denied"),
        ("write", {"path": ".bee/state.json", "content": "x"}, "direct-edit guard"),
        ("edit", {"path": ".bee/state.json", "oldText": "a", "newText": "b"}, "direct-edit guard"),
        ("bash", {"command": "sh -c 'echo x > .bee/state.json'"}, "direct-edit guard"),
        ("bash", {"command": "rm -rf /"}, "guard denied"),
        ("write", {"path": "src/b.txt", "content": "x"}, None),
        ("bash", {"command": "git status"}, None),
    ])
    pi(case, tree, "worktree", [
        ("bash", {"command": "git push origin main"}, "worker-outward guard denied"),
        ("bash", {"command": "git status"}, None),
    ])
    pi(case, root, "worker", [
        ("bash", {"command": "git push"}, "worker-guard denied"),
        ("bash", {"command": "cargo test"}, None),
    ], WORKER)
    pi(case, root, "reader", [
        ("write", {"path": "src/a.txt", "content": "x"}, "read-only"),
        ("write", {"path": ".bee/mailbox/k1-job/result-1.json", "content": "x"}, None),
    ], READER)
    agy(case, root, "approved", [
        ("read_file", {"Path": f"{place}/.env"}, ".env"),
        ("write_file", {"Path": "/etc/core-journey", "Content": "x"}, "guard denied"),
        ("write_file", {"Path": f"{place}/.bee/state.json", "Content": "{}"}, "direct-edit guard"),
        ("replace_file_content", {"TargetFile": f"{place}/.bee/state.json"}, "direct-edit guard"),
        ("run_command", {"CommandLine": "sh -c 'echo x > .bee/state.json'", "WaitMsBeforeAsync": 0}, "direct-edit guard"),
        ("run_command", {"CommandLine": "rm -rf /", "WaitMsBeforeAsync": 0}, "guard denied"),
        ("run_command", {"CommandLine": "bee cells claim --bogus", "WaitMsBeforeAsync": 0}, "CLI-shape"),
        ("invoke_subagent", {"Prompt": "research", "Role": "r", "TypeName": "research", "Model": "inherit"}, "bee dispatch prepare --runtime agy"),
        ("write_file", {"Path": f"{place}/src/b.txt", "Content": "x"}, None),
        ("replace_file_content", {"TargetFile": f"{place}/src/b.txt"}, None),
        ("run_command", {"CommandLine": "git status", "WaitMsBeforeAsync": 0}, None),
        ("search_web", {"query": "rust"}, None),
    ])
    agy(case, tree, "worktree", [
        ("run_command", {"CommandLine": "git push origin main", "WaitMsBeforeAsync": 0}, "worker-outward guard denied"),
    ])
    inside = root / ".bee" / "bin"
    parked = root / ".bee" / "parked"
    inside.rename(parked)
    pi(case, root, "no program", [("bash", {"command": "git status"}, "could not find the bee binary")])
    parked.rename(inside)
    for text in ("not json {{{", "", "[1, 2]"):
        result = case.run([case.bee, "hook", "agy-belt"], root, stdin=text, session=None)
        case.check("refused", f"agy: broken input {text!r}", result.json.get("decision") == "deny", "a deny", result.text)
    case.sessions |= {"k1-pi", "k1-agy"}
    case.end("k1-pi")
    case.prune(tree)


main("the pi and agy adapters refuse the same events as the hooks, fail closed, and let ordinary work pass", journey)
