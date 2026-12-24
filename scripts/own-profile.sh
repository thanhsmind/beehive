#!/usr/bin/env bash
set -euo pipefail

die() {
  printf 'own-profile: %s\n' "$*" >&2
  exit 2
}

usage='usage: own-profile.sh <cargo> test|build|run|clippy [args...] | own-profile.sh --dir [--manifest-path <Cargo.toml>]'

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
  test | build | run | clippy) shift ;;
  *) die "$usage" ;;
esac

args=()
manifest=()
past_separator=0
manifest_next=0
for arg in "$@"; do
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

status=0
"$cargo" ${toolchain[@]+"${toolchain[@]}"} "$verb" \
  --config "profile.$profile.inherits=\"release\"" --profile "$profile" \
  ${args[@]+"${args[@]}"} || status=$?

if target="$(target_directory "$cargo" ${manifest[@]+"${manifest[@]}"} 2> /dev/null)" && [ -d "$target/$profile" ]; then
  printf '%s\n' "$root" > "$target/$profile/checkout-path" || printf 'own-profile: could not write %s\n' "$target/$profile/checkout-path" >&2
fi

exit "$status"
