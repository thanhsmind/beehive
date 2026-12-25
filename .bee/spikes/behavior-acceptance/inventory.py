#!/usr/bin/env python3
import argparse
import pathlib
import re
import subprocess
import sys

CRATES = "packages/bee-rs/crates"
TARGETS = ("journey", "contract", "keep", "propose to remove", "not clear yet")
RISKS = ("high", "medium", "low")
COLUMNS = (
    "group",
    "path globs",
    "behavior it protects",
    "risk",
    "target",
    "replacement evidence",
    "owner",
)
BINARY_MARKER = re.compile(r"\bbuilt_bee\s*\(|\bcargo_bin\s*[(!]|CARGO_BIN_EXE_bee\b")
TEST_ATTRIBUTE = re.compile(r"#\[\s*test\s*\]")
IGNORE_ATTRIBUTE = re.compile(r"#\[\s*ignore\b")
FN_ITEM = re.compile(r"\bfn\s+(\w+)")
VALUE_ITEM = re.compile(r"\b(?:const|static)\s+(\w+)\s*:")
INCLUDED_MODULE = re.compile(r'#\[path\s*=\s*"[^"]+"\]\s*(?:pub\s+)?mod\s+(\w+)')
TOKEN_START = re.compile(r'//|/\*|(?<!\w)[bc]?r#*"|(?<!\w)[bc]?"|"|\'')
CHAR_LITERAL = re.compile(r"'(?:\\u\{[0-9a-fA-F_]+\}|\\x[0-9a-fA-F]{2}|\\.|[^\\'\n])'")


def blank(text):
    return re.sub(r"[^\n]", " ", text)


def mask(source):
    code = []
    with_strings = []
    position = 0
    while True:
        found = TOKEN_START.search(source, position)
        if not found:
            break
        start = found.start()
        token = found.group()
        is_comment = False
        if token == "//":
            end = source.find("\n", start)
            end = len(source) if end < 0 else end
            is_comment = True
        elif token == "/*":
            depth = 1
            end = start + 2
            while end < len(source) and depth:
                if source.startswith("/*", end):
                    depth += 1
                    end += 2
                elif source.startswith("*/", end):
                    depth -= 1
                    end += 2
                else:
                    end += 1
            is_comment = True
        elif token == "'":
            literal = CHAR_LITERAL.match(source, start)
            end = literal.end() if literal else start + 1
            if not literal:
                code.append(source[position:end])
                with_strings.append(source[position:end])
                position = end
                continue
        elif "r" in token:
            closing = '"' + "#" * token.count("#")
            end = source.find(closing, found.end())
            end = len(source) if end < 0 else end + len(closing)
        else:
            end = found.end()
            while end < len(source) and source[end] != '"':
                end += 2 if source[end] == "\\" else 1
            end += 1
        code.append(source[position:start])
        with_strings.append(source[position:start])
        piece = source[start:end]
        code.append(blank(piece))
        with_strings.append(blank(piece) if is_comment else piece)
        position = end
    code.append(source[position:])
    with_strings.append(source[position:])
    return "".join(code), "".join(with_strings)


def item_end(code, start):
    depth = 0
    index = start
    while index < len(code):
        char = code[index]
        if char in "([":
            depth += 1
        elif char in ")]":
            depth -= 1
        elif char == ";" and depth == 0:
            return index + 1
        elif char == "{" and depth == 0:
            braces = 0
            while index < len(code):
                if code[index] == "{":
                    braces += 1
                elif code[index] == "}":
                    braces -= 1
                    if braces == 0:
                        return index + 1
                index += 1
            return len(code)
        index += 1
    return len(code)


def items_reaching_binary(code, kept):
    functions = [(m.group(1), m.start(), item_end(code, m.end())) for m in FN_ITEM.finditer(code)]
    values = [(m.group(1), m.start(), item_end(code, m.end())) for m in VALUE_ITEM.finditer(code)]
    direct = lambda start, end: bool(BINARY_MARKER.search(kept[start:end]))
    reaching_values = {name for name, start, end in values if direct(start, end)}
    reaching = {name for name, start, end in functions if direct(start, end)}
    changed = True
    while changed:
        changed = False
        for name, start, end in functions:
            if name in reaching:
                continue
            body = code[code.find("(", start) : end]
            if calls_any(body, reaching) or names_any(body, reaching_values):
                reaching.add(name)
                changed = True
    return reaching


