#!/usr/bin/env bash
set -euo pipefail

# install.sh — install bee (https://github.com/thanhsmind/beehive) into a project.
#
# Two authoritative distribution modes:
#   1. plugin-first: prove the installed plugin package before removing legacy
#      project projections; onboarding never creates repo skill/hook copies.
#   2. repo-copy: prove the plugin inactive before onboarding vendors skills and
#      hooks into the repository.
#      Both modes run `bee onboard` against the target project — it installs the
#      AGENTS.md BEE block, .bee/ runtime files, vendored helpers, and (by
#      default) syncs the bee skills per-project into <repo>/.claude/skills and
#      <repo>/.agents/skills.
#
# Greenfield (empty dir / no git) and brownfield (existing repo) are both
# supported: onboarding merges via BEE:START/END markers, never touches content
# outside them, never overwrites existing state, and is idempotent.

# A mise shim writes its activation banner ("mise <config> tools: codex@X.Y.Z")
# to STDOUT before the real tool's own output, so it lands INSIDE the plugin
# probe files below and makes them unparseable JSON. Silencing it once here
# beats wrapping every call site.
export MISE_QUIET=1

REPO_URL="https://github.com/thanhsmind/beehive.git"
RAW_BASE="https://raw.githubusercontent.com/thanhsmind/beehive/main"

usage() {
  cat <<'EOF'
Usage: install.sh [options] [path]

Install bee into a target project directory (greenfield or brownfield).

Options:
  -d, --directory <path>  Target project directory. Defaults to the current
                          directory. Created if missing (greenfield).
      --runtime <which>   Which runtime skills to install: claude, codex, pi,
                          or both. Default: both. pi skips the Claude/Codex
                          plugin steps and needs --distribution repo-copy.
      --distribution <mode>
                          plugin-first or repo-copy. Default: repo-copy.
      --plugin-state-file <path>
                          Read runtime plugin-list JSON from a fixture/probe file.
                          Primarily for automation; otherwise runtime CLIs are used.
      --ownership-ledger <path>
                          Exact installer ledger required before plugin-first may
                          clean user/global skill roots.
      --source <path>     Use a local bee checkout instead of cloning GitHub.
      --ref <ref>         Git branch/tag to clone. Default: main.
      --build-from-source Skip the published binary and compile with cargo.
                          The default is to download the release binary for
                          this platform and fall back to a build only if there
                          is none.
      --no-hooks          Skip --repo-hooks wiring for Claude Code. By default
                          this installer wires repo-local hooks, because the
                          manual skills-copy route does not load plugin hooks.
      --global-skills     Also copy bee skills into the legacy global runtime
                          directories (~/.claude/skills, ~/.codex/skills) and
                          pass --global-skills through to onboarding. Off by
                          default — onboarding's per-project sync (layer 2)
                          into <repo>/.claude/skills and <repo>/.agents/skills
                          is the default layout.
      --skillstation      Also add the hub skills bee relies on to your
                          Skillstation hub as drafts, and pass --skillstation
                          through to onboarding. That switches the project to
                          principles served from the Skillstation hub and
                          removes the local principle copies. The hub also
                          serves three groups of skills: the principles; the
                          human-started skills bee-how, bee-teach,
                          bee-technical-writing, bee-why and
                          bee-writing-skills; and the added skills bee-unslop,
                          bee-researching, bee-knowledge-setup,
                          bee-knowledge-upkeep, bee-verifying,
                          bee-verify-upkeep, bee-wayfinding, bee-grooming and
                          bee-deploying. Each local copy is replaced by a /<id>
                          alias (/bee-how, /bee-why, ...) that keeps the
                          skill's disable-model-invocation setting, so you can
                          still start it by name. The feature map needs no start
                          of bee-verifying: bee writes it from the approved work.
                          Off by default; the other /<id> alias skills are
                          written locally either way.
      --no-claude-md      Skip writing/extending CLAUDE.md with the bare
                          @AGENTS.md import. By default onboarding writes it
                          (third-belt bootstrap for Claude Code).
      --claude-md         Accepted for compatibility; a no-op alias of the
                          default (CLAUDE.md is written unless --no-claude-md
                          is passed).
      --no-statusline     Skip vendoring the status-display script and adding
                          the project-level statusLine entry to .claude/settings.json.
                          By default onboarding writes both when the key is absent.
      --no-claude-settings
                          Skip the Claude settings baseline: bypass-permission
                          mode, the denied tools and the six switches. By
                          default onboarding adds them to .claude/settings.json
                          and keeps the worktree-tool allow either way.
      --design-packs <list|none>
                          Design skill packs to install: a comma list of web,
                          charts, motion, apple, figma, or none. Passed through
                          to onboarding. Without it, a project with UI files is
                          offered the packs at the end of the install.
      --no-code-nav       Skip the setup of the backend of `bee nav`.
      --code-nav-dir <dir>
                          Folder for that backend. Default:
                          ${XDG_DATA_HOME:-~/.local/share}/bee-nav.
      --no-git-init       Greenfield: do not run `git init` in a non-git target.
  -y, --yes               Non-interactive; accept defaults, skip prompts.
      --dry-run           Show the runtime copies and the exact onboarding plan
                          (`bee onboard` without --apply). Writes nothing.
  -h, --help              Show this help.

Safety (brownfield):
  - AGENTS.md: only the <!-- BEE:START --> .. <!-- BEE:END --> block is managed;
    everything outside it is preserved byte-for-byte.
  - .bee/state.json, decisions.jsonl, cells/ are never overwritten.
  - .claude/settings.json hook merge creates a .bak backup; re-runs never
    duplicate entries.
  - Status display: vendored by default with the project-level statusLine entry
    in .claude/settings.json; add-only and never overwrites a present entry.
    Pass --no-statusline to skip it.
  - Claude settings baseline: bypass mode, the denied tools and the switches are
    add-only and never overwrite a present value; a project already onboarded
    gains it on its next install or `bee onboard --apply`, and it is written
    even with --no-hooks. Pass --no-claude-settings to skip it for one run,
    or set "claude_settings": false in .bee/config.json to opt out for good.
  - Skills: onboarding syncs the bee skills per-project by default into
    <repo>/.claude/skills (Claude Code) and <repo>/.agents/skills (Codex);
    these trees are committed, not gitignored. Pass --global-skills to also
    copy into ~/.claude/skills / ~/.codex/skills (layer 1, legacy behavior).
  - CLAUDE.md: written by default with the @AGENTS.md import; existing content
    is preserved and the import block is appended once, never duplicated.
    Pass --no-claude-md to skip it.
  - Code navigation: after a good install, Linux and macOS also get the backend
    of `bee nav` for your account (about 500 MB, more while gopls is built).
    Only `code_nav.backend` in your global config is written; `code_nav.mode`
    is never changed. An agent session installs nothing. A failure of this step
    leaves bee installed. Pass --no-code-nav to skip it.
  - Run with --dry-run first to see the exact plan for YOUR repo.

Examples:
  scripts/install.sh                          # this checkout -> current dir
  scripts/install.sh -d /path/to/project -y   # non-interactive
  scripts/install.sh --dry-run                # plan only
  curl -fsSL https://raw.githubusercontent.com/thanhsmind/beehive/main/scripts/install.sh | bash -s -- -y
  curl -fsSL https://raw.githubusercontent.com/thanhsmind/beehive/main/scripts/install.sh | bash -s -- -d /path/to/project --runtime claude --global-skills -y
EOF
}

log()  { printf '%s\n' "$*"; }
fail() { printf 'Error: %s\n' "$*" >&2; exit 1; }

can_prompt() { [ -r /dev/tty ] && [ -w /dev/tty ] && ( : < /dev/tty ) 2>/dev/null; }

