#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
SCRIPT="${1:-$ROOT/scripts/release.sh}"
[ -f "$SCRIPT" ] || { echo "FAIL: $SCRIPT not found" >&2; exit 1; }

mkdir -p "$ROOT/.bee/tmp"
WORK="$(mktemp -d "$ROOT/.bee/tmp/release-regen-build.XXXXXX")"
LIB="$WORK/functions.sh"
STEP="$WORK/step.sh"
ARM="$WORK/arm.sh"
STUB="$WORK/stub"
FAILURES=0

miss() {
  echo "FAIL $1" >&2
  FAILURES=$((FAILURES + 1))
}

mkdir "$STUB"
cat >"$STUB/cargo" <<'STUB_CARGO'
#!/usr/bin/env bash
printf '%s\n' "$*" >>"$CASE/cargo.log"
if [ "$CARGO_REPLACES" = yes ]; then
  printf 'new build\n' >.bee/bin/bee.tmp
  mv -f .bee/bin/bee.tmp .bee/bin/bee
fi
case "$CARGO_ABORTS" in
  yes) kill -TERM "$PPID" ;;
  late-*)
    kill -"${CARGO_ABORTS#late-}" "$PPID"
    sleep 0.5
    printf 'late build\n' >.bee/bin/bee.tmp
    mv -f .bee/bin/bee.tmp .bee/bin/bee
    : >"$CASE/child.done"
    ;;