def calls_any(body, names):
    for name in names:
        for call in re.finditer(r"(?:(\w+)::)?(?<!\w)%s\s*\(" % re.escape(name), body):
            qualifier = call.group(1)
            if not qualifier or qualifier == "Self" or not qualifier[0].isupper():
                return True
    return False


def names_any(body, names):
    return any(re.search(r"(?<![.\w])%s(?!\w)" % re.escape(name), body) for name in names)


def scan(path, source):
    code, kept = mask(source)
    reaching = items_reaching_binary(code, kept)
    crate = path.split("/")[0]
    in_tests_folder = path.split("/")[1] == "tests"
    included = INCLUDED_MODULE.findall(kept)
    result = {"tests": 0, "ignored": 0, "binary": 0, "internal": 0, "other": 0}
    previous_end = 0
    for attribute in TEST_ATTRIBUTE.finditer(code):
        function = FN_ITEM.search(code, attribute.end())
        if not function:
            continue
        end = item_end(code, function.end())
        head = code[previous_end : function.start()]
        previous_end = end
        result["tests"] += 1
        if IGNORE_ATTRIBUTE.search(head):
            result["ignored"] += 1
        body = code[function.start() : end]
        if function.group(1) in reaching:
            result["binary"] += 1
        elif not in_tests_folder or crate == "fleet" or any(re.search(r"\b%s::" % m, body) for m in included):
            result["internal"] += 1
        else:
            result["other"] += 1
    return result


def git(root, *arguments):
    return subprocess.run(["git", "-C", str(root), *arguments], check=True, capture_output=True).stdout


def read_tree(root, revision):
    if revision:
        names = git(root, "ls-tree", "-r", "--name-only", revision, "--", CRATES).decode().splitlines()
        read = lambda name: git(root, "show", f"{revision}:{name}").decode("utf-8", "replace")
    else:
        listed = git(root, "ls-files", "--cached", "--others", "--exclude-standard", "--", CRATES)
        names = sorted({n for n in listed.decode().splitlines() if (root / n).is_file()})
        read = lambda name: (root / name).read_text("utf-8", "replace")
    files = {}
    for name in names:
        path = name[len(CRATES) + 1 :]
        parts = path.split("/")
        if len(parts) < 3:
            continue
        if parts[1] == "tests":
            empty = {"tests": 0, "ignored": 0, "binary": 0, "internal": 0, "other": 0}
            files[path] = scan(path, read(name)) if path.endswith(".rs") else empty
        elif parts[1] == "src" and path.endswith(".rs"):
            counted = scan(path, read(name))
            if counted["tests"]:
                files[path] = counted
    return files


def glob_pattern(glob):
    pieces = re.split(r"(\*\*|\*|\?)", glob)
    wild = {"**": ".*", "*": "[^/]*", "?": "[^/]"}
    return re.compile("".join(wild.get(piece, re.escape(piece)) for piece in pieces) + r"\Z")


def table_rows(table):
    rows = []
    inside = False
    for line in pathlib.Path(table).read_text("utf-8").splitlines():
        cells = [c.strip() for c in line.strip().strip("|").split("|")] if line.strip().startswith("|") else None
        if cells is None:
            if inside:
                break
            continue
        if not inside:
            inside = tuple(c.lower() for c in cells) == COLUMNS
            continue
        if all(set(c) <= set("-: ") for c in cells):
            continue
        rows.append(cells)
    return rows


