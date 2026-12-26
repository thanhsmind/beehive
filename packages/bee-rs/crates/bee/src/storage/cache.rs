use super::charge::measure;
use super::reclaim::{self, Actor};
use super::record::{stamp, Record, DATA, LOCK_FILE};
use super::store::{children, plain_folder};
use super::{audit, limits, shared, KeepPath, Limits, Refusal, Store};
use crate::config_layers::global_config_dir;
use crate::path_identity::strip_root_lexical;
use chrono::Utc;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

const SCHEMA: &str = "bee-cache-entry/1";
const MARKER: &str = "bee.json";
const TREE: &str = "tree";
const USED: &str = "used";
const USERS: &str = "users";
const PROJECTS: &str = "projects";
const ENTRIES: &str = "entries";
const STAGING: &str = "staging";
const TRASH: &str = "trash";
const BUILD: &str = "build";
const STORE_LOCK: &str = "store.lock";
pub(crate) const BUILD_DIR_VAR: &str = "BEE_CACHE_BUILD_DIR";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Key(String);

impl Key {
    pub(crate) fn parse(text: &str) -> Result<Key, Refusal> {
        let safe = text.len() <= 160 && text.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
        let parts = text.rsplit_once('-').filter(|(name, digest)| {
            name.starts_with(|c: char| c.is_ascii_alphanumeric()) && digest.len() == 64 && digest.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
        });
        if !safe || parts.is_none() {
            return Err(Refusal::new("bad_key", format!("`{text}` is not a cache key: a name, `-` and the SHA-256 of what decides the content")));
        }
        Ok(Key(text.to_string()))
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

pub(crate) enum Source {
    Folder(PathBuf),
    Build(Vec<OsString>),
}

pub(crate) fn dir() -> Option<PathBuf> {
    limits::shared_cache_dir().or_else(|| global_config_dir().map(|dir| dir.join("storage-cache")))
}

fn degraded(dir: &Path, why: impl std::fmt::Display) -> Refusal {
    Refusal::new("degraded", format!("bee cannot write or lock in {}: {why}", dir.display()))
}

struct Cache {
    root: PathBuf,
}

impl Cache {
    fn open() -> Result<Cache, Refusal> {
        let Some(root) = dir() else {
            return Err(Refusal::new("degraded", "bee finds no folder for the shared cache: no home folder and no storage.cache_dir"));
        };
        if limits::shared_cache_dir().is_none() {
            fs::create_dir_all(&root).map_err(|e| degraded(&root, e))?;
        }
        let root = dunce::canonicalize(&root).map_err(|e| degraded(&root, e))?;
        for part in [ENTRIES, STAGING, TRASH, BUILD] {
            let folder = root.join(part);
            match fs::create_dir(&folder) {
                Err(e) if e.kind() != ErrorKind::AlreadyExists => return Err(degraded(&root, e)),
                _ => plain_folder(&folder)?,
            }
        }
        Ok(Cache { root })
    }

    fn lock(&self, file: &Path) -> Result<File, Refusal> {
        let held = File::options().write(true).create(true).truncate(false).open(file).map_err(|e| degraded(&self.root, e))?;
        held.lock().map_err(|e| degraded(&self.root, e))?;
        Ok(held)
    }

    fn build_lock(&self, name: &str) -> PathBuf {
        self.root.join(BUILD).join(format!("{name}.lock"))
    }

    fn entry(&self, key: &Key) -> PathBuf {
        self.root.join(ENTRIES).join(key.as_str())
    }
}

fn made_by_bee(folder: &Path) -> bool {
    fs::read(folder.join(MARKER)).ok().and_then(|raw| serde_json::from_slice::<Value>(&raw).ok()).is_some_and(|v| v["schema"] == SCHEMA)
}

fn id_of(path: &Path) -> String {
    format!("{:x}", Sha256::digest(path.to_string_lossy().as_bytes()))[..16].to_string()
}

fn live_users(entry: &Path) -> Vec<String> {
    let mut found = Vec::new();
    for lease in children(&entry.join(USERS)) {
        let read = fs::read(&lease).ok().and_then(|raw| serde_json::from_slice::<Value>(&raw).ok());
        let Some((run, released)) = read.as_ref().and_then(|v| Some((v["run"].as_str()?, v["released"].as_bool()?))) else {
            found.push(lease.to_string_lossy().into_owned());
            continue;
        };
        if !released && shared::lock(&Path::new(run).join(LOCK_FILE), false).is_err() {
            found.push(run.to_string());
        }
    }
    found
}

#[derive(Debug, Clone)]
struct Entry {
    path: PathBuf,
    key: String,
    charge: u64,
    used: String,
    users: Vec<String>,
    mine: bool,
    projects: usize,
}

fn entries(cache: &Cache, project: &str) -> Vec<Entry> {
    let mut seen = HashSet::new();
    let mut found: Vec<Entry> = children(&cache.root.join(ENTRIES))
        .into_iter()
        .filter(|path| plain_folder(path).is_ok() && made_by_bee(path))
        .map(|path| Entry {
            key: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            charge: measure(&path, &mut seen).charge,
            used: fs::read_to_string(path.join(USED)).unwrap_or_default(),
            users: live_users(&path),
            mine: path.join(PROJECTS).join(project).exists(),
            projects: children(&path.join(PROJECTS)).len(),
            path,
        })
        .collect();
    found.sort_by(|a, b| (&a.used, &a.key).cmp(&(&b.used, &b.key)));
    found
}

#[derive(Clone, Copy)]
struct Demand {
    machine: u64,
    project: u64,
}

fn plan<'a>(found: &'a [Entry], wanted: &str, mut demand: Demand, limits: &Limits) -> Option<Vec<&'a Entry>> {
    let mut chosen: Vec<&Entry> = Vec::new();
    loop {
        let project_over = demand.project > limits.project_cache_bytes;
        if !project_over && demand.machine <= limits.machine_cache_bytes {
            return Some(chosen);
        }
        let next = found.iter().find(|e| {
            e.users.is_empty() && e.key != wanted && (e.mine || !project_over) && !chosen.iter().any(|c| c.key == e.key)
        })?;
        demand.machine = demand.machine.saturating_sub(next.charge);
        if next.mine {
            demand.project = demand.project.saturating_sub(next.charge);
        }
        chosen.push(next);
    }
}

