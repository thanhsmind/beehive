use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

const HELD_WAIT: Duration = Duration::from_secs(2);
const HELD_POLL: Duration = Duration::from_millis(2);
const SETTLE: Duration = Duration::from_millis(2);
const RECORD: &str = ".swap";
const BLIND: &str = "this system cannot swap two files in one step or cannot tell if another program has a map file open: a line that a program writes to the old file after bee looked at it is lost";

pub(crate) enum Put {
    Written,
    Moved,
    Failed(String),
}

enum Seen {
    Closed(Vec<u8>),
    Blind(Vec<u8>),
    Held,
}

fn note(limits: &mut Vec<String>) {
    if !limits.iter().any(|l| l == BLIND) {
        limits.push(BLIND.to_string());
    }
}

pub(crate) fn unopened(path: &Path) -> bool {
    let Ok(file) = File::open(path) else { return false };
    let taken = matches!(sys::lease(&file), sys::Lease::Taken);
    if taken {
        sys::free(&file);
    }
    taken
}

pub(crate) fn present(path: &Path) -> std::io::Result<Option<Vec<u8>>> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn contents(file: &mut File) -> std::io::Result<Vec<u8>> {
    let mut out = Vec::new();
    file.seek(SeekFrom::Start(0))?;
    file.read_to_end(&mut out)?;
    Ok(out)
}

#[cfg(any(target_os = "linux", target_os = "android"))]
mod sys {
    use std::fs::File;
    use std::os::fd::AsRawFd;

    const F_SETSIG: libc::c_int = 10;

    pub(super) enum Lease {
        Taken,
        Busy,
        None,
    }

    pub(super) fn lease(file: &File) -> Lease {
        let fd = file.as_raw_fd();
        // SAFETY: fcntl takes a descriptor that `file` owns and plain integers.
        let quiet = unsafe { libc::fcntl(fd, F_SETSIG, libc::SIGURG) };
        if quiet != 0 {
            return Lease::None;
        }
        // SAFETY: fcntl takes a descriptor that `file` owns and plain integers.
        if unsafe { libc::fcntl(fd, libc::F_SETLEASE, libc::F_WRLCK) } == 0 {
            return Lease::Taken;
        }
        match std::io::Error::last_os_error().raw_os_error() {
            Some(libc::EAGAIN) => Lease::Busy,
            _ => Lease::None,
        }
    }

    pub(super) fn unbroken(file: &File) -> bool {
        // SAFETY: fcntl takes a descriptor that `file` owns and plain integers.
        unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETLEASE) == libc::F_WRLCK }
    }

    pub(super) fn free(file: &File) {
        // SAFETY: fcntl takes a descriptor that `file` owns and plain integers.
        unsafe { libc::fcntl(file.as_raw_fd(), libc::F_SETLEASE, libc::F_UNLCK) };
    }
}

#[cfg(not(any(target_os = "linux", target_os = "android")))]
mod sys {
    use std::fs::File;

    #[allow(dead_code)]
    pub(super) enum Lease {
        Taken,
        Busy,
        None,
    }

    pub(super) fn lease(_: &File) -> Lease {
        Lease::None
    }

    pub(super) fn unbroken(_: &File) -> bool {
        true
    }

    pub(super) fn free(_: &File) {}
}

#[derive(Clone, Copy)]
enum Way {
    Swap,
    New,
}

