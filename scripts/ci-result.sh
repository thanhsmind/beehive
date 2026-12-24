#!/usr/bin/env bash
set -euo pipefail

LABEL="verify-red"
NAME_LIMIT=50
NAME_CHARS=200
WAIT_SECS="${CI_RESULT_WAIT_SECS:-1800}"
POLL_SECS="${CI_RESULT_POLL_SECS:-30}"

say() { printf 'ci-result: %s\n' "$*" >&2; }

die() {
  say "$*"
  exit 1
}

: "${RUN_ID:?}" "${RUN_EVENT:?}" "${RUN_CONCLUSION:?}" "${RUN_PATH:?}" "${RUN_URL:?}"
RUN_BRANCH="${RUN_BRANCH:-}"
RUN_TITLE="${RUN_TITLE:-}"
RUN_SHA="${RUN_SHA:-}"

[[ "$RUN_ID" =~ ^[0-9]+$ ]] || die 'RUN_ID is not a number'

sha256() {
  if command -v sha256sum > /dev/null 2>&1; then
    sha256sum
  else
    shasum -a 256
  fi
}

plain() {
  local text="${1//\`/}"
  text="${text//$'\r'/}"
  text="${text//$'\n'/ }"
  printf '%s' "${text:0:$NAME_CHARS}"
}

release_tag() {
  local candidate="$RUN_BRANCH"
  if ! [[ "$candidate" =~ ^v[0-9]+\.[0-9]+\.[0-9]+([.+-][0-9A-Za-z.+-]*)?$ ]]; then
    [ "$RUN_WORKFLOW" = "Release binaries" ] || return 0
    candidate="${RUN_TITLE##* }"
    [[ "$candidate" =~ ^v[0-9]+\.[0-9]+\.[0-9]+([.+-][0-9A-Za-z.+-]*)?$ ]] || return 0
  fi
  printf '%s' "$candidate"
}

version_line() {
  if [ -n "$TAG" ]; then
    printf '%s' "$TAG"
    return 0
  fi
  local plugin
  plugin="$(jq -r '.version // "unknown"' .claude-plugin/plugin.json 2> /dev/null || printf 'unknown')"
  printf '%s, not tagged (branch `%s` at %s)' "$(plain "$plugin")" "$(plain "$RUN_BRANCH")" "$(plain "${RUN_SHA:0:8}")"
}

failed_tests() {
  local log_text
  if ! log_text="$(gh run view "$RUN_ID" --log-failed)"; then
    say "cannot read the log of run $RUN_ID"
    return 0
  fi
  sed -nE $'s/\x1b\\[[0-9;]*m//g; s/\r$//; s/^(.*[[:space:]])?test (.+) \\.\\.\\. FAILED$/\\2/p' <<< "$log_text" \
    | LC_ALL=C sort -u
}

