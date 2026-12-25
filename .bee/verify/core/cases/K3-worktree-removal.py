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


def spared(case, kind, rows, tree, name, file=None, body=None):
    row = rows.get(tree.name, {})
    good = tree.is_dir() and not row.get("removed")
    if file:
        good = good and (tree / file).is_file() and (tree / file).read_text() == body
    case.check("refused", f"{kind}: {name}", good, "the worktree and its files stay", row or f"folder there: {tree.is_dir()}")


def prune(case, root):
    dead = case.worktree(root, "dead")
    alive = case.worktree(root, "alive")
    visit(case, alive, "live-session")
    fresh = case.worktree(root, "fresh")
    case.write(fresh, "src/unsaved.txt", "unsaved work\n")
    edited = case.worktree(root, "edited")
    case.write(edited, "src/a.txt", "an unsaved edit\n")
    staged = case.worktree(root, "staged")
    case.write(staged, "src/staged.txt", "staged work\n")
    case.git(staged, "add", "src/staged.txt")
    unmerged = case.worktree(root, "unmerged")
    case.commit(unmerged, "src/unmerged.txt", "work that is not in main\n")
    loose = case.worktree(root, "loose")
    case.git(loose, "checkout", "-q", "--detach")
    case.commit(loose, "src/loose.txt", "work on no branch\n")
    halted = case.worktree(root, "halted")
    case.git(halted, "bisect", "start")
    noted = case.worktree(root, "noted")
    case.cli(noted, "capture", "add", "--outcome", "a note that is not in main", "--area", "core", "--lane", "small", "--json")
    kept = [
        (alive, "a live session", None, None),
        (fresh, "a new file", "src/unsaved.txt", "unsaved work\n"),
        (edited, "an unsaved edit", "src/a.txt", "an unsaved edit\n"),
        (staged, "a staged file", "src/staged.txt", "staged work\n"),
        (unmerged, "a commit that is not in main", "src/unmerged.txt", "work that is not in main\n"),
        (loose, "a commit on no branch", "src/loose.txt", "work on no branch\n"),
        (halted, "a git operation in progress", None, None),
        (noted, "a note that only this worktree has", None, None),
    ]
    young = verdicts(case, root)
    spared(case, "prune", young, dead, "a commit younger than the age limit")
    dry = verdicts(case, root, "--older-than-days", "0", "--dry-run")
    spared(case, "prune --dry-run", dry, dead, "a finished worktree")
    case.state("the dry run names the finished worktree", dry.get(dead.name, {}).get("verdict") == "dead", dry.get(dead.name))
    rows = verdicts(case, root, "--older-than-days", "0")
    for tree, name, file, body in kept:
        spared(case, "prune", rows, tree, name, file, body)
        case.state(f"the branch stays: {name}", f"wt/{tree.name.split('--wt--')[1]}" in branches(case, root))
    gone = not dead.exists() and "wt/dead" not in branches(case, root)
    case.check("allowed", "prune: a finished worktree goes", gone, "folder and branch gone", rows.get(dead.name))


def merge(case, root, tree):
    return case.try_cli(root, "worktree", "merge", "--id", tree.name, "--detached", "--cleanup", "--json")


def cleanup(case, root):
    case.cli(root, "config", "set", "--key", "uat_stop", "--value", "off", "--json")
    done = case.worktree(root, "done")
    case.commit(done, "src/done.txt", "done\n")
    result = merge(case, root, done)
    good = result.json.get("merged") is True and not done.exists() and (root / "src/done.txt").is_file()
    case.check("allowed", "cleanup: a merged worktree goes and its work is in main", good, "merged and removed", result.text)

    busy = case.worktree(root, "busy")
    case.commit(busy, "src/busy.txt", "busy\n")
    visit(case, busy, "busy-session")
    result = merge(case, root, busy)
    good = result.json.get("merged") is True and busy.is_dir() and "WORKTREE_MERGE_CLEANUP_LIVE_SESSION" in result.text
    case.check("refused", "cleanup: a live session", good, "merged and not removed", result.text)
    case.state("the branch of the live session stays", "wt/busy" in branches(case, root))

    dirty = case.worktree(root, "messy")
    case.commit(dirty, "src/messy.txt", "messy\n")
    case.write(dirty, "src/unsaved.txt", "unsaved work\n")
    result = merge(case, root, dirty)
    good = dirty.is_dir() and (dirty / "src/unsaved.txt").read_text() == "unsaved work\n" and result.code != 0
    case.check("refused", "cleanup: unsaved work", good, "refused and not removed", result.text)

    waiting = case.worktree(root, "waiting")
    case.commit(waiting, "src/waiting.txt", "waiting\n")
    case.cli(root, "config", "set", "--key", "uat_stop", "--value", "close", "--json")
    case.start(root, "waiting")
    result = merge(case, root, waiting)
    good = waiting.is_dir() and "wt/waiting" in branches(case, root)
    case.check("refused", "cleanup: the user has not accepted the work", good, "not removed", result.text)


def journey(case):
    root = case.project(config={"commands.test": "none"})
    prune(case, root)
    cleanup(case, root)


main("prune and cleanup remove a finished worktree only; a live or dirty one stays with its files", journey, need=("refused", "allowed", "state"))
