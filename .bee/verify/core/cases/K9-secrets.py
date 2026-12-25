#!/usr/bin/env python3
import json
import os
import sys

sys.dont_write_bytecode = True

from K5_shared import holding, play, tool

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
    places = (root, os.environ["HOME"], os.environ["BEEHIVE_CONFIG_DIR"])
    found = [name for place in places for name in holding(place, secret)]
    case.same(f"{label}: no file holds it", found, [])


def log(case, root, **fields):
    words = {"decision": "Use the small queue", "rationale": "It is enough", "relation": "none", **fields}
    flags = [part for name, value in words.items() for part in (f"--{name}", value)]
    return case.bee(root, "decisions", "log", *flags, "--json")


def active(case, root):
    return case.need(case.bee(root, "decisions", "active", "--json"), "list the decisions").json()


def listed(answer):
    return answer if isinstance(answer, list) else next(v for v in answer.values() if isinstance(v, list))


def nothing_yet(case):
    for name, secret in SHAPES.items():
        found = holding(case.root, secret)
        if found:
            raise RuntimeError(f"the project held {name} before the case began: {found}")


def decisions(case):
    root = case.root
    said = log(case, root, decision=PLAIN, rationale=PLAIN, alternatives=PLAIN)
    case.check("a decision with near-secret words is accepted", said.code == 0, said.short())
    own = said.json()["id"]
    kept = [r for r in rows(root / ".bee/decisions.jsonl") if r["id"] == own]
    case.same("it is stored as written", [(r["decision"], r["rationale"], r["alternatives"]) for r in kept], [(PLAIN, PLAIN, PLAIN)])
    case.check("it comes back in the list", [r["id"] for r in listed(active(case, root))].count(own) == 1)
    before = (root / ".bee/decisions.jsonl").read_bytes()
    for name, secret in SHAPES.items():
        text = f"Connect with {secret} from now on"
        asks = {field: log(case, root, **{field: text}) for field in ("decision", "rationale", "alternatives", "scope")}
        asks["rejected"] = log(case, root, rejected=f"old-way: {text}")
        asks["supersede"] = case.bee(root, "decisions", "supersede", "--id", own, "--decision", text, "--rationale", "r", "--json")
        for field, said in asks.items():
            case.check(f"{name} in {field} is refused", said.code != 0 and "matches a secret pattern" in said.all, said.short())
            case.check(f"{name} in {field} is not printed", secret not in said.all, said.short())
        nowhere(case, root, f"{name} in a decision", secret)
    case.check("the store did not change", (root / ".bee/decisions.jsonl").read_bytes() == before)


def captures(case):
    root = case.root

    def add(text):
        return case.bee(root, "capture", "add", "--outcome", text, "--did", "0", "--area", "sample", "--files", "README.md", "--lane", "small", "--source", "agent", "--json")

    for name, secret in SHAPES.items():
        said = add(f"The login uses {secret}")
        case.check(f"{name} in a capture is refused", said.code != 0, said.short())
        nowhere(case, root, f"{name} in a capture", secret)
    said = add(PLAIN)
    case.check("a capture with near-secret words is accepted", said.code == 0, said.short())
    case.same("it is stored as written", [r.get("outcome") for r in rows(root / ".bee/capture-queue.jsonl")].count(PLAIN), 1)


def event(case, root, **fields):
    body = {"session_id": case.session, "cwd": str(root), **fields}
    return case.need(case.bee(root, "hook", "activity", stdin=json.dumps(body)), "the activity hook")


def prompts(case):
    root = case.root

    def ask(session, prompt):
        event(case, root, session_id=session, hook_event_name="UserPromptSubmit", prompt=prompt)
        work = json.loads((root / f".bee/sessions/{session}.json").read_text(encoding="utf-8")).get("work") or {}
        case.need(case.bee(root, "state", "session", "release", "--session-id", session, "--json"), "release the session")
        return work.get("title"), work.get("text")

    for number, (name, secret) in enumerate(SHAPES.items()):
        case.same(f"{name} in a prompt: the prompt is hidden", ask(f"k9-prompt-{number}", f"Deploy with {secret} now"), ("[redacted]", "[redacted]"))
        nowhere(case, root, f"{name} in a prompt", secret)
    case.same("an ordinary prompt is stored as written", ask("k9-prompt-plain", "Deploy the token page now")[1], "Deploy the token page now")


