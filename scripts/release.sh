#!/usr/bin/env bash
# release.sh — the WHOLE release, in one command.
#
# Why this exists: releases 2.6.6 and 2.6.7 were committed locally and never
# tagged or pushed, so installers kept serving 2.6.5. The release commit is
# not the release — the pushed tag is what triggers release-binaries.yml,
# and the GitHub release with binaries is what installers actually consume.
#
# This script used to own only the TAIL of that (tag → push → wait → verify)
# and REFUSED unless somebody had already bumped both plugin manifests, run
# the regen chain and made the release commit by hand. That prologue lived as
# a checklist in CLAUDE.md, and a checklist walked by hand is a step that gets
# skipped. Hand it a version and it now owns the whole thing, in this order:
#
#   1. preconditions — main, gh, semver, strictly newer, tag free, tree clean
#      (every one of them refuses BEFORE a single byte is written)
#   2. bump BOTH .claude-plugin/plugin.json and .codex-plugin/plugin.json —
#      onboarding reads them as ONE tuple, so both move or neither does
#   3. `bee dev regen` — render-skill-trees, onboard --apply,
#      release-manifest --write; called, never reimplemented here
#   4. TEST GATE: `bee test --affected` since the last v* tag, then the live
#      smoke, runs BEFORE anything is tagged.
#      Tagging first is how a red build becomes a tag that never moves.
#   5. the release commit, path-scoped to the files this script itself wrote
#   6. push main, tag vX.Y.Z at HEAD (idempotent if already there), push the tag
#      — no CI read stands before the tag
#   7. wait for the publish job of release-binaries on that tag; the macOS jobs
#      run after it and are not waited for
#   8. verify the GitHub release is public with the Linux and Windows files +
#      SHA256SUMS, then report each macOS file and the CI state as they are
#
# Anything that aborts between step 2 and step 5 puts the tree back the way it
# found it, so a failed release leaves nothing half-bumped behind.
#
# Usage: scripts/release.sh                            (no bump — version from plugin.json)
#        scripts/release.sh 2.23.0                     (bump → regen → test → commit → tail)
#        scripts/release.sh 2.23.0 --no-test --confirm (skips step 4, checklist confirmed; own the risk)
#        scripts/release.sh 2.23.0 -m "Release 2.23.0: one-command release"
#        scripts/release.sh 2.23.0 --wait-ci          (tag only after CI and Windows are green)
#
# Re-running with a version that is ALREADY committed is safe and idempotent:
# it says so and drops straight into the tail, so a run that died waiting on
# the publish job just picks the release back up.
#
# The last line of a finished release is the `OK` line. Nothing else exits 0.

set -euo pipefail

# A mise shim writes its activation banner ("mise <config> tools: gh@X.Y.Z") to
# STDOUT before the real tool's own output, so it lands INSIDE the `gh` captures
# below — the run-id read took it for an id and 404'd, and the asset read took
# it for an asset name. Silencing it once here beats wrapping every call site.
export MISE_QUIET=1

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

