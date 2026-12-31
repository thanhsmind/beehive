use super::*;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn is_note_relative(relative: &[&str]) -> bool {
    match relative {
        [] => false,
        [only] => *only != "MEMORY.md",
        _ => true,
    }
}

fn has_home_line(text: &str) -> bool {
    text.lines().any(|line| line.trim_start().starts_with("Home:"))
}

pub(crate) fn lacks_home_line(text: &str) -> bool {
    !has_home_line(text)
}

const NOTE_TEXT_CAP: usize = 600;

fn quoted_note_text(note: &str) -> String {
    let chars: Vec<char> = note.chars().collect();
    if crate::verbs::decisions::scanners::SECRET_PATTERNS.iter().any(|(matcher, _)| matcher(&chars)) {
        return "'<text>'".to_string();
    }
    let body = note
        .trim_start()
        .strip_prefix("---")
        .and_then(|rest| rest.split_once("\n---"))
        .map(|(_, body)| body)
        .filter(|body| !body.trim().is_empty())
        .unwrap_or(note);
    let line = body.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut: String = line
        .trim_start_matches(['-', ' '])
        .chars()
        .take(NOTE_TEXT_CAP)
        .collect();
    format!("'{}'", cut.replace('\'', r"'\''"))
}

fn send_note_fix(root: &Path, note: &str) -> String {
    if root.join("packages/bee/LEADER.md").is_file() {
        return "write the rule in this project's LEADER.md through the bee chain.".to_string();
    }
    let hash = crate::verbs::reservations::sha256_hex(note);
    format!(
        "send the rule to the beehive leader:\n\
waggledance dispatch --project beehive --leader --request-id note-{} --task {}\n\
A rule for this project only goes in this project's LEADER.md through the bee chain instead.",
        hash.get(..8).unwrap_or(&hash),
        quoted_note_text(note)
    )
}

const POINTER_STEP: &str = "Then keep only this pointer in the note:\nHome: <where>";

fn memory_note_refusal(root: &Path, target: &str, note: &str) -> String {
    format!(
        "bee memory guard denied this write: {target} is a memory note with no Home: line. \
Every memory note holds only a pointer with a Home: line naming where the rule lives; \
a rule about how agents work does not live in private memory.\n\
FIX: {}\n{POINTER_STEP}",
        send_note_fix(root, note)
    )
}

fn is_memory_note_path(home_root: &str, resolved: &str) -> R<bool> {
    let projects = format!("{home_root}{SEP}.claude{SEP}projects");
    if !is_under_root(&projects, resolved)? {
        return Ok(false);
    }
    let Some(rest) = resolved.strip_prefix(projects.as_str()) else {
        return Ok(false);
    };
    let segments: Vec<&str> = rest.split(SEP).filter(|s| !s.is_empty()).collect();
    Ok(segments.len() >= 3 && segments[1] == "memory" && is_note_relative(&segments[2..]))
}

pub(crate) fn memory_note_denial(
    harness: &HarnessRoots,
    root: &str,
    cwd: &str,
    tool_name: &str,
    tool_input: &Map<String, Value>,
    raw: &Value,
) -> R<Option<String>> {
    let Some(home_root) = &harness.home_root else {
        return Ok(None);
    };
    let Some(resolved) = resolve_target_realpath(cwd, root, raw)? else {
        return Ok(None);
    };
    if !is_memory_note_path(home_root, &resolved)? {
        return Ok(None);
    }
    let Ok((_, proposed)) = reconstruct_target_text(tool_name, tool_input, Path::new(""), &resolved)
    else {
        return Ok(None);
    };
    if lacks_home_line(&proposed) {
        return Ok(Some(memory_note_refusal(Path::new(root), &resolved, &proposed)));
    }
    Ok(None)
}

fn status_change_time(meta: &std::fs::Metadata) -> Option<SystemTime> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let secs = meta.ctime();
        let nanos = u32::try_from(meta.ctime_nsec()).unwrap_or(0);
        if secs >= 0 {
            return Some(UNIX_EPOCH + Duration::new(secs.unsigned_abs(), nanos));
        }
        None
    }
    #[cfg(not(unix))]
    {
        meta.created().ok()
    }
}

fn latest_touch(meta: &std::fs::Metadata) -> Option<SystemTime> {
    [meta.modified().ok(), status_change_time(meta)].into_iter().flatten().max()
}

pub(crate) type NoteSnapshot = BTreeMap<String, String>;

#[cfg(unix)]
fn note_stamp(_path: &Path, meta: &std::fs::Metadata) -> String {
    use std::os::unix::fs::MetadataExt;
    format!(
        "{}:{}:{}:{}.{}:{}.{}",
        meta.dev(),
        meta.ino(),
        meta.len(),
        meta.mtime(),
        meta.mtime_nsec(),
        meta.ctime(),
        meta.ctime_nsec()
    )
}

#[cfg(not(unix))]
fn note_stamp(path: &Path, meta: &std::fs::Metadata) -> String {
    let modified = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).unwrap_or_default();
    let digest = std::fs::read(path).map_or(0, |bytes| {
        bytes
            .iter()
            .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3))
    });
    format!("0:0:{}:{}:{digest:016x}", meta.len(), modified.as_nanos())
}

