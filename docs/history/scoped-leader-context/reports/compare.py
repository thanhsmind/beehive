import argparse
import hashlib
import json
import os
import re
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timedelta, timezone
from pathlib import Path

NOW = datetime.now(timezone.utc)
A = "alpha-feed"
B = "beta-feed"
OLD_FEATURE = "old-feed"
A_NEXT = "ALPHA-NEXT owner decides merge"
B_NEXT = "BETA-NEXT write the importer"
A_HANDOFF = "ALPHA-HANDOFF resume the slice"
A_QUESTION = "ALPHA-QUESTION keep the old address"
A_REQUEST = "ALPHA-REQUEST build the feed"
B_REQUEST = "BETA-REQUEST build the importer"
NEW_SESSION = "session-new"
LIVE_SESSION = "session-live"
RUNS = 5
DEBT_HEADINGS = ["### Orphaned scribing", "### Capture queue", "### Fix-at debt", "### Policy ladder",
                 "### Unapplied promote", "### Reclaimable", "### Open discovery map", "### Project map",
                 "### Critical patterns", "### Recent decisions"]
NUDGE = "NO INTENT ANCHOR"


def stamp(**ago):
    return (NOW - timedelta(**ago)).strftime("%Y-%m-%dT%H:%M:%S.000Z")


def put(root, rel, value):
    path = root / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(value if isinstance(value, str) else json.dumps(value, indent=2) + "\n")


def child_env(home, **extra):
    env = {"PATH": "/usr/bin:/bin", "HOME": str(home), "LANG": "C.UTF-8", "WAGGLEDANCE_ROLE": "leader",
           "GIT_CONFIG_GLOBAL": "/dev/null", "GIT_CONFIG_NOSYSTEM": "1"}
    env.update(extra)
    return env


def git(root, *args):
    done = subprocess.run(
        ["git", "-c", "user.name=t", "-c", "user.email=t@example.com", *args],
        cwd=root, env=child_env(root.parent), capture_output=True, text=True, check=True)
    return done.stdout.strip()


def record(feature, next_action, **more):
    gates = {"context": True, "shape": True, "execution": True, "review": False, "uat": False}
    base = {"schema_version": "1.0", "feature": feature, "mode": "standard", "phase": "swarming",
            "approved_gates": gates, "summary": "", "next_action": next_action, "created_at": stamp(days=3),
            "route": {"class": "bugfix" if feature == B else "feature", "lane": "standard", "flags": [],
                      "product_files": 2, "feature": feature, "updated_at": stamp(days=3)}}
    base.update(more)
    return base


def cell(root, cid, feature, status, commit=None, debt=False, **more):
    trace = {"worker": None, "behavior_change": debt, "report": {"commit": commit} if commit else {}}
    if status == "capped":
        trace["capped_at"] = stamp(days=2)
    put(root, f".bee/cells/{cid}.json", {
        "id": cid, "feature": feature, "title": f"Cell {cid}", "lane": "standard", "role": "code", "deps": [],
        "files": [f"src/{feature}.txt"], "action": "a", "verify": "true", "status": status, "trace": trace, **more})


def session(root, sid, lane=None):
    row = {"id": sid, "started_at": stamp(minutes=5), "last_heartbeat": stamp(minutes=1),
           "workspace_id": "main", "source": "startup", "role": "leader", "status": "open"}
    if lane:
        row["lane"] = lane
    put(root, f".bee/sessions/{sid}.json", row)


def handoff(root, kind="pause", feature=A, **more):
    put(root, ".bee/HANDOFF.json", {
        "written_at": stamp(days=1), "next_action": A_HANDOFF, "feature": feature, "phase": "swarming",
        "mode": "standard", "kind": kind, "verified": [], "tree": "branch main", "key_files": ["src/alpha-feed.txt"],
        "gotchas": [], "standing_orders": [], **more})


def ledger_row(root, name, feature, branch, age):
    put(root, f".bee/handoffs/{name}.json", {
        "request_id": name, "run_id": f"run-{name}", "project_id": "p", "session_id": "s", "feature": feature,
        "sent_at": stamp(days=age), "task_file": "t.md", "task_text": "t",
        "expects": [{"kind": "branch-merged", "branch": branch}], "follow_ups": [], "status": "open"})


