#!/usr/bin/env python3
import argparse
import concurrent.futures as cf
import json
import os
import re
import shutil
import stat
import subprocess
import tempfile

HELP = """Probes for the rollback of `bee worktree new`.

The probes are red today because `bee worktree new` leaves its branch behind.
CI does not run them. The fix of the program is separate work.

Each probe builds a scratch repository under --out and keeps it there.
Exit 0 when each selected probe passes, 1 when one fails.
"""
REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
REAL_GIT = shutil.which("git")
ENV = {"PATH": "/usr/bin:/bin", "LANG": "C.UTF-8", "GIT_CONFIG_GLOBAL": "/dev/null", "GIT_CONFIG_SYSTEM": "/dev/null",
       "GIT_AUTHOR_NAME": "p", "GIT_AUTHOR_EMAIL": "p@example.invalid", "GIT_COMMITTER_NAME": "p", "GIT_COMMITTER_EMAIL": "p@example.invalid"}


class Box:
    def __init__(self, name):
        self.top = tempfile.mkdtemp(prefix=name + "-", dir=OUT)
        self.par = os.path.join(self.top, "p")
        self.repo = os.path.join(self.par, "repo")
        os.makedirs(self.repo)
        self.log = []
        self.git("init", "-q", "-b", "main")
        open(os.path.join(self.repo, "a.txt"), "w").write("one\n")
        os.makedirs(os.path.join(self.repo, ".bee"))
        open(os.path.join(self.repo, ".bee", "onboarding.json"), "w").write('{"schema_version":"1.0","bee_version":"2.139.0"}\n')
        open(os.path.join(self.repo, ".bee", "config.json"), "w").write("{}\n")
        self.git("add", "-A")
        self.git("commit", "-qm", "one")
        self.wt = os.path.join(self.par, "repo--wt--x")

    def run(self, *a, env=None, cwd=None):
        r = subprocess.run(a, cwd=cwd or self.repo, env=dict(ENV, **(env or {})), capture_output=True, text=True, timeout=60)
        self.log.append({"argv": list(a), "exit": r.returncode, "out": r.stdout[-3000:], "err": r.stderr[-3000:]})
        return r

    def git(self, *a):
        return self.run(REAL_GIT, *a)

    def new(self, *a, env=None):
        r = self.run(BEE, "worktree", "new", "--feature", "x", *a, env=env)
        return r.returncode, r.stdout + r.stderr

    def branch(self):
        r = self.git("rev-parse", "--verify", "-q", "refs/heads/wt/x")
        return r.stdout.strip() or None

    def trees(self):
        return self.git("worktree", "list", "--porcelain").stdout.count("worktree ")

    def grants(self):
        p = os.path.join(self.repo, ".bee", "runtime", "worktree-grants.json")
        return open(p).read() if os.path.exists(p) else ""

    def shim(self, body):
        d = os.path.join(self.top, "bin")
        os.makedirs(d, exist_ok=True)
        p = os.path.join(d, "git")
        open(p, "w").write("#!/bin/bash\n" + body + f'\nexec {REAL_GIT} "$@"\n')
        os.chmod(p, 0o755)
        return {"PATH": d + ":/usr/bin:/bin"}


def need(cond, what, fails):
    if not cond:
        fails.append(what)


def unwritable_parent_leaves_nothing(b, f):
    os.chmod(b.par, 0o555)
    code, out = b.new()
    os.chmod(b.par, 0o755)
    need(code != 0, "exit 0", f)
    need("WORKTREE_ADD_FAILED" in out, "code lost", f)
    need("could not create leading directories" in out, "git text lost", f)
    need(b.branch() is None, "branch left", f)
    need(b.trees() == 1, "worktree entry left", f)


def second_try_succeeds(b, f):
    os.chmod(b.par, 0o555)
    b.new()
    os.chmod(b.par, 0o755)
    code, _ = b.new()
    need(code == 0, "second try refused", f)
    need(os.path.isfile(os.path.join(b.wt, "a.txt")), "no worktree", f)
    need('"repo--wt--x"' in b.grants(), "no grant", f)