confirm() {
  # confirm <question> ; returns 0 for yes. --yes always yes; non-interactive without --yes fails safe.
  local question="$1"
  if [ "$ASSUME_YES" -eq 1 ]; then return 0; fi
  if ! can_prompt; then
    fail "$question — no TTY to ask. Re-run with --yes to accept, or run interactively."
  fi
  printf '%s [y/N] ' "$question" > /dev/tty
  local answer; IFS= read -r answer < /dev/tty || answer=''
  case "$answer" in y|Y|yes|YES) return 0 ;; *) return 1 ;; esac
}

TARGET_DIR="$PWD"
RUNTIME="both"
DISTRIBUTION_MODE="repo-copy"
PLUGIN_STATE_FILE=""
OWNERSHIP_LEDGER=""
SOURCE=""
REF="main"
BUILD_FROM_SOURCE=0
REPO_HOOKS=1
GLOBAL_SKILLS=0
SKILLSTATION=0
NO_CLAUDE_MD=0
NO_STATUSLINE=0
NO_CLAUDE_SETTINGS=0
DESIGN_PACKS=""
GIT_INIT=1
ASSUME_YES=0
DRY_RUN=0
CODE_NAV=1
CODE_NAV_DIR=""

while [ $# -gt 0 ]; do
  case "$1" in
    -d|--directory) TARGET_DIR="$2"; shift 2 ;;
    --runtime)      RUNTIME="$2"; shift 2 ;;
    --distribution) DISTRIBUTION_MODE="$2"; shift 2 ;;
    --plugin-state-file) PLUGIN_STATE_FILE="$2"; shift 2 ;;
    --ownership-ledger) OWNERSHIP_LEDGER="$2"; shift 2 ;;
    --source)       SOURCE="$2"; shift 2 ;;
    --ref)          REF="$2"; shift 2 ;;
    --build-from-source) BUILD_FROM_SOURCE=1; shift ;;
    --no-hooks)     REPO_HOOKS=0; shift ;;
    --global-skills) GLOBAL_SKILLS=1; shift ;;
    --skillstation) SKILLSTATION=1; shift ;;
    --no-claude-md) NO_CLAUDE_MD=1; shift ;;
    --claude-md)    shift ;;
    --no-statusline) NO_STATUSLINE=1; shift ;;
    --no-claude-settings) NO_CLAUDE_SETTINGS=1; shift ;;
    --design-packs) DESIGN_PACKS="$2"; shift 2 ;;
    --no-git-init)  GIT_INIT=0; shift ;;
    --no-code-nav)  CODE_NAV=0; shift ;;
    --code-nav-dir)
      [ $# -ge 2 ] && [ -n "$2" ] || fail "--code-nav-dir needs a folder (see --help)"
      CODE_NAV_DIR="$2"; shift 2 ;;
    -y|--yes)       ASSUME_YES=1; shift ;;
    --dry-run)      DRY_RUN=1; shift ;;
    -h|--help)      usage; exit 0 ;;
    -*)             fail "Unknown option: $1 (see --help)" ;;
    *)              TARGET_DIR="$1"; shift ;;
  esac
done

case "$RUNTIME" in claude|codex|pi|both) ;; *) fail "--runtime must be claude, codex, pi, or both" ;; esac
case "$DISTRIBUTION_MODE" in plugin-first|repo-copy) ;; *) fail "--distribution must be plugin-first or repo-copy" ;; esac
# Pi has no plugin marketplace, and plugin-first writes no repo skills or hooks
# — the pair would install nothing Pi can load. Refused before any write.
if [ "$RUNTIME" = "pi" ] && [ "$DISTRIBUTION_MODE" = "plugin-first" ]; then
  fail "--runtime pi needs --distribution repo-copy: Pi has no plugin, and plugin-first writes no repo skills or hooks."
fi

# ---------- prerequisites ----------

# bee is a single native binary. It used to be compiled per machine from the
# source checkout (decision 1f4262ca); the release workflow now publishes one
# per platform, so a Rust toolchain is needed only when there is no published
# binary for this host — or when the caller asks for a build outright.
# The check therefore moved DOWN, next to the build it guards: demanding cargo
# up here would keep the toolchain a hard prerequisite for everyone while the
# whole point is that most hosts no longer need it.

# ...and INSTALLING it no longer needs one either. The distribution helper is
# `bee dev plugin-distribution`, and the five JSON steps this script used to
# shell `node -e` out for are `bee dev install-support`. There is nothing left
# here to preflight a Node runtime for, so the check went with its cause — a
# preflight for a tool the script never runs refuses installs for no reason.
# (Codex on WINDOWS still launches node from its hook transport at RUNTIME,
# which is a separate question from installing.)

# ---------- published binary (preferred) ----------
#
# Asset naming and the checksum file are the release-binaries workflow's
# contract. Any failure here is NON-FATAL: it logs why and leaves BEE_BIN
# empty, and the source build below takes over. An installer that dies because
# a CDN blipped would be worse than the build it replaced.
SCRIPT_DIR_EARLY="$(cd "$(dirname "${BASH_SOURCE[0]:-$0}")" 2>/dev/null && pwd -P || true)"
RELEASES="https://github.com/thanhsmind/beehive/releases"
PREBUILT_ASSET=""
case "$(uname -s 2>/dev/null || echo unknown)/$(uname -m 2>/dev/null || echo unknown)" in
  Linux/x86_64)                          PREBUILT_ASSET="bee-x86_64-unknown-linux-gnu" ;;
  Linux/aarch64|Linux/arm64)             PREBUILT_ASSET="bee-aarch64-unknown-linux-gnu" ;;
  Darwin/arm64)                          PREBUILT_ASSET="bee-aarch64-apple-darwin" ;;
  Darwin/x86_64)                         PREBUILT_ASSET="bee-x86_64-apple-darwin" ;;
  MINGW*/x86_64|MSYS*/x86_64|CYGWIN*/x86_64) PREBUILT_ASSET="bee-x86_64-pc-windows-msvc.exe" ;;
esac

MAC_ASSET=0
case "$PREBUILT_ASSET" in *-apple-darwin) MAC_ASSET=1 ;; esac

# The transport's own words, from the last fetch. NAME THE REASON: this used to
# be discarded, so both fallback lines below printed one reasonless sentence and
# then compiled for minutes — a TLS failure, a corporate proxy, a rate limit and
# a genuinely absent asset were indistinguishable in the log, and the single
# datum that tells a user what to fix was the one thing the installer threw
# away. install.ps1 has named its reason since it was written; this is the POSIX
# half of that same contract, and it was missing because the test that pinned it
# asserted only the Windows half.
FETCH_ERR=""
FETCH_WHY=""

# Render FETCH_ERR as a log parenthetical, or nothing when there is no reason —
# a genuinely absent asset must not read as "asset missing ()". Written as a
# function because `[ -n "$x" ] && y=z` returns 1 on the empty case and `set -e`
# would take the whole installer down over a successful no-op.
# ONE LINE. curl writes multi-line diagnostics, and pasting them raw split the
# log entry across lines with its closing paren and "building from source" tail
# stranded below — the reader loses which line is the verdict at the exact
# moment the installer is telling them why it is about to compile for minutes.
fetch_why() {
  FETCH_WHY=""
  if [ -n "$FETCH_ERR" ]; then
    FETCH_WHY=" ($(printf '%s' "$FETCH_ERR" | tr '\n\r\t' '   ' | sed 's/  */ /g; s/^ //; s/ *$//'))"
  fi
}

# Stock macOS ships `shasum`, not `sha256sum`. Neither present is a verify
# failure: the caller builds from source rather than run an unchecked binary.
sha256_check() {
  if command -v sha256sum >/dev/null 2>&1; then sha256sum -c "$1"
  elif command -v shasum >/dev/null 2>&1; then shasum -a 256 -c "$1"
  else return 1
  fi
}