log()  { printf '%s\n' "release  $*" >&2; }
fail() { printf '%s\n' "release  FAIL: $*" >&2; exit 1; }
drop_temp() {
  if [ -d "$1" ]; then
    if rm -f -- "$1/claude-plugin.json" "$1/codex-plugin.json" 2>/dev/null \
      && rmdir -- "$1" 2>/dev/null; then
      return 0
    fi
  elif rm -f -- "$1" 2>/dev/null; then
    return 0
  fi
  log "warn: could not remove temporary path $1"
  return 0
}
put_back_bee() {
  local old="$BACKUP_DIR/bee" new="$BEE_BIN.put-back.$$"
  [ -f "$old" ] || return 0
  if ! cmp -s "$old" "$BEE_BIN"; then
    if ! { cp -p "$old" "$new" && mv -f "$new" "$BEE_BIN"; }; then
      log "warn: could not put back $BEE_BIN, its old bytes are in $old"
      return 1
    fi
  fi
  drop_temp "$old"
}
regen_tree() {
  local status=0
  cp -p "$BEE_BIN" "$BACKUP_DIR/bee.part" && mv "$BACKUP_DIR/bee.part" "$BACKUP_DIR/bee" || return 1
  bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- dev regen >&2 || status=$?
  put_back_bee || return 1
  return "$status"
}
build_release_bee() {
  local dir
  bash scripts/own-profile.sh cargo build --release --manifest-path packages/bee-rs/Cargo.toml --bin bee >&2 \
    || fail "cannot build bee from this tree — the release checks run with it; nothing was changed"
  dir="$(bash scripts/own-profile.sh --dir)" \
    || fail "cannot read the build folder of this checkout; nothing was changed"
  RELEASE_BEE="$dir/bee"
}
check_deep_debt() {
  DEEP_CHECKED=1
  local out status=0
  LAST_TAG="$(git describe --tags --abbrev=0 --match 'v*' HEAD 2>/dev/null || true)"
  build_release_bee
  out="$("$RELEASE_BEE" deep-verify check --base "$LAST_TAG" 2>&1 </dev/null)" || status=$?
  printf '%s\n' "$out" >&2
  [ "$status" -eq 0 ] \
    || fail "bee deep-verify check exited $status — the release stops here; nothing was changed"
  if [[ "$out" == *"deep-verify check: warning:"* ]]; then
    DEEP_WARNING="$out"
  fi
}

PLUGIN_JSON=".claude-plugin/plugin.json"
CODEX_JSON=".codex-plugin/plugin.json"
BEE_CONFIG=".bee/config.json"
BEE_BIN=".bee/bin/bee"

# ---------- 0. arguments ----------
# No `--help`: a release is done only when the `OK` line prints, so this
# script has exactly one successful exit and never returns 0 early. The usage
# block above is the documentation.
ARG_VERSION=""
RUN_TESTS=1
CONFIRM=0
WAIT_CI=0
COMMIT_SUBJECT=""
LAST_TAG=""
DEEP_WARNING=""
DEEP_CHECKED=0
while [ $# -gt 0 ]; do
  case "$1" in
    --no-test)
      RUN_TESTS=0; shift ;;
    --confirm)
      CONFIRM=1; shift ;;
    --wait-ci)
      WAIT_CI=1; shift ;;
    -m|--message)
      [ $# -ge 2 ] || fail "$1 needs a commit subject — e.g. -m \"Release 2.23.0\""
      COMMIT_SUBJECT="$2"; shift 2 ;;
    -*)
      fail "unknown option $1 — usage: scripts/release.sh [VERSION] [--no-test] [--confirm] [--wait-ci] [-m SUBJECT]" ;;
    *)
      [ -z "$ARG_VERSION" ] \
        || fail "two versions given ($ARG_VERSION and $1) — one release at a time"
      ARG_VERSION="$1"; shift ;;
  esac
done

if [ "$RUN_TESTS" -eq 0 ] && [ "$CONFIRM" -eq 0 ]; then
  log "release checklist (--no-test):"
  log "  1. The declared test suite was run and passed on the base commit."
  log "  2. No unverified code changes exist in the release commit or working tree."
  log "  3. The published release tag and GitHub binaries cannot be retracted once pushed."
  log "  4. The operator accepts full responsibility for releasing unverified code."
  if [ -t 2 ]; then
    fail "--no-test requires --confirm on interactive runs; confirm each item and re-run with --confirm"
  fi
  log "warn: non-interactive run (no TTY) — proceeding unconfirmed"
fi

command -v gh >/dev/null 2>&1 || fail "gh CLI not found — install it, then \`gh auth login\`"
gh auth status >/dev/null 2>&1 || fail "gh not authenticated — run \`gh auth login\`"

# ---------- 1. version: plugin.json is the single source ----------
read_version() { sed -n 's/.*"version"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' "$1" | head -1; }

VERSION="$(read_version "$PLUGIN_JSON")"
[ -n "$VERSION" ] || fail "cannot read version from $PLUGIN_JSON"