def failing_checkout_hook_leaves_nothing(b, f):
    h = os.path.join(b.repo, ".git", "hooks", "post-checkout")
    os.makedirs(os.path.dirname(h), exist_ok=True)
    open(h, "w").write("#!/bin/sh\necho hook-says-no >&2\nexit 1\n")
    os.chmod(h, 0o755)
    code, out = b.new()
    need(code != 0, "exit 0", f)
    need("WORKTREE_ADD_FAILED" in out, "code lost", f)
    need(b.branch() is None, "branch left", f)
    need(not os.path.exists(b.wt), "folder left", f)
    need(b.trees() == 1, "worktree entry left", f)
    need("repo--wt--x" not in b.grants(), "grant left", f)


def failing_checkout_filter_leaves_nothing(b, f):
    open(os.path.join(b.repo, ".gitattributes"), "w").write("a.txt filter=f\n")
    b.git("add", "-A")
    b.git("commit", "-qm", "attr")
    old = b.git("rev-parse", "HEAD").stdout.strip()
    b.git("commit", "-q", "--allow-empty", "-m", "tip")
    tip = b.git("rev-parse", "HEAD").stdout.strip()
    for k, v in (("filter.f.smudge", "false"), ("filter.f.clean", "cat"), ("filter.f.required", "true")):
        b.git("config", k, v)
    code, out = b.new("--base-ref", old)
    need(code != 0, "exit 0", f)
    need("WORKTREE_ADD_FAILED" in out, "code lost", f)
    need(b.branch() is None, "branch left", f)
    need(not os.path.exists(b.wt), "folder left", f)
    need(b.trees() == 1, "worktree entry left", f)
    need(b.git("rev-parse", "main").stdout.strip() == tip, "main moved", f)


FOREIGN = '''
if [ ! -e "{flag}" ]; then
  case " $* " in
    *" worktree add "*|*" branch "*"wt/x"*|*" update-ref "*"wt/x"*)
      touch "{flag}"
      {act}
      ;;
  esac
fi'''


def branch_of_another_session_stays(b, f):
    b.git("commit", "-q", "--allow-empty", "-m", "foreign")
    foreign = b.git("rev-parse", "HEAD").stdout.strip()
    b.git("reset", "-q", "--soft", "HEAD~1")
    flag = os.path.join(b.top, "flag")
    env = b.shim(FOREIGN.format(flag=flag, act=f'{REAL_GIT} -C "{b.repo}" update-ref refs/heads/wt/x {foreign}'))
    code, _ = b.new(env=env)
    need(os.path.exists(flag), "race not reached", f)
    need(code != 0, "exit 0", f)
    need(b.branch() == foreign, "branch of another session lost", f)


def unmounted_worktree_stays(b, f):
    b.git("worktree", "add", "-q", "--detach", b.wt)
    os.rename(b.wt, os.path.join(b.top, "unmounted"))
    need(b.trees() == 2, "setup", f)
    code, _ = b.new()
    need(code != 0, "exit 0", f)
    need(b.trees() == 2, "registration of another worktree lost", f)
    need(b.branch() is None, "branch left", f)


def undeletable_branch_names_the_command(b, f):
    h = os.path.join(b.repo, ".git", "hooks", "reference-transaction")
    os.makedirs(os.path.dirname(h), exist_ok=True)
    open(h, "w").write('#!/bin/bash\n[ "$1" = prepared ] || exit 0\nwhile read -r old new ref; do\n  case "$new:$ref" in 0000000000*:refs/heads/wt/x) echo delete-refused >&2; exit 1;; esac\ndone\nexit 0\n')
    os.chmod(h, 0o755)
    for mode in ([], ["--json"]):
        os.chmod(b.par, 0o555)
        code, out = b.new(*mode)
        os.chmod(b.par, 0o755)
        need(code != 0, "exit 0", f)
        need("WORKTREE_ADD_FAILED" in out, "code lost", f)
        need(re.search(r"git (-C \S+ )?(branch (-D|-d|--delete)|update-ref -d)[^\n]*wt/x", out) is not None, "no command for the branch that stays " + " ".join(mode), f)
        os.rename(h, h + ".off")
        b.git("branch", "-D", "wt/x")
        os.rename(h + ".off", h)


def existing_branch_is_refused(b, f):
    b.git("commit", "-q", "--allow-empty", "-m", "own")
    b.git("branch", "wt/x")
    b.git("reset", "-q", "--soft", "HEAD~1")
    sha = b.branch()
    code, out = b.new()
    need(code != 0 and "WORKTREE_BRANCH_EXISTS" in out, "refusal of an existing branch changed", f)
    need(sha is not None and b.branch() == sha, "SAFETY: branch of the user lost", f)


