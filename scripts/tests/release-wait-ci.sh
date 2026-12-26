#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
WORK="$(mktemp -d)"
STUB="$WORK/stub"
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@example.invalid
export GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@example.invalid
REAL_GIT="$(command -v git)"
export REAL_GIT

mkdir -p "$STUB"
cat >"$STUB/gh" <<'STUBEOF'
#!/usr/bin/env bash
if [ "$1 $2" = "release view" ]; then
  printf '%s\n' draft=false bee-x86_64-unknown-linux-gnu bee-aarch64-unknown-linux-gnu bee-x86_64-pc-windows-msvc.exe SHA256SUMS
fi
STUBEOF
cat >"$STUB/git" <<'STUBEOF'
#!/usr/bin/env bash
case "$1" in
  push) printf 'git %s\n' "$*" >>"$CALLS" ;;
  tag) if [ $# -gt 1 ]; then printf 'git %s\n' "$*" >>"$CALLS"; fi ;;
esac
exec "$REAL_GIT" "$@"
STUBEOF
cat >"$STUB/bee" <<'STUBEOF'
#!/usr/bin/env bash
[ "$1 $2" = "ci check" ] || exit 0
printf 'ci check %s\n' "$4" >>"$CALLS"
n="$(grep -c '^ci check' "$CALLS")"
read -r -a plan <<<"$PLAN"
word="${plan[n - 1]:-${plan[${#plan[@]} - 1]}}"
report() {
  printf 'ci check %s: %s\n  CI %s run 1\n  Windows %s\n' "$SHA" "$1" "$2" "$3"
}
SHA="$4"
case "$word" in
  pass) report pass green "green run 2"; exit 0 ;;
  pending) report pending pending "green run 2"; exit 3 ;;
  missing) report fail missing missing; exit 1 ;;
  red) report fail green "red run 2"; exit 1 ;;
  cancelled) report fail cancelled "pending run 2"; exit 1 ;;
  error) echo "bee ci check: gh is down" >&2; exit 2 ;;
esac
STUBEOF
chmod +x "$STUB/gh" "$STUB/git" "$STUB/bee"

new_repo() {
  REPO="$WORK/$1/repo"
  CALLS="$WORK/$1/calls"
  export CALLS
  mkdir -p "$REPO/scripts" "$REPO/.claude-plugin" "$REPO/.codex-plugin" "$REPO/.bee/bin"
  : >"$CALLS"
  cp "$ROOT/scripts/release.sh" "$REPO/scripts/release.sh"
  : >"$REPO/scripts/release-blocks.txt"
  printf '#!/bin/sh\nif [ "$1" = --dir ]; then echo "%s"; fi\n' "$STUB" >"$REPO/scripts/own-profile.sh"
  printf '{"version": "1.0.0"}\n' >"$REPO/.claude-plugin/plugin.json"
  printf '{"version": "1.0.0"}\n' >"$REPO/.codex-plugin/plugin.json"
  cp "$STUB/bee" "$REPO/.bee/bin/bee"
  "$REAL_GIT" init -q --bare "$WORK/$1/origin.git"
  "$REAL_GIT" -C "$REPO" init -q -b main
  "$REAL_GIT" -C "$REPO" remote add origin "$WORK/$1/origin.git"
  "$REAL_GIT" -C "$REPO" add -A
  "$REAL_GIT" -C "$REPO" commit -qm seed
}

miss() {
  printf 'FAIL %s\n%s\ncalls:\n%s\nscratch: %s\n' "$NAME" "$1" "$(cat "$CALLS")" "$WORK" >&2
  printf '%s\n' "$OUT" >&2
  exit 1
}

run_release() {
  STATUS=0
  OUT="$(PATH="$STUB:$PATH" BEE_DISPATCH_ID=stub PLAN="$1" \
    BEE_RELEASE_CI_POLL_SECS=0 BEE_RELEASE_CI_WAIT_SECS="${LIMIT:-60}" \
    timeout 20 bash "$REPO/scripts/release.sh" 1.0.0 "${@:2}" 2>&1)" || STATUS=$?
}

line_of() { grep -n -m1 -- "$1" "$CALLS" | cut -d: -f1; }

tags() {
  "$REAL_GIT" -C "$REPO" tag
  "$REAL_GIT" -C "$WORK/$NAME/origin.git" tag
}

stops_untagged() {
  NAME="$1"
  new_repo "$NAME"
  run_release "$2" --wait-ci
  [ "$STATUS" -eq 1 ] || miss "expected exit 1, got $STATUS"
  [ -z "$(tags)" ] || miss "a tag was made"
  [[ "$OUT" == *"$3"* ]] || miss "output does not hold: $3"
  [[ "$OUT" == *"main is pushed, the tag v1.0.0 is not made"* ]] || miss "the stop does not say what is left"
  [[ "$OUT" == *"repair on main, then run scripts/release.sh 1.0.0 --wait-ci again"* ]] || miss "the stop does not say how to resume"
  printf 'ok %s\n' "$NAME"
}

NAME=green
new_repo "$NAME"
run_release "missing error pending pass" --wait-ci
[ "$STATUS" -eq 0 ] || miss "expected exit 0, got $STATUS"
[ "$(tags | tr '\n' ' ')" = "v1.0.0 v1.0.0 " ] || miss "the tag is not local and on origin"
[ "$(sed -n "1,$(($(line_of '^git tag') - 1))p" "$CALLS" | grep -c '^ci check')" -eq 4 ] || miss "the tag does not follow the fourth check"
[ "$(line_of '^git push origin main')" -lt "$(line_of '^ci check')" ] || miss "the check does not follow the push of main"
[[ "$OUT" == *"waiting for the required workflows"* && "$OUT" == *"ci       green on"* ]] || miss "the wait has no start line or no end line"
printf 'ok %s\n' "$NAME"

stops_untagged red "pending red" "CI is not green: Windows red"
stops_untagged cancelled "cancelled" "CI is not green: CI cancelled"
LIMIT=1 stops_untagged timeout "pending" "did not turn green within 1s"
stops_untagged errors "error" "failed 10 times in a row"
[ "$(grep -c '^ci check' "$CALLS")" -eq 10 ] || miss "expected 10 checks"

NAME=no-flag
new_repo "$NAME"
run_release "pass"
[ "$STATUS" -eq 0 ] || miss "expected exit 0, got $STATUS"
[ "$(line_of '^git push origin v1.0.0')" -lt "$(line_of '^ci check')" ] || miss "a ci check ran before the tag"
printf 'ok %s\n' "$NAME"

printf 'release wait ci: 6 cases passed, scratch: %s\n' "$WORK"
