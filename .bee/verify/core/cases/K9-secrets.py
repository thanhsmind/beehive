#!/usr/bin/env python3
import json
import os
import sys

sys.dont_write_bytecode = True

from K5_shared import BEE_SESSION, holding, play, tool

SHAPES = {
    "an AWS key": "AKIA" + "IOSFODNN7" + "EXAMPLE",
    "a GitHub token": "ghp" + "_" + "a1B2c3D4e5" * 3,
    "an API key": "sk" + "-" + "a1B2c3D4e5" * 3,
    "a web token": "eyJ" + "hbGciOiJIUzI1NiJ9abc" + "." + "eyJzdWIiOiIxMjM0" + ".sig",
    "a password": "pass" + "word=" + "correct-horse-battery",
    "a private key": "-----BEGIN RSA " + "PRIVATE KEY-----",
}
ONE_WORD = [name for name in SHAPES if name != "a private key"]
PLAIN = "Keep the \u201ctoken\u201d budget \u2014 na\u00efve \\path \"quoted\", secret: yes, sk-short, AKIA2, 100%"
FAKE_GH = """#!/bin/sh
echo "$*" >> "$GH_STATE"
cat > /dev/null
echo https://github.com/example/example/issues/1
"""


def rows(path):
    return [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines() if line.strip()] if path.exists() else []


def nowhere(case, root, label, secret):
    found = holding(root, secret) + holding(case.work / "global-config", secret) + holding(case.work / "home", secret)
    case.same(f"{label}: no file holds it", found, [])


def log(case, root, **fields):
    words = {"decision": "Use the small queue", "rationale": "It is enough", "relation": "none", **fields}
    flags = [part for name, value in words.items() for part in (f"--{name}", value)]
    return case.bee(root, "decisions", "log", *flags, "--json")


def active(case, root):
    return case.need(case.bee(root, "decisions", "active", "--json"), "list the decisions").json()


def listed(answer):
    return answer if isinstance(answer, list) else next(v for v in answer.values() if isinstance(v, list))


def decisions(case):
    root = case.project("decisions")
    said = log(case, root, decision=PLAIN, rationale=PLAIN, alternatives=PLAIN)
    case.check("a decision with near-secret words is accepted", said.code == 0, said.short())
    kept = rows(root / ".bee/decisions.jsonl")
    case.same("it is stored as written", [(r["decision"], r["rationale"], r["alternatives"]) for r in kept], [(PLAIN, PLAIN, PLAIN)])
    case.check("it comes back in the list", len(listed(active(case, root))) == 1)
    before = (root / ".bee/decisions.jsonl").read_bytes()
    first = kept[0]["id"]
    for name, secret in SHAPES.items():
        text = f"Connect with {secret} from now on"
        asks = {field: log(case, root, **{field: text}) for field in ("decision", "rationale", "alternatives", "scope")}
        asks["rejected"] = log(case, root, rejected=f"old-way: {text}")
        asks["supersede"] = case.bee(root, "decisions", "supersede", "--id", first, "--decision", text, "--rationale", "r", "--json")
        for field, said in asks.items():
            case.check(f"{name} in {field} is refused", said.code != 0 and "matches a secret pattern" in said.all, said.short())
            case.check(f"{name} in {field} is not printed", secret not in said.all, said.short())
        nowhere(case, root, f"{name} in a decision", secret)
    case.check("the store did not change", (root / ".bee/decisions.jsonl").read_bytes() == before)


def captures(case):
    root = case.project("captures")

    def add(text):
        return case.bee(root, "capture", "add", "--outcome", text, "--did", "0", "--area", "sample", "--files", "README.md", "--lane", "small", "--source", "agent", "--json")

    for name, secret in SHAPES.items():
        said = add(f"The login uses {secret}")
        case.check(f"{name} in a capture is refused", said.code != 0, said.short())
        nowhere(case, root, f"{name} in a capture", secret)
    said = add(PLAIN)
    case.check("a capture with near-secret words is accepted", said.code == 0, said.short())
    case.same("it is stored as written", [r.get("outcome") for r in rows(root / ".bee/capture-queue.jsonl")], [PLAIN])


def event(case, root, **fields):
    body = {"session_id": BEE_SESSION, "cwd": str(root), **fields}
    return case.need(case.bee(root, "hook", "activity", stdin=json.dumps(body)), "the activity hook")


