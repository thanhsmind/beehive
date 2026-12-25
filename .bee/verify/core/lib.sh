#!/usr/bin/env bash

CASE_SECONDS=150

die() {
  printf 'run-core: %s\n' "$*" >&2
  exit 2
}

say() {
  printf 'run-core: %s\n' "$*"
}

clean_core_environment() {
  local name
  clean_environment
  for name in $(compgen -e); do
    case "$name" in
      BEE_* | CORE_* | CLAUDE* | PI_* | CODEX_* | ANTIGRAVITY_* | GEMINI_* | HERDR_* | TMUX* | WAGGLEDANCE_* | GIT_* | VERIFY_*)
        unset "$name"
        ;;
    esac
  done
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

half_the_cores() {
  local cores
  cores="$(getconf _NPROCESSORS_ONLN 2> /dev/null || nproc 2> /dev/null || echo 2)"
  [ "$cores" -ge 4 ] 2> /dev/null || cores=2
  printf '%s\n' "$((cores / 2))"
}

case_name() {
  local name="${1##*/}"
  printf '%s\n' "${name%.*}"
}

select_cases() {
  local folder="$1" only="$2" file name want found="" hit
  local -a files=()
  for file in "$folder"/K[0-9]*-*.py "$folder"/K[0-9]*-*.sh; do
    [ -f "$file" ] || continue
    [ -x "$file" ] || die "the case $file is not executable"
    files+=("$file")
  done
  [ "${#files[@]}" -gt 0 ] || die "no case in $folder"
  if [ -z "$only" ]; then
    printf '%s\n' "${files[@]}" | sort -V
    return
  fi
  for want in ${only//,/ }; do
    hit=0
    for file in "${files[@]}"; do
      name="$(case_name "$file")"
      if [ "$name" = "$want" ] || [ "${name%%-*}" = "$want" ]; then
        found+="$file"$'\n'
        hit=1
      fi
    done
    [ "$hit" -eq 1 ] || die "no case is named $want in $folder"
  done
  [ -n "$found" ] || die "--only names no case"
  printf '%s' "$found" | sort -Vu
}

run_case() {
  local file="$1" run="$2" bee="$3" repo="$4" python="$5" name folder code started
  local -a command
  name="$(case_name "$file")"
  folder="$run/cases/$name"
  started="$(date +%s)"
  mkdir -p "$folder" || return 1
  case "$file" in
    *.py) command=("$python" "$file") ;;
    *) command=(bash "$file") ;;
  esac
  command -v timeout > /dev/null 2>&1 && command=(timeout -k 5 "$CASE_SECONDS" "${command[@]}")
  isolate_global_config "$folder" || return 1
  mkdir -p "$folder/home" "$folder/tmp"
  export HOME="$folder/home" USERPROFILE="$folder/home" TMPDIR="$folder/tmp"
  unset XDG_CONFIG_HOME XDG_STATE_HOME XDG_CACHE_HOME XDG_DATA_HOME
  export GIT_CONFIG_NOSYSTEM=1 PYTHONDONTWRITEBYTECODE=1
  printf '[user]\n\tname = core journeys\n\temail = core@example.invalid\n[init]\n\tdefaultBranch = main\n[commit]\n\tgpgsign = false\n[core]\n\tautocrlf = false\n' > "$folder/home/.gitconfig"
  CORE_BEE="$bee" CORE_OUT="$folder" CORE_REPO="$repo" CORE_RESULTS="$run/results/$name.jsonl" \
    "${command[@]}" > "$folder/case.log" 2>&1 < /dev/null
  code=$?
  printf '%s %s\n' "$code" "$(($(date +%s) - started))" > "$run/results/$name.exit"
}