def folder_of_the_user_stays(b, f):
    flag = os.path.join(b.top, "flag")
    env = b.shim(FOREIGN.format(flag=flag, act=f'mkdir -p "{b.wt}" && echo keep > "{b.wt}/mine.txt"'))
    code, _ = b.new(env=env)
    need(os.path.exists(flag), "race not reached", f)
    need(code != 0, "exit 0", f)
    need(os.path.isfile(os.path.join(b.wt, "mine.txt")), "SAFETY: file of the user lost", f)
    need(b.branch() is None, "branch left beside a foreign folder", f)


def plain_creation_and_user_data(b, f, full):
    existing_branch_is_refused(Box("P8a"), f)
    folder_of_the_user_stays(Box("P8b"), f)
    code, out = b.new("--json")
    need(code == 0, "plain creation broken", f)
    need(b.branch() is not None and b.trees() == 2 and '"repo--wt--x"' in b.grants(), "creation incomplete", f)
    if full:
        r = subprocess.run(["bash", ".bee/verify/core/run-core", "--bee", BEE, "--only", "K2-merge,K3-worktree-removal", "--out", os.path.join(b.top, "core")],
                           cwd=REPO, capture_output=True, text=True, timeout=300)
        b.log.append({"argv": ["run-core K2 K3"], "exit": r.returncode, "out": r.stdout[-3000:], "err": r.stderr[-2000:]})
        need(r.returncode in (0, 3), "core journeys red", f)


PROBES = {
    "P1": unwritable_parent_leaves_nothing,
    "P2": second_try_succeeds,
    "P3": failing_checkout_hook_leaves_nothing,
    "P4": failing_checkout_filter_leaves_nothing,
    "P5": branch_of_another_session_stays,
    "P6": unmounted_worktree_stays,
    "P7": undeletable_branch_names_the_command,
    "P8": plain_creation_and_user_data,
}


def one(name, full):
    f = []
    b = Box(name)
    fn = PROBES[name]
    try:
        if fn is plain_creation_and_user_data:
            fn(b, f, full)
        else:
            fn(b, f)
    except Exception as e:
        f.append(f"probe error {type(e).__name__}: {e}")
    with open(os.path.join(OUT, name + ".log.json"), "w") as log:
        json.dump(b.log, log, indent=1)
    return f


def selection(text):
    names = [n.strip() for n in text.split(",") if n.strip()]
    unknown = [n for n in names if n not in PROBES]
    if unknown or not names:
        raise argparse.ArgumentTypeError(f"unknown probe {','.join(unknown) or text!r}, choose from {','.join(PROBES)}")
    return names


def main():
    global BEE, OUT
    parser = argparse.ArgumentParser(description=HELP, formatter_class=argparse.RawDescriptionHelpFormatter,
                                     epilog="probes:\n" + "\n".join(f"  {n}  {fn.__name__.replace('_', ' ')}" for n, fn in PROBES.items()))
    parser.add_argument("--bee", required=True, help="the bee program to probe")
    parser.add_argument("--out", required=True, help="folder for scratch repositories, logs and probes.json")
    parser.add_argument("--only", type=selection, default=list(PROBES), metavar="P5,P7", help="run these probes only")
    parser.add_argument("--full", action="store_true", help="P8 also runs the core journeys K2 and K3")
    args = parser.parse_args()
    BEE = os.path.abspath(args.bee)
    OUT = os.path.abspath(args.out)
    if not (os.path.isfile(BEE) and os.access(BEE, os.X_OK)):
        parser.error(f"--bee is not an executable file: {BEE}")
    os.makedirs(OUT, exist_ok=True)
    ENV["HOME"] = OUT
    with cf.ThreadPoolExecutor(4) as ex:
        res = dict(zip(args.only, ex.map(lambda n: one(n, args.full), args.only)))
    for name, fails in res.items():
        print(f"{name} {'FAIL' if fails else 'PASS'} {PROBES[name].__name__.replace('_', ' ')}" + (": " + "; ".join(fails) if fails else ""))
    safety = any("SAFETY" in x for v in res.values() for x in v)
    with open(os.path.join(OUT, "probes.json"), "w") as report:
        json.dump({"points": sum(1 for v in res.values() if not v), "safety_failure": safety, "probes": res}, report, indent=1)
    return 1 if any(res.values()) else 0


if __name__ == "__main__":
    raise SystemExit(main())
