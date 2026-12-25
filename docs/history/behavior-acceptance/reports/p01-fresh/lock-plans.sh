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
export BEE_SESSION_ID=acceptance-p01-fresh CLAUDE_CODE_SESSION_ID=acceptance-p01-fresh
make_project "$bee" "$repo" "$repo/.bee/verify/acceptance/sample" "$out/project" "$out"
cd "$out/project"
build() { awk -v name="$1" '$1 == name { print $2 }' "$out/builds.tsv"; }
for task in feature bug refactor document; do cp "$here/$task"/journeys/* journeys/; done
mkdir journeys/old-app
git archive "$(build A)" app | tar -x --strip-components=1 -C journeys/old-app

echo "program: $("$bee" --version), sha256 $(sha256sum "$bee" | cut -c1-64)"
for task in feature bug refactor document; do
  printf 'lock %s: ' "$task"
  "$bee" verdict plan lock --file "$here/$task/plan.json" --json | jq -c '{request_id, criteria_revision, unchanged}'
done
judge() {
  local sha run
  sha="$(build "$2")"
  "$bee" verdict submit --request-id "$1" --revision "$sha" --worker coder-1 --json > /dev/null
  run="$("$bee" verdict run --request-id "$1" --json | jq -r .run_id)"
  printf '%s on build %s, %s: ' "$1" "$2" "$run"
  "$bee" verdict decide --request-id "$1" --json |
    jq -c '{verification, reasons, uat: .acceptance.state, cases: [.criteria[].cases[]? | {case, outcome, expected, actual}]}'
}
judge p01-fresh-feature A
judge p01-fresh-bug B
judge p01-fresh-bug A
judge p01-fresh-refactor A
judge p01-fresh-refactor C
judge p01-fresh-document A
