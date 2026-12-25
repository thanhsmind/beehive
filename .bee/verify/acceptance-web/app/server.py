#!/usr/bin/env python3
import argparse
import hashlib
import hmac
import html
import json
import os
import secrets
import sqlite3
import sys
from contextlib import closing
from datetime import datetime, timezone
from http.cookies import SimpleCookie
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs

FAULTS = ("approve-old-version", "employee-can-approve", "state-lost-after-reload")

ACCOUNTS = (
    ("employee.test", "Lan Test", "employee", "ACCEPTANCE_WEB_EMPLOYEE_PASSWORD"),
    ("ceo.test", "Minh Test", "ceo", "ACCEPTANCE_WEB_CEO_PASSWORD"),
)

SCHEMA = """
CREATE TABLE people (
  login TEXT PRIMARY KEY, name TEXT NOT NULL, role TEXT NOT NULL CHECK (role IN ('employee', 'ceo')),
  salt BLOB NOT NULL, password_hash BLOB NOT NULL
);
CREATE TABLE sessions (token TEXT PRIMARY KEY, login TEXT NOT NULL REFERENCES people(login));
CREATE TABLE works (
  id INTEGER PRIMARY KEY, title TEXT NOT NULL, owner TEXT NOT NULL REFERENCES people(login),
  version INTEGER NOT NULL, state TEXT NOT NULL CHECK (state IN ('submitted', 'returned', 'approved'))
);
CREATE TABLE versions (
  work_id INTEGER NOT NULL REFERENCES works(id), version INTEGER NOT NULL, body TEXT NOT NULL,
  PRIMARY KEY (work_id, version)
);
CREATE TABLE history (
  id INTEGER PRIMARY KEY, work_id INTEGER NOT NULL, version INTEGER NOT NULL,
  action TEXT NOT NULL CHECK (action IN ('submitted', 'returned', 'approved')),
  actor TEXT NOT NULL REFERENCES people(login), note TEXT NOT NULL, at TEXT NOT NULL,
  FOREIGN KEY (work_id, version) REFERENCES versions(work_id, version)
);
CREATE TABLE outbox (
  id INTEGER PRIMARY KEY, work_id INTEGER NOT NULL REFERENCES works(id),
  recipient TEXT NOT NULL REFERENCES people(login), message TEXT NOT NULL,
  status TEXT NOT NULL CHECK (status = 'held')
);
"""


class Refused(Exception):
    def __init__(self, status, message):
        super().__init__(message)
        self.status = status


def password_hash(password, salt):
    return hashlib.scrypt(password.encode(), salt=salt, n=2**14, r=8, p=1)


class Store:
    def __init__(self, path):
        self.path = path

    def connect(self):
        db = sqlite3.connect(self.path, timeout=10)
        db.row_factory = sqlite3.Row
        db.execute("PRAGMA foreign_keys = ON")
        return closing(db)

    def create(self, passwords):
        with self.connect() as db, db:
            db.executescript(SCHEMA)
            for login, name, role, _ in ACCOUNTS:
                salt = secrets.token_bytes(16)
                db.execute(
                    "INSERT INTO people VALUES (?, ?, ?, ?, ?)",
                    (login, name, role, salt, password_hash(passwords[login], salt)),
                )


def record(db, work_id, version, action, actor, note=""):
    at = datetime.now(timezone.utc).isoformat(timespec="seconds")
    db.execute(
        "INSERT INTO history (work_id, version, action, actor, note, at) VALUES (?, ?, ?, ?, ?, ?)",
        (work_id, version, action, actor, note, at),
    )


def hold_notice(db, work_id, recipient, message):
    db.execute(
        "INSERT INTO outbox (work_id, recipient, message, status) VALUES (?, ?, ?, 'held')",
        (work_id, recipient, message),
    )


def ceo_login(db):
    return db.execute("SELECT login FROM people WHERE role = 'ceo'").fetchone()["login"]


def find_work(db, work_id):
    work = db.execute("SELECT * FROM works WHERE id = ?", (work_id,)).fetchone()
    if work is None:
        raise Refused(404, "There is no such work.")
    return work


