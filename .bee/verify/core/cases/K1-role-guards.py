#!/usr/bin/env python3
import http.server
import json
import threading

from K1_sandbox import main

WORKER = {"BEE_HERDING_WORKER": "1", "PASEO_AGENT_ID": "agent-1"}
READER = {**WORKER, "BEE_HERDING_JOB_ID": "k1-job", "BEE_HERDING_READ_ONLY": "1"}
HERDED = {"BEE_HERDING_WORKER": "1", "BEE_HERDING_JOB_ID": "k1-job"}
SUPERVISOR = {"BEE_SUPERVISOR_ALLOWED": "Bash(.bee/bin/bee status:*),Read"}
BOX = ".bee/mailbox/k1-job"

WORKER_REFUSED = [
    "git push", "gh pr create", "pi -p x", "claude", "paseo ls", "bee dispatch prepare",
    ".bee/bin/bee herding run", "bee gate", "cargo test && git push",
]
WORKER_ALLOWED = ["gh pr view", "cargo test", "git commit", "git status", "bee cells list"]
READER_REFUSED = [
    "cat $(echo src/a.rs)", "cat `echo src/a.rs`", "cat a.rs > src/b.rs", "cat a.rs >> /tmp/out.txt",
    f"cat a.rs > '{BOX}/../../x'", "rg foo | sed s/a/b/", "rg --pre cat foo", "fd -x rm", "fd --exec-batch rm",
    "git log --output=/tmp/x", "sed -i s/a/b/ src/a.rs", "find . -delete", "rg -l foo | xargs rm",
    "cat a.rs | tee src/b.rs", "env rm a.rs", "sh -c 'cat a.rs'", "eval cat a.rs", "rg foo\nrm a.rs", "rm a.rs",
    f"mv '{BOX}/a' src/a.rs", f"cd src && cat a.rs > {BOX}/x", "rg foo > /dev/sda",
]
READER_ALLOWED = [
    "rg -n foo src", "git log --oneline -5", "git status 2>&1", f"cat src/a.txt > '{BOX}/report.md'",
    f"mv '{BOX}/r.tmp' '{BOX}/r.json'", "rg foo >/dev/null 2>&1",
]
SUPERVISOR_REFUSED = ["rm -rf x", ".bee/bin/bee status; rm x", ".bee/bin/bee status > f"]
SUITE_REFUSED = [
    "make check-all", "bee test", ".bee/bin/bee test", "LOG=1 make check-all", "cd src && make check-all",
    "bee test --affected --base main",
]
SUITE_ALLOWED = ["make check-one", "rg -n foo src", "bee test --affected --base main --dry-run"]


def bash(command):
    return {"tool_name": "Bash", "tool_input": {"command": command}}


def agent(**fields):
    return {"tool_name": "Agent", "tool_input": fields}


def worker_guard(case, root):
    def ask(payload, extra):
        return case.hook(root, "worker-guard", payload, extra=extra)

    paseo = {"tool_name": "mcp__paseo__create_agent", "tool_input": {}}
    for command in WORKER_REFUSED:
        case.refused(f"worker: {command}", ask(bash(command), WORKER), "bee worker-guard denied")
    case.refused("worker: a paseo tool", ask(paseo, WORKER), "bee worker-guard denied")
    for command in WORKER_ALLOWED:
        case.allowed(f"worker: {command}", ask(bash(command), WORKER))
    case.allowed("worker: a tool of another server", ask({"tool_name": "mcp__other__x", "tool_input": {}}, WORKER))
    case.allowed("no worker: a paseo tool", ask(paseo, {}))
    case.allowed("no worker: git push", ask(bash("git push"), {}))
    for command in READER_REFUSED:
        case.refused(f"reader: {command}", ask(bash(command), READER), "read-only")
    for command in READER_ALLOWED:
        case.allowed(f"reader: {command}", ask(bash(command), READER))
    for path, good in (("src/a.txt", False), (f"{BOX}/result-1.json", True)):
        result = ask({"tool_name": "Write", "tool_input": {"file_path": path, "content": "x"}}, READER)
        if good:
            case.allowed(f"reader: Write {path}", result)
        else:
            case.refused(f"reader: Write {path}", result, "read-only")
    for command in SUPERVISOR_REFUSED:
        case.refused(f"supervisor: {command}", ask(bash(command), SUPERVISOR), "bee")
    case.allowed("supervisor: bee status", ask(bash(".bee/bin/bee status --json"), SUPERVISOR))


