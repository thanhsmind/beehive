#!/usr/bin/env python3
import hashlib
import json
import sys

sys.dont_write_bytecode = True

from K5_shared import contents, moved, picture, play, put, put_back

NEXT = "99.0.0"
AS_THE_PROJECT = ("--no-statusline", "--design-packs", "none")
FIRST = "A new first line of the user.\n"
LAST = "\nA new last line of the user.\n"
MY_IGNORE = "\nk5-secrets/\n"
OLD_SKILLS = ".opencode/skills"
OWN = {
    ".claude/skills/k5-mine/SKILL.md": "a skill of the user\n",
    ".codex/skills/k5-other/SKILL.md": "another skill of the user\n",
    "docs/k5-guide.md": "the guide of the user\n",
    "k5-app/main.py": "print('hello')\n",
    ".claude/skills/bee-why/K5-MINE.md": "my own file\n",
}
SETTINGS = {
    "k5Model": "opus",
    "permissions": {"allow": ["Bash(k5-ls)"]},
    "hooks": {"PreToolUse": [{"matcher": "Bash", "hooks": [{"type": "command", "command": "echo k5 mine"}]}]},
}


def text(path):
    return path.read_bytes().decode("utf-8")


def recorded(root):
    return json.loads(text(root / ".bee/onboarding.json")).get("bee_version")


def with_settings(old):
    new = json.loads(old)
    new["k5Model"] = SETTINGS["k5Model"]
    allowed = new.setdefault("permissions", {})
    allowed["allow"] = [*allowed.get("allow", []), *SETTINGS["permissions"]["allow"]]
    hooks = new.setdefault("hooks", {})
    hooks["PreToolUse"] = [*hooks.get("PreToolUse", []), *SETTINGS["hooks"]["PreToolUse"]]
    return json.dumps(new, indent=2)


def onboard(case, source, *more):
    return case.bee(source, "onboard", "--repo-root", case.root, "--json", *AS_THE_PROJECT, *more)


def next_release(case):
    root = case.light_source("next-release", "bee-why")
    for name in (".claude-plugin", ".codex-plugin", "packages/bee/AGENTS.block.md"):
        (root / name).unlink()
    rules = root / "packages/bee/AGENTS.block.md"
    put(rules, text(case.repo / "packages/bee/AGENTS.block.md").rstrip("\n") + "\n- A rule of the next release.\n")
    for name in (".claude-plugin", ".codex-plugin"):
        for entry in (case.repo / name).iterdir():
            if entry.is_file():
                put(root / name / entry.name, entry.read_bytes())
        body = json.loads(text(root / name / "plugin.json"))
        body["version"] = NEXT
        put(root / name / "plugin.json", json.dumps(body))
    for skill in ("bee-hive", "bee-why"):
        path = root / "skills" / skill / "SKILL.md"
        put(path, text(path) + "\na line of the next release\n")
    return root


def second_run(case):
    case.now = case.light_source("this-release")
    first = contents(case.root)
    case.at_the_end(lambda: put_back(case.root, first))
    before = picture(case.root)
    again = case.need(onboard(case, case.now, "--apply"), "the second onboard").json()
    case.same("the second onboard applies nothing", (again.get("applied"), again.get("recheck")), ([], "up_to_date"))
    case.same("the second onboard changes no file", moved(before, picture(case.root)), [])
    case.now, case.next = case.light_source("two-skills", "bee-why"), next_release(case)
    case.need(onboard(case, case.now, "--apply"), "install a second skill")
    case.before_upgrade = contents(case.root)


def older_install(case):
    root, ignore = case.root, case.root / ".gitignore"
    new = text(ignore)
    lines = new.splitlines(keepends=True)
    del lines[lines.index("# BEE:END\n") - 1]
    put(ignore, f"k5_modules\n{''.join(lines)}{MY_IGNORE}")
    ledger = json.loads(text(root / ".bee/onboarding.json"))
    rows = ledger.setdefault("managed", {}).setdefault("verify_skills", {})
    for name in ("k5-edited", "k5-unedited"):
        body = f"{name} of an older bee\n"
        put(root / OLD_SKILLS / name / "SKILL.md", body)
        rows[f"{OLD_SKILLS}/{name}"] = {"SKILL.md": hashlib.sha256(body.encode("utf-8")).hexdigest()}
    put(root / ".bee/onboarding.json", json.dumps(ledger, indent=2))
    case.git(root, "add", "-f", "--", ".opencode")
    case.git(root, "commit", "-q", "-m", f"{case.name}: an older bee", "--", ".opencode")
    edited, unedited = (root / OLD_SKILLS / name / "SKILL.md" for name in ("k5-edited", "k5-unedited"))
    mine = text(edited) + "my own line\n"
    put(edited, mine)

    said = case.need(onboard(case, case.now, "--apply"), "the upgrade of an older install")
    now = text(ignore)
    case.check("an ignore line of the user after the bee block stays", now.endswith(MY_IGNORE), now[-200:])
    case.check("an ignore line of the user before the bee block stays", now.startswith("k5_modules\n"), now[:200])
    case.check("the bee block of the ignore file is new", new.rstrip("\n") in now, now[-600:])
    case.check("an old bee file that the user edited and did not commit stays", edited.is_file() and text(edited) == mine, said.short())
    case.check("an old bee file with no edit goes away", not unedited.exists(), said.short())
    put_back(root, case.before_upgrade)