fn limits_of(store: &Store) -> Limits {
    Limits::read(&[&store.checkout, &store.main])
}

fn set_write(top: &Path, on: bool) -> std::io::Result<()> {
    let mut open = vec![top.to_path_buf()];
    while let Some(path) = open.pop() {
        let meta = fs::symlink_metadata(&path)?;
        if meta.is_symlink() {
            continue;
        }
        let mut rights = meta.permissions();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = rights.mode();
            rights.set_mode(if on { mode | 0o200 } else { mode & !0o222 });
        }
        #[cfg(not(unix))]
        rights.set_readonly(!on);
        if meta.is_dir() {
            open.extend(children(&path));
        }
        fs::set_permissions(&path, rights)?;
    }
    Ok(())
}

fn remove(store: &Store, cache: &Cache, folder: &Path, actor: &Actor, reason: &str) -> Result<(), Refusal> {
    let name = folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let failed = |e: std::io::Error| degraded(&cache.root, e);
    let trash = cache.root.join(TRASH);
    let gone = if folder.parent() == Some(trash.as_path()) {
        folder.to_path_buf()
    } else {
        let gone = trash.join(format!("{name}.{}", unique()));
        fs::rename(folder, &gone).map_err(failed)?;
        gone
    };
    set_write(&gone, true).map_err(failed)?;
    let removal = reclaim::remove_folder(&gone).map_err(failed)?;
    let detail = json!({"path": folder.to_string_lossy(), "files": removal.files, "bytes": removal.logical_bytes, "left": removal.left});
    audit::append(store, None, actor, "removed", reason, detail).map_err(failed)
}

fn unique() -> String {
    format!("{}.{}", std::process::id(), Utc::now().timestamp_nanos_opt().unwrap_or_default())
}

fn leftovers(cache: &Cache) -> Vec<PathBuf> {
    [STAGING, TRASH].iter().flat_map(|part| children(&cache.root.join(part))).filter(|path| plain_folder(path).is_ok()).collect()
}

