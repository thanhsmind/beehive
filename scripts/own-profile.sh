#!/usr/bin/env bash
set -euo pipefail

die() {
  printf 'own-profile: %s\n' "$*" >&2
  exit 2
}

usage='usage: own-profile.sh <cargo> test|build|check|run|clippy [args...] | own-profile.sh --dir [--manifest-path <Cargo.toml>]'

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)"

sha256() {
  if command -v sha256sum > /dev/null 2>&1; then
    sha256sum
  elif command -v shasum > /dev/null 2>&1; then
    shasum -a 256
  else
    die 'neither sha256sum nor shasum is on PATH'
  fi
}

digest="$(printf '%s' "$root" | sha256)"
profile="wt-${digest:0:8}"

target_directory() {
  local cargo="$1" json dir
  shift
  json="$("$cargo" metadata --no-deps --format-version 1 "$@")" || return 1
  dir="$(printf '%s' "$json" | sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p')"
  [ -n "$dir" ] || return 1
  printf '%s' "${dir//\\\\//}"
}

[ $# -gt 0 ] || die "$usage"

if [ "$1" = --dir ]; then
  shift
  if [ $# -eq 0 ] && [ -f "$root/packages/bee-rs/Cargo.toml" ]; then
    set -- --manifest-path "$root/packages/bee-rs/Cargo.toml"
  fi
  target="$(target_directory cargo "$@")" || die 'cargo metadata gave no target_directory'
  printf '%s/%s\n' "$target" "$profile"
  exit 0
fi

cargo="$1"
shift

toolchain=()
case "${1:-}" in
  +*)
    toolchain=("$1")
    shift
    ;;
esac

verb="${1:-}"
case "$verb" in
  test | build | check | run | clippy) shift ;;
  *) die "$usage" ;;
esac

args=()
manifest=()
past_separator=0
manifest_next=0
value_next=0
named_filter=0
runs_tests=1
for arg in "$@"; do
  if [ "$value_next" -eq 1 ]; then
    value_next=0
  else
    case "$past_separator:$arg" in
      0:-p | 0:--package | 0:--exclude | 0:--manifest-path | 0:--test | 0:--bin | 0:--example | 0:--bench) value_next=1 ;;
      0:-F | 0:--features | 0:-j | 0:--jobs | 0:--target | 0:--target-dir | 0:--config | 0:--message-format) value_next=1 ;;
      0:--color | 0:-Z | 0:--lockfile-path | 0:--artifact-dir) value_next=1 ;;
      1:--test-threads | 1:--format | 1:--color | 1:--logfile | 1:--shuffle-seed | 1:-Z) value_next=1 ;;
      0:--no-run | 1:--list) runs_tests=0 ;;
      0:--) ;;
      ?:-*) ;;
      *) named_filter=1 ;;
    esac
  fi
  if [ "$past_separator" -eq 0 ]; then
    if [ "$manifest_next" -eq 1 ]; then
      manifest=(--manifest-path "$arg")
      manifest_next=0
    else
      case "$arg" in
        --) past_separator=1 ;;
        --release | -r) continue ;;
        --manifest-path) manifest_next=1 ;;
        --manifest-path=*) manifest=("$arg") ;;
      esac
    fi
  fi
  args+=("$arg")
done

run_cargo() {
  "$cargo" ${toolchain[@]+"${toolchain[@]}"} "$verb" \
    --config "profile.$profile.inherits=\"release\"" --profile "$profile" \
    ${args[@]+"${args[@]}"}
}

target="$(target_directory "$cargo" ${manifest[@]+"${manifest[@]}"} 2> /dev/null)" || target=

write_owner() {
  printf '%s\n' "$root" > "$target/$profile/checkout-path" || printf 'own-profile: could not write %s\n' "$target/$profile/checkout-path" >&2
}

if [ -n "$target" ] && mkdir -p "$target/$profile"; then
  write_owner
fi

status=0
if [ "$verb" = test ] && [ "$named_filter" -eq 1 ] && [ "$runs_tests" -eq 1 ]; then
  exec 3>&1
  ran="$(run_cargo | awk '
    { print | "cat >&3"; fflush("cat >&3") }
    /^test result:/ { for (i = 2; i <= NF; i++) if ($i ~ /^(passed|failed|measured);/) total += $(i - 1) }
    END { print total + 0 }
  ')" || status=$?
  exec 3>&-
  if [ "$status" -eq 0 ] && [ "$ran" -eq 0 ]; then
    printf 'own-profile: the test filter ran zero tests, so nothing was proved\n' >&2
    status=1
  fi
else
  run_cargo || status=$?
fi

if [ -n "$target" ] && [ -d "$target/$profile" ]; then
  write_owner
fi

exit "$status"