def debts(root):
    put(root, ".bee/capture-queue.jsonl",
        json.dumps({"kind": "stub", "id": "stub-1", "at": stamp(days=20), "text": "a stub"}) + "\n")
    rows = [{"ts": stamp(days=9), "type": "finding", "title": "No check for the empty feed", "detail": "d",
             "severity": "P3", "layer": "fix-at:check", "feature": OLD_FEATURE},
            {"ts": stamp(days=8), "type": "finding", "title": "Two writers of one file", "detail": "d",
             "severity": "P3", "layer": "fix-at:architecture", "feature": OLD_FEATURE},
            {"kind": "pbi", "event": "add", "id": "P1", "title": "A later wish", "status": "proposed",
             "ts": stamp(days=8)}]
    put(root, ".bee/backlog.jsonl", "".join(json.dumps(r) + "\n" for r in rows))
    decisions = [{"id": f"dec-{n}", "type": "decide", "date": stamp(days=n), "decision": f"OLD-DECISION number {n}",
                  "rationale": "r", "alternatives": None, "scope": "repo", "source": "user", "confidence": None,
                  "tags": []} for n in (4, 3)]
    put(root, ".bee/decisions.jsonl", "".join(json.dumps(r) + "\n" for r in decisions))
    put(root, ".bee/reviews/r1.json", {"id": "r1", "created_at": stamp(days=2), "findings": [
        {"id": "f1", "severity": "P1", "file": "lib/old.txt:3", "title": "t"}]})
    put(root, ".bee/triggers/wait.json", {
        "id": "wait", "decision": "dec-3", "condition": "the owner says so", "tier": "manual", "predicate": None,
        "status": "waiting", "created_at": stamp(days=3), "updated_at": stamp(days=3), "outcome": None})
    put(root, f"docs/history/{OLD_FEATURE}/promote-proposals.md",
        f"# Promote proposals: {OLD_FEATURE} — 2 concept(s): review\n\n- one\n- two\n")
    put(root, "docs/discovery/slow-map/MAP.md", "# slow-map\n\n## Destination\n\nA faster import\n")
    put(root, "docs/discovery/slow-map/tickets/t1.md", "# t1\n\nstatus: open\n")
    put(root, "docs/knowledge/index.md",
        "---\ntype: bee.index\ntitle: Index\n---\n\n# Knowledge\n\n## Areas\n\n- [Feed](areas/feed.md) — the feed\n\n"
        "## Critical patterns\n\n- [Never trust the clock](patterns/clock.md) — OLD-PATTERN clock\n")
    for rel, kind, title in [("areas/feed.md", "bee.area", "Feed"),
                             ("patterns/clock.md", "bee.pattern", "Never trust the clock")]:
        put(root, f"docs/knowledge/{rel}",
            f"---\ntype: {kind}\ntitle: {title}\ndescription: d\ntimestamp: 2026-12-01\nbee:\n  id: {title.split()[0].lower()}\n"
            f"  lifecycle: active\n---\n\n# {title}\n\nText.\n")
    cell(root, "old-1", OLD_FEATURE, "capped", debt=True)
    cell(root, "beta-1", B, "capped", debt=True)
    put(root, ".bee/runtime/worktree-grants.json", {"old-tree-1": True, "old-tree-2": True})
    for name in ("old-tree-1", "old-tree-2"):
        put(root.parent / name, "note.txt", "x\n")
        os.utime(root.parent / name, (946684800, 946684800))


def base(top, next_a=A_NEXT, layers=None, with_debt=True, **more_a):
    root = top / "repo"
    root.mkdir(parents=True)
    config = {"commands": {"test": "make test", "start": "make start"}, "uat_stop": "off",
              "team": {"claude": {"code": "sonnet", "test": "opus", "read": "haiku"}}}
    if layers:
        config["preamble"] = {"layers": layers}
    put(root, ".bee/onboarding.json", {"version": 1, "completed": True})
    put(root, ".bee/config.json", config)
    put(root, ".bee/LEADER.md", "# Leader\n\nRules.\n")
    put(root, ".gitignore", ".bee/*\n!.bee/config.json\n!.bee/onboarding.json\n")
    put(root, "README.md", "# Feed\n")
    git(root, "init", "-q", "-b", "main")
    git(root, "add", "-A")
    git(root, "commit", "-q", "-m", "start")
    git(root, "tag", "v1.0.0")
    put(root, ".bee/state.json", record(A, next_a, workers=[], **more_a))
    put(root, f".bee/lanes/{A}.json", record(A, next_a, **more_a))
    put(root, f".bee/lanes/{B}.json", record(B, B_NEXT))
    session(root, LIVE_SESSION, B)
    if with_debt:
        debts(root)
    return root


