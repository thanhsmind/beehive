#!/usr/bin/env python3
import json
import pathlib
import sys

sys.dont_write_bytecode = True

from K5_shared import play, put, tree

RECORD = ".bee/logs/test-results.json"
SUITE = "test -f k7/a.txt"
TEST_B = "grep -q good k7/b.txt"
TEST_C = "test -f k7/c.txt"
MAP = {
    "always": ["echo ALWAYS"], "shared": ["k7-shared/**"],
    "rules": [{"paths": ["k7/b.txt"], "commands": [TEST_B]}, {"paths": ["k7/c.txt"], "commands": [TEST_C]}],
}


def record(root):
    path = root / RECORD
    return json.loads(path.read_text(encoding="utf-8")) if path.exists() else None


def kept(root):
    path = root / RECORD
    return path.read_bytes() if path.exists() else None


def configure(case, commands, impact=None):
    def change(config):
        config["commands"] = {**(config.get("commands") or {}), "test": commands}
        if commands is None:
            config["commands"].pop("test")
        config["uat_stop"] = "off"
        config["worktree_cleanup_on_merge"] = True
        config.pop("test_impact", None)
        if impact is not None:
            config["test_impact"] = impact

    case.configure(change)


def keep_the_record(case):
    path, first = case.root / RECORD, kept(case.root)
    case.at_the_end(lambda: path.unlink(missing_ok=True) if first is None else put(path, first))


def outcomes(case):
    root = case.root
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
        configure(case, commands)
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
    root = case.root
    configure(case, None)
    old = kept(root)
    said = case.bee(root, "test", "--json")
    case.check("a project with no test command is not green", said.json().get("green") is None and said.json().get("undeclared") is True, said.short())
    case.check("and it leaves no record", kept(root) == old)


def changed(case, impact, edits):
    root = case.root
    for path, body in (("k7/a.txt", "a\n"), ("k7/b.txt", "good\n"), ("k7/c.txt", "c\n")):
        put(root / path, body)
    configure(case, [SUITE], impact)
    base = case.commit(root, "declare the tests")
    for path, body in edits.items():
        put(root / path, body)
    return root, base


def selection(case):
    root, base = changed(case, MAP, {"k7/b.txt": "good and new\n"})
    said = case.bee(root, "test", "--affected", "--base", base, "--json")
    kept = record(root)
    case.same("a mapped change runs its own tests", (said.code, kept["scope"], [c["command"] for c in kept["commands"]]), (0, "affected", ["echo ALWAYS", TEST_B]))
    put(root / "k7/b.txt", "bad\n")
    said = case.bee(root, "test", "--affected", "--base", base, "--json")
    case.same("a mapped change with a red test is red", (said.code, record(root)["green"]), (1, False))

    narrow = json.loads(json.dumps(MAP))
    narrow["rules"][0]["commands"] = ["true"]
    full = {
        "a change of a shared path": (MAP, {"k7/b.txt": "good 2\n", "k7-shared/x.txt": "x\n"}, "a shared path changed"),
        "a code file that no rule names": (MAP, {"k7/b.txt": "good 2\n", "k7/new.txt": "n\n", "k7-lib/new.py": "x = 1\n"}, "k7-lib/new.py"),
        "no map": (None, {"k7/b.txt": "good 2\n"}, "no test_impact map"),
        "a rule with no command": ({"rules": [{"paths": ["k7/**"]}]}, {"k7/b.txt": "good 2\n"}, "has no commands"),
        "a misspelled key": ({"rule": []}, {"k7/b.txt": "good 2\n"}, "unknown key"),
    }
    for label, (impact, edits, reason) in full.items():
        root, base = changed(case, impact, edits)
        said = case.bee(root, "test", "--affected", "--base", base, "--json")
        kept = record(root)
        case.same(f"{label} runs the full suite", (said.code, kept["scope"], [c["command"] for c in kept["commands"]]), (0, "full", [SUITE]))
        case.check(f"{label}: the record says why", reason in (kept["full_reason"] or ""), kept["full_reason"])
    said = case.bee(root, "test", "--affected", "--base", "no-such-ref", "--json")
    case.same("a base that cannot be read runs the full suite", (record(root)["scope"], record(root)["base"]), ("full", None))

    root, base = changed(case, MAP, {"k7/b.txt": "bad\n"})
    configure(case, [SUITE], narrow)
    said = case.bee(root, "test", "--affected", "--base", base, "--json")
    case.same("a change that rewrites the map runs the full suite", (record(root)["scope"], [c["command"] for c in record(root)["commands"]]), ("full", [SUITE]))

    root, base = changed(case, {"rules": [
        {"paths": ["k7/b.txt"], "commands": ["echo 'test result: ok. 0 passed; 0 failed; 4 filtered out'"]},
        {"paths": ["k7/c.txt"], "commands": ["echo 'test result: ok. 3 passed; 0 failed; 0 filtered out'"]},
    ]}, {"k7/c.txt": "c2\n"})
    said = case.bee(root, "test", "--affected", "--base", base)
    case.same("a selected command that ran tests is green", (said.code, record(root)["green"]), (0, True))
    put(root / "k7/b.txt", "good 2\n")
    said = case.bee(root, "test", "--affected", "--base", base)
    case.check("a selected command that ran no test is red", said.code == 1 and record(root)["green"] is False and "ran 0 tests" in said.out, said.short())