fn sweep_leftovers(store: &Store, cache: &Cache, key: &Key, actor: &Actor) -> Result<(), Refusal> {
    if !actor.may_remove() {
        return Ok(());
    }
    for folder in leftovers(cache).into_iter().filter(|path| made_by_bee(path)) {
        let name = folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let owner = name.rsplitn(3, '.').last().unwrap_or_default();
        let in_staging = folder.parent().is_some_and(|p| p.ends_with(STAGING));
        let free = shared::lock(&cache.build_lock(owner), true);
        if !in_staging || owner == key.as_str() || free.is_ok() {
            remove(store, cache, &folder, actor, "a stopped build")?;
        }
    }
    Ok(())
}

struct Incoming {
    size: u64,
    not_on_disk: u64,
    check_only: bool,
}

impl Incoming {
    const HELD: Incoming = Incoming { size: 0, not_on_disk: 0, check_only: false };
}

fn make_room(store: &Store, cache: &Cache, key: &Key, incoming: Incoming, actor: &Actor, owner_command: &str) -> Result<(), Refusal> {
    let limits = limits_of(store);
    let project = id_of(&store.repository);
    let found = entries(cache, &project);
    let held = found.iter().find(|e| e.key == key.as_str());
    if held.is_some_and(|e| e.mine) {
        return Ok(());
    }
    let mine: u64 = found.iter().filter(|e| e.mine).map(|e| e.charge).sum();
    let adds = match held {
        Some(entry) => entry.charge,
        None => incoming.size,
    };
    let on_disk = measure(&cache.root, &mut HashSet::new()).charge;
    let machine = if held.is_some() { 0 } else { on_disk + incoming.not_on_disk };
    let demand = Demand { machine, project: mine + adds };
    let too_big = |why: &str| {
        Refusal::new(
            "storage_limit",
            format!(
                "`{}` does not fit: the project would hold {} of {} bytes and the cache {} of {} bytes; {why}",
                key.as_str(),
                demand.project,
                limits.project_cache_bytes,
                demand.machine,
                limits.machine_cache_bytes,
            ),
        )
    };
    let in_use = found.iter().filter(|e| !e.users.is_empty()).count();
    let Some(chosen) = plan(&found, key.as_str(), demand, &limits) else {
        let stopped = leftovers(cache).len();
        return Err(too_big(&format!("the free entries are not enough; {in_use} entries have a live user; {stopped} folders of stopped builds wait in the cache")));
    };
    if chosen.is_empty() {
        return Ok(());
    }
    if !actor.may_remove() {
        let names: Vec<&str> = chosen.iter().map(|e| e.key.as_str()).collect();
        let why = format!("waits_for_owner: bee may not remove here; the least recently used free entries go first: {}; a person can run: {owner_command}", names.join(", "));
        let detail = json!({"key": key.as_str(), "would_remove": names, "command": owner_command});
        audit::append(store, None, actor, "refused", "waits_for_owner", detail).map_err(|e| degraded(&cache.root, e))?;
        return Err(too_big(&why));
    }
    if incoming.check_only {
        return Ok(());
    }
    for entry in chosen {
        remove(store, cache, &entry.path, actor, "least recently used")?;
    }
    Ok(())
}

fn inside(root: &Path, link: &Path, target: &Path) -> bool {
    let mut depth = strip_root_lexical(link, root).map_or(0, |rel| rel.components().count().saturating_sub(1));
    for part in target.components() {
        match part {
            Component::ParentDir => match depth.checked_sub(1) {
                Some(less) => depth = less,
                None => return false,
            },
            Component::Normal(_) => depth += 1,
            _ => {}
        }
    }
    true
}

fn copy_tree(from: &Path, to: &Path, never_into: &[&Path]) -> Result<(), Refusal> {
    let mut open = vec![from.to_path_buf()];
    while let Some(path) = open.pop() {
        let unreadable = |e: std::io::Error| Refusal::new("unreadable", format!("bee cannot copy {}: {e}", path.display()));
        let target = to.join(strip_root_lexical(&path, from).unwrap_or(Path::new("")));
        let meta = fs::symlink_metadata(&path).map_err(unreadable)?;
        if meta.is_dir() {
            if path != from {
                fs::create_dir(&target).map_err(unreadable)?;
            }
            for entry in fs::read_dir(&path).map_err(unreadable)? {
                open.push(entry.map_err(unreadable)?.path());
            }
        } else if meta.is_symlink() {
            let points = fs::read_link(&path).map_err(unreadable)?;
            check_link(from, &path, &points, never_into)?;
            make_link(&points, &target).map_err(unreadable)?;
        } else if meta.is_file() {
            fs::copy(&path, &target).map_err(unreadable)?;
        } else {
            return Err(Refusal::new("bad_content", format!("{} is not a file, a folder or a link", path.display())));
        }
    }
    Ok(())
}

