#!/usr/bin/env python3
import json

from K1_sandbox import main


def visit(case, tree, session):
    body = {"hook_event_name": "SessionStart", "session_id": session, "cwd": str(tree), "source": "startup"}
    case.do([case.bee, "hook", "session-init"], tree, stdin=json.dumps(body), session=session)


def verdicts(case, root, *more):
    answer = case.cli(root, "worktree", "prune", "--json", *more).json
    return {row["id"]: row for row in answer.get("worktrees", [])}


def branches(case, root):
    return case.git(root, "for-each-ref", "--format=%(refname:short)", "refs/heads").splitlines()


def spared(case, kind, rows, tree, name, word, file=None, body=None):
    row = rows.get(tree.name, {})
    good = tree.is_dir() and row.get("removed") is False and word in row.get("reason", "")
    if file:
        good = good and (tree / file).is_file() and (tree / file).read_text() == body
    case.check("refused", f"{kind}: {name}", good, f"the worktree and its files stay: {word}", row or f"folder there: {tree.is_dir()}")


def release(case, session):
    case.cli(case.project, "state", "session", "release", "--session-id", session, "--json", session=None)


def swept(case, root):
    return verdicts(case, root, "--older-than-days", "0")


def kept(case, root, tree, name, word, file=None, body=None):
    spared(case, "prune", swept(case, root), tree, name, word, file, body)
    case.state(f"the branch stays: {name}", f"wt/{tree.name.split('--wt--')[1]}" in branches(case, root))


def finished(case, root, tree):
    dead = case.worktree("k3-dead")
    visit(case, tree, "k3-live")
    young = verdicts(case, root)
    spared(case, "prune", young, dead, "a commit younger than the age limit", "younger than the age threshold")
    dry = verdicts(case, root, "--older-than-days", "0", "--dry-run")
    spared(case, "prune --dry-run", dry, dead, "a finished worktree", "is merged into the resolved base")
    case.state("the dry run names the finished worktree", dry.get(dead.name, {}).get("verdict") == "dead", dry.get(dead.name))
    rows = swept(case, root)
    spared(case, "prune", rows, tree, "a live session", "session k3-live names this workspace")
    case.state("the branch stays: a live session", "wt/k3-tree" in branches(case, root))
    gone = not dead.exists() and "wt/k3-dead" not in branches(case, root)
    case.check("allowed", "prune: a finished worktree goes", gone, "folder and branch gone", rows.get(dead.name))
    release(case, "k3-live")


def prune(case, root, tree):
    finished(case, root, tree)
    fresh = case.write(tree, "src/k3-unsaved.txt", "unsaved work\n")
    kept(case, root, tree, "a new file", "has tracked-modified or untracked files", "src/k3-unsaved.txt", "unsaved work\n")
    fresh.unlink()
    before = (tree / "README.md").read_bytes()
    case.write(tree, "README.md", "an unsaved edit\n")
    kept(case, root, tree, "an unsaved edit", "has tracked-modified or untracked files", "README.md", "an unsaved edit\n")
    case.write(tree, "README.md", before)
    staged = case.write(tree, "src/k3-staged.txt", "staged work\n")
    case.git(tree, "add", "src/k3-staged.txt")
    kept(case, root, tree, "a staged file", "has tracked-modified or untracked files", "src/k3-staged.txt", "staged work\n")
    case.git(tree, "rm", "-q", "--cached", "src/k3-staged.txt")
    staged.unlink()
    case.git(tree, "bisect", "start")
    kept(case, root, tree, "a git operation in progress", "an interrupted git operation")
    case.git(tree, "bisect", "reset")
    case.git(tree, "checkout", "-q", "--detach")
    loose = case.commit(tree, "src/k3-loose.txt", "work on no branch\n")
    kept(case, root, tree, "a commit on no branch", "is on a detached HEAD", "src/k3-loose.txt", "work on no branch\n")
    case.git(tree, "checkout", "-q", "wt/k3-tree")
    case.git(tree, "merge", "-q", "--ff-only", loose)
    case.commit(tree, "src/k3-unmerged.txt", "work that is not in main\n")
    kept(case, root, tree, "a commit that is not in main", "is not provably merged", "src/k3-unmerged.txt", "work that is not in main\n")


