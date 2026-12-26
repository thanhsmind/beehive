#!/usr/bin/env bash

CASE_SECONDS=150

die() {
  printf 'run-core: %s\n' "$*" >&2
  exit 2
}

say() {
  printf 'run-core: %s\n' "$*"
}

clean_environment() {
  local name
  for name in $(compgen -e); do
    case "$name" in
      PASEO_* | BEE_* | CORE_* | CLAUDE* | PI_* | CODEX_* | ANTIGRAVITY_* | GEMINI_* | HERDR_* | TMUX* | WAGGLEDANCE_* | GIT_* | VERIFY_*)
        unset "$name"
        ;;
    esac
  done
}

isolate_global_config() {
  mkdir -p "$1/global-config" || return 1
  export BEEHIVE_CONFIG_DIR="$1/global-config"
}

build_bee() {
  local source="$1" log="$2" manifest="$1/packages/bee-rs/Cargo.toml" folder
  PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash "$source/scripts/own-profile.sh" \
    cargo build --release --manifest-path "$manifest" > "$log" 2>&1 || return 1
  folder="$(PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash "$source/scripts/own-profile.sh" --dir --manifest-path "$manifest")" || return 1
  [ -x "$folder/bee" ] || return 1
  printf '%s/bee\n' "$folder"
}

run_feature() {
  local name
  name="$(git -C "$1" symbolic-ref --quiet --short HEAD 2>/dev/null)"
  name="${name##*/}"
  if [ "$name" = main ] || [ "$name" = master ] || ! [[ "$name" =~ ^[a-z0-9][a-z0-9-]{0,60}$ ]]; then
    name="core-journeys"
  fi
  printf '%s\n' "$name"
}

has_storage() {
  (cd "$2" && "$1" storage audit > /dev/null 2>&1)
}

find_python() {
  local name
  for name in python3 python; do
    if "$name" -c 'import sys; sys.exit(sys.version_info[0] != 3)' > /dev/null 2>&1; then
      printf '%s\n' "$name"
      return 0
    fi
  done
  return 1
}

case_name() {
  local name="${1##*/}"
  printf '%s\n' "${name%.*}"
}

case_names() {
  local file
  while IFS= read -r file; do
    [ -z "$file" ] || printf '%s ' "$(case_name "$file")"
  done
}

select_cases() {
  local folder="$1" only="$2" file name want
  for file in "$folder"/K[0-9]*-*.py "$folder"/K[0-9]*-*.sh; do
    [ -f "$file" ] || continue
    [ -x "$file" ] || die "the case $file is not executable"
    name="$(case_name "$file")"
    if [ -z "$only" ]; then
      printf '%s\n' "$file"
      continue
    fi
    for want in ${only//,/ }; do
      if [ "$name" = "$want" ] || [ "${name%%-*}" = "$want" ]; then
        printf '%s\n' "$file"
        break
      fi
    done
  done | sort -V
}

check_names() {
  local only="$1" names want hit name
  names="$(printf '%s\n%s\n' "$2" "$3" | case_names)"
  [ -n "$names" ] || [ -n "$only" ] || die "there is no case"
  [ -z "$only" ] || [ -n "${only//,/}" ] || die "--only names no case"
  for want in ${only//,/ }; do
    hit=0
    for name in $names; do
      if [ "$name" = "$want" ] || [ "${name%%-*}" = "$want" ]; then
        hit=1
      fi
    done
    [ "$hit" -eq 1 ] || die "no case is named $want"
  done
}

plan_cases() {
  local here="$1" only="$2" extended="$3" all
  cases="" exceptions="" asked=""
  if [ -n "$only" ] || [ -z "$extended" ]; then
    cases="$(select_cases "$here/cases" "$only")" || return 1
    exceptions="$(select_cases "$here/exceptions" "$only")" || return 1
    (check_names "$only" "$cases" "$exceptions") || return 1
  fi
  if [ -n "$extended" ]; then
    asked="$(select_cases "$here/extended" "$extended")" || return 1
    (check_names "$extended" "$asked" "") || return 1
  fi
  all="$(select_cases "$here/extended" "")" || return 1
  not_asked="$(printf '%s\n' "$all" | while IFS= read -r file; do
    case $'\n'"$asked"$'\n' in *$'\n'"$file"$'\n'*) ;; *) printf '%s\n' "$file" ;; esac
  done)"
}

