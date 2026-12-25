#!/usr/bin/env bash
set -u
export PYTHONDONTWRITEBYTECODE=1
store="$(mktemp -d)"
empty="$(mktemp -d)"
evidence="$BEE_ACCEPTANCE_EVIDENCE"
tasks() { python3 app/tasks.py --store "$store" "$@"; }
seen() { awk '{$1=$1}1' "$1" | sort | paste -sd';' -; }
answers() { tasks results invoice-1; tasks results invoice-2; }

tasks start invoice-1
tasks start invoice-2 --interrupt
answers > "$evidence/results-before.txt"
tasks list > "$evidence/list-stopped.txt"
stopped_exit=$?
answers > "$evidence/results-after.txt"

tasks resume invoice-2
tasks list > "$evidence/list-resumed.txt"
resumed_exit=$?

python3 app/tasks.py --store "$empty" list > "$evidence/list-empty.txt" 2> "$evidence/list-empty-errors.txt"
empty_exit=$?

run="python3 app/tasks.py --store DIR"
setup="$run start invoice-1; $run start invoice-2 --interrupt"
python3 journeys/note.py list-all-states compare \
  "exit 0: invoice-1 done;invoice-2 running" \
  "exit $stopped_exit: $(seen "$evidence/list-stopped.txt")" \
  "$setup; $run list" list-stopped.txt results-before.txt
python3 journeys/note.py list-changes-nothing compare \
  "list exit 0; $(cat "$evidence/results-before.txt")" \
  "list exit $stopped_exit; $(cat "$evidence/results-after.txt")" \
  "$setup; $run results invoice-2; $run list; $run results invoice-2" results-before.txt results-after.txt
python3 journeys/note.py list-after-resume compare \
  "exit 0: invoice-1 done;invoice-2 done" \
  "exit $resumed_exit: $(seen "$evidence/list-resumed.txt")" \
  "$setup; $run resume invoice-2; $run list" list-resumed.txt
python3 journeys/note.py list-empty-store compare \
  "exit 0: 0 lines, 0 error lines" \
  "exit $empty_exit: $(wc -l < "$evidence/list-empty.txt") lines, $(wc -l < "$evidence/list-empty-errors.txt") error lines" \
  "python3 app/tasks.py --store EMPTY_DIR list" list-empty.txt list-empty-errors.txt
exit 0
