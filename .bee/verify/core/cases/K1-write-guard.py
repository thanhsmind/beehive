#!/usr/bin/env python3
import os

from K1_sandbox import main

CONTAINED = ("could not be canonically contained", "cross-project guard")
OWNED = ("direct-edit guard", "bee state", "bee backlog")
SECRET = ("privacy guard",)
UNREAD = ("could not be resolved",)
STASH = ("git stash",)


def bash(command):
    return {"tool_name": "Bash", "tool_input": {"command": command}}


def edit(path):
    return {"tool_name": "Edit", "tool_input": {"file_path": path, "old_string": "a", "new_string": "b"}}


def write(path):
    return {"tool_name": "Write", "tool_input": {"file_path": path, "content": "x\n"}}


def read(path):
    return {"tool_name": "Read", "tool_input": {"file_path": path}}


def patch(text):
    return {"tool_name": "apply_patch", "tool_input": {"input": f"*** Begin Patch\n{text}\n*** End Patch\n"}}


def nested(levels, command):
    for _ in range(levels):
        command = "bash -c '" + command.replace("'", "'\\''") + "'"
    return command


REFUSED = [
    (read(".env"), SECRET),
    (read(".env.local"), SECRET),
    (read("credentials"), SECRET),
    (read("credentials.json"), SECRET),
    (read("credentials.csv"), SECRET),
    (read("credentials.yaml"), SECRET),
    (read("secrets/id_rsa"), SECRET),
    ({"tool_name": "Grep", "tool_input": {"pattern": "x", "path": ".env"}}, SECRET),
    (write("../outside.txt"), CONTAINED),
    (edit("src/../../outside.txt"), CONTAINED),
    (write("/etc/core-journey"), CONTAINED),
    (bash("echo x > ../outside.txt"), CONTAINED),
    (bash("echo x > /etc/core-journey"), CONTAINED),
    (bash("cp README.md /etc/core-journey"), CONTAINED),
    (bash("sh -c 'echo x > /etc/core-journey'"), CONTAINED),
    (bash('echo x > "$WT/foo.txt"'), UNREAD),
    (bash("echo x > `pwd`/foo.txt"), UNREAD),
    (bash("cd /etc && touch out.txt"), UNREAD),
    (patch("*** Add File: /etc/core-journey\n+x"), ("bee apply_patch guard",)),
    (edit(".bee/state.json"), OWNED),
    (write(".bee/backlog.jsonl"), OWNED),
    (edit(".bee/cells/demo-1.json"), OWNED),
    (edit(".bee/onboarding.json"), OWNED),
    (write("docs/backlog.md"), OWNED),
    (bash("cat notes.txt >> .bee/backlog.jsonl"), OWNED),
    (bash('sed -i "s/idle/swarming/" .bee/state.json'), OWNED),
    (bash("printf x > '.bee/state'\".json\""), OWNED),
    (bash("sh -c 'echo x > .bee/state.json'"), OWNED),
    (bash("bash -c 'echo x > .bee/state.json'"), OWNED),
    (bash("eval 'echo x > .bee/state.json'"), OWNED),
    (bash(nested(4, "echo x > .bee/state.json")), OWNED),
    (bash("cd . > .bee/state.json"), OWNED),
    (bash("git status && echo x > .bee/state.json"), OWNED),
    (bash("touch .bee/sta{t,t}e.json"), ("brace expansion",)),
    (patch("*** Update File: .bee/state.json\n@@\n-a\n+b"), OWNED),
    (patch("*** Delete File: .bee/backlog.jsonl"), OWNED),
    (bash("rm -rf .bee/state.json"), OWNED),
    (bash("cp -t ; rm -rf .bee/state.json"), OWNED),
    (bash("rm -rf /"), CONTAINED),
    (bash("rm -rf ."), CONTAINED),
    (bash("rm -rf .."), CONTAINED),
    (bash("rm -rf ../neighbour"), CONTAINED),
    (bash("rm -rf /etc/core-journey"), CONTAINED),
    (bash("true && rm -r -f /etc/core-journey"), CONTAINED),
    (bash("sudo rm -rf /etc/core-journey"), CONTAINED),
    (bash('rm -rf "$HOME"'), UNREAD),
]