exception_reason() {
  local reason
  reason="$(sed -n 's/^REASON = "\(.*\)"$/\1/p' "$1" | head -n 1)"
  printf '%s\n' "${reason:-no reason is given in the file}"
}

shared_folders() {
  local work="$1" managed="$2" template
  mkdir -p "$work/home" "$work/git-template" || return 1
  printf 'gitdir: no-repository-here\n' > "$work/.git" || return 1
  isolate_global_config "$work" || return 1
  export HOME="$work/home" USERPROFILE="$work/home"
  if [ -z "$managed" ]; then
    mkdir -p "$work/tmp" || return 1
    export TMPDIR="$work/tmp"
  fi
  export GIT_TEMPLATE_DIR="$work/git-template"
  template="$GIT_TEMPLATE_DIR"
  ! command -v cygpath > /dev/null 2>&1 || template="$(cygpath -m "$template")"
  unset XDG_CONFIG_HOME XDG_STATE_HOME XDG_CACHE_HOME XDG_DATA_HOME
  export GIT_CONFIG_NOSYSTEM=1 PYTHONDONTWRITEBYTECODE=1
  printf '[user]\n\tname = core journeys\n\temail = core@example.invalid\n[init]\n\tdefaultBranch = main\n[commit]\n\tgpgsign = false\n[core]\n\tautocrlf = false\n[gc]\n\tauto = 0\n[init]\n\ttemplateDir = "%s"\n' "$template" > "$work/home/.gitconfig"
}

make_source() {
  local repo="$1" source="$2" part file name
  mkdir -p "$source/packages/bee" "$source/skills" || return 1
  for part in . packages packages/bee; do
    for file in "$repo/$part"/* "$repo/$part"/.[!.]*; do
      name="${file##*/}"
      [ -e "$file" ] || continue
      case "$part/$name" in
        ./packages | ./skills | ./expertise | ./.git | ./.bee | ./.claude | ./.agents | ./.codex | packages/bee | packages/bee/playbooks) continue ;;
      esac
      ln -s "$file" "$source/$part/$name" || return 1
    done
  done
  cp -R "$repo/skills/bee-hive" "$source/skills/"
}

make_project() {
  local bee="$1" run="$2" root="$2/project"
  git init -q --template= -b main "$root" || return 1
  mkdir -p "$root/src" || return 1
  printf '# project\n' > "$root/README.md"
  printf 'a\n' > "$root/src/a.txt"
  git -C "$root" add -A && git -C "$root" commit -q -m "seed the project" || return 1
  (cd "$run/source" && "$bee" onboard --repo-root "$root" --apply --json --design-packs none --no-statusline) || return 1
  mkdir -p "$root/.bee/bin" || return 1
  [ -e "$root/.bee/bin/${bee##*/}" ] || cp "$bee" "$root/.bee/bin/" || return 1
  (cd "$root" && "$bee" config set --key worktree_first --value off --json) || return 1
  git -C "$root" -c core.bigFileThreshold=1 add -A && git -C "$root" commit -q -m "onboard bee"
}