def failures(case):
    root = case.root
    for name in ONE_WORD:
        event(case, root, hook_event_name="PostToolUseFailure", tool_name="Bash", tool_use_id="t", error=f"k9 login failed with {SHAPES[name]} at step two")
        nowhere(case, root, f"{name} in a tool error", SHAPES[name])
    details = [r["detail"] for r in rows(root / ".bee/logs/errors.jsonl") if "k9 login" in str(r.get("detail"))]
    case.same("only the secret word is removed from each error row", details, ["k9 login failed with [redacted] at step two"] * len(ONE_WORD))


def rows_as_written(case):
    root = case.root
    said = case.bee(root, "backlog", "add", "--type", "friction", "--title", PLAIN, "--detail", PLAIN, "--severity", "P2", "--layer", "cli", "--json")
    case.check("a backlog row is accepted", said.code == 0, said.short())
    kept = next(r for r in rows(root / ".bee/backlog.jsonl") if r.get("title") == PLAIN)
    case.same("the backlog row is stored as written", (kept["title"], kept["detail"], kept["severity"], kept["layer"]), (PLAIN, PLAIN, "P2", "cli"))
    said = case.bee(root, "mailbox", "reflect", "--wrong", PLAIN, "--better", PLAIN, "--fix-at", "check", "--json")
    case.check("a mailbox row is accepted", said.code == 0, said.short())
    kept = next(r for r in rows(root / f".bee/human-mailbox/entries/{case.session}.jsonl") if r.get("what") == PLAIN)
    case.same("the mailbox row is stored as written", (kept["what"], kept["better"], kept["fix_at"]), (PLAIN, PLAIN, "check"))


def digest(case):
    root = case.root
    for name, secret in SHAPES.items():
        case.need(case.bee(root, "backlog", "add", "--type", "friction", "--title", f"Found {secret} here", "--severity", "P2", "--layer", "cli", "--json"), f"add a row with {name}")
    case.need(case.bee(root, "backlog", "add", "--type", "friction", "--title", "The k9 list is slow", "--severity", "P2", "--layer", "cli", "--json"), "add a plain row")
    said = case.need(case.bee(root, "feedback", "digest", "--json"), "build the digest")
    text = (root / ".bee/feedback-digest.json").read_text(encoding="utf-8")
    body = json.loads(text)
    case.same("the digest drops each row with a secret title", [d["reason"] for d in body["dropped"]], ["secret"] * len(SHAPES))
    case.check("the digest keeps the plain row as written", "The k9 list is slow" in [e["title"] for e in body["entries"]], text[:400])
    for name, secret in SHAPES.items():
        case.check(f"{name} is not in the digest", secret not in text and secret not in said.all)


def public_report(case):
    root = case.root
    calls = case.work / "gh-calls.log"
    tool(case.work / "gh-bin/gh", FAKE_GH)
    extra = {"PATH": f"{case.work / 'gh-bin'}{os.pathsep}{os.environ['PATH']}", "GH_STATE": str(calls)}

    def send(*more, **fields):
        words = {"title": "The k9 list is slow", "symptom": "s", "evidence": "e", "root-cause": "r", "command": "bee status", **fields}
        flags = [part for name, value in words.items() for part in (f"--{name}", value)]
        return case.bee(root, "report", "issue", *flags, "--json", *more, extra=extra)

    said = send("--dry-run")
    case.check("an ordinary report is accepted", said.code == 0 and "The k9 list is slow" in said.out, said.short())
    for name, secret in SHAPES.items():
        for field in ("title", "symptom", "evidence", "output"):
            said = send(**{field: f"It said {secret} twice"})
            case.check(f"{name} in the {field} of a public report is refused", said.code != 0 and secret not in said.all, said.short())
    case.check("nothing was sent", not calls.exists(), calls.read_text() if calls.exists() else "")


play(
    __file__,
    "a secret-shaped text never reaches the decision store, the capture queue, the prompt record, the error log, "
    "the digest or a public report, and an ordinary row is stored as written",
    nothing_yet, decisions, captures, prompts, failures, rows_as_written, public_report, digest,
)
