#!/usr/bin/env python3
import json
import os
import pathlib
import re
import stat
import sys

sys.dont_write_bytecode = True

from K5_host import ALL_KEYS, FOUR, LANGUAGES, InstallerWorld, Lane, borrow_the_project, fakes
from K5_shared import moved, picture, play, tool, tree

RETRY = "Run the same install command again"


def path_of(*folders):
    return os.pathsep.join(map(str, folders))


class OneFolder:
    def __init__(self, case, lane):
        self.lane = lane
        self.world = InstallerWorld(lane, "one", project=case.root)
        self.world.flag("real-git")
        self.project, self.held = case.root, case.root / "k5-bin"
        self.usual = path_of(self.world.bin, case.work / "bin", os.environ["PATH"])
        self.bare = case.work / "bin-with-no-python"
        self.ran = self.world.root / "project-program-ran"
        for name in ("python3.13", "python3", "node", "npm", "uv"):
            tool(self.held / name, f"#!/bin/sh\necho \"$0 $*\" >> '{self.ran}'\nexit 1\n")
        tool(self.held / "git", f"#!/bin/sh\necho \"git in $PWD: $*\" >> '{self.ran}'\nexec '{case.work}/bin/git' \"$@\"\n")
        self.calls_seen = self.asked_seen = 0

    def install(self, label, *more, path=None):
        self.lane.title = label
        self.calls_seen, self.asked_seen = len(self.world.calls()), len(self.world.download.asked)
        said = self.world.install(*more, path=path or self.usual)
        self.lane.check("bee is installed and the exit code is 0", said.code == 0 and "bee installed." in said.out, said.short())
        self.lane.check("no traceback", "Traceback" not in said.all, said.short())
        status = self.lane.run([self.world.host.slot, "status", "--json"], self.project)
        self.lane.check("the installed bee works", status.code == 0 and isinstance(json.loads(status.out), dict), status.short())
        return said

    def calls(self, **wanted):
        return [row for row in self.world.calls()[self.calls_seen:] if all(row.get(key) == value for key, value in wanted.items())]

    def built(self):
        return [row["step"] for row in self.calls() if row.get("step") not in (None, "end")], len(self.world.download.asked) - self.asked_seen

    def of_the_project(self):
        lines = self.ran.read_text(encoding="utf-8").splitlines() if self.ran.exists() else []
        self.ran.unlink(missing_ok=True)
        return sorted({re.sub(r"tmp\.\w+", "tmp", line) for line in lines})

    def no_config(self):
        self.lane.same("no config is written", list(self.world.config.parent.glob("*")), [])


def skip(one):
    said = one.install("a skip with --no-code-nav", "--no-code-nav", path=path_of(one.held, one.usual))
    one.lane.check("the text says how to set it up", "code-nav skipped (--no-code-nav)" in said.out and "run the same install command without it" in said.out, said.short())
    one.lane.same("nothing runs and the home stays empty", (one.calls(), one.built(), tree(one.world.home)), ([], ([], 0), {}))
    one.own_git = one.of_the_project()
    one.lane.check("the git of the project can run, so the later checks can see it", any(" clone " in line for line in one.own_git), one.own_git)
    one.first = picture(one.project)


def network_fault(one):
    one.world.flag("offline")
    one.world.download.mode = "server error"
    said = one.install("a network fault")
    one.lane.check("the text names the fault and the retry", "code-nav not set up: " in said.out and "the network is unreachable" in said.out and RETRY in said.out, said.short())
    one.lane.check("the text says that bee is installed", "bee itself is installed" in said.out, said.short())
    one.no_config()
    one.lane.check("the step tried to build", one.built()[0], one.built())
    one.world.clear("offline")
    one.world.download.mode = "good"


def programs_of_the_project(one):
    said = one.install("a python of the project, and no other", path=path_of(one.held, one.bare))
    one.lane.check("the text asks for a usable Python and names the retry", "no usable Python" in said.out and RETRY in said.out, said.short())
    one.lane.same("the project chose no program", [line for line in one.of_the_project() if line not in one.own_git], [])
    one.lane.same("no step runs", (one.calls(), one.built()), ([], ([], 0)))
    one.no_config()

    user = one.world.root / "tools-of-the-user"
    user.mkdir()
    for entry in one.bare.iterdir():
        if entry.name != "git":
            (user / entry.name).symlink_to(entry)
    (user / "python3.13").symlink_to(one.world.bin / "python3.13")
    said = one.install("a git of the project, and no other", path=path_of(one.held, user))
    one.lane.check("the text says that git is absent and names the retry", "git is not on PATH" in said.out and RETRY in said.out, said.short())
    one.lane.check("the python of the user runs the step", one.calls(tool="python3.13"), one.calls())
    one.lane.same("the project chose no program", [line for line in one.of_the_project() if line not in one.own_git], [])
    one.lane.same("nothing is built", one.built(), ([], 0))
    one.no_config()


