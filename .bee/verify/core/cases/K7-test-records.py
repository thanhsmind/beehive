#!/usr/bin/env python3
import json
import sys

sys.dont_write_bytecode = True

from K5_shared import play, put, tree

RECORD = ".bee/logs/test-results.json"
SUITE = "test -f src/a.txt"
TEST_B = "grep -q good src/b.txt"
TEST_C = "test -f src/c.txt"
MAP = {
    "always": ["echo ALWAYS"], "shared": ["shared/**"],
    "rules": [{"paths": ["src/b.txt"], "commands": [TEST_B]}, {"paths": ["src/c.txt"], "commands": [TEST_C]}],
}
WORK = "sample--wt--demo"


def record(root):
    path = root / RECORD
    return json.loads(path.read_text(encoding="utf-8")) if path.exists() else None


def configure(root, commands, impact=None):
    path = root / ".bee/config.json"
    config = json.loads(path.read_text(encoding="utf-8"))
    config["commands"] = {**(config.get("commands") or {}), "test": commands}
    config["uat_stop"] = "off"
    config.pop("test_impact", None)
    if impact is not None:
        config["test_impact"] = impact
    put(path, json.dumps(config, indent=2))


def outcomes(case):
    root = case.project("outcomes", {"README.md": "# sample\n", "src/a.txt": "a\n"})
    head = case.git(root, "rev-parse", "HEAD")
    rows = (
        ("one green command", ["echo fine"], 0, [0]),
        ("one red command", ["echo the reason; exit 3"], 1, [3]),
        ("red before green", ["echo the reason; exit 1", "echo fine"], 1, None),
        ("green before red", ["echo fine", "echo the reason; exit 1"], 1, [0, 1]),
        ("a program that does not exist", ["no-such-program-of-the-core-case"], 1, None),
        ("green words and a red exit", ["echo 'test result: ok. 9 passed; 0 failed;'; echo the reason; exit 1"], 1, [1]),
    )
    for label, commands, code, exits in rows:
        configure(root, commands)
        said = case.bee(root, "test", "--json")
        kept = record(root)
        case.same(f"{label}: the exit code of bee test", said.code, code)
        case.same(f"{label}: green in the record", kept["green"], code == 0)
        if exits:
            case.same(f"{label}: each exit code in the record", [c["exit"] for c in kept["commands"]], exits)
        case.check(f"{label}: some exit code is not 0 only when the run is red", any(c["exit"] != 0 for c in kept["commands"]) == (code != 0), kept)
        if "the reason" in " ".join(commands):
            red = next(c for c in kept["commands"] if c["exit"] != 0)
            case.check(f"{label}: the output of the failure is kept", "the reason" in (red["failure_excerpt"] or ""), red)
        case.same(f"{label}: the record names the commit", kept["head"], head)
        case.check(f"{label}: the text shows {'red' if code else 'green'}", ("\u2717" in case.bee(root, "test").out) == (code != 0))


def no_suite(case):
    root = case.project("no-suite")
    said = case.bee(root, "test", "--json")
    case.check("a project with no test command is not green", said.json().get("green") is None and said.json().get("undeclared") is True, said.short())
    case.same("and it leaves no record", record(root), None)


def changed(case, name, impact, edits, committed=False):
    root = case.project(name, {"README.md": "# sample\n", "src/a.txt": "a\n", "src/b.txt": "good\n", "src/c.txt": "c\n"})
    configure(root, [SUITE], impact)
    base = case.commit(root, "Declare the tests")
    for path, body in edits.items():
        put(root / path, body)
    if committed:
        case.commit(root, "Change")
    return root, base


def selection(case):
    root, base = changed(case, "mapped", MAP, {"src/b.txt": "good and new\n"})
    said = case.bee(root, "test", "--affected", "--base", base, "--json")
    kept = record(root)
    case.same("a mapped change runs its own tests", (said.code, kept["scope"], [c["command"] for c in kept["commands"]]), (0, "affected", ["echo ALWAYS", TEST_B]))
    put(root / "src/b.txt", "bad\n")
    said = case.bee(root, "test", "--affected", "--base", base, "--json")
    case.same("a mapped change with a red test is red", (said.code, record(root)["green"]), (1, False))

    narrow = json.loads(json.dumps(MAP))
    narrow["rules"][0]["commands"] = ["true"]
    full = {
        "a change of a shared path": (MAP, {"src/b.txt": "good 2\n", "shared/x.txt": "x\n"}, "a shared path changed"),
        "a code file that no rule names": (MAP, {"src/b.txt": "good 2\n", "src/new.txt": "n\n", "lib/new.py": "x = 1\n"}, "lib/new.py"),
        "no map": (None, {"src/b.txt": "good 2\n"}, "no test_impact map"),
        "a rule with no command": ({"rules": [{"paths": ["src/**"]}]}, {"src/b.txt": "good 2\n"}, "has no commands"),
        "a misspelled key": ({"rule": []}, {"src/b.txt": "good 2\n"}, "unknown key"),
    }
    for number, (label, (impact, edits, reason)) in enumerate(full.items()):
        root, base = changed(case, f"full-{number}", impact, edits)
        said = case.bee(root, "test", "--affected", "--base", base, "--json")
        kept = record(root)
        case.same(f"{label} runs the full suite", (said.code, kept["scope"], [c["command"] for c in kept["commands"]]), (0, "full", [SUITE]))
        case.check(f"{label}: the record says why", reason in (kept["full_reason"] or ""), kept["full_reason"])
    said = case.bee(root, "test", "--affected", "--base", "no-such-ref", "--json")
    case.same("a base that cannot be read runs the full suite", (record(root)["scope"], record(root)["base"]), ("full", None))

    root, base = changed(case, "own-map", MAP, {"src/b.txt": "bad\n"})
    configure(root, [SUITE], narrow)
    said = case.bee(root, "test", "--affected", "--base", base, "--json")
    case.same("a change that rewrites the map runs the full suite", (record(root)["scope"], [c["command"] for c in record(root)["commands"]]), ("full", [SUITE]))

    root, base = changed(case, "empty-run", {"rules": [
        {"paths": ["src/b.txt"], "commands": ["echo 'test result: ok. 0 passed; 0 failed; 4 filtered out'"]},
        {"paths": ["src/c.txt"], "commands": ["echo 'test result: ok. 3 passed; 0 failed; 0 filtered out'"]},
    ]}, {"src/c.txt": "c2\n"})
    said = case.bee(root, "test", "--affected", "--base", base)
    case.same("a selected command that ran tests is green", (said.code, record(root)["green"]), (0, True))
    put(root / "src/b.txt", "good 2\n")
    said = case.bee(root, "test", "--affected", "--base", base)
    case.check("a selected command that ran no test is red", said.code == 1 and record(root)["green"] is False and "ran 0 tests" in said.out, said.short())