# ---------- 2. preconditions ----------
AUTH_VERSION="${ARG_VERSION:-$VERSION}"
[ -n "${BEE_DISPATCH_ID:-}" ] \
  || fail "release authorization required — BEE_DISPATCH_ID is unset (dispatch with deployment stage under deploy role required); nothing was changed"
[ -x "$BEE_BIN" ] \
  || fail "$BEE_BIN not found or not executable — cannot verify release authorization; nothing was changed"

RELEASE_BLOCKS="scripts/release-blocks.txt"
[ -f "$RELEASE_BLOCKS" ] && [ -r "$RELEASE_BLOCKS" ] \
  || fail "$RELEASE_BLOCKS not found or not readable — cannot tell whether a release block is open; nothing was changed"
OPEN_BLOCKS="$(grep . "$RELEASE_BLOCKS" || true)"
[ -z "$OPEN_BLOCKS" ] \
  || fail "open release blocks in $RELEASE_BLOCKS:
$OPEN_BLOCKS
nothing was changed"

AUTHORIZED=0
authorize_release() {
  if [ "$AUTHORIZED" -eq 1 ]; then
    return 0
  fi
  "$BEE_BIN" dispatch authorize --id "$BEE_DISPATCH_ID" --release-version "$AUTH_VERSION" \
    || fail "release authorization denied for version $AUTH_VERSION; nothing was changed"
  AUTHORIZED=1
}

BRANCH="$(git rev-parse --abbrev-ref HEAD)"
[ "$BRANCH" = "main" ] || fail "on branch $BRANCH — releases cut from main only"

HEAD_VERSION="$(git show "HEAD:$PLUGIN_JSON" 2>/dev/null | read_version /dev/stdin || true)"

# ---------- 3. bump + regen + test + commit (only with a VERSION argument) ----------
if [ -n "$ARG_VERSION" ] && [ "$ARG_VERSION" = "$HEAD_VERSION" ]; then
  # Idempotent re-run: the release commit already exists. Never re-bump, never
  # re-commit — just resume the tail (this is the path a failed publish wait takes).
  log "version  $ARG_VERSION is already committed at HEAD — skipping bump, resuming the release tail"
  authorize_release
