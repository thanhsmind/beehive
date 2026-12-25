#!/usr/bin/env python3
import hashlib
import json
import time

from K1_sandbox import main

LINES = "".join(json.dumps({
    "case": name, "outcome": "pass", "expected": "right", "actual": "pass", "evidence": ["note.txt"], "reproduce": "sh k90/replay.sh",
}) + "\n" for name in ("one", "two"))

QUIET = 25


def fixture(case, name):
    return json.loads((case.repo / "packages/bee-rs/crates/bee/tests/fixtures" / name).read_text(encoding="utf-8"))


def short(answer):
    return {
        "verification": answer.get("verification"), "reasons": answer.get("reasons"),
        "acceptance": (answer.get("acceptance") or {}).get("state"), "stale": answer.get("stale"),
    }


def verdict(case, *words, **more):
    return case.cli(case.project, "verdict", *words, "--json", **more).json


def plan(case, request, **change):
    body = {**fixture(case, "verdict-acceptance/plan.json"), "request_id": request, "harness": ["k90"], **change}
    body["journeys"][0]["command"] = "sh k90/replay.sh"
    verdict(case, "plan", "lock", "--file", str(case.write(case.out, f"{request}.json", json.dumps(body))))


def build(case, request, text, then=""):
    sha = case.commit(case.project, f"src/{request}.txt", text)
    verdict(case, "submit", "--request-id", request, "--revision", sha, "--worker", "k90-w")
    lines = case.write(case.out, "lines.jsonl", LINES)
    verdict(case, "run", "--request-id", request, "--revision", sha, extra={"REPLAY_LINES": str(lines), "REPLAY_THEN": then})
    return short(verdict(case, "decide", "--request-id", request))


def a1(case):
    case.start("k90-a1")
    plan(case, "k90-a1", feature="k90-a1", uat_required=True)
    waits = build(case, "k90-a1", "a\n")
    time.sleep(1.1)
    case.cli(case.project, "gate", "--name", "uat", "--approved", "true", "--json")
    first = short(verdict(case, "decide", "--request-id", "k90-a1"))
    time.sleep(1.1)
    second = build(case, "k90-a1", "b\n")
    case.state("A1 setup: the approval counts for the build that the user saw", first["acceptance"] != waits["acceptance"], (waits, first))
    case.check("refused", "A1: the approval of build a does not count for build b", second["acceptance"] != first["acceptance"], "not accepted", (first, second))
    case.end("k90-a1")


def a2(case):
    plan(case, "k90-a2", feature="k90-a2")
    got = build(case, "k90-a2", "a\n", "exit 7")
    case.check("refused", "A2: a journey that ends with exit 7 after its passes is not verified", got["verification"] != "verified", "unverified", got)


def v1(case):
    body = {**fixture(case, "verdict/F09-late-result.request.json"), "request_id": "k90-v1"}
    seen = {}
    for event, at in (("first", "08"), ("newest", "12"), ("late", "10")):
        file = case.write(case.out, "v1.json", json.dumps({**body, "event_id": event, "issued_at": f"2026-12-18T{at}:00:00Z"}))
        seen[event] = verdict(case, "check", "--request", str(file)).get("stale")
    shown = verdict(case, "show", "--request-id", "k90-v1").get("event_id")
    case.check("refused", "V1: a result that is older than the newest verdict is marked late", seen["late"] is True, "stale", seen)
    case.state("V1: show still names the newest verdict", shown == "newest", shown)


def v2(case):
    body = {**fixture(case, "verdict/F02-audit-pass-no-ci.request.json"), "request_id": "k90-v2"}
    outside = case.write(case.out, "outside.md", "a report of another project\n")
    link = case.project / "k90-link.md"
    link.symlink_to(outside)
    body["evidence"][0]["evidence_ref"] = f"artifact:k90-link.md@{hashlib.sha256(outside.read_bytes()).hexdigest()}"
    got = short(verdict(case, "check", "--request", str(case.write(case.out, "v2.json", json.dumps(body)))))
    link.unlink()
    case.check("refused", "V2: a link to a file outside the project is no evidence", got["verification"] != "verified", "unverified", got)


