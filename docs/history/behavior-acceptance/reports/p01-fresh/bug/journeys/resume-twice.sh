#!/usr/bin/env bash
set -u
export PYTHONDONTWRITEBYTECODE=1
store="$(mktemp -d)"
evidence="$BEE_ACCEPTANCE_EVIDENCE"
tasks() { python3 app/tasks.py --store "$store" "$@"; }
field() { python3 -c 'import json, sys; print(json.load(open(sys.argv[1]))[sys.argv[2]])' "$1" "$2"; }

tasks start invoice-8
tasks start invoice-9 --interrupt
tasks results invoice-9 > "$evidence/stopped.json"
tasks resume invoice-9
tasks results invoice-9 > "$evidence/resumed-once.json"
tasks resume invoice-9
second_exit=$?
tasks results invoice-9 > "$evidence/resumed-twice.json"
tasks results invoice-8 > "$evidence/other-task.json"

run="python3 app/tasks.py --store DIR"
again="$run start invoice-8; $run start invoice-9 --interrupt; $run resume invoice-9; $run resume invoice-9"
python3 journeys/note.py bug-resume-twice compare \
  "exit 0, state done, results: 1" \
  "exit $second_exit, state $(field "$evidence/resumed-twice.json" state), results: $(field "$evidence/resumed-twice.json" results)" \
  "$again; $run results invoice-9" stopped.json resumed-once.json resumed-twice.json
python3 journeys/note.py other-task-keeps-result compare \
  "state done, results: 1" \
  "state $(field "$evidence/other-task.json" state), results: $(field "$evidence/other-task.json" results)" \
  "$again; $run results invoice-8" other-task.json
exit 0
