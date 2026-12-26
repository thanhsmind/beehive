#!/usr/bin/env python3
import concurrent.futures
import hashlib
import json
import os
import pathlib
import shutil
import signal
import sys
import threading
import time
import traceback

sys.dont_write_bytecode = True

from K5_host import (
    ALL_KEYS, ANALYZER, FOUR, KEYS, LANGUAGES, SERENA, SIGNS, SWELSP, TRIPLES, InstallerWorld, Lane, World, borrow_the_project, fakes,
)
from K5_shared import Case, moved, play, put, tool, tree

REASON = "a default run leaves it out; it alone proves: links to and through the project, two installs at once, stop signals, half and wrong downloads, other accounts, broken backends and configs, failed questions, builds that stop, absent toolchains, agent signs, plans and older pins"


def new_install(case, world):
    world.flag("real-git")
    said = world.setup()
    world.expect(said, LANGUAGES)
    case.same("the keys are those of the contract", set(world.backend()), ALL_KEYS)
    case.same("only the backend is written", (list(world.settings()), list(world.settings()["code_nav"])), (["code_nav"], ["backend"]))
    case.check("each named program is there", all(os.path.isfile(v) for k, v in world.backend().items() if k != "kind"), world.backend())
    case.same("one folder of the maker for each part", [name.split("-")[0] for name in world.folders()], ["gopls", "rust", "swelsp", "typescript"])
    case.same("no folder is unfinished", [str(p) for p in world.data.glob("*/.unfinished")], [])
    checks, questions = world.calls(verb="capabilities"), world.calls(verb="references")
    case.check("each version check has BEE_NAV off", checks and all(row["nav"] == "off" for row in checks), len(checks))
    case.same("one real question for each language", len(questions), 4)
    case.check("the questions use a scratch config", all(row["config"] != str(world.config.parent) for row in world.calls() if "config" in row))
    case.check("the backend of each question is stopped", len(world.calls(verb="stop")) >= 4, len(world.calls(verb="stop")))
    case.same("no step runs in the project", [row["cwd"] for row in world.calls() if row["cwd"].startswith(str(world.project))], [])
    pip = [row["args"] for row in world.calls(tool="python") if "pip" in row["args"] and row.get("step") != "end"]
    case.check("pip asks for hashes, or for a full commit", all("--require-hashes" in a or (SWELSP in " ".join(a) and SERENA in " ".join(a)) for a in pip) and len(pip) == 3, pip)
    before, config, stamps = tree(world.data), world.config.read_bytes(), world.stamps()
    world.forget()
    again = world.setup()
    case.same("a second run writes no byte in the home or the config folder", moved(stamps, world.stamps()), [])
    case.check("a second run says that all is there", "already set up, nothing installed" in again.out, again.short())
    case.same("a second run builds nothing", (world.builds(), len(world.download.asked)), ([], 1))
    case.same("a second run changes no file", (moved(before, tree(world.data)), world.config.read_bytes() == config), ([], True))
    world.config.unlink()
    lost = world.setup()
    world.expect(lost, LANGUAGES)
    case.same("a finished folder is used when the config is gone", (world.builds(), len(world.download.asked), world.backend() == json.loads(config)["code_nav"]["backend"]), ([], 1, True))


def upgrade_from_four_keys(case, world):
    world.flag("real-git")
    mine = world.owner_backend(pyright=True)
    world.write_config({"zeta": [1, {"b": None}], "code_nav": {"mode": "auto", "query_secs": 9, "backend": mine}, "alpha": "ü"})
    before = tree(world.root / "mine")
    said = world.setup()
    world.expect(said, LANGUAGES)
    case.same("the keys of the owner stay", {key: world.backend()[key] for key in mine}, mine)
    now = world.settings()
    case.same("each other key stays", (now["zeta"], now["alpha"], now["code_nav"]["mode"], now["code_nav"]["query_secs"]), ([1, {"b": None}], "ü", "auto", 9))
    case.same("the backend of the owner does not change", moved(before, tree(world.root / "mine")), [])
    case.same("only gopls is built", [row["step"] for row in world.builds()], ["gopls"])


def owner_without_pyright(case, world):
    mine = world.owner_backend()
    world.write_config({"code_nav": {"backend": mine}})
    said = world.setup()
    world.expect(said, ("TypeScript and JavaScript", "Rust", "Go"), ("Python",))
    case.check("the text names the command of the owner", f"{mine['python']} -m pip install pyright==1.1.403" in said.out, said.short())
    case.same("the keys of the owner stay", {key: world.backend()[key] for key in mine}, mine)


def broken_backend_of_the_owner(case, world):
    mine = world.owner_backend(commits=False)
    world.write_config({"code_nav": {"backend": mine}})
    before = world.config.read_bytes()
    said = world.setup()
    case.check("the reason is printed", "You named it, so it is kept as it is" in said.out and mine["python"] in said.out, said.short())
    case.same("the config stays byte for byte", world.config.read_bytes(), before)
    case.same("nothing is installed", (world.builds(), world.download.asked, world.data.exists()), ([], [], False))


def one_bad_key_of_the_owner(case, world):
    for key, value, language in (("go", str(world.root / "no-go"), "Go"), ("rustc", 7, "Rust"), ("tsserver", str(world.root / "no-ts"), "TypeScript and JavaScript")):
        world.write_config({"code_nav": {"backend": {key: value}}})
        said = world.setup()
        others = [name for name in LANGUAGES if name != language]
        world.expect(said, others)
        case.same(f"the bad {key} of the owner stays", world.backend()[key], value)
        case.check(f"{language} names the bad {key}", f"code-nav {language}: absent: you named {key} {value}" in said.out, said.short())
        case.same(f"no other key of {language} is added", [k for k in KEYS[language] if k != key and k != "node" and k in world.backend()], [])
    world.write_config({"code_nav": {"backend": {"kind": "other", "python": "/x"}}})
    before = world.config.read_bytes()
    said = world.setup()
    case.same("a backend of another kind stays", world.config.read_bytes(), before)


def stopped_build(case, world):
    world.flag("break-packages")
    first = world.setup()
    case.check("the text names the part and the retry", "Python packages failed: packages is broken" in first.out and "Run the same install command again" in first.out, first.short())
    case.same("no config is written", world.config.exists(), False)
    name = world.folders()
    case.same("the folder is unfinished", [p.parent.name for p in world.data.glob("*/.unfinished")], name)
    world.clear("break-packages")
    second = world.setup()
    world.expect(second, LANGUAGES)
    case.same("the next run continues the same folder", [n for n in world.folders() if n.startswith("swelsp")], name)
    case.same("no folder is unfinished at the end", [str(p) for p in world.data.glob("*/.unfinished")], [])


