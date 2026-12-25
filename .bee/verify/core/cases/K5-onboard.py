#!/usr/bin/env python3
import json
import shutil
import sys

sys.dont_write_bytecode = True

from K5_shared import moved, play, put, tree

NEXT = "99.0.0"
FIRST = "A new first line of the user.\n"
LAST = "\nA new last line of the user.\n"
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
    root = case.seed("fresh", {**MINE, ".claude/settings.json": json.dumps(SETTINGS)})
    before = tree(root)
    plan = case.onboard(root, "--repo-hooks")
    case.same("a run with no --apply plans changes", plan.json().get("status"), "changes_needed")
    case.same("a run with no --apply writes nothing", moved(before, tree(root)), [])

    done = case.need(case.onboard(root, "--apply", "--repo-hooks"), "the first onboard").json()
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

    again = case.need(case.onboard(root, "--apply", "--repo-hooks"), "the second onboard").json()
    case.same("the second onboard applies nothing", (again.get("applied"), again.get("recheck")), ([], "up_to_date"))
    case.same("the second onboard changes no file", moved(after, tree(root)), [])


def broken_settings(case):
    root = case.seed("broken", {"README.md": "# sample\n", ".claude/settings.json": "{ not json, but mine"})
    before = tree(root)
    said = case.onboard(root, "--apply", "--repo-hooks")
    case.check("a settings file that is not JSON stops the onboard", said.code != 0 and "not valid JSON" in said.all, said.short())
    case.same("and no file of the project changes", moved(before, tree(root)), [])


def borrow(real, copy):
    try:
        copy.symlink_to(real, target_is_directory=real.is_dir())
    except OSError:
        if real.is_dir():
            shutil.copytree(real, copy, ignore=shutil.ignore_patterns("target", "node_modules"))
        else:
            shutil.copy2(real, copy)


def next_release(case, name, version):
    root = case.work / name
    (root / "packages").mkdir(parents=True)
    for part in ("skills", ".claude-plugin", ".codex-plugin", "packages/bee"):
        shutil.copytree(case.repo / part, root / part, symlinks=True)
    borrow(case.repo / "packages/bee-rs", root / "packages/bee-rs")
    for entry in case.repo.iterdir():
        if entry.name in ("expertise", "docs", "scripts") or entry.suffix == ".md":
            borrow(entry, root / entry.name)
    rules = root / "packages/bee/AGENTS.block.md"
    put(rules, text(rules).rstrip("\n") + "\n- A rule of the next release.\n")
    for manifest in (root / ".claude-plugin/plugin.json", root / ".codex-plugin/plugin.json"):
        body = json.loads(text(manifest))
        body["version"] = version
        put(manifest, json.dumps(body))
    for skill in ("bee-hive", "bee-why"):
        path = root / "skills" / skill / "SKILL.md"
        put(path, text(path) + "\na line of the next release\n")
    return root


def upgrade(case):
    root = case.project("used", {**MINE, ".claude/settings.json": json.dumps(SETTINGS)}, full=True)
    mark = "the upgrade must keep this decision"
    case.need(case.bee(root, "decisions", "log", "--decision", mark, "--rationale", "r", "--relation", "none", "--json"), "log a decision")
    case.need(case.bee(root, "backlog", "add", "--type", "friction", "--title", "keep this row", "--severity", "P2", "--layer", "cli", "--json"), "add a backlog row")
    case.need(case.bee(root, "config", "set", "--key", "commands.test", "--value", "python3 -m unittest", "--json"), "set a config key")
    rules = text(root / "AGENTS.md")
    put(root / "AGENTS.md", f"{FIRST}{rules}{LAST}")
    edited = root / ".claude/skills/bee-why/SKILL.md"
    put(edited, text(edited) + "\nmy own line\n")
    put(root / ".claude/skills/bee-why/MINE.md", "my own file\n")
    kept = [
        "CLAUDE.md", ".gitignore", ".claude/settings.json", ".claude/skills/mine/SKILL.md",
        ".codex/skills/other/SKILL.md", "docs/guide.md", "app/main.py", "README.md", ".bee/config.json",
        ".bee/state.json", ".bee/decisions.jsonl", ".bee/backlog.jsonl",
        ".claude/skills/bee-why/SKILL.md", ".claude/skills/bee-why/MINE.md",
    ]
    before = tree(root)
    case.check("the files to keep are there before the upgrade", all(p in before for p in kept if p != ".bee/state.json"), [p for p in kept if p not in before])
    source = next_release(case, "next-release", NEXT)
    done = case.need(case.bee(source, "onboard", "--repo-root", root, "--apply", "--json"), "the upgrade")
    after = tree(root)
    case.same("the upgrade ends up to date", (done.json().get("status"), done.json().get("recheck")), ("applied", "up_to_date"))
    case.same("no file of the user and no edit of the user changes", [p for p in kept if before.get(p) != after.get(p)], [])
    now = text(root / "AGENTS.md")
    case.check("the rules of the user before the block stay", now.startswith(FIRST + MINE["AGENTS.md"]), now[:200])
    case.check("the rules of the user after the block stay", now.endswith(LAST), now[-200:])
    case.check("the block of bee is new", now.count("- A rule of the next release.") == 1 and now.count("<!-- BEE:START -->") == 1, now[-600:])
    case.same("the upgrade deletes no file", sorted(before.keys() - after.keys()), [])
    case.check("the edited skill is named as kept", "bee-why" in done.all and "it stays untouched" in done.all, done.short())
    for home in (".claude", ".agents"):
        case.check(f"the unedited skill in {home} is new", "a line of the next release" in text(root / home / "skills/bee-hive/SKILL.md"))
    case.check("the unedited second copy of the edited skill is new", "a line of the next release" in text(root / ".agents/skills/bee-why/SKILL.md"))
    case.same("the new version is recorded", json.loads(text(root / ".bee/onboarding.json")).get("bee_version"), NEXT)

    case.need(case.bee(source, "onboard", "--repo-root", root, "--apply", "--json"), "the second upgrade")
    case.same("a second upgrade changes no file", moved(after, tree(root)), [])
    old = case.onboard(root, "--apply")
    case.check("an older release is refused", old.code != 0 and "blocked_downgrade" in old.all, old.short())
    case.same("and it changes no file", moved(after, tree(root)), [])


def stopped_upgrade(case):
    root = case.project("stopped", full=True)
    leader = root / ".bee/LEADER.md"
    leader.unlink()
    put(leader / "in-the-way/note.txt", "x\n")
    recorded = json.loads(text(root / ".bee/onboarding.json")).get("bee_version")
    said = case.bee(case.work / "next-release", "onboard", "--repo-root", root, "--apply", "--json")
    case.check("an upgrade that cannot write a file fails", said.code != 0, said.short())
    case.same("and the old version stays recorded", json.loads(text(root / ".bee/onboarding.json")).get("bee_version"), recorded)


play(
    __file__,
    "onboard and upgrade keep the files and the edits of the user, a second run changes nothing, "
    "and a stopped or refused run says so",
    first_onboard, broken_settings, upgrade, stopped_upgrade,
)
