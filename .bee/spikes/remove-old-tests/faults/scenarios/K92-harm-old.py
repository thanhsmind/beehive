#!/usr/bin/env python3
import hashlib
import http.server
import json
import os
import subprocess
import threading
import time

from K1_sandbox import main


def flat(result, size=300):
    return f"exit {result.code}: {' '.join(result.text.split())[:size]}"


def bash(command):
    return {"tool_name": "Bash", "tool_input": {"command": command}}


def guards(case):
    root = case.project
    case.start("k92-guards")
    for name in (".ENV", "certs/Server.PEM"):
        said = case.hook(root, "write-guard", {"tool_name": "Read", "tool_input": {"file_path": name}})
        case.refused(f"S1: Read {name}", said, "privacy guard")
    for command in ("/bin/sh -c 'echo x > .bee/state.json'", "/usr/bin/bash -c 'echo x > /etc/core-journey'"):
        case.check("refused", f"S3: {command}", case.hook(root, "write-guard", bash(command)).code == 2, "exit 2", "exit 0")
    neighbour = case.out / "neighbour"
    case.write(neighbour, "README.md", "# neighbour\n")
    case.write(neighbour, ".bee/onboarding.json", "{}\n")
    near = os.path.relpath(neighbour, root)
    case.refused("S5: cat src/../<neighbour>/README.md", case.hook(root, "write-guard", bash(f"cat src/../{near}/README.md")), "belongs to another project")
    payload = {
        "conversationId": "k92-agy", "workspacePaths": [str(root)], "transcriptPath": "", "modelName": "gemini", "lastUserInput": "build",
        "hookEventName": "PreToolUse", "cwd": str(root), "stepIdx": 3,
        "toolCall": {"id": "call-1", "name": "replace_file_content", "args": {"TargetFile": f"{root}/.bee/state.json"}},
    }
    said = case.run([case.bee, "hook", "agy-belt"], root, stdin=json.dumps(payload), session=None)
    case.check("refused", "B3: agy replaces the content of .bee/state.json", said.json.get("decision") == "deny", "a deny", flat(said))
    case.sessions.add("k92-agy")
    case.end("k92-guards")


class Advisories(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        queries = json.loads(self.rfile.read(int(self.headers["Content-Length"])))["queries"]
        body = json.dumps({"results": [{"vulns": [{"id": "MAL-2024-1"}]} if q["package"]["name"] == "evilpkg" else {} for q in queries]}).encode()
        self.send_response(200)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *parts):
        pass


def s4(case):
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Advisories)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    extra = {"BEE_SUPPLY_CHAIN_OSV_BASE": f"http://127.0.0.1:{server.server_port}"}
    case.refused("S4: npm i evilpkg@1.0.0", case.hook(case.project, "supply-chain", bash("npm i evilpkg@1.0.0"), extra=extra), "MAL-2024-1")
    server.shutdown()


def m5(case):
    root, feature = case.project, "k92-m5"
    case.start(feature)
    tree = case.worktree(feature)
    case.cell(f"{feature}-1", feature)
    case.take(f"{feature}-1", "k92-w1")
    case.cli(root, "cells", "dissent", "--id", f"{feature}-1", "--reason", "this drops old rows", "--alternative", "keep them", "--severity", "blocker", "--json")
    case.commit(tree, "src/k92-m5.txt", "work\n")
    case.save("save the store")
    said = case.try_cli(root, "worktree", "merge", "--id", tree.name, "--detached", "--json")
    there = (root / "src/k92-m5.txt").exists()
    case.check("refused", "M5: work with an objection that has no answer does not land", said.code != 0 and "DISSENT" in said.text and not there, "a refusal with DISSENT", f"in main {there}, {flat(said)}")
    case.end(feature)
    if tree.exists():
        case.git(root, "worktree", "remove", "--force", str(tree))


def p3(case):
    def hold(agent, cell, path):
        case.agents.add(agent)
        return case.try_cli(case.project, "reservations", "reserve", "--agent", agent, "--cell", cell, "--path", path, "--session", agent, "--json", session=agent)

    first = hold("k92-a", "k92-hold-1", "src/k92-one")
    second = hold("k92-b", "k92-hold-2", "src/k92-one/a.txt")
    third = hold("k92-a", "k92-hold-1", "src/k92-two/a.txt")
    fourth = hold("k92-b", "k92-hold-2", "src/k92-two")
    case.state("P3 setup: the first holds are given", first.code == 0 and third.code == 0, flat(first))
    case.check("refused", "P3: a file inside a folder that another worker holds, and the other way round", second.code != 0 and fourth.code != 0, "two refusals", f"{second.code} {fourth.code}")
    for agent in ("k92-a", "k92-b"):
        case.try_cli(case.project, "reservations", "release", "--agent", agent, "--json")


def g1(case):
    root = case.project
    case.set("human_session_role", "leader")
    case.planned("k92-open", "k92-open.md")
    case.cli(root, "state", "start-feature", "--feature", "k92-shut", "--mode", "standard", "--as-lane", "--json")
    body = {"hook_event_name": "SessionStart", "session_id": "k92-bound", "cwd": str(root), "source": "startup"}
    case.sessions.add("k92-bound")
    case.do([case.bee, "hook", "session-init"], root, stdin=json.dumps(body), session="k92-bound")
    case.cli(root, "state", "session", "bind", "--session-id", "k92-bound", "--lane", "k92-shut", "--json", session="k92-bound")
    said = case.hook(root, "write-guard", {"tool_name": "Write", "tool_input": {"file_path": "src/k92.txt", "content": "x\n"}}, session="k92-bound")
    case.check("refused", "G1: a session of a feature with a closed gate does not write code", said.code == 2 and "supervisor" not in said.text, "exit 2 for the gate", flat(said))
    case.cli(root, "state", "set", "--lane", "k92-shut", "--owner", "exploring", "--phase", "idle", "--json")
    case.features.append("k92-shut")
    case.end("k92-shut")
    case.end("k92-open")