def stops_two_times(case, world, part, prefix, key):
    world.flag(f"break-{part}")
    world.setup()
    world.setup()
    old = [name for name in world.folders() if name.startswith(prefix)]
    before = tree(world.data / old[0])
    world.clear(f"break-{part}")
    said = world.setup()
    world.expect(said, LANGUAGES)
    case.same("the first folder stays as it was", (len(old), moved(before, {**tree(world.data / old[0]), ".unfinished": before[".unfinished"]})), (1, []))
    case.check("a new name is used", f"/{old[0]}-2/" in world.backend()[key], world.backend()[key])
    case.check("the text says that the first can go", f"{world.data / old[0]}" in said.out, said.short())


def swelsp_that_stops_two_times(case, world):
    stops_two_times(case, world, "packages", "swelsp-", "python")


def servers_that_stop_two_times(case, world):
    stops_two_times(case, world, "npm", "typescript-", "typescript_language_server")


POINTS = {
    "packages": lambda world: world.calls(sleeper=True), "npm": lambda world: world.calls(sleeper=True), "gopls": lambda world: world.calls(sleeper=True),
    "download": lambda world: world.download.asked, "question": lambda world: world.calls(verb="references"),
}


def ended_step(number, point):
    def part(case, world):
        if point == "download":
            world.download.mode = "slow"
        else:
            world.flag(f"slow-{point}", "20")
        process = world.start()
        if not world.wait_for(lambda: POINTS[point](world)):
            process.kill()
            return
        began = time.monotonic()
        os.killpg(process.pid, number) if number == signal.SIGHUP else os.kill(process.pid, number)
        out = process.communicate()[0]
        case.check("the step ends at once, with its reason and exit 0", process.returncode == 0 and time.monotonic() - began < 10 and f"the step got {signal.Signals(number).name}" in out and "Traceback" not in out, out[-400:])
        case.same("no process of the step stays", world.all_ended(), [])
        case.same("no config and no half file of it", list(world.config.parent.glob("*")) + list(world.config.parent.glob(".*")), [])
        done = [name for name in world.folders() if not (world.data / name / ".unfinished").exists()]
        before = {name: tree(world.data / name) for name in done}
        stopped = len(world.calls(verb="stop"))
        if point == "question":
            case.check("the backend of the question is stopped", stopped >= 1, stopped)
            case.same("each folder is finished", len(done), 4)
            world.clear("slow-question")
        elif point == "download":
            world.download.mode = "good"
        else:
            world.clear(f"slow-{point}")
        world.forget()
        said = world.setup()
        world.expect(said, LANGUAGES)
        case.same("the next run goes on in the same folders", (len(world.folders()), [str(p) for p in world.data.glob("*/.unfinished")]), (4, []))
        case.same("a finished folder does not change", [name for name in done if tree(world.data / name) != before[name]], [])
        if point == "question":
            case.same("the next run builds nothing", world.builds(), [])
    part.__name__ = f"{signal.Signals(number).name}_in_{point}"
    return part


def ended_while_another_waits(case, world):
    world.flag("slow-packages", "20")
    first = world.start()
    if not world.wait_for(lambda: world.calls(sleeper=True)):
        return
    second = world.start()
    said = ""
    for line in second.stdout:
        said += line
        if "waiting for it" in line:
            break
    world.clear("slow-packages")
    os.kill(first.pid, signal.SIGTERM)
    first.communicate()
    out = said + second.communicate()[0]
    case.check("the second install says that it waits, and ends well", "waiting for it" in out and "Go: ready" in out and second.returncode == 0, out[-400:])
    case.same("one folder for each part, all finished", (len(world.folders()), [str(p) for p in world.data.glob("*/.unfinished")]), (4, []))
    case.same("no process stays", world.all_ended(), [])
    world.forget()
    world.setup()
    case.same("the next run builds nothing", world.builds(), [])


def no_network(case, world):
    world.flag("offline")
    world.download.mode = "server error"
    said = world.setup()
    case.check("the text names the network and the retry", "the network is unreachable" in said.out and "Run the same install command again" in said.out, said.short())
    case.same("no config is written", world.config.exists(), False)
    mine = world.owner_backend(pyright=True)
    world.write_config({"code_nav": {"backend": mine}})
    said = world.setup()
    world.expect(said, ("TypeScript and JavaScript", "Python"), ("Rust", "Go"))


def bad_download(case, world):
    others = ("TypeScript and JavaScript", "Python", "Go")
    for mode in ("wrong", "cut", "server error", "not http", "hang up", "bad chunk", "bad redirect"):
        world.download.mode = mode
        said = world.setup()
        world.expect(said, others, ("Rust",))
        case.same(f"{mode}: the bad file never ran", [str(p) for p in world.data.rglob("*.ran")], [])
        case.same(f"{mode}: the bad file is not unpacked", [str(p) for p in world.data.glob("*/rust-analyzer")], [])
    world.download.mode = "good"
    world.expect(world.setup(), LANGUAGES)