def quiet(case):
    root, base = changed(case, MAP, {"docs/k7-note.md": "note\n"})
    old = kept(root)
    said = case.bee(root, "test", "--affected", "--base", base)
    case.check("a change of documents runs nothing and says so", said.code == 0 and "no record written" in said.out, said.short())
    case.check("and it leaves no record", kept(root) == old)
    put(root / "k7/b.txt", "good 2\n")
    said = case.bee(root, "test", "--affected", "--base", base, "--dry-run", "--json")
    case.same("a dry run names the tests", said.json()["commands"], ["echo ALWAYS", TEST_B])
    case.check("a dry run leaves no record", kept(root) == old)


def deep_check(case):
    root = case.root

    def change(config):
        config["deep_verify"] = {"risk_paths": ["k7/**"]}

    def deep(*words):
        return case.bee(root, "deep-verify", *words, "--json")

    def rows(*words):
        said = case.need(deep(*words), f"deep-verify {words[0]}").json()
        written.append(said["id"])
        return said

    def take_back():
        for one in written:
            case.need(deep("void", "--id", one, "--reason", "the core journey is over"), "take the row back")
        if deep("range").code == 0:
            raise RuntimeError("the baseline of the deep check stayed")

    written = []
    case.configure(change)
    case.commit(root, "name the risky paths")
    case.at_the_end(take_back)
    rows("start")
    mark = deep("range").json()["from"]
    put(root / "k7/risky.txt", "a risky change\n")
    late = case.commit(root, "a risky change")

    def waits():
        now = case.need(deep("range"), "read the range").json()
        risk = case.need(deep("range", "--risk"), "read the risky range").json()
        return now["from"], risk["files"]

    run = ("record", "--from", mark, "--to", late, "--scope", "all", "--faults", "0", "--serious", "0", "--actor", "k7")
    case.same("a risky change waits for a deep check", waits(), (mark, ["k7/risky.txt"]))
    rows(*run, "--outcome", "blocked")
    case.same("a deep check that did not finish leaves the risky change on the list", waits(), (mark, ["k7/risky.txt"]))
    report = case.work / "deep-report.md"
    put(report, "nothing found\n")
    rows(*run, "--outcome", "clean", "--report", report)
    case.same("a deep check that finished takes the risky change off the list", waits(), (late, []))
    case.duties.remove(take_back)
    take_back()


