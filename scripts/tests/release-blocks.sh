#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
WORK="$(mktemp -d)"
REPO="$WORK/repo"
STUB="$WORK/stub"
CALLS="$WORK/bee.calls"
BLOCK="sample-block: an open sample block"
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@example.invalid
export GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@example.invalid

mkdir -p "$REPO/scripts" "$REPO/.claude-plugin" "$REPO/.codex-plugin" "$REPO/.bee/bin" "$STUB"
cp "$ROOT/scripts/release.sh" "$REPO/scripts/release.sh"
printf '{"version": "1.0.0"}\n' >"$REPO/.claude-plugin/plugin.json"
printf '{"version": "1.0.0"}\n' >"$REPO/.codex-plugin/plugin.json"
printf '#!/bin/sh\necho "$*" >>"%s"\n' "$CALLS" >"$REPO/.bee/bin/bee"
printf '#!/bin/sh\nexit 0\n' >"$STUB/gh"
chmod +x "$REPO/.bee/bin/bee" "$STUB/gh"
git -C "$REPO" init -q -b topic

miss() {
  printf 'FAIL %s\n%s\nscratch: %s\n' "$1" "$OUT" "$WORK" >&2
  exit 1
}

state() {
  git -C "$REPO" rev-parse HEAD
  git -C "$REPO" tag
  git -C "$REPO" status --porcelain --untracked-files=all
}

commit_case() {
  git -C "$REPO" add -A
  git -C "$REPO" commit -qm "$1"
}

stops_with() {
  local name="$1" wanted="$2" version before status
  for version in 2.0.0 1.0.0; do
    before="$(state)"
    status=0
    OUT="$(PATH="$STUB:$PATH" BEE_DISPATCH_ID=stub bash "$REPO/scripts/release.sh" "$version" 2>&1)" || status=$?
    [ "$status" -eq 1 ] || miss "$name $version: expected exit 1, got $status"
    [[ "$OUT" == *"$wanted"* ]] || miss "$name $version: output does not hold: $wanted"
    [ "$(state)" = "$before" ] || miss "$name $version: a file, tag or commit changed"
    [ ! -e "$CALLS" ] || miss "$name $version: bee was called"
  done
  printf 'ok %s\n' "$name"
}

printf '%s\n' "$BLOCK" >"$REPO/scripts/release-blocks.txt"
commit_case open
stops_with "open block stops" "$BLOCK"
[[ "$OUT" == *"nothing was changed" ]] || miss "open block: the message does not end with: nothing was changed"

printf '\n' >"$REPO/scripts/release-blocks.txt"
commit_case empty
stops_with "empty file passes to the branch check" "on branch topic"

git -C "$REPO" rm -q scripts/release-blocks.txt
commit_case missing
stops_with "missing file stops" "release-blocks.txt not found"

printf 'release blocks: 3 cases passed, scratch: %s\n' "$WORK"