#[cfg(any(target_os = "linux", target_os = "android", target_vendor = "apple"))]
fn renamed(from: &Path, to: &Path, way: Way) -> std::io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    let text = |p: &Path| std::ffi::CString::new(p.as_os_str().as_bytes()).map_err(std::io::Error::other);
    let (from, to) = (text(from)?, text(to)?);
    #[cfg(target_vendor = "apple")]
    let done = {
        let flag = match way {
            Way::Swap => libc::RENAME_SWAP,
            Way::New => libc::RENAME_EXCL,
        };
        // SAFETY: both pointers are C strings that live until the call returns.
        unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), flag) }
    };
    #[cfg(not(target_vendor = "apple"))]
    let done = {
        let flag = match way {
            Way::Swap => libc::RENAME_EXCHANGE,
            Way::New => libc::RENAME_NOREPLACE,
        };
        #[cfg(target_env = "gnu")]
        // SAFETY: both pointers are C strings that live until the call returns.
        let done = unsafe { libc::renameat2(libc::AT_FDCWD, from.as_ptr(), libc::AT_FDCWD, to.as_ptr(), flag) };
        #[cfg(not(target_env = "gnu"))]
        // SAFETY: both pointers are C strings that live until the call returns.
        let done = unsafe { libc::syscall(libc::SYS_renameat2, libc::AT_FDCWD, from.as_ptr(), libc::AT_FDCWD, to.as_ptr(), flag) };
        done
    };
    if done == 0 {
        return Ok(());
    }
    let error = std::io::Error::last_os_error();
    match error.raw_os_error() {
        Some(libc::ENOSYS | libc::EINVAL | libc::ENOTSUP) => Err(std::io::ErrorKind::Unsupported.into()),
        _ => Err(error),
    }
}

#[cfg(not(any(target_os = "linux", target_os = "android", target_vendor = "apple")))]
fn renamed(_: &Path, _: &Path, _: Way) -> std::io::Result<()> {
    Err(std::io::ErrorKind::Unsupported.into())
}

fn create(from: &Path, to: &Path) -> std::io::Result<()> {
    match renamed(from, to, Way::New) {
        Err(e) if e.kind() == std::io::ErrorKind::Unsupported => {
            if std::fs::symlink_metadata(to).is_ok() {
                return Err(std::io::ErrorKind::AlreadyExists.into());
            }
            std::fs::rename(from, to)
        }
        other => other,
    }
}

#[cfg(unix)]
fn ident(file: &std::fs::Metadata) -> u64 {
    std::os::unix::fs::MetadataExt::ino(file)
}

#[cfg(not(unix))]
fn ident(_: &std::fs::Metadata) -> u64 {
    0
}

fn look(file: &mut File, until: Instant) -> std::io::Result<Seen> {
    loop {
        match sys::lease(file) {
            sys::Lease::None => return contents(file).map(Seen::Blind),
            sys::Lease::Taken => {
                let read = contents(file);
                let whole = sys::unbroken(file);
                sys::free(file);
                if whole {
                    return read.map(Seen::Closed);
                }
            }
            sys::Lease::Busy => {}
        }
        if Instant::now() >= until {
            return Ok(Seen::Held);
        }
        std::thread::sleep(HELD_POLL);
    }
}

fn look_at(path: &Path, until: Instant) -> std::io::Result<Seen> {
    look(&mut File::open(path)?, until)
}

struct Aside {
    path: PathBuf,
    record: Option<(File, PathBuf)>,
}

impl Aside {
    fn new(tree: &Path, bytes: &[u8], like: &Path) -> std::io::Result<Aside> {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let scratch = tree.join(".bee").join("tmp");
        std::fs::create_dir_all(&scratch)?;
        loop {
            let path = scratch.join(format!("map-{}-{}.tmp", std::process::id(), COUNTER.fetch_add(1, Ordering::Relaxed)));
            if std::fs::symlink_metadata(beside(&path)).is_ok() {
                continue;
            }
            let mut file = match File::options().write(true).create_new(true).open(&path) {
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                other => other?,
            };
            let ready = file.write_all(bytes).and_then(|()| match std::fs::metadata(like) {
                Ok(meta) => file.set_permissions(meta.permissions()),
                Err(_) => Ok(()),
            });
            if let Err(e) = ready.and_then(|()| file.sync_all()) {
                let _ = std::fs::remove_file(&path);
                return Err(e);
            }
            return Ok(Aside { path, record: None });
        }
    }