fn check_link(top: &Path, link: &Path, points: &Path, never_into: &[&Path]) -> Result<(), Refusal> {
    let leaves = if points.is_absolute() { never_into.iter().any(|dir| points.starts_with(dir)) } else { !inside(top, link, points) };
    if leaves {
        return Err(Refusal::new("bad_content", format!("the link {} leads out of the entry, to {}", link.display(), points.display())));
    }
    Ok(())
}

#[cfg(unix)]
fn make_link(points: &Path, at: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(points, at)
}

#[cfg(windows)]
fn make_link(points: &Path, at: &Path) -> std::io::Result<()> {
    std::os::windows::fs::symlink_file(points, at)
}

fn check_links(tree: &Path, never_into: &[&Path]) -> Result<(), Refusal> {
    let mut open = vec![tree.to_path_buf()];
    while let Some(path) = open.pop() {
        if let Ok(points) = fs::read_link(&path) {
            check_link(tree, &path, &points, never_into)?;
        } else if plain_folder(&path).is_ok() {
            open.extend(children(&path));
        }
    }
    Ok(())
}

struct Run {
    dir: PathBuf,
}

fn current_run(store: &Store) -> Result<Option<Run>, Refusal> {
    let Some(data) = std::env::var_os("BEE_RUN_DIR").map(PathBuf::from) else { return Ok(None) };
    let none = || Refusal::new("no_run", format!("BEE_RUN_DIR={} is not data/ of a live run of this repository", data.display()));
    let dir = data.parent().filter(|_| data.ends_with(DATA)).ok_or_else(none)?;
    let checkout = dir.ancestors().nth(4).ok_or_else(none)?;
    Record::read(store, checkout, dir).map_err(|_| none())?;
    match shared::lock(&dir.join(LOCK_FILE), false) {
        Err(e) if e.kind() == ErrorKind::WouldBlock => Ok(Some(Run { dir: dir.to_path_buf() })),
        _ => Err(none()),
    }
}

fn need_run(store: &Store) -> Result<Run, Refusal> {
    current_run(store)?.ok_or_else(|| {
        Refusal::new("no_run", "a user of an entry is a managed run, so call this inside `bee storage run --feature <f> -- <command>`")
    })
}

fn write_lease(entry: &Path, run: &Run, released: bool) -> std::io::Result<()> {
    let users = entry.join(USERS);
    fs::create_dir_all(&users)?;
    crate::fsutil::write_json_atomic(&users.join(format!("{}.json", id_of(&run.dir))), &json!({"run": run.dir.to_string_lossy(), "released": released}))
}

fn claim(store: &Store, cache: &Cache, key: &Key, run: Option<&Run>) -> Result<PathBuf, Refusal> {
    let entry = cache.entry(key);
    let failed = |e: std::io::Error| degraded(&cache.root, e);
    let projects = entry.join(PROJECTS);
    fs::create_dir_all(&projects).map_err(failed)?;
    fs::write(projects.join(id_of(&store.repository)), store.repository.to_string_lossy().as_bytes()).map_err(failed)?;
    fs::write(entry.join(USED), stamp(Utc::now())).map_err(failed)?;
    if let Some(run) = run {
        write_lease(&entry, run, false).map_err(failed)?;
    }
    Ok(entry.join(TREE))
}

fn published(cache: &Cache, key: &Key) -> Result<bool, Refusal> {
    let entry = cache.entry(key);
    if fs::symlink_metadata(&entry).is_err() {
        return Ok(false);
    }
    if plain_folder(&entry).is_err() || !made_by_bee(&entry) {
        return Err(Refusal::new("not_owner", format!("{} was not made by bee; bee does not use or change it", entry.display())));
    }
    Ok(true)
}

