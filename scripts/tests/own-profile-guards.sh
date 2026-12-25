#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd -P)"
export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"

tmp="$(cd "$(mktemp -d)" && pwd -P)"
trap 'rm -rf "$tmp" || printf "left %s behind\n" "$tmp" >&2' EXIT

failures=0
expect() {
  local name="$1" want="$2" text="$3" status=0
  shift 3
  "$@" > "$tmp/out" 2>&1 || status=$?
  if [ "$status" -ne "$want" ] || { [ -n "$text" ] && ! grep -qF -- "$text" "$tmp/out"; }; then
    printf 'FAIL %s: exit %s, wanted %s with "%s"\n' "$name" "$status" "$want" "$text"
    sed 's/^/  | /' "$tmp/out"
    failures=$((failures + 1))
  else
    printf 'ok %s: exit %s\n' "$name" "$status"
  fi
}

repo="$tmp/repo"
crate="$repo/packages/bee-rs/crates/bee"
mkdir -p "$crate/src" "$repo/skills" "$repo/scripts"
cp "$root/packages/bee-rs/crates/bee/build.rs" "$crate/build.rs"
cp "$root/scripts/own-profile.sh" "$repo/scripts/own-profile.sh"
printf '[package]\nname = "tiny"\nversion = "0.0.0"\nedition = "2021"\n[workspace]\n' > "$crate/Cargo.toml"
printf '#[test]\nfn one() {}\n' > "$crate/src/lib.rs"
manifest=(--manifest-path "$crate/Cargo.toml" --offline)
own=(bash "$repo/scripts/own-profile.sh" cargo)
refusal='bash scripts/own-profile.sh cargo <verb>'

expect 'plain build, shared folder' 101 "$refusal" env CARGO_TARGET_DIR="$tmp/shared" cargo build "${manifest[@]}"
expect 'plain build, folder inside the repository' 0 '' env CARGO_TARGET_DIR="$repo/target" cargo build "${manifest[@]}"
expect 'plain build, variable unset' 0 '' env -u CARGO_TARGET_DIR cargo build "${manifest[@]}"
expect 'own profile build, shared folder' 0 '' env CARGO_TARGET_DIR="$tmp/shared" "${own[@]}" build "${manifest[@]}"
expect 'own profile check, shared folder' 0 '' env CARGO_TARGET_DIR="$tmp/shared" "${own[@]}" check "${manifest[@]}"
expect 'real cargo, filter with no test' 1 'ran zero tests' env CARGO_TARGET_DIR="$tmp/shared" "${own[@]}" test "${manifest[@]}" nomatch
expect 'real cargo, filter with one test' 0 '1 passed' env CARGO_TARGET_DIR="$tmp/shared" "${own[@]}" test "${manifest[@]}" one

stub="$tmp/cargo-stub"
cat > "$stub" <<'STUB'
#!/usr/bin/env bash
[ "$1" != metadata ] || exit 1
printf 'test result: ok. %s passed; 0 failed; 0 ignored; 0 measured; 9 filtered out\n' "${STUB_PASSED:-0}"
exit "${STUB_STATUS:-0}"
STUB
chmod +x "$stub"
stubbed=(bash "$repo/scripts/own-profile.sh" "$stub" test)

expect 'filter after the separator, zero tests' 1 'ran zero tests' "${stubbed[@]}" -- nomatch
expect 'free word before the separator, zero tests' 1 'ran zero tests' "${stubbed[@]}" -p bee nomatch
expect 'filter with tests run' 0 '' env STUB_PASSED=3 "${stubbed[@]}" -- nomatch
expect 'filter, cargo fails' 101 '' env STUB_STATUS=101 "${stubbed[@]}" -- nomatch
expect 'no filter, zero tests' 0 '' "${stubbed[@]}" -p bee --test surface --release
expect 'no filter, value of a test flag' 0 '' "${stubbed[@]}" -- --test-threads 1 --nocapture
expect 'no filter, cargo fails' 101 '' env STUB_STATUS=101 "${stubbed[@]}"

cat > "$stub" <<'STUB'
#!/usr/bin/env bash
[ "$1" != metadata ] || exit 1
echo first-line
for _ in $(seq 50); do
  [ ! -e "$SEEN" ] || break
  sleep 0.1
done
[ -e "$SEEN" ] && echo 'test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured;'
STUB
streamed() {
  SEEN="$tmp/seen" "${stubbed[@]}" -- one | while IFS= read -r line; do
    [ "$line" != first-line ] || : > "$tmp/seen"
  done
}
expect 'output streams while cargo runs' 0 '' streamed

[ "$failures" -eq 0 ] || exit 1
echo 'own-profile guards: all cases hold'
