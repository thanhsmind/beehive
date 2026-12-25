#!/usr/bin/env python3
import json
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "cases"))
sys.dont_write_bytecode = True

from K5_host import LINUX, Host, prepare
from K5_shared import moved, play, put, tree

REASON = "a first install needs a folder that never had bee, and the shared project has bee before the first case"
MINE = {
    "AGENTS.md": "# My rules\n\nKeep this line \u2014 na\u00efve.",
    "CLAUDE.md": "my own notes\n",
    ".gitignore": "node_modules\n",
    ".claude/skills/mine/SKILL.md": "a skill of the user\n",
    ".codex/skills/other/SKILL.md": "another skill of the user\n",
    "docs/guide.md": "the guide of the user\n",
    "app/main.py": "print('hello')\n",
    "README.md": "# sample\n",
}
SETTINGS = {
    "model": "opus",
    "permissions": {"allow": ["Bash(ls)"], "defaultMode": "plan"},
    "hooks": {"PreToolUse": [{"matcher": "Bash", "hooks": [{"type": "command", "command": "echo mine"}]}]},
    "statusLine": {"type": "command", "command": "echo my-line"},
}
GROWS = ("AGENTS.md", "CLAUDE.md", ".gitignore")


def text(path):
    return path.read_bytes().decode("utf-8")


def contains(have, want):
    if isinstance(want, dict):
        return isinstance(have, dict) and all(k in have and contains(have[k], v) for k, v in want.items())
    if isinstance(want, list):
        return isinstance(have, list) and all(any(contains(h, w) for h in have) for w in want)
    return have == want


def first_onboard(case):
    source = case.light_source("this-release")
    root = case.work / "first-project"
    root.mkdir()
    case.git(root, "init", "-q", "--template=", "-b", "main")
    for name, body in {**MINE, ".claude/settings.json": json.dumps(SETTINGS)}.items():
        put(root / name, body)
    case.commit(root, "seed")

    def onboard(*more):
        return case.bee(source, "onboard", "--repo-root", root, "--json", *more)

    before = tree(root)
    plan = onboard("--repo-hooks")
    case.same("a run with no --apply plans changes", plan.json().get("status"), "changes_needed")
    case.same("a run with no --apply writes nothing", moved(before, tree(root)), [])

    done = case.need(onboard("--apply", "--repo-hooks"), "the first onboard").json()
    case.same("the first onboard applies", (done.get("status"), done.get("recheck")), ("applied", "up_to_date"))
    after = tree(root)
    touched = [p for p in moved(before, after) if p in before]
    case.same("only the four shared files of the user change", touched, sorted([*GROWS, ".claude/settings.json"]))
    for name in GROWS:
        now = text(root / name)
        case.check(f"{name} still starts with the bytes of the user", now.startswith(MINE[name]), now[:200])
        case.check(f"{name} gained the text of bee", len(now) > len(MINE[name]) + 20, now[:200])
    settings = json.loads(text(root / ".claude/settings.json"))
    case.check("each setting of the user is still there", contains(settings, SETTINGS), json.dumps(settings)[:400])
    case.check("the guard hook of bee is wired beside it", "hook write-guard" in json.dumps(settings), "no write-guard")
    case.check("bee is installed", (root / ".bee/onboarding.json").is_file() and (root / ".claude/skills/bee-hive/SKILL.md").is_file())

    again = case.need(onboard("--apply", "--repo-hooks"), "the second onboard").json()
    case.same("the second onboard applies nothing", (again.get("applied"), again.get("recheck")), ([], "up_to_date"))
    case.same("the second onboard changes no file", moved(after, tree(root)), [])


def first_install(case):
    prepare(case)
    host = Host(case, "first-install", LINUX, case.work / "first-folder")
    put(host.target / "keep.txt", "mine\n")
    put(host.target / "AGENTS.md", "# My rules\n")
    host.publish_link(host.asset, case.work / "good-bee")
    good = (case.work / "good-bee").read_bytes()
    host.checksum("SHA256SUMS", good)
    said = host.install()
    case.check("a first install ends well", said.code == 0 and "(checksum verified)" in said.all, said.short())
    case.check("a first install: the folder holds the published file", host.installed() == good)
    case.check("a first install: bee is installed", (host.target / ".bee/onboarding.json").is_file())
    case.same("a first install: the file of the user stays", text(host.target / "keep.txt"), "mine\n")
    case.check("a first install: the rules of the user stay", text(host.target / "AGENTS.md").startswith("# My rules\n"))


play(
    __file__,
    "a first onboard and a first install keep the files and the settings of the user, and a second run changes nothing",
    first_onboard, first_install,
)
