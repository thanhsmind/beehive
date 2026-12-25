#!/usr/bin/env bash
set -u
export PYTHONDONTWRITEBYTECODE=1
old_store="$(mktemp -d)"
moved_store="$(mktemp -d)"
new_store="$(mktemp -d)"
evidence="$BEE_ACCEPTANCE_EVIDENCE"
old() { python3 journeys/old-app/tasks.py "$@"; }
new() { python3 app/tasks.py "$@"; }

for store in "$old_store" "$moved_store"; do
  old --store "$store" start invoice-1
  old --store "$store" start invoice-2 --interrupt
done

use() {
  "$1" --store "$2" results invoice-1; echo "exit $?"
  "$1" --store "$2" resume invoice-2; echo "exit $?"
  "$1" --store "$2" results invoice-2; echo "exit $?"
  "$1" --store "$2" resume absent-task; echo "exit $?"
  "$1" --store "$2" results absent-task; echo "exit $?"
}
use old "$old_store" > "$evidence/old-build.txt" 2>&1
use new "$moved_store" > "$evidence/new-build.txt" 2>&1

files() { (cd "$new_store" && find . -type f ! -name '*.state' -exec sha256sum {} + | sort -k2); }
new --store "$new_store" start invoice-3
files > "$evidence/files-one-result.txt"
new --store "$new_store" start invoice-4
files > "$evidence/files-two-results.txt"
kept="$(comm -12 <(sort "$evidence/files-one-result.txt") <(sort "$evidence/files-two-results.txt") | wc -l)"

python3 journeys/note.py old-store-same-answers compare \
  "$(cat "$evidence/old-build.txt")" \
  "$(cat "$evidence/new-build.txt")" \
  "bash journeys/old-store.sh" old-build.txt new-build.txt
python3 journeys/note.py one-file-per-result compare \
  "files after result 1: 1, after result 2: 2, first file unchanged: 1" \
  "files after result 1: $(wc -l < "$evidence/files-one-result.txt"), after result 2: $(wc -l < "$evidence/files-two-results.txt"), first file unchanged: $kept" \
  "python3 app/tasks.py --store DIR start invoice-3; find DIR -type f; python3 app/tasks.py --store DIR start invoice-4; find DIR -type f" \
  files-one-result.txt files-two-results.txt
exit 0