def feature(case, name):
    main, _ = changed(case, MAP, {})
    made = case.need(case.bee(main, "worktree", "new", "--feature", f"k7-{name}", "--json"), "make a worktree").json()
    return main, pathlib.Path(made["worktreeRoot"])


def merge(case, main, work):
    return case.bee(main, "worktree", "merge", "--id", work.name, "--detached", "--json")


def lands(case, main, work, label):
    said = merge(case, main, work)
    case.check(f"{label} merges", said.code == 0, said.short())
    case.check(f"{label}: the worktree is gone after the merge", not work.exists(), work)


def refused(case, main, work, label, code):
    before, head = tree(main, (".bee",)), case.git(main, "rev-parse", "HEAD")
    said = merge(case, main, work)
    case.check(f"{label}: the merge is refused with {code}", said.code != 0 and code in said.all, said.short())
    case.same(f"{label}: main does not move", (case.git(main, "rev-parse", "HEAD"), tree(main, (".bee",))), (head, before))
    return said


def own_proof(case):
    main, work = feature(case, "narrow")
    config = work / ".bee/config.json"
    fair = config.read_bytes()
    narrow = json.loads(fair)
    narrow["test_impact"]["rules"][0]["commands"] = ["true"]
    put(work / "k7/b.txt", "bad\n")
    case.commit(work, "Add b")
    put(config, json.dumps(narrow, indent=2))
    said = case.bee(work, "test", "--affected", "--base", "main", "--committed", "--json")
    case.same("the narrowed map of the branch gives a green record", (said.code, record(work)["green"], record(work)["scope"]), (0, True, "affected"))
    put(config, fair)
    said = refused(case, main, work, "a record from a map that the branch narrowed", "WORKTREE_MERGE_FULL_SUITE_STALE")
    case.check("the refusal names the test that did not run", TEST_B in said.all, said.short())

    said = case.bee(work, "test", "--affected", "--base", "main", "--json")
    case.same("the fair map finds the fault", (said.code, record(work)["green"]), (1, False))
    refused(case, main, work, "a red record", "WORKTREE_MERGE_FULL_SUITE_RED")
    put(work / "k7/b.txt", "good and repaired\n")
    case.commit(work, "Repair b")
    refused(case, main, work, "a record of an older commit", "WORKTREE_MERGE_FULL_SUITE_")
    case.need(case.bee(work, "test", "--affected", "--base", "main", "--json"), "run the fair tests")
    lands(case, main, work, "a fair green record")
    case.same("and main has the repaired file", (main / "k7/b.txt").read_text(), "good and repaired\n")


def committed_map(case):
    main, work = feature(case, "map")
    config = json.loads((work / ".bee/config.json").read_text(encoding="utf-8"))
    config["test_impact"]["rules"][0]["commands"] = ["true"]
    put(work / ".bee/config.json", json.dumps(config, indent=2))
    late = case.commit(work, "Narrow the map")
    put(work / "k7/b.txt", "bad\n")
    case.commit(work, "Add b")
    said = case.bee(work, "test", "--affected", "--base", late, "--json")
    case.same("a base after the narrowed map gives a green record", (said.code, record(work)["green"], record(work)["scope"]), (0, True, "affected"))
    refused(case, main, work, "a record that starts after the narrowed map", "WORKTREE_MERGE_FULL_SUITE_STALE")
    case.need(case.bee(work, "test", "--affected", "--base", "main", "--json"), "run the tests")
    case.same("a branch that commits a narrower map gets the full suite", (record(work)["scope"], [c["command"] for c in record(work)["commands"]]), ("full", [SUITE]))
    lands(case, main, work, "a green record of the full suite")


play(
    __file__,
    "bee test records red as red and names what it ran, and a change cannot make its own proof smaller",
    keep_the_record, outcomes, no_suite, selection, quiet, deep_check, own_proof, committed_map,
)