def sha_question(top, **more):
    root = base(top, **more)
    handoff(root)
    return root


def question_wait():
    return {"waiting_on": {"kind": "question", "subject": A_QUESTION, "asked_at": stamp(hours=2), "session": "s"},
            "run_state": "awaiting-approval"}


def new_session(top):
    return sha_question(top, **question_wait())


def takeover(top):
    root = sha_question(top)
    session(root, NEW_SESSION, A)
    cell(root, "alpha-1", A, "capped", debt=True)
    cell(root, "alpha-2", A, "parked")
    return root


def merge_ready(branch="wt/alpha-feed"):
    return {"merge_ready": {"since": stamp(days=2), "branch": branch, "worktree_id": A, "uat": "pending",
                            "blocked_by": []}}


def released(top, **more):
    root = base(top, **merge_ready(), **more)
    session(root, NEW_SESSION, A)
    cell(root, "alpha-1", A, "capped", commit=git(root, "rev-parse", "HEAD"))
    return root


def no_proof(top):
    root = released(top)
    cell(root, "alpha-2", A, "capped")
    return root


def settled_with_blockers(top):
    gates = {"context": True, "shape": False, "execution": True, "review": False, "uat": False}
    root = released(top, approved_gates=gates, **question_wait())
    cell(root, "alpha-1", A, "capped", commit=git(root, "rev-parse", "HEAD"), debt=True)
    handoff(root)
    put(root, ".bee/triggers/due.json", {
        "id": "due", "decision": "dec-4", "condition": "the readme is there", "tier": "predicate",
        "predicate": "path-exists:README.md", "status": "waiting", "created_at": stamp(days=3),
        "updated_at": stamp(days=3), "outcome": None})
    return root


def commit_ahead(top):
    root = released(top)
    git(root, "checkout", "-q", "-b", "wt/alpha-feed")
    git(root, "commit", "-q", "--allow-empty", "-m", "two")
    ahead = git(root, "rev-parse", "HEAD")
    git(root, "checkout", "-q", "main")
    cell(root, "alpha-2", A, "capped", commit=ahead)
    return root


def no_git(top):
    root = released(top)
    shutil.rmtree(root / ".git")
    return root


def anchors(top):
    root = base(top)
    session(root, NEW_SESSION, B)
    for feature, request in ((A, A_REQUEST), (B, B_REQUEST)):
        put(root, f".bee/intent/{feature}.json", {"schema_version": "1.0", "key": feature, "request": request,
                                                 "acceptance": "done", "feature": feature})
    return root


def own_lane(top):
    root = base(top)
    session(root, NEW_SESSION, B)
    return root


def anchor_no_task(top):
    root = anchors(top)
    session(root, NEW_SESSION)
    return root


def handed_out(top, bound=None):
    root = base(top)
    for branch, subject in (("wt/gone-merged", "Merge worktree g (branch wt/gone-merged) via bee worktree merge"),
                            ("wt/gone-lost", None)):
        git(root, "checkout", "-q", "-b", branch)
        git(root, "commit", "-q", "--allow-empty", "-m", f"work of {branch}")
        git(root, "checkout", "-q", "main")
        if subject:
            git(root, "merge", "-q", "--no-ff", "-m", subject, branch)
        git(root, "branch", "-q", "-D", branch)
    ledger_row(root, "row-merged", A, "wt/gone-merged", 2)
    ledger_row(root, "row-lost", A, "wt/gone-lost", 1)
    ledger_row(root, "row-other", B, "wt/gone-lost", 1)
    if bound:
        session(root, NEW_SESSION, bound)
    return root