fetch() {
  # $1 url, $2 dest. curl or wget, whichever the host has.
  #
  # RETRY BEFORE GIVING UP. What waits below this is not "try again later", it
  # is a full cargo build of the crate graph. Three retries and a connect
  # deadline cost seconds against the minutes that fallback costs, and a hung
  # connection now fails instead of hanging forever with no deadline at all.
  FETCH_ERR=""
  if command -v curl >/dev/null 2>&1; then
    FETCH_ERR="$(curl -fsSL --retry 3 --retry-connrefused --connect-timeout 10 "$1" -o "$2" 2>&1)"
  elif command -v wget >/dev/null 2>&1; then
    local wget_log="-q"
    if [ "$MAC_ASSET" = "1" ]; then wget_log="-nv"; fi
    FETCH_ERR="$(LC_ALL=C wget "$wget_log" --tries=3 --timeout=10 -O "$2" "$1" 2>&1)"
  else
    FETCH_ERR="neither curl nor wget is on PATH"
    return 1
  fi
}

fetch_not_found() {
  case "$FETCH_ERR" in
    *"returned error: 404"*|*"ERROR 404"*) return 0 ;;
    *) return 1 ;;
  esac
}

fetch_checksum() {
  local base="$RELEASES/download/$PREBUILT_TAG"
  if [ "$MAC_ASSET" = "1" ]; then
    if fetch "$base/$PREBUILT_ASSET.sha256" "$1"; then return 0; fi
    fetch_not_found || return 1
  fi
  fetch "$base/SHA256SUMS" "$1"
}

BEE_BIN=""
PREBUILT_TAG=""
if [ "$BUILD_FROM_SOURCE" = "1" ]; then
  log "binary   --build-from-source given; skipping the published binary"
elif [ -n "$SOURCE" ]; then
  log "binary   --source given; building that checkout rather than downloading"
elif [ -n "$SCRIPT_DIR_EARLY" ] && [ -f "$SCRIPT_DIR_EARLY/../packages/bee-rs/Cargo.toml" ]; then
  # Running from inside a checkout. Downloading a release binary here would
  # pair it with THIS tree's skills, which is the version skew the whole design
  # exists to avoid — build what is in front of us instead.
  log "binary   running inside a bee checkout; building it rather than downloading"
elif [ -z "$PREBUILT_ASSET" ]; then
  log "binary   no published binary for $(uname -s 2>/dev/null)/$(uname -m 2>/dev/null) — building from source"
else
  # A tag ref installs THAT release; anything else takes the latest one. Either
  # way the source tree is pinned to the same tag further down, so the binary
  # and the instruction layer it vendors can never come from different commits.
  case "$REF" in
    v[0-9]*) PREBUILT_TAG="$REF" ;;
    *)
      # Fetch to a FILE, never down a pipe. A pipeline runs fetch in a subshell
      # and FETCH_ERR dies with it, which would silently reintroduce the very
      # reasonless line this block exists to fix.
      STATE_TMP_TAG="$(mktemp -d)"
      if fetch "$RELEASES/latest" "$STATE_TMP_TAG/latest.html"; then
        PREBUILT_TAG="$(sed -n 's|.*/releases/tag/\(v[0-9][^"]*\)".*|\1|p' "$STATE_TMP_TAG/latest.html" | head -1 || true)"
        if [ -z "$PREBUILT_TAG" ]; then
          FETCH_ERR="no release tag in the redirect from /releases/latest"
        fi
      fi
      rm -rf "$STATE_TMP_TAG"
      ;;
  esac
  if [ -z "$PREBUILT_TAG" ]; then
    fetch_why
    log "binary   could not resolve a published release$FETCH_WHY — building from source"
  else
    STATE_TMP_BIN="$(mktemp -d)"
    DOWNLOADED="nothing"
    if fetch "$RELEASES/download/$PREBUILT_TAG/$PREBUILT_ASSET" "$STATE_TMP_BIN/$PREBUILT_ASSET"; then
      DOWNLOADED="binary"
      if fetch_checksum "$STATE_TMP_BIN/SHA256SUMS"; then DOWNLOADED="both"; fi
    fi
    if [ "$DOWNLOADED" = "both" ]; then
      # Verified, never trusted: this binary is about to be copied into the
      # target repo and executed by every hook.
      if ( cd "$STATE_TMP_BIN" && grep " $PREBUILT_ASSET\$" SHA256SUMS > want.txt \
           && sha256_check want.txt >/dev/null 2>&1 ); then
        chmod +x "$STATE_TMP_BIN/$PREBUILT_ASSET"
        # Verified is not runnable: an old glibc on ARM Linux loads nothing.
        if "$STATE_TMP_BIN/$PREBUILT_ASSET" rs-info >/dev/null 2>&1; then
          BEE_BIN="$STATE_TMP_BIN/$PREBUILT_ASSET"
          log "binary   $PREBUILT_TAG $PREBUILT_ASSET (checksum verified) — no build needed"
        else
          log "binary   $PREBUILT_ASSET at $PREBUILT_TAG does not run on this host (too old a libc?) — building from source"
          rm -rf "$STATE_TMP_BIN"
        fi
      else
        if [ "$MAC_ASSET" = "1" ] && ! grep -q " $PREBUILT_ASSET\$" "$STATE_TMP_BIN/SHA256SUMS"; then
          log "binary   no checksum for $PREBUILT_ASSET at $PREBUILT_TAG — refusing it, building from source"
        else
          log "binary   CHECKSUM MISMATCH (or no sha256sum/shasum) for $PREBUILT_ASSET at $PREBUILT_TAG — refusing it, building from source"
        fi
        rm -rf "$STATE_TMP_BIN"
      fi
    else
      fetch_why
      MAC_NO_BUILD=0
      if [ "$MAC_ASSET" = "1" ] && [ "$DOWNLOADED" = "nothing" ] && fetch_not_found; then
        if command -v cargo >/dev/null 2>&1; then
          log "binary   the macOS file $PREBUILT_ASSET of $PREBUILT_TAG is not published yet — it comes by itself; building the same version $PREBUILT_TAG from source now"
        else
          MAC_NO_BUILD=1
        fi
      elif [ "$MAC_ASSET" = "1" ] && [ "$DOWNLOADED" = "binary" ] && fetch_not_found; then
        log "binary   no checksum for $PREBUILT_ASSET at $PREBUILT_TAG — refusing it, building from source"
      else
        log "binary   no downloadable asset at $PREBUILT_TAG$FETCH_WHY — building from source"
      fi
      rm -rf "$STATE_TMP_BIN"
      if [ "$MAC_NO_BUILD" = "1" ]; then
        fail "The macOS file $PREBUILT_ASSET of $PREBUILT_TAG is not published yet (it comes by itself), and cargo is not on PATH to build $PREBUILT_TAG from source. Nothing was written into the target. Choose one:
  1) run this installer again when the file is there
  2) install rustup (https://rustup.rs) and run this installer again
  3) install an older version with --ref <tag>"
      fi
    fi
  fi
fi

# ---------- resolve bee source (local checkout or clone) ----------

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]:-$0}")" 2>/dev/null && pwd -P || true)"
# ALWAYS a real directory. This was set only inside the clone branch, so every
# --source and in-checkout run left it empty and the first redirect that used it
# became `2>"/onboard.err"` — permission denied at the filesystem root, surfaced
# as the useless "Onboarding plan failed." Those two paths are exactly the ones
# a curl install never exercises.
CLEANUP_DIR="$(mktemp -d)"
STATE_TMP=""
cleanup() {
  [ -n "${STATE_TMP_BIN:-}" ] && rm -rf "$STATE_TMP_BIN" || true
  [ -n "$CLEANUP_DIR" ] && rm -rf "$CLEANUP_DIR" || true
  [ -n "$STATE_TMP" ] && rm -rf "$STATE_TMP" || true
}
trap cleanup EXIT

