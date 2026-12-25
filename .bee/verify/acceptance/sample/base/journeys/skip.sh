#!/usr/bin/env bash
set -u
export PYTHONDONTWRITEBYTECODE=1
store="$(mktemp -d)"
after="$BEE_ACCEPTANCE_EVIDENCE/after.json"
python3 app/tasks.py --store "$store" start invoice-7
python3 app/tasks.py --store "$store" results invoice-7 > "$after"
state="$(python3 -c 'import json, sys; print(json.load(open(sys.argv[1]))["state"])' "$after")"
python3 journeys/note.py resume-once skip "results: 1" "the runner skipped the case" "bash journeys/resume.sh"
python3 journeys/note.py resume-finishes compare "state done" "state $state" "bash journeys/resume.sh" after.json
exit 0