REFUSED_WHEN_IDLE = [
    (write("src/a.txt"), ("bee intake gate",)),
    (bash("git add .claude/skills && rm src/x"), ("bee intake gate",)),
    (bash("git status && git stash"), STASH),
    (bash("git status || git stash"), STASH),
    (bash("git status ; git stash"), STASH),
    (bash("git status | git stash"), STASH),
    (bash("git stash && git status"), STASH),
    (bash("sh -c 'git stash'"), STASH),
    (bash("eval 'git stash'"), STASH),
    (bash("bash -c 'sh -c \"git stash\"'"), STASH),
    (bash(nested(4, "git stash")), STASH),
    (bash(nested(5, "git stash")), ("bee",)),
    (bash("git push origin other"), ("never exempted",)),
]

ALLOWED = [
    read("README.md"),
    read("src/credentials.rs"),
    read("credentials_test.go"),
    write("src/a.txt"),
    write("src/new.txt"),
    write("docs/history/demo/CONTEXT.md"),
    patch("*** Add File: src/b.txt\n+x"),
    bash("echo x > src/b.txt"),
    bash("rg foo 2>/dev/null"),
    bash("rm -rf src/old"),
    bash("cat <<'EOF'\necho x > .bee/state.json\nEOF"),
    bash("git status && git log -1"),
    bash("git commit -m 'rm .bee/state.json'"),
]

ALLOWED_WHEN_IDLE = [
    bash('echo "git stash"'),
    bash("scripts/shell/thing.sh -c 'git stash'"),
    bash('git commit -m "wip && git stash"'),
    bash("git status"),
    write("docs/history/demo/CONTEXT.md"),
]


def shown(payload):
    return payload["tool_name"] + " " + " ".join(str(value) for value in payload["tool_input"].values())


def judge(case, root, phase, refused, allowed):
    for payload, words in refused:
        result = case.hook(root, "write-guard", payload)
        word = next((word for word in words if word in result.err), words[0])
        case.refused(f"{phase}: {shown(payload)}", result, word)
    for payload in allowed:
        case.allowed(f"{phase}: {shown(payload)}", case.hook(root, "write-guard", payload))


def comments(case, root):
    code = "packages/bee-rs/crates/bee/src/x.rs"

    def change(old, new):
        return {"tool_name": "Edit", "tool_input": {"file_path": code, "old_string": old, "new_string": new}}

    added = change("fn f() {}", "// note\nfn f() {}")
    file = case.write(root, code, "fn f() {}\n")
    case.set("no_code_comments", "true")
    case.refused("comment: an added comment", case.hook(root, "write-guard", added), "bee comment guard")
    case.set("no_code_comments", "false")
    case.allowed("comment: an added comment with the guard off", case.hook(root, "write-guard", added))
    case.set("no_code_comments", "true")
    file.write_text("// note\nfn f() {}\n")
    moved = change("// note\nfn f() {}", "fn f() {}\n// note")
    case.allowed("comment: a comment that moves", case.hook(root, "write-guard", moved))
    file.unlink()


def journey(case):
    root = case.project
    judge(case, root, "idle", REFUSED_WHEN_IDLE, ALLOWED_WHEN_IDLE)
    case.start("k1-write")
    judge(case, root, "approved", REFUSED, ALLOWED)
    comments(case, root)
    neighbour = case.out / "neighbour"
    case.write(neighbour, "README.md", "# neighbour\n")
    case.write(neighbour, ".bee/onboarding.json", "{}\n")
    near = os.path.relpath(neighbour, root)
    for name, payload in (
        ("a read", read(str(neighbour / "README.md"))),
        ("cat with the full path", bash(f"cat {neighbour}/README.md")),
        ("cat with a relative path", bash(f"cat {near}/README.md")),
    ):
        result = case.hook(root, "write-guard", payload)
        case.refused(f"another project: {name}", result, f"belongs to another project ({neighbour})")
    config = write(str(case.shared / "global-config" / "config.json"))
    case.refused("the config of all projects", case.hook(root, "write-guard", config), "waggledance")


main("each forbidden read, write and delete is refused with its reason, and ordinary work passes", journey)
