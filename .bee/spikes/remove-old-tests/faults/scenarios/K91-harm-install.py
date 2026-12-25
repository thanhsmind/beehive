#!/usr/bin/env python3
import json
import sys

sys.dont_write_bytecode = True

from K5_host import LINUX, Host, borrow_the_project, prepare
from K5_shared import contents, play, put, put_back, tool

MINE = '"$CLAUDE_PROJECT_DIR"/.bee/bin/bee status --json > /dev/null'


def own_hook(case):
    first = contents(case.root)
    settings = case.root / ".claude/settings.json"
    config = json.loads(settings.read_text(encoding="utf-8")) if settings.exists() else {}
    hooks = config.setdefault("hooks", {})
    hooks["PreToolUse"] = [*hooks.get("PreToolUse", []), {"matcher": "Bash", "hooks": [{"type": "command", "command": MINE}]}]
    put(settings, json.dumps(config))
    source = case.light_source("this-release")
    case.need(case.bee(source, "onboard", "--repo-root", case.root, "--apply", "--repo-hooks", "--json", "--no-statusline", "--design-packs", "none"), "onboard again")
    now = settings.read_text(encoding="utf-8")
    case.check("O2: a hook of the user that calls bee status stays", "bee status --json" in now, now[:600])
    put_back(case.root, first)


def cannot_run(case):
    broken = b"\x7fELF a program of another computer"
    host = Host(case, "cannot-run", LINUX)
    host.publish(host.asset, broken)
    host.checksum("SHA256SUMS", broken)
    tool(host.slot, case.program.read_bytes())
    said = host.install()
    case.check("O4: with a program that cannot run here, the install builds from source and ends well", said.code == 0, said.short())
    case.check("O4: the project still has a program that runs", host.installed() == case.program.read_bytes(), f"{host.installed()[:40]!r}")


play(__file__, "each scenario shows the harm of one fault", own_hook, prepare, borrow_the_project, cannot_run)
