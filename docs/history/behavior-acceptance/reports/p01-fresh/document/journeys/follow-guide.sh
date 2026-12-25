#!/usr/bin/env bash
set -u
export PYTHONDONTWRITEBYTECODE=1
guide="docs/finish-an-interrupted-task.md"
guided="$(mktemp -d)"
direct="$(mktemp -d)"
evidence="$BEE_ACCEPTANCE_EVIDENCE"
tasks() { python3 app/tasks.py "$@"; }
field() { python3 -c 'import json, sys; print(json.load(open(sys.argv[1]))[sys.argv[2]])' "$1" "$2"; }

for store in "$guided" "$direct"; do tasks --store "$store" start invoice-5 --interrupt; done
tasks --store "$direct" resume invoice-5
tasks --store "$direct" results invoice-5 > "$evidence/direct.json"

cp "$guide" "$evidence/guide.md"
python3 - "$guide" > "$evidence/commands.txt" <<'PY'
import re
import sys

text = open(sys.argv[1]).read()
for block in re.findall(r"^```bash\n(.*?)^```", text, re.M | re.S):
    print(block, end="")
PY
failed=0
: > "$evidence/operator-screen.txt"
while IFS= read -r line; do
  [ -n "$line" ] || continue
  line="${line//<dir>/$guided}"
  line="${line//<task>/invoice-5}"
  bash -c "$line" >> "$evidence/operator-screen.txt" 2>&1 < /dev/null || failed=$((failed + 1))
done < "$evidence/commands.txt"
tasks --store "$guided" results invoice-5 > "$evidence/guided.json"
states="$(grep -o '"state": "[a-z]*"' "$evidence/operator-screen.txt" | cut -d'"' -f4)"

again="start a task with --interrupt, then type each command of $guide in order"
python3 journeys/note.py guide-finishes-task compare \
  "failed commands: 0, state done" \
  "failed commands: $failed, state $(field "$evidence/guided.json" state)" \
  "$again" guide.md commands.txt operator-screen.txt guided.json
python3 journeys/note.py guide-shows-state compare \
  "first running, last done" \
  "first $(head -n 1 <<< "$states"), last $(tail -n 1 <<< "$states")" \
  "$again" commands.txt operator-screen.txt
python3 journeys/note.py guide-repeats-no-work compare \
  "state done, results: $(field "$evidence/direct.json" results), start commands: 0" \
  "state $(field "$evidence/guided.json" state), results: $(field "$evidence/guided.json" results), start commands: $(grep -c ' start ' "$evidence/commands.txt")" \
  "$again" commands.txt direct.json guided.json
exit 0
