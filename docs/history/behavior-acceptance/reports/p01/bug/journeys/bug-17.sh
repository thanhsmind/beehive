#!/usr/bin/env bash
set -u
export PYTHONDONTWRITEBYTECODE=1
evidence="$BEE_ACCEPTANCE_EVIDENCE"
store="$(mktemp -d)"
tasks() { python3 app/tasks.py --store "$store" "$@"; }
count() { python3 -c 'import json, sys; print(json.load(open(sys.argv[1]))["results"])' "$1"; }

tasks start invoice-17 --interrupt
tasks resume invoice-17
tasks resume invoice-17
tasks results invoice-17 > "$evidence/after.json"
python3 journeys/note.py bug-17-one-result compare "results: 1" "results: $(count "$evidence/after.json")" \
  "python3 app/tasks.py --store DIR start invoice-17 --interrupt; then resume invoice-17 two times; then results invoice-17" after.json

tasks resume invoice-99 2> "$evidence/absent.err"
code=$?
tasks results invoice-99 > "$evidence/absent.json"
python3 journeys/note.py resume-of-an-absent-task compare "exit 3, results: 0" "exit $code, results: $(count "$evidence/absent.json")" \
  "python3 app/tasks.py --store EMPTY_DIR resume invoice-99" absent.json absent.err
exit 0