    fn remember(&mut self, rel: &str, base: &[u8], ours: &[u8]) -> std::io::Result<()> {
        let at = beside(&self.path);
        let mut part = at.clone().into_os_string();
        part.push(".part");
        let part = PathBuf::from(part);
        let head = serde_json::json!({"rel": rel, "ino": ident(&std::fs::metadata(&self.path)?), "base": base.len(), "ours": ours.len()});
        let mut file = File::options().write(true).create(true).truncate(true).open(&part)?;
        let _ = file.lock();
        let mut row = format!("{head}\n").into_bytes();
        row.extend_from_slice(base);
        row.extend_from_slice(ours);
        if let Err(e) = file.write_all(&row).and_then(|()| file.sync_all()).and_then(|()| std::fs::rename(&part, &at)) {
            let _ = std::fs::remove_file(&part);
            return Err(e);
        }
        self.record = Some((file, at));
        Ok(())
    }

    fn forget(&mut self) {
        if let Some((file, at)) = self.record.take() {
            let _ = std::fs::remove_file(at);
            drop(file);
        }
    }

    fn discard(mut self) {
        let _ = std::fs::remove_file(&self.path);
        self.forget();
    }
}

fn beside(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(RECORD);
    PathBuf::from(name)
}

struct Ours {
    ino: u64,
    bytes: Vec<u8>,
}

impl Ours {
    fn of(path: &Path, bytes: &[u8]) -> std::io::Result<Ours> {
        Ok(Ours { ino: ident(&std::fs::metadata(path)?), bytes: bytes.to_vec() })
    }
}

enum Emptied {
    Same,
    Written(Vec<u8>),
}

fn empty(aside: &Aside, expected: &[u8], until: Instant) -> std::io::Result<Emptied> {
    let mut file = File::open(&aside.path)?;
    let mut removed = false;
    loop {
        match sys::lease(&file) {
            sys::Lease::Taken => {
                let read = contents(&mut file);
                let same = matches!(&read, Ok(text) if text == expected);
                if same && !removed {
                    removed = std::fs::remove_file(&aside.path).is_ok();
                }
                let whole = sys::unbroken(&file);
                sys::free(&file);
                let text = read?;
                if whole {
                    if same {
                        return Ok(Emptied::Same);
                    }
                    if removed {
                        std::fs::write(&aside.path, &text)?;
                    }
                    return Ok(Emptied::Written(text));
                }
            }
            sys::Lease::None => {
                let text = contents(&mut file)?;
                if text != expected {
                    return Ok(Emptied::Written(text));
                }
                let _ = std::fs::remove_file(&aside.path);
                return Ok(Emptied::Same);
            }
            sys::Lease::Busy => {}
        }
        if Instant::now() >= until {
            let text = contents(&mut file)?;
            if removed {
                std::fs::write(&aside.path, &text)?;
            }
            return Ok(Emptied::Written(text));
        }
        std::thread::sleep(HELD_POLL);
    }
}