fn collect_notes(
    dir: &Path,
    relative: &mut Vec<String>,
    visited: &mut HashSet<PathBuf>,
    found: &mut Vec<(PathBuf, std::fs::Metadata)>,
) {
    let Ok(canonical) = std::fs::canonicalize(dir) else {
        return;
    };
    if !visited.insert(canonical) {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = std::fs::metadata(&path) else {
            continue;
        };
        relative.push(entry.file_name().to_string_lossy().into_owned());
        if meta.is_dir() {
            collect_notes(&path, relative, visited, found);
        } else if meta.is_file() {
            let segments: Vec<&str> = relative.iter().map(String::as_str).collect();
            if is_note_relative(&segments) {
                found.push((path, meta));
            }
        }
        relative.pop();
    }
}

pub(crate) fn memory_scope(roots: &[&Path]) -> Vec<String> {
    let mut keys: Vec<String> = Vec::new();
    let mut add = |path: &Path| {
        let key = crate::hooks::session_close::encode_project_dir(&path.to_string_lossy());
        if !keys.contains(&key) {
            keys.push(key);
        }
    };
    let real_path = |path: &Path| dunce::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let mut listed: HashSet<PathBuf> = HashSet::new();
    for root in roots {
        add(root);
        let real = real_path(root);
        add(&real);
        if listed.contains(&real) {
            continue;
        }
        let listing = crate::verbs::worktree::run_git(root, &["worktree", "list", "--porcelain"]);
        for line in listing.stdout.as_deref().unwrap_or_default().lines() {
            if let Some(path) = line.strip_prefix("worktree ") {
                add(Path::new(path));
                listed.insert(real_path(Path::new(path)));
            }
        }
    }
    keys
}

fn key_in_scope(key: &str, scope: &[String]) -> bool {
    scope.iter().any(|candidate| candidate == key)
}

pub(super) fn path_in_scope(home: &Path, path: &Path, scope: &[String]) -> bool {
    crate::path_identity::strip_root_lexical(path, &home.join(".claude").join("projects"))
        .filter(|rest| {
            rest.components()
                .all(|part| matches!(part, std::path::Component::Normal(_)))
        })
        .and_then(|rest| rest.components().next())
        .is_some_and(|key| key_in_scope(&key.as_os_str().to_string_lossy(), scope))
}

fn all_notes(home: &Path, scope: &[String]) -> Vec<(PathBuf, std::fs::Metadata)> {
    let mut found = Vec::new();
    if let Ok(projects) = std::fs::read_dir(home.join(".claude").join("projects")) {
        for project in projects.flatten() {
            if !key_in_scope(&project.file_name().to_string_lossy(), scope) {
                continue;
            }
            collect_notes(&project.path().join("memory"), &mut Vec::new(), &mut HashSet::new(), &mut found);
        }
    }
    found
}

pub(crate) fn memory_note_snapshot(home: &Path, scope: &[String]) -> NoteSnapshot {
    all_notes(home, scope)
        .into_iter()
        .map(|(path, meta)| (note_key(&path), note_stamp(&path, &meta)))
        .collect()
}

fn note_key(path: &Path) -> String {
    if let Some(text) = path.to_str() {
        return text.to_string();
    }
    let mut key = String::from("hex:");
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        for byte in path.as_os_str().as_bytes() {
            key.push_str(&format!("{byte:02x}"));
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        for unit in path.as_os_str().encode_wide() {
            key.push_str(&format!("{unit:04x}"));
        }
    }
    key
}

fn note_is_unhomed(path: &Path) -> bool {
    std::fs::read(path).is_ok_and(|bytes| lacks_home_line(&String::from_utf8_lossy(&bytes)))
}

fn touch_of(path: &Path, meta: &std::fs::Metadata) -> Option<SystemTime> {
    let link = std::fs::symlink_metadata(path).ok().and_then(|m| latest_touch(&m));
    link.max(latest_touch(meta))
}

fn changed_since(path: &Path, meta: &std::fs::Metadata, since: SystemTime, snapshot: Option<&NoteSnapshot>) -> bool {
    match snapshot {
        Some(snap) => snap.get(&note_key(path)) != Some(&note_stamp(path, meta)),
        None => touch_of(path, meta).is_some_and(|t| t >= since),
    }
}

pub(crate) fn unhomed_memory_notes_listed(
    home: &Path,
    since: SystemTime,
    snapshot: Option<&NoteSnapshot>,
    listed: &[String],
    scope: &[String],
) -> Vec<String> {
    let mut found: Vec<String> = all_notes(home, scope)
        .into_iter()
        .filter_map(|(path, meta)| {
            let name = path.to_string_lossy().into_owned();
            (changed_since(&path, &meta, since, snapshot) && note_is_unhomed(&path)).then_some(name)
        })
        .collect();
    for note in listed {
        let path = Path::new(note);
        if path_in_scope(home, path, scope) && path.is_file() && note_is_unhomed(path) {
            found.push(note.clone());
        }
    }
    found.sort();
    found.dedup();
    found
}

pub(crate) fn unhomed_memory_notes_reason(root: &Path, paths: &[String]) -> String {
    let fixes: Vec<String> = paths
        .iter()
        .map(|path| {
            let note = std::fs::read(path).map_or_else(|_| String::new(), |b| String::from_utf8_lossy(&b).into_owned());
            format!("{path}\nFIX: {}", send_note_fix(root, &note))
        })
        .collect();
    format!(
        "bee memory guard: these memory notes hold no Home: line: {}. \
Every memory note holds only a pointer with a Home: line naming where the rule lives.\n\n{}\n\n\
{POINTER_STEP}\nA note with nothing to keep can be deleted.",
        paths.join(", "),
        fixes.join("\n\n")
    )
}