judge_results() {
  "$1" - "$2" "$3" <<'PY'
import json
import pathlib
import sys

run = pathlib.Path(sys.argv[1])
names = [pathlib.Path(line).stem for line in sys.argv[2].splitlines() if line]
keys = ("case", "outcome", "expected", "actual", "evidence", "reproduce")
passed = 0
with (run / "results.jsonl").open("w", encoding="utf-8") as merged:
    for name in names:
        ending = run / "results" / f"{name}.exit"
        code, seconds = ending.read_text().split() if ending.exists() else ("none", "?")
        source = run / "results" / f"{name}.jsonl"
        lines, problem = [], ""
        try:
            lines = [json.loads(line) for line in source.read_text(encoding="utf-8").splitlines() if line.strip()]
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
            lines = [{
                "case": name, "outcome": "error", "expected": "one result line", "actual": problem,
                "evidence": str(run / "cases" / name / "case.log"),
                "reproduce": f"bash .bee/verify/core/run-core --build --only {name} --out <dir>",
            }]
        for line in lines:
            merged.write(json.dumps(line, ensure_ascii=False) + "\n")
        bad = [line for line in lines if line["outcome"] != "pass"]
        passed += not bad
        word = bad[0]["outcome"].upper() if bad else "ok"
        print(f"  {word:<6}{name}  ({seconds}s)")
        for line in bad:
            print(f"         expected {line['expected']}\n         actual   {line['actual']}\n         evidence {line['evidence']}")
print(f"run-core: {passed} of {len(names)} cases pass; results in {run / 'results.jsonl'}")
sys.exit(passed != len(names))
PY
}

reads_own_config() {
  local mark="mark-$$-$RANDOM" file="$CORE_OUT/global-config/config.json" seen probe="$CORE_OUT/tmp/probe"
  git init -q "$probe" || return 1
  printf '{"core_mark":"%s"}\n' "$mark" > "$file"
  seen="$(cd "$probe" && "$CORE_BEE" config get --global --key core_mark --json 2> /dev/null)"
  printf '{}\n' > "$file"
  case "$seen" in *"$mark"*) return 0 ;; esac
  return 1
}

write_result() {
  "$(find_python)" - "$@" <<'PY'
import json
import os
import sys

case, outcome, expected, actual = sys.argv[1:5]
line = {
    "case": case, "outcome": outcome, "expected": expected, "actual": actual, "evidence": os.environ["CORE_OUT"] + "/case.log",
    "reproduce": f"bash .bee/verify/core/run-core --bee {os.environ['CORE_BEE']} --only {case} --out <dir>",
}
with open(os.environ["CORE_RESULTS"], "a", encoding="utf-8") as out:
    out.write(json.dumps(line, ensure_ascii=False) + "\n")
PY
}

drive_control_bee() {
  local case_id expected="$1"
  case_id="$(case_name "$0")"
  shift
  if ! reads_own_config; then
    write_result "$case_id" error "$expected" "bee reads a global config that is not in CORE_OUT"
    exit 1
  fi
  export VERIFY_HOME="$CORE_OUT/verify"
  . "$CORE_REPO/.bee/verify/verify-app/control-bee" "" > /dev/null
  bee_bin() { printf '%s' "$CORE_BEE"; }
  cmd_cleanup() { return 0; }
  while [ $# -ge 2 ]; do
    DRIVE_FAILS=0
    drive_feature "$1" "$2"
    shift 2
  done | tee "$CORE_OUT/drives.txt"
  if grep -Eq '^  FAIL .*\((launch|doctor),' "$CORE_OUT/drives.txt"; then
    write_result "$case_id" error "$expected" "the sandbox did not start: $(tr -s ' \n' ' ' < "$CORE_OUT/drives.txt")"
    exit 1
  fi
  if [ "$(grep -c '^  ok ' "$CORE_OUT/drives.txt")" -gt 0 ] && ! grep -q '^  FAIL ' "$CORE_OUT/drives.txt"; then
    write_result "$case_id" pass "$expected" "$(tr -s ' \n' ' ' < "$CORE_OUT/drives.txt")"
    exit 0
  fi
  write_result "$case_id" fail "$expected" "$(tr -s ' \n' ' ' < "$CORE_OUT/drives.txt")"
  exit 1
}
