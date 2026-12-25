#!/usr/bin/env bash
set -euo pipefail
[ $# -eq 2 ] || { echo 'usage: lock-plans.sh <bee> <new dir>' >&2; exit 2; }
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
repo="$(git -C "$here" rev-parse --show-toplevel)"
bee="$(realpath "$1")"
. "$repo/.bee/verify/acceptance/lib.sh"
clean_environment
mkdir "$2"
out="$(cd "$2" && pwd -P)"
isolate_global_config "$out"
export BEE_SESSION_ID=acceptance-p01 CLAUDE_CODE_SESSION_ID=acceptance-p01
make_project "$bee" "$repo" "$repo/.bee/verify/acceptance/sample" "$out/project" "$out"
cd "$out/project"
cp "$here"/feature/journeys/* "$here"/bug/journeys/* journeys/
build() { awk -v name="$1" '$1 == name { print $2 }' "$out/builds.tsv"; }

echo "program: $("$bee" --version), sha256 $(sha256sum "$bee" | cut -c1-64)"
for task in feature bug refactor document; do
  printf 'lock %s: ' "$task"
  "$bee" verdict plan lock --file "$here/$task/plan.json" --json | jq -c '{request_id, criteria_revision, unchanged}'
done
judge() {
  local sha
  sha="$(build "$2")"
  "$bee" verdict submit --request-id "$1" --revision "$sha" --worker coder-1 --json > /dev/null
  "$bee" verdict run --request-id "$1" --json > /dev/null
  printf '%s on build %s: ' "$1" "$2"
  "$bee" verdict decide --request-id "$1" --json |
    jq -c '{verification, reasons, uat: .acceptance.state, cases: [.criteria[].cases[] | {case, outcome, expected, actual}]}'
}
judge p01-feature A
judge p01-bug B
judge p01-bug A
judge p01-refactor C