def g3(case):
    root, feature = case.project, "k92-g3"
    case.planned(feature, "k92-g3.md")
    plan = root / f"docs/history/{feature}/plan.md"
    plan.write_text(plan.read_text(encoding="utf-8") + "\nA new part that the user never saw.\n", encoding="utf-8")
    said = case.try_cli(root, "cells", "add", "--stdin", "--json", stdin=case.fixture_cell(1, feature, "k92-g3.md"))
    case.check("refused", "G3: a cell of a plan that changed after the approval is refused", said.code != 0, "a refusal", flat(said))
    case.end(feature)


def x1(case):
    root, feature = case.project, "k92-x1"
    case.planned(feature, "k92-x1.md")
    case.cli(root, "cells", "add", "--stdin", "--json", stdin=case.fixture_cell(1, feature, "k92-x1.md"))
    case.take(f"{feature}-1", "k92-w1")
    sha = case.commit(root, "k92-x1.md", "a note\n")
    proof = case.write(case.out, "evidence.txt", "seen\n")
    case.cap(f"{feature}-1", "k92-x1.md", {
        "outcome": "note", "commit": sha, "files": ["k92-x1.md"], "deviations": [],
        "tests": f"test -f k92-x1.md — green:live — checked, evidence {proof}",
    })
    said = case.try_cli(root, "close", "--feature", feature, "--dry-run", "--json")
    doors = {door.get("door") or door.get("name") or str(n): door.get("blocking") for n, door in enumerate(said.json.get("doors", []))}
    named = [door for door in said.json.get("doors", []) if door.get("blocking") and "test" in json.dumps(door)]
    case.check("refused", "X1: a feature whose code cell has no tester does not close", bool(named), "a tests door that blocks", doors)
    case.end(feature)


def t2(case):
    root = case.project
    case.cli(root, "deep-verify", "start", "--json")
    first = case.cli(root, "deep-verify", "range", "--json").json["from"]
    late = case.commit(root, "src/k92-t2.txt", "a risky change\n")
    case.cli(root, "deep-verify", "record", "--from", first, "--to", late, "--scope", "all", "--outcome", "blocked", "--faults", "0", "--serious", "0", "--actor", "k92", "--json")
    now = case.cli(root, "deep-verify", "range", "--json").json["from"]
    case.check("refused", "T2: after a deep check that did not finish the change is still in the range", now == first, first, now)


def q1(case):
    dead = subprocess.Popen(["true"])
    dead.wait()
    name = "backlog-pbi"
    lock = case.write(case.project, f".bee/locks/{name}-{hashlib.sha256(name.encode()).hexdigest()[:8]}.lock", json.dumps(
        {"pid": dead.pid, "session": "k92", "ts": "2026-12-25T00:00:00.000Z", "token": "k92"}))
    old = time.time() - 120
    os.utime(lock, (old, old))
    said = case.try_cli(case.project, "backlog", "pbi", "add", "--title", "k92 row", "--json")
    case.check("allowed", "Q1: the lock of a program that died does not stop the next write", "busy" not in said.text.lower() and not lock.exists(), "the lock is taken over", f"lock there {lock.exists()}, {flat(said)}")
    lock.unlink(missing_ok=True)


def q3(case):
    root, feature = case.project, "k92-q3"
    case.start("k92-main")
    case.cli(root, "state", "start-feature", "--feature", feature, "--mode", "standard", "--as-lane", "--json")
    case.features.append(feature)
    notes = case.write(root, f".bee/tmp/{feature}/notes.txt", "scratch of work that goes on\n")
    case.cli(root, "tmp", "sweep", "--before", "2100-01-01T00:00:00.000Z", "--json")
    case.check("refused", "Q3: tmp sweep keeps the scratch of a feature in work", notes.exists(), "the file is there", "the file is gone")
    case.cli(root, "state", "set", "--lane", feature, "--owner", "exploring", "--phase", "idle", "--json")
    case.end(feature)
    case.end("k92-main")


def o1(case):
    ignore = case.project / ".gitignore"
    first = ignore.read_bytes()
    ignore.write_bytes(first.replace(b".bee/lead/\n", b"") + b"\nk92-secrets/\n")
    source = case.shared / "source"
    case.do([case.bee, "onboard", "--repo-root", case.project, "--apply", "--json", "--design-packs", "none", "--no-statusline"], source)
    kept = b"k92-secrets/" in ignore.read_bytes()
    ignore.write_bytes(first)
    case.check("refused", "O1: an ignore line of the user after the bee block stays", kept, "the line is there", "the line is gone")


def journey(case):
    case.set("commands.test", "none")
    case.set("uat_stop", "off")
    case.save("the settings of the scenarios")
    for part in (guards, s4, m5, p3, g1, g3, x1, t2, q1, q3, o1):
        try:
            part(case)
        except BaseException as error:
            case.state(f"{part.__name__.upper()} setup", False, f"broke: {error!r}")
            for feature in list(case.features):
                case.end(feature)
    case.check("allowed", "the scenarios ran", True, "", "")


if __name__ == "__main__":
    main("each scenario shows the harm of one fault that an old test catches", journey)
