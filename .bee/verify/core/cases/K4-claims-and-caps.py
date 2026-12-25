#!/usr/bin/env python3
import json
import threading

from K1_sandbox import main

RACERS = 8
ROUNDS = 6


def race(case, root, commands):
    gate = threading.Barrier(len(commands))
    results = [None] * len(commands)

    def one(index, words):
        gate.wait()
        results[index] = case.try_cli(root, *words, session=f"session-{index}")

    threads = [threading.Thread(target=one, args=pair) for pair in enumerate(commands)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    return results


def one_owner(case, root):
    for turn in range(ROUNDS):
        name = f"race-{turn}"
        case.cell(root, name, file=f"src/{name}.txt")
        results = race(case, root, [
            ["cells", "claim", "--id", name, "--worker", f"worker-{n}", "--session-id", f"session-{n}", "--json"]
            for n in range(RACERS)
        ])
        winners = [n for n, result in enumerate(results) if result.code == 0]
        case.check("allowed", f"{name}: one claim wins", len(winners) == 1, "one winner", f"winners {winners}")
        losers = [result for n, result in enumerate(results) if n not in winners]
        named = all("CLAIMED" in result.text for result in losers)
        case.check("refused", f"{name}: the others hear that it is claimed", named and losers, "CLAIMED", [r.text[:120] for r in losers][:2])
        cell = case.cli(root, "cells", "show", "--id", name, "--json").json
        owner = cell.get("trace", {}).get("claim_session")
        case.state(f"{name}: the store names the winner", winners and owner == f"session-{winners[0]}", owner)


def cap(case, root, name, report, *more):
    return case.try_cli(root, "cells", "cap", "--id", name, "--files", "src/a.txt", "--report", json.dumps(report), "--no-mistakes", "--json", *more, session="capper")


def proofs(case, root):
    case.cell(root, "cap-1")
    case.cli(root, "cells", "claim", "--id", "cap-1", "--worker", "w1", "--session-id", "capper", "--json", session="capper")
    case.cli(root, "state", "worker", "add", "--nickname", "w1", "--cell", "cap-1", "--tier", "generation", "--status", "working", "--json")
    sha = case.commit(root, "src/a.txt", "changed\n")
    evidence = case.write(root, ".bee/tmp/evidence.txt", "seen\n")
    good = {"outcome": "changed", "commit": sha, "files": ["src/a.txt"], "tests": "", "deviations": []}
    bad = {
        "a red proof": "test -f src/a.txt — red — touched src/a.txt",
        "a red unit proof": "test -f src/a.txt — red:unit — touched src/a.txt",
        "a proof of no kind": "test -f src/a.txt — green — touched src/a.txt",
        "a claim by hand": "ran verification manually — green:unit — manual check",
        "a live proof with no evidence": "test -f src/a.txt — green:live — checked",
        "an empty proof": "",
        "only a word": "green",
    }
    for name, line in bad.items():
        result = cap(case, root, "cap-1", {**good, "tests": line})
        case.check("refused", f"cap with {name}", result.code != 0, "a refusal", f"exit {result.code}: {result.text.strip()[:300]}")
    silent = {key: value for key, value in good.items() if key != "tests"}
    result = cap(case, root, "cap-1", silent)
    case.check("refused", "cap with no proof", result.code != 0, "a refusal", f"exit {result.code}: {result.text.strip()[:300]}")
    status = case.cli(root, "cells", "show", "--id", "cap-1", "--json").json.get("status")
    case.state("after the refusals the cell is still open work", status == "claimed", status)
    line = f"test -f src/a.txt — green:live — checked, evidence {evidence}"
    result = cap(case, root, "cap-1", {**good, "tests": line})
    status = case.cli(root, "cells", "show", "--id", "cap-1", "--json").json.get("status")
    case.check("allowed", "cap with a green proof", result.code == 0 and status == "capped", "capped", f"{status}: {result.text.strip()[:300]}")


def lines(root, store):
    return [json.loads(line) for line in (root / ".bee" / store).read_text(encoding="utf-8").splitlines() if line.strip()]


def no_lost_line(case, root):
    for turn in range(ROUNDS):
        marks = [f"row {turn} of writer {n}" for n in range(RACERS)]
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
        names = [f"w{turn}-{n}" for n in range(RACERS)]
        results = race(case, root, [["state", "worker", "add", "--nickname", name, "--cell", f"c-{name}", "--json"] for name in names])
        told = sorted(name for name, result in zip(names, results, strict=True) if result.code == 0)
        workers = json.loads((root / ".bee" / "state.json").read_text()).get("workers", [])
        kept = sorted(row["nickname"] for row in workers if row.get("nickname") in names)
        case.state(f"state, round {turn}: each reported worker is there once", kept == told and len(told) > 1, f"{len(kept)} kept, {len(told)} reported")


def one_holder(case, root):
    def words(cell, path, n):
        return ["reservations", "reserve", "--agent", f"worker-{n}", "--cell", cell, "--path", path, "--session", f"session-{n}", "--json"]

    results = race(case, root, [words("hold-1", "src/shared.txt", n) for n in range(RACERS)])
    winners = [n for n, result in enumerate(results) if result.code == 0]
    case.check("refused", "one file has one holder", len(winners) == 1, "one winner", f"winners {winners}")
    results = race(case, root, [words("hold-2", f"src/own-{n}.txt", n) for n in range(RACERS)])
    rows = case.cli(root, "reservations", "list", "--active-only", "--json").json.get("reservations", [])
    kept = {row["path"] for row in rows if row.get("cell") == "hold-2"}
    good = all(result.code == 0 for result in results) and len(kept) == RACERS
    case.check("allowed", "each worker holds its own file", good, f"{RACERS} rows", sorted(kept))


def journey(case):
    root = case.project()
    case.start(root)
    one_owner(case, root)
    proofs(case, root)
    no_lost_line(case, root)
    one_holder(case, root)


main("one cell has one owner, no cap without a green proof, and no writer loses a line", journey, need=("refused", "allowed", "state"))