elif [ -n "$ARG_VERSION" ]; then
  # Every check below refuses with zero mutations. Nothing is written until
  # all of them have passed.

  # Leading zeros are rejected on purpose: bash reads 08 as octal, and semver
  # forbids them anyway.
  [[ "$ARG_VERSION" =~ ^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$ ]] \
    || fail "\"$ARG_VERSION\" is not a valid version — expected MAJOR.MINOR.PATCH (e.g. 2.23.0); nothing was changed"

  if [ "$ARG_VERSION" = "$VERSION" ]; then
    fail "$PLUGIN_JSON already says $ARG_VERSION but HEAD says ${HEAD_VERSION:-<none>} — commit or discard that pending bump first, then re-run; nothing was changed"
  fi

  # Strictly greater, field by field as numbers. `sort -V` is not used: it
  # cannot tell "greater" from "equal", and equal is exactly what must refuse.
  version_gt() {
    local IFS=. i
    # shellcheck disable=SC2206
    local -a new=($1) cur=($2)
    for i in 0 1 2; do
      [ "${new[i]}" -gt "${cur[i]}" ] && return 0
      [ "${new[i]}" -lt "${cur[i]}" ] && return 1
    done
    return 1
  }
  version_gt "$ARG_VERSION" "$VERSION" \
    || fail "$ARG_VERSION is not newer than $VERSION — a release only moves forward, and a published number never comes back; nothing was changed"

  # A tag that exists ANYWHERE is published. Today's HEAD comparison happens
  # far downstream, after files would already have been written; this refuses
  # first, so a taken version costs nothing.
  NEW_TAG="v$ARG_VERSION"
  ! git rev-parse -q --verify "refs/tags/$NEW_TAG" >/dev/null \
    || fail "$NEW_TAG already exists locally — a published tag never moves; pick a higher version. Nothing was changed"
  REMOTE_TAG="$(git ls-remote --tags origin "refs/tags/$NEW_TAG" 2>/dev/null)" \
    || fail "cannot reach origin to check whether $NEW_TAG is already published — \"cannot tell\" is not \"free\"; nothing was changed"
  [ -z "$REMOTE_TAG" ] \
    || fail "$NEW_TAG already exists on origin — a published tag never moves; pick a higher version. Nothing was changed"

  # The commit this script makes must carry the bump and the regen output and
  # NOTHING else, so any dirt at all refuses — named path by path.
  DIRT=()
  while IFS= read -r -d '' entry || [ -n "$entry" ]; do
    DIRT+=("$entry")
  done < <("$ROOT/scripts/release-dirt.sh")
  if [ ${#DIRT[@]} -gt 0 ]; then
    printf '%s\n' "${DIRT[@]}" >&2
    if [[ "${DIRT[*]}" == *".bee/deep-verify.jsonl"* ]]; then
      log "hint: .bee/deep-verify.jsonl holds the deep run records — commit it, then re-run"
    fi
    fail "working tree is not clean (paths above) — the release commit must carry only the bump and the regen output; commit or stash first. Nothing was changed"
  fi

  [ -f "$BEE_CONFIG" ] || fail "$BEE_CONFIG not found — cannot read the declared test command; nothing was changed"
  [ -x "$BEE_BIN" ] || fail "$BEE_BIN not found or not executable — cannot run the regen chain; nothing was changed"

  check_deep_debt

  authorize_release

  # ----- from here on the tree gets written; put it back on any abort -----
  BACKUP_DIR="$(mktemp -d)"
  cp "$PLUGIN_JSON" "$BACKUP_DIR/claude-plugin.json"
  cp "$CODEX_JSON" "$BACKUP_DIR/codex-plugin.json"

  restore_tree() {
    put_back_bee || true
    cp "$BACKUP_DIR/claude-plugin.json" "$PLUGIN_JSON" 2>/dev/null || true
    cp "$BACKUP_DIR/codex-plugin.json" "$CODEX_JSON" 2>/dev/null || true
    # The tree was verified clean above, so every tracked change since then is
    # this script's own — undoing them restores exactly what we found.
    local -a to_restore=()
    while IFS= read -r -d '' entry; do
      case "${entry:0:2}" in
        R*|C*)
          local src
          IFS= read -r -d '' src
          to_restore+=("$src")
          ;;
      esac
      if [ "${entry:0:2}" != "??" ]; then
        to_restore+=("${entry:3}")
      fi
    done < <("$ROOT/scripts/release-dirt.sh")
    if [ ${#to_restore[@]} -gt 0 ]; then
      git checkout -- "${to_restore[@]}" 2>/dev/null || true
    fi
    drop_temp "$BACKUP_DIR"
    # Untracked leftovers (a brand-new file the regen chain rendered) are
    # NAMED, never deleted: a sibling worker's untracked file can appear in
    # the same window, and no restore is worth eating someone else's work.
    local left
    left="$(git status --porcelain 2>/dev/null || true)"
    if [ -n "$left" ]; then
      log "warn: these paths were left behind — review them:"
      printf '%s\n' "$left" >&2
    fi
    log "restored the tree to its pre-release state"
  }
  trap restore_tree EXIT
  trap 'exit 143' TERM HUP

  # Targeted edit of the version field only: everything else in the manifest —
  # description, keywords, the codex interface block — is copied byte for byte.
  bump_version_field() {
    local file="$1" new="$2" tmp
    tmp="$(mktemp)"
    awk -v new="$new" '
      !bumped && /"version"[[:space:]]*:[[:space:]]*"[^"]*"/ {
        sub(/"version"[[:space:]]*:[[:space:]]*"[^"]*"/, "\"version\": \"" new "\"")
        bumped = 1
      }
      { print }
    ' "$file" >"$tmp"
    if ! grep -q "\"version\"[[:space:]]*:[[:space:]]*\"$new\"" "$tmp"; then
      drop_temp "$tmp"
      fail "could not write version $new into $file"
    fi
    cat "$tmp" >"$file"
    drop_temp "$tmp"
  }

  # Both manifests or neither: onboarding reads them as one authoritative
  # tuple and a mismatch blocks it.
  bump_version_field "$PLUGIN_JSON" "$ARG_VERSION"
  bump_version_field "$CODEX_JSON" "$ARG_VERSION"
  log "bump     $VERSION -> $ARG_VERSION in $PLUGIN_JSON + $CODEX_JSON"

  # The regen chain is bee's own verb (render-skill-trees, then onboard
  # --repo-root . --apply, then release-manifest --write, stopping on the
  # first red). Call it — a reimplementation here would drift from it.
  log "regen    cargo run --release --bin bee -- dev regen"
  regen_tree \
    || fail "\`bee dev regen\` of this tree went RED — the release stops here"

  # Snapshot what to commit NOW, before the long test run: everything dirty at
  # this moment is this script's own work, because the tree was clean above.
  CHANGED=()
  while IFS= read -r -d '' entry; do
    case "${entry:0:2}" in
      R*|C*) IFS= read -r -d '' src && CHANGED+=("$src") ;;
    esac
    CHANGED+=("${entry:3}")
  done < <("$ROOT/scripts/release-dirt.sh")
  [ ${#CHANGED[@]} -gt 0 ] \
    || fail "the bump and the regen chain changed no files — nothing to release"

  # ----- the test gate: a red suite tags nothing -----
  if [ "$RUN_TESTS" -eq 1 ]; then
    SELECTION="$("$RELEASE_BEE" test --affected --committed --base "$LAST_TAG" --dry-run --json </dev/null)" \
      || fail "cannot select the affected tests — nothing tagged, nothing pushed"
    if printf '%s' "$SELECTION" | grep -Eq '"undeclared": *true'; then
      fail "no \`commands.test\` in $BEE_CONFIG — record it there, or re-run with --no-test --confirm"
    fi
    log "test     bee test --affected --committed --base ${LAST_TAG:-<no v* tag>}"
    "$RELEASE_BEE" test --affected --committed --base "$LAST_TAG" >&2 </dev/null \
      || fail "the affected tests went RED — nothing tagged, nothing pushed; a published tag is the one thing a release can never take back"
    log "smoke    bash .bee/verify/verify-app/control-bee smoke"
    VERIFY_HOME="${VERIFY_HOME:-$ROOT/.bee/tmp/verify-home}" bash .bee/verify/verify-app/control-bee smoke >&2 \
      || fail "the live smoke went RED — nothing tagged, nothing pushed; the evidence folder is named above"
  else
    log "test     skipped per release checklist (--no-test)"
    log "smoke    skipped with the tests (--no-test)"
  fi

  # ----- the release commit, path-scoped -----
  # Never `git commit -a`, and never `git add -A`: a sibling worker's in-flight
  # edit must never be swept into a release commit. Only the snapshot above.
  SUBJECT="${COMMIT_SUBJECT:-Release $ARG_VERSION}"
  git add -- "${CHANGED[@]}"
  git commit -m "$SUBJECT" -- "${CHANGED[@]}" >&2
  trap - EXIT TERM HUP
  drop_temp "$BACKUP_DIR"
  log "commit   $SUBJECT (${#CHANGED[@]} paths)"

  VERSION="$ARG_VERSION"
fi

TAG="v$VERSION"

# The version bump must be IN a commit, not sitting in the working tree:
# the tag points at HEAD, and HEAD is what CI builds.
git show "HEAD:$PLUGIN_JSON" | grep -q "\"version\"[[:space:]]*:[[:space:]]*\"$VERSION\"" \
  || fail "$PLUGIN_JSON at HEAD does not carry $VERSION — pass the version to this script (\`scripts/release.sh $VERSION\`) and it bumps, regens, tests and commits it for you"

if [ -n "$(git status --porcelain)" ]; then
  log "warn: working tree has uncommitted changes — they are NOT part of $TAG (tag points at HEAD)"
fi

if [ "$DEEP_CHECKED" -eq 0 ] && ! git rev-parse -q --verify "refs/tags/$TAG" >/dev/null; then
  check_deep_debt
fi

authorize_release

CI_WAIT_SECS="${BEE_RELEASE_CI_WAIT_SECS:-5400}"
CI_POLL_SECS="${BEE_RELEASE_CI_POLL_SECS:-30}"
CI_ERROR_LIMIT=10
wait_for_ci() {
  local sha="$1" deadline out status line row broken errors=0 stop
  stop="main is pushed, the tag $TAG is not made and nothing is tagged — repair on main, then run scripts/release.sh $VERSION --wait-ci again"
  deadline=$(( $(date +%s) + CI_WAIT_SECS ))
  log "ci       waiting for the required workflows on ${sha:0:8} before $TAG (limit ${CI_WAIT_SECS}s)"
  while :; do
    status=0
    out="$("$BEE_BIN" ci check --sha "$sha" 2>&1 </dev/null)" || status=$?
    broken=""
    while IFS= read -r line; do
      [[ "$line" == "  "* ]] || continue
      row="${line#  }"
      row="${row% run *}"
      case "${row##* }" in
        red | cancelled) broken="${broken:+$broken, }$row" ;;
      esac
    done <<<"$out"
    case "$status" in
      0)
        log "ci       green on ${sha:0:8}"
        return 0
        ;;
      1 | 3)
        [ -z "$broken" ] || fail "CI is not green: $broken — $stop"
        if [[ "$out" == "ci check "* ]]; then errors=0; else errors=$((errors + 1)); fi
        ;;
      *) errors=$((errors + 1)) ;;
    esac
    [ "$errors" -lt "$CI_ERROR_LIMIT" ] \
      || fail "bee ci check failed $errors times in a row, last exit $status: $out — $stop"
    [ "$(date +%s)" -lt "$deadline" ] \
      || fail "CI did not turn green within ${CI_WAIT_SECS}s: $(printf '%s' "$out" | tr '\n' ' ') — $stop"
    sleep "$CI_POLL_SECS"
  done
}