def half_file_with_the_right_hash(case, world):
    good, world.scripts = world.scripts, world.root / "scripts"
    shutil.copytree(good, world.scripts)
    packed = (case.work / "analyzer.gz").read_bytes()
    half = packed[: len(packed) // 2]
    put(world.scripts / "rust-analyzer.txt", "".join(f"{triple} {hashlib.sha256(half).hexdigest()}\n" for triple in TRIPLES))
    world.download.mode = "cut"
    for _ in range(2):
        world.expect(world.setup(), ("TypeScript and JavaScript", "Python", "Go"), ("Rust",))
        case.same("the folder of the half file is not finished", [name for name in world.folders() if name.startswith("rust") and not (world.data / name / ".unfinished").exists()], [])
    world.scripts, world.download.mode = good, "good"
    world.expect(world.setup(), LANGUAGES)


def absent_toolchains(case, world):
    everyone = [world.bin / "rustc", world.bin / "go"]
    everyone[0].unlink()
    said = world.setup()
    world.expect(said, ("TypeScript and JavaScript", "Python", "Go"), ("Rust",))
    case.check("the text names rustc", "rustc is not on PATH" in said.out, said.short())
    everyone[1].unlink()
    world.config.unlink()
    said = world.setup()
    world.expect(said, ("TypeScript and JavaScript", "Python"), ("Rust", "Go"))
    case.check("the text names go", "go is not on PATH" in said.out, said.short())
    case.same("no toolchain is installed", [row["args"] for row in world.calls() if "toolchain" in row["args"]], [])


def no_node(case, world):
    (world.bin / "node").rename(world.root / "node-later")
    said = world.setup()
    world.expect(said, ("Rust", "Go"), ("TypeScript and JavaScript", "Python"))
    lines = [line for line in said.out.splitlines() if "node is not on PATH" in line]
    case.same("the text names node for each language that needs it", [line.split(":")[0] for line in lines], ["code-nav TypeScript and JavaScript", "code-nav Python"])
    case.same("the config names no node", set(world.backend()), {"kind", "python", "rust_analyzer", "cargo", "rustc", "gopls", "go"})
    (world.root / "node-later").rename(world.bin / "node")
    world.flag("node-version", "18.20.0")
    said = world.setup()
    world.expect(said, ("Rust", "Go"), ("TypeScript and JavaScript", "Python"))
    case.check("an old node is named", "is not node 20 or newer" in said.out, said.short())
    world.clear("node-version")
    (world.bin / "npm").rename(world.root / "npm-later")
    said = world.setup()
    world.expect(said, ("Python", "Rust", "Go"), ("TypeScript and JavaScript",))
    case.check("an absent npm is named", "npm is not found" in said.out, said.short())
    (world.root / "npm-later").rename(world.bin / "npm")
    world.forget()
    world.expect(world.setup(), LANGUAGES)
    case.same("only the TypeScript folder is built then", [row["step"] for row in world.builds()], ["npm"])


def deleted_part_folder(case, world):
    world.setup()
    first = world.backend()
    for prefix, steps in (("swelsp-", ["venv", "tools", "packages", "commits"]), ("typescript-", ["npm"]), ("gopls-", ["gopls"]), ("rust-analyzer-", [])):
        name = next(n for n in world.folders() if n.startswith(prefix))
        (world.data / name).rename(world.root / f"away-{name}")
        world.forget()
        asked = len(world.download.asked)
        world.expect(world.setup(), LANGUAGES)
        case.same(f"{prefix}: only this part is built again", ([row["step"] for row in world.builds()], len(world.download.asked) - asked), (steps, 1 if prefix == "rust-analyzer-" else 0))
        case.same(f"{prefix}: the keys are right", (world.backend(), [k for k, v in first.items() if k != "kind" and not os.path.isfile(v)]), (first, []))
    world.data.rename(world.root / "away-all")
    world.expect(world.setup(), LANGUAGES)
    case.same("the whole folder is built again", (world.backend(), [k for k, v in first.items() if k != "kind" and not os.path.isfile(v)]), (first, []))
    mine = world.data / "mine"
    tool(mine / "gopls", "#!/bin/sh\nexit 1\n")
    (mine / "lost").symlink_to(world.root / "nothing")
    for value in (mine / "gopls", mine / "lost"):
        world.write_config({"code_nav": {"backend": {**first, "gopls": str(value)}}})
        said = world.setup()
        case.same(f"{value.name}: a file of the owner in this folder stays", world.backend()["gopls"], str(value))
        case.check(f"{value.name}: the text says so", f"code-nav Go: absent: you named gopls {value}" in said.out, said.short())


def old_go_and_changed_module(case, world):
    others = ("TypeScript and JavaScript", "Python", "Rust")
    world.flag("go-version", "go1.20.4")
    said = world.setup()
    world.expect(said, others, ("Go",))
    case.check("the text names the version", "older than Go 1.21" in said.out, said.short())
    world.clear("go-version")
    world.flag("gopls-hash", "h1:other=")
    said = world.setup()
    world.expect(said, others, ("Go",))
    case.check("the text names the module", "golang.org/x/tools/gopls of the built gopls is not the pinned one" in said.out, said.short())


def rustup_proxy(case, world):
    (world.bin / "rustc").rename(world.bin / "rustup")
    os.link(world.bin / "rustup", world.bin / "rustc")
    world.expect(world.setup(), LANGUAGES)
    case.same("the config names the programs of the toolchain", (world.backend()["rustc"], world.backend()["cargo"]), (str(world.root / "rust/bin/rustc"), str(world.root / "rust/bin/cargo")))


def asks_again(case, world, ending, language):
    world.flag(f"question-{ending}")
    others = [name for name in LANGUAGES if name != language]
    world.expect(world.setup(), others, (language,))
    folders, stamps = world.folders(), world.stamps()
    for _ in range(3):
        world.forget()
        asked = len(world.download.asked)
        said = world.setup()
        world.expect(said, others, (language,))
        case.same("only the failed question is asked again", [row["args"][row["args"].index("--file") + 1].rsplit(".", 1)[1] for row in world.calls(verb="references")], [ending])
        case.same("nothing is built and no byte changes", (world.builds(), len(world.download.asked) - asked, moved(stamps, world.stamps())), ([], 0, []))
        case.check("the text names the folder that can go", "you can delete it to build it again: " in said.out, said.short())
    world.clear(f"question-{ending}")
    world.forget()
    world.expect(world.setup(), LANGUAGES)
    case.same("the good answer needs no build", (world.builds(), world.folders()), ([], folders))


def question_that_fails(case, world):
    asks_again(case, world, "py", "Python")


def script_question_that_fails(case, world):
    asks_again(case, world, "ts", "TypeScript and JavaScript")


def every_question_fails(case, world):
    for ending in ("ts", "py", "rs", "go"):
        world.flag(f"question-{ending}")
    said = world.setup()
    world.expect(said, (), LANGUAGES)
    case.same("no config is written", world.config.exists(), False)
    for ending in ("ts", "py", "rs", "go"):
        world.clear(f"question-{ending}")
    world.expect(world.setup(), LANGUAGES)
    case.same("the next run repairs the same folders", len(world.folders()), 4)


def unreadable_config(case, world):
    for body in ('{"a": 1,}', "[1]", '{"code_nav": []}', '{"code_nav": {"backend": 3}}', "", b"\xff\xfe{}"):
        world.write_config(body)
        before = world.config.read_bytes()
        said = world.setup()
        case.same(f"{body!r} stays byte for byte", world.config.read_bytes(), before)
        case.check(f"{body!r}: the text says so", "Nothing is changed" in said.out, said.short())
    case.same("nothing is installed", (world.builds(), world.download.asked), ([], []))


def config_behind_a_link(case, world):
    real = world.root / "dotfiles/bee.json"
    put(real, json.dumps({"mine": 1}))
    real.chmod(0o600)
    world.config.parent.mkdir()
    world.config.symlink_to(real)
    world.expect(world.setup(), LANGUAGES)
    case.same("the link stays and its file has the keys", (os.readlink(world.config), json.loads(real.read_text())["mine"], "code_nav" in json.loads(real.read_text())), (str(real), 1, True))
    case.same("the file mode stays", oct(real.stat().st_mode & 0o777), "0o600")
    case.same("no half-written file is left", [p.name for p in real.parent.iterdir()], ["bee.json"])


def config_behind_more_links(case, world):
    real, middle = world.root / "dotfiles/deep/bee.json", world.root / "dotfiles/middle.json"
    real.parent.mkdir(parents=True)
    middle.symlink_to("deep/bee.json")
    world.config.parent.mkdir()
    world.config.symlink_to("../dotfiles/middle.json")
    world.expect(world.setup(), LANGUAGES)
    case.same("each link stays and the file at the end is made", (os.readlink(world.config), os.readlink(middle), real.is_file(), real.is_symlink()), ("../dotfiles/middle.json", "deep/bee.json", True, False))
    world.config.unlink()
    world.config.symlink_to("/etc/passwd")
    said = world.setup()
    case.check("a link to a file of another account stops the step", "the config file " in said.out and "belongs to another account" in said.out, said.short())


def config_folder_that_cannot_be_written(case, world):
    world.setup()
    wanted = world.backend()
    world.config.rename(world.root / "old-config.json")
    world.config.parent.chmod(0o555)
    world.flag("question-rs")
    said = world.setup()
    world.config.parent.chmod(0o755)
    text = said.out[said.out.find("\n{") + 1:]
    shown = json.JSONDecoder().raw_decode(text)[0]["code_nav"]["backend"] if text.startswith("{") else {}
    case.same("the JSON has each ready key", shown, {key: value for key, value in wanted.items() if key not in KEYS["Rust"]})
    case.check("the language that is left out is named", "code-nav Rust: absent: " in said.out, said.short())
    case.same("no config is made", list(world.config.parent.iterdir()), [])


def config_that_cannot_be_written(case, world):
    world.write_config({"mine": 1})
    world.config.chmod(0o444)
    before = world.config.read_bytes()
    said = world.setup()
    case.check("nothing is downloaded", "nothing is downloaded" in said.out and not world.builds() and not world.download.asked, said.short())
    world.config.chmod(0o644)
    world.expect(world.setup(), LANGUAGES)
    wanted = world.backend()
    world.write_config(before)
    world.config.chmod(0o444)
    said = world.setup()
    case.same("the config stays", world.config.read_bytes(), before)
    text = said.out[said.out.find("\n{") + 1:]
    shown = json.JSONDecoder().raw_decode(text)[0] if text.startswith("{") else {}
    shown = shown.get("code_nav", {}).get("backend", {})
    case.check("the exact JSON is printed", set(shown) >= {"kind", *FOUR} and all(wanted[key] == value for key, value in shown.items()), shown)
    silent = [name for name in LANGUAGES if not set(KEYS[name]) <= set(shown) and f"code-nav {name}: " not in said.out]
    case.same("each language that the JSON leaves out is named", silent, [])
    world.config.chmod(0o644)


def config_changed_while_it_runs(case, world):
    world.write_config({"code_nav": {}})
    world.flag("slow-question", "0.6")
    changed = {"later": True, "code_nav": {"mode": "shadow", "backend": {"go": "/owner/go"}}}

    def change():
        limit = time.monotonic() + 30
        while not world.calls(verb="references") and time.monotonic() < limit:
            time.sleep(0.02)
        world.write_config(changed)

    writer = threading.Thread(target=change)
    writer.start()
    said = world.setup()
    writer.join()
    now = world.settings()
    case.same("the new values of the owner stay", (now.get("later"), now["code_nav"].get("mode"), now["code_nav"]["backend"].get("go")), (True, "shadow", "/owner/go"))
    case.check("the text says so", "go changed while the step ran" in said.out, said.short())
    case.check("the other keys are added", "rust_analyzer" in world.backend(), sorted(world.backend()))


def two_at_once(case, world, venvs=1):
    world.flag("slow-question", "0.7")
    world.flag("slow-packages", "0.5")
    commands = [world.command(), world.command()]
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        said = list(pool.map(lambda c: Case.run(case, c, world.root, extra=world.variables()), commands))
    case.same("both end with exit 0", [one.code for one in said], [0, 0])
    case.same("no half-written config is left", [p.name for p in world.config.parent.iterdir()], ["config.json"])
    built = [row["folder"] for row in world.builds() if row["step"] == "venv"]
    case.same("SWELSP is built one time, or two times after a failure, in one folder", (len(built), len(set(built))), (venvs, 1))
    questions = [row["at"] for row in world.calls(verb="references")]
    late = [row["step"] for row in world.builds() if row["at"] > min(questions) and "swelsp-" in row["folder"]]
    case.same("no build writes in SWELSP while it answers a question or after", late, [])
    return said


def two_installs_at_once(case, world):
    world.expect(two_at_once(case, world)[0], LANGUAGES)


def two_installs_with_one_language(case, world):
    world.flag("languages", "typescript javascript")
    world.expect(two_at_once(case, world)[0], LANGUAGES[:1])


def two_configs_with_one_folder(case, world):
    world.flag("slow-packages", "0.5")
    world.flag("slow-npm", "0.5")
    world.flag("slow-gopls", "0.5")
    configs = [world.root / f"config-{number}" for number in range(3)]
    commands = [world.command() for _ in configs]
    with concurrent.futures.ThreadPoolExecutor(3) as pool:
        said = list(pool.map(lambda pair: Case.run(case, pair[0], world.root, extra=world.variables({"BEEHIVE_CONFIG_DIR": str(pair[1])})), zip(commands, configs)))
    case.same("each part is built one time", (sorted(row["step"] for row in world.builds()), len(world.download.asked)), (["commits", "gopls", "npm", "packages", "tools", "venv"], 1))
    made = [json.loads((folder / "config.json").read_text()) for folder in configs]
    case.same("each config names the same programs", (set(made[0]["code_nav"]["backend"]), made[1], made[2]), (ALL_KEYS, made[0], made[0]))
    case.check("each install names all languages as ready", all(f"code-nav {name}: ready" in one.out for name in LANGUAGES for one in said), said[0].short())


def second_install_repairs_the_first(case, world):
    world.flag("slow-packages", "0.5")
    world.flag("once-packages")
    said = two_at_once(case, world, venvs=2)
    good = [one for one in said if all(f"code-nav {name}: ready" in one.out for name in LANGUAGES)]
    case.check("one install fails and the other is well", len(good) == 1, [one.short() for one in said])
    case.same("one folder for each part, all finished", (len(world.folders()), [str(p) for p in world.data.glob("*/.unfinished")]), (4, []))
    case.same("the config is that of the good install", set(world.backend()), ALL_KEYS)


def changed_program_of_the_maker(case, world):
    world.setup()
    analyzer = pathlib.Path(world.backend()["rust_analyzer"])
    analyzer.write_bytes(ANALYZER + b"touch \"$0.ran\"\n")
    before = tree(analyzer.parent)
    old = world.backend()
    said = world.setup()
    world.expect(said, LANGUAGES)
    case.check("a new rust-analyzer is named", world.backend()["rust_analyzer"] != str(analyzer), world.backend()["rust_analyzer"])
    case.same("the finished folder does not change", moved(before, tree(analyzer.parent)), [])
    python = pathlib.Path(old["python"])
    python.unlink()
    said = world.setup()
    world.expect(said, LANGUAGES)
    case.check("a broken SWELSP of the maker is replaced", world.backend()["python"] != str(python) and os.path.isfile(world.backend()["python"]), world.backend()["python"])
    case.check("the broken folder is not repaired in place", not python.exists())


def older_pin_of_the_maker(case, world):
    world.setup()
    old = pathlib.Path(world.backend()["python"])
    put(old.parent.parent / "commits.json", json.dumps({"swelsp-workspace": "0" * 40, "serena-agent": SERENA}))
    before = tree(old.parent.parent.parent)
    said = world.setup()
    world.expect(said, LANGUAGES)
    case.check("the upgrade names a new SWELSP", world.backend()["python"] != str(old), world.backend()["python"])
    case.same("the folder of the older pin does not change", moved(before, tree(old.parent.parent.parent)), [])


PROGRAMS = ("python3.13", "python3.12", "python3.14", "python3", "python", "node", "npm", "git", "rustc", "cargo", "go", "gopls", "uv")


def ways_into(project, root, programs=PROGRAMS):
    ran = root / "project-program-ran"
    evil = f"#!/bin/sh\necho \"$0 $*\" >> '{ran}'\nexit 1\n"
    inside, apart = project / "k5-bin", root / "apart"
    for name in programs:
        tool(inside / name, evil)
        tool(apart / name, evil)
    (inside / "out").mkdir()
    for name in programs:
        (inside / "out" / name).symlink_to(apart / name)
    (inside / "out-folder").symlink_to(apart)
    linked, twice = root / "linked-folder", root / "linked-twice"
    linked.symlink_to(inside)
    twice.symlink_to("linked-folder")
    ways = {
        "a PATH folder in the project": inside, "a PATH folder that links to the project": linked, "a PATH folder that is a chain of links": twice,
        "a PATH folder with dots": pathlib.Path(f"{linked.parent}/ways/../linked-folder"), "a PATH folder behind a link folder of the project": root / "through",
    }
    (root / "through").symlink_to(inside / "out-folder")
    for label, target in (("links", inside), ("relative links", None), ("links behind a linked parent", linked), ("a chain of links", None), ("links that go through the project", inside / "out")):
        place = root / "ways" / label.replace(" ", "-")
        place.mkdir(parents=True)
        for name in programs:
            if label == "relative links":
                (place / name).symlink_to(os.path.relpath(inside / name, os.path.realpath(place)))
            elif label == "a chain of links":
                (place / name).symlink_to(f"../relative-links/{name}")
            else:
                (place / name).symlink_to(target / name)
        ways[label] = place
    return ways, ran


def programs_of_the_project(case, world, only=None):
    world.flag("real-git")
    ways, ran = ways_into(world.project, world.root)
    apart = world.root / "node-of-the-user"
    apart.mkdir()
    for name in ("node", "npm"):
        (world.bin / name).rename(apart / name)
    for number, (label, folder) in enumerate(ways.items()):
        if number % 2 != only:
            continue
        world.config.unlink(missing_ok=True)
        world.data = world.home / label.replace(" ", "-")
        said = world.setup(extra={"PATH": os.pathsep.join(map(str, (folder, apart, world.bin)))}, folder=world.data)
        seen = sorted({line.split()[0] for line in ran.read_text().splitlines() if line.startswith("/")}) if ran.exists() else []
        ran.unlink(missing_ok=True)
        case.same(f"{label}: no program that a file of the project chooses runs", seen, [])
        world.expect(said, LANGUAGES)
        wrong = [v for v in world.backend().values() if os.path.realpath(v).startswith((str(world.project), str(world.root / "apart"))) or v.startswith(str(folder))]
        case.same(f"{label}: the config names no such program", wrong, [])


def programs_of_the_project_1(case, world):
    programs_of_the_project(case, world, 0)


def programs_of_the_project_2(case, world):
    programs_of_the_project(case, world, 1)


def toolchains_in_the_project(case, world):
    ways, ran = ways_into(world.project, world.root)
    held = world.project / "tools"
    for name in ("cargo", "rustc", "go"):
        tool(held / "bin" / name, (world.project / "k5-bin/go").read_text())
    (world.root / "linked-tools").symlink_to(held)
    for where in (held, world.root / "linked-tools"):
        world.flag("goroot", str(where))
        world.flag("sysroot", str(where))
        world.flag("node-path", str(world.project / "k5-bin/node"))
        said = world.setup()
        world.expect(said, (), LANGUAGES)
        case.same(f"{where.name}: no toolchain of the project runs", ran.read_text() if ran.exists() else "", "")
        case.same(f"{where.name}: no config is written", world.config.exists(), False)
    for flag in ("goroot", "sysroot", "node-path"):
        world.clear(flag)
    mine = world.owner_backend(pyright=True)
    for key in ("python", "node"):
        for value in (world.project / "k5-bin" / key, ways["links"] / key):
            world.write_config({"code_nav": {"backend": {**mine, key: str(value)}}})
            world.setup()
            case.same(f"a {key} of the owner at {value.parent.name}: it does not run and its key stays", (ran.read_text() if ran.exists() else "", world.backend()[key]), ("", str(value)))


def project_that_holds_too_much(case, world):
    source = case.work / "release-source/scripts/code-nav"
    said = world.setup(project=case.work)
    case.check("a bee source in the project stops the step", "the bee source is inside the project" in said.out, f"{source} {said.short()}")
    (world.root / "config").symlink_to(world.project)
    said = world.setup()
    case.check("a config folder that leads into the project stops the step", "is inside the project" in said.out, said.short())
    said = world.setup(extra={"BEEHIVE_CONFIG_DIR": str(world.root / "other")}, folder=world.project / "nav")
    case.check("a backend folder in the project stops the step", "is inside the project" in said.out, said.short())
    case.same("nothing is installed", (world.builds(), world.download.asked), ([], []))


def another_account(case, world):
    foreign = pathlib.Path("/usr/share")
    if foreign.stat().st_uid == os.geteuid():
        return
    said = world.setup(project=foreign)
    case.check("a project of another account stops the step", "the project belongs to another account" in said.out, said.short())
    for extra, what in (({"BEEHIVE_CONFIG_DIR": "/usr/share/k5-beehive"}, "config file"), ({"HOME": "/usr/share"}, "backend folder")):
        said = world.setup(extra=extra)
        case.check(f"a {what} below another account stops the step", f"the {what} " in said.out and "belongs to another account" in said.out, said.short())
    case.same("nothing is installed", (world.builds(), world.download.asked, world.config.exists()), ([], [], False))
    away = world.root / "away"
    away.symlink_to("/usr/share")
    said = world.setup(folder=away / "k5-nav")
    case.check("a backend folder behind a link to another account stops the step", "the backend folder " in said.out and "belongs to another account" in said.out, said.short())
    said = world.setup(project=foreign, folder=world.root / "nav", extra={"BEEHIVE_CONFIG_DIR": "/usr/k5-beehive"})
    case.check("a config that cannot keep its owner stops a shared install before a download", "nothing is downloaded" in said.out and not world.builds() and not world.download.asked, said.short())
    shut = world.root / "shut"
    shut.mkdir(mode=0o700)
    said = world.setup(project=foreign, folder=shut / "nav")
    case.check("a folder that others cannot read stops a shared install", "other accounts cannot reach" in said.out, said.short())
    case.same("a shared install that stops writes nothing", (world.builds(), world.config.exists()), ([], False))
    said = world.setup(project=foreign, folder=world.root / "nav")
    if all(parent.stat().st_mode & 0o001 for parent in world.root.parents):
        world.expect(said, LANGUAGES)
        shut_for_others = [str(p) for p in (world.root / "nav").rglob("*") if not p.is_symlink() and not p.stat().st_mode & 0o004 and p.name != ".lock"]
        case.same("others can read each file of a shared install", shut_for_others, [])
    else:
        case.check("a shared install in a closed folder stops", "other accounts cannot reach" in said.out, said.short())


def agent_signs(case, world):
    for name in SIGNS:
        said = world.setup(extra={name: "x"})
        case.check(f"{name}: the step is skipped", "skipped: this is an agent session" in said.out, said.short())
    case.same("nothing runs", (world.calls(), world.download.asked, world.config.exists()), ([], [], False))


def plan_only(case, world):
    before = tree(world.home)
    said = world.setup("--plan")
    case.check("each language is in the plan", all(f"code-nav {name}: will be set up" in said.out for name in LANGUAGES), said.short())
    case.same("a plan changes nothing", (moved(before, tree(world.home)), world.builds(), world.config.exists()), ([], [], False))
    world.write_config("{")
    texts = {"a broken config": world.setup("--plan")}
    world.config.unlink()
    texts["a source in the project"] = world.setup("--plan", project=case.work)
    texts["a backend folder in the project"] = world.setup("--plan", folder=world.project / "nav")
    world.write_config({"code_nav": {"backend": world.owner_backend(commits=False)}})
    texts["a broken backend of the owner"] = world.setup("--plan")
    world.flag("no-nav")
    texts["a bee without the command"] = world.setup("--plan")
    for label, said in texts.items():
        case.check(f"{label}: a plan that stops names the reason and does not say that bee is installed", "code-nav not set up: " in said.out and "bee itself is installed" not in said.out, said.short())


def bee_that_reads_less(case, world):
    world.flag("languages", "typescript javascript")
    said = world.setup()
    world.expect(said, LANGUAGES[:1])
    case.same("no key and no program for the other languages", (set(world.backend()), world.download.asked, [n.split("-")[0] for n in world.folders()]), ({"kind", *FOUR}, [], ["swelsp", "typescript"]))
    world.flag("no-nav")
    said = world.setup()
    case.check("a bee without the command stops the step", "this release has no code navigation" in said.out, said.short())


def through_the_installer(lane, world):
    world.flag("real-git")
    dry = world.install("--dry-run")
    lane.check("a dry run shows the plan", dry.code == 0 and all(f"code-nav {name}: will be set up" in dry.out for name in LANGUAGES), dry.short())
    lane.same("a dry run changes nothing", (tree(world.home), world.builds(), world.download.asked, world.host.slot.exists()), ({}, [], [], False))
    said = world.install()
    world.well("a new install", said)
    world.expect(said, LANGUAGES)
    lane.check("the plan comes before the change and the step comes after", 0 < said.out.find("will be set up") < said.out.find("bee installed.") < said.out.find("Go: ready"), said.short())
    lane.same("the default folder is used", len(world.folders()), 4)
    config, data = world.config.read_bytes(), tree(world.home)
    world.forget()
    said = world.install()
    world.well("a second install", said)
    lane.same("a second install changes nothing", (world.config.read_bytes() == config, moved(data, tree(world.home)), world.builds()), (True, [], []))

    world = InstallerWorld(lane, "installer-skips")
    said = world.install("--no-code-nav")
    world.well("--no-code-nav", said)
    lane.check("--no-code-nav: the text says how to set it up", "code-nav skipped (--no-code-nav)" in said.out, said.short())
    said = world.install(extra={"CLAUDE_CODE_SESSION_ID": "k5"})
    world.well("an agent session", said)
    lane.check("an agent session: the text says so", "code-nav skipped: this is an agent session" in said.out, said.short())
    lane.same("both skips run nothing", (world.calls(), tree(world.home)), ([], {}))
    world.flag("offline")
    world.download.mode = "server error"
    said = world.install()
    world.well("no network", said)
    lane.check("no network: the text has the retry", "code-nav not set up: " in said.out and "Run the same install command again" in said.out, said.short())
    lane.same("no network: no config is written", world.config.exists(), False)
    world.clear("offline")
    world.download.mode = "good"
    said = world.install("--code-nav-dir", "my nav", extra={"BEEHIVE_CONFIG_DIR": str(world.root / "named config")})
    world.well("named folders", said)
    lane.check("named folders: both are used", (world.host.root / "cwd/my nav").is_dir() and (world.root / "named config/config.json").is_file() and "Go: ready" in said.out, said.short())

    world = InstallerWorld(lane, "installer-project")
    ways, ran = ways_into(world.host.target, world.root, [name for name in PROGRAMS if name.startswith("python") or name == "uv"])
    lane.at_the_end(lambda: (world.host.target / "k5-bin/out-folder").unlink(missing_ok=True))
    usual = os.pathsep.join((str(world.bin), str(lane.work / "bin"), os.environ["PATH"]))
    bare = str(lane.work / "bin-with-no-python")
    finder, broken = world.root / "uv-of-the-user", world.root / "broken-python"
    tool(finder / "uv", """#!/bin/sh
IFS=:
for folder in $PATH; do
  for name in python3.13 python3.12 python3.14 python3; do
    if [ -x "$folder/$name" ]; then "$folder/$name" -I -c pass; echo "$folder/$name"; exit 0; fi
  done
done
exit 1
""")
    tool(broken / "python3.13", f"""#!/bin/sh
[ "$2" = -c ] && {{ echo "$0"; exit 0; }}
echo "ModuleNotFoundError: No module named 'zlib'" >&2
exit 1
""")
    everywhere = os.pathsep.join(map(str, ways.values()))
    runs = {
        "all ways at once": (everywhere, usual), "all ways at once, then a uv of the user": (f"{everywhere}{os.pathsep}{finder}", bare),
        **{f"{label} and no other python": (folder, bare) for label, folder in ways.items()}, "a python that cannot run the step": (broken, bare),
    }
    with concurrent.futures.ThreadPoolExecutor(6) as pool:
        plans = dict(zip(runs, pool.map(lambda pair: world.install("--dry-run", path=f"{pair[0]}{os.pathsep}{pair[1]}"), runs.values())))
    seen = sorted({line.split()[0] for line in ran.read_text().splitlines() if line.startswith("/")}) if ran.exists() else []
    lane.same("no python or uv that a file of the project chooses runs", seen, [])
    lane.check("the python of the user is used in place of them", "code-nav Go: will be set up" in plans["all ways at once"].out, plans["all ways at once"].short())
    for label, said in plans.items():
        lane.check(f"{label}: exit 0, and a plan does not say that bee is installed", said.code == 0 and "bee itself is installed" not in said.out, said.short())
        if label.endswith("no other python"):
            lane.check(f"{label}: the text asks for Python", "no usable Python. Install Python 3.12, 3.13 or 3.14" in said.out, said.short())
    scratch = world.host.target / "k5-tmp"
    put(scratch / "keep", "")
    source = lane.work / "local-source"
    shutil.copytree(lane.work / "release-source", source, symlinks=True)
    (source / "packages/bee-rs/target/release/bee").unlink()
    tool(source / "packages/bee-rs/target/release/bee", world.fake)
    behind = world.root / "linked-tmp"
    behind.symlink_to(scratch)
    for label, more, place in (
        ("a release with a temp folder in the project", (), scratch), ("a local source with a temp folder in the project", ("--source", source), scratch),
        ("a release with a temp folder behind a link", (), behind), ("a local source with a temp folder behind a link", ("--source", source), behind),
    ):
        world.forget()
        said = world.install(*more, extra={"TMPDIR": str(place)})
        lane.check(f"{label}: the text names the reason", "inside the project" in said.out and (not more or "Set TMPDIR" in said.out), said.short())
        world.well(label, said)
        seen = [row for row in world.calls() if row["cwd"].startswith(str(world.host.target)) or row["path"].startswith(str(world.host.target)) and not row["path"].endswith("bee")]
        lane.same(f"{label}: no step runs in the project", sorted({f"{row['tool']} {row.get('verb', '')} in {row['cwd'].removeprefix(str(world.host.target))}" for row in seen}), [])
    said = world.install("--dry-run", system="MINGW64_NT-10.0")
    lane.check("Git Bash on Windows: the text says that there is no support", "has no support on Windows" in said.out, said.short())


def chain(folder, count, end):
    folder.mkdir(parents=True)
    (folder / "1").symlink_to(end)
    for number in range(2, count + 1):
        (folder / str(number)).symlink_to(str(number - 1))
    return folder / str(count)


def one_answer_of_both_programs(case, world):
    world.flag("real-git")
    root, project, links = world.root, world.project, world.root / "links"
    starred, ran = root / "st*r [p] project", root / "project-program-ran"
    links.mkdir()

    def filled(folder, good):
        tool(folder / "python3.13", world.fake if good else f"#!/bin/sh\necho \"$0\" >> '{ran}'\nexit 1\n")
        tool(folder / "git", world.fake)
        return folder

    def link(name, target):
        (links / name).symlink_to(target)
        return links / name

    good, apart = filled(root / "good", True), filled(root / "apart", False)
    for held in (project, starred):
        filled(held / "k5-bin", False)
        (held / "sub").mkdir()
        (held / "out").symlink_to(apart)
    (root / "deep/a/x").mkdir(parents=True)
    filled(root / "deep/a/tools", True)
    filled(links / "tools", False)
    filled(root / "os/usr/bin", True)
    (root / "os/bin").symlink_to("usr/bin")
    (root / "beside").mkdir()
    (root / "to-project").symlink_to("project")
    link("hop", "../deep/a/x")
    link("into", project / "sub")
    link("beside", root / "beside")
    link("loop-a", "loop-b")
    link("loop-b", "loop-a")
    filled(links / "stair x", False)
    named = root / "to-project"
    for name, end, decoy in (("line", project / "k5-bin", good), ("line-near", "../project/k5-bin", good), ("line-through", project / "out", good), ("lines", project / "k5-bin", good), ("line-good", good, project / "k5-bin")):
        link(name, decoy)
        link(name + ("\n\n" if name == "lines" else "\n"), end)
    link("li\nne", project / "k5-bin")
    rows = (
        ("a plain folder", project, good, True),
        ("a folder whose name starts with the name of the project", project, filled(root / "project-tools", True), True),
        ("a link to a folder whose name starts with the name of the project", project, link("near", root / "project-tools"), True),
        ("a merged usr", project, root / "os/bin", True),
        ("dots after a folder link that stays outside", project, link("dots-good", "hop/../tools"), True),
        ("dots after a folder link of the project", project, link("dots-into", "into/../k5-bin"), False),
        ("dots after a folder link that ends in the project", project, link("dots-end", "beside/../project/k5-bin"), False),
        ("dots that go through the project and leave it", project, link("dots-pass", "../project/sub/../../apart"), False),
        ("a loop", project, links / "loop-a", False),
        ("40 links", project, chain(root / "chain-40", 40, good), True),
        ("41 links", project, chain(root / "chain-41", 41, apart), False),
        ("an empty part before a good folder", project, f"{os.pathsep}{good}", True),
        ("an empty part", project, "", False),
        ("a dot part", project, ".", False),
        ("a path with a space", project, filled(root / "with space", True), True),
        ("a path with a star", project, filled(links / "st*r [x]", True), True),
        ("a link to a path with a star", project, link("to-star", "st*r [x]"), True),
        ("a link through the project", project, link("through", project / "out"), False),
        ("a link with a space through the project", project, link("a b*", "../project/out"), False),
        ("the link name of the project", project, named / "k5-bin", False),
        ("a link through the link name of the project", project, link("by-name", "../to-project/out"), False),
        ("a link target that ends in a newline and goes to the project", project, link("to-line", "line\n"), False),
        ("a full link target that ends in a newline and goes to the project", project, link("to-full-line", f"{links}/line\n"), False),
        ("a link target that ends in a newline, then a relative link to the project", project, link("to-line-near", "line-near\n"), False),
        ("a link target that ends in a newline and goes through the project", project, link("to-line-through", "line-through\n"), False),
        ("a link target that ends in two newlines", project, link("to-lines", "lines\n\n"), False),
        ("a link target with a newline in it", project, link("to-middle", "li\nne"), False),
        ("a link target that ends in a newline and stays outside", project, link("to-line-good", "line-good\n"), True),
        ("a normal link beside the links with a newline", project, link("to-normal", "line"), True),
        ("a project behind a link, by its name", named, named / "k5-bin", False),
        ("a project behind a link, by its real path", named, project / "k5-bin", False),
        ("a project behind a link, through it", named, links / "through", False),
        ("a project behind a link, and a folder outside", named, root / "project-tools", True),
        ("a project with a star in its name", starred, starred / "k5-bin", False),
        ("a project with a star in its name, through it", starred, link("through-star", starred / "out"), False),
        ("a folder that the star of the project matches", starred, filled(root / "stair p project/bin", True), True),
    )
    bare, before = case.work / "bin-with-no-python", [tree(project), tree(starred)]
    commands = [world.command("--plan", project=where) for _, where, _, _ in rows]

    def both(pair):
        command, (_, where, folder, _) = pair
        first = world.install("--dry-run", path=f"{folder}{os.pathsep}{bare}", target=where, cwd=project / "k5-bin")
        return first, Case.run(case, command, project / "k5-bin", extra=world.variables({"PATH": str(folder)}))

    with concurrent.futures.ThreadPoolExecutor(8) as pool:
        said = list(pool.map(both, zip(commands, rows)))
    for (label, _, _, trusted), (first, second) in zip(rows, said):
        ready = "code-nav Go: will be set up"
        for name, one, refusal in (("install.sh", first, "no usable Python"), ("setup.py", second, "git is not on PATH")):
            case.check(f"{label}: {name} {'uses' if trusted else 'refuses'} the program", one.code == 0 and (ready in one.out) == trusted and (refusal in one.out) != trusted, one.out[-600:])
    (links / "py").mkdir()
    link("py/python3.13", good / "python3.13")
    link("py/python3.13\n", project / "k5-bin/python3.13")
    for name in ("python3.13", "uv"):
        for end, trusted in (("", True), ("\n", False)):
            place = root / f"answer of {name}{len(end)}"
            tool(place / "git", world.fake)
            tool(place / name, f"#!/bin/sh\nprintf '%s\\n' '{links}/py/python3.13{end}'\n")
            if name == "python3.13" and trusted:
                tool(place / name, f"#!/bin/sh\nexec '{links}/py/python3.13' \"$@\"\n")
            one = world.install("--dry-run", path=f"{place}{os.pathsep}{bare}", target=project, cwd=project / "k5-bin")
            label = f"a {name} that names a path {'with a newline at the end' if end else 'that is good'}"
            case.check(f"{label}: install.sh {'uses' if trusted else 'refuses'} it", one.code == 0 and ("code-nav Go: will be set up" in one.out) == trusted and ("no usable Python" in one.out) != trusted, one.out[-600:])
    ended = root / "ended project\n"
    filled(ended / "k5-bin", False)
    for label, folder, trusted in (("its own folder", ended / "k5-bin", False), ("a link to it", link("to-ended", ended / "k5-bin"), False), ("a folder outside", good, True)):
        one = Case.run(case, world.command("--plan", project=ended), root, extra=world.variables({"PATH": str(folder)}))
        case.check(f"a project whose name ends in a newline, {label}: setup.py {'uses' if trusted else 'refuses'} the program", one.code == 0 and ("code-nav Go: will be set up" in one.out) == trusted, one.out[-600:])
    case.same("no program that a file of the project chooses runs", ran.read_text().splitlines() if ran.exists() else [], [])
    case.same("no file of a project changes", [moved(old, tree(held)) for old, held in zip(before, (project, starred))], [[], []])


def folders_behind_links(case, world):
    root, project = world.root, world.project
    (root / "apart").mkdir()
    (root / "deep/x").mkdir(parents=True)
    (project / "out").symlink_to(root / "apart")
    (root / "through").symlink_to(project / "out")
    (root / "loop").symlink_to("loop")
    (root / "hop").symlink_to("deep/x")
    (root / "dots").symlink_to("hop/../kept")
    (root / "deep/kept").mkdir()
    (root / "project-near").mkdir()
    for place, text in ((root / "through", "is inside the project"), (root / "loop", "cannot be followed"), (chain(root / "chain", 41, root / "apart"), "cannot be followed")):
        for what, more in (("config folder", {"extra": {"BEEHIVE_CONFIG_DIR": str(place)}}), ("backend folder", {"folder": place / "nav"})):
            said = world.setup(**more)
            case.check(f"a {what} at {place.name} stops the step", f"the {what} " in said.out.replace("links of the", "the") and text in said.out, said.short())
    case.same("nothing is built", (world.builds(), world.download.asked, list((root / "apart").iterdir())), ([], [], []))
    world.data, world.config = root / "dots/nav", root / "project-near/config.json"
    said = world.setup(folder=world.data)
    world.expect(said, LANGUAGES)
    case.same("the folder at the end of the links is used", sorted(p.name for p in (root / "deep/kept").iterdir()), ["nav"])


def npm_of_node_through_the_project(case, world):
    root, project = world.root, world.project
    home, evil = root / "node-home", root / "apart/npm"
    put(evil / "bin/npm-cli.js", "")
    (project / "out").symlink_to(evil)
    (home / "lib/node_modules").mkdir(parents=True)
    (home / "lib/node_modules/npm").symlink_to(project / "out")
    (home / "bin").mkdir()
    (world.bin / "node").rename(home / "bin/node")
    said = world.setup(extra={"PATH": f"{home / 'bin'}{os.pathsep}{world.bin}"})
    world.expect(said, LANGUAGES)
    case.same("the npm behind a link of the project does not run", [row["args"] for row in world.calls(tool="node") if any("npm-cli.js" in part for part in row["args"])], [])


def a_step_that_cannot_start(case, world):
    bare = str(case.work / "bin-with-no-python")
    for name, ending in (("exits", "exit 3"), ("is killed", "kill -KILL $$"), ("gets a signal", "kill -TERM $$")):
        place = world.root / name.replace(" ", "-")
        tool(place / "python3.13", f"#!/bin/sh\n[ \"$2\" = -c ] && {{ echo \"$0\"; exit 0; }}\n{ending}\n")
        plan = world.install("--dry-run", path=f"{place}{os.pathsep}{bare}")
        case.check(f"a python that {name}: a dry run names the stop and does not say that bee is installed", plan.code == 0 and "the step ended early" in plan.out and "bee itself is installed" not in plan.out, plan.short())
        said = world.install(path=f"{place}{os.pathsep}{bare}")
        world.well(f"a python that {name}", said)
        case.check(f"a python that {name}: the text comes one time, after the install", said.out.count("bee itself is installed") == 1 and said.out.find("bee installed.") < said.out.find("bee itself is installed"), said.out[-600:])
    case.same("no config is written", world.config.exists(), False)


def side_by_side(case):
    parts = (
        through_the_installer,
        new_install, upgrade_from_four_keys, owner_without_pyright, broken_backend_of_the_owner, one_bad_key_of_the_owner, stopped_build,
        swelsp_that_stops_two_times, servers_that_stop_two_times, no_network, bad_download, half_file_with_the_right_hash, absent_toolchains, no_node,
        deleted_part_folder, old_go_and_changed_module, rustup_proxy, ended_while_another_waits,
        *(ended_step(number, point) for point in POINTS for number in (signal.SIGHUP, signal.SIGTERM)),
        question_that_fails, script_question_that_fails, every_question_fails, unreadable_config, config_behind_a_link, config_behind_more_links, config_that_cannot_be_written,
        config_folder_that_cannot_be_written,
        config_changed_while_it_runs, two_installs_at_once, two_installs_with_one_language, two_configs_with_one_folder, second_install_repairs_the_first,
        changed_program_of_the_maker, older_pin_of_the_maker, programs_of_the_project_1, programs_of_the_project_2, toolchains_in_the_project,
        project_that_holds_too_much, another_account, agent_signs, plan_only, bee_that_reads_less,
        one_answer_of_both_programs, folders_behind_links, npm_of_node_through_the_project, a_step_that_cannot_start,
    )

    def one(part):
        lane = Lane(case, part.__name__)
        try:
            if part in (one_answer_of_both_programs, a_step_that_cannot_start):
                world = InstallerWorld(lane, part.__name__, own_project=True)
            else:
                world = (InstallerWorld if part is through_the_installer else World)(lane, part.__name__)
            part(lane, world)
        except Exception:
            text = traceback.format_exc()
            with lane.transcript.open("a", encoding="utf-8") as log:
                log.write(text)
            lane.wrong.append(f"{lane.title}: the scenario stopped: {text.strip().splitlines()[-1]}")
        return lane

    with concurrent.futures.ThreadPoolExecutor(8) as pool:
        for lane in pool.map(one, parts):
            case.checks += lane.checks
            case.wrong += lane.wrong


play(
    __file__,
    "the installer sets up the backend of `bee nav` one time, keeps what the owner named, runs no program of the project, "
    "and a part that fails leaves bee installed and the config as it was",
    fakes, borrow_the_project, side_by_side,
)
