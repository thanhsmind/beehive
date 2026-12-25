#!/usr/bin/env python3
import json
import sys

sys.dont_write_bytecode = True

from K5_shared import play, put

CLAIMS = (
    "## Load-bearing claims\n\n| # | Claim | Label | Anchor | Verbatim evidence |\n|---|---|---|---|---|\n"
    "| 1 | The project has a README | read | README.md:1 | {line} |\n\n"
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
    claims = CLAIMS.format(line=(root / "README.md").read_text(encoding="utf-8").splitlines()[0])
    body = f"# Plan: {feature}\n\n## Summary\n\nA small plan.\n\n{claims}## Cells (current slice)\n\n```json\n{json.dumps(cells, indent=1)}\n```\n"
    put(root / f"docs/history/{feature}/plan.md", body)


def begin(case, name, path="k6-note.md", lane="small"):
    root, feature = case.root, f"k6-{name}"
    first = cell(f"{feature}-1", feature, path, lane)
    case.need(case.bee(root, "state", "start-feature", "--feature", feature, "--mode", "standard", "--json"), "start the feature")
    case.need(case.bee(root, "route", "--set", "--class", "feature", "--lane", lane, "--flags", "", "--files", "1", "--json"), "set the route")
    plan(root, feature, pair(first))
    case.need(case.bee(root, "gate", "--preview", "--json"), "preview the plan")
    return root, first


def without_worktrees(case):
    def change(config):
        config["commands"] = {**(config.get("commands") or {}), "test": "none"}
        config["worktree_first"] = "off"
        config["human_session_role"] = "leader"

    case.configure(change)
    case.commit(case.root, "work in the main checkout")


def flow(part):
    def run(case):
        waiting = len(case.duties)
        case.at_the_end(lambda: end(case))
        part(case)
        while len(case.duties) > waiting:
            case.duties.pop(0)()
        case.commit(case.root, f"end {part.__name__}")

    return run


def end(case):
    root = case.root
    now = case.need(case.bee(root, "status", "--json"), "status").json()
    names = {now["feature"], *(w["feature"] for w in workflows(case) if w["status"] != "closed")}
    for name in sorted(n for n in names if n and n.startswith("k6-")):
        for one in listed(case.need(case.bee(root, "cells", "list", "--feature", name, "--json"), "list the cells").json()):
            if one["status"] == "claimed":
                case.need(case.bee(root, "cells", "unclaim", "--id", one["id"], "--json"), "release the claim")
            if one["status"] in ("claimed", "open"):
                case.need(case.bee(root, "cells", "drop", "--id", one["id"], "--reason", "the core journey is over", "--json"), "drop the cell")
    for name, open_now in now["gates"].items():
        if open_now:
            case.need(case.bee(root, "gate", "--name", name, "--approved", "false", "--no-lane", "--json"), f"close the gate {name}")
    if now["phase"] != "idle":
        case.need(case.bee(root, "state", "set", "--owner", now["phase"], "--phase", "idle", "--no-lane", "--json"), "end the feature")
    for lane in case.need(case.bee(root, "state", "lanes", "--json"), "list the lanes").json():
        if lane["feature"].startswith("k6-") and lane["phase"] != "idle":
            case.need(case.bee(root, "state", "set", "--lane", lane["feature"], "--owner", lane["phase"], "--phase", "idle", "--json"), "end the lane")
    for one in workflows(case):
        if one["status"] != "closed" and one["feature"].startswith("k6-"):
            case.need(case.bee(root, "state", "workflows", "close", "--id", one["id"], "--json"), "close the record")


def workflows(case):
    return case.need(case.bee(case.root, "state", "workflows", "list", "--json"), "list the workflows").json()


def listed(answer):
    return answer if isinstance(answer, list) else next(v for v in answer.values() if isinstance(v, list))


def gates(case, root):
    return case.need(case.bee(root, "status", "--json"), "status").json()["gates"]


def record(case, name):
    return next(w for w in workflows(case) if w["feature"] == name).get("gates") or {}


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


def approver_is_kept(who, *how):
    def part(case):
        audit = case.root / ".bee/audit.jsonl"
        old = audit.read_bytes() if audit.exists() else b""
        root, _ = begin(case, f"kept-{who}")
        case.need(approve(case, root, "--merge", *how), f"approve as {who}")
        kept = record(case, f"k6-kept-{who}")
        for name in ("shape", "execution"):
            entry = kept.get(name) or {}
            case.same(f"the {name} gate says that {who} approved it", entry.get("actor"), who)
        rows = [json.loads(line) for line in audit.read_bytes()[len(old):].decode("utf-8").splitlines() if line.strip()]
        bypass = [r for r in rows if r["kind"] == "gate-bypass"]
        case.same(f"the audit log has a bypass row only for the agent ({who})", len(bypass), 1 if who == "auto" else 0)
        if who == "auto":
            case.check("the bypass row holds the level and the reason", bypass and bypass[0]["bypass_level"] == "normal" and "small work" in bypass[0]["note"], bypass)

    part.__name__ = f"approver_{who}"
    return part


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


def owner_late(case):
    path = ".github/workflows/release.yml"
    root, first = begin(case, "late")
    case.need(approve(case, root, "--merge", "--actor", "auto", "--bypass-level", "normal", "--reason", "small work"), "approve as the agent")
    case.need(case.bee(root, "route", "--set", "--class", "feature", "--lane", "standard", "--flags", "", "--files", "2", "--json"), "raise the route")
    late = cell("k6-late-2", "k6-late", path, "standard")
    said = add(case, root, late)
    case.check("owner-first work cannot ride on an approval of the agent", said.code != 0 and "GATE_OWNER_FIRST" in said.all, said.short())
    case.check("and its cell is not stored", case.bee(root, "cells", "show", "--id", "k6-late-2", "--json").code != 0)
    plan(root, "k6-late", [*pair(first), *pair(late)])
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
    for how in (("claim", "--id", "k6-claim-1"), ("claim-next",)):
        said = case.bee(root, "cells", *how, "--worker", "k6-worker", "--json")
        now = shown(case, root, "k6-claim-1")
        case.check(f"{how[0]} before the gate gives no work", said.code != 0 or "k6-claim-1" not in said.out, said.short())
        case.same(f"{how[0]} before the gate leaves the cell open", (now["status"], (now.get("trace") or {}).get("worker")), ("open", None))
    case.need(approve(case, root, "--name", "execution"), "approve again")
    said = case.bee(root, "cells", "claim", "--id", "k6-claim-1", "--worker", "k6-worker", "--json")
    now = shown(case, root, "k6-claim-1")
    case.check("the claim works after the gate", said.code == 0, said.short())
    case.same("the worker owns the cell", (now["status"], now["trace"]["worker"]), ("claimed", "k6-worker"))


def approved_plan(case):
    root, first = begin(case, "plan")
    case.need(approve(case, root, "--merge"), "approve as the user")
    said = add(case, root, {**first, "verify": "true"})
    case.check("a cell with a weaker check than the approved plan is refused", said.code != 0 and "verify mismatch" in said.all, said.short())
    path = root / "docs/history/k6-plan/plan.md"
    approved = path.read_bytes()
    put(path, approved + b"\nA new part that the user never saw.\n")
    said = add(case, root, first)
    case.check("a cell of a plan that changed after the approval is refused", said.code != 0 and "stale" in said.all, said.short())
    put(path, approved)
    case.check("no refused cell is stored", case.bee(root, "cells", "show", "--id", first["id"], "--json").code != 0)
    said = add(case, root, first)
    case.check("the cell of the approved plan is accepted", said.code == 0, said.short())


def in_session(case, session):
    root, extra = case.root, {"BEE_SESSION_ID": session, "CLAUDE_CODE_SESSION_ID": session}
    case.at_the_end(lambda: case.need(case.bee(root, "state", "session", "release", "--session-id", session, "--json"), f"release {session}"))
    event = {"hook_event_name": "SessionStart", "session_id": session, "cwd": str(root), "source": "startup"}
    case.need(case.bee(root, "hook", "session-init", stdin=json.dumps(event), extra=extra), f"start {session}")

    def write(path):
        event = {"hook_event_name": "PreToolUse", "session_id": session, "cwd": str(root), "tool_name": "Write", "tool_input": {"file_path": path, "content": "x\n"}}
        return case.bee(root, "hook", "write-guard", stdin=json.dumps(event), extra=extra)

    return extra, write


def lanes_stay_apart(case):
    root, _ = begin(case, "lanes")
    case.need(case.bee(root, "state", "start-feature", "--feature", "k6-side", "--mode", "standard", "--as-lane", "--json"), "start a second lane")
    case.need(case.bee(root, "route", "--set", "--lane-record", "k6-side", "--class", "feature", "--lane", "small", "--flags", "", "--files", "1", "--json"), "route the second lane")
    side = cell("k6-side-1", "k6-side", "k6-side.md", "small")
    case.need(approve(case, root, "--merge", "--no-lane"), "approve the first feature")
    said = add(case, root, side)
    case.check("the approval of one feature opens nothing for another", said.code != 0, said.short())
    extra, write = in_session(case, "k6-side-session")
    case.need(case.bee(root, "state", "session", "bind", "--session-id", "k6-side-session", "--lane", "k6-side", "--json", extra=extra), "bind the session")
    said = write("src/k6-side.txt")
    case.check("a session of a feature with a closed gate writes no code", said.code == 2 and 'gate "execution" is not approved' in said.all, said.short())
    plan(root, "k6-side", pair(side))
    case.need(case.bee(root, "gate", "--preview", "--lane", "k6-side", "--json"), "preview the second lane")
    case.need(case.bee(root, "state", "plan-conflicts", "derive", "--lane", "k6-side", "--json"), "derive the plan conflicts")
    said = approve(case, root, "--merge", "--lane", "k6-side")
    case.check("the second lane opens with its own approval", said.code == 0, said.short())
    said = write("src/k6-side.txt")
    case.check("and then its session writes code", said.code == 0, said.short())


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
        event = {"hook_event_name": "PreToolUse", "session_id": case.session, "cwd": str(root), "tool_name": "Bash", "tool_input": {"command": command}}
        said = case.bee(root, "hook", "worker-guard", stdin=json.dumps(event), extra={"BEE_HERDING_WORKER": "1", "PASEO_AGENT_ID": "k6-agent"})
        case.same(f"the worker guard on: {command}", said.code, code)
    case.same("no gate opened", gates(case, root), closed)


play(
    __file__,
    "an approval by the agent never counts as an approval of the user, and no cell is added or claimed before the gate",
    without_worktrees, flow(agent_words),
    flow(approver_is_kept("auto", "--actor", "auto", "--bypass-level", "normal", "--reason", "small work")), flow(approver_is_kept("user")),
    flow(owner_first), flow(owner_late), flow(claim_waits), flow(approved_plan), flow(lanes_stay_apart), flow(worker_and_gate),
)