def planned_next(top):
    root = base(top)
    handoff(root, kind="planned-next", next_cell="alpha-9", writer_session="session-before")
    cell(root, "alpha-9", A, "claimed")
    put(root, ".bee/claims/alpha-9.json", {"cell": "alpha-9", "session": "session-before", "workspace_id": "main",
                                          "ttl_seconds": 3600, "claimed_at": stamp(minutes=3), "fence_epoch": 1})
    return root


def broken_binding(top):
    root = sha_question(top)
    session(root, NEW_SESSION, "lost-lane")
    return root


def linked_worktree(top):
    root = base(top)
    git(root, "worktree", "add", "-q", "-b", "wt/gamma-feed", str(top / "gamma-feed"))
    put(root, ".bee/runtime/worktree-grants.json", {"gamma-feed": True})
    put(top / "gamma-feed", ".bee/state.json", record("gamma-feed", "GAMMA-NEXT draw the page", workers=[]))
    return root


def open_worktree(top):
    root = released(top)
    git(root, "worktree", "add", "-q", "-b", "wt/alpha-feed", str(top / A))
    git(top / A, "commit", "-q", "--allow-empty", "-m", "more work")
    put(root, ".bee/runtime/worktree-grants.json", {A: True})
    put(top / A, ".bee/state.json", record(A, A_NEXT, workers=[]))
    return root


def archived_cell(top):
    root = released(top)
    cell(root, "alpha-0", A, "capped")
    kept = root / ".bee/cells/archive" / A
    kept.mkdir(parents=True)
    (root / ".bee/cells/alpha-0.json").rename(kept / "alpha-0.json")
    return root


def relocate(top):
    for name in ("gamma-feed", A):
        link = top / name / ".git"
        if link.is_file():
            home = top / "repo" / ".git" / "worktrees" / name
            link.write_text(f"gitdir: {home}\n")
            (home / "gitdir").write_text(f"{link}\n")


class Case:
    def __init__(self, key, title, build, sid=NEW_SESSION, source="startup", worker=False, cwd="repo", prepare=(),
                 dropped=(), checks=()):
        self.key, self.title, self.build, self.sid = key, title, build, sid
        self.source, self.worker, self.cwd, self.checks = source, worker, cwd, checks
        self.prepare, self.dropped = prepare, set(dropped)


def has(surface, *texts):
    return [(surface, text, True) for text in texts]


def lacks(surface, *texts):
    return [(surface, text, False) for text in texts]


NO_TASK_BLOCK = has("init", "no task is bound to this session") + lacks(
    "init", *DEBT_HEADINGS, A_HANDOFF, B_NEXT, "OLD-DECISION", "OLD-PATTERN") + lacks(
    "prompt", A_NEXT, A_HANDOFF, B_NEXT, B, NUDGE)

