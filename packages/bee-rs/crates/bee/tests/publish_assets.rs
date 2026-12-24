#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const BINARIES: [&str; 3] = [
    "bee-x86_64-unknown-linux-gnu",
    "bee-aarch64-unknown-linux-gnu",
    "bee-x86_64-pc-windows-msvc.exe",
];

const MAC: &str = "bee-aarch64-apple-darwin";

const FAKE_GH: &str = r#"#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' "$*" >> "$STATE/calls"
release="$STATE/release"
command="$1 $2"
shift 3
filter=""
dir=""
patterns=()
files=()
fields=""
clobber=0
latest=""
while [ $# -gt 0 ]; do
  case "$1" in
    --jq) filter="$2"; shift 2 ;;
    --json) fields="$2"; shift 2 ;;
    --dir) dir="$2"; shift 2 ;;
    --pattern) patterns+=("$2"); shift 2 ;;
    --title | --notes) shift 2 ;;
    --clobber) clobber=1; shift ;;
    --latest=*) latest="${1#--latest=}"; shift ;;
    --draft | --verify-tag | --yes | --draft=false) if [ "$1" = --draft=false ]; then mv "$release/draft" "$STATE/was-draft.$$"; fi; shift ;;
    *) files+=("$1"); shift ;;
  esac
done
case "$command" in
  "release view")
    [ -d "$release" ] || { echo "release not found" >&2; exit 1; }
    draft=false
    [ ! -f "$release/draft" ] || draft=true
    if [ "$fields" = isDraft ]; then
      printf '{"isDraft":%s}' "$draft" | jq -r "$filter"
    else
      { ls "$release/assets" || true; } | jq -R '{name: .}' | jq -s '{assets: .}' | jq -r "$filter"
    fi
    ;;
  "release create")
    mkdir -p "$release/assets"
    : > "$release/draft"
    ;;
  "release upload")
    for file in "${files[@]}"; do
      name="$(basename "$file")"
      if [ "$name" = "${FAIL_UPLOAD:-}" ]; then echo "upload broke" >&2; exit 1; fi
      if [ -e "$release/assets/$name" ] && [ "$clobber" -eq 0 ]; then echo "already there: $name" >&2; exit 1; fi
      cp "$file" "$release/assets/$name"
    done
    ;;
  "release download")
    for name in "${patterns[@]}"; do cp "$release/assets/$name" "$dir/$name"; done
    ;;
  "release delete-asset") mv "$release/assets/${files[0]}" "$STATE/deleted.$$" ;;
  "release edit") printf '%s' "$latest" > "$release/latest" ;;
  *) exit 9 ;;
esac
"#;

fn script() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(4)
        .unwrap()
        .join("scripts/publish-assets.sh")
}

struct World {
    dir: tempfile::TempDir,
}

impl World {
    fn new(tags: &[&str]) -> World {
        let world = World { dir: tempfile::tempdir().unwrap() };
        world.write("bin/gh", FAKE_GH);
        std::fs::set_permissions(world.path("bin/gh"), std::fs::Permissions::from_mode(0o755))
            .unwrap();
        world.git(".", &["init", "-q", "--bare", "origin.git"]);
        world.git(".", &["init", "-q", "-b", "main", "work"]);
        world.git("work", &["config", "user.email", "t@t"]);
        world.git("work", &["config", "user.name", "t"]);
        world.git("work", &["commit", "-q", "--allow-empty", "-m", "base"]);
        world.git("work", &["remote", "add", "origin", "../origin.git"]);
        for tag in tags {
            world.git("work", &["tag", tag]);
        }
        world.git("work", &["push", "-q", "origin", "main", "--tags"]);
        world.build("first");
        world
    }

    fn path(&self, rel: &str) -> PathBuf {
        self.dir.path().join(rel)
    }

    fn write(&self, rel: &str, body: &str) {
        let path = self.path(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, body).unwrap();
    }

    fn git(&self, at: &str, args: &[&str]) {
        let out = Command::new("git")
            .args(args)
            .current_dir(self.path(at))
            .output()
            .expect("git runs");
        assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
    }

    fn build(&self, build: &str) {
        for name in BINARIES.iter().chain([&MAC]) {
            self.write(&format!("work/dist/{name}"), &format!("{build} {name}\n"));
        }
    }