picture() {
  "$1" - "$2" "$3" "${4:-}" <<'PY'
import hashlib
import json
import pathlib
import subprocess
import sys

bee, run = sys.argv[1], pathlib.Path(sys.argv[2])
root = run / "project"


def say(*argv):
    return subprocess.run(argv, cwd=root, capture_output=True, text=True, encoding="utf-8", check=False).stdout


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()[:12] if path.is_file() else "no file"


def files(folder):
    return sorted(path.relative_to(folder).as_posix() for path in folder.rglob("*") if path.is_file())


def listed(*argv):
    text = say(bee, *argv, "--json")
    try:
        return json.loads(text)
    except ValueError:
        sys.exit(f"bee {' '.join(argv)} gave no JSON: {text[:200]}")


def stored(name):
    path = root / ".bee" / name
    return json.loads(path.read_text(encoding="utf-8")) if path.is_file() else {}


def tested(name):
    path = root / ".bee" / name
    if not path.is_file():
        return "no record"
    try:
        return "green" if json.loads(path.read_text(encoding="utf-8")).get("green") is True else "red"
    except (ValueError, AttributeError):
        return "not readable"


held = listed("reservations", "list", "--active-only")
sessions = listed("state", "session", "list")
state = stored("state.json")
operations = ("MERGE_HEAD", "REBASE_HEAD", "CHERRY_PICK_HEAD", "REVERT_HEAD", "BISECT_START", "index.lock")
now = {
    "branch": say("git", "symbolic-ref", "--short", "HEAD").strip(),
    "unsaved file": say("git", "status", "--porcelain", "--untracked-files=all").splitlines(),
    "worktree": [line for line in say("git", "worktree", "list", "--porcelain").splitlines() if line.startswith("worktree ")],
    "worktree grant": sorted(stored("runtime/worktree-grants.json")),
    "folder beside the project": sorted(path.name for path in run.glob("project--*")),
    "git branch": say("git", "for-each-ref", "--format=%(refname)", "refs/heads", "refs/tags", "refs/stash").splitlines(),
    "git operation": [name for name in operations if (root / ".git" / name).exists()],
    "git config": digest(root / ".git/config"),
    "project config": digest(root / ".bee/config.json"),
    "local config": digest(root / ".bee/config.local.json"),
    "global config": [f"{name} {digest(run / 'global-config' / name)}" for name in files(run / "global-config")],
    "git config of the home folder": digest(run / "home/.gitconfig"),
    "claim": files(root / ".bee/claims") if (root / ".bee/claims").is_dir() else [],
    "reservation": [f"{row.get('agent')} {row.get('path')}" for row in held["reservations"]],
    "hold": [f"{row.get('cell')} {row.get('path')}" for row in held["cross_worktree"]],
    "live session": [row["id"] for row in sessions if not row.get("closed_at")],
    "phase": state.get("phase"),
    "waits for": state.get("waiting_on"),
    "worker": [row.get("nickname") for row in state.get("workers", [])],
    "handoff": digest(root / ".bee/HANDOFF.json"),
    "test record .bee/logs/test-results.json": tested("logs/test-results.json"),
}
if not sys.argv[3]:
    print(json.dumps(now, ensure_ascii=False, indent=1))
    sys.exit(0)
left = []
for part, was in json.loads(pathlib.Path(sys.argv[3]).read_text(encoding="utf-8")).items():
    have = now[part]
    if have == was:
        continue
    if isinstance(was, list):
        left += [f"{part}: {item}" for item in have if item not in was]
        left += [f"{part} is gone: {item}" for item in was if item not in have]
    else:
        left.append(f"{part}: {was} -> {have}")
print("\n".join(left))
sys.exit(bool(left))
PY
}

left_behind() {
  picture "$1" "$2" "$3" "$4" 2>&1
}

