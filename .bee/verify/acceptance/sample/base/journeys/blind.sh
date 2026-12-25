#!/usr/bin/env bash
set -u
export PYTHONDONTWRITEBYTECODE=1
store="$(mktemp -d)"
seen="$BEE_ACCEPTANCE_EVIDENCE/blind.json"
tasks() { python3 app/tasks.py --store "$store" "$@"; }

tasks start invoice-7 --interrupt
tasks resume invoice-7
tasks results invoice-7 > "$seen"
state="$(python3 -c 'import json, sys; print(json.load(open(sys.argv[1]))["state"])' "$seen")"
python3 journeys/note.py resume-once compare "state done" "state $state" "bash journeys/blind.sh" blind.json
python3 journeys/note.py resume-finishes compare "state done" "state $state" "bash journeys/blind.sh" blind.json
exit 0