fn settle(tree: &Path, rel: &str, mut aside: Aside, mut expected: Vec<u8>, ours: Ours, limits: &mut Vec<String>) -> std::io::Result<Put> {
    let mut placed = ours.bytes.clone();
    let target = tree.join(rel);
    let mut ours = Some(ours);
    let mut differed = false;
    let until = Instant::now() + HELD_WAIT;
    loop {
        std::thread::sleep(SETTLE);
        let text = match look_at(&aside.path, until)? {
            Seen::Held => return give_up(rel, &target, aside, ours),
            Seen::Closed(text) => text,
            Seen::Blind(text) => {
                note(limits);
                text
            }
        };
        let text = if text == expected {
            match empty(&aside, &expected, until)? {
                Emptied::Same => {
                    aside.forget();
                    return Ok(if differed { Put::Moved } else { Put::Written });
                }
                Emptied::Written(text) => text,
            }
        } else {
            text
        };
        differed = true;
        if Instant::now() >= until {
            return give_up(rel, &target, aside, ours);
        }
        let current = match File::open(&target) {
            Ok(mut file) => Some((ident(&file.metadata()?), look(&mut file, until)?)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(e),
        };
        let Some((ino, seen)) = current else {
            create(&aside.path, &target)?;
            aside.forget();
            return Ok(Put::Moved);
        };
        let now = match seen {
            Seen::Held => return give_up(rel, &target, aside, ours),
            Seen::Closed(now) | Seen::Blind(now) => now,
        };
        if ours.as_ref().is_some_and(|o| o.ino == ino && o.bytes == now) {
            renamed(&aside.path, &target, Way::Swap)?;
            expected = now;
            ours = None;
            continue;
        }
        let both = joined(&expected, &placed, &now, &text);
        if both == now {
            aside.discard();
            return Ok(Put::Moved);
        }
        let mut next = Aside::new(tree, &both, &target)?;
        next.remember(rel, &now, &both)?;
        placed = both.clone();
        let made = Ours::of(&next.path, &both)?;
        renamed(&next.path, &target, Way::Swap)?;
        aside.discard();
        aside = next;
        expected = now;
        ours = Some(made);
    }
}

fn give_up(rel: &str, target: &Path, aside: Aside, ours: Option<Ours>) -> std::io::Result<Put> {
    let still = ours.filter(|o| std::fs::metadata(target).is_ok_and(|m| ident(&m) == o.ino) && std::fs::read(target).is_ok_and(|now| now == o.bytes));
    let held = format!("{rel} is held open by another program, so bee did not write it");
    let kept = format!("{held}; the text that bee took from it is in {}, and the next `bee verify map --apply` merges it in", aside.path.display());
    let Some(ours) = still else {
        return Ok(Put::Failed(kept));
    };
    renamed(&aside.path, target, Way::Swap)?;
    let mut aside = aside;
    match empty(&aside, &ours.bytes, Instant::now() + HELD_WAIT)? {
        Emptied::Same => {
            aside.forget();
            Ok(Put::Failed(format!("{held}; close it there and run the command again")))
        }
        Emptied::Written(_) => Ok(Put::Failed(kept)),
    }
}

fn over_the_top(tree: &Path, rel: &str, aside: Aside, over: &[u8], bytes: &[u8], limits: &mut Vec<String>) -> std::io::Result<Put> {
    let target = tree.join(rel);
    note(limits);
    let mut held = File::open(&target)?;
    if let Err(first) = std::fs::rename(&aside.path, &target) {
        drop(held);
        std::fs::rename(&aside.path, &target).map_err(|_| first)?;
        return Ok(Put::Written);
    }
    aside.discard();
    std::thread::sleep(SETTLE);
    let text = contents(&mut held)?;
    if text == over {
        return Ok(Put::Written);
    }
    drop(held);
    let now = present(&target)?.unwrap_or_default();
    let both = joined(over, bytes, &now, &text);
    if both != now
        && let Put::Failed(why) = put(tree, rel, &both, Some(&now), limits)
    {
        return Ok(Put::Failed(why));
    }
    Ok(Put::Moved)
}

pub(crate) fn put(tree: &Path, rel: &str, bytes: &[u8], over: Option<&[u8]>, limits: &mut Vec<String>) -> Put {
    let target = tree.join(rel);
    let run = |limits: &mut Vec<String>| -> std::io::Result<Put> {
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut aside = Aside::new(tree, bytes, &target)?;
        let there = match File::open(&target) {
            Ok(mut file) => Some(look(&mut file, Instant::now() + HELD_WAIT)?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(e),
        };
        let same = match there {
            Some(Seen::Held) => {
                aside.discard();
                return Ok(Put::Failed(format!("{rel} is held open by another program, so bee did not write it; close it there and run the command again")));
            }
            Some(Seen::Closed(now)) => over == Some(now.as_slice()),
            Some(Seen::Blind(now)) => {
                note(limits);
                over == Some(now.as_slice())
            }
            None => over.is_none(),
        };
        if !same {
            aside.discard();
            return Ok(Put::Moved);
        }
        let Some(over) = over else {
            return match create(&aside.path, &target) {
                Ok(()) => Ok(Put::Written),
                Err(e) => {
                    aside.discard();
                    match e.kind() {
                        std::io::ErrorKind::AlreadyExists => Ok(Put::Moved),
                        _ => Err(e),
                    }
                }
            };
        };
        aside.remember(rel, over, bytes)?;
        let ours = Ours::of(&aside.path, bytes)?;
        match renamed(&aside.path, &target, Way::Swap) {
            Ok(()) => {
                let (from, ino) = (aside.path.clone(), ours.ino);
                settle(tree, rel, aside, over.to_vec(), ours, limits).inspect_err(|_| {
                    if std::fs::metadata(&target).is_ok_and(|m| ident(&m) == ino) && std::fs::read(&target).is_ok_and(|now| now == bytes) {
                        let _ = renamed(&from, &target, Way::Swap);
                    }
                })
            }
            Err(e) if e.kind() == std::io::ErrorKind::Unsupported => over_the_top(tree, rel, aside, over, bytes, limits),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                aside.discard();
                Ok(Put::Moved)
            }
            Err(e) => {
                aside.discard();
                Err(e)
            }
        }
    };
    run(limits).unwrap_or_else(|e| Put::Failed(format!("cannot write {rel}: {e}")))
}

pub(crate) fn take(tree: &Path, rel: &str, wrote: &[u8]) -> Result<(), String> {
    let target = tree.join(rel);
    let run = || -> std::io::Result<bool> {
        let mut aside = Aside::new(tree, wrote, &target)?;
        aside.remember(rel, wrote, wrote)?;
        if let Err(e) = std::fs::rename(&target, &aside.path) {
            aside.discard();
            return if e.kind() == std::io::ErrorKind::NotFound { Ok(true) } else { Err(e) };
        }
        std::thread::sleep(SETTLE);
        match empty(&aside, wrote, Instant::now() + HELD_WAIT)? {
            Emptied::Same => {
                aside.forget();
                Ok(true)
            }
            Emptied::Written(_) => {
                create(&aside.path, &target)?;
                aside.forget();
                Ok(false)
            }
        }
    };
    match run() {
        Ok(true) => Ok(()),
        Ok(false) => Err(format!("{rel} changed while it was put back")),
        Err(e) => Err(e.to_string()),
    }
}

struct Left {
    rel: String,
    ino: u64,
    base: Vec<u8>,
    ours: Vec<u8>,
}

fn left(row: &[u8]) -> Option<Left> {
    let end = row.iter().position(|b| *b == b'\n')?;
    let head: serde_json::Value = serde_json::from_slice(&row[..end]).ok()?;
    let rel = head["rel"].as_str()?.to_string();
    let (base, ours) = (usize::try_from(head["base"].as_u64()?).ok()?, usize::try_from(head["ours"].as_u64()?).ok()?);
    let body = &row[end + 1..];
    let plain = Path::new(&rel).components().all(|part| matches!(part, Component::Normal(_)));
    (plain && base.checked_add(ours) == Some(body.len())).then(|| Left { ino: head["ino"].as_u64().unwrap_or(0), base: body[..base].to_vec(), ours: body[base..].to_vec(), rel })
}

pub(super) fn recover(tree: &Path, linked: &dyn Fn(&str) -> bool) -> Result<(), String> {
    let scratch = tree.join(".bee").join("tmp");
    let mut records: Vec<PathBuf> = std::fs::read_dir(&scratch)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("map-") && n.ends_with(RECORD)))
        .collect();
    records.sort();
    for at in records {
        let path = at.with_extension("");
        let failed = |e: std::io::Error| format!("cannot complete the write that {} holds: {e}", path.display());
        let Ok(mut record) = File::options().read(true).write(true).open(&at) else { continue };
        if record.try_lock().is_err() {
            continue;
        }
        let row = contents(&mut record).map_err(failed)?;
        let aside = Aside { path: path.clone(), record: Some((record, at.clone())) };
        let found = left(&row).filter(|_| std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_file()));
        let Some(found) = found else {
            let mut aside = aside;
            aside.forget();
            continue;
        };
        if linked(&found.rel) {
            return Err(format!("{} leads through a link; the text that bee took from it is in {}", found.rel, path.display()));
        }
        let ino = ident(&std::fs::metadata(&path).map_err(failed)?);
        let text = match look_at(&path, Instant::now() + HELD_WAIT).map_err(failed)? {
            Seen::Held => return Err(format!("{} is held open by another program; it has the text of {}", path.display(), found.rel)),
            Seen::Closed(text) | Seen::Blind(text) => text,
        };
        if text != found.base && text != found.ours {
            let target = tree.join(&found.rel);
            let now = present(&target).map_err(failed)?;
            let base = if ino == found.ino { &found.ours } else { &found.base };
            let both = now.as_deref().map_or_else(|| text.clone(), |now| merge(base, now, &text));
            if now.as_ref() != Some(&both) {
                match put(tree, &found.rel, &both, now.as_deref(), &mut Vec::new()) {
                    Put::Written => {}
                    Put::Moved => return Err(format!("{} changed while bee completed a write; run it again", found.rel)),
                    Put::Failed(why) => return Err(why),
                }
            }
        }
        aside.discard();
    }
    Ok(())
}