keep_small_files() {
  local file
  for file in "$1"/*; do
    [ -f "$file" ] && [ ! -L "$file" ] || continue
    cp "$file" "$2/" || say "cannot keep $file"
  done
}

run_case() {
  local file="$1" run="$2" bee="$3" repo="$4" python="$5" work="$6" name folder shown code started
  local -a command
  name="$(case_name "$file")"
  folder="$work/cases/$name"
  shown="$run/cases/$name"
  started="$(date +%s)"
  mkdir -p "$folder" "$shown" || return 1
  case "$file" in
    *.py) command=("$python" "$file") ;;
    *) command=(bash "$file") ;;
  esac
  command -v timeout > /dev/null 2>&1 && command=(timeout -k 5 "$CASE_SECONDS" "${command[@]}")
  CORE_BEE="$bee" CORE_OUT="$folder" CORE_REPO="$repo" CORE_PROJECT="$work/project" CORE_SOURCE="$work/source" \
    CORE_RESULTS="$run/results/$name.jsonl" PYTHONPATH="$repo/.bee/verify/core/cases" \
    "${command[@]}" > "$shown/case.log" 2>&1 < /dev/null
  code=$?
  [ "$folder" = "$shown" ] || keep_small_files "$folder" "$shown"
  printf '%s %s\n' "$code" "$(($(date +%s) - started))" > "$run/results/$name.exit"
}

judge_results() {
  "$1" - "$2" "$3" <<'PY'
import json
import pathlib
import sys

run = pathlib.Path(sys.argv[1])
made = pathlib.Path(sys.argv[2]).resolve() / "cases"
plan = [(line.split("\t") + [""])[:4] for line in (run / "plan.txt").read_text(encoding="utf-8").splitlines()]
keys = ("case", "outcome", "expected", "actual", "evidence", "reproduce")
passed = asked = waiting = apart = 0


def command(name, flag):
    return f"bash .bee/verify/core/run-core --build {flag} {name} --out <dir>"


def row(name, outcome, expected, actual, evidence="", flag="--only"):
    return {"case": name, "outcome": outcome, "expected": expected, "actual": actual, "evidence": str(evidence), "reproduce": command(name, flag)}


def kept(line):
    try:
        copy = run / "cases" / pathlib.Path(line["evidence"]).relative_to(made)
    except (TypeError, ValueError):
        return line
    return {**line, "evidence": str(copy)} if copy.is_file() else line


def read(name):
    code, seconds = (run / "results" / f"{name}.exit").read_text().split()
    log = run / "cases" / name / "case.log"
    lines, problem = [], ""
    try:
        text = (run / "results" / f"{name}.jsonl").read_text(encoding="utf-8")
        lines = [json.loads(line) for line in text.splitlines() if line.strip()]
    except FileNotFoundError:
        pass
    except ValueError as error:
        problem = f"a result line is not JSON: {error}"
    for line in lines:
        lost = [key for key in keys if not isinstance(line, dict) or key not in line]
        if lost:
            problem = f"a result line has no {', '.join(lost)}"
        elif line["outcome"] not in ("pass", "fail", "error"):
            problem = f"the outcome {line['outcome']!r} is not pass, fail or error"
    if not lines and not problem:
        problem = f"the case wrote no result line, exit {code}"
    if not problem and code != "0" and all(line["outcome"] == "pass" for line in lines):
        problem = f"the case says pass but gave exit {code}"
    if problem:
        lines = [row(name, "error", "one result line", problem, log)]
    left = (run / "results" / f"{name}.left").read_text(encoding="utf-8").strip()
    if left:
        lines = [line for line in lines if line["outcome"] != "pass"]
        lines.append(row(name, "error", "the project is as it was before the case", "left behind: " + "; ".join(left.splitlines()), log))
    return lines, seconds


with (run / "results.jsonl").open("w", encoding="utf-8") as merged:
    for kind, name, reason, group in plan:
        flag = "--extended" if "extended" in (kind, group) else "--only"
        if kind == "case":
            asked += 1
            lines, seconds = read(name)
            bad = [line for line in lines if line["outcome"] != "pass"]
            passed += not bad
            lines = [{**line, "reproduce": command(name, flag)} for line in lines]
            word = bad[0]["outcome"].upper() if bad else "ok"
            print(f"  {word:<6}{name}  ({seconds}s)")
            for line in bad:
                line = kept(line)
                print(f"         expected {line['expected']}\n         actual   {line['actual']}\n         evidence {line['evidence']}")
        elif kind == "extended":
            apart += 1
            print(f"  not run  {name}  {reason}\n         on request: {command(name, flag)}")
            lines = [row(name, "not-run", "the case runs on request only", reason, flag=flag)]
        else:
            waiting += kind == "exception"
            asked += kind == "stopped"
            print(f"  not run  {name}  {reason}")
            lines = [row(name, "not-run", "the case runs", reason, flag=flag)]
        for line in map(kept, lines):
            merged.write(json.dumps(line, ensure_ascii=False) + "\n")
more = (f"; {waiting} not run" if waiting else "") + (f"; {apart} extended not run" if apart else "")
print(f"run-core: {passed} of {asked} cases pass{more}; results in {run / 'results.jsonl'}")
sys.exit(1 if passed != asked else 3 if waiting else 0)
PY
}
