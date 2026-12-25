#!/usr/bin/env python3
import hashlib
import json
import os
import subprocess
import sys
import threading
import time

from K1_sandbox import main

RACERS = 8
ROUNDS = 6
FULL_DISK = """
import os, resource, signal, sys
signal.signal(signal.SIGXFSZ, signal.SIG_IGN)
resource.setrlimit(resource.RLIMIT_FSIZE, (int(sys.argv[1]), int(sys.argv[1])))
os.execv(sys.argv[2], sys.argv[2:])
"""


def race(case, root, commands):
    gate = threading.Barrier(len(commands))
    results = [None] * len(commands)

    def one(index, words):
        gate.wait()
        results[index] = case.try_cli(root, *words, session=f"k4-session-{index}")

    threads = [threading.Thread(target=one, args=pair) for pair in enumerate(commands)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    return results


def one_owner(case, root):
    for turn in range(ROUNDS):
        name = f"k4-race-{turn}"
        case.cell(name, "k4-race", file=f"src/{name}.txt")
        results = race(case, root, [
            ["cells", "claim", "--id", name, "--worker", f"k4-worker-{n}", "--session-id", f"k4-session-{n}", "--json"]
            for n in range(RACERS)
        ])
        winners = [n for n, result in enumerate(results) if result.code == 0]
        case.check("allowed", f"race-{turn}: one claim wins", len(winners) == 1, "one winner", f"winners {winners}")
        losers = [result for n, result in enumerate(results) if n not in winners]
        named = all("CLAIMED" in result.text for result in losers)
        case.check("refused", f"race-{turn}: the others hear that it is claimed", named and losers, "CLAIMED", [r.text[:120] for r in losers][:2])
        cell = case.cli(root, "cells", "show", "--id", name, "--json").json
        owner = cell.get("trace", {}).get("claim_session")
        case.state(f"race-{turn}: the store names the winner", winners and owner == f"k4-session-{winners[0]}", owner)


def status(case, cell):
    return case.cli(case.project, "cells", "show", "--id", cell, "--json").json.get("status")


def tests_door(case, root):
    doors = case.try_cli(root, "close", "--feature", "k4-note", "--dry-run", "--json").json.get("doors", [])
    return next((door for door in doors if door.get("door") == "tests"), {})


def proofs(case, root):
    case.planned("k4-note", "k4-note.md")
    text = case.fixture_cell(1, "k4-note", "k4-note.md")
    short = {key: json.loads(text)[key] for key in ("id", "feature", "title", "lane", "role", "affects_skills", "affects_specs")}
    dry = case.try_cli(root, "cells", "add", "--stdin", "--dry-run", "--json", stdin=json.dumps(short))
    case.check("refused", "a dry run names an unfinished cell", dry.json.get("ok") is False, "ok is false", dry.text.strip()[:300])
    short.update(action="Write k4-note.md", verify="test -f k4-note.md")
    other = case.try_cli(root, "cells", "add", "--stdin", "--json", stdin=json.dumps(short))
    case.check("refused", "a cell that is not the one of the approved plan", other.code != 0, "a refusal", other.text.strip()[:300])
    case.cli(root, "cells", "add", "--stdin", "--json", stdin=text)
    case.take("k4-note-1", "k4-w1", session="k4-capper")
    sha = case.commit(root, "k4-note.md", "a note\n")
    evidence = case.write(case.out, "evidence.txt", "seen\n")
    report = {"outcome": "changed", "commit": sha, "files": ["k4-note.md"], "tests": "", "deviations": []}
    bad = {
        "a red proof": "test -f k4-note.md — red — touched k4-note.md",
        "a red unit proof": "test -f k4-note.md — red:unit — touched k4-note.md",
        "a proof of no kind": "test -f k4-note.md — green — touched k4-note.md",
        "a claim by hand": "ran verification manually — green:unit — manual check",
        "a live proof with no evidence": "test -f k4-note.md — green:live — checked",
        "an empty proof": "",
        "only a word": "green",
    }
    silent = {key: value for key, value in report.items() if key != "tests"}
    reports = [(f"cap with {name}", {**report, "tests": line}) for name, line in bad.items()]
    for name, wrong in [*reports, ("cap with no proof", silent)]:
        result = case.cap("k4-note-1", "k4-note.md", wrong, session="k4-capper")
        case.check("refused", name, result.code != 0, "a refusal", f"exit {result.code}: {result.text.strip()[:300]}")
    now = status(case, "k4-note-1")
    case.state("after the refusals the cell is still open work", now == "claimed", now)
    line = f"test -f k4-note.md — green:live — checked, evidence {evidence}"
    result = case.cap("k4-note-1", "k4-note.md", {**report, "tests": line}, session="k4-capper")
    now = status(case, "k4-note-1")
    case.check("allowed", "cap with a green proof", result.code == 0 and now == "capped", "capped", f"{now}: {result.text.strip()[:300]}")
    door = tests_door(case, root)
    good = door.get("blocking") is True and "k4-note-1" in door.get("detail", "")
    case.check("refused", "a feature whose code cell has no tester does not close", good, "the tests door blocks and names k4-note-1", door)
    case.cli(root, "cells", "add", "--stdin", "--json", stdin=case.fixture_cell(2, "k4-note", "k4-note.md"))
    case.take("k4-note-2", "k4-w2", session="k4-tester")
    line = f"grep -q note k4-note.md — green:live — checked, evidence {evidence}"
    result = case.cap("k4-note-2", "k4-note.md", {**report, "tests": line}, session="k4-tester")
    door = tests_door(case, root)
    good = result.code == 0 and door.get("blocking") is False
    case.check("allowed", "the tests door opens when a tester has checked the cell", good, "the tests door does not block", door or result.text.strip()[:300])
    case.end("k4-note")


def lines(root, store):
    return [json.loads(line) for line in (root / ".bee" / store).read_text(encoding="utf-8").splitlines() if line.strip()]


def no_lost_line(case, root):
    for turn in range(ROUNDS):
        marks = [f"k4 row {turn} of writer {n}" for n in range(RACERS)]
        results = race(case, root, [
            ["backlog", "add", "--type", "friction", "--title", mark, "--severity", "P3", "--layer", "core", "--json"] for mark in marks
        ])
        told = sorted(mark for mark, result in zip(marks, results, strict=True) if result.code == 0)
        kept = sorted(row.get("title") for row in lines(root, "backlog.jsonl") if row.get("title") in marks)
        case.state(f"backlog, round {turn}: each reported row is there once", kept == told and len(told) > 1, f"{len(kept)} kept, {len(told)} reported")
        results = race(case, root, [
            ["decisions", "log", "--decision", mark, "--rationale", "a race", "--relation", "none", "--tags", "core", "--json"] for mark in marks
        ])
        told = sorted(mark for mark, result in zip(marks, results, strict=True) if result.code == 0)
        kept = sorted(row.get("decision") for row in lines(root, "decisions.jsonl") if row.get("decision") in marks)
        case.state(f"decisions, round {turn}: each reported row is there once", kept == told and len(told) > 1, f"{len(kept)} kept, {len(told)} reported")
        names = [f"k4-w{turn}-{n}" for n in range(RACERS)]
        results = race(case, root, [["state", "worker", "add", "--nickname", name, "--cell", f"c-{name}", "--json"] for name in names])
        told = sorted(name for name, result in zip(names, results, strict=True) if result.code == 0)
        workers = json.loads((root / ".bee" / "state.json").read_text()).get("workers", [])
        kept = sorted(row["nickname"] for row in workers if row.get("nickname") in names)
        case.state(f"state, round {turn}: each reported worker is there once", kept == told and len(told) > 1, f"{len(kept)} kept, {len(told)} reported")


def take_back(case, root):
    mine = [row["id"] for row in lines(root, "decisions.jsonl") if str(row.get("decision")).startswith("k4 row")]
    for start in range(0, len(mine), RACERS):
        race(case, root, [["decisions", "redact", "--id", one, "--reason", "the case ends", "--json"] for one in mine[start:start + RACERS]])
    active = case.cli(root, "decisions", "active", "--all", "--json").out
    case.state("no decision of this case stays active", mine and "k4 row" not in active, active)


def one_holder(case, root):
    def words(cell, path, n):
        return ["reservations", "reserve", "--agent", f"k4-worker-{n}", "--cell", cell, "--path", path, "--session", f"k4-session-{n}", "--json"]

    results = race(case, root, [words("k4-hold-1", "src/k4-shared.txt", n) for n in range(RACERS)])
    winners = [n for n, result in enumerate(results) if result.code == 0]
    case.check("refused", "one file has one holder", len(winners) == 1, "one winner", f"winners {winners}")
    results = race(case, root, [words("k4-hold-2", f"src/k4-own-{n}.txt", n) for n in range(RACERS)])
    rows = case.cli(root, "reservations", "list", "--active-only", "--json").json.get("reservations", [])
    kept = {row["path"] for row in rows if row.get("cell") == "k4-hold-2"}
    good = all(result.code == 0 for result in results) and len(kept) == RACERS
    case.check("allowed", "each worker holds its own file", good, f"{RACERS} rows", sorted(kept))
    folder = case.try_cli(root, *words("k4-hold-3", "src/k4-folder", 0))
    inside = case.try_cli(root, *words("k4-hold-4", "src/k4-folder/a.txt", 1))
    case.check("refused", "a file inside a folder that another worker holds", inside.code != 0, "a refusal", inside.text.strip()[:300])
    around = case.try_cli(root, *words("k4-hold-5", "src", 2))
    case.check("refused", "a folder around a file that another worker holds", around.code != 0, "a refusal", around.text.strip()[:300])
    beside = case.try_cli(root, *words("k4-hold-6", "src/k4-folder-2/a.txt", 1))
    good = folder.code == 0 and beside.code == 0
    case.check("allowed", "a folder, and a file beside it", good, "two holds", f"{folder.text.strip()[:150]} {beside.text.strip()[:150]}")


def store_lock(case, root, pid, token):
    name = "backlog-pbi"
    digest = hashlib.sha256(name.encode()).hexdigest()[:8]
    body = {"pid": pid, "session": "k4-lock", "ts": "2026-01-01T00:00:00.000Z", "token": token}
    lock = case.write(root, f".bee/locks/{name}-{digest}.lock", json.dumps(body))
    old = time.time() - 120
    os.utime(lock, (old, old))
    return lock


def items(case, root):
    return [row for row in case.cli(root, "backlog", "pbi", "list", "--json").json if row["title"].startswith("k4 item")]


def old_locks(case, root):
    def add(title):
        return case.try_cli(root, "backlog", "pbi", "add", "--title", title, "--json")

    dead = subprocess.Popen([sys.executable, "-c", ""])
    dead.wait()
    lock = store_lock(case, root, dead.pid, "k4-dead")
    said = add("k4 item after a dead writer")
    good = said.code == 0 and not lock.exists() and len(items(case, root)) == 1
    case.check("allowed", "the lock of a program that died does not stop the next write", good, "the item is there and the lock is gone", said.text.strip()[:300])
    lock.unlink(missing_ok=True)
    lock = store_lock(case, root, os.getpid(), "k4-live")
    mine, before = lock.read_bytes(), len(items(case, root))
    said = add("k4 item beside a slow writer")
    good = said.code != 0 and "busy" in said.text and lock.is_file() and lock.read_bytes() == mine and len(items(case, root)) == before
    case.check("refused", "the lock of a slow program that still runs is not taken", good, "busy, and the lock stays", said.text.strip()[:300])
    lock.unlink(missing_ok=True)
    said = add("k4 item when the slow writer is done")
    case.check("allowed", "the next write goes on when the slow program lets go", said.code == 0, "exit 0", said.text.strip()[:300])
    for row in items(case, root):
        case.cli(root, "backlog", "pbi", "status", "--id", row["id"], "--to", "declined", "--json")
    waiting = [row for row in items(case, root) if row["status"] != "declined"]
    case.state("no backlog item of this case waits for work", not waiting, waiting)
    for claim in (root / ".bee/locks").glob(f"{lock.name}.claim-*"):
        claim.unlink()


def whole_store(case, root):
    config = root / ".bee/config.json"
    before = config.read_bytes()
    words = ["config", "set", "--key", "commands.test", "--value", "k4 " * 40, "--json"]
    said = case.run([sys.executable, "-c", FULL_DISK, len(before) // 2, case.bee, *words], root)
    after = config.read_bytes()
    config.write_bytes(before)
    case.check("refused", "a write that stops in the middle leaves the old file whole", said.code != 0 and after == before, "an error and the old bytes", f"{len(after)} of {len(before)} bytes, exit {said.code}: {said.text.strip()[:300]}")
    with config.open("rb", buffering=0) as reader:
        seen = reader.read(len(before) // 2)
        said = case.try_cli(root, *words)
        seen += reader.read()
    good = said.code == 0 and config.read_bytes() != before
    case.check("allowed", "the same write with room for it", good, "a new file", said.text.strip()[:300])
    case.state("a reader that began before the write reads one whole file", seen == before, f"{len(seen)} bytes, the old file has {len(before)}")
    config.write_bytes(before)


def journey(case):
    root = case.project
    case.agents |= {f"k4-worker-{n}" for n in range(RACERS)}
    installed = case.cli(root, "status", "--json").json.get("onboarding", {})
    case.state("the project is onboarded and has no drift", installed.get("installed") and installed.get("drift") is False, installed)
    case.start("k4-race")
    one_owner(case, root)
    no_lost_line(case, root)
    take_back(case, root)
    one_holder(case, root)
    case.end("k4-race")
    old_locks(case, root)
    whole_store(case, root)
    proofs(case, root)


main("one cell has one owner, no cap without a green proof, and no writer loses a line", journey, need=("refused", "allowed", "state"))
