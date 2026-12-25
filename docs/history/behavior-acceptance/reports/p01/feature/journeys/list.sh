#!/usr/bin/env bash
set -u
export PYTHONDONTWRITEBYTECODE=1
evidence="$BEE_ACCEPTANCE_EVIDENCE"
rows() { python3 -c 'import json, sys
try:
    print(sorted((row["task"], row["state"]) for row in json.load(open(sys.argv[1]))))
except (ValueError, KeyError, TypeError):
    print("no readable list")' "$1"; }

full="$(mktemp -d)"
python3 app/tasks.py --store "$full" start invoice-1
python3 app/tasks.py --store "$full" start invoice-2
python3 app/tasks.py --store "$full" start invoice-3 --interrupt
python3 app/tasks.py --store "$full" list > "$evidence/full.json" 2> "$evidence/full.err"
python3 journeys/note.py list-shows-each-task compare \
  "[('invoice-1', 'done'), ('invoice-2', 'done'), ('invoice-3', 'running')]" "$(rows "$evidence/full.json")" \
  "python3 app/tasks.py --store DIR list, after two finished tasks and one interrupted task" full.json full.err

python3 app/tasks.py --store "$(mktemp -d)" list > "$evidence/empty.json" 2> "$evidence/empty.err"
code=$?
python3 journeys/note.py list-of-an-empty-store compare "exit 0, []" "exit $code, $(rows "$evidence/empty.json")" \
  "python3 app/tasks.py --store EMPTY_DIR list" empty.json empty.err
exit 0
