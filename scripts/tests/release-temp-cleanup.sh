#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
SCRIPT="${1:-$ROOT/scripts/release.sh}"
[ -f "$SCRIPT" ] || { echo "FAIL: $SCRIPT not found" >&2; exit 1; }

mkdir -p "$ROOT/.bee/tmp"
WORK="$(mktemp -d "$ROOT/.bee/tmp/release-temp-cleanup.XXXXXX")"
LIB="$WORK/functions.sh"
STUB="$WORK/stub"
MANIFEST="$WORK/plugin.json"
NEW_VERSION="99.99.99"
FAILURES=0

miss() {
  echo "FAIL $1" >&2
  FAILURES=$((FAILURES + 1))
}

mkdir "$STUB"
printf '%s\n' '#!/usr/bin/env bash' 'echo "stub rm refused: $*" >&2' 'exit 1' >"$STUB/rm"
chmod +x "$STUB/rm"

{
  sed -n '/^log() /p' "$SCRIPT"
  sed -n '/^fail() /p' "$SCRIPT"
  sed -n '/^drop_temp() {$/,/^}$/p' "$SCRIPT"
  sed -n '/^  bump_version_field() {$/,/^  }$/p' "$SCRIPT"
} >"$LIB"

for name in log fail bump_version_field; do
  grep -Eq "^ *$name\(\)" "$LIB" || { echo "FAIL: $name not found in $SCRIPT" >&2; exit 1; }
done

run_case() {
  local name="$1" rm_kind="$2" path="$PATH"
  shift 2
  if [ "$rm_kind" = refused ]; then
    path="$STUB:$PATH"
  fi
  TEMPS="$WORK/$name"
  ERR="$WORK/$name.err"
  mkdir -p "$TEMPS"
  STATUS=0
  PATH="$path" TMPDIR="$TEMPS" bash -c 'set -euo pipefail; . "$1"; shift; "$@"' \
    case "$LIB" "$@" >"$WORK/$name.out" 2>"$ERR" || STATUS=$?
}

expect_status() {
  [ "$STATUS" -eq "$2" ] || miss "$1: expected exit $2, got $STATUS; stderr: $(cat "$ERR")"
}

expect_one_warning() {
  local count
  count="$(grep -c 'warn:' "$ERR" || true)"
  [ "$count" -eq 1 ] || miss "$1: expected one warning, got $count; stderr: $(cat "$ERR")"
  grep 'warn:' "$ERR" | grep -Fq -- "$2" || miss "$1: no warning names $2"
}

expect_silent() {
  [ ! -s "$ERR" ] || miss "$1: expected empty stderr, got: $(cat "$ERR")"
}

expect_bumped() {
  diff <(sed "s/\"version\": \"[^\"]*\"/\"version\": \"$NEW_VERSION\"/" "$ROOT/.claude-plugin/plugin.json") \
    "$MANIFEST" >/dev/null || miss "$1: the manifest does not hold only the new version"
}

make_backup() {
  mkdir "$1"
  cp "$ROOT/.claude-plugin/plugin.json" "$1/claude-plugin.json"
  cp "$ROOT/.codex-plugin/plugin.json" "$1/codex-plugin.json"
}

leftover() {
  find "$TEMPS" -mindepth 1 -maxdepth 1
}

cp "$ROOT/.claude-plugin/plugin.json" "$MANIFEST"
run_case bump-refused refused bump_version_field "$MANIFEST" "$NEW_VERSION"
expect_status "bump, refused rm" 0
expect_bumped "bump, refused rm"
LEFT="$(leftover)"
[ -f "$LEFT" ] || miss "bump, refused rm: expected one leftover temporary file, got: $LEFT"
expect_one_warning "bump, refused rm" "$LEFT"

cp "$ROOT/.claude-plugin/plugin.json" "$MANIFEST"
run_case bump-removed real bump_version_field "$MANIFEST" "$NEW_VERSION"
expect_status "bump, real rm" 0
expect_bumped "bump, real rm"
expect_silent "bump, real rm"
[ -z "$(leftover)" ] || miss "bump, real rm: temporary file remains: $(leftover)"

printf '{}\n' >"$WORK/no-version.json"
run_case no-version refused bump_version_field "$WORK/no-version.json" "$NEW_VERSION"
expect_status "no version field, refused rm" 1
expect_one_warning "no version field, refused rm" "$(leftover)"
grep -Fq "FAIL: could not write version $NEW_VERSION into $WORK/no-version.json" "$ERR" \
  || miss "no version field, refused rm: the real failure message is missing"

if grep -Eq '^drop_temp\(\)' "$LIB"; then
  make_backup "$WORK/backup-refused"
  run_case dir-refused refused drop_temp "$WORK/backup-refused"
  expect_status "directory, refused rm" 0
  expect_one_warning "directory, refused rm" "$WORK/backup-refused"
  [ -d "$WORK/backup-refused" ] || miss "directory, refused rm: the directory is gone"

  make_backup "$WORK/backup-removed"
  run_case dir-removed real drop_temp "$WORK/backup-removed"
  expect_status "directory, real rm" 0
  expect_silent "directory, real rm"
  [ ! -e "$WORK/backup-removed" ] || miss "directory, real rm: the directory remains"
else
  miss "directory: $SCRIPT has no drop_temp"
fi

STRAY="$(sed -e '/^drop_temp() {$/,/^}$/d' -e '/^[[:space:]]*#/d' "$SCRIPT" \
  | grep -E '(^|[^[:alnum:]_.-])rm([[:space:]]|$)' || true)"
[ -z "$STRAY" ] || miss "rm call outside drop_temp: $STRAY"

if [ "$FAILURES" -gt 0 ]; then
  echo "$FAILURES release temp cleanup checks failed for $SCRIPT" >&2
  exit 1
fi
echo "All release temp cleanup checks passed for $SCRIPT"