def assign(files, rows):
    problems = []
    groups = {}
    matches = {path: [] for path in files}
    if not rows:
        problems.append("no table with the columns: " + " | ".join(COLUMNS))
    for cells in rows:
        if len(cells) != len(COLUMNS):
            problems.append(f"row has {len(cells)} cells, not {len(COLUMNS)}: {cells[0]}")
            continue
        row = dict(zip(COLUMNS, cells))
        name = row["group"]
        if name in groups:
            problems.append(f"group named twice: {name}")
        globs = re.findall(r"`([^`]+)`", row["path globs"])
        if not globs:
            problems.append(f"{name}: no path glob in backticks")
        if not all(row.values()):
            problems.append(f"{name}: empty cell")
        if row["risk"] not in RISKS:
            problems.append(f"{name}: risk '{row['risk']}' is not one of {RISKS}")
        if row["target"] not in TARGETS:
            problems.append(f"{name}: target '{row['target']}' is not one of {TARGETS}")
        if row["target"] == "propose to remove" and row["replacement evidence"] == "none":
            problems.append(f"{name}: removal proposed with no named replacement")
        groups[name] = []
        for glob in globs:
            pattern = glob_pattern(glob)
            hit = [path for path in files if pattern.match(path)]
            if not hit:
                problems.append(f"{name}: glob matches no file: {glob}")
            for path in hit:
                if name not in matches[path]:
                    matches[path].append(name)
                    groups[name].append(path)
    for path, names in sorted(matches.items()):
        if not names:
            problems.append(f"no row: {path}")
        elif len(names) > 1:
            problems.append(f"more than one row: {path}: {', '.join(names)}")
    return problems, groups


def total(files, paths):
    keys = ("tests", "ignored", "binary", "internal", "other")
    return {key: sum(files[path][key] for path in paths) for key in keys}


def print_counts(files, per_file):
    print("| crate | place | files | test files | tests | ignored | start the binary | in-process internal | other |")
    print("|---|---|---|---|---|---|---|---|---|")
    everything = []
    for crate in ("bee", "fleet"):
        for place in ("src", "tests"):
            paths = [p for p in files if p.startswith(f"{crate}/{place}/")]
            everything += paths
            print_total(files, paths, crate, place)
    print_total(files, everything, "all", "all")
    if per_file:
        print()
        print("| file | tests | ignored | start the binary | in-process internal | other |")
        print("|---|---|---|---|---|---|")
        for path in sorted(files):
            c = files[path]
            print(f"| {path} | {c['tests']} | {c['ignored']} | {c['binary']} | {c['internal']} | {c['other']} |")


def print_total(files, paths, crate, place):
    c = total(files, paths)
    with_tests = sum(1 for p in paths if files[p]["tests"])
    print(
        f"| {crate} | {place} | {len(paths)} | {with_tests} | {c['tests']} | {c['ignored']} "
        f"| {c['binary']} | {c['internal']} | {c['other']} |"
    )


def main():
    parser = argparse.ArgumentParser(description="Read-only count of the tests under packages/bee-rs.")
    parser.add_argument("--rev", help="count the files of this commit, not of the working tree")
    parser.add_argument("--per-file", action="store_true")
    parser.add_argument("--check", metavar="TABLE", help="each file must match exactly one row of this table")
    parser.add_argument("--sizes", metavar="TABLE", help="print files and tests of each row of this table")
    options = parser.parse_args()
    root = pathlib.Path(__file__).resolve().parents[3]
    files = read_tree(root, options.rev)
    if options.check or options.sizes:
        problems, groups = assign(files, table_rows(options.check or options.sizes))
        if options.sizes:
            print("| group | files | tests | start the binary | in-process internal | other |")
            print("|---|---|---|---|---|---|")
            for name, paths in groups.items():
                c = total(files, paths)
                print(f"| {name} | {len(paths)} | {c['tests']} | {c['binary']} | {c['internal']} | {c['other']} |")
        for problem in problems:
            print(problem, file=sys.stderr)
        if problems:
            sys.exit(1)
        if options.check:
            counted = total(files, files)
            print(f"ok: {len(files)} files, {counted['tests']} tests, {len(groups)} rows, each file in exactly one row")
        return
    print_counts(files, options.per_file)


if __name__ == "__main__":
    main()
