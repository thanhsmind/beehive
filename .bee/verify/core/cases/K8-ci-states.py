#!/usr/bin/env python3
import json
import os
import sys

sys.dont_write_bytecode = True

from K5_shared import play, put, tool, tree

WORK = "sample--wt--demo"
OTHER = "0" * 40
FAKE_GH = """#!/bin/sh
echo "$*" >> "$GH_STATE/calls.log"
if [ -f "$GH_STATE/broken" ]; then
  echo "gh: To get started with GitHub CLI, please run: gh auth login" >&2
  exit 4
fi
case "$1 $2" in
  "run list") cat "$GH_STATE/runs.json" ;;
  *) echo "fake gh: only 'run list' exists here" >&2; exit 1 ;;
esac
"""


def run(name, sha, conclusion, number, status="completed"):
    return {"name": name, "headSha": sha, "status": status, "conclusion": conclusion, "databaseId": number, "event": "push"}


class Hub:
    def __init__(self, case):
        self.case, self.state, self.bin = case, case.work / "gh", case.work / "gh-bin"
        tool(self.bin / "gh", FAKE_GH)
        self.says([])
        self.extra = {"PATH": f"{self.bin}{os.pathsep}{os.environ['PATH']}", "GH_STATE": str(self.state)}

    def says(self, runs):
        put(self.state / "runs.json", runs if isinstance(runs, str) else json.dumps(runs))

    def breaks(self, broken):
        if broken:
            put(self.state / "broken", "")
        else:
            (self.state / "broken").unlink(missing_ok=True)

    def calls(self):
        path = self.state / "calls.log"
        return path.read_text(encoding="utf-8") if path.exists() else ""


def states(sha):
    good = run("Windows", sha, "success", 3)
    rows = {
        "both green": ([run("CI", sha, "success", 2), good], 0, "green"),
        "a sha in capital letters": ([run("CI", sha.upper(), "success", 2), good], 0, "green"),
        "a red run before a green one": ([run("CI", sha, "failure", 1), run("CI", sha, "success", 2), good], 0, "green"),
        "a green run before a red one": ([run("CI", sha, "success", 1), run("CI", sha, "failure", 2), good], 1, "red"),
        "a green run before one that still runs": ([run("CI", sha, "success", 1), run("CI", sha, "", 2, "in_progress"), good], 3, "pending"),
        "a newer green run of another commit": ([run("CI", OTHER, "success", 9), run("CI", sha, "failure", 2), good], 1, "red"),
        "a green run of another commit only": ([run("CI", OTHER, "success", 9), good], 1, "wrong_sha"),
        "a green run with no commit": ([run("CI", "", "success", 9), good], 1, "wrong_sha"),
        "a green run of a workflow with another name": ([run("CI extra", sha, "success", 9), good], 1, "missing"),
    }
    for conclusion in ("timed_out", "startup_failure", "action_required", "skipped", "neutral", "stale", ""):
        rows[f"a finished run with the conclusion '{conclusion}'"] = ([run("CI", sha, conclusion, 2), good], 1, "red")
    for status in ("queued", "waiting", "requested", "pending"):
        rows[f"a run that is {status}"] = ([run("CI", sha, "", 2, status), good], 3, "pending")
    return rows