CASES = [
    Case("sha", "SHA question, no task, one other live bound session", sha_question,
         checks=NO_TASK_BLOCK + has("init", "upkeep due", A, "never auto-resume", "dispatch prepare", "make test")),
    Case("new", "New session, no task, a live question on A", new_session,
         checks=NO_TASK_BLOCK + has("init", A_QUESTION, f"feature {A}") + has("orient", A_QUESTION)),
    Case("takeover", "Takeover of A with a parked cell, debt of A and debt of B", takeover,
         checks=has("init", A_HANDOFF, "alpha-1", "Roles:") + lacks("init", "beta-1", "old-1")
         + has("orient", "1 parked cell(s)", "scribing debt: 1")),
    Case("released", "Release contradiction: merge wait of A, all commits in v1.0.0", released,
         checks=has("init", "v1.0.0", "merge wait is over") + has("prompt", "v1.0.0", "merge wait is over")
         + lacks("prompt", A_NEXT) + has("orient", '"standing": "settled"', A_NEXT)),
    Case("noproof", "No proof: one capped cell with no commit, the branch is gone", no_proof,
         checks=has("prompt", "needs a check", "alpha-2 records no commit") + lacks("prompt", "merge wait is over")
         + has("init", "needs a check") + lacks("init", "merge wait is over")
         + has("orient", '"standing": "unverified"')),
    Case("worker", "Worker boot, BEE_HERDING_WORKER=1", sha_question, worker=True),
    Case("blockers", "Settled wait with a question, a gate, a handoff, a debt and a due trigger", settled_with_blockers,
         checks=has("init", "merge wait is over", A_QUESTION, A_HANDOFF, "alpha-1")
         + has("prompt", "merge wait is over", "handoff: present it and WAIT", "gate pending: shape", "triggers due: 1")
         + has("orient", "pending handoff", A_QUESTION, "scribing debt: 1", "1 trigger(s) due")),
    Case("ahead", "One commit of A is not in HEAD", commit_ahead,
         checks=has("prompt", A_NEXT) + lacks("prompt", "merge wait is over", "needs a check")
         + has("orient", '"standing": "current"')),
    Case("openwt", "All recorded commits are in v1.0.0, a granted worktree of A has more work", open_worktree,
         checks=has("prompt", A_NEXT) + lacks("prompt", "merge wait is over")
         + lacks("orient", '"standing": "settled"')),
    Case("archived", "An archived cell of A has no commit, the branch is gone", archived_cell,
         checks=has("prompt", "needs a check", "alpha-0 records no commit") + lacks("prompt", "merge wait is over")),
    Case("nogit", "The same record in a folder with no git", no_git,
         checks=lacks("prompt", "merge wait is over") + lacks("orient", '"standing": "settled"')),
    Case("noid", "No session id, one live session bound to B", sha_question, sid=None,
         checks=NO_TASK_BLOCK + lacks("orient", "Principles (class=", B_NEXT)),
    Case("backlog", "The SHA case with the layer backlog on",
         lambda top: sha_question(top, layers=["core", "project", "task", "backlog"]),
         checks=has("init", *DEBT_HEADINGS)),
    Case("alllayers", "The `noid` case with each of the five layers on",
         lambda top: sha_question(top, layers=["core", "project", "task", "reference", "backlog"]), sid=None,
         checks=has("init", "### Command surface", *DEBT_HEADINGS)),
    Case("compact", "Compaction of a session bound to B, state.json names A", anchors, source="compact",
         checks=has("init", B_REQUEST) + lacks("init", A_REQUEST)),
    Case("compactnew", "Compaction of a session with no task", anchor_no_task, source="compact",
         checks=lacks("init", A_REQUEST, B_REQUEST)),
    Case("anchorset", "Session bound to B stores its request with `bee intent set`, then sends a prompt", own_lane,
         prepare=("intent", "set", "--request", B_REQUEST, "--acceptance", "done"),
         checks=lacks("prompt", NUDGE)),
    Case("handed", "Handed-out branches, no task", handed_out,
         checks=has("init", "[handoff_check] 2 unmet handoff(s)") + lacks("init", "row-merged", "row-lost", "row-other")),
    Case("handedtask", "Handed-out branches, bound to A", lambda top: handed_out(top, A),
         checks=has("init", "row-lost run", "1 other unmet handoff(s)") + lacks("init", "row-merged", "row-other")),
    Case("planned", "Planned-next handoff, fresh startup", planned_next,
         checks=has("init", "PLANNED-NEXT ADOPTED", "alpha-9")),
    Case("broken", "The session is bound to a lane that is not there", broken_binding,
         dropped=["pending handoff — surface it to the user and wait"],
         checks=has("init", "broken lane binding", "lost-lane") + lacks("init", "no task is bound")
         + has("prompt", "broken lane binding") + has("orient", "broken lane binding")),
    Case("worktree", "A session in a granted linked worktree, lanes in main", linked_worktree, cwd="gamma-feed",
         checks=has("init", "Feature: gamma-feed") + lacks("init", "Route: not bound to this session")),
]


def invoke(program, args, cwd, env, stdin=""):
    began = time.perf_counter()
    done = subprocess.run([str(program), *args], cwd=cwd, env=env, input=stdin.encode(), capture_output=True,
                          timeout=60)
    return {"out": done.stdout.decode(), "err": done.stderr.decode(), "code": done.returncode,
            "ms": (time.perf_counter() - began) * 1000}


def hook(program, name, cwd, env, sid, source):
    event = "SessionStart" if name == "session-init" else "UserPromptSubmit"
    payload = {"hook_event_name": event, "cwd": str(cwd)}
    if name == "session-init":
        payload["source"] = source
    else:
        payload["prompt"] = "which SHA is released?"
    if sid:
        payload["session_id"] = sid
    return invoke(program, ["hook", name], cwd, env, json.dumps(payload))