if [ -n "$SOURCE" ]; then
  BEE_SRC="$(cd "$SOURCE" && pwd -P)" || fail "--source path not found: $SOURCE"
# R6 CUTOVER: this probe keyed on packages/bee/scripts/onboard_bee.mjs, which is
# deleted. Left alone it would silently answer "no" for every local checkout and
# RE-CLONE from GitHub instead of installing the tree in front of you — the
# quietest possible wrong answer. The marker is now the Rust crate manifest: it
# is what the very next step builds, so if the probe says yes the build can run.
elif [ -n "$SCRIPT_DIR" ] && [ -f "$SCRIPT_DIR/../packages/bee-rs/Cargo.toml" ]; then
  BEE_SRC="$(cd "$SCRIPT_DIR/.." && pwd -P)"
else
  command -v git >/dev/null 2>&1 || fail "git is required to fetch bee (or pass --source <local-checkout>)."
  # Pinned to the binary's own tag when one was downloaded: the vendored
  # instruction layer and BEE_VERSION must come from one commit. NAME THE REF
  # ACTUALLY USED — this line printed "$REF" (which defaults to `main`) while
  # cloning the pinned tag, so a user reading the log believed they had main
  # and had a release tag.
  CLONE_REF="${PREBUILT_TAG:-$REF}"
  log "fetch    $REPO_URL (ref: $CLONE_REF)"
  # `-c advice.detachedHead=false`: cloning a TAG lands on a detached HEAD and
  # git prints ~15 lines of advice about branches and `git switch` to stderr.
  # `--quiet` does not cover advice. In an installer that wall reads as a
  # failure — it is the loudest output of an otherwise successful run, and it
  # is about a throwaway checkout the user will never touch.
  git -c advice.detachedHead=false clone --quiet --depth 1 --branch "$CLONE_REF" "$REPO_URL" "$CLEANUP_DIR/bee" \
    || fail "Clone failed. Check network access to github.com/thanhsmind/beehive."
  BEE_SRC="$CLEANUP_DIR/bee"
  HOST_VERSION="$(sed -n 's/.*"bee_version"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' \
    "$TARGET_DIR/.bee/onboarding.json" 2>/dev/null | head -1 || true)"
  if [[ "$HOST_VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    git -C "$BEE_SRC" fetch --quiet --depth 1 --no-tags origin \
      "refs/tags/v$HOST_VERSION:refs/tags/v$HOST_VERSION" >/dev/null 2>&1 || true
  fi
fi

# Build the binary from the resolved source checkout. This is the install: the
# repo ships no binary, so every host compiles its own once.
[ -f "$BEE_SRC/packages/bee-rs/Cargo.toml" ] || fail "Not a bee checkout (missing packages/bee-rs/Cargo.toml): $BEE_SRC"
if [ -z "$BEE_BIN" ]; then
  command -v cargo >/dev/null 2>&1 || fail "No published binary was usable for this host and cargo is not on PATH. Install rustup (https://rustup.rs), or re-run where a release asset exists."
  log "build    cargo build --release (packages/bee-rs) — first build takes a few minutes"
  # PIPELINING OFF, deliberately — same reason as install.ps1. Since rustc 1.95
  # an rlib carries only a metadata STUB and the full metadata lives in a
  # sibling .rmeta; cargo's pipelining can hand a dependent that .rmeta before
  # the .rlib is finished, and the race kills the build with "only metadata stub
  # found for `rlib` dependency <crate>" plus a cascade that reads as a broken
  # toolchain and is not one (rust-lang/cargo#16790). A cold one-shot install
  # build gains almost nothing from pipelining and cannot afford a coin flip.
  # TARGET DIR PINNED, deliberately — the binary check below looks at
  # packages/bee-rs/target/release, but a host with CARGO_TARGET_DIR set (or a
  # config.toml build.target-dir) builds somewhere else entirely, the check
  # finds nothing, and a green build reads as "produced no binary". The env
  # var outranks every config file, so pinning it here makes the output path
  # the one the check reads on every host.
  CARGO_BUILD_PIPELINING=false CARGO_TARGET_DIR="$BEE_SRC/packages/bee-rs/target" cargo build --release --manifest-path "$BEE_SRC/packages/bee-rs/Cargo.toml" >&2   || fail "cargo build --release failed. Run \`rustup update stable\` first — bee needs a current toolchain. If the errors mention a metadata stub or a missing .rmeta, delete $BEE_SRC/packages/bee-rs/target and re-run."
  BEE_BIN="$BEE_SRC/packages/bee-rs/target/release/bee"
  [ -x "$BEE_BIN" ] || BEE_BIN="$BEE_SRC/packages/bee-rs/target/release/bee.exe"
  [ -x "$BEE_BIN" ] || fail "cargo build produced no binary at packages/bee-rs/target/release/bee[.exe]"
fi
# THE DISTRIBUTION PREFLIGHT, now a verb on the binary above. It is not a thin
# shim: it proves an installed plugin package against the release manifest,
# strips bee entries out of host hook configs (with the codex-hybrid exemption
# that exists to stop it deleting the enforcement it just installed), reads an
# ownership ledger before it may touch user-global skill roots, and
# snapshot/revalidates every target to close a TOCTOU window.
RELEASE_MANIFEST="$BEE_SRC/docs/history/codex-harness-hardening/release-manifest.json"
[ -f "$RELEASE_MANIFEST" ] || fail "Not a bee release (missing release manifest): $BEE_SRC"
  # Read the ONE field out of the manifest that already carries it. No
  # interpreter, and no dependency on the binary answering anything.
  #
  # THE DEFECT THIS REPLACES, because it cost three releases. 2.1.0 swapped a
  # `node -e` read for `"$BEE_BIN" --version` -- and `bee --version` is not a
  # command; it exits 1. Under `set -euo pipefail` that command substitution
  # killed the installer outright, with no message, immediately after a
  # multi-minute build. Every 2.1.x install died there. Nothing caught it
  # because CI runs the test suite and never the installer.
  #
  # `|| true` is load-bearing: a sed that matches nothing exits non-zero, and an
  # unreadable version is a cosmetic loss, never a reason to stop.
  BEE_VERSION="$(sed -n 's/.*"version"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' \
    "$BEE_SRC/.claude-plugin/plugin.json" 2>/dev/null | head -1 || true)"
  [ -n "$BEE_VERSION" ] || BEE_VERSION=unknown
log "source   $BEE_SRC (bee $BEE_VERSION)"

# Direct global replacement is intentionally gone: user-root cleanup is legal
# only through an exact ownership ledger consumed by the shared planner.
if [ "$GLOBAL_SKILLS" -eq 1 ] && [ -z "$OWNERSHIP_LEDGER" ]; then
  fail "--global-skills requires --ownership-ledger; basename-only global replacement is refused"
fi

# ---------- layer 2: target repo (greenfield / brownfield) ----------

if [ ! -d "$TARGET_DIR" ]; then
  if [ "$DRY_RUN" -eq 1 ]; then
    log "would create  $TARGET_DIR (greenfield)"
  else
    confirm "Target $TARGET_DIR does not exist. Create it (greenfield)?" || fail "Aborted."
    mkdir -p "$TARGET_DIR" 2>/dev/null \
      || fail "cannot create target directory '$TARGET_DIR' (permission denied or invalid path). Pass a real, writable path to -d — e.g. -d ~/projects/my-app — not a literal '/path/to/...' placeholder."
  fi
fi
TARGET_DIR="$(cd "$TARGET_DIR" 2>/dev/null && pwd -P || printf '%s' "$TARGET_DIR")"

MODE="brownfield"
if [ ! -e "$TARGET_DIR/.git" ]; then
  MODE="greenfield"
  if [ "$GIT_INIT" -eq 1 ]; then
    if [ "$DRY_RUN" -eq 1 ]; then
      log "would run     git init ($TARGET_DIR is not a git repo)"
    elif command -v git >/dev/null 2>&1 && confirm "No git repo at $TARGET_DIR. Run git init?"; then
      git -C "$TARGET_DIR" init --quiet
    fi
  fi
elif [ -f "$TARGET_DIR/.bee/onboarding.json" ]; then
  MODE="brownfield (bee already onboarded — refresh)"
elif [ -f "$TARGET_DIR/AGENTS.md" ] || [ -f "$TARGET_DIR/CLAUDE.md" ]; then
  MODE="brownfield (existing agent docs — BEE block will be merged, nothing outside markers touched)"
fi
log "target   $TARGET_DIR [$MODE]"

ONBOARD_FLAGS=()
# Thread --runtime through to `bee onboard` on both branches: it's the flag
# that gates the codex-hybrid write (pluginSource && runtimeCoversCodex(runtime)
# in onboarding's computePlan/applyPlan) so plugin-first + --runtime codex/both
# actually reaches the hook-write path this installer's --codex-hybrid cleanup
# scoping (DIST_ARGS above) assumes is active. repo-copy passes it too for
# symmetry — onboarding's skill-sync targets are runtime-independent today,
# so this is currently a no-op there, but it keeps both branches honest about
# which runtime the installer was asked for instead of always defaulting to
# onboarding's own "both".
ONBOARD_FLAGS+=("--runtime" "$RUNTIME")
if [ "$DISTRIBUTION_MODE" = "plugin-first" ]; then
  ONBOARD_FLAGS+=("--plugin-source")
elif [ "$REPO_HOOKS" -eq 1 ]; then
  ONBOARD_FLAGS+=("--repo-hooks")
fi
if [ "$NO_CLAUDE_MD" -eq 1 ]; then
  ONBOARD_FLAGS+=("--no-claude-md")
fi
if [ "$NO_STATUSLINE" -eq 1 ]; then
  ONBOARD_FLAGS+=("--no-statusline")
fi
if [ "$NO_CLAUDE_SETTINGS" -eq 1 ]; then
  ONBOARD_FLAGS+=("--no-claude-settings")
fi
if [ -n "$DESIGN_PACKS" ]; then
  ONBOARD_FLAGS+=("--design-packs" "$DESIGN_PACKS")
fi
if [ "$GLOBAL_SKILLS" -eq 1 ]; then
  ONBOARD_FLAGS+=("--global-skills")
fi
if [ "$SKILLSTATION" -eq 1 ]; then
  ONBOARD_FLAGS+=("--skillstation")
fi

runtime_active() { case "$RUNTIME" in "$1"|both) return 0 ;; *) return 1 ;; esac; }