def required(form, field):
    value = form.get(field, "").strip()
    if not value:
        raise Refused(400, f"The field {field} is empty.")
    return value


class Workflow:
    def __init__(self, store, fault):
        self.store = store
        self.fault = fault
        self.unsaved = {}

    def may_decide(self, person):
        return person["role"] == "ceo" or self.fault == "employee-can-approve"

    def submit(self, person, form):
        title, body = required(form, "title"), required(form, "body")
        if person["role"] != "employee":
            raise Refused(403, "Only the employee submits work.")
        with self.store.connect() as db, db:
            work_id = db.execute(
                "INSERT INTO works (title, owner, version, state) VALUES (?, ?, 1, 'submitted')",
                (title, person["login"]),
            ).lastrowid
            db.execute("INSERT INTO versions VALUES (?, 1, ?)", (work_id, body))
            record(db, work_id, 1, "submitted", person["login"])
            hold_notice(db, work_id, ceo_login(db), f"{title} was submitted")
        return work_id

    def resubmit(self, person, work_id, form):
        body = required(form, "body")
        with self.store.connect() as db, db:
            db.execute("BEGIN IMMEDIATE")
            work = find_work(db, work_id)
            if work["owner"] != person["login"]:
                raise Refused(403, "Only the owner submits this work again.")
            if work["state"] != "returned":
                raise Refused(409, "Only returned work can be submitted again.")
            version = work["version"] + 1
            db.execute("INSERT INTO versions VALUES (?, ?, ?)", (work_id, version, body))
            db.execute("UPDATE works SET version = ?, state = 'submitted' WHERE id = ?", (version, work_id))
            record(db, work_id, version, "submitted", person["login"])
            hold_notice(db, work_id, ceo_login(db), f"{work['title']} was submitted again")

    def decide(self, person, work_id, action, note):
        if not self.may_decide(person):
            raise Refused(403, "Only the CEO decides on work.")
        with self.store.connect() as db, db:
            db.execute("BEGIN IMMEDIATE")
            work = find_work(db, work_id)
            if work["state"] != "submitted":
                raise Refused(409, "Only submitted work can be decided.")
            version = work["version"]
            if action == "approved" and self.fault == "approve-old-version":
                version = max(1, version - 1)
            record(db, work_id, version, action, person["login"], note)
            hold_notice(db, work_id, work["owner"], f"{work['title']} was {action}")
            if action == "approved" and self.fault == "state-lost-after-reload":
                self.unsaved[work_id] = action
            else:
                db.execute("UPDATE works SET state = ? WHERE id = ?", (action, work_id))

    def view(self, work_id):
        with self.store.connect() as db:
            work = dict(find_work(db, work_id))
            work["owner_name"] = db.execute(
                "SELECT name FROM people WHERE login = ?", (work["owner"],)
            ).fetchone()["name"]
            work["body"] = db.execute(
                "SELECT body FROM versions WHERE work_id = ? AND version = ?", (work_id, work["version"])
            ).fetchone()["body"]
            work["history"] = db.execute(
                "SELECT h.*, p.name FROM history h JOIN people p ON p.login = h.actor WHERE work_id = ? ORDER BY h.id",
                (work_id,),
            ).fetchall()
        work["state"] = self.unsaved.pop(work_id, work["state"])
        return work


STYLE = """
body{font:16px/1.5 system-ui,sans-serif;max-width:52rem;margin:2rem auto;padding:0 1rem;color:#1c1c1c}
header{display:flex;gap:1rem;align-items:center;border-bottom:1px solid #bbb;padding-bottom:.75rem}
header form{margin-left:auto}label{display:block;margin:.75rem 0}input,textarea{display:block;width:100%;
box-sizing:border-box;font:inherit;padding:.4rem}button{font:inherit;padding:.4rem 1rem}table{border-collapse:collapse;
width:100%}td,th{border:1px solid #bbb;padding:.4rem;text-align:left}
"""

text = html.escape