fn build(key: &Key, staging: &Path, argv: &[OsString], output_to_stderr: bool, limit: u64) -> Result<(), Refusal> {
    let tree = staging.join(TREE);
    let not_run = |e: std::io::Error| Refusal::new("build_failed", format!("bee cannot run {}: {e}", argv[0].to_string_lossy()));
    let no_entry = |why: String| Refusal::new("build_failed", format!("the build of `{}` {why}; bee made no entry", key.as_str()));
    let mut command = Command::new(&argv[0]);
    command.args(&argv[1..]).env(BUILD_DIR_VAR, &tree).stdin(Stdio::null());
    if output_to_stderr {
        command.stdout(std::io::stderr());
    }
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let _signals = shared::Signals::watch();
    let mut child = command.spawn().map_err(not_run)?;
    let mut pace = shared::Pace::new();
    let (ran, stopped) = shared::wait_or_stop(&mut child, || {
        if shared::interrupted() {
            return Some(no_entry("was stopped by a signal".to_string()));
        }
        if !pace.due() {
            return None;
        }
        let began = Instant::now();
        let size = measure(staging, &mut HashSet::new()).charge;
        pace.ran(began);
        (size > limit).then(|| Refusal::new("storage_limit", format!("`{}` passed {limit} bytes, the limit of the cache, while bee built it; bee stopped the build and made no entry", key.as_str())))
    })
    .map_err(not_run)?;
    shared::kill_group(child.id());
    match stopped {
        Some(why) => Err(why),
        None if !ran.success() => Err(no_entry(format!("ended with {ran}"))),
        None => Ok(()),
    }
}

fn fill(cache: &Cache, key: &Key, staging: &Path, source: &Source, output_to_stderr: bool, limit: u64) -> Result<(), Refusal> {
    let tree = staging.join(TREE);
    let failed = |e: std::io::Error| degraded(&cache.root, e);
    match source {
        Source::Folder(from) => copy_tree(from, &tree, &[&cache.root, from])?,
        Source::Build(argv) => {
            build(key, staging, argv, output_to_stderr, limit)?;
            check_links(&tree, &[&cache.root])?;
        }
    }
    set_write(&tree, false).map_err(failed)
}

pub(crate) fn put(store: &Store, key: &Key, source: &Source, output_to_stderr: bool, owner_command: &str) -> Result<Value, Refusal> {
    let cache = Cache::open()?;
    let actor = Actor::current();
    let run = current_run(store)?;
    let _build = cache.lock(&cache.build_lock(key.as_str()))?;
    let failed = |e: std::io::Error| degraded(&cache.root, e);
    let answer = |tree: PathBuf, built: bool| json!({"key": key.as_str(), "path": tree.to_string_lossy(), "built": built});
    {
        let _store = cache.lock(&cache.root.join(STORE_LOCK))?;
        sweep_leftovers(store, &cache, key, &actor)?;
        if published(&cache, key)? {
            make_room(store, &cache, key, Incoming::HELD, &actor, owner_command)?;
            return Ok(answer(claim(store, &cache, key, run.as_ref())?, false));
        }
        if let Source::Folder(from) = source {
            plain_folder(from)?;
            check_links(from, &[&cache.root, from])?;
            if cache.root.starts_with(from) || from.starts_with(&cache.root) {
                return Err(Refusal::new("bad_content", format!("{} holds the cache or is inside it", from.display())));
            }
            let size = measure(from, &mut HashSet::new()).charge;
            make_room(store, &cache, key, Incoming { size, not_on_disk: size, check_only: true }, &actor, owner_command)?;
        }
    }
    let staging = cache.root.join(STAGING).join(format!("{}.{}", key.as_str(), unique()));
    fs::create_dir(&staging).map_err(failed)?;
    crate::fsutil::write_json_atomic(&staging.join(MARKER), &json!({"schema": SCHEMA, "key": key.as_str()})).map_err(failed)?;
    fs::create_dir(staging.join(TREE)).map_err(failed)?;
    let limits = limits_of(store);
    let limit = limits.project_cache_bytes.min(limits.machine_cache_bytes);
    let filled = fill(&cache, key, &staging, source, output_to_stderr, limit);
    let _store = cache.lock(&cache.root.join(STORE_LOCK))?;
    let room = filled.and_then(|()| {
        let size = measure(&staging, &mut HashSet::new()).charge;
        if size > limit {
            return Err(Refusal::new("storage_limit", format!("`{}` has {size} bytes, more than the whole limit of the cache", key.as_str())));
        }
        make_room(store, &cache, key, Incoming { size, not_on_disk: 0, check_only: false }, &actor, owner_command)
    });
    if let Err(why) = room {
        if actor.may_remove() {
            remove(store, &cache, &staging, &actor, "a refused build")?;
        }
        return Err(why);
    }
    fs::rename(&staging, cache.entry(key)).map_err(failed)?;
    Ok(answer(claim(store, &cache, key, run.as_ref())?, true))
}

