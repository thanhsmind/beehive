#!/usr/bin/env python3
import hashlib
import os
import shutil
import sys

sys.dont_write_bytecode = True

from K5_host import BAD_FILE, LINUX, MAC, TAG, Host, borrow_the_project, prepare
from K5_shared import moved, picture, play, put


def published_file(case):
    good = (case.work / "good-bee").read_bytes()
    for system, sums in ((LINUX, "SHA256SUMS"), (MAC, f"{MAC[2]}.sha256"), (MAC, "SHA256SUMS")):
        label = f"{system[0]} with {sums}"
        host = Host(case, f"good-{system[0]}-{len(sums)}", system)
        host.publish_link(system[2], case.work / "good-bee")
        host.checksum(sums, good)
        said = host.install()
        case.check(f"{label}: the install ends well", said.code == 0 and "(checksum verified)" in said.all, said.short())
        case.check(f"{label}: the target holds the published file", host.installed() == good)
        case.same(f"{label}: no build ran", host.log("cargo.log"), "")
        case.same(f"{label}: the file of the user stays", (host.target / "k5-keep.txt").read_text(), "mine\n")
        case.check(f"{label}: the rules of the user stay", (host.target / "AGENTS.md").read_text().startswith("# My rules\n"))


def publish_half(case, host):
    path = host.release / host.asset
    shutil.copyfile(case.work / "bee", path)
    os.truncate(path, path.stat().st_size // 2)


def refused_files(case):
    half = case.program.read_bytes()
    faults = {
        "a wrong checksum": lambda h, sums: (h.publish(h.asset, BAD_FILE), h.checksum(sums, b"other bytes")),
        "half a file": lambda h, sums: (publish_half(case, h), h.checksum(sums, half)),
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
            before = picture(host.target)
            said = host.install(cargo=False)
            case.check(f"{label} and no cargo: the install fails", said.code != 0 and "cargo is not on PATH" in said.all, said.short())
            case.same(f"{label} and no cargo: the project does not change", moved(before, picture(host.target)), [])
            case.check(f"{label} and no cargo: no program is left", not os.path.lexists(host.slot), "a program")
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
        slot = host.slot
        slot.symlink_to(outside) if kind == "link" else os.link(outside, slot)
        said = host.install()
        case.check(f"a {kind} in place of the program: the install ends well", said.code == 0, said.short())
        case.check(f"a {kind}: the file behind it stays", outside.read_bytes() == b"bytes of another checkout\n", f"{outside.stat().st_size} other bytes")
        case.check(f"a {kind}: the target holds a real program", not slot.is_symlink() and slot.read_bytes() == case.program.read_bytes())
        case.same(f"a {kind}: no half-written program is left", [p.name for p in slot.parent.glob("bee*")], ["bee"])


def preview(case):
    host = Host(case, "preview", LINUX)
    good = (case.work / "good-bee").read_bytes()
    host.publish_link(host.asset, case.work / "good-bee")
    host.checksum("SHA256SUMS", good)
    before = picture(host.target)
    said = host.install(True, "--dry-run")
    case.check("a dry run ends well and says so", said.code == 0 and "nothing written" in said.all, said.short())
    case.same("a dry run writes nothing", (moved(before, picture(host.target)), os.path.lexists(host.slot)), ([], False))


play(
    __file__,
    "the installer puts a published program in place only when its checksum matches; "
    "a broken download or a wrong checksum installs nothing and changes no file of the project",
    prepare, borrow_the_project, published_file, refused_files, source_build, linked_program, preview,
)