def check_verb(case):
    hub = Hub(case)
    root = case.project("check")
    sha = case.git(root, "rev-parse", "HEAD")
    words = {0: "pass", 1: "fail", 3: "pending"}

    def ask(*more):
        return case.bee(root, "ci", "check", "--sha", sha, "--json", *more, extra=hub.extra)

    for label, (runs, code, verdict) in states(sha).items():
        hub.says(runs)
        said = ask()
        case.same(f"{label}: the exit code", said.code, code)
        report = said.json()
        case.same(f"{label}: the verdict", report.get("verdict"), words[code])
        case.same(f"{label}: the line of CI", {r["name"]: r["verdict"] for r in report["workflows"]}, {"CI": verdict, "Windows": "green"})
    case.check("gh is asked for this exact commit", f"--commit {sha}" in hub.calls(), hub.calls()[:200])
    hub.says([run("CI", sha, "failure", 2), run("Windows", sha, "", 3, "in_progress")])
    case.same("a red run beside one that still runs is a fail", ask().code, 1)

    hub.says([run("CI", sha, "success", 2), run("Lint", sha, "success", 4)])
    case.same("only the named workflows count", (ask("--required", "CI,Lint").code, ask().code), (0, 1))
    case.need(case.bee(root, "config", "set", "--key", "ci.required_workflows", "--value", '["CI","Lint"]', "--json"), "name the workflows")
    case.same("the config names the workflows", ask().code, 0)

    for label, text in {"text that is not JSON": "<html>", "an object": "{}", "nothing": "", "a row with no name": '[{"status":"completed"}]'}.items():
        hub.says(text)
        said = ask()
        case.check(f"gh gives {label}: there is no verdict", said.code == 2 and "verdict" not in said.json() and said.json().get("error"), said.short())
    hub.says([run("CI", sha, "success", 2), run("Lint", sha, "success", 4)])
    hub.breaks(True)
    said = ask()
    case.check("gh is not logged in: there is no verdict and the reason is told", said.code == 2 and "gh auth login" in said.json().get("error", ""), said.short())


def merge_door(case):
    hub = Hub(case)
    rows = (
        ("enforce", "green", True), ("enforce", "red", False), ("enforce", "timed_out", False), ("enforce", "running", False),
        ("enforce", "other", False), ("enforce", "none", False), ("enforce", "broken", False),
        ("observe", "red", True), ("observe", "broken", True), ("off", "red", True), ("wrong-word", "green", False),
    )
    for number, (mode, state, lands) in enumerate(rows):
        label = f"merge mode {mode} with CI {state}"
        main = case.project(f"door-{number}/sample", config={"commands.test": "none", "uat_stop": "off"})
        config = json.loads((main / ".bee/config.json").read_text(encoding="utf-8"))
        config["ci"] = {"merge_mode": mode}
        put(main / ".bee/config.json", json.dumps(config, indent=2))
        case.commit(main, "Set the merge mode")
        case.need(case.bee(main, "worktree", "new", "--feature", "demo", "--json"), "make a worktree")
        work = main.parent / WORK
        put(work / "src/b.txt", "b\n")
        head = case.commit(work, "Add b")
        good = run("Windows", head, "success", 3)
        hub.breaks(state == "broken")
        hub.says({
            "green": [run("CI", head, "success", 2), good], "red": [run("CI", head, "failure", 2), good],
            "timed_out": [run("CI", head, "timed_out", 2), good], "running": [run("CI", head, "", 2, "in_progress"), good],
            "other": [run("CI", OTHER, "success", 2), good], "none": [], "broken": [],
        }[state])
        asked = len(hub.calls())
        before, old = tree(main, (".bee",)), case.git(main, "rev-parse", "HEAD")
        said = case.bee(main, "worktree", "merge", "--id", WORK, "--detached", "--no-cleanup", "--json", extra=hub.extra)
        if lands:
            case.check(f"{label}: the merge lands", said.code == 0 and (main / "src/b.txt").exists(), said.short())
        else:
            case.check(f"{label}: the merge is refused", said.code != 0, said.short())
            case.same(f"{label}: main does not move", (case.git(main, "rev-parse", "HEAD"), tree(main, (".bee",))), (old, before))
            case.check(f"{label}: the work is still in its worktree", (work / "src/b.txt").exists() and case.git(work, "rev-parse", "HEAD") == head)
        if mode == "enforce" and not lands:
            case.check(f"{label}: the refusal names the commit", "WORKTREE_MERGE_CI_" in said.all and head in said.all, said.short())
        if mode == "observe":
            audit = (main / ".bee/audit.jsonl").read_text(encoding="utf-8")
            case.check(f"{label}: the audit log keeps the state", f"ci observe: {'fail' if state == 'red' else 'unknown'} for {head}" in audit, audit[-300:])
        if mode == "off":
            case.same(f"{label}: gh is not asked", len(hub.calls()), asked)


play(
    __file__,
    "only a finished, successful, newest run of each required workflow on the exact commit is a pass; "
    "each other state, or no answer from gh, is not, and an enforced merge then changes nothing",
    check_verb, merge_door,
)
