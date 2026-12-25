#!/usr/bin/env python3
import hashlib
import os
import shutil
import sys

sys.dont_write_bytecode = True

from K5_shared import LIGHT_SKILL, play, put, tool, tree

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

BAD_FILE = b'#!/bin/sh\necho ran >> "$HOST_ROOT/bad-file-ran"\n'


def release_source(case):
    source = case.work / "release-source"
    if source.exists():
        return source
    (source / "packages/bee-rs/target/release").mkdir(parents=True)
    for real, copy, own in (
        (case.repo, source, ("packages", "skills", ".git", ".bee", ".ai-trash")),
        (case.repo / "packages", source / "packages", ("bee-rs",)),
    ):
        for entry in real.iterdir():
            if entry.name not in own:
                (copy / entry.name).symlink_to(entry)
    shutil.copytree(case.repo / LIGHT_SKILL, source / LIGHT_SKILL, symlinks=True)
    put(source / "packages/bee-rs/Cargo.toml", "")
    (source / "packages/bee-rs/target/release/bee").symlink_to(case.program)
    return source


class Host:
    def __init__(self, case, name, system):
        self.case, self.asset = case, system[2]
        self.root = case.work / name
        self.target, self.release, self.bin = self.root / "host", self.root / "release", self.root / "bin"
        self.source = release_source(case)
        for folder in (self.target, self.release, self.bin, self.root / "cwd", self.root / "tmp"):
            folder.mkdir(parents=True)
        tool(self.bin / "uname", f'#!/bin/sh\ncase "$1" in -m) echo {system[1]} ;; *) echo {system[0]} ;; esac\n')
        tool(self.bin / "curl", FAKE_CURL)
        tool(self.bin / "git", FAKE_GIT)
        tool(self.bin / "cargo", FAKE_CARGO)
        put(self.root / "plugins.json", '{"claude":[],"codex":[]}')
        put(self.target / "keep.txt", "mine\n")
        put(self.target / "AGENTS.md", "# My rules\n")

    def publish(self, name, body):
        put(self.release / name, body)

    def checksum(self, name, of):
        self.publish(name, f"{hashlib.sha256(of).hexdigest()}  {self.asset}\n")

    def install(self, cargo=True, *more):
        path = f"{self.bin}{os.pathsep}{os.environ['PATH']}"
        if not cargo:
            (self.bin / "cargo").unlink()
            for name in STOP_TOOLS:
                real = shutil.which(name)
                if real:
                    (self.bin / name).symlink_to(real)
            path = str(self.bin)
        script = (self.case.repo / "scripts/install.sh").read_text(encoding="utf-8")
        command = [
            shutil.which("bash"), "-s", "--", "--yes", "--directory", self.target,
            "--plugin-state-file", self.root / "plugins.json", "--no-git-init", *more,
        ]
        return self.case.run(command, self.root / "cwd", stdin=script, extra={
            "PATH": path, "REAL_PATH": os.environ["PATH"], "HOST_ROOT": str(self.root), "SOURCE_ROOT": str(self.source), "TMPDIR": str(self.root / "tmp"),
        })

    def log(self, name):
        path = self.root / name
        return path.read_text(encoding="utf-8") if path.exists() else ""

    def installed(self):
        path = self.target / ".bee/bin/bee"
        return path.read_bytes() if path.exists() else b""


def published_file(case):
    good = case.program.read_bytes() + b"downloaded"
    for system, sums in ((LINUX, "SHA256SUMS"), (MAC, f"{MAC[2]}.sha256"), (MAC, "SHA256SUMS")):
        label = f"{system[0]} with {sums}"
        host = Host(case, f"good-{system[0]}-{len(sums)}", system)
        host.publish(system[2], good)
        host.checksum(sums, good)
        said = host.install()
        case.check(f"{label}: the install ends well", said.code == 0 and "(checksum verified)" in said.all, said.short())
        case.check(f"{label}: the target holds the published file", host.installed() == good)
        case.same(f"{label}: no build ran", host.log("cargo.log"), "")
        case.same(f"{label}: the file of the user stays", (host.target / "keep.txt").read_text(), "mine\n")
        case.check(f"{label}: the rules of the user stay", (host.target / "AGENTS.md").read_text().startswith("# My rules\n"))