# A runtime CLI is on PATH but its `plugin list --json` probe exited nonzero
# (field report: a codex npm shim on PATH that crashes with "Missing optional
# dependency @openai/codex-linux-x64" on Windows+WSL). plugin-first genuinely
# needs the CLI runnable, so it refuses with a named, actionable message.
# repo-copy never calls the CLI for anything but this read-only probe, so it
# warns and treats the probe as empty instead of hard-failing — $2 may hold
# partial/garbage output from the failed call, so it is rewritten clean.
probe_broken_cli() {
  local cli="$1" json_file="$2" err_file="$3" other first_line
  case "$cli" in codex) other=claude ;; *) other=codex ;; esac
  first_line="$(head -n 1 "$err_file" 2>/dev/null || true)"
  if [ "$DISTRIBUTION_MODE" = "plugin-first" ]; then
    # Surface the captured probe stderr before the actionable refusal, instead
    # of letting the raw CLI error stream straight to the terminal.
    [ -s "$err_file" ] && cat "$err_file" >&2
    fail "$cli CLI is on PATH but not runnable ('$cli plugin list --json' failed). Fix options: repair or reinstall the $cli CLI, re-run with --distribution repo-copy (does not require a runtime CLI), or re-run with --runtime $other to exclude $cli."
  else
    log "Warning: $cli CLI found on PATH but not runnable ('$cli plugin list --json' failed: $first_line); repo-copy does not require it, continuing without it."
    printf '[]\n' > "$json_file"
  fi
}

# D8: pre-confirmation is READ-ONLY. probe_plugin_state runs only `plugin list`
# status probes (never install/remove/marketplace), records the current runtime
# plugin state into $1, and never mutates a runtime plugin, target, or home.
probe_plugin_state() {
  local dest="$1"
  if [ -n "$PLUGIN_STATE_FILE" ]; then
    [ -f "$PLUGIN_STATE_FILE" ] || fail "--plugin-state-file not found: $PLUGIN_STATE_FILE"
    STATE_FILE="$PLUGIN_STATE_FILE"
    return
  fi
  local claude_json="$STATE_TMP/claude.json" codex_json="$STATE_TMP/codex.json"
  local claude_err="$STATE_TMP/claude-probe.err" codex_err="$STATE_TMP/codex-probe.err"
  printf '[]\n' > "$claude_json"; printf '[]\n' > "$codex_json"
  if runtime_active codex; then
    if command -v codex >/dev/null 2>&1; then
      codex plugin list --json > "$codex_json" 2> "$codex_err" || probe_broken_cli codex "$codex_json" "$codex_err"
    elif [ "$DISTRIBUTION_MODE" = "plugin-first" ]; then fail "Codex CLI is required for plugin-first"; fi
  fi
  if runtime_active claude; then
    if command -v claude >/dev/null 2>&1; then
      claude plugin list --json > "$claude_json" 2> "$claude_err" || probe_broken_cli claude "$claude_json" "$claude_err"
    elif [ "$DISTRIBUTION_MODE" = "plugin-first" ]; then fail "Claude CLI is required for plugin-first"; fi
  fi
  "$BEE_BIN" dev install-support merge-plugin-state \
      --claude "$claude_json" --codex "$codex_json" --out "$dest" \
    || fail "Plugin status probe returned unreadable data — either a probe file is not valid JSON (a tool wrapper such as a mise shim writing its own banner to stdout lands inside it; check $claude_json and $codex_json) or the runtime's package-list shape has drifted"
}

# Whether the bee plugin was installed for <runtime> in the pre-run snapshot.
# Prints 1/0; used to decide the inverse transition during rollback.
plugin_was_installed() {
  local rt="$1" src="$2"
  "$BEE_BIN" dev install-support plugin-installed --state "$src" --runtime "$rt" 2>/dev/null || printf '0'
}

# POST-confirmation transition: plugin-first installs the plugin package; repo-copy
# removes it. Returns nonzero if a required plugin-first transition fails.
transition_plugin() {
  [ -n "$PLUGIN_STATE_FILE" ] && return 0
  local rt add_verb rm_verb
  for rt in codex claude; do
    runtime_active "$rt" || continue
    command -v "$rt" >/dev/null 2>&1 || { [ "$DISTRIBUTION_MODE" = "plugin-first" ] && fail "$rt CLI is required for plugin-first"; continue; }
    if [ "$rt" = "codex" ]; then add_verb="add"; rm_verb="remove"; else add_verb="install"; rm_verb="uninstall"; fi
    if [ "$DISTRIBUTION_MODE" = "plugin-first" ]; then
      # Mutation verbs take NO --json (only `plugin list` does); the real CLIs
      # reject `--json` here with `error: unknown option '--json'`.
      "$rt" plugin marketplace add "$BEE_SRC" >/dev/null || return 1
      "$rt" plugin "$add_verb" bee@bee >/dev/null || return 1
    else
      "$rt" plugin "$rm_verb" bee@bee >/dev/null 2>&1 || true
    fi
  done
  return 0
}

