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

fn is_inside(owner: &Path, repository: &Path) -> bool {
    owner.is_absolute() && owner.starts_with(repository) && !owner.components().any(|c| c == Component::ParentDir)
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
        inside_repository: owner_path.is_some_and(|owner| is_inside(owner, repository)),
    };
    let state = classify(name, owner.as_deref(), &facts);
    let (files, bytes) = if is_link { (0, 0) } else { measure(&path, seen) };
    Some(Folder { path, owner, state, files, bytes, lock_known: lock_open.is_some() })
}

enum Target {
    Variable(PathBuf),
    Metadata(PathBuf),
}

impl Target {
    fn path(&self) -> &Path {
        match self {
            Target::Variable(path) | Target::Metadata(path) => path,
        }
    }
}

struct Places {
    folders: Vec<PathBuf>,
    note: Option<String>,
}

fn entries_of(dir: &Path) -> std::io::Result<Vec<std::fs::DirEntry>> {
    let mut entries: Vec<_> = match std::fs::read_dir(dir) {
        Ok(entries) => entries.flatten().collect(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(e),
    };
    entries.sort_by_key(|entry| entry.file_name());
    Ok(entries)
}

fn profile_folders(target: &Path) -> std::io::Result<Vec<PathBuf>> {
    Ok(entries_of(target)?
        .into_iter()
        .filter(|entry| entry.file_name().to_str().is_some_and(is_profile_name))
        .map(|entry| entry.path())
        .collect())
}

fn sibling_places(own: &Path, ours: &dyn Fn(&Path) -> bool) -> Places {
    let mut places = Places { folders: Vec::new(), note: None };
    let Some(parent) = own.parent() else { return places };
    let siblings = match entries_of(parent) {
        Ok(siblings) => siblings,
        Err(e) => {
            places.note = Some(format!("the folders beside {} cannot be read: {e}", p(own)));
            return places;
        }
    };
    let mut unowned = 0;
    for sibling in siblings {
        if Some(sibling.file_name().as_os_str()) == own.file_name() || !sibling.file_type().is_ok_and(|kind| kind.is_dir()) {
            continue;
        }
        let mut holds_unowned = false;
        for folder in profile_folders(&sibling.path()).unwrap_or_default() {
            let Ok(meta) = std::fs::symlink_metadata(&folder) else { continue };
            if meta.is_file() {
                continue;
            }
            match meta.is_dir().then(|| owner_of(&folder)).flatten() {
                Some(owner) if ours(Path::new(&owner)) => places.folders.push(folder),
                Some(_) => {}
                None => holds_unowned = true,
            }
        }
        unowned += usize::from(holds_unowned);
    }
    if unowned > 0 {
        places.note = Some(format!(
            "folders beside {} that hold a wt- folder with no owner, not listed: {unowned}.",
            p(own)
        ));
    }
    places
}

fn build_places(target: &Target, ours: &dyn Fn(&Path) -> bool) -> std::io::Result<Places> {
    let mut folders = profile_folders(target.path())?;
    let note = match target {
        Target::Metadata(_) => None,
        Target::Variable(own) => {
            let beside = sibling_places(own, ours);
            folders.extend(beside.folders);
            beside.note
        }
    };
    Ok(Places { folders, note })
}

fn list_folders(places: &Places, repository: &Path) -> Vec<Folder> {
    let locked = locked_inodes();
    let mut seen = HashSet::new();
    places
        .folders
        .iter()
        .filter_map(|path| {
            let name = path.file_name()?.to_str()?;
            inspect(path.clone(), name, repository, locked.as_ref(), &mut seen)
        })
        .collect()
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

fn target_folder(variable: Option<OsString>, checkout: &Path) -> Option<Target> {
    if let Some(dir) = variable.filter(|v| !v.is_empty()) {
        return std::path::absolute(dir).ok().map(Target::Variable);
    }
    let found = metadata_target(checkout, None).or_else(|| {
        let listed = run_git(checkout, &["ls-files", "--", "*Cargo.toml"]).stdout.unwrap_or_default();
        let mut manifests: Vec<&str> = listed.lines().collect();
        manifests.sort_by_key(|path| (path.matches('/').count(), *path));
        metadata_target(checkout, Some(Path::new(manifests.first()?)))
    });
    found.map(Target::Metadata)
}

pub(crate) struct Left {
    path: PathBuf,
    bytes: u64,
}

pub(crate) fn left_field(left: &[Left]) -> Option<Value> {
    let rows: Vec<Value> = left.iter().map(|l| json!({"path": p(&l.path), "bytes": l.bytes})).collect();
    (!rows.is_empty()).then_some(Value::Array(rows))
}

pub(crate) fn left_line(left: &Value) -> String {
    let named: Vec<String> = left
        .as_array()
        .into_iter()
        .flatten()
        .map(|row| {
            format!(
                "{} ({})",
                row.get("path").and_then(Value::as_str).unwrap_or_default(),
                format_bytes(row.get("bytes").and_then(Value::as_u64).unwrap_or_default()),
            )
        })
        .collect();
    format!("build folders left behind: {} — nothing was deleted.", named.join(", "))
}

fn left_in(target: &Target, checkout: &Path) -> Vec<Left> {
    let Ok(checkout) = dunce::canonicalize(checkout) else { return Vec::new() };
    let Some(name) = checkout.to_str().map(profile_name) else { return Vec::new() };
    let Ok(places) = build_places(target, &|owner| owner == checkout) else { return Vec::new() };
    let mut seen = HashSet::new();
    places
        .folders
        .into_iter()
        .filter(|path| path.file_name().is_some_and(|file| file == name.as_str()))
        .filter(|path| {
            std::fs::symlink_metadata(path).is_ok_and(|meta| meta.is_dir())
                && dunce::canonicalize(path).is_ok_and(|real| !real.starts_with(&checkout))
        })
        .map(|path| {
            let bytes = measure(&path, &mut seen).1;
            Left { path, bytes }
        })
        .collect()
}

pub(crate) fn left_build_folders(main_root: &Path, checkout: &Path) -> Vec<Left> {
    target_folder(std::env::var_os("CARGO_TARGET_DIR"), main_root)
        .map(|target| left_in(&target, checkout))
        .unwrap_or_default()
}

fn state_totals(folders: &[Folder]) -> Map<String, Value> {
    ["active", "gone", "unknown"]
        .into_iter()
        .map(|state| {
            let of_state: Vec<&Folder> = folders.iter().filter(|f| f.state.name() == state).collect();
            let files: u64 = of_state.iter().map(|f| f.files).sum();
            let bytes: u64 = of_state.iter().map(|f| f.bytes).sum();
            (state.to_string(), json!({"folders": of_state.len(), "files": files, "bytes": bytes}))
        })
        .collect()
}

pub(crate) fn build_totals(main_root: &Path) -> Option<Value> {
    let repository = dunce::canonicalize(main_root).ok()?;
    let target = target_folder(std::env::var_os("CARGO_TARGET_DIR"), main_root)?;
    let places = build_places(&target, &|owner| is_inside(owner, &repository)).ok()?;
    Some(Value::Object(state_totals(&list_folders(&places, &repository))))
}

fn report(target: Option<&Path>, listed: std::io::Result<(Vec<Folder>, Option<String>)>) -> (Value, String) {
    let (folders, note) = match (target, listed) {
        (None, _) => (
            Vec::new(),
            Some("no build folder is readable: CARGO_TARGET_DIR is absent and cargo metadata gave no target_directory.".to_string()),
        ),
        (Some(target), Err(e)) => (Vec::new(), Some(format!("{} cannot be read: {e}", p(target)))),
        (Some(_), Ok(listed)) => listed,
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
    let totals = state_totals(&folders);
    let number = |state: &str, key: &str| totals.get(state).and_then(|t| t.get(key)).and_then(Value::as_u64).unwrap_or_default();
    for state in ["active", "gone", "unknown"] {
        lines.push(format!(
            "{state}: {} folders, {} files, {}",
            number(state, "folders"),
            number(state, "files"),
            format_bytes(number(state, "bytes")),
        ));
    }
    let reclaimable = number("gone", "bytes");
    let rows: Vec<Value> = folders
        .iter()
        .map(|f| {
            json!({
                "path": p(&f.path),
                "target": f.path.parent().map(p),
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
    let repository = dunce::canonicalize(repository).unwrap_or_else(|_| repository.to_path_buf());
    let target = target_folder(std::env::var_os("CARGO_TARGET_DIR"), &ctx.work_root);
    let listed = match &target {
        Some(target) => build_places(target, &|owner| is_inside(owner, &repository))
            .map(|places| (list_folders(&places, &repository), places.note)),
        None => Ok((Vec::new(), None)),
    };
    let (value, text) = report(target.as_ref().map(Target::path), listed);
    Some(ctx.emit(&value, &text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_caches_only_a_provably_closed_owner_is_gone() {
        let owner = if cfg!(windows) { "C:/repo/.claude/worktrees/x" } else { "/repo/.claude/worktrees/x" };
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
        let checkout = dunce::canonicalize(checkout).unwrap();
        let folder = dir.path().join("target").join(profile_name(checkout.to_str().unwrap()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("artifact"), [7u8; 8192]).unwrap();

        let left = left_in(&Target::Metadata(dir.path().join("target")), &checkout);

        assert_eq!(left.len(), 1);
        assert_eq!(left[0].path, folder);
        assert!(left[0].bytes >= 8192);
        assert!(folder.join("artifact").exists());
    }

    #[test]
    fn build_caches_a_sibling_counts_only_with_an_owner_in_this_repository() {
        let dir = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(dir.path()).unwrap();
        let repository = root.join("repo");
        let checkout = repository.join(".claude/worktrees/x");
        std::fs::create_dir_all(&checkout).unwrap();
        let checkout = dunce::canonicalize(checkout).unwrap();
        let name = profile_name(checkout.to_str().unwrap());
        let folder = |target: &str, name: &str, owner: Option<&Path>| {
            let folder = root.join("targets").join(target).join(name);
            std::fs::create_dir_all(&folder).unwrap();
            if let Some(owner) = owner {
                std::fs::write(folder.join(OWNER_FILE), owner.to_str().unwrap()).unwrap();
            }
            folder
        };
        let main = folder("main", &name, Some(&checkout));
        let inside = folder("worker", &name, Some(&checkout));
        folder("other", "wt-00000000", Some(&root.join("elsewhere")));
        folder("stray", "wt-11111111", None);
        let target = Target::Variable(root.join("targets/main"));

        let places = build_places(&target, &|owner| is_inside(owner, &repository)).unwrap();
        let left: Vec<PathBuf> = left_in(&target, &checkout).into_iter().map(|l| l.path).collect();

        assert_eq!(places.folders, [main.clone(), inside.clone()]);
        assert!(places.note.is_some_and(|note| note.ends_with("not listed: 1.") && !note.contains("stray")));
        assert_eq!(left, [main, inside]);
    }
}