# ---------- 4. push main ----------
HEAD_SHA="$(git rev-parse HEAD)"
git push origin main
log "push     main ${HEAD_SHA:0:8}"

if [ "$WAIT_CI" -eq 1 ] && ! git rev-parse -q --verify "refs/tags/$TAG" >/dev/null; then
  wait_for_ci "$HEAD_SHA"
fi

# ---------- 5. tag (idempotent), then push the tag ----------
if git rev-parse -q --verify "refs/tags/$TAG" >/dev/null; then
  TAG_SHA="$(git rev-parse "$TAG^{commit}")"
  [ "$TAG_SHA" = "$HEAD_SHA" ] || fail "$TAG already exists at $TAG_SHA, HEAD is $HEAD_SHA — a published tag never moves; bump the version instead"
  log "tag      $TAG already at HEAD"
else
  git tag "$TAG" "$HEAD_SHA"
  log "tag      $TAG -> ${HEAD_SHA:0:8}"
fi
git push origin "$TAG"
log "push     $TAG"

PUBLISH_WAIT_SECS=3600
PUBLISH_POLL_SECS=20
PUBLISH_JOB="Attach to the release"
BUILD_JOBS="x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu x86_64-pc-windows-msvc"
RELEASE_ASSETS="bee-x86_64-unknown-linux-gnu bee-aarch64-unknown-linux-gnu bee-x86_64-pc-windows-msvc.exe SHA256SUMS"
MAC_ASSETS="bee-aarch64-apple-darwin bee-x86_64-apple-darwin"
read_release() {
  gh release view "$1" --json isDraft,assets --jq '"draft=\(.isDraft)", .assets[].name' 2>/dev/null
}
release_is_complete() {
  local name
  grep -Fxq 'draft=false' <<<"$1" || return 1
  for name in $RELEASE_ASSETS; do
    grep -Fxq -- "$name" <<<"$1" || return 1
  done
}
find_release_run() {
  local id
  for _ in $(seq 1 30); do
    id="$(gh run list --workflow release-binaries.yml --branch "$1" --limit 1 --json databaseId --jq '.[0].databaseId' 2>/dev/null || true)"
    if [ -n "$id" ]; then
      printf '%s' "$id"
      return 0
    fi
    sleep "$PUBLISH_POLL_SECS"
  done
  return 1
}
wait_for_publish() {
  local run_id="$1" deadline jobs name status conclusion published=0
  deadline=$(( $(date +%s) + PUBLISH_WAIT_SECS ))
  while :; do
    jobs="$(gh run view "$run_id" --json jobs --jq '.jobs[] | [.name, .status, .conclusion] | join("|")' 2>/dev/null || true)"
    while IFS='|' read -r name status conclusion; do
      [ "$name" = "$PUBLISH_JOB" ] || [[ " $BUILD_JOBS " == *" $name "* ]] || continue
      [ "$status" = completed ] || continue
      [ "$conclusion" = success ] \
        || fail "release-binaries job \"$name\" ended $conclusion — $TAG is not released. Run it again with \`gh run rerun $run_id --failed\`, then re-run scripts/release.sh $VERSION"
      if [ "$name" = "$PUBLISH_JOB" ]; then published=1; fi
    done <<<"$jobs"
    [ "$published" -eq 0 ] || return 0
    [ "$(date +%s)" -lt "$deadline" ] \
      || fail "the publish job of release-binaries run $run_id did not finish within ${PUBLISH_WAIT_SECS}s — re-run scripts/release.sh $VERSION to resume; if a job failed, \`gh run rerun $run_id --failed\`"
    sleep "$PUBLISH_POLL_SECS"
  done
}
ci_state() {
  local out line name word status=0 parts=""
  out="$("$BEE_BIN" ci check --sha "$1" 2>/dev/null </dev/null)" || status=$?
  case "$status" in
    0 | 1 | 3) ;;
    *)
      printf 'unknown'
      return 0
      ;;
  esac
  while IFS= read -r line; do
    [[ "$line" == "  "* ]] || continue
    line="${line#  }"
    line="${line% run *}"
    name="${line% *}"
    case "${line##* }" in
      green) word="green" ;;
      red) word="red" ;;
      cancelled) word="cancelled" ;;
      pending | missing | wrong_sha) word="not finished" ;;
      *) word="unknown" ;;
    esac
    parts="${parts:+$parts, }$name $word"
  done <<<"$out"
  printf '%s' "${parts:-unknown}"
}
finish_release() {
  local listing run_id name state
  listing="$(read_release "$TAG" || true)"
  if release_is_complete "$listing"; then
    log "publish  $TAG is already public with its files — no wait"
  else
    run_id="$(find_release_run "$TAG")" \
      || fail "no release-binaries run found for $TAG — start one with \`gh workflow run release-binaries.yml -f tag=$TAG\`, then re-run scripts/release.sh $VERSION"
    log "publish  waiting for the publish job of release-binaries run $run_id"
    wait_for_publish "$run_id"
    listing="$(read_release "$TAG")" || fail "cannot read the $TAG release"
    release_is_complete "$listing" \
      || fail "$TAG is not a public release with $RELEASE_ASSETS — found: $(printf '%s' "$listing" | tr '\n' ' ')"
  fi
  log "assets   $(printf '%s' "$listing" | grep -Fxv 'draft=false' | tr '\n' ' ')"
  for name in $MAC_ASSETS; do
    if grep -Fxq -- "$name" <<<"$listing"; then
      log "macos    $name: there"
    else
      log "macos    $name: not there yet"
    fi
  done
  state="$(ci_state "$HEAD_SHA")"
  if [ -n "$DEEP_WARNING" ]; then
    printf '%s\n' "$DEEP_WARNING" >&2
  fi
  log "OK       bee $VERSION is live — installers now serve $TAG — CI: $state"
}
finish_release
