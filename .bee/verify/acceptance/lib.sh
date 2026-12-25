#!/usr/bin/env bash

BASELINE_COMMIT=54f807260

die() {
  printf 'run-journeys: %s\n' "$*" >&2
  exit 2
}

say() {
  printf 'run-journeys: %s\n' "$*"
}

clean_environment() {
  local name
  for name in $(compgen -e); do
    case "$name" in
      PASEO_* | BEE_ACCEPTANCE_* | BEE_HERDING_WORKER | GIT_DIR | GIT_WORK_TREE | GIT_INDEX_FILE | GIT_COMMON_DIR | GIT_PREFIX)
        unset "$name"
        ;;
    esac
  done
}

isolate_global_config() {
  mkdir -p "$1/global-config" || return 1
  export BEEHIVE_CONFIG_DIR="$1/global-config"
}

build_bee() {
  local source="$1" log="$2" manifest="$1/packages/bee-rs/Cargo.toml" folder
  PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash "$source/scripts/own-profile.sh" \
    cargo build --release --manifest-path "$manifest" > "$log" 2>&1 || return 1
  folder="$(PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash "$source/scripts/own-profile.sh" --dir --manifest-path "$manifest")" || return 1
  [ -x "$folder/bee" ] || return 1
  printf '%s/bee\n' "$folder"
}

build_baseline_bee() {
  local repo="$1" run="$2" source="$2/baseline-source"
  git -C "$repo" cat-file -e "$BASELINE_COMMIT^{commit}" 2> /dev/null || return 1
  mkdir -p "$source" || return 1
  git -C "$repo" archive "$BASELINE_COMMIT" | tar -x -C "$source" || return 1
  build_bee "$source" "$run/baseline-build.log"
}

missing_verbs() {
  local bee="$1" verb
  local -a words
  for verb in "verdict plan lock" "verdict submit" "verdict run" "verdict decide" "verdict check" "verdict show" "verdict report" "verdict revoke" "worktree merge"; do
    read -r -a words <<< "$verb"
    "$bee" "${words[@]}" --help > /dev/null 2>&1 || printf 'bee %s\n' "$verb"
  done
}

fake_gh() {
  local folder="$1"
  mkdir -p "$folder/bin" "$folder/runs" || return 1
  cat > "$folder/bin/gh" <<'GH'
#!/usr/bin/env bash
state="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
printf '%s\n' "$*" >> "$state/calls.log"
[ "${1:-}" = run ] && [ "${2:-}" = list ] || { echo "fake gh: only 'run list' exists here" >&2; exit 1; }
sha=""
while [ $# -gt 0 ]; do
  case "$1" in
    --commit | -c) sha="${2:-}"; shift ;;
    --commit=*) sha="${1#--commit=}" ;;
  esac
  shift
done
if [ -n "$sha" ] && [ -f "$state/runs/$sha.json" ]; then cat "$state/runs/$sha.json"; else echo '[]'; fi
GH
  chmod +x "$folder/bin/gh"
}

seed_repo() {
  mkdir -p "$1" || return 1
  git -C "$1" init -q -b main . || return 1
  git -C "$1" config user.email verifier@example.invalid
  git -C "$1" config user.name "acceptance journeys"
  git -C "$1" config commit.gpgsign false
}

commit_all() {
  git -C "$1" add -A && git -C "$1" commit -q --allow-empty -m "$2" && git -C "$1" rev-parse HEAD
}

onboard() {
  local bee="$1" repo="$2" project="$3" log="$4"
  (cd "$repo" && "$bee" onboard --repo-root "$project" --apply --json) > "$log" 2> "$log.err" || return 1
  [ -f "$project/.bee/onboarding.json" ] || return 1
  mkdir -p "$project/.bee/bin" || return 1
  ln -sfn "$bee" "$project/.bee/bin/bee"
  (cd "$project" && "$bee" config set --key commands.test --value "python3 app/selftest.py" --json) > "$log.config" 2>&1
}

make_project() {
  local bee="$1" repo="$2" sample="$3" project="$4" run="$5" label sha
  seed_repo "$project" || return 1
  cp -R "$sample/base/." "$sample/builds/A/." "$project/" || return 1
  commit_all "$project" "Seed the sample task runner" > /dev/null || return 1
  onboard "$bee" "$repo" "$project" "$run/onboard.json" || return 1
  (cd "$project" && "$bee" config set --key acceptance.mode --value observe --json) > "$run/onboard-mode.json" 2>&1 || return 1
  : > "$run/builds.tsv"
  for label in A B C; do
    cp -R "$sample/builds/$label/." "$project/" || return 1
    sha="$(commit_all "$project" "Build $label")" || return 1
    printf '%s\t%s\n' "$label" "$sha" >> "$run/builds.tsv"
  done
  git -C "$project" checkout -q -b build-j "$(awk '$1 == "B" { print $2 }' "$run/builds.tsv")" || return 1
  cp -R "$sample/builds/J/." "$project/" || return 1
  sha="$(commit_all "$project" "Build J")" || return 1
  printf '%s\t%s\n' J "$sha" >> "$run/builds.tsv"
  git -C "$project" checkout -q main
}