def refused_files(case):
    half = case.program.read_bytes()
    faults = {
        "a wrong checksum": lambda h, sums: (h.publish(h.asset, BAD_FILE), h.checksum(sums, b"other bytes")),
        "half a file": lambda h, sums: (h.publish(h.asset, half[: len(half) // 2]), h.checksum(sums, half)),
        "no checksum": lambda h, sums: h.publish(h.asset, BAD_FILE),
        "a checksum of another file only": lambda h, sums: (
            h.publish(h.asset, BAD_FILE), h.publish("SHA256SUMS", f"{hashlib.sha256(BAD_FILE).hexdigest()}  bee-of-another-system\n")),
        "a server error": lambda h, sums: (h.publish(h.asset, BAD_FILE), h.publish(f"{h.asset}.503", "")),
        "no file": lambda h, sums: None,
        "no release page": lambda h, sums: (h.publish(h.asset, BAD_FILE), h.checksum(sums, BAD_FILE), h.publish("latest.503", "")),
    }
    for system, sums in ((LINUX, "SHA256SUMS"), (MAC, f"{MAC[2]}.sha256")):
        for number, (fault, prepare) in enumerate(faults.items()):
            label = f"{system[0]} with {fault}"
            host = Host(case, f"stop-{system[0]}-{number}", system)
            prepare(host, sums)
            before = tree(host.target)
            said = host.install(cargo=False)
            case.check(f"{label} and no cargo: the install fails", said.code != 0 and "cargo is not on PATH" in said.all, said.short())
            case.same(f"{label} and no cargo: the project does not change", tree(host.target), before)
            case.same(f"{label}: the bad file never ran", host.log("bad-file-ran"), "")


def source_build(case):
    for system, sums in ((LINUX, "SHA256SUMS"), (MAC, f"{MAC[2]}.sha256")):
        label = f"{system[0]} with a wrong checksum and cargo"
        host = Host(case, f"build-{system[0]}", system)
        host.publish(host.asset, BAD_FILE)
        host.checksum(sums, b"other bytes")
        said = host.install()
        case.check(f"{label}: the mismatch is named", "CHECKSUM MISMATCH" in said.all, said.short())
        case.check(f"{label}: the install ends well from source", said.code == 0, said.short())
        case.check(f"{label}: the source is the release tag", f"--branch {TAG}" in host.log("git.log"), host.log("git.log"))
        case.check(f"{label}: the build ran", host.log("cargo.log").startswith("build --release"), host.log("cargo.log"))
        case.check(f"{label}: the target holds the built program", host.installed() == case.program.read_bytes())
        case.same(f"{label}: the bad file never ran", host.log("bad-file-ran"), "")


def linked_program(case):
    for kind in ("link", "hard link"):
        host = Host(case, f"linked-{kind[:4]}", LINUX)
        outside = host.root / "outside-bee"
        put(outside, "bytes of another checkout\n")
        slot = host.target / ".bee/bin/bee"
        slot.parent.mkdir(parents=True)
        slot.symlink_to(outside) if kind == "link" else os.link(outside, slot)
        said = host.install()
        case.check(f"a {kind} in place of the program: the install ends well", said.code == 0, said.short())
        case.check(f"a {kind}: the file behind it stays", outside.read_bytes() == b"bytes of another checkout\n", f"{outside.stat().st_size} other bytes")
        case.check(f"a {kind}: the target holds a real program", not slot.is_symlink() and slot.read_bytes() == case.program.read_bytes())
        case.same(f"a {kind}: no half-written program is left", [p.name for p in slot.parent.glob("bee*")], ["bee"])


def preview(case):
    host = Host(case, "preview", LINUX)
    good = case.program.read_bytes() + b"downloaded"
    host.publish(host.asset, good)
    host.checksum("SHA256SUMS", good)
    before = tree(host.target)
    said = host.install(True, "--dry-run")
    case.check("a dry run ends well and says so", said.code == 0 and "nothing written" in said.all, said.short())
    case.same("a dry run writes nothing", tree(host.target), before)


play(
    __file__,
    "the installer puts a published program in place only when its checksum matches; "
    "a broken download or a wrong checksum installs nothing and changes no file of the project",
    published_file, refused_files, source_build, linked_program, preview,
)