def broken_settings(case):
    root, settings = case.root, case.root / ".claude/settings.json"
    kept = settings.read_bytes()
    put(settings, "{ not json, but mine")
    before = picture(root)
    said = onboard(case, case.now, "--apply", "--repo-hooks")
    case.check("a settings file that is not JSON stops the onboard", said.code != 0 and "not valid JSON" in said.all, said.short())
    case.same("and no file of the project changes", moved(before, picture(root)), [])
    put(settings, kept)


def stopped_upgrade(case):
    root = case.root
    leader, blocker = root / ".bee/LEADER.md", root / ".bee/LEADER.md/k5-in-the-way/note.txt"
    leader.unlink()
    put(blocker, "x\n")
    old = recorded(root)
    said = onboard(case, case.next, "--apply")
    case.check("an upgrade that cannot write a file fails", said.code != 0, said.short())
    case.same("and the old version stays recorded", recorded(root), old)
    blocker.unlink()
    blocker.parent.rmdir()
    leader.rmdir()
    put_back(root, case.before_upgrade)


def upgrade(case):
    root = case.root
    old_rules, old_notes, old_ignore = (text(root / name) for name in ("AGENTS.md", "CLAUDE.md", ".gitignore"))
    for name, body in OWN.items():
        put(root / name, body)
    put(root / "AGENTS.md", f"{FIRST}{old_rules}{LAST}")
    put(root / "CLAUDE.md", f"my own k5 notes\n{old_notes}")
    put(root / ".gitignore", f"k5_modules\n{old_ignore}")
    put(root / ".claude/settings.json", with_settings(text(root / ".claude/settings.json")))
    mark = "the k5 upgrade must keep this decision"
    case.need(case.bee(root, "decisions", "log", "--decision", mark, "--rationale", "r", "--relation", "none", "--json"), "log a decision")
    case.need(case.bee(root, "backlog", "add", "--type", "friction", "--title", "keep this k5 row", "--severity", "P2", "--layer", "cli", "--json"), "add a backlog row")
    case.configure(lambda config: config.setdefault("commands", {}).update(test="python3 -m unittest"))
    edited = root / ".claude/skills/bee-why/SKILL.md"
    put(edited, text(edited) + "\nmy own line\n")
    kept = [
        *OWN, "CLAUDE.md", ".gitignore", ".claude/settings.json", "README.md", ".bee/config.json",
        ".bee/state.json", ".bee/decisions.jsonl", ".bee/backlog.jsonl", ".claude/skills/bee-why/SKILL.md",
    ]
    before = picture(root)
    case.check("the files to keep are there before the upgrade", all(p in before for p in kept if p != ".bee/state.json"), [p for p in kept if p not in before])
    plan = onboard(case, case.next)
    case.same("a run with no --apply plans the upgrade", plan.json().get("status"), "changes_needed")
    case.same("a run with no --apply writes nothing", moved(before, picture(root)), [])

    done = case.need(onboard(case, case.next, "--apply"), "the upgrade")
    after = picture(root)
    case.same("the upgrade ends up to date", (done.json().get("status"), done.json().get("recheck")), ("applied", "up_to_date"))
    case.same("no file of the user and no edit of the user changes", [p for p in kept if before.get(p) != after.get(p)], [])
    now = text(root / "AGENTS.md")
    case.check("the rules of the user before the block stay", now.startswith(FIRST + old_rules.partition("<!-- BEE:START -->")[0]), now[:200])
    case.check("the rules of the user after the block stay", now.endswith(LAST), now[-200:])
    case.check("the block of bee is new", now.count("- A rule of the next release.") == 1 and now.count("<!-- BEE:START -->") == 1, now[-600:])
    case.same("the upgrade deletes no file", sorted(before.keys() - after.keys()), [])
    case.check("the edited skill is named as kept", "bee-why" in done.all and "it stays untouched" in done.all, done.short())
    for home in (".claude", ".agents"):
        case.check(f"the unedited skill in {home} is new", "a line of the next release" in text(root / home / "skills/bee-hive/SKILL.md"))
    case.check("the unedited second copy of the edited skill is new", "a line of the next release" in text(root / ".agents/skills/bee-why/SKILL.md"))
    case.same("the new version is recorded", recorded(root), NEXT)

    case.need(onboard(case, case.next, "--apply"), "the second upgrade")
    case.same("a second upgrade changes no file", moved(after, picture(root)), [])
    old = onboard(case, case.now, "--apply")
    case.check("an older release is refused", old.code != 0 and "blocked_downgrade" in old.all, old.short())
    case.same("and it changes no file", moved(after, picture(root)), [])


play(
    __file__,
    "an upgrade keeps the files and the edits of the user, a second run changes nothing, "
    "and a stopped or refused run says so",
    second_run, older_install, broken_settings, stopped_upgrade, upgrade,
)