def page(person, title, body):
    top = ""
    if person:
        top = (
            f'<header><a href="/">Work</a><a href="/outbox">Outbox</a>'
            f'<span>Signed in: <b data-field="person">{text(person["name"])}</b> ({text(person["role"])})</span>'
            f'<form method="post" action="/logout"><button>Sign out</button></form></header>'
        )
    return (
        f'<!doctype html><html lang="en"><meta charset="utf-8"><link rel="icon" href="data:,">'
        f"<title>{text(title)}</title><style>{STYLE}</style><body>{top}<h1>{text(title)}</h1>{body}</body></html>"
    )


def table(name, heads, rows):
    head = "".join(f"<th>{text(h)}</th>" for h in heads)
    lines = "".join("<tr>" + "".join(f"<td>{cell}</td>" for cell in row) + "</tr>" for row in rows)
    return f'<table data-table="{name}"><thead><tr>{head}</tr></thead><tbody>{lines}</tbody></table>'


LOGIN_FORM = """<form method="post" action="/login">
<label>Account <input name="login" autocomplete="off"></label>
<label>Password <input name="password" type="password" autocomplete="off"></label>
<button id="sign-in">Sign in</button></form>"""

SUBMIT_FORM = """<h2>Submit work</h2><form method="post" action="/works">
<label>Title <input name="title"></label><label>Text <textarea name="body"></textarea></label>
<button id="submit-work">Submit</button></form>"""


def works_page(store, person):
    with store.connect() as db:
        works = db.execute("SELECT * FROM works ORDER BY id").fetchall()
    rows = [
        (f'<a href="/works/{w["id"]}">{text(w["title"])}</a>', w["version"], text(w["state"])) for w in works
    ]
    form = SUBMIT_FORM if person["role"] == "employee" else ""
    return page(person, "Work", table("works", ("Title", "Version", "State"), rows) + form)


def work_page(workflow, person, work_id):
    work = workflow.view(work_id)
    body = (
        f'<p>Owner: <b data-field="owner">{text(work["owner_name"])}</b></p>'
        f'<p>Version: <b data-field="version">{work["version"]}</b></p>'
        f'<p>State: <b data-field="state">{text(work["state"])}</b></p>'
        f'<p data-field="body">{text(work["body"])}</p><h2>History</h2>'
    )
    body += table(
        "history",
        ("Action", "Version", "Person", "Note", "Time"),
        [(text(h["action"]), h["version"], text(h["name"]), text(h["note"]), text(h["at"])) for h in work["history"]],
    )
    if work["state"] == "submitted" and workflow.may_decide(person):
        body += (
            f'<h2>Decide</h2><form method="post" action="/works/{work_id}/return">'
            f'<label>What to change <textarea name="note"></textarea></label><button id="return-work">Return</button></form>'
            f'<form method="post" action="/works/{work_id}/approve"><button id="approve-work">Approve</button></form>'
        )
    if work["state"] == "returned" and work["owner"] == person["login"]:
        body += (
            f'<h2>Submit again</h2><form method="post" action="/works/{work_id}/resubmit">'
            f'<label>Text <textarea name="body"></textarea></label><button id="resubmit-work">Submit again</button></form>'
        )
    return page(person, work["title"], body)


def outbox_page(store, person):
    with store.connect() as db:
        notices = db.execute(
            "SELECT o.*, p.name FROM outbox o JOIN people p ON p.login = o.recipient ORDER BY o.id"
        ).fetchall()
    rows = [(n["work_id"], text(n["name"]), text(n["message"]), text(n["status"])) for n in notices]
    return page(person, "Outbox", table("outbox", ("Work", "To", "Message", "Status"), rows))


