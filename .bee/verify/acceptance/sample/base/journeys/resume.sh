#!/usr/bin/env bash
set -u
export PYTHONDONTWRITEBYTECODE=1
store="$(mktemp -d)"
evidence="$BEE_ACCEPTANCE_EVIDENCE"
tasks() { python3 app/tasks.py --store "$store" "$@"; }
field() { python3 -c 'import json, sys; print(json.load(open(sys.argv[1]))[sys.argv[2]])' "$1" "$2"; }

tasks start invoice-7 --interrupt
tasks results invoice-7 > "$evidence/before.json"
tasks resume invoice-7
tasks results invoice-7 > "$evidence/after.json"

reproduce="python3 app/tasks.py --store DIR start invoice-7 --interrupt; python3 app/tasks.py --store DIR resume invoice-7; python3 app/tasks.py --store DIR results invoice-7"
python3 journeys/note.py resume-once compare "results: 1" "results: $(field "$evidence/after.json" results)" "$reproduce" before.json after.json
python3 journeys/note.py resume-finishes compare "state done" "state $(field "$evidence/after.json" state)" "$reproduce" after.json
exit 0