def prompts(case):
    for number, (name, secret) in enumerate(SHAPES.items()):
        root = case.project(f"prompt-{number}")
        event(case, root, hook_event_name="UserPromptSubmit", prompt=f"Deploy with {secret} now")
        work = json.loads((root / f".bee/sessions/{BEE_SESSION}.json").read_text(encoding="utf-8")).get("work") or {}
        case.same(f"{name} in a prompt: the prompt is hidden", (work.get("title"), work.get("text")), ("[redacted]", "[redacted]"))
        nowhere(case, root, f"{name} in a prompt", secret)
    root = case.project("prompt-plain")
    event(case, root, hook_event_name="UserPromptSubmit", prompt="Deploy the token page now")
    work = json.loads((root / f".bee/sessions/{BEE_SESSION}.json").read_text(encoding="utf-8")).get("work") or {}
    case.same("an ordinary prompt is stored as written", work.get("text"), "Deploy the token page now")


def failures(case):
    root = case.project("failures")
    for name in ONE_WORD:
        event(case, root, hook_event_name="PostToolUseFailure", tool_name="Bash", tool_use_id="t", error=f"login failed with {SHAPES[name]} at step two")
        nowhere(case, root, f"{name} in a tool error", SHAPES[name])
    details = [r["detail"] for r in rows(root / ".bee/logs/errors.jsonl")]
    case.same("only the secret word is removed from each error row", details, ["login failed with [redacted] at step two"] * len(ONE_WORD))


def rows_as_written(case):
    root = case.project("rows")
    said = case.bee(root, "backlog", "add", "--type", "friction", "--title", PLAIN, "--detail", PLAIN, "--severity", "P2", "--layer", "cli", "--json")
    case.check("a backlog row is accepted", said.code == 0, said.short())
    kept = rows(root / ".bee/backlog.jsonl")[-1]
    case.same("the backlog row is stored as written", (kept["title"], kept["detail"], kept["severity"], kept["layer"]), (PLAIN, PLAIN, "P2", "cli"))
    said = case.bee(root, "mailbox", "reflect", "--wrong", PLAIN, "--better", PLAIN, "--fix-at", "check", "--json")
    case.check("a mailbox row is accepted", said.code == 0, said.short())
    kept = rows(root / f".bee/human-mailbox/entries/{BEE_SESSION}.jsonl")[-1]
    case.same("the mailbox row is stored as written", (kept["what"], kept["better"], kept["fix_at"]), (PLAIN, PLAIN, "check"))


def digest(case):
    root = case.project("digest")
    for name, secret in SHAPES.items():
        case.need(case.bee(root, "backlog", "add", "--type", "friction", "--title", f"Found {secret} here", "--severity", "P2", "--layer", "cli", "--json"), f"add a row with {name}")
    case.need(case.bee(root, "backlog", "add", "--type", "friction", "--title", "The list is slow", "--severity", "P2", "--layer", "cli", "--json"), "add a plain row")
    said = case.need(case.bee(root, "feedback", "digest", "--json"), "build the digest")
    text = (root / ".bee/feedback-digest.json").read_text(encoding="utf-8")
    body = json.loads(text)
    case.same("the digest drops each row with a secret title", [d["reason"] for d in body["dropped"]], ["secret"] * len(SHAPES))
    case.check("the digest keeps the plain row as written", "The list is slow" in [e["title"] for e in body["entries"]], text[:400])
    for name, secret in SHAPES.items():
        case.check(f"{name} is not in the digest", secret not in text and secret not in said.all)


def public_report(case):
    root = case.project("report")
    calls = case.work / "gh-calls.log"
    tool(case.work / "gh-bin/gh", FAKE_GH)
    extra = {"PATH": f"{case.work / 'gh-bin'}{os.pathsep}{os.environ['PATH']}", "GH_STATE": str(calls)}

    def send(*more, **fields):
        words = {"title": "The list is slow", "symptom": "s", "evidence": "e", "root-cause": "r", "command": "bee status", **fields}
        flags = [part for name, value in words.items() for part in (f"--{name}", value)]
        return case.bee(root, "report", "issue", *flags, "--json", *more, extra=extra)

    said = send("--dry-run")
    case.check("an ordinary report is accepted", said.code == 0 and "The list is slow" in said.out, said.short())
    for name, secret in SHAPES.items():
        for field in ("title", "symptom", "evidence", "output"):
            said = send(**{field: f"It said {secret} twice"})
            case.check(f"{name} in the {field} of a public report is refused", said.code != 0 and secret not in said.all, said.short())
    case.check("nothing was sent", not calls.exists(), calls.read_text() if calls.exists() else "")


play(
    __file__,
    "a secret-shaped text never reaches the decision store, the capture queue, the prompt record, the error log, "
    "the digest or a public report, and an ordinary row is stored as written",
    decisions, captures, prompts, failures, rows_as_written, digest, public_report,
)
