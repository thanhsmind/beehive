#!/usr/bin/env python3
import hashlib
import json
import os

from K1_sandbox import main

SUITE = "test -f src/a.txt && test ! -f src/k2-red.txt"
OWN = (".git", ".bee", ".claude", ".codex", ".agents", ".pi")


def files(root):
    found = {}
    for folder, names, inside in os.walk(root):
        if folder == str(root):
            names[:] = [name for name in names if name not in OWN]
        for name in inside:
            if name == ".git":
                continue
            path = os.path.join(folder, name)
            with open(path, "rb") as body:
                found[os.path.relpath(path, root)] = (hashlib.sha256(body.read()).hexdigest(), os.access(path, os.X_OK))
    return found


def picture(case, root, tree):
    return {
        "main head": case.git(root, "rev-parse", "main"),
        "branch head": case.git(root, "rev-parse", f"refs/heads/{case.git(tree, 'branch', '--show-current')}"),
        "main status": case.git(root, "status", "--porcelain"),
        "worktree status": case.git(tree, "status", "--porcelain"),
        "main files": files(root),
        "worktree files": files(tree),
    }


def merge(case, root, tree, *more):
    return case.try_cli(root, "worktree", "merge", "--id", tree.name, "--detached", "--json", *more)


def save_store(case, root):
    case.save("save the store")


def stopped(case, root, tree, name, word):
    save_store(case, root)
    before = picture(case, root, tree)
    result = merge(case, root, tree)
    good = result.code != 0 and word in result.text
    case.check("refused", name, good, f"a refusal with {word}", f"exit {result.code}: {result.text.strip()[:300]}")
    after = picture(case, root, tree)
    moved = [part for part in before if before[part] != after[part]]
    case.state(f"{name}: main does not move and no file is lost", not moved, f"changed: {moved}")


def landed(case, root, tree, name):
    result = merge(case, root, tree)
    good = result.code == 0 and result.json.get("merged") is True
    return case.check("allowed", name, good, "merged", f"exit {result.code}: {result.text.strip()[:300]}")


def green(case, tree):
    case.cli(tree, "test")


def test_record(case, root, tree):
    case.commit(tree, "src/k2-b.txt", "b\n")
    stopped(case, root, tree, "no test record", "WORKTREE_MERGE_FULL_SUITE_MISSING")
    case.commit(tree, "src/k2-red.txt", "red\n")
    red = case.try_cli(tree, "test")
    case.state("bee test is red on red code", red.code != 0, red.text)
    stopped(case, root, tree, "a red test record", "WORKTREE_MERGE_FULL_SUITE_RED")
    case.git(tree, "rm", "-q", "src/k2-red.txt")
    case.git(tree, "commit", "-q", "-m", "repair")
    green(case, tree)
    case.commit(tree, "src/k2-c.txt", "c\n")
    stopped(case, root, tree, "a test record older than the code", "WORKTREE_MERGE_FULL_SUITE_STALE")
    green(case, tree)
    landed(case, root, tree, "a green and fresh test record")


def from_inside(case, root):
    papers = case.worktree("k2-papers")
    grants = case.cli(root, "worktree", "list", "--json").json.get("grants", {})
    case.state("the new worktree has a grant", papers.name in grants, grants)
    leaving = case.try_cli(papers, "worktree", "exit", "--json")
    case.state("a session may leave the worktree", leaving.code == 0, leaving.text)
    case.commit(papers, "docs/history/k2-papers/notes.md", "notes\n")
    before = picture(case, root, papers)
    inside = case.try_cli(papers, "worktree", "merge", "--json")
    move = inside.json.get("sessionTransition", {}).get("operation")
    good = inside.code == 0 and move == "exit-worktree-before-merge"
    case.check("refused", "a merge from inside the worktree moves the session out first", good, "exit-worktree-before-merge", inside.text.strip()[:300])
    after = picture(case, root, papers)
    case.state("the merge from inside changes nothing", before == after, [part for part in before if before[part] != after[part]])
    landed(case, root, papers, "a change of documents with no test record")
    case.state("the document is in main", (root / "docs/history/k2-papers/notes.md").is_file())
    return papers