fn key(line: &[u8]) -> &[u8] {
    let line = line.strip_suffix(b"\n").unwrap_or(line);
    line.strip_suffix(b"\r").unwrap_or(line)
}

fn lines(text: &[u8]) -> Vec<&[u8]> {
    text.split_inclusive(|b| *b == b'\n').collect()
}

struct Edits<'a> {
    kept: Vec<bool>,
    added: Vec<Vec<&'a [u8]>>,
}

fn edits<'a>(base: &[&[u8]], side: &[&'a [u8]]) -> Edits<'a> {
    let same = |a: &&[u8], b: &&[u8]| key(a) == key(b);
    let head = base.iter().zip(side).take_while(|(a, b)| same(a, b)).count();
    let tail = base[head..].iter().rev().zip(side[head..].iter().rev()).take_while(|(a, b)| same(a, b)).count();
    let (rows, cols) = (base.len() - head - tail, side.len() - head - tail);
    let mut long = vec![0u32; (rows + 1) * (cols + 1)];
    let at = |i: usize, j: usize| i * (cols + 1) + j;
    for i in (0..rows).rev() {
        for j in (0..cols).rev() {
            long[at(i, j)] = if same(&base[head + i], &side[head + j]) { long[at(i + 1, j + 1)] + 1 } else { long[at(i + 1, j)].max(long[at(i, j + 1)]) };
        }
    }
    let mut out = Edits { kept: vec![false; base.len()], added: vec![Vec::new(); base.len() + 1] };
    out.kept[..head].fill(true);
    out.kept[base.len() - tail..].fill(true);
    let (mut i, mut j) = (0, 0);
    while i < rows || j < cols {
        if i < rows && j < cols && same(&base[head + i], &side[head + j]) {
            out.kept[head + i] = true;
            i += 1;
            j += 1;
        } else if j < cols && (i == rows || long[at(i, j + 1)] >= long[at(i + 1, j)]) {
            out.added[head + i].push(side[head + j]);
            j += 1;
        } else {
            i += 1;
        }
    }
    out
}

