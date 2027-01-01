use super::*;
use crate::verbs::reservations::Flags;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::Instant;

const OWNER_FILE: &str = "checkout-path";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Why {
    Link,
    NoOwnerFile,
    OwnerNotAbsolute,
    HashMismatch,
    OwnerUnreadable,
    OutsideRepository,
    ParentUnreadable,
    OpenLock,
}

impl Why {
    fn text(self) -> &'static str {
        match self {
            Why::Link => "the folder is a link",
            Why::NoOwnerFile => "no readable owner file",
            Why::OwnerNotAbsolute => "the owner path is not absolute",
            Why::HashMismatch => "the folder name does not fit the owner path",
            Why::OwnerUnreadable => "the owner path cannot be checked",
            Why::OutsideRepository => "the owner is outside this repository",
            Why::ParentUnreadable => "the parent of the owner cannot be read",
            Why::OpenLock => "a build lock is open",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum State {
    Active,
    Gone,
    Unknown(Why),
}

impl State {
    fn name(self) -> &'static str {
        match self {
            State::Active => "active",
            State::Gone => "gone",
            State::Unknown(_) => "unknown",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Facts {
    pub(crate) is_link: bool,
    pub(crate) lock_open: Option<bool>,
    pub(crate) owner_exists: Option<bool>,
    pub(crate) parent_readable: bool,
    pub(crate) inside_repository: bool,
}

pub(crate) struct Folder {
    pub(crate) path: PathBuf,
    pub(crate) owner: Option<String>,
    pub(crate) state: State,
    pub(crate) files: u64,
    pub(crate) bytes: u64,
    pub(crate) lock_known: bool,
}

fn profile_name(owner: &str) -> String {
    let digest = format!("{:x}", Sha256::digest(owner.as_bytes()));
    format!("wt-{}", &digest[..8])
}

fn is_profile_name(name: &str) -> bool {
    name.strip_prefix("wt-")
        .is_some_and(|hex| hex.len() == 8 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
}

pub(crate) fn classify(name: &str, owner_text: Option<&str>, facts: &Facts) -> State {
    if facts.is_link {
        return State::Unknown(Why::Link);
    }
    let Some(owner) = owner_text else {
        return State::Unknown(Why::NoOwnerFile);
    };
    if !Path::new(owner).is_absolute() {
        return State::Unknown(Why::OwnerNotAbsolute);
    }
    if facts.owner_exists == Some(true) {
        return State::Active;
    }
    if profile_name(owner) != name {
        return State::Unknown(Why::HashMismatch);
    }
    if facts.owner_exists.is_none() {
        return State::Unknown(Why::OwnerUnreadable);
    }
    if !facts.inside_repository {
        return State::Unknown(Why::OutsideRepository);
    }
    if !facts.parent_readable {
        return State::Unknown(Why::ParentUnreadable);
    }
    if facts.lock_open == Some(true) {
        return State::Unknown(Why::OpenLock);
    }
    State::Gone
}

#[cfg(unix)]
fn usage(meta: &std::fs::Metadata) -> (Option<(u64, u64)>, u64) {
    use std::os::unix::fs::MetadataExt;
    (Some((meta.dev(), meta.ino())), meta.blocks() * 512)
}

#[cfg(not(unix))]
fn usage(meta: &std::fs::Metadata) -> (Option<(u64, u64)>, u64) {
    (None, meta.len())
}

fn measure(path: &Path, seen: &mut HashSet<(u64, u64)>) -> (u64, u64) {
    let Ok(meta) = std::fs::symlink_metadata(path) else { return (0, 0) };
    let (inode, size) = usage(&meta);
    if inode.is_some_and(|inode| !seen.insert(inode)) {
        return (0, 0);
    }
    if !meta.is_dir() {
        return (1, size);
    }
    let mut total = (0, size);
    for entry in std::fs::read_dir(path).into_iter().flatten().flatten() {
        let (files, bytes) = measure(&entry.path(), seen);
        total = (total.0 + files, total.1 + bytes);
    }
    total
}

fn locked_inodes() -> Option<HashSet<u64>> {
    let table = std::fs::read_to_string("/proc/locks").ok()?;
    Some(
        table
            .lines()
            .filter_map(|line| line.split_whitespace().find(|field| field.matches(':').count() == 2))
            .filter_map(|field| field.rsplit(':').next()?.parse().ok())
            .collect(),
    )
}

fn holds_open_lock(folder: &Path, locked: &HashSet<u64>) -> bool {
    std::fs::read_dir(folder).into_iter().flatten().flatten().any(|entry| {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        name.starts_with(".cargo")
            && name.ends_with("lock")
            && std::fs::symlink_metadata(entry.path())
                .ok()
                .and_then(|meta| usage(&meta).0)
                .is_some_and(|(_, inode)| locked.contains(&inode))
    })
}

fn owner_of(folder: &Path) -> Option<String> {
    let file = folder.join(OWNER_FILE);
    if !std::fs::symlink_metadata(&file).ok()?.is_file() {
        return None;
    }
    let text = std::fs::read_to_string(file).ok()?;
    Some(text.trim_end_matches(['\n', '\r']).to_string())
}

fn inspect(
    path: PathBuf,
    name: &str,
    repository: &Path,
    locked: Option<&HashSet<u64>>,
    seen: &mut HashSet<(u64, u64)>,
) -> Option<Folder> {
    let meta = std::fs::symlink_metadata(&path).ok()?;
    let is_link = meta.file_type().is_symlink();
    if !is_link && !meta.is_dir() {
        return None;
    }
    let owner = if is_link { None } else { owner_of(&path) };
    let owner_path = owner.as_deref().map(Path::new);
    let lock_open = match is_link {
        true => None,
        false => locked.map(|locked| holds_open_lock(&path, locked)),
    };
    let parent = owner_path.and_then(|owner| owner.ancestors().skip(1).find(|a| a.ends_with(".claude/worktrees")));
    let facts = Facts {
        is_link,
        lock_open,
        owner_exists: owner_path.and_then(|owner| owner.try_exists().ok()),
        parent_readable: std::fs::read_dir(parent.unwrap_or(repository)).is_ok(),
        inside_repository: owner_path.is_some_and(|owner| {
            owner.starts_with(repository) && !owner.components().any(|c| c == Component::ParentDir)
        }),
    };
    let state = classify(name, owner.as_deref(), &facts);
    let (files, bytes) = if is_link { (0, 0) } else { measure(&path, seen) };
    Some(Folder { path, owner, state, files, bytes, lock_known: lock_open.is_some() })
}

fn list_folders(target: &Path, repository: &Path) -> std::io::Result<Vec<Folder>> {
    let mut names: Vec<String> = match std::fs::read_dir(target) {
        Ok(entries) => entries
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|name| is_profile_name(name))
            .collect(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(e),
    };
    names.sort();
    let locked = locked_inodes();
    let mut seen = HashSet::new();
    Ok(names
        .iter()
        .filter_map(|name| inspect(target.join(name), name, repository, locked.as_ref(), &mut seen))
        .collect())
}

fn metadata_target(cwd: &Path, manifest: Option<&Path>) -> Option<PathBuf> {
    let mut command = Command::new("cargo");
    command.current_dir(cwd).args(["metadata", "--no-deps", "--format-version", "1"]);
    if let Some(manifest) = manifest {
        command.arg("--manifest-path").arg(manifest);
    }
    let out = command.output().ok().filter(|out| out.status.success())?;
    let value: Value = serde_json::from_slice(&out.stdout).ok()?;
    value.get("target_directory")?.as_str().map(PathBuf::from)
}

fn target_folder(variable: Option<OsString>, checkout: &Path) -> Option<PathBuf> {
    if let Some(dir) = variable.filter(|v| !v.is_empty()) {
        return std::path::absolute(dir).ok();
    }
    metadata_target(checkout, None).or_else(|| {
        let listed = run_git(checkout, &["ls-files", "--", "*Cargo.toml"]).stdout.unwrap_or_default();
        let mut manifests: Vec<&str> = listed.lines().collect();
        manifests.sort_by_key(|path| (path.matches('/').count(), *path));
        metadata_target(checkout, Some(Path::new(manifests.first()?)))
    })
}

pub(crate) struct Left {
    path: PathBuf,
    bytes: u64,
}

impl Left {
    pub(crate) fn json(&self) -> Value {
        json!({"path": p(&self.path), "bytes": self.bytes})
    }
}

pub(crate) fn left_line(left: &Value) -> String {
    format!(
        "build folder left behind: {} ({}) — nothing was deleted.",
        left.get("path").and_then(Value::as_str).unwrap_or_default(),
        format_bytes(left.get("bytes").and_then(Value::as_u64).unwrap_or_default()),
    )
}

fn left_in(target: &Path, checkout: &Path) -> Option<Left> {
    let checkout = std::fs::canonicalize(checkout).ok()?;
    let path = target.join(profile_name(checkout.to_str()?));
    if !std::fs::symlink_metadata(&path).ok()?.is_dir() || std::fs::canonicalize(&path).ok()?.starts_with(&checkout) {
        return None;
    }
    let bytes = measure(&path, &mut HashSet::new()).1;
    Some(Left { path, bytes })
}

pub(crate) fn left_build_folder(main_root: &Path, checkout: &Path) -> Option<Left> {
    let target = target_folder(std::env::var_os("CARGO_TARGET_DIR"), main_root)?;
    left_in(&target, checkout)
}

fn report(target: Option<&Path>, listed: std::io::Result<Vec<Folder>>) -> (Value, String) {
    let (folders, note) = match (target, listed) {
        (None, _) => (
            Vec::new(),
            Some("no build folder is readable: CARGO_TARGET_DIR is absent and cargo metadata gave no target_directory.".to_string()),
        ),
        (Some(target), Err(e)) => (Vec::new(), Some(format!("{} cannot be read: {e}", p(target)))),
        (Some(_), Ok(folders)) => (folders, None),
    };
    let mut lines = Vec::new();
    lines.extend(note.clone());
    if let Some(target) = target {
        lines.push(format!("build folders in {}", p(target)));
    }
    for folder in &folders {
        let why = match folder.state {
            State::Unknown(why) => format!(" ({})", why.text()),
            _ => String::new(),
        };
        lines.push(format!(
            "  {} {}{why} — {} files, {} — {}{}",
            p(&folder.path),
            folder.state.name(),
            folder.files,
            format_bytes(folder.bytes),
            folder.owner.as_deref().unwrap_or("no owner"),
            if folder.lock_known { "" } else { " — lock state unknown" },
        ));
    }
    let mut totals = Map::new();
    let mut reclaimable = 0;
    for state in ["active", "gone", "unknown"] {
        let of_state: Vec<&Folder> = folders.iter().filter(|f| f.state.name() == state).collect();
        let files: u64 = of_state.iter().map(|f| f.files).sum();
        let bytes: u64 = of_state.iter().map(|f| f.bytes).sum();
        if state == "gone" {
            reclaimable = bytes;
        }
        lines.push(format!("{state}: {} folders, {files} files, {}", of_state.len(), format_bytes(bytes)));
        totals.insert(state.into(), json!({"folders": of_state.len(), "files": files, "bytes": bytes}));
    }
    let rows: Vec<Value> = folders
        .iter()
        .map(|f| {
            json!({
                "path": p(&f.path),
                "owner": f.owner,
                "state": f.state.name(),
                "reason": match f.state { State::Unknown(why) => Some(why.text()), _ => None },
                "files": f.files,
                "bytes": f.bytes,
                "lock_known": f.lock_known,
            })
        })
        .collect();
    let value = json!({
        "target": target.map(p),
        "folders": rows,
        "totals": totals,
        "reclaimable_bytes": reclaimable,
        "note": note,
    });
    (value, lines.join("\n"))
}

pub(crate) fn run_caches(flags: Flags, use_json: bool, t0: Instant) -> Option<ExitCode> {
    if !crate::verbs::reservations::keys_known(&flags, &[]) {
        return None;
    }
    let ctx = match prelude("worktree caches", use_json, t0)? {
        Pre::Go(c) => c,
        Pre::Emitted(code) => return Some(code),
    };
    let repository = ctx.main_root.as_deref().unwrap_or(&ctx.work_root);
    let repository = std::fs::canonicalize(repository).unwrap_or_else(|_| repository.to_path_buf());
    let target = target_folder(std::env::var_os("CARGO_TARGET_DIR"), &ctx.work_root);
    let listed = match &target {
        Some(target) => list_folders(target, &repository),
        None => Ok(Vec::new()),
    };
    let (value, text) = report(target.as_deref(), listed);
    Some(ctx.emit(&value, &text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_caches_only_a_provably_closed_owner_is_gone() {
        let owner = "/repo/.claude/worktrees/x";
        let name = profile_name(owner);
        let absent = Facts {
            is_link: false,
            lock_open: Some(false),
            owner_exists: Some(false),
            parent_readable: true,
            inside_repository: true,
        };
        let state = |name: &str, owner: Option<&str>, facts: Facts| classify(name, owner, &facts);

        assert_eq!(state(&name, Some(owner), absent), State::Gone);
        assert_eq!(state(&name, Some(owner), Facts { lock_open: None, ..absent }), State::Gone);
        assert_eq!(state(&name, Some(owner), Facts { owner_exists: Some(true), ..absent }), State::Active);
        assert_eq!(state(&name, None, absent), State::Unknown(Why::NoOwnerFile));
        assert_eq!(state("wt-00000000", Some(owner), absent), State::Unknown(Why::HashMismatch));
        assert_eq!(state(&name, Some(owner), Facts { is_link: true, ..absent }), State::Unknown(Why::Link));
        assert_eq!(
            state(&name, Some(owner), Facts { inside_repository: false, ..absent }),
            State::Unknown(Why::OutsideRepository)
        );
        assert_eq!(
            state(&name, Some(owner), Facts { lock_open: Some(true), ..absent }),
            State::Unknown(Why::OpenLock)
        );
    }

    #[test]
    fn build_caches_left_folder_is_named_with_its_bytes_and_stays() {
        let dir = tempfile::tempdir().unwrap();
        let checkout = dir.path().join("checkout");
        std::fs::create_dir(&checkout).unwrap();
        let checkout = std::fs::canonicalize(checkout).unwrap();
        let folder = dir.path().join("target").join(profile_name(checkout.to_str().unwrap()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("artifact"), [7u8; 8192]).unwrap();

        let left = left_in(&dir.path().join("target"), &checkout).unwrap();

        assert_eq!(left.path, folder);
        assert!(left.bytes >= 8192);
        assert!(folder.join("artifact").exists());
    }
}