def quiet(case):
    root, base = changed(case, "quiet", MAP, {"docs/note.md": "note\n"})
    said = case.bee(root, "test", "--affected", "--base", base)
    case.check("a change of documents runs nothing and says so", said.code == 0 and "no record written" in said.out, said.short())
    case.same("and it leaves no record", record(root), None)
    put(root / "src/b.txt", "good 2\n")
    said = case.bee(root, "test", "--affected", "--base", base, "--dry-run", "--json")
    case.same("a dry run names the tests", said.json()["commands"], ["echo ALWAYS", TEST_B])
    case.same("a dry run leaves no record", record(root), None)


def feature(case, name, impact=MAP):
    main = case.project(f"{name}/sample", {"README.md": "# sample\n", "src/a.txt": "a\n"})
    configure(main, [SUITE], impact)
    case.commit(main, "Declare the tests")
    case.need(case.bee(main, "worktree", "new", "--feature", "demo", "--json"), "make a worktree")
    return main, main.parent / WORK


def merge(case, main):
    return case.bee(main, "worktree", "merge", "--id", WORK, "--detached", "--no-cleanup", "--json")


def refused(case, main, label, code):
    before, head = tree(main, (".bee",)), case.git(main, "rev-parse", "HEAD")
    said = merge(case, main)
    case.check(f"{label}: the merge is refused with {code}", said.code != 0 and code in said.all, said.short())
    case.same(f"{label}: main does not move", (case.git(main, "rev-parse", "HEAD"), tree(main, (".bee",))), (head, before))
    return said


def own_proof(case):
    main, work = feature(case, "narrow")
    config = work / ".bee/config.json"
    fair = config.read_bytes()
    narrow = json.loads(fair)
    narrow["test_impact"]["rules"][0]["commands"] = ["true"]
    put(work / "src/b.txt", "bad\n")
    case.commit(work, "Add b")
    put(config, json.dumps(narrow, indent=2))
    said = case.bee(work, "test", "--affected", "--base", "main", "--committed", "--json")
    case.same("the narrowed map of the branch gives a green record", (said.code, record(work)["green"], record(work)["scope"]), (0, True, "affected"))
    put(config, fair)
    said = refused(case, main, "a record from a map that the branch narrowed", "WORKTREE_MERGE_FULL_SUITE_STALE")
    case.check("the refusal names the test that did not run", TEST_B in said.all, said.short())

    said = case.bee(work, "test", "--affected", "--base", "main", "--json")
    case.same("the fair map finds the fault", (said.code, record(work)["green"]), (1, False))
    refused(case, main, "a red record", "WORKTREE_MERGE_FULL_SUITE_RED")
    put(work / "src/b.txt", "good\n")
    case.commit(work, "Repair b")
    refused(case, main, "a record of an older commit", "WORKTREE_MERGE_FULL_SUITE_")
    case.need(case.bee(work, "test", "--affected", "--base", "main", "--json"), "run the fair tests")
    said = merge(case, main)
    case.check("a fair green record merges", said.code == 0, said.short())
    case.check("and main has the repaired file", (main / "src/b.txt").exists() and (main / "src/b.txt").read_text() == "good\n")


def committed_map(case):
    main, work = feature(case, "map")
    config = json.loads((work / ".bee/config.json").read_text(encoding="utf-8"))
    config["test_impact"]["rules"][0]["commands"] = ["true"]
    put(work / ".bee/config.json", json.dumps(config, indent=2))
    late = case.commit(work, "Narrow the map")
    put(work / "src/b.txt", "bad\n")
    case.commit(work, "Add b")
    said = case.bee(work, "test", "--affected", "--base", late, "--json")
    case.same("a base after the narrowed map gives a green record", (said.code, record(work)["green"], record(work)["scope"]), (0, True, "affected"))
    refused(case, main, "a record that starts after the narrowed map", "WORKTREE_MERGE_FULL_SUITE_STALE")
    case.need(case.bee(work, "test", "--affected", "--base", "main", "--json"), "run the tests")
    case.same("a branch that commits a narrower map gets the full suite", (record(work)["scope"], [c["command"] for c in record(work)["commands"]]), ("full", [SUITE]))


play(
    __file__,
    "bee test records red as red and names what it ran, and a change cannot make its own proof smaller",
    outcomes, no_suite, selection, quiet, own_proof, committed_map,
)
