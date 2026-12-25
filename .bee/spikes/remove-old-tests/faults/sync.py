import hashlib, os, pathlib, stat, subprocess, sys
top = pathlib.Path(__file__).resolve().parents[4]
T = top/".bee/tmp"
C = {"a": T/"rot-1/clone", "b": T/"rot-5/clone", "c": T/"rot-5/clone-b", "d": T/"rot-5/clone-c"}
REV = "79324f3cc"
rows = [l.split("\t", 1) for l in subprocess.run(["git", "-C", str(top), "ls-tree", "-r", "-z", REV], capture_output=True, text=True, check=True).stdout.split("\0") if l]
want = {p: m.split() for m, p in rows}
def have(f):
    if f.is_symlink(): d = os.readlink(f).encode(); m = "120000"
    elif f.is_file(): d = f.read_bytes(); m = "100755" if f.stat().st_mode & stat.S_IXUSR else "100644"
    else: return None
    return [m, hashlib.sha1(b"blob %d\0" % len(d) + d).hexdigest()]
def differs(clone):
    return [p for p, (m, _, h) in want.items() if m != "160000" and have(clone/p) != [m, h]]
def extra(clone):
    out = subprocess.run(["git", "-C", str(clone), "ls-files", "-co", "--exclude-standard", "-z"], capture_output=True, text=True, check=True).stdout.split("\0")
    return [p for p in out if p and p not in want and (clone/p).exists()]
if __name__ == "__main__":
    for tag, clone in C.items():
        bad = differs(clone)
        if "--write" in sys.argv:
            for p in bad:
                m, _, h = want[p]
                f = clone/p
                if m == "120000": print("link differs", p); continue
                f.parent.mkdir(parents=True, exist_ok=True)
                f.write_bytes(subprocess.run(["git", "-C", str(top), "cat-file", "blob", h], capture_output=True, check=True).stdout)
                f.chmod(0o755 if m == "100755" else 0o644)
            print(tag, "wrote", len(bad))
        print(tag, clone, "files", len(want), "differ", differs(clone), "extra", extra(clone))