fn both_added<'a>(first: &[&'a [u8]], second: &[&'a [u8]]) -> Vec<&'a [u8]> {
    let mut spare: HashMap<&[u8], usize> = HashMap::new();
    for row in first {
        *spare.entry(key(row)).or_insert(0) += 1;
    }
    let mut out = first.to_vec();
    for row in second {
        match spare.get_mut(key(row)) {
            Some(left) if *left > 0 => *left -= 1,
            _ => out.push(row),
        }
    }
    out
}

fn merge(base: &[u8], first: &[u8], second: &[u8]) -> Vec<u8> {
    if first == base || first == second {
        return second.to_vec();
    }
    if second == base {
        return first.to_vec();
    }
    let base = lines(base);
    let (a, b) = (edits(&base, &lines(first)), edits(&base, &lines(second)));
    let mut out: Vec<&[u8]> = Vec::new();
    for gap in 0..=base.len() {
        out.extend(both_added(&a.added[gap], &b.added[gap]));
        if gap < base.len() && a.kept[gap] && b.kept[gap] {
            out.push(base[gap]);
        }
    }
    let mut text = Vec::new();
    for row in out {
        if !text.is_empty() && !text.ends_with(b"\n") {
            text.push(b'\n');
        }
        text.extend_from_slice(row);
    }
    text
}

fn joined(over: &[u8], put_there: &[u8], now: &[u8], taken: &[u8]) -> Vec<u8> {
    merge(over, taken, &merge(put_there, over, now))
}
