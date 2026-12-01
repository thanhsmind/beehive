use super::*;
use serde_json::{Map, Value};
use std::collections::HashSet;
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

fn memory_note_refusal(target: &str) -> String {
    format!(
        "bee memory guard denied this write: {target} is a memory note with no Home: line. \
Every memory note holds only a pointer with a Home: line naming where the rule lives; \
a rule about how agents work does not live in private memory. \
FIX: send a correction that fits every project to the beehive leader through waggledance; \
put one that fits only this project in the project's own LEADER.md through the bee chain; \
then keep only a pointer in this note, with a line starting Home: that names where it went."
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
        return Ok(Some(memory_note_refusal(&resolved)));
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

fn touch_of(path: &Path) -> Option<SystemTime> {
    let link = std::fs::symlink_metadata(path).ok().and_then(|m| latest_touch(&m));
    let target = std::fs::metadata(path).ok().and_then(|m| latest_touch(&m));
    link.max(target)
}

fn collect_unhomed(
    dir: &Path,
    relative: &mut Vec<String>,
    since: SystemTime,
    carried: Option<SystemTime>,
    visited: &mut HashSet<PathBuf>,
    found: &mut Vec<String>,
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
            let below = carried.max(touch_of(&path));
            collect_unhomed(&path, relative, since, below, visited, found);
        } else if meta.is_file() {
            let segments: Vec<&str> = relative.iter().map(String::as_str).collect();
            if is_note_relative(&segments)
                && carried.max(touch_of(&path)).is_some_and(|t| t >= since)
                && note_is_unhomed(&path)
            {
                found.push(path.to_string_lossy().into_owned());
            }
        }
        relative.pop();
    }
}

fn note_is_unhomed(path: &Path) -> bool {
    std::fs::read(path).is_ok_and(|bytes| lacks_home_line(&String::from_utf8_lossy(&bytes)))
}

#[cfg(test)]
pub(crate) fn unhomed_memory_notes(home: &Path, since: SystemTime) -> Vec<String> {
    unhomed_memory_notes_listed(home, since, &[])
}

pub(crate) fn unhomed_memory_notes_listed(home: &Path, since: SystemTime, listed: &[String]) -> Vec<String> {
    let mut found = Vec::new();
    if let Ok(projects) = std::fs::read_dir(home.join(".claude").join("projects")) {
        for project in projects.flatten() {
            collect_unhomed(
                &project.path().join("memory"),
                &mut Vec::new(),
                since,
                None,
                &mut HashSet::new(),
                &mut found,
            );
        }
    }
    for note in listed {
        let path = Path::new(note);
        if path.is_file() && note_is_unhomed(path) {
            found.push(note.clone());
        }
    }
    found.sort();
    found.dedup();
    found
}

pub(crate) fn unhomed_memory_notes_reason(paths: &[String]) -> String {
    format!(
        "bee memory guard: these memory notes hold no Home: line: {}. \
Every memory note holds only a pointer with a Home: line naming where the rule lives. \
FIX: rewrite each note with the Write tool so it holds only a pointer with a Home: line naming where the rule lives \
(the beehive leader through waggledance, or this project's LEADER.md through the bee chain), or delete it.",
        paths.join(", ")
    )
}