def block_name(line):
    text = re.sub(r"^#+\s*", "", line).strip("- ")
    if text.startswith("bee v"):
        return "head (version, doctrine, state)"
    text = re.split(r"[:`(]| — ", text)[0].strip()
    return re.sub(r"\s*\d+.*$", "", text)[:48] or "(text)"


def split_blocks(text):
    blocks, current = [], []
    for line in text.split("\n"):
        if current and (not line.strip() or line.startswith("#")):
            blocks.append(current)
            current = []
        if line.strip():
            current.append(line)
    if current:
        blocks.append(current)
    return [(block_name(b[0]), "\n".join(b)) for b in blocks]


def measured(text):
    return {"bytes": len(text.encode()), "chars": len(text)}


def surfaces(program, case, top):
    home = top / "home"
    extra = {"BEE_HERDING_WORKER": "1"} if case.worker else {}
    env = child_env(home, **extra)
    cwd = top / case.cwd
    init = hook(program, "session-init", cwd, env, case.sid, case.source)
    prompt = hook(program, "prompt-context", cwd, env, case.sid, case.source)
    return {"init": init, "prompt": prompt}


def queries(program, case, top):
    extra = {"BEE_SESSION_ID": case.sid} if case.sid else {}
    env = child_env(top / "home", **extra)
    cwd = top / case.cwd
    return {"orient": invoke(program, ["orient", "--json"], cwd, env),
            "upkeep": invoke(program, ["upkeep", "due", "--json"], cwd, env),
            "context": invoke(program, ["report", "context", "--preamble", "--json"], cwd, env)}


def run_case(programs, case, work):
    template = work / case.key / "template"
    case.build(template)
    trees = {}

    def tree(side, run):
        return work / case.key / f"{side}{run}"

    for run in [*range(RUNS), "query"]:
        for side in programs:
            copy = tree(side, run)
            shutil.copytree(template, copy, symlinks=True)
            relocate(copy)
            trees[(side, run)] = copy
            (copy / "home").mkdir()
            if case.prepare:
                env = child_env(copy / "home", BEE_SESSION_ID=case.sid)
                invoke(programs[side], case.prepare, copy / case.cwd, env)
    result = {side: {} for side in programs}
    times = {side: {"init": [], "prompt": []} for side in programs}
    for run in range(RUNS):
        for side, program in programs.items():
            got = surfaces(program, case, trees[(side, run)])
            for name, value in got.items():
                times[side][name].append(value["ms"])
            if run == 0:
                result[side] = got
    for side, program in programs.items():
        result[side].update(queries(program, case, trees[(side, "query")]))
    return case, result, times


def packet(run):
    try:
        return json.loads(run["out"])
    except ValueError:
        return {}


def orient_facts(run):
    data = packet(run)
    data = data.get("data", data)
    work, following = data.get("work", {}), data.get("next", {})
    return {"blockers": work.get("blockers", []), "upkeep": work.get("upkeep", []), "next": following,
            "principles": data.get("principles", []), "code": run["code"]}


def upkeep_facts(run):
    data = packet(run)
    data = data.get("data", data)
    rows = data.get("items", [])
    due = [r.get("kind") for r in rows if r.get("due")]
    info = [f"{r.get('kind')}: {i.get('detail')}" for r in rows for i in r.get("info", [])]
    return {"due": due, "info": info, "code": run["code"], "any_due": data.get("any_due")}


def context_facts(run):
    data = packet(run)
    data = data.get("data", data)
    data = data.get("preamble", data)
    return {"layers": {r["layer"]: r["bytes"] for r in data.get("layers", [])},
            "modes": {r["mode"]: r["bytes"] for r in data.get("modes", [])}, "code": run["code"]}


def pair_checks(case, got):
    orient = {s: orient_facts(got[s]["orient"]) for s in got}
    due = {s: upkeep_facts(got[s]["upkeep"]) for s in got}
    full = context_facts(got["new"]["context"])
    return [
        ("orient: old blockers = new blockers + upkeep",
         set(orient["old"]["blockers"]) - case.dropped == set(orient["new"]["blockers"] + orient["new"]["upkeep"])),
        ("exit codes of orient and upkeep are the same",
         orient["old"]["code"] == orient["new"]["code"] and due["old"]["code"] == due["new"]["code"]),
        ("upkeep: the due kinds are the same",
         (due["old"]["due"], due["old"]["any_due"]) == (due["new"]["due"], due["new"]["any_due"])),
    ] + ([("report context: mode full has the bytes of the hook with all layers on",
           full["modes"].get("full") == measured(got["new"]["init"]["out"])["bytes"])]
         if case.key == "alllayers" else [])


