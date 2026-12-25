#!/usr/bin/env bash
set -euo pipefail
[ $# -eq 2 ] || { echo 'usage: probe-repair.sh <bee> <new dir>' >&2; exit 2; }
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
repo="$(git -C "$here" rev-parse --show-toplevel)"
bee="$(realpath "$1")"
. "$repo/.bee/verify/acceptance/lib.sh"
clean_environment
mkdir "$2"
out="$(cd "$2" && pwd -P)"
isolate_global_config "$out"
export BEE_SESSION_ID=acceptance-probe CLAUDE_CODE_SESSION_ID=acceptance-probe
fake_gh "$out/gh"
export PATH="$out/gh/bin:$PATH"
make_project "$bee" "$repo" "$repo/.bee/verify/acceptance/sample" "$out/project" "$out"
cd "$out/project"
build() { awk -v name="$1" '$1 == name { print $2 }' "$out/builds.tsv"; }
ci() {
  local row="$1" id="$2" sha
  sha="$(build "$row")"
  jq -n --arg sha "$sha" --arg conclusion "$3" --argjson id "$id" \
    '[{name: "CI", headSha: $sha, databaseId: $id, event: "push", status: "completed", conclusion: $conclusion, createdAt: "2026-12-25T00:00:00Z"}]' > "$out/gh/runs/$sha.json"
}
plan() {
  jq -n --arg id "$1" --arg command "bash journeys/$2" '{
    schema: "bee-acceptance-plan/1", request_id: $id, project: "sample", goal_id: "g", task_id: $id, feature: $id,
    profile: "code", goal: "A resumed task has one result", author: "verifier",
    criteria: [
      {criterion_id: "AC-01", text: "One result", required: true, evidence_kind: "e2e", cases: ["resume-once"]},
      {criterion_id: "AC-02", text: "The task ends", required: true, evidence_kind: "e2e", cases: ["resume-finishes"]}],
    harness: ["journeys"], journeys: [{id: "J1", command: $command, covers: ["AC-01", "AC-02"], timeout_secs: 60}],
    ci: {required: true, checks: ["CI"]}, uat_required: true}' > "$out/$1.json"
  "$bee" verdict plan lock --file "$out/$1.json" --json 2> /dev/null > /dev/null
}
probe() {
  local id="$1" label="$2" folder="$out/$1"
  mkdir "$folder"
  "$bee" verdict submit --request-id "$id" --revision "$(build "$label")" --worker coder --json > /dev/null 2>&1
  "$bee" verdict run --request-id "$id" --json > "$folder/run.json" 2> /dev/null
  "$bee" verdict decide --request-id "$id" --json > "$folder/verdict.json" 2> /dev/null
  "$bee" verdict report --request-id "$id" --json 2> /dev/null | jq -r .report > "$folder/report.md"
}
bad=0
same() {
  if [ "$2" = "$3" ]; then printf 'PASS %s: %s\n' "$1" "$3"; else printf 'FAIL %s: expected %s, got %s\n' "$1" "$2" "$3"; bad=1; fi
}
value() { jq -r "$2" "$out/$1"; }
lines() { grep -c -- "$2" "$out/$1/report.md" || true; }

cat > journeys/lost.sh <<'J'
#!/usr/bin/env bash
bash journeys/resume.sh
sed -i 's/"after.json"\]/"gone.json"]/' "$BEE_ACCEPTANCE_RESULTS"
J
sha256sum "$bee"
version="$("$bee" --version | awk '{ print $NF }')"

ci A 4101 success
plan lost lost.sh
probe lost A
same 'lost evidence: outcomes of the journey' 'pass pass' "$(value lost/run.json '[.cases[].outcome] | join(" ")')"
same 'lost evidence: dropped paths' 'gone.json gone.json' "$(value lost/run.json '[.dropped_evidence[].path] | join(" ")')"
same 'lost evidence: decision' 'unverified dangling_evidence' "$(value lost/verdict.json '.verification + " " + (.reasons | join(","))')"
same 'lost evidence: approval commands in the report' 0 "$(lines lost 'bee gate')"

ci B 4102 success
plan rejected resume.sh
probe rejected B
same 'rejected: decision' 'rejected case_failed' "$(value rejected/verdict.json '.verification + " " + (.reasons | join(","))')"
same 'rejected: approval commands in the report' 0 "$(lines rejected 'bee gate')"
same 'rejected: advice to try the build' 0 "$(lines rejected 'Try the build')"
same 'rejected: the report says when the approval comes' 1 "$(lines rejected 'Acceptance comes after the build is verified')"

plan verified resume.sh
probe verified A
same 'verified: decision' 'verified' "$(value verified/verdict.json .verification)"
same 'verified: approval command' 1 "$(lines verified 'bee gate --lane verified --name uat --approved true')"
for id in rejected verified; do
  run="$(value $id/run.json .run_id)"
  same "$id: environment line" \
    "- test environment: os $(value $id/run.json .environment.os), arch $(value $id/run.json .environment.arch), bee version $version, run $run, started $(value $id/run.json .started_at)" \
    "$(grep -- '^- test environment' "$out/$id/report.md" || true)"
done
same 'rejected: CI line' '- CI check `CI`: green, CI run 4102' "$(grep -- '^- CI check' "$out/rejected/report.md" || true)"
same 'verified: CI line' '- CI check `CI`: green, CI run 4101' "$(grep -- '^- CI check' "$out/verified/report.md" || true)"

ci C 4103 failure
plan red-ci resume.sh
probe red-ci C
same 'red CI: decision' 'rejected ci_failed' "$(value red-ci/verdict.json '.verification + " " + (.reasons | join(","))')"
same 'red CI: CI line' '- CI check `CI`: red, CI run 4103' "$(grep -- '^- CI check' "$out/red-ci/report.md" || true)"
rm "$out/gh/runs/$(build C).json"
plan no-ci resume.sh
probe no-ci C
same 'no CI: decision' 'unverified ci_missing' "$(value no-ci/verdict.json '.verification + " " + (.reasons | join(","))')"
same 'no CI: CI line' '- CI check `CI`: missing' "$(grep -- '^- CI check' "$out/no-ci/report.md" || true)"

same 'bee_version in the run record' "$version" "$(value verified/run.json .environment.bee_version)"
same 'bee_version in the verdict' "$version" "$(value verified/verdict.json .bee_version)"
exit "$bad"
