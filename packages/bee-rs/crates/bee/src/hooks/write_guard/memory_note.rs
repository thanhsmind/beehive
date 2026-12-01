use super::*;
use serde_json::{Map, Value};
use std::path::Path;

fn is_feedback_note(text: &str) -> bool {
    text.lines().any(|line| {
        let Some(rest) = line.trim().strip_prefix("type:") else {
            return false;
        };
        rest.trim().trim_matches(|c| c == '"' || c == '\'') == "feedback"
    })
}

fn has_home_line(text: &str) -> bool {
    text.lines().any(|line| line.trim_start().starts_with("Home:"))
}

pub(crate) fn lacks_home_line(text: &str) -> bool {
    is_feedback_note(text) && !has_home_line(text)
}

fn memory_note_refusal(target: &str) -> String {
    format!(
        "bee memory guard denied this write: {target} is a feedback memory note with no Home: line. \
Owner feedback about how agents work does not live in private memory. \
FIX: send a correction that fits every project to the beehive leader through waggledance; \
put one that fits only this project in the project's own LEADER.md through the bee chain; \
then keep only a pointer in this note, with a line starting Home: that names where the correction went."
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