failed_steps() {
  local jobs
  jobs="$(gh run view "$RUN_ID" --json jobs)" || die "cannot read the jobs of run $RUN_ID"
  jq -r '
    def bad: . == "failure" or . == "timed_out" or . == "startup_failure";
    ([.jobs[] | select(.conclusion | bad)]) as $failed
    | (if ($failed | length) > 0 then $failed else [.jobs[] | select(.conclusion == "cancelled")] end)
    | if length == 0 then "no failed job"
      else .[] | .name + ": " + (([.steps[]? | select((.conclusion | bad) or .conclusion == "cancelled") | .name] | first) // "no failed step")
      end
  ' <<< "$jobs" | LC_ALL=C sort -u
}

ran_out_of_time() {
  local jobs ids id annotations
  if ! jobs="$(gh run view "$RUN_ID" --json jobs)" \
    || ! ids="$(jq -r '.jobs[] | select(.conclusion == "cancelled") | .databaseId' <<< "$jobs")"; then
    say "cannot read the jobs of run $RUN_ID"
    return 1
  fi
  for id in $ids; do
    if ! annotations="$(gh api "repos/$GH_REPO/check-runs/$id/annotations" --paginate)"; then
      say "cannot read the annotations of job $id"
      continue
    fi
    if jq -e -s 'add | any(.[]?; .message // "" | contains("exceeded the maximum execution time"))' \
      <<< "$annotations" > /dev/null; then
      return 0
    fi
  done
  return 1
}

block() {
  local line count=0 total=0
  printf '```text\n'
  while IFS= read -r line; do
    total=$((total + 1))
    [ "$count" -lt "$NAME_LIMIT" ] || continue
    printf '%s\n' "$(plain "$line")"
    count=$((count + 1))
  done <<< "$1"
  if [ "$total" -gt "$count" ]; then
    printf 'and %s more\n' "$((total - count))"
  fi
  printf '```\n'
}

open_issue_for() {
  local issues
  issues="$(gh issue list --label "$LABEL" --state open --limit 200 --json number,body,comments)" \
    || die 'cannot list the open issues'
  jq -r --arg print "Fingerprint: $1" --arg marker "ci-result-run:$RUN_ID" '
    def lines: (. // "") | split("\n") | map(rtrimstr("\r"));
    [.[] | select(.body | lines | any(. == $print))]
    | if length == 0 then empty
      else (.[0]) as $issue
      | ([$issue.body] + [$issue.comments[]?.body] | map(lines) | add | any(. == $marker)) as $seen
      | "\($issue.number) \(if $seen then "seen" else "new" end)"
      end
  ' <<< "$issues"
}

file_bug() {
  local names heading print found number seen body title
  names="$(failed_tests)"
  heading="Failed tests:"
  if [ -z "$names" ]; then
    names="$(failed_steps)"
    heading="No failed test in the log. Failed job and step:"
  fi
  print="$(printf '%s\n' "$names" | sha256)"
  print="${print:0:16}"
  body="$(mktemp)"
  {
    printf 'Version: %s\n' "$(version_line)"
    printf 'Workflow: %s\n' "$RUN_WORKFLOW"
    printf 'Result: %s\n' "$(plain "$RUN_CONCLUSION")"
    printf 'Run: %s\n\n' "$RUN_URL"
    printf '%s\n\n' "$heading"
    block "$names"
    printf '\nFingerprint: %s\n' "$print"
    printf 'ci-result-run:%s\n' "$RUN_ID"
  } > "$body"
  found="$(open_issue_for "$print")"
  if [ -n "$found" ]; then
    read -r number seen <<< "$found"
    if [ "$seen" = seen ]; then
      say "issue $number already has run $RUN_ID"
      return 0
    fi
    gh issue comment "$number" --body-file "$body"
    return 0
  fi
  gh label create "$LABEL" --color B60205 > /dev/null 2>&1 || true
  title="$LABEL: $RUN_WORKFLOW is red on ${TAG:-a $RUN_EVENT run}"
  gh issue create --title "$title" --label "$LABEL" --body-file "$body"
}

note_release() {
  local result="$1" deadline draft notes prefix body
  deadline=$(($(date +%s) + WAIT_SECS))
  while :; do
    draft="$(gh release view "$TAG" --json isDraft --jq '.isDraft' 2> /dev/null || true)"
    [ "$draft" != false ] || break
    if [ "$(date +%s)" -ge "$deadline" ]; then
      say "no public release $TAG after ${WAIT_SECS}s — no line written"
      return 0
    fi
    sleep "$POLL_SECS"
  done
  prefix="- CI result, $RUN_WORKFLOW: "
  body="$(gh release view "$TAG" --json body --jq '.body')"
  body="$(PREFIX="$prefix" awk 'index($0, ENVIRON["PREFIX"]) != 1' <<< "$body")"
  notes="$(mktemp)"
  printf '%s\n%s%s (%s)\n' "$body" "$prefix" "$result" "$RUN_URL" > "$notes"
  gh release edit "$TAG" --notes-file "$notes"
}

case "${RUN_PATH%%@*}" in
  .github/workflows/ci.yml) RUN_WORKFLOW="CI" ;;
  .github/workflows/windows.yml) RUN_WORKFLOW="Windows" ;;
  .github/workflows/release-binaries.yml) RUN_WORKFLOW="Release binaries" ;;
  *) die 'RUN_PATH is not a watched workflow' ;;
esac

TAG="$(release_tag)"

case "$RUN_EVENT" in
  schedule | workflow_dispatch) ;;
  push)
    if [ -z "$TAG" ]; then
      say 'a normal push — nothing to file'
      exit 0
    fi
    ;;
  *)
    say "event $(plain "$RUN_EVENT") — nothing to file"
    exit 0
    ;;
esac

case "$RUN_CONCLUSION" in
  success) result="green" ;;
  failure | timed_out | startup_failure) result="red" ;;
  cancelled)
    result="no result"
    if ran_out_of_time; then
      RUN_CONCLUSION="timed_out"
      result="red"
    fi
    ;;
  *) result="no result" ;;
esac

if [ "$result" = red ]; then
  file_bug
fi
if [ -n "$TAG" ]; then
  note_release "$result"
fi