pub(crate) fn path(store: &Store, key: &Key, copy: Option<&KeepPath>, owner_command: &str) -> Result<Value, Refusal> {
    let run = need_run(store)?;
    let cache = Cache::open()?;
    let tree = {
        let _store = cache.lock(&cache.root.join(STORE_LOCK))?;
        if !published(&cache, key)? {
            return Err(Refusal::new("missing", format!("the cache has no `{}`; make it with `bee storage cache put`", key.as_str())));
        }
        make_room(store, &cache, key, Incoming::HELD, &Actor::current(), owner_command)?;
        claim(store, &cache, key, Some(&run))?
    };
    let given = match copy {
        Some(name) => copy_into(&run, &tree, name)?,
        None => tree,
    };
    Ok(json!({"key": key.as_str(), "path": given.to_string_lossy(), "held_by": run.dir.to_string_lossy(), "copy": copy.is_some()}))
}

fn copy_into(run: &Run, tree: &Path, name: &KeepPath) -> Result<PathBuf, Refusal> {
    let data = run.dir.join(DATA);
    let failed = |e: std::io::Error| Refusal::new("degraded", format!("bee cannot copy into {}: {e}", data.display()));
    let parts: Vec<&str> = name.as_str().split('/').collect();
    let mut parent = data.clone();
    for part in &parts[..parts.len() - 1] {
        parent.push(part);
        match fs::create_dir(&parent) {
            Err(e) if e.kind() != ErrorKind::AlreadyExists => return Err(failed(e)),
            _ => plain_folder(&parent)?,
        }
    }
    let target = data.join(name.as_str());
    if fs::symlink_metadata(&target).is_ok() {
        return Err(Refusal::new("exists", format!("{} is there already; give each case its own name", target.display())));
    }
    let staged = data.join(format!(".bee-copy.{}", unique()));
    fs::create_dir(&staged).map_err(failed)?;
    copy_tree(tree, &staged, &[])?;
    set_write(&staged, true).map_err(failed)?;
    fs::rename(&staged, &target).map_err(failed)?;
    Ok(target)
}

pub(crate) fn release(store: &Store, key: &Key) -> Result<Value, Refusal> {
    let run = need_run(store)?;
    let cache = Cache::open()?;
    let _store = cache.lock(&cache.root.join(STORE_LOCK))?;
    let entry = cache.entry(key);
    let held = entry.join(USERS).join(format!("{}.json", id_of(&run.dir))).exists();
    if held {
        write_lease(&entry, &run, true).map_err(|e| degraded(&cache.root, e))?;
    }
    Ok(json!({"key": key.as_str(), "released": held}))
}

pub(crate) fn list(store: &Store) -> Result<Value, Refusal> {
    let cache = Cache::open()?;
    let _store = cache.lock(&cache.root.join(STORE_LOCK))?;
    let found = entries(&cache, &id_of(&store.repository));
    let limits = limits_of(store);
    let total = measure(&cache.root, &mut HashSet::new());
    Ok(json!({
        "cache_dir": cache.root.to_string_lossy(),
        "charge": total.charge,
        "incomplete": !total.unreadable.is_empty(),
        "limit": limits.machine_cache_bytes,
        "project_charge": found.iter().filter(|e| e.mine).map(|e| e.charge).sum::<u64>(),
        "project_limit": limits.project_cache_bytes,
        "stopped_builds": leftovers(&cache).iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>(),
        "entries": found.iter().map(|e| json!({
            "key": e.key,
            "path": e.path.join(TREE).to_string_lossy(),
            "charge": e.charge,
            "used": e.used,
            "users": e.users,
            "mine": e.mine,
            "projects": e.projects,
        })).collect::<Vec<_>>(),
    }))
}