def check(case, got):
    lines = []
    for surface, text, wanted in case.checks:
        ok = (text in got["new"][surface]["out"]) == wanted
        before = (text in got["old"][surface]["out"]) == wanted
        lines.append((ok, before, surface, "has" if wanted else "lacks", text))
    return lines


def table(head, rows):
    clean = [[str(c).replace("|", "\\|").replace("\n", " ") for c in row] for row in rows]
    return "\n".join(["| " + " | ".join(head) + " |", "|" + "---|" * len(head)]
                     + ["| " + " | ".join(row) + " |" for row in clean])


def block_table(before, after):
    old, new = split_blocks(before), split_blocks(after)
    names = [n for n, _ in old] + [n for n, _ in new if n not in {m for m, _ in old}]
    rows = []
    for name in dict.fromkeys(names):
        sizes = []
        for side in (old, new):
            text = [t for n, t in side if n == name]
            size = [sum(measured(t)[k] for t in text) for k in ("bytes", "chars")]
            sizes.append("-" if not text else f"{size[0]} / {size[1]}")
        rows.append([name, *sizes])
    total = [measured(t) for t in (before, after)]
    rows.append(["**whole output**", *[f"**{t['bytes']} / {t['chars']}**" for t in total]])
    return table(["Block", "Old bytes / chars", "New bytes / chars"], rows)


def main_checkout(programs, root, out):
    dropped = ("BEE_", "PASEO_", "CLAUDE_CODE_", "WAGGLEDANCE_")
    env = {k: v for k, v in os.environ.items() if not k.startswith(dropped)}
    env["WAGGLEDANCE_ROLE"] = "leader"

    def state():
        status = subprocess.run(["git", "status", "--porcelain"], cwd=root, capture_output=True, text=True).stdout
        return status, sorted(p.name for p in (root / ".bee" / "sessions").glob("*.json"))

    before = state()
    got, times = {}, {}
    for side, program in programs.items():
        runs = [hook(program, "session-init", root, env, None, "startup") for _ in range(RUNS)]
        got[side], times[side] = runs[0]["out"], statistics.median(r["ms"] for r in runs)
    after = state()
    out.append("\n## Real main checkout, `hook session-init`, no session_id\n")
    out.append(block_table(got["old"], got["new"]))
    out.append(f"\nMedian of {RUNS} runs: old {times['old']:.0f} ms, new {times['new']:.0f} ms.")
    out.append(f"\n`git status --porcelain` the same before and after: {before[0] == after[0]}. "
               f"Session files the same before and after: {before[1] == after[1]}.")
    out.append("\nFull new text:\n\n~~~text\n" + got["new"] + "\n~~~")
    return before[0] == after[0]


def query_table(got):
    orient = {s: orient_facts(got[s]["orient"]) for s in got}
    due = {s: upkeep_facts(got[s]["upkeep"]) for s in got}
    size = {s: context_facts(got[s]["context"]) for s in got}

    def row(name, pick):
        return [name, *[pick(s) for s in ("old", "new")]]

    def listed(items):
        return "<br>".join(i[:110] for i in items) or "none"

    return table(["`orient --json`, `upkeep due --json`, `report context --json`", "Old", "New"], [
        row("blockers", lambda s: listed(orient[s]["blockers"])),
        row("upkeep", lambda s: listed(orient[s]["upkeep"])),
        row("next.action", lambda s: orient[s]["next"].get("action")),
        row("next.standing, source", lambda s: f"{orient[s]['next'].get('standing')}, {orient[s]['next'].get('source')}"),
        row("next.stored", lambda s: orient[s]["next"].get("stored")),
        row("next.command", lambda s: orient[s]["next"].get("command")),
        row("principles", lambda s: orient[s]["principles"][0] if orient[s]["principles"] else "none"),
        row("upkeep due kinds", lambda s: listed(due[s]["due"])),
        row("upkeep info rows", lambda s: listed(due[s]["info"])),
        row("context modes, bytes", lambda s: size[s]["modes"]),
        row("context layers, bytes", lambda s: size[s]["layers"])])