class Handler(BaseHTTPRequestHandler):
    server_version = "acceptance-web"

    def log_message(self, format, *args):
        sys.stderr.write(f"{self.command} {self.path} {args[1] if len(args) > 1 else ''}\n")

    def token(self):
        cookie = SimpleCookie(self.headers.get("Cookie", "")).get("session")
        return cookie.value if cookie else ""

    def person(self):
        with self.server.store.connect() as db:
            return db.execute(
                "SELECT p.* FROM sessions s JOIN people p ON p.login = s.login WHERE s.token = ?", (self.token(),)
            ).fetchone()

    def answer(self, status, content):
        data = content.encode()
        self.send_response(status)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.send_header("Content-Length", str(len(data)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(data)

    def redirect(self, location, cookie=None):
        self.send_response(303)
        self.send_header("Location", location)
        if cookie is not None:
            self.send_header("Set-Cookie", cookie)
        self.send_header("Content-Length", "0")
        self.end_headers()

    def guarded(self, action):
        person = self.person()
        try:
            action(person)
        except Refused as refusal:
            self.answer(refusal.status, page(person, "Refused", f'<p data-field="refusal">{text(str(refusal))}</p>'))

    def work_id(self, part):
        if not part.isdecimal():
            raise Refused(404, "There is no such page.")
        return int(part)

    def do_GET(self):
        self.guarded(self.get)

    def get(self, person):
        parts = self.path.strip("/").split("/")
        if person is None:
            self.answer(200, page(None, "Sign in", LOGIN_FORM))
        elif parts == [""]:
            self.answer(200, works_page(self.server.store, person))
        elif parts == ["outbox"]:
            self.answer(200, outbox_page(self.server.store, person))
        elif len(parts) == 2 and parts[0] == "works":
            self.answer(200, work_page(self.server.workflow, person, self.work_id(parts[1])))
        else:
            raise Refused(404, "There is no such page.")

    def do_POST(self):
        length = int(self.headers.get("Content-Length", "0"))
        fields = parse_qs(self.rfile.read(length).decode())
        form = {name: values[0] for name, values in fields.items()}
        self.guarded(lambda person: self.post(person, form))

    def post(self, person, form):
        parts = self.path.strip("/").split("/")
        workflow = self.server.workflow
        if parts == ["login"]:
            return self.sign_in(form)
        if person is None:
            raise Refused(401, "Sign in first.")
        if parts == ["logout"]:
            with self.server.store.connect() as db, db:
                db.execute("DELETE FROM sessions WHERE token = ?", (self.token(),))
            return self.redirect("/", "session=; Path=/; Max-Age=0")
        if parts == ["works"]:
            return self.redirect(f"/works/{workflow.submit(person, form)}")
        if len(parts) != 3 or parts[0] != "works":
            raise Refused(404, "There is no such page.")
        work_id, action = self.work_id(parts[1]), parts[2]
        if action == "resubmit":
            workflow.resubmit(person, work_id, form)
        elif action == "return":
            workflow.decide(person, work_id, "returned", required(form, "note"))
        elif action == "approve":
            workflow.decide(person, work_id, "approved", "")
        else:
            raise Refused(404, "There is no such page.")
        return self.redirect(f"/works/{work_id}")

    def sign_in(self, form):
        with self.server.store.connect() as db, db:
            person = db.execute("SELECT * FROM people WHERE login = ?", (form.get("login", ""),)).fetchone()
            given = password_hash(form.get("password", ""), person["salt"] if person else b"no such account")
            if person is None or not hmac.compare_digest(given, person["password_hash"]):
                refusal = '<p data-field="refusal">The account or the password is wrong.</p>'
                return self.answer(401, page(None, "Sign in", refusal + LOGIN_FORM))
            token = secrets.token_urlsafe(32)
            db.execute("INSERT INTO sessions VALUES (?, ?)", (token, person["login"]))
        return self.redirect("/", f"session={token}; Path=/; HttpOnly; SameSite=Strict")


def main():
    parser = argparse.ArgumentParser(description="Sample approval application on 127.0.0.1")
    parser.add_argument("--db", required=True, help="path of a new sqlite file")
    parser.add_argument("--fault", choices=FAULTS)
    args = parser.parse_args()
    missing = [variable for *_, variable in ACCOUNTS if not os.environ.get(variable)]
    if missing:
        parser.error("set " + " and ".join(missing))
    if os.path.exists(args.db):
        parser.error(f"{args.db} exists already")
    store = Store(args.db)
    store.create({login: os.environ[variable] for login, _, _, variable in ACCOUNTS})
    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    server.daemon_threads = True
    server.store = store
    server.workflow = Workflow(store, args.fault)
    print(json.dumps({"url": f"http://127.0.0.1:{server.server_port}"}), flush=True)
    server.serve_forever()


if __name__ == "__main__":
    main()
