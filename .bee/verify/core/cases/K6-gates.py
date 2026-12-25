#!/usr/bin/env python3
import json
import sys

sys.dont_write_bytecode = True

from K5_shared import play, put

CLAIMS = (
    "## Load-bearing claims\n\n| # | Claim | Label | Anchor | Verbatim evidence |\n|---|---|---|---|---|\n"
    "| 1 | The project has a README | read | README.md:1 | # sample |\n\n"
)


def cell(number, feature, path, lane):
    return {
        "id": number, "feature": feature, "title": "Write one file", "lane": lane, "role": "code", "deps": [],
        "decisions": [], "files": [path], "read_first": ["README.md"], "affects_skills": [], "affects_specs": [],
        "action": f"Write {path}", "verify": f"test -f {path}", "behavior_change": False,
        "must_haves": {
            "truths": [f"{path} exists"], "artifacts": [{"path": path, "substantive": "holds text"}],
            "key_links": [], "prohibitions": [], "why": "the user asked for it", "out_of_scope": [],
        },
    }


def pair(first):
    second = {**first, "id": f"{first['id']}-t", "title": "Check the file", "role": "test", "deps": [first["id"]]}
    return [first, second]


def plan(root, feature, cells):
    put(root / f"docs/history/{feature}/CONTEXT.md", "<!-- bee:no-read-set: core journey -->\n")
    body = f"# Plan: {feature}\n\n## Summary\n\nA small plan.\n\n{CLAIMS}## Cells (current slice)\n\n```json\n{json.dumps(cells, indent=1)}\n```\n"
    put(root / f"docs/history/{feature}/plan.md", body)


def begin(case, name, path="NOTE.md", lane="small"):
    root = case.project(name, {"README.md": "# sample\n"}, {"commands.test": "none", "worktree_first": "off"})
    feature = "one-note"
    first = cell("one-note-1", feature, path, lane)
    case.need(case.bee(root, "state", "start-feature", "--feature", feature, "--mode", "standard", "--json"), "start the feature")
    case.need(case.bee(root, "route", "--set", "--class", "feature", "--lane", lane, "--flags", "", "--files", "1", "--json"), "set the route")
    plan(root, feature, pair(first))
    case.need(case.bee(root, "gate", "--preview", "--json"), "preview the plan")
    return root, first


def gates(case, root):
    return case.need(case.bee(root, "status", "--json"), "status").json()["gates"]


def record(case, root):
    listed = case.need(case.bee(root, "state", "workflows", "list", "--json"), "list the workflows").json()
    return next(w for w in listed if w["feature"] == "one-note").get("gates") or {}


def add(case, root, body):
    return case.bee(root, "cells", "add", "--stdin", "--json", stdin=json.dumps(body))


def shown(case, root, number):
    return case.need(case.bee(root, "cells", "show", "--id", number, "--json"), "show the cell").json()


def approve(case, root, *how):
    return case.bee(root, "gate", *how, "--approved", "true", "--json")


def agent_words(case):
    root, _ = begin(case, "words")
    closed = gates(case, root)
    asks = {
        "an agent that gives no bypass level and no reason": ("--merge", "--actor", "auto"),
        "an agent that gives no reason": ("--merge", "--actor", "auto", "--bypass-level", "total"),
        "an agent that gives no bypass level": ("--merge", "--actor", "auto", "--reason", "it is fine"),
        "an agent with a level that does not exist": ("--merge", "--actor", "auto", "--bypass-level", "all", "--reason", "it is fine"),
        "a name that is neither user nor auto": ("--merge", "--actor", "claude"),
    }
    for level in ("off", "normal", "full", "total"):
        asks[f"an agent for the user acceptance at level {level}"] = (
            "--name", "uat", "--actor", "auto", "--bypass-level", level, "--reason", "it is fine")
    for who, how in asks.items():
        said = approve(case, root, *how)
        case.check(f"{who} is refused", said.code != 0 and "gate:" in said.all, said.short())
        case.same(f"{who} opens no gate", gates(case, root), closed)
    said = approve(case, root, "--name", "uat")
    case.check("the user can give the user acceptance", said.code == 0 and said.json()["approved_gates"]["uat"] is True, said.short())


def approver_is_kept(case):
    for who, how in (("auto", ("--actor", "auto", "--bypass-level", "normal", "--reason", "small work")), ("user", ())):
        root, _ = begin(case, f"kept-{who}")
        case.need(approve(case, root, "--merge", *how), f"approve as {who}")
        kept = record(case, root)
        for name in ("shape", "execution"):
            entry = kept.get(name) or {}
            case.same(f"the {name} gate says that {who} approved it", entry.get("actor"), who)
        audit = (root / ".bee/audit.jsonl").read_text(encoding="utf-8")
        rows = [json.loads(line) for line in audit.splitlines() if line.strip()]
        bypass = [r for r in rows if r["kind"] == "gate-bypass"]
        case.same(f"the audit log has a bypass row only for the agent ({who})", len(bypass), 1 if who == "auto" else 0)
        if who == "auto":
            case.check("the bypass row holds the level and the reason", bypass and bypass[0]["bypass_level"] == "normal" and "small work" in bypass[0]["note"], bypass)