    fn run(&self, args: &[&str], fail_upload: &str) -> (bool, String) {
        let path = format!("{}:{}", self.path("bin").display(), std::env::var("PATH").unwrap());
        let out = Command::new("bash")
            .arg(script())
            .args(args)
            .current_dir(self.path("work"))
            .env("PATH", path)
            .env("STATE", self.dir.path())
            .env("FAIL_UPLOAD", fail_upload)
            .output()
            .expect("bash runs");
        (out.status.success(), String::from_utf8_lossy(&out.stderr).into_owned())
    }

    fn publish(&self, tag: &str) -> (bool, String) {
        self.run(&["publish", tag, "dist"], "")
    }

    fn mac(&self, fail_upload: &str) -> (bool, String) {
        self.run(&["mac", "v1.2.0", &format!("dist/{MAC}")], fail_upload)
    }

    fn asset(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(self.path(&format!("release/assets/{name}"))).ok()
    }

    fn calls(&self) -> String {
        std::fs::read_to_string(self.path("calls")).unwrap_or_default()
    }

    fn forget_calls(&self) {
        std::fs::write(self.path("calls"), "").unwrap();
    }

    fn latest(&self) -> String {
        std::fs::read_to_string(self.path("release/latest")).unwrap_or_default()
    }

    fn is_draft(&self) -> bool {
        self.path("release/draft").exists()
    }

    fn sums_verify(&self, list: &str) -> bool {
        Command::new("sh")
            .arg("-c")
            .arg(format!(
                "if command -v sha256sum >/dev/null; then sha256sum -c {list}; else shasum -a 256 -c {list}; fi"
            ))
            .current_dir(self.path("release/assets"))
            .output()
            .expect("sh runs")
            .status
            .success()
    }
}

#[test]
fn a_new_release_is_a_draft_until_its_four_files_are_checked_and_then_takes_latest() {
    let world = World::new(&["v1.1.0", "v1.2.0"]);
    let (ok, stderr) = world.publish("v1.2.0");
    assert!(ok, "{stderr}");
    assert!(!world.is_draft());
    assert_eq!(world.latest(), "true");
    assert!(world.sums_verify("SHA256SUMS"));
    assert_eq!(world.asset("SHA256SUMS").unwrap().lines().count(), 3);
    let calls = world.calls();
    let at = |needle: &str| calls.find(needle).unwrap_or_else(|| panic!("no {needle}: {calls}"));
    assert!(at("release create v1.2.0 --draft") < at("release upload"));
    assert!(at("release upload") < at("--json assets"));
    assert!(at("--json assets") < at("release edit v1.2.0 --draft=false"));
}

#[test]
fn a_broken_upload_leaves_a_draft_and_the_next_run_completes_it() {
    let world = World::new(&["v1.2.0"]);
    let (ok, stderr) = world.run(&["publish", "v1.2.0", "dist"], "SHA256SUMS");
    assert!(!ok, "{stderr}");
    assert!(world.is_draft());
    assert!(!world.calls().contains("release edit"), "{}", world.calls());

    world.build("second");
    let (ok, stderr) = world.publish("v1.2.0");
    assert!(ok, "{stderr}");
    assert!(!world.is_draft());
    assert!(world.sums_verify("SHA256SUMS"));
    assert!(world.asset(BINARIES[0]).unwrap().starts_with("second"));
}

#[test]
fn a_missing_built_file_publishes_nothing() {
    let world = World::new(&["v1.2.0"]);
    std::fs::remove_file(world.path(&format!("work/dist/{}", BINARIES[2]))).unwrap();
    let (ok, stderr) = world.publish("v1.2.0");
    assert!(!ok, "{stderr}");
    assert_eq!(world.calls(), "");
}

#[test]
fn an_older_tag_never_takes_latest() {
    let world = World::new(&["v1.2.0", "v1.10.0", "v1.9.0"]);
    let (ok, stderr) = world.publish("v1.9.0");
    assert!(ok, "{stderr}");
    assert_eq!(world.latest(), "false");
}