def merge(case, root, tree, *more):
    return case.try_cli(root, "worktree", "merge", "--id", tree.name, "--detached", "--json", *more)


def note(case, root, tree):
    plain = merge(case, root, tree)
    case.state("a merge with no cleanup keeps the worktree", plain.json.get("merged") is True and tree.is_dir(), plain.text)
    case.cli(tree, "capture", "add", "--outcome", "a note of k3 that is not in main", "--area", "core", "--lane", "small", "--json")
    kept(case, root, tree, "a note that only this worktree has", "pending capture stub")


def cleanup(case, root, tree):
    case.commit(tree, "src/k3-done.txt", "done\n")
    result = merge(case, root, tree, "--cleanup")
    good = result.json.get("merged") is True and not tree.exists() and (root / "src/k3-done.txt").is_file()
    case.check("allowed", "cleanup: a merged worktree goes and its work is in main", good, "merged and removed", result.text)

    busy = case.worktree("k3-busy")
    case.commit(busy, "src/k3-busy.txt", "busy\n")
    unsaved = case.write(busy, "src/k3-unsaved.txt", "unsaved work\n")
    result = merge(case, root, busy, "--cleanup")
    good = busy.is_dir() and unsaved.read_text() == "unsaved work\n" and result.code != 0
    case.check("refused", "cleanup: unsaved work", good, "refused and not removed", result.text)
    unsaved.unlink()

    visit(case, busy, "k3-busy")
    result = merge(case, root, busy, "--cleanup")
    good = result.json.get("merged") is True and busy.is_dir() and "WORKTREE_MERGE_CLEANUP_LIVE_SESSION" in result.text
    case.check("refused", "cleanup: a live session", good, "merged and not removed", result.text)
    case.state("the branch of the live session stays", "wt/k3-busy" in branches(case, root))
    release(case, "k3-busy")

    case.commit(busy, "src/k3-waiting.txt", "waiting\n")
    case.set("uat_stop", "close")
    case.start("k3-busy")
    result = merge(case, root, busy, "--cleanup")
    good = busy.is_dir() and "wt/k3-busy" in branches(case, root)
    case.check("refused", "cleanup: the user has not accepted the work", good, "not removed", result.text)
    case.end("k3-busy")
    return busy


def scratch(case, root):
    feature = "k3-scratch"
    case.features.append(feature)
    case.cli(root, "state", "start-feature", "--feature", feature, "--mode", "standard", "--as-lane", "--json")
    notes = case.write(root, f".bee/tmp/{feature}/notes.txt", "scratch of work that goes on\n")
    sweep = ("tmp", "sweep", "--before", "2000-01-01T00:00:00.000Z", "--json")
    said = case.cli(root, *sweep)
    case.check("refused", "tmp sweep: the scratch of a feature in work", notes.is_file(), "the file stays", said.text.strip()[:300])
    case.write(root, f".bee/tmp/{feature}/notes.txt", "scratch of work that has ended\n")
    case.cli(root, "state", "set", "--lane", feature, "--owner", "exploring", "--phase", "idle", "--json")
    said = case.cli(root, *sweep)
    case.check("allowed", "tmp sweep: the scratch of a feature that has ended goes", not notes.parent.exists(), "the folder is gone", said.text.strip()[:300])
    case.end(feature)


def journey(case):
    root = case.project
    case.set("commands.test", "none")
    case.set("uat_stop", "off")
    case.save("no test command and no stop")
    tree = case.worktree("k3-tree")
    prune(case, root, tree)
    note(case, root, tree)
    case.prune(cleanup(case, root, tree))
    scratch(case, root)


main("prune and cleanup remove a finished worktree only; a live or dirty one stays with its files", journey, need=("refused", "allowed", "state"))
