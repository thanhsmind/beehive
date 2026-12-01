use super::*;
use serde_json::{Map, Value};
use std::path::Path;
use std::time::SystemTime;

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
    Ok(segments.len() >= 3 && segments[1] == "memory" && segments[segments.len() - 1] != "MEMORY.md")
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

fn changed_since(path: &Path, since: SystemTime) -> bool {
    let link = std::fs::symlink_metadata(path).and_then(|m| m.modified());
    let target = std::fs::metadata(path).and_then(|m| m.modified());
    link.is_ok_and(|m| m >= since) || target.is_ok_and(|m| m >= since)
}

fn collect_unhomed(dir: &Path, top: bool, since: SystemTime, found: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            collect_unhomed(&path, false, since, found);
            continue;
        }
        if top && entry.file_name() == "MEMORY.md" {
            continue;
        }
        if !changed_since(&path, since) {
            continue;
        }
        if !std::fs::metadata(&path).is_ok_and(|m| m.is_file()) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        if lacks_home_line(&text) {
            found.push(path.to_string_lossy().into_owned());
        }
    }
}

pub(crate) fn unhomed_memory_notes(home: &Path, since: SystemTime) -> Vec<String> {
    let mut found = Vec::new();
    let Ok(projects) = std::fs::read_dir(home.join(".claude").join("projects")) else {
        return found;
    };
    for project in projects.flatten() {
        collect_unhomed(&project.path().join("memory"), true, since, &mut found);
    }
    found.sort();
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