def new_install(one):
    world = one.world
    said = one.install("a new install, with the programs of the project first on PATH", path=path_of(one.held, one.usual))
    world.expect(said, LANGUAGES)
    one.lane.same("the project chose no program", [line for line in one.of_the_project() if line not in one.own_git], [])
    one.lane.same("the config names the node of the user", world.backend().get("node"), str(world.bin / "node"))
    one.lane.check("the git of the user makes the scratch projects", one.calls(tool="git", args=["init", "-q", "--template="]), one.calls(tool="git"))
    one.lane.same("the keys are those of the contract", set(world.backend()), ALL_KEYS)
    one.lane.same("only the backend is written", (list(world.settings()), list(world.settings()["code_nav"])), (["code_nav"], ["backend"]))
    one.lane.check("each named program is there", all(os.path.isfile(v) for k, v in world.backend().items() if k != "kind"), world.backend())
    one.lane.same("each part is built one time", (sorted(one.built()[0]), one.built()[1]), (["commits", "gopls", "npm", "packages", "tools", "venv"], 1))
    one.lane.same("one finished folder for each part", ([name.split("-")[0] for name in world.folders()], list(world.data.glob("*/.unfinished"))), (["gopls", "rust", "swelsp", "typescript"], []))
    one.lane.same("one real question for each language", sorted(row["args"][row["args"].index("--file") + 1].rsplit(".", 1)[1] for row in one.calls(verb="references")), ["go", "py", "rs", "ts"])
    one.lane.same("no step runs in the project", [row["args"] for row in one.calls() if pathlib.Path(row["cwd"]).is_relative_to(one.project)], [])


def second_install(one):
    before, config = tree(one.world.home), one.world.config.read_bytes()
    said = one.install("a second install")
    one.lane.check("the text says that all is there", "already set up, nothing installed" in said.out, said.short())
    one.lane.same("nothing is built, downloaded or asked", (one.built(), one.calls(verb="references")), (([], 0), []))
    one.lane.same("no file changes", (moved(before, tree(one.world.home)), one.world.config.read_bytes() == config), ([], True))


def upgrade_in_place(one):
    world = one.world
    for name in world.folders():
        if name.startswith(("gopls-", "rust-analyzer-")):
            (world.data / name).rename(world.root / f"not-in-the-old-release-{name}")
    mine = world.root / "my-node/node"
    tool(mine, world.fake)
    old = {"kind": "swelsp", **{key: world.backend()[key] for key in FOUR}, "node": str(mine)}
    world.write_config({"zeta": [1, {"b": None}], "code_nav": {"mode": "off", "query_secs": 9, "backend": old}, "alpha": "ü"})
    world.config.chmod(0o600)
    before = tree(world.data)
    said = one.install("an upgrade from the four TypeScript keys")
    world.expect(said, LANGUAGES)
    now = world.settings()
    one.lane.same("the four keys of the owner stay", {key: world.backend().get(key) for key in old}, old)
    one.lane.same("each absent key is added", set(world.backend()), ALL_KEYS)
    one.lane.same("each other key of the owner stays", (now.get("zeta"), now.get("alpha"), now["code_nav"].get("query_secs"), len(now)), ([1, {"b": None}], "ü", 9, 3))
    one.lane.same("the mode stays off", (now["code_nav"].get("mode"), "code_nav.mode is off" in said.out), ("off", True))
    one.lane.same("the config keeps its file mode", stat.S_IMODE(world.config.stat().st_mode), 0o600)
    one.lane.same("only the absent parts are built", one.built(), (["gopls"], 1))
    after = tree(world.data)
    one.lane.same("no file of the old backend changes", [name for name in before if after.get(name) != before[name]], [])


def leave_the_project(one):
    one.lane.title = "all steps"
    one.lane.same("no step after the first changes a file of the project", moved(one.first, picture(one.project)), [])


def one_after_the_other(case):
    lane = Lane(case, "one_folder")
    lane.transcript = case.transcript
    try:
        one = OneFolder(case, lane)
        for step in (skip, network_fault, programs_of_the_project, new_install, second_install, upgrade_in_place, leave_the_project):
            step(one)
    finally:
        case.checks += lane.checks
        case.wrong += lane.wrong


play(
    __file__,
    "one home and one backend folder, used again step after step: the installer skips code navigation, lives through a network fault, "
    "runs no program of the project, sets the backend up one time, and an upgrade keeps what the owner named",
    fakes, borrow_the_project, one_after_the_other,
)