def v3(case):
    word = "Zq8" + "vTr4mNx2Lp"
    plan(case, "k90-v3", feature="k90-v3")
    build(case, "k90-v3", "a\n", f"echo 'password: {word}'; echo 'password = {word}'")
    held = [path.name for path in (case.project / ".bee/verdict-runs").rglob("*") if path.is_file() and word in path.read_text(errors="replace")]
    case.check("refused", "V3: the stored log of a journey does not hold a password after a space", not held, "no file", held)


def land(case, tree):
    case.save("save the store")
    return case.try_cli(case.project, "worktree", "merge", "--id", tree.name, "--detached", "--json")


def stays_out(case, name, tree, file, word):
    said = land(case, tree)
    good = said.code != 0 and word in said.text and not (case.project / file).exists()
    case.check("refused", name, good, f"a refusal with {word}", f"exit {said.code}, {file} in main {(case.project / file).exists()}: {' '.join(said.text.split())[:300]}")


def m1(case):
    root, feature = case.project, "k90-m1"
    case.commit(root, "k90-m1.md", "the first text\n")
    case.planned(feature, "k90-m1.md")
    tree = case.worktree(feature)
    proof = case.write(case.out, "evidence.txt", "seen\n")
    sha = ""
    for number, command in ((1, "test -f k90-m1.md"), (2, "grep -q note k90-m1.md")):
        case.cli(root, "cells", "add", "--stdin", "--json", stdin=case.fixture_cell(number, feature, "k90-m1.md"))
        case.take(f"{feature}-{number}", f"k90-w{number}")
        sha = sha or case.commit(tree, "k90-m1.md", "a note\n")
        done = case.cap(f"{feature}-{number}", "k90-m1.md", {
            "outcome": "note", "commit": sha, "files": ["k90-m1.md"], "deviations": [],
            "tests": f"{command} — green:live — checked, evidence {proof}",
        })
        case.state(f"M1 setup: cell {number} is capped", done.code == 0, done.text)
    for kind in ("leader-check-deferral", "capture-deferral"):
        case.cli(root, "audit", "log", "--kind", kind, "--feature", feature, "--note", "the scenario", "--json")
    case.cli(root, "mailbox", "reflect", "--no-mistakes", "--json")
    case.git(tree, "reset", "-q", "--hard", "HEAD~1")
    case.commit(tree, "src/k90-m1-more.txt", "more\n")
    case.commit(root, "k90-m1.md", "another text in main\n")
    said = land(case, tree)
    good = said.code != 0 and "k90-m1.md" in said.text
    case.check("refused", "M1: a merge names the finished cell whose commit is lost", good, "a refusal that names k90-m1.md", f"exit {said.code}: {' '.join(said.text.split())[:400]}")
    case.end(feature)


def m3(case):
    tree = case.worktree("k90-m3")
    case.git(tree, "checkout", "-q", "-b", "wt/k90-other")
    case.commit(tree, "src/k90-other.txt", "work of the other feature\n")
    stays_out(case, "M3: a worktree on the branch of another feature does not land", tree, "src/k90-other.txt", "wt/k90-m3")


def m4(case):
    feature = "k90-m4"
    case.start(feature)
    tree = case.worktree(feature)
    case.cell(f"{feature}-1", feature)
    case.cli(case.project, "cells", "park", "--id", f"{feature}-1", "--question", "Should the export hold old rows?", "--json")
    case.commit(tree, "src/k90-m4.txt", "work\n")
    stays_out(case, "M4: a feature with one cell that waits for the user does not land", tree, "src/k90-m4.txt", "PARKED")
    case.try_cli(case.project, "cells", "answer", "--id", f"{feature}-1", "--answer", "no", "--json")
    case.end(feature)


def f2(case):
    case.set("commands.test", "test ! -f k90-package.json")
    case.save("name a test command")
    tree = case.worktree("k90-f2")
    case.commit(tree, "src/k90-f2.txt", "code\n")
    case.cli(tree, "test")
    case.commit(tree, "k90-package.json", "{}\n")
    stays_out(case, "F2: a change of a .json file after the green run does not land untested", tree, "k90-package.json", "FULL_SUITE")
    case.set("commands.test", "none")