#[test]
fn a_rerun_never_changes_a_public_release() {
    let world = World::new(&["v1.2.0"]);
    assert!(world.publish("v1.2.0").0);
    let sums = world.asset("SHA256SUMS");
    let first = world.asset(BINARIES[0]);
    world.build("second");
    world.forget_calls();
    let (ok, stderr) = world.publish("v1.2.0");
    assert!(ok, "{stderr}");
    assert_eq!(world.asset("SHA256SUMS"), sums);
    assert_eq!(world.asset(BINARIES[0]), first);
    let calls = world.calls();
    for write in ["release upload", "release edit", "release create", "delete-asset"] {
        assert!(!calls.contains(write), "{write}: {calls}");
    }

    std::fs::remove_file(world.path(&format!("release/assets/{}", BINARIES[1]))).unwrap();
    let (ok, stderr) = world.publish("v1.2.0");
    assert!(ok, "{stderr}");
    assert_eq!(world.asset("SHA256SUMS"), sums);
    assert_eq!(world.asset(BINARIES[0]), first);
    assert!(world.asset(BINARIES[1]).unwrap().starts_with("second"));
    assert!(!world.calls().contains("--clobber"), "{}", world.calls());
}

#[test]
fn a_public_release_with_no_checksum_list_gets_one_for_the_files_it_holds() {
    let world = World::new(&["v1.2.0"]);
    world.write(&format!("release/assets/{}", BINARIES[0]), "older bytes\n");
    let (ok, stderr) = world.publish("v1.2.0");
    assert!(ok, "{stderr}");
    assert_eq!(world.asset(BINARIES[0]).unwrap(), "older bytes\n");
    assert!(world.sums_verify("SHA256SUMS"));
}

#[test]
fn a_mac_file_goes_up_after_its_checksum_and_never_touches_the_other_files() {
    let world = World::new(&["v1.2.0"]);
    assert!(world.publish("v1.2.0").0);
    let sums = world.asset("SHA256SUMS");
    world.forget_calls();
    let (ok, stderr) = world.mac("");
    assert!(ok, "{stderr}");
    assert!(world.sums_verify(&format!("{MAC}.sha256")));
    let line = world.asset(&format!("{MAC}.sha256")).unwrap();
    assert!(line.ends_with(&format!("  {MAC}\n")), "{line:?}");
    assert_eq!(world.asset("SHA256SUMS"), sums);
    let calls = world.calls();
    assert!(
        calls.find(&format!("{MAC}.sha256 --clobber")).unwrap()
            < calls.find(&format!("release upload v1.2.0 dist/{MAC}\n")).unwrap(),
        "{calls}"
    );
}

#[test]
fn a_mac_rerun_after_a_half_upload_completes_the_pair_and_then_uploads_nothing() {
    let world = World::new(&["v1.2.0"]);
    assert!(world.publish("v1.2.0").0);
    assert!(world.mac("").0);

    world.build("second");
    let (ok, stderr) = world.mac("");
    assert!(ok, "{stderr}");
    assert!(world.asset(MAC).unwrap().starts_with("first"), "an agreeing pair stays");

    std::fs::write(world.path(&format!("release/assets/{MAC}.sha256")), "0  other\n").unwrap();
    let (ok, stderr) = world.mac(MAC);
    assert!(!ok, "{stderr}");
    assert_eq!(world.asset(MAC), None, "a half run leaves a missing file, never a wrong pair");

    let (ok, stderr) = world.mac("");
    assert!(ok, "{stderr}");
    assert!(world.asset(MAC).unwrap().starts_with("second"));
    assert!(world.sums_verify(&format!("{MAC}.sha256")));

    world.forget_calls();
    assert!(world.mac("").0);
    let calls = world.calls();
    assert!(!calls.contains("release upload") && !calls.contains("delete-asset"), "{calls}");
}

#[test]
fn the_installer_accepts_the_checksum_file_of_a_mac_asset() {
    let install = std::fs::read_to_string(Path::new(&script()).with_file_name("install.sh")).unwrap();
    assert!(install.contains("$PREBUILT_ASSET.sha256"));
    let world = World::new(&["v1.2.0"]);
    assert!(world.publish("v1.2.0").0);
    assert!(world.mac("").0);
    let out = Command::new("sh")
        .arg("-c")
        .arg(format!(
            "grep ' {MAC}$' {MAC}.sha256 > want.txt && \
             if command -v sha256sum >/dev/null; then sha256sum -c want.txt; else shasum -a 256 -c want.txt; fi"
        ))
        .current_dir(world.path("release/assets"))
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
}