# Restore every runtime to its exact pre-run installed/enabled state. Rollback
# is HONEST: it re-probes the CURRENT state and only acts where it genuinely
# differs from the pre-run snapshot. If the failing transition never actually
# installed or removed anything (e.g. it died at `marketplace add`), current ==
# pre-run for every runtime and rollback is a no-op SUCCESS — it must not try to
# remove a never-installed plugin and misreport that remove-of-absent as a
# failed rollback. Returns nonzero only when restoring a genuinely changed
# runtime back to its pre-run state fails.
rollback_plugin() {
  [ -n "$PLUGIN_STATE_FILE" ] && return 0
  local rc=0 rt was now add_verb rm_verb
  local now_state="$STATE_TMP/rollback-state.json"
  probe_plugin_state "$now_state"
  for rt in codex claude; do
    runtime_active "$rt" || continue
    command -v "$rt" >/dev/null 2>&1 || continue
    if [ "$rt" = "codex" ]; then add_verb="add"; rm_verb="remove"; else add_verb="install"; rm_verb="uninstall"; fi
    was="$(plugin_was_installed "$rt" "$PRE_STATE_FILE")"
    now="$(plugin_was_installed "$rt" "$now_state")"
    [ "$was" = "$now" ] && continue   # already at the pre-run state: nothing to restore
    if [ "$was" = "1" ]; then
      # pre-run had the plugin, the transition removed it: re-install.
      "$rt" plugin marketplace add "$BEE_SRC" >/dev/null 2>&1 || rc=1
      "$rt" plugin "$add_verb" bee@bee >/dev/null 2>&1 || rc=1
    else
      # pre-run lacked the plugin, the transition installed it: remove it.
      "$rt" plugin "$rm_verb" bee@bee >/dev/null 2>&1 || rc=1
    fi
  done
  return $rc
}

# A post-transition failure: roll the plugin state back to the pre-run snapshot,
# leave the target untouched, report BOTH the primary and any rollback failure,
# and exit nonzero (never convert a failed install into success).
handle_transition_failure() {
  printf 'Error: %s\n' "$1" >&2
  if rollback_plugin; then
    printf 'rollback: pre-run plugin state restored; target left unchanged\n' >&2
  else
    printf 'Error: rollback failed to fully restore the pre-run plugin state\n' >&2
  fi
  exit 1
}

STATE_TMP="$(mktemp -d)"
STATE_FILE="$STATE_TMP/state.json"
PRE_STATE_FILE="$STATE_TMP/pre-state.json"

# 1. read-only probe of the CURRENT plugin state (pre-confirmation, no mutation).
probe_plugin_state "$STATE_FILE"
cp "$STATE_FILE" "$PRE_STATE_FILE"

DIST_ARGS=(--mode "$DISTRIBUTION_MODE" --runtime "$RUNTIME" --repo-root "$TARGET_DIR" --release-manifest "$RELEASE_MANIFEST" --plugin-state-file "$STATE_FILE")
# GH #22 P0-1 (cph-1 self-erasure fix): a plugin-first install whose runtime
# scope covers codex gets the codex-hybrid .codex/hooks.json + .bee/bin/hooks/
# write from onboarding, gated by its own --runtime (now threaded through
# via ONBOARD_FLAGS above, so onboarding's codexHybrid computation sees
# the SAME $RUNTIME this installer resolved --runtime codex/both to). Without
# --codex-hybrid here, the next line's $DIST_HELPER cleanup pass would
# immediately strip the very hook entries onboarding just wrote, right back to
# zero mechanical enforcement for Codex sessions.
if [ "$DISTRIBUTION_MODE" = "plugin-first" ] && runtime_active codex; then
  DIST_ARGS+=(--codex-hybrid)
fi
if [ -n "$OWNERSHIP_LEDGER" ]; then DIST_ARGS+=(--ledger "$OWNERSHIP_LEDGER"); fi
if [ "$GLOBAL_SKILLS" -eq 1 ]; then
  if [ "$RUNTIME" = "claude" ] || [ "$RUNTIME" = "both" ]; then DIST_ARGS+=(--user-skill-root "${CLAUDE_HOME:-$HOME/.claude}/skills"); fi
  if [ "$RUNTIME" = "codex" ] || [ "$RUNTIME" = "both" ]; then DIST_ARGS+=(--user-skill-root "${CODEX_HOME:-$HOME/.codex}/skills"); fi
fi

# onboard_plan_json prints the onboarding plan as JSON (plan mode, writes nothing).
# CWD IS LOAD-BEARING. `bee onboard` vendors FROM a bee source checkout, and
# the binary finds one by walking up from itself and from the cwd. On the
# published-binary path those are a temp dir and the target repo — neither is
# a checkout — so onboarding refused every run and the installer died at
# "Onboarding plan failed" with the reason thrown away by 2>/dev/null. Running
# it from $BEE_SRC is what puts the clone in view.
onboard_plan_json() {
  ( cd "$BEE_SRC" && "$BEE_BIN" onboard --repo-root "$TARGET_DIR" --json ${ONBOARD_FLAGS[@]+"${ONBOARD_FLAGS[@]}"} 2>"$CLEANUP_DIR/onboard.err" )
}
# Whatever the last plan call said on stderr, so a failure can be acted on.
onboard_plan_stderr() {
  [ -s "$CLEANUP_DIR/onboard.err" ] && sed -n '1,6p' "$CLEANUP_DIR/onboard.err"
}
# plan_field <json> <field> — extract one string field, or "parse_error" on bad JSON.
plan_field() {
  printf '%s' "$1" | "$BEE_BIN" dev install-support field --key "$2"
}

# 2. mutation-free preview: onboarding plan (writes nothing). A blocked/refused
#    plan (invalid or mixed source tuple, refused downgrade) must fail loudly HERE,
#    before any confirmation, transition, or target/home write. onboard_bee reports
#    a refusal as a non-`changes_needed`/`up_to_date` status (and may still exit 0),
#    so status — not exit code alone — is the gate.
preview_plan() {
  log "plan     bee onboard ${ONBOARD_FLAGS[*]:-} (preview, writes nothing)"
  PREVIEW_JSON="$(onboard_plan_json)" || fail "Onboarding plan failed. $(onboard_plan_stderr)$PREVIEW_JSON"
  PREVIEW_STATUS="$(plan_field "$PREVIEW_JSON" status)"
  case "$PREVIEW_STATUS" in
    up_to_date|changes_needed) log "plan     status: $PREVIEW_STATUS" ;;
    *) fail "Onboarding refused before any change [$PREVIEW_STATUS]: $(plan_field "$PREVIEW_JSON" reason)" ;;
  esac
  ( cd "$BEE_SRC" && "$BEE_BIN" onboard --repo-root "$TARGET_DIR" ${ONBOARD_FLAGS[@]+"${ONBOARD_FLAGS[@]}"} 2>/dev/null ) | grep -E '^  kept  |^notice: bee no longer supports OpenCode' || true
}
preview_plan

if [ -z "$DESIGN_PACKS" ] && [ "$(plan_field "$PREVIEW_JSON" design_offer)" = "true" ]; then
  if [ "$ASSUME_YES" -eq 1 ] || [ "$DRY_RUN" -eq 1 ] || ! can_prompt; then
    log "design   this project has interface files; re-run with --design-packs web (or charts,motion,apple,figma, or none) to add design skills"
  else
    printf 'Design skill packs for this project? web, charts, motion, apple, figma (comma list) — none stops the offer, Enter skips: ' > /dev/tty
    DESIGN_ANSWER=""
    IFS= read -r DESIGN_ANSWER < /dev/tty || true
    if [ -n "$DESIGN_ANSWER" ]; then
      DESIGN_PACKS="$DESIGN_ANSWER"
      ONBOARD_FLAGS+=("--design-packs" "$DESIGN_PACKS")
      log "design   packs: $DESIGN_PACKS"
      preview_plan
    else
      log "design   this project has interface files; re-run with --design-packs web (or charts,motion,apple,figma, or none) to add design skills"
    fi
  fi