def exact_content(case, root, tree):
    case.commit(root, "src/k2-keep.txt", "keep\n")
    case.commit(root, "src/k2 old name.txt", "a file that gets a new name\n" * 20)
    case.commit(root, "src/k2-gone.txt", "gone\n")
    case.git(tree, "merge", "-q", "--ff-only", "main")
    raw = bytes(range(256)) * 40
    case.commit(tree, "src/k2-raw.bin", raw)
    case.commit(tree, "src/k2-ending.txt", "one\r\ntwo\r\nno last line end")
    case.commit(tree, "src/k2 tên đẹp.txt", "xin chào\n")
    case.commit(tree, "src/k2-empty.txt", "")
    case.write(tree, "src/k2-tool.sh", "#!/bin/sh\necho hi\n").chmod(0o755)
    case.git(tree, "mv", "src/k2 old name.txt", "src/k2 new name.txt")
    case.git(tree, "rm", "-q", "src/k2-gone.txt")
    case.git(tree, "add", "-A", "src")
    case.git(tree, "commit", "-q", "-m", "change many kinds of file")
    case.commit(root, "src/k2-meanwhile.txt", "main went on\n")
    case.write(root, "k2-notes-of-the-user.txt", "not in git\n")
    green(case, tree)
    want = {
        **files(tree),
        "src/k2-meanwhile.txt": files(root)["src/k2-meanwhile.txt"],
        "k2-notes-of-the-user.txt": files(root)["k2-notes-of-the-user.txt"],
    }
    if landed(case, root, tree, "a branch with many kinds of change"):
        have = files(root)
        odd = sorted(path for path in {*want, *have} if want.get(path) != have.get(path))
        case.state("main holds the exact files of both sides", not odd, f"different: {odd}")
        case.state("the bytes are the same", (root / "src/k2-raw.bin").read_bytes() == raw)
        dirt = case.git(root, "status", "--porcelain", "--", "src", "docs", "README.md")
        case.state("what landed is committed", not dirt, dirt)
        tip = case.git(root, "rev-parse", "refs/heads/wt/k2-code")
        inside = case.run(["git", "merge-base", "--is-ancestor", tip, "main"], root)
        case.state("the commits of the branch are in main", inside.code == 0, inside.text)
    (root / "k2-notes-of-the-user.txt").unlink()


def dirty_trees(case, root, tree):
    case.commit(root, "src/k2-line.txt", "a\n")
    case.git(tree, "merge", "-q", "--ff-only", "main")
    case.commit(tree, "src/k2-dirty.txt", "from the branch\n")
    green(case, tree)
    case.write(tree, "src/k2-unsaved.txt", "unsaved work\n")
    stopped(case, root, tree, "a new file in the worktree", "WORKTREE_MERGE_WORKTREE_DIRTY")
    (tree / "src/k2-unsaved.txt").unlink()
    case.write(tree, "src/k2-line.txt", "unsaved edit\n")
    stopped(case, root, tree, "an unsaved edit in the worktree", "WORKTREE_MERGE_WORKTREE_DIRTY")
    case.write(tree, "src/k2-line.txt", "a\n")
    case.write(root, "src/k2-line.txt", "unsaved edit in main\n")
    stopped(case, root, tree, "an unsaved edit in main", "WORKTREE_MERGE_MAIN_DIRTY")
    case.write(root, "src/k2-line.txt", "a\n")
    case.write(root, "src/k2-dirty.txt", "a file of the user\n")
    stopped(case, root, tree, "a file of the user in the way", "WORKTREE_MERGE_MAIN_DIRTY")
    (root / "src/k2-dirty.txt").unlink()
    landed(case, root, tree, "the same branch when both trees are clean")


def conflict(case, root, tree):
    case.commit(tree, "src/k2-line.txt", "the branch\n")
    case.commit(root, "src/k2-line.txt", "main\n")
    green(case, tree)
    stopped(case, root, tree, "both sides changed one line", "CONFLICT")
    case.git(tree, "merge", "-q", "-X", "ours", "-m", "settle the conflict", "main")


def unsaved_store(case, root, tree):
    case.commit(tree, "src/k2-store.txt", "store\n")
    green(case, tree)
    case.write(tree, "src/k2-unsaved.txt", "unsaved work\n")
    case.cli(root, "backlog", "add", "--type", "friction", "--title", "a row of k2", "--severity", "P3", "--layer", "core", "--json")
    case.state("the store of main has unsaved records", bool(case.git(root, "status", "--porcelain", "--", ".bee")))
    before, kept = case.git(root, "rev-parse", "main"), files(root)
    result = merge(case, root, tree)
    case.check("refused", "a refusal while the store is unsaved", result.code != 0, "a refusal", result.text.strip()[:300])
    moved = case.git(root, "diff", "--name-only", before, "main").splitlines()
    strange = [path for path in moved if not path.startswith(".bee/")]
    case.state("main takes at most a commit of the store", not strange and files(root) == kept, strange)
    (tree / "src/k2-unsaved.txt").unlink()
    landed(case, root, tree, "the branch after the conflict is settled")


