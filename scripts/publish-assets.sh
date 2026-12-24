#!/usr/bin/env bash
set -euo pipefail

BINARIES="bee-x86_64-unknown-linux-gnu bee-aarch64-unknown-linux-gnu bee-x86_64-pc-windows-msvc.exe"
SUMS="SHA256SUMS"
read -r -a BINARY_NAMES <<< "$BINARIES"

die() {
  printf 'publish-assets: %s\n' "$*" >&2
  exit 1
}

say() { printf 'publish-assets: %s\n' "$*" >&2; }

sha256() {
  if command -v sha256sum > /dev/null 2>&1; then
    sha256sum "$@"
  elif command -v shasum > /dev/null 2>&1; then
    shasum -a 256 "$@"
  else
    die 'neither sha256sum nor shasum is on PATH'
  fi
}

asset_names() {
  gh release view "$1" --json assets --jq '.assets[].name'
}

listed() {
  grep -Fxq -- "$2" <<< "$1"
}

release_state() {
  local tag="$1" errors="$2" draft
  if draft="$(gh release view "$tag" --json isDraft --jq '.isDraft' 2> "$errors")"; then
    case "$draft" in
      true) printf 'draft' ;;
      false) printf 'public' ;;
      *) die "cannot tell whether the $tag release is a draft: $draft" ;;
    esac
  elif grep -q 'release not found' "$errors"; then
    printf 'none'
  else
    die "cannot read the $tag release: $(cat "$errors")"
  fi
}

highest_tag() {
  local refs
  refs="$(git ls-remote --tags --refs origin 'v*')" || die 'cannot list the tags of origin'
  sed -n 's|.*refs/tags/\(v[0-9][0-9]*\.[0-9][0-9]*\.[0-9][0-9]*\)$|\1|p' <<< "$refs" \
    | sort -t. -k1.2,1n -k2,2n -k3,3n \
    | tail -n 1
}

fill_draft() {
  local tag="$1" dir="$2" name names highest latest=false
  local -a files=()
  for name in $BINARIES $SUMS; do
    files+=("$dir/$name")
  done
  gh release upload "$tag" "${files[@]}" --clobber
  names="$(asset_names "$tag")"
  for name in $BINARIES $SUMS; do
    listed "$names" "$name" || die "the $tag draft has no $name — it stays a draft"
  done
  highest="$(highest_tag)"
  if [ "$highest" = "$tag" ]; then latest=true; fi
  gh release edit "$tag" --draft=false --latest="$latest"
  say "$tag is public, latest=$latest"
}

complete_public() {
  local tag="$1" dir="$2" name names published
  local -a missing=()
  names="$(asset_names "$tag")"
  for name in $BINARIES; do
    listed "$names" "$name" || missing+=("$dir/$name")
  done
  if listed "$names" "$SUMS"; then
    if [ ${#missing[@]} -eq 0 ]; then
      say "$tag is public and complete — nothing to upload"
      return 0
    fi
    say "$SUMS of $tag stays as it is — a new copy of a missing file may not match it"
  else
    published="$(mktemp -d)"
    for name in $BINARIES; do
      if listed "$names" "$name"; then
        gh release download "$tag" --pattern "$name" --dir "$published"
      else
        cp "$dir/$name" "$published/$name"
      fi
    done
    (cd "$published" && sha256 "${BINARY_NAMES[@]}" > "$SUMS")
    missing+=("$published/$SUMS")
  fi
  gh release upload "$tag" "${missing[@]}"
  say "$tag had missing files, uploaded ${#missing[@]}"
}

publish() {
  local tag="$1" dir="$2" name state
  for name in $BINARIES; do
    [ -f "$dir/$name" ] || die "the build gave no $dir/$name"
  done
  (cd "$dir" && sha256 "${BINARY_NAMES[@]}" > "$SUMS")
  state="$(release_state "$tag" "$dir/release-view.err")"
  case "$state" in
    none)
      gh release create "$tag" --draft --verify-tag --title "bee ${tag#v}" \
        --notes "$(git tag -l --format='%(contents)' "$tag")"
      fill_draft "$tag" "$dir"
      ;;
    draft) fill_draft "$tag" "$dir" ;;
    public) complete_public "$tag" "$dir" ;;
  esac
}

mac() {
  local tag="$1" file="$2" name dir sums names published
  [ -f "$file" ] || die "the build gave no $file"
  name="$(basename "$file")"
  dir="$(dirname "$file")"
  sums="$name.sha256"
  (cd "$dir" && sha256 "$name" > "$sums")
  names="$(asset_names "$tag")"
  if listed "$names" "$name" && listed "$names" "$sums"; then
    published="$(mktemp -d)"
    gh release download "$tag" --pattern "$name" --pattern "$sums" --dir "$published"
    if [ "$(cd "$published" && sha256 "$name")" = "$(cat "$published/$sums")" ]; then
      say "$name and $sums of $tag agree — nothing to upload"
      return 0
    fi
  fi
  if listed "$names" "$name"; then
    gh release delete-asset "$tag" "$name" --yes
  fi
  gh release upload "$tag" "$dir/$sums" --clobber
  gh release upload "$tag" "$file"
  say "$name is on $tag"
}

usage='usage: publish-assets.sh publish <tag> <dir> | publish-assets.sh mac <tag> <file>'

[ $# -eq 3 ] || die "$usage"
[[ "$2" =~ ^v[0-9][0-9A-Za-z.+-]*$ ]] || die "not a release tag: $2"

case "$1" in
  publish) publish "$2" "$3" ;;
  mac) mac "$2" "$3" ;;
  *) die "$usage" ;;
esac