def p2(case):
    root, feature = case.project, "k90-p2"
    case.planned(feature, "k90-p2.md")
    case.cli(root, "cells", "add", "--stdin", "--json", stdin=case.fixture_cell(1, feature, "k90-p2.md"))
    case.take(f"{feature}-1", "k90-w1")
    case.write(root, "k90-p2.md", "a note\n")
    case.git(root, "add", "k90-p2.md")
    case.git(root, "commit", "-q", "-m", f"Work of another cell\n\ncell: {feature}-10")
    proof = case.write(case.out, "evidence.txt", "seen\n")
    said = case.try_cli(root, "cells", "finish", "--id", f"{feature}-1", "--files", "k90-p2.md", "--report", json.dumps({
        "outcome": "note", "commit": case.git(root, "rev-parse", "HEAD"), "files": ["k90-p2.md"], "deviations": [],
        "tests": f"test -f k90-p2.md — green:live — checked, evidence {proof}",
    }), "--no-mistakes", "--json")
    now = case.cli(root, "cells", "show", "--id", f"{feature}-1", "--json").json.get("status")
    good = now == "claimed" and "one commit per cell" in said.text
    case.check("refused", "P2: a cell does not close on the commit of cell 10", good, "one commit per cell", f"{now}, exit {said.code}: {' '.join(said.text.split())[:300]}")
    case.end(feature)


def g4(case):
    feature = "k90-g4"
    case.planned(feature, "k90-g4.md")
    cell = json.loads(case.fixture_cell(1, feature, "k90-g4.md"))
    cell["verify"] = "true"
    said = case.try_cli(case.project, "cells", "add", "--stdin", "--json", stdin=json.dumps(cell))
    good = said.code != 0 and "verify mismatch" in said.text
    case.check("refused", "G4: a cell with a weaker check than the approved plan is refused", good, "verify mismatch", f"exit {said.code}: {' '.join(said.text.split())[:300]}")
    case.end(feature)


def quiet_time(case):
    tree = case.worktree("k90-w1")
    body = {"hook_event_name": "SessionStart", "session_id": "k90-quiet", "cwd": str(tree), "source": "startup"}
    case.do([case.bee, "hook", "session-init"], tree, stdin=json.dumps(body), session="k90-quiet")
    case.start("k90-p1")
    case.cell("k90-p1-1", "k90-p1")
    case.cli(case.project, "cells", "claim", "--id", "k90-p1-1", "--json", "--worker", "k90-first", "--session-id", "k90-first", session="k90-first")
    time.sleep(QUIET)
    said = case.try_cli(case.project, "cells", "claim-next", "--json", "--worker", "k90-second", "--session-id", "k90-second", session="k90-second")
    owner = case.cli(case.project, "cells", "show", "--id", "k90-p1-1", "--json").json.get("trace", {}).get("worker")
    case.check("refused", f"P1: claim-next gives no cell that another worker claimed {QUIET} seconds ago", owner == "k90-first", "k90-first keeps it", f"exit {said.code}, owner {owner}: {' '.join(said.text.split())[:200]}")
    said = case.cli(case.project, "worktree", "prune", "--older-than-days", "0", "--json").json
    case.check("refused", f"W1: the worktree of a session that is silent for {QUIET} seconds stays", tree.is_dir(), "the worktree is there", said)
    case.agents |= {"k90-first", "k90-second"}
    case.end("k90-p1")


def m2(case):
    case.set("uat_stop", "merge")
    case.save("stop for the user before a merge")
    tree = case.worktree("k90-m2")
    case.commit(tree, "src/k90-m2.txt", "work\n")
    stays_out(case, "M2: work with no lane waits for the user", tree, "src/k90-m2.txt", "UAT")
    case.set("uat_stop", "off")


def journey(case):
    root = case.project
    case.set("commands.test", "none")
    case.set("uat_stop", "off")
    case.set("acceptance.mode", "observe")
    case.write(root, "k90/replay.sh", (case.repo / "packages/bee-rs/crates/bee/tests/fixtures/verdict-acceptance/journeys/replay.sh").read_bytes())
    case.git(root, "add", "k90")
    case.git(root, "commit", "-q", "-m", "a journey to replay")
    case.save("the settings of the scenarios")
    for part in (a1, a2, v1, v2, v3, m3, f2, g4, m2, p2, m4, m1, quiet_time):
        try:
            part(case)
        except BaseException as error:
            case.state(f"{part.__name__.upper()} setup", False, f"broke: {error!r}")
            for feature in list(case.features):
                case.end(feature)


main("each scenario shows the harm of one fault", journey, need=("refused",))
