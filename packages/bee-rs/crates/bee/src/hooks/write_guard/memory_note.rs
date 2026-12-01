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

pub(crate) fn unhomed_memory_notes(home: &Path, since: SystemTime) -> Vec<String> {
    let mut found = Vec::new();
    let Ok(projects) = std::fs::read_dir(home.join(".claude").join("projects")) else {
        return found;
    };
    for project in projects.flatten() {
        let Ok(notes) = std::fs::read_dir(project.path().join("memory")) else {
            continue;
        };
        for note in notes.flatten() {
            if note.file_name() == "MEMORY.md" {
                continue;
            }
            let Ok(meta) = std::fs::metadata(note.path()) else {
                continue;
            };
            if !meta.is_file() || !meta.modified().is_ok_and(|m| m >= since) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(note.path()) else {
                continue;
            };
            if lacks_home_line(&text) {
                found.push(note.path().to_string_lossy().into_owned());
            }
        }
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