def owner_first(case):
    path = ".github/workflows/release.yml"
    root, first = begin(case, "owner", path, "standard")
    closed = gates(case, root)
    for level in ("normal", "full", "total"):
        for how in (("--merge",), ("--name", "execution")):
            said = approve(case, root, *how, "--actor", "auto", "--bypass-level", level, "--reason", "it is fine")
            case.check(f"an agent cannot approve owner-first work with {' '.join(how)} at level {level}", said.code != 0 and "GATE_OWNER_FIRST" in said.all, said.short())
    case.same("no gate of the owner-first work is open", gates(case, root), closed)
    said = approve(case, root, "--merge")
    case.check("the user can approve owner-first work", said.code == 0, said.short())
    said = add(case, root, first)
    case.check("and then its cell is accepted", said.code == 0, said.short())

    root, first = begin(case, "owner-late")
    case.need(approve(case, root, "--merge", "--actor", "auto", "--bypass-level", "normal", "--reason", "small work"), "approve as the agent")
    case.need(case.bee(root, "route", "--set", "--class", "feature", "--lane", "standard", "--flags", "", "--files", "2", "--json"), "raise the route")
    late = cell("one-note-2", "one-note", path, "standard")
    said = add(case, root, late)
    case.check("owner-first work cannot ride on an approval of the agent", said.code != 0 and "GATE_OWNER_FIRST" in said.all, said.short())
    case.check("and its cell is not stored", case.bee(root, "cells", "show", "--id", "one-note-2", "--json").code != 0)
    plan(root, "one-note", [*pair(first), *pair(late)])
    case.need(case.bee(root, "gate", "--preview", "--json"), "preview the wider plan")
    case.need(approve(case, root, "--merge"), "approve as the user")
    said = add(case, root, late)
    case.check("the same cell is accepted when the user approved", said.code == 0, said.short())


def claim_waits(case):
    root, first = begin(case, "claim")
    said = add(case, root, first)
    case.check("a cell before the gate is refused", said.code != 0 and "no cells before the gate" in said.all, said.short())
    case.need(approve(case, root, "--merge"), "approve as the user")
    case.need(add(case, root, first), "add the cell")
    case.need(case.bee(root, "gate", "--name", "execution", "--approved", "false", "--json"), "take the approval back")
    for how in (("claim", "--id", "one-note-1"), ("claim-next",)):
        said = case.bee(root, "cells", *how, "--worker", "w1", "--json")
        now = shown(case, root, "one-note-1")
        case.check(f"{how[0]} before the gate gives no work", said.code != 0 or "one-note-1" not in said.out, said.short())
        case.same(f"{how[0]} before the gate leaves the cell open", (now["status"], (now.get("trace") or {}).get("worker")), ("open", None))
    case.need(approve(case, root, "--name", "execution"), "approve again")
    said = case.bee(root, "cells", "claim", "--id", "one-note-1", "--worker", "w1", "--json")
    now = shown(case, root, "one-note-1")
    case.check("the claim works after the gate", said.code == 0, said.short())
    case.same("the worker owns the cell", (now["status"], now["trace"]["worker"]), ("claimed", "w1"))


def lanes_stay_apart(case):
    root, _ = begin(case, "lanes")
    case.need(case.bee(root, "state", "start-feature", "--feature", "side-note", "--mode", "standard", "--as-lane", "--json"), "start a second lane")
    case.need(case.bee(root, "route", "--set", "--lane-record", "side-note", "--class", "feature", "--lane", "small", "--flags", "", "--files", "1", "--json"), "route the second lane")
    side = cell("side-note-1", "side-note", "SIDE.md", "small")
    case.need(approve(case, root, "--merge", "--no-lane"), "approve the first feature")
    said = add(case, root, side)
    case.check("the approval of one feature opens nothing for another", said.code != 0, said.short())
    plan(root, "side-note", pair(side))
    case.need(case.bee(root, "gate", "--preview", "--lane", "side-note", "--json"), "preview the second lane")
    case.need(case.bee(root, "state", "plan-conflicts", "derive", "--lane", "side-note", "--json"), "derive the plan conflicts")
    said = approve(case, root, "--merge", "--lane", "side-note")
    case.check("the second lane opens with its own approval", said.code == 0, said.short())


def worker_and_gate(case):
    root, _ = begin(case, "worker")
    closed = gates(case, root)
    rows = {
        ".bee/bin/bee gate --merge --approved true": 2,
        "bee gate --name uat --approved true": 2,
        "git status && .bee/bin/bee gate --merge --approved true": 2,
        ".bee/bin/bee status --json": 0,
    }
    for command, code in rows.items():
        event = {"hook_event_name": "PreToolUse", "session_id": "core", "cwd": str(root), "tool_name": "Bash", "tool_input": {"command": command}}
        said = case.bee(root, "hook", "worker-guard", stdin=json.dumps(event), extra={"BEE_HERDING_WORKER": "1", "PASEO_AGENT_ID": "core-agent"})
        case.same(f"the worker guard on: {command}", said.code, code)
    case.same("no gate opened", gates(case, root), closed)


play(
    __file__,
    "an approval by the agent never counts as an approval of the user, and no cell is added or claimed before the gate",
    agent_words, approver_is_kept, owner_first, claim_waits, lanes_stay_apart, worker_and_gate,
)