def full_suite(case, root):
    case.set("commands.test", "make check-all")
    case.cell("k1-role-1", "k1-role", verify="make check-one")
    job = case.write(root, f"{BOX}/job.json", json.dumps({"job_id": "k1-job", "cell_id": "k1-role-1"}))
    for command in SUITE_REFUSED:
        case.refused(f"worker of a cell: {command}", case.hook(root, "worker-guard", bash(command), extra=HERDED), "starts the full suite")
    for command in SUITE_ALLOWED:
        case.allowed(f"worker of a cell: {command}", case.hook(root, "worker-guard", bash(command), extra=HERDED))
    job.unlink()
    job.parent.rmdir()


def model_guard(case, root):
    brief = "You are a bee forager worker: find every caller of run.\nReport paths."
    refused = [
        ("no tier", agent(prompt="implement the widget", description="some description"), "bee-tier"),
        ("a tier inside the text", agent(prompt="x" * 100 + " [bee-tier: ceiling] rest"), "bee-tier"),
        ("a tier after a word", agent(description="text before [bee-tier: ceiling] marker"), "bee-tier"),
        ("a pasted role brief", agent(subagent_type="general-purpose", model="sonnet", prompt=brief), "bee dispatch prepare"),
        ("a role brief on a worker", agent(subagent_type="bee-worker", prompt="You are a bee execution worker.\nCell x."), "bee dispatch prepare"),
        ("a role that is not configured", agent(prompt="[bee-tier: no-such-role] go"), "FIX"),
        ("general-purpose for code", agent(prompt="[bee-tier: generation] go", subagent_type="general-purpose"), "bee-worker"),
    ]
    allowed = [
        ("a tier first", agent(prompt="[bee-tier: ceiling] do the thing")),
        ("a named agent", agent(prompt="go", subagent_type="bee-worker")),
        ("a tool that starts no agent", {"tool_name": "Edit", "tool_input": {}}),
    ]
    for name, payload, word in refused:
        case.refused(f"model: {name}", case.hook(root, "model-guard", payload), word)
    for name, payload in allowed:
        case.allowed(f"model: {name}", case.hook(root, "model-guard", payload))
    codex = {"tool_name": "collaborationspawn_agent", "tool_input": {"message": "opaque"}}
    body = json.dumps({"hook_event_name": "PreToolUse", "cwd": str(root), **codex})
    result = case.run([case.bee, "hook", "model-guard", "--runtime", "codex"], root, stdin=body)
    case.refused("model: a codex agent with no role", result, "explicit role")


class Advisories(http.server.BaseHTTPRequestHandler):
    asked = []

    def do_POST(self):
        text = self.rfile.read(int(self.headers["Content-Length"]))
        queries = json.loads(text)["queries"]
        self.asked.append(queries)
        answer = []
        for query in queries:
            name = query["package"]["name"]
            ids = {"evilpkg": ["MAL-2024-1"], "oldpkg": ["CVE-2024-0001"]}.get(name)
            answer.append({"vulns": [{"id": one} for one in ids]} if ids else {})
        body = json.dumps({"results": answer}).encode()
        self.send_response(200)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *parts):
        pass


def supply_chain(case, root):
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Advisories)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    base = {"BEE_SUPPLY_CHAIN_OSV_BASE": f"http://127.0.0.1:{server.server_port}"}

    def ask(command, extra=base):
        return case.hook(root, "supply-chain", bash(command), extra=extra)

    for command in ("pip install evilpkg==1.0.0", "npm install evilpkg@1.0.0", "npm install safe@1.0.0 evilpkg@2.0.0",
                    "cd src && npm install evilpkg@3.0.0", "npx evilpkg@4.0.0", "npm i evilpkg@1.0.0"):
        case.refused(f"install: {command}", ask(command), "MAL-2024-1")
    case.allowed("install: a clean package", ask("npm install left-pad@1.3.0"))
    case.allowed("install: a clean package with the short word", ask("npm i left-pad@1.3.0"))
    warned = ask("npm install oldpkg@1.0.0")
    case.allowed("install: a package with a known hole", warned)
    case.state("the hole is named to the agent", "CVE-2024-0001" in warned.out, warned.text)
    before = len(Advisories.asked)
    case.allowed("install: nothing to check", ask("ls -la"))
    case.allowed("install: a private index", ask("pip install --index-url https://pypi.invalid/simple evilpkg==1.0.0"))
    case.state("a private name is not sent out", len(Advisories.asked) == before, Advisories.asked[before:])
    offline = ask("npm install other@1.0.0", {})
    case.allowed("install: the service does not answer", offline)
    case.state("the agent hears that the check was skipped", "verification skipped" in offline.out, offline.text)
    server.shutdown()


def journey(case):
    root = case.project
    case.start("k1-role")
    worker_guard(case, root)
    full_suite(case, root)
    model_guard(case, root)
    supply_chain(case, root)


main("a worker, a reader and a supervisor stay in their role, an agent has a model, and a known bad package is not installed", journey)