esac
exit "$CARGO_EXIT"
STUB_CARGO
chmod +x "$STUB/cargo"
REAL_CP="$(command -v cp)"
cat >"$STUB/cp" <<'STUB_CP'
#!/usr/bin/env bash
case "$CP_BREAKS:${!#}" in
  backup-fails:*/backup/*) exit 1 ;;
  backup-aborts:*/backup/*)
    printf 'half' >"${!#}"
    kill -TERM "$PPID"
    exit 1
    ;;
  put-back-fails:.bee/bin/*) exit 1 ;;
esac
exec "$REAL_CP" "$@"
STUB_CP
chmod +x "$STUB/cp"

{
  sed -n '/^log() /p' "$SCRIPT"
  sed -n '/^fail() /p' "$SCRIPT"
  sed -n '/^drop_temp() {$/,/^}$/p' "$SCRIPT"
  sed -n '/^put_back_bee() {$/,/^}$/p' "$SCRIPT"
  sed -n '/^regen_tree() {$/,/^}$/p' "$SCRIPT"
  sed -n '/^  restore_tree() {$/,/^  }$/p' "$SCRIPT"
} >"$LIB"
sed -n '/^  log "regen /,/the release stops here"$/p' "$SCRIPT" >"$STEP"
sed -n '/^  trap restore_tree EXIT$/,/^$/p' "$SCRIPT" >"$ARM"

for name in log fail restore_tree; do
  grep -Eq "^ *$name\(\)" "$LIB" || { echo "FAIL: $name not found in $SCRIPT" >&2; exit 1; }
done
[ -s "$STEP" ] || { echo "FAIL: the regen step was not found in $SCRIPT" >&2; exit 1; }
[ -s "$ARM" ] || { echo "FAIL: the restore_tree trap was not found in $SCRIPT" >&2; exit 1; }

make_case() {
  CASE="$WORK/$1"
  ERR="$CASE/err"
  mkdir -p "$CASE/.bee/bin" "$CASE/backup" "$CASE/scripts"
  printf '%s\n' '#!/usr/bin/env bash' 'printf "%s\n" "$*" >>"$CASE/installed.log"' >"$CASE/published"
  chmod +x "$CASE/published"
  cp -p "$CASE/published" "$CASE/.bee/bin/bee"
  printf '%s\n' '#!/usr/bin/env bash' 'printf "%s\n" "$1" >>"$CASE/profile.log"' 'exec "$@"' >"$CASE/scripts/own-profile.sh"
  printf '%s\n' '#!/usr/bin/env bash' >"$CASE/scripts/release-dirt.sh"
  chmod +x "$CASE/scripts/release-dirt.sh"
}

run_step() {
  local replaces="$1" code="$2" aborts="$3" cp_breaks="${4:-no}"
  STATUS=0
  CASE="$CASE" CARGO_REPLACES="$replaces" CARGO_EXIT="$code" CARGO_ABORTS="$aborts" \
    CP_BREAKS="$cp_breaks" REAL_CP="$REAL_CP" \
    GIT_CEILING_DIRECTORIES="$WORK" PATH="$STUB:$PATH" \
    bash -c '
      set -euo pipefail
      . "$1"
      cd "$CASE"
      ROOT="$CASE"
      BEE_BIN=.bee/bin/bee
      BACKUP_DIR="$CASE/backup"
      PLUGIN_JSON=claude.json
      CODEX_JSON=codex.json
      if [ "$CARGO_ABORTS" != no ]; then . "$3"; fi
      . "$2"
      trap - EXIT
    ' case "$LIB" "$STEP" "$ARM" >"$CASE/out" 2>"$ERR" || STATUS=$?
}

expect_old_bee() {
  cmp -s "$CASE/published" "$CASE/.bee/bin/bee" || miss "$1: .bee/bin/bee does not have its old bytes"
  [ -x "$CASE/.bee/bin/bee" ] || miss "$1: .bee/bin/bee is not executable"
  [ "$(ls -A "$CASE/.bee/bin")" = bee ] || miss "$1: extra files in .bee/bin: $(ls -A "$CASE/.bee/bin")"
}

make_case good
run_step no 0 no
[ "$STATUS" -eq 0 ] || miss "good run: expected exit 0, got $STATUS; stderr: $(cat "$ERR")"
WANT="run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- dev regen"
GOT="$(cat "$CASE/cargo.log" 2>/dev/null || true)"
[ "$GOT" = "$WANT" ] || miss "good run: expected cargo $WANT, got: ${GOT:-no cargo call}"
[ ! -e "$CASE/installed.log" ] || miss "good run: the installed bee ran: $(cat "$CASE/installed.log")"
[ "$(cat "$CASE/profile.log" 2>/dev/null || true)" = cargo ] || miss "good run: cargo did not go through scripts/own-profile.sh"

make_case replaced
run_step yes 0 no
[ "$STATUS" -eq 0 ] || miss "replaced: expected exit 0, got $STATUS; stderr: $(cat "$ERR")"
[ -s "$CASE/cargo.log" ] || miss "replaced: cargo did not run"
expect_old_bee replaced

make_case red
run_step yes 1 no
[ "$STATUS" -ne 0 ] || miss "red regen: expected a non-zero exit"
[ -s "$CASE/cargo.log" ] || miss "red regen: cargo did not run"
grep -Fq "the release stops here" "$ERR" || miss "red regen: the fail text is missing"
expect_old_bee "red regen"

make_case abort
{ run_step yes 0 yes; } 2>/dev/null
[ "$STATUS" -ne 0 ] || miss "abort: expected a non-zero exit"
[ -s "$CASE/cargo.log" ] || miss "abort: cargo did not run"
grep -Fq "restored the tree" "$ERR" || miss "abort: restore_tree did not run"
expect_old_bee abort

for signal in TERM HUP; do
  make_case "late-$signal"
  { run_step no 0 "late-$signal"; } 2>/dev/null
  for _ in $(seq 1 100); do
    [ -e "$CASE/child.done" ] && break
    sleep 0.05
  done
  [ -e "$CASE/child.done" ] || miss "$signal to the script alone: the child did not end"
  [ "$STATUS" -ne 0 ] || miss "$signal to the script alone: expected a non-zero exit"
  grep -Fq "restored the tree" "$ERR" || miss "$signal to the script alone: restore_tree did not run"
  expect_old_bee "$signal to the script alone"
done

make_case backup-fails
run_step yes 0 no backup-fails
[ "$STATUS" -ne 0 ] || miss "backup fails: expected a non-zero exit"
[ ! -e "$CASE/cargo.log" ] || miss "backup fails: cargo ran without a backup"
expect_old_bee "backup fails"

make_case backup-aborts
{ run_step yes 0 yes backup-aborts; } 2>/dev/null
[ "$STATUS" -ne 0 ] || miss "abort in the backup: expected a non-zero exit"
grep -Fq "restored the tree" "$ERR" || miss "abort in the backup: restore_tree did not run"
expect_old_bee "abort in the backup"

make_case put-back-fails
run_step yes 0 no put-back-fails
[ "$STATUS" -ne 0 ] || miss "put-back fails: expected a non-zero exit"
grep -Fq "could not put back" "$ERR" || miss "put-back fails: the warning is missing"
cmp -s "$CASE/published" "$CASE/backup/bee" || miss "put-back fails: the old bytes are not in the backup"

make_case link
mv "$CASE/.bee/bin/bee" "$CASE/live-bee"
ln -s "$CASE/live-bee" "$CASE/.bee/bin/bee"
BEFORE="$(stat -c %i "$CASE/.bee/bin/bee")"
run_step no 0 no
[ "$STATUS" -eq 0 ] || miss "link: expected exit 0, got $STATUS; stderr: $(cat "$ERR")"
[ -s "$CASE/cargo.log" ] || miss "link: cargo did not run"
[ -L "$CASE/.bee/bin/bee" ] || miss "link: .bee/bin/bee is not a link"
[ "$(readlink "$CASE/.bee/bin/bee")" = "$CASE/live-bee" ] || miss "link: the link target changed"
[ "$(stat -c %i "$CASE/.bee/bin/bee")" = "$BEFORE" ] || miss "link: the link was written again"

if [ "$FAILURES" -gt 0 ]; then
  echo "$FAILURES release regen build checks failed for $SCRIPT" >&2
  exit 1
fi
echo "All release regen build checks passed for $SCRIPT"