fi

case "$CODE_NAV_DIR" in
  ""|/*) ;;
  *) CODE_NAV_DIR="$PWD/$CODE_NAV_DIR" ;;
esac

code_nav_dir_of() {
  ( cd "$1" 2>/dev/null && pwd -P && printf x ) || true
}

code_nav_outside_target() {
  case "$1" in
    "$TARGET_DIR"|"$TARGET_DIR"/*) return 1 ;;
  esac
  if [ -n "$CODE_NAV_REAL_TARGET" ]; then
    case "$1" in "$CODE_NAV_REAL_TARGET"|"$CODE_NAV_REAL_TARGET"/*) return 1 ;; esac
  fi
  return 0
}

code_nav_readlink() {
  if [ -x /usr/bin/readlink ]; then /usr/bin/readlink "$1"
  elif [ -x /bin/readlink ]; then /bin/readlink "$1"
  else readlink "$1"
  fi
}

code_nav_trusted() {
  local rest current="" part link count=0
  case "$1" in /*) rest="${1#/}" ;; *) return 1 ;; esac
  while [ -n "$rest" ]; do
    part="${rest%%/*}"
    case "$rest" in */*) rest="${rest#*/}" ;; *) rest="" ;; esac
    case "$part" in
      ""|.) continue ;;
      ..) current="${current%/*}"; continue ;;
    esac
    current="$current/$part"
    code_nav_outside_target "$current" || return 1
    [ -L "$current" ] || continue
    count=$((count + 1))
    [ "$count" -le 40 ] || return 1
    link="$(code_nav_readlink "$current" 2>/dev/null && printf x)" || return 1
    link="${link%x}"
    link=${link%$'\n'}
    case "$link" in
      /*) current="" ;;
      *) current="${current%/*}" ;;
    esac
    rest="$link${rest:+/$rest}"
  done
  return 0
}

code_nav_python_ok() {
  local answer
  code_nav_trusted "$1" || return 1
  answer="$(cd / && "$1" -I -c 'import sys, venv, ensurepip
if (3, 12) <= sys.version_info[:2] < (3, 15) and sys.prefix == sys.base_prefix:
    print(sys.executable)' </dev/null 2>/dev/null && printf x)" || return 1
  answer="${answer%x}"
  answer=${answer%$'\n'}
  [ -n "$answer" ] && code_nav_trusted "$answer" || return 1
  CODE_NAV_PYTHON="$answer"
}

code_nav_clean_path() {
  local folder entry kept=""
  local folders=()
  IFS=':' read -r -a folders <<<"$PATH" || true
  for folder in ${folders[@]+"${folders[@]}"}; do
    [ -d "$folder" ] && code_nav_trusted "$folder" || continue
    for entry in "$folder"/python*; do
      [ -L "$entry" ] || continue
      code_nav_trusted "$entry" || continue 2
    done
    kept="${kept:+$kept:}$folder"
  done
  printf '%s' "$kept"
}

code_nav_find_python() {
  local name folder found clean
  local folders=()
  CODE_NAV_PYTHON=""
  IFS=':' read -r -a folders <<<"$PATH" || true
  for name in python3.13 python3.12 python3.14 python3; do
    for folder in ${folders[@]+"${folders[@]}"}; do
      case "$folder" in /*) ;; *) continue ;; esac
      found="$folder/$name"
      [ -f "$found" ] && [ -x "$found" ] || continue
      code_nav_python_ok "$found" && return 0
    done
  done
  found="$(command -v uv 2>/dev/null || true)"
  case "$found" in /*) ;; *) return 1 ;; esac
  code_nav_trusted "$found" || return 1
  clean="$(code_nav_clean_path && printf x)"
  clean="${clean%x}"
  found="$(cd / && PATH="$clean" /usr/bin/env -u UV_PYTHON -u UV_PROJECT "$found" python find --no-project --no-config --no-python-downloads '>=3.12,<3.15' </dev/null 2>/dev/null && printf x)" || return 1
  found="${found%x}"
  found=${found%$'\n'}
  [ -n "$found" ] && code_nav_python_ok "$found"
}

code_nav_agent_session() {
  local name value
  for name in CLAUDECODE CLAUDE_CODE_SESSION_ID BEE_SESSION_ID PI_SESSION_ID ANTIGRAVITY_CONVERSATION_ID CODEX_THREAD_ID BEE_HERDING_WORKER PASEO_AGENT_ID BEE_DISPATCH_ID; do
    value="${!name:-}"
    [ -z "${value//[[:space:]]/}" ] || return 0
  done
  return 1
}

code_nav_not_set_up() {
  log "code-nav not set up: $2"
  [ "$1" = "--plan" ] || log "code-nav bee itself is installed. Run the same install command again to try again."
}

code_nav_step() {
  local program="$BEE_SRC/scripts/code-nav/setup.py" work
  CODE_NAV_REAL_TARGET="$(code_nav_dir_of "$TARGET_DIR")"
  CODE_NAV_REAL_TARGET="${CODE_NAV_REAL_TARGET%x}"
  CODE_NAV_REAL_TARGET=${CODE_NAV_REAL_TARGET%$'\n'}
  log ""
  if [ "$CODE_NAV" -eq 0 ]; then
    log "code-nav skipped (--no-code-nav). To set it up, run the same install command without it."
    return 0
  fi
  if code_nav_agent_session; then
    log "code-nav skipped: this is an agent session. An agent never installs a backend. Run the install command in your own shell."
    return 0
  fi
  case "$(uname -s 2>/dev/null || echo unknown)" in
    MINGW*|MSYS*|CYGWIN*)
      log "code-nav skipped: \`bee nav\` has no support on Windows. In WSL, scripts/install.sh sets it up."
      return 0 ;;
  esac
  if [ ! -f "$program" ]; then
    log "code-nav skipped: this release has no setup step for \`bee nav\`."
    return 0
  fi
  if ! code_nav_find_python; then
    code_nav_not_set_up "${1:-}" "no usable Python. Install Python 3.12, 3.13 or 3.14 with the venv and ensurepip modules."
    return 0
  fi
  if ! work="$(mktemp -d "$CLEANUP_DIR/code-nav.XXXXXX")"; then
    code_nav_not_set_up "${1:-}" "no scratch folder."
    return 0
  fi
  "$CODE_NAV_PYTHON" -I "$program" --bee "$BEE_BIN" --project "$TARGET_DIR" --work "$work" \
    --dir "$CODE_NAV_DIR" ${1+"$1"} </dev/null \
    || code_nav_not_set_up "${1:-}" "the step ended early."
  return 0
}

code_nav_step --plan || true

if [ "$DRY_RUN" -eq 1 ]; then
  log "dry-run  nothing written, no plugin changes. Re-run without --dry-run to apply."
  exit 0
fi

# 3. confirmation gate. Nothing above this line mutates a plugin, target, or home.
confirm "Apply this onboarding plan to $TARGET_DIR?" || fail "Aborted — nothing applied."

# VENDOR THE BINARY BEFORE ONBOARDING APPLIES, not after.
#
# Hook wiring is FEATURE-DETECTED: onboarding looks for .bee/bin/bee[.exe]
# in the target and writes binary-shaped hook commands when it finds one.
# Copying the binary in after the apply meant the first apply always wired
# for a binary that was not there yet, so the immediate recheck came back
# `changes_needed` (merge_repo_hook_settings .claude/settings.json) and a
# fresh install exited 1 — while a SECOND run succeeded, because by then the
# binary existed. Ordering, not logic: put it where the detector looks
# first, and one pass converges.

mkdir -p "$TARGET_DIR/.bee/bin"
# THE VENDORED NAME IS A CONTRACT, not whatever the source file happened to
# be called. Hooks are wired to `.bee/bin/bee[.exe]`, AGENTS.md tells agents
# to invoke that path, and the skills name it. `basename "$BEE_BIN"` is `bee`
# only when the binary was BUILT here; a downloaded release asset is called
# `bee-x86_64-unknown-linux-gnu`, and vendoring under THAT name leaves every
# hook pointing at a file that does not exist — while the installer still
# reports success, because it verifies through the same wrong path.
case "$BEE_BIN" in
  *.exe) HOST_BEE_NAME="bee.exe" ;;
  *)     HOST_BEE_NAME="bee" ;;
esac
HOST_BEE="$TARGET_DIR/.bee/bin/$HOST_BEE_NAME"
NEW_BEE="$HOST_BEE.new.$$"
{ cp "$BEE_BIN" "$NEW_BEE" && chmod +x "$NEW_BEE" && mv -f "$NEW_BEE" "$HOST_BEE"; } \
  || { rm -f "$NEW_BEE"; fail "Could not install the binary into $TARGET_DIR/.bee/bin/"; }


# 4. transition the selected plugin, then re-probe and revalidate before onboarding.
transition_plugin || handle_transition_failure "Plugin transition failed"

# Test-only fault seam: simulate a failure immediately after the transition and
# before onboarding, to prove the rollback contract (never set in real installs).
[ -n "${BEE_INSTALL_FAULT_AFTER_TRANSITION:-}" ] && handle_transition_failure "injected post-transition fault (BEE_INSTALL_FAULT_AFTER_TRANSITION)"

# A typed-blocked/refused apply (e.g. the codex-hybrid hook write preflight in
# onboarding's applyPlan refusing because .codex/hooks.json or .bee/bin/hooks/
# can't be written — a pre-existing non-directory .codex, permissions, etc. — or
# the same obstacle caught earlier by $DIST_HELPER's own project-cleanup probe,
# e.g. an ENOTDIR lstat under a pre-existing non-directory .codex when it walks
# .codex/skills) names the concrete way out: repo-copy sidesteps codex-hybrid
# entirely, or clearing the on-disk obstacle and re-running plugin-first tries
# the same hybrid write again. Only prints for a plugin-first run whose runtime
# scope covers codex — the one case a codex-hybrid obstacle can explain.
apply_failure_fix_options() {
  [ "$DISTRIBUTION_MODE" = "plugin-first" ] && runtime_active codex || return 0
  printf '  fix options:\n' >&2
  printf '    - re-run with --distribution repo-copy (no codex-hybrid hook write required)\n' >&2
  printf '    - clear the obstacle blocking the write (see reason above) and re-run --distribution plugin-first\n' >&2
}

probe_plugin_state "$STATE_FILE"
# plugin-distribution knows claude and codex only; pi with plugin-first was
# refused above, so this is the one call a pi run has to skip.
if [ "$RUNTIME" = "pi" ]; then
  log "plugin   Pi has no plugin marketplace — skipping the plugin distribution step"
else
  "$BEE_BIN" dev plugin-distribution "${DIST_ARGS[@]}" || {
    apply_failure_fix_options
    handle_transition_failure "Distribution preflight refused after transition"
  }
fi

# 5. apply onboarding, but ONLY when the plan has work. A repeat install that is
#    already current must not rewrite managed files (no timestamp-only churn).
APPLY_JSON="$(onboard_plan_json)" || handle_transition_failure "Onboarding plan failed after transition. $(onboard_plan_stderr)"
APPLY_STATUS="$(plan_field "$APPLY_JSON" status)"
case "$APPLY_STATUS" in
  up_to_date) log "onboard  already current — no managed files rewritten" ;;
  changes_needed)
    if [ "$SKILLSTATION" -eq 1 ]; then
      log "skillstation publishing bee skills to your Skillstation hub - about a minute per skill, the apply prints nothing until it ends"
    fi
    APPLY_OUTPUT="$( cd "$BEE_SRC" && "$BEE_BIN" onboard --repo-root "$TARGET_DIR" --apply ${ONBOARD_FLAGS[@]+"${ONBOARD_FLAGS[@]}"} 2>&1 )" || {
      printf '%s\n' "$APPLY_OUTPUT" >&2
      apply_failure_fix_options
      handle_transition_failure "Onboarding apply failed"
    } ;;
  *)
    printf '%s\n' "$APPLY_JSON" >&2
    apply_failure_fix_options
    handle_transition_failure "Onboarding refused after transition [$APPLY_STATUS]" ;;
esac

if [ "$DISTRIBUTION_MODE" = "plugin-first" ]; then
  "$BEE_BIN" dev plugin-distribution "${DIST_ARGS[@]}" --apply || handle_transition_failure "Plugin-first cleanup refused; repository fallbacks were preserved"
fi

# ---------- verify: strict final postconditions (D2) ----------
# Success requires exact source/onboarding/runtime/projection version equality,
# no drift, and an immediate up_to_date recheck — not merely an "installed" flag.

STATUS="$(cd "$TARGET_DIR" && "$HOST_BEE" status --json 2>/dev/null)" \
  || fail "Verification failed: bee status did not run."
printf '%s' "$STATUS" | "$BEE_BIN" dev install-support assert-parity \
  --expect-version-from "$BEE_SRC/.claude-plugin/plugin.json" || fail "Verification failed: unexpected bee status output."

# Immediate up_to_date recheck: a fresh onboarding plan must find nothing to do.
# This proves onboarding/runtime/project-projection surfaces all equal the source
# tuple (any drift would re-plan work here).
# R6 CUTOVER: this ran `node "$ONBOARD"` — and $ONBOARD is never assigned
# anywhere in this file, so it expanded to empty. The recheck has been running
# `node "" …` (with stderr suppressed) rather than rechecking anything. It now
# runs the binary just installed into the target, which is the one the host
# will actually use.
RECHECK_FLAGS=()
for flag in ${ONBOARD_FLAGS[@]+"${ONBOARD_FLAGS[@]}"}; do
  [ "$flag" = "--skillstation" ] || RECHECK_FLAGS+=("$flag")
done
RECHECK="$( cd "$BEE_SRC" && "$HOST_BEE" onboard --repo-root "$TARGET_DIR" --json ${RECHECK_FLAGS[@]+"${RECHECK_FLAGS[@]}"} 2>"$CLEANUP_DIR/recheck.err" )" \
  || fail "Verification failed: onboarding recheck did not run. $(sed -n '1,6p' "$CLEANUP_DIR/recheck.err" 2>/dev/null)"
printf '%s' "$RECHECK" | "$BEE_BIN" dev install-support assert-recheck \
  || fail "Verification failed: onboarding is not up_to_date immediately after apply."

# Plugin-first: the distribution recheck must also report nothing left to clean.
if [ "$DISTRIBUTION_MODE" = "plugin-first" ]; then
  probe_plugin_state "$STATE_FILE"
  "$BEE_BIN" dev plugin-distribution "${DIST_ARGS[@]}" >/dev/null || fail "Verification failed: distribution recheck refused."
fi

log ""
log "bee installed."
code_nav_step || true
log ""
log "  next: open an agent session in $TARGET_DIR"
log "  - Claude Code: the session preamble appears via hooks; or say \"Route this through bee: <task>\""
log "  - Codex: the AGENTS.md BEE block bootstraps; first step is bee status"
if [ "$RUNTIME" = "pi" ]; then
  log "  - Pi: the bee extension and skills are in place; set a Pi default model first (bee runs plain \`pi\`)"
fi
log "  - scout any time: .bee/bin/bee status --json"
printf '%s\n' "${APPLY_OUTPUT:-}" | grep -E '^(  kept  |notice: )' || true