def pending_gate(case, root):
    case.set("uat_stop", "merge")
    case.save("stop for the user before a merge")
    case.start("k2-gated")
    tree = case.worktree("k2-gated")
    case.commit(tree, "src/k2-gated.txt", "gated\n")
    green(case, tree)
    stopped(case, root, tree, "the user has not accepted the work", "UAT")
    case.cli(root, "gate", "--name", "uat", "--approved", "true", "--json")
    landed(case, root, tree, "the user has accepted the work")
    case.end("k2-gated")
    loose = case.worktree("k2-loose")
    case.commit(loose, "src/k2-loose.txt", "loose\n")
    green(case, loose)
    stopped(case, root, loose, "work with no lane waits for the user too", "UAT")
    case.start("k2-loose")
    case.cli(root, "gate", "--name", "uat", "--approved", "true", "--json")
    landed(case, root, loose, "the work has a lane now and the user has accepted it")
    case.end("k2-loose")
    case.set("uat_stop", "off")
    case.save("no stop for the user")
    return tree, loose


def open_objection(case, root):
    feature, cell = "k2-objection", "k2-objection-1"
    case.start(feature)
    tree = case.worktree(feature)
    case.cell(cell, feature)
    case.take(cell, "k2-w3")
    case.cli(
        root, "cells", "dissent", "--id", cell, "--reason", "this drops old rows", "--alternative", "keep the old rows",
        "--severity", "blocker", "--json",
    )
    case.commit(tree, "src/k2-objection.txt", "work\n")
    green(case, tree)
    stopped(case, root, tree, "the objection of a worker has no answer", "WORKTREE_MERGE_DISSENT_DEBT")
    case.cli(root, "cells", "dissent-verdict", "--id", cell, "--verdict", "reject", "--reason", "k2: the old rows are not used", "--json")
    landed(case, root, tree, "the objection has an answer")
    active = case.cli(root, "decisions", "active", "--all", "--json").json["decisions"]
    for one in [row["id"] for row in active if cell in json.dumps(row)]:
        case.cli(root, "decisions", "redact", "--id", one, "--reason", "the case ends", "--json")
    left = case.cli(root, "decisions", "active", "--all", "--json").out
    case.state("no decision of this case stays active", cell not in left, left)
    case.end(feature)
    return tree


def ready_to_close(case, root):
    case.planned("k2-close", "k2-note.md")
    evidence = case.write(case.out, "evidence.txt", "seen\n")
    sha = ""
    for number, command in ((1, "test -f k2-note.md"), (2, "grep -q note k2-note.md")):
        cell, worker = f"k2-close-{number}", f"k2-w{number}"
        case.cli(root, "cells", "add", "--stdin", "--json", stdin=case.fixture_cell(number, "k2-close", "k2-note.md"))
        case.take(cell, worker)
        sha = sha or case.commit(root, "k2-note.md", "a note\n")
        report = {
            "outcome": "note", "commit": sha, "files": ["k2-note.md"], "deviations": [],
            "tests": f"{command} — green:live — checked, evidence {evidence}",
        }
        capped = case.cap(cell, "k2-note.md", report)
        case.state(f"cell {number} is capped", capped.code == 0, capped.text)
    for kind in ("leader-check-deferral", "capture-deferral"):
        case.cli(root, "audit", "log", "--kind", kind, "--feature", "k2-close", "--note", "the case", "--json")
    case.cli(root, "mailbox", "reflect", "--no-mistakes", "--json")
    doors = case.try_cli(root, "close", "--feature", "k2-close", "--dry-run", "--json")
    blocked = [door for door in doors.json.get("doors", [{"blocking": "no doors"}]) if door.get("blocking")]
    case.check("allowed", "a finished feature may close", doors.code == 0 and not blocked, "no door blocks", blocked or doors.text[:300])
    case.end("k2-close")


def journey(case):
    root = case.project
    case.set("commands.test", SUITE)
    case.save("name the test command")
    tree = case.worktree("k2-code")
    test_record(case, root, tree)
    papers = from_inside(case, root)
    exact_content(case, root, tree)
    dirty_trees(case, root, tree)
    conflict(case, root, tree)
    unsaved_store(case, root, tree)
    gated, loose = pending_gate(case, root)
    objection = open_objection(case, root)
    ready_to_close(case, root)
    case.prune(tree, papers, gated, loose, objection)


main("a merge lands the exact content; a refused merge moves nothing and loses nothing", journey, need=("refused", "allowed", "state"))
