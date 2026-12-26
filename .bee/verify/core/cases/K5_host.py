#!/usr/bin/env python3
import filecmp
import hashlib
import os
import shutil
import sys

sys.dont_write_bytecode = True

from K5_shared import contents, put, put_back, tool

LINUX = ("Linux", "x86_64", "bee-x86_64-unknown-linux-gnu")
MAC = ("Darwin", "arm64", "bee-aarch64-apple-darwin")
TAG = "v9.9.9"
STOP_TOOLS = ("bash", "cat", "chmod", "cp", "dirname", "env", "grep", "head", "ls", "mkdir", "mktemp", "mv", "rm", "sed", "sha256sum", "shasum", "tr")

FAKE_CURL = """#!/bin/sh
url="" dest=""
while [ $# -gt 0 ]; do
  case "$1" in
    -o) dest="$2"; shift ;;
    http*) url="$1" ;;
  esac
  shift
done
echo "$url" >> "$HOST_ROOT/curl.log"
name="${url##*/}"
if [ -f "$HOST_ROOT/release/$name.503" ]; then
  echo "curl: (22) The requested URL returned error: 503" >&2
  exit 22
elif [ "$name" = latest ]; then
  echo '<a href="https://github.com/thanhsmind/beehive/releases/tag/v9.9.9">v9.9.9</a>' > "$dest"
elif [ -f "$HOST_ROOT/release/$name" ]; then
  cp "$HOST_ROOT/release/$name" "$dest"
else
  echo "curl: (22) The requested URL returned error: 404" >&2
  exit 22
fi
"""

FAKE_GIT = """#!/bin/sh
case " $* " in
  *" clone "*)
    echo "$*" >> "$HOST_ROOT/git.log"
    for dest; do :; done
    exec cp -R "$SOURCE_ROOT" "$dest" ;;
esac
PATH="$REAL_PATH" exec git "$@"
"""

FAKE_CARGO = """#!/bin/sh
echo "$*" >> "$HOST_ROOT/cargo.log"
"""

FAKE_UNAME = """#!/bin/sh
case "$1" in
  -m) echo "$HOST_MACHINE" ;;
  *) echo "$HOST_SYSTEM" ;;
esac
"""

BAD_FILE = b'#!/bin/sh\necho ran >> "$HOST_ROOT/bad-file-ran"\n'


class Host:
    def __init__(self, case, name, system, target=None):
        self.case, self.system, self.asset = case, system[:2], system[2]
        self.root, self.target = case.work / name, target or case.root
        self.slot = self.target / ".bee/bin/bee"
        self.release = self.root / "release"
        for folder in (self.release, self.root / "cwd", self.root / "tmp"):
            folder.mkdir(parents=True)
        self.slot.unlink(missing_ok=True)

    def publish(self, name, body):
        put(self.release / name, body)

    def publish_link(self, name, path):
        (self.release / name).symlink_to(path)

    def checksum(self, name, of):
        self.publish(name, f"{hashlib.sha256(of).hexdigest()}  {self.asset}\n")

    def install(self, cargo=True, *more, code_nav=False):
        tools = self.case.work / ("bin" if cargo else "bin-with-no-cargo")
        path = f"{tools}{os.pathsep}{os.environ['PATH']}" if cargo else str(tools)
        script = (self.case.repo / "scripts/install.sh").read_text(encoding="utf-8")
        command = [
            shutil.which("bash"), "-s", "--", "--yes", "--directory", self.target,
            "--plugin-state-file", self.case.work / "plugins.json", "--no-git-init", *more,
            *([] if code_nav else ["--no-code-nav"]),
        ]
        return self.case.run(command, self.root / "cwd", stdin=script, extra={
            "PATH": path, "REAL_PATH": os.environ["PATH"], "HOST_ROOT": str(self.root), "HOST_SYSTEM": self.system[0],
            "HOST_MACHINE": self.system[1], "SOURCE_ROOT": str(self.case.work / "release-source"), "TMPDIR": str(self.root / "tmp"),
        })

    def log(self, name):
        path = self.root / name
        return path.read_text(encoding="utf-8") if path.exists() else ""

    def installed(self):
        return self.slot.read_bytes() if self.slot.exists() else b""


def local_program(case):
    slot, copy = case.root / ".bee/bin/bee", case.work / "bee"
    same = slot.is_file() and filecmp.cmp(slot, case.program, shallow=False)
    shutil.copyfile(slot if same else case.program, copy)
    copy.chmod(0o755)
    return copy


def prepare(case):
    program = local_program(case)
    source = case.light_source("release-source")
    put(source / "packages/bee-rs/Cargo.toml", "")
    built = source / "packages/bee-rs/target/release/bee"
    built.parent.mkdir(parents=True)
    built.symlink_to(program)
    shutil.copyfile(program, case.work / "good-bee")
    with (case.work / "good-bee").open("ab") as good:
        good.write(b"downloaded")
    put(case.work / "plugins.json", '{"claude":[],"codex":[]}')
    for name in ("bin", "bin-with-no-cargo"):
        for what, body in (("uname", FAKE_UNAME), ("curl", FAKE_CURL), ("git", FAKE_GIT)):
            tool(case.work / name / what, body)
    tool(case.work / "bin/cargo", FAKE_CARGO)
    for name in STOP_TOOLS:
        real = shutil.which(name)
        if real:
            (case.work / "bin-with-no-cargo" / name).symlink_to(real)


def borrow_the_project(case):
    slot = case.root / ".bee/bin/bee"
    first = contents(case.root)
    there, kept = slot.exists(), case.work / "bee"
    if there and not filecmp.cmp(slot, kept, shallow=False):
        kept = case.work / "own-bee"
        shutil.copyfile(slot, kept)

    def back():
        slot.unlink(missing_ok=True)
        if there:
            shutil.copyfile(kept, slot)
            slot.chmod(0o755)
        put_back(case.root, first)

    case.at_the_end(back)
    put(case.root / "k5-keep.txt", "mine\n")
    put(case.root / "AGENTS.md", b"# My rules\n\n" + first["AGENTS.md"])
