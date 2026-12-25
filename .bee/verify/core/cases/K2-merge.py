#!/usr/bin/env python3
import hashlib
import os

from K1_sandbox import main

SUITE = "test -f src/a.txt && test ! -f src/red.txt"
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
    case.git(root, "add", "-A", ".bee")
    case.run(["git", "commit", "-q", "-m", "save the store", "--", ".bee"], root)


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


def test_record(case, root):
    tree = case.worktree(root, "record")
    case.commit(tree, "src/b.txt", "b\n")
    stopped(case, root, tree, "no test record", "WORKTREE_MERGE_FULL_SUITE_MISSING")
    case.commit(tree, "src/red.txt", "red\n")
    red = case.try_cli(tree, "test")
    case.state("bee test is red on red code", red.code != 0, red.text)
    stopped(case, root, tree, "a red test record", "WORKTREE_MERGE_FULL_SUITE_RED")
    case.git(tree, "rm", "-q", "src/red.txt")
    case.git(tree, "commit", "-q", "-m", "repair")
    green(case, tree)
    case.commit(tree, "src/c.txt", "c\n")
    stopped(case, root, tree, "a test record older than the code", "WORKTREE_MERGE_FULL_SUITE_STALE")
    green(case, tree)
    landed(case, root, tree, "a green and fresh test record")
    papers = case.worktree(root, "papers")
    case.commit(papers, "docs/history/papers/notes.md", "notes\n")
    landed(case, root, papers, "a change of documents with no test record")


def exact_content(case, root):
    case.commit(root, "src/keep.txt", "keep\n")
    case.commit(root, "src/old name.txt", "a file that gets a new name\n" * 20)
    case.commit(root, "src/gone.txt", "gone\n")
    tree = case.worktree(root, "content")
    raw = bytes(range(256)) * 40
    case.commit(tree, "src/raw.bin", raw)
    case.commit(tree, "src/ending.txt", "one\r\ntwo\r\nno last line end")
    case.commit(tree, "src/tên đẹp.txt", "xin chào\n")
    case.commit(tree, "src/empty.txt", "")
    case.write(tree, "src/tool.sh", "#!/bin/sh\necho hi\n").chmod(0o755)
    case.git(tree, "mv", "src/old name.txt", "src/new name.txt")
    case.git(tree, "rm", "-q", "src/gone.txt")
    case.git(tree, "add", "-A", "src")
    case.git(tree, "commit", "-q", "-m", "change many kinds of file")
    case.commit(root, "src/meanwhile.txt", "main went on\n")
    case.write(root, "notes-of-the-user.txt", "not in git\n")
    green(case, tree)
    want = {
        **files(tree),
        "src/meanwhile.txt": files(root)["src/meanwhile.txt"],
        "notes-of-the-user.txt": files(root)["notes-of-the-user.txt"],
    }
    if landed(case, root, tree, "a branch with many kinds of change"):
        have = files(root)
        odd = sorted(path for path in {*want, *have} if want.get(path) != have.get(path))
        case.state("main holds the exact files of both sides", not odd, f"different: {odd}")
        case.state("the bytes are the same", (root / "src/raw.bin").read_bytes() == raw)
        dirt = case.git(root, "status", "--porcelain", "--", "src", "docs", "README.md")
        case.state("what landed is committed", not dirt, dirt)
        tip = case.git(root, "rev-parse", "refs/heads/wt/content")
        inside = case.run(["git", "merge-base", "--is-ancestor", tip, "main"], root)
        case.state("the commits of the branch are in main", inside.code == 0, inside.text)
    (root / "notes-of-the-user.txt").unlink()


def dirty_trees(case, root):
    tree = case.worktree(root, "dirty")
    case.commit(tree, "src/dirty.txt", "from the branch\n")
    green(case, tree)
    case.write(tree, "src/unsaved.txt", "unsaved work\n")
    stopped(case, root, tree, "a new file in the worktree", "WORKTREE_MERGE_WORKTREE_DIRTY")
    (tree / "src/unsaved.txt").unlink()
    case.write(tree, "src/a.txt", "unsaved edit\n")
    stopped(case, root, tree, "an unsaved edit in the worktree", "WORKTREE_MERGE_WORKTREE_DIRTY")
    case.git(tree, "checkout", "--", "src/a.txt")
    case.write(root, "src/a.txt", "unsaved edit in main\n")
    stopped(case, root, tree, "an unsaved edit in main", "WORKTREE_MERGE_MAIN_DIRTY")
    case.git(root, "checkout", "--", "src/a.txt")
    case.write(root, "src/dirty.txt", "a file of the user\n")
    stopped(case, root, tree, "a file of the user in the way", "WORKTREE_MERGE_MAIN_DIRTY")
    (root / "src/dirty.txt").unlink()
    landed(case, root, tree, "the same branch when both trees are clean")


def conflict(case, root):
    tree = case.worktree(root, "conflict")
    case.commit(tree, "src/a.txt", "the branch\n")
    case.commit(root, "src/a.txt", "main\n")
    green(case, tree)
    stopped(case, root, tree, "both sides changed one line", "CONFLICT")


def unsaved_store(case, root):
    tree = case.worktree(root, "store")
    case.commit(tree, "src/store.txt", "store\n")
    green(case, tree)
    case.write(tree, "src/unsaved.txt", "unsaved work\n")
    case.cli(root, "backlog", "add", "--type", "friction", "--title", "a row", "--severity", "P3", "--layer", "core", "--json")
    case.state("the store of main has unsaved records", bool(case.git(root, "status", "--porcelain", "--", ".bee")))
    before, kept = case.git(root, "rev-parse", "main"), files(root)
    result = merge(case, root, tree)
    case.check("refused", "a refusal while the store is unsaved", result.code != 0, "a refusal", result.text.strip()[:300])
    moved = case.git(root, "diff", "--name-only", before, "main").splitlines()
    strange = [path for path in moved if not path.startswith(".bee/")]
    case.state("main takes at most a commit of the store", not strange and files(root) == kept, strange)


def pending_gate(case, root):
    case.cli(root, "config", "set", "--key", "uat_stop", "--value", "merge", "--json")
    case.git(root, "commit", "-q", "-am", "stop for the user before a merge")
    case.start(root, "gated")
    tree = case.worktree(root, "gated")
    case.commit(tree, "src/gated.txt", "gated\n")
    green(case, tree)
    stopped(case, root, tree, "the user has not accepted the work", "UAT")
    case.cli(root, "gate", "--name", "uat", "--approved", "true", "--json")
    landed(case, root, tree, "the user has accepted the work")


def journey(case):
    root = case.project(config={"commands.test": SUITE})
    test_record(case, root)
    exact_content(case, root)
    dirty_trees(case, root)
    conflict(case, root)
    unsaved_store(case, root)
    pending_gate(case, root)


main("a merge lands the exact content; a refused merge moves nothing and loses nothing", journey, need=("refused", "allowed", "state"))