def write_report(results, out):
    summary, passed = [], True
    for case, got, times in results:
        sizes = {s: {n: measured(got[s][n]["out"])["bytes"] for n in ("init", "prompt")} for s in got}
        ms = {s: {n: statistics.median(times[s][n]) for n in ("init", "prompt")} for s in got}
        summary.append([case.key, sizes["old"]["init"], sizes["new"]["init"], sizes["old"]["prompt"],
                        sizes["new"]["prompt"], f"{ms['old']['init']:.1f}", f"{ms['new']['init']:.1f}",
                        f"{ms['old']['prompt']:.1f}", f"{ms['new']['prompt']:.1f}"])
    out.append("## Whole output per case (measured)\n")
    out.append(table(["Case", "init old B", "init new B", "prompt old B", "prompt new B", "init old ms",
                      "init new ms", "prompt old ms", "prompt new ms"], summary))
    for case, got, _ in results:
        out.append(f"\n## Case `{case.key}`: {case.title}\n")
        out.append("`hook session-init`\n\n" + block_table(got["old"]["init"]["out"], got["new"]["init"]["out"]))
        out.append("\n`hook prompt-context`\n")
        out.extend(f"- {side}: {measured(got[side]['prompt']['out'])['bytes']} bytes\n\n~~~text\n"
                   f"{got[side]['prompt']['out']}\n~~~" for side in ("old", "new"))
        codes = {s: [got[s][n]["code"] for n in ("init", "prompt", "orient", "upkeep")] for s in got}
        out.append(f"\nExit codes of init, prompt, orient, upkeep: old {codes['old']}, new {codes['new']}.")
        if case.worker:
            hashes = {s: hashlib.sha256(got[s]["init"]["out"].encode()).hexdigest() for s in got}
            same = hashes["old"] == hashes["new"] and got["new"]["init"]["out"] != ""
            passed &= same
            out.append(f"\nsha256 old `{hashes['old']}`, new `{hashes['new']}`, same: {same}.")
            continue
        out.append("\n" + query_table(got))
        rows = check(case, got)
        pairs = pair_checks(case, got)
        passed &= all(r[0] for r in rows) and all(ok for _, ok in pairs)
        out.append("\n" + table(["New", "Old", "Surface", "Must", "Text"],
                                [["pass" if r[0] else "**FAIL**", "pass" if r[1] else "fail", *r[2:]] for r in rows]))
        out.append("\n" + table(["Old against new", "Result"], [[n, "same" if ok else "**DIFFERENT**"] for n, ok in pairs]))
    return passed


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--old", required=True, type=Path)
    parser.add_argument("--new", required=True, type=Path)
    parser.add_argument("--main", type=Path)
    parser.add_argument("--out", required=True, type=Path)
    parser.add_argument("--texts", type=Path)
    args = parser.parse_args()
    programs = {"old": args.old.resolve(), "new": args.new.resolve()}
    with tempfile.TemporaryDirectory(prefix="bee-compare-") as tmp:
        with ThreadPoolExecutor(max_workers=3) as pool:
            results = list(pool.map(lambda case: run_case(programs, case, Path(tmp)), CASES))
        out = []
        passed = write_report(results, out)
        if args.main:
            passed &= main_checkout(programs, args.main.resolve(), out)
        args.out.write_text("\n".join(out) + "\n")
        if args.texts:
            args.texts.mkdir(parents=True, exist_ok=True)
            for case, got, _ in results:
                for side in got:
                    for name, run in got[side].items():
                        (args.texts / f"{case.key}.{side}.{name}.txt").write_text(run["out"] + run["err"])
    for case, got, _ in results:
        for name, ok in pair_checks(case, got) if not case.worker else []:
            if not ok:
                print(f"DIFFERENT {case.key} {name}")
        for ok, _before, surface, verb, text in check(case, got) if not case.worker else []:
            if not ok:
                print(f"FAIL {case.key} {surface} {verb} {text!r}")
    print("all expectations of the new program hold" if passed else "some expectations do not hold")
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
