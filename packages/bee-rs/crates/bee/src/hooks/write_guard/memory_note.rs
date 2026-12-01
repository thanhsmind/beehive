use super::*;
use serde_json::{Map, Value};
use std::path::Path;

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

fn memory_note_shell_refusal(target: &str) -> String {
    format!(
        "bee memory guard denied this shell write: {target} is a memory note and this command leaves text the guard cannot read. \
Every memory note holds only a pointer with a Home: line naming where the rule lives. \
FIX: use the Write tool to save the whole note, with a line starting Home: that names where the rule lives \
(the beehive leader through waggledance, or this project's LEADER.md through the bee chain)."
    )
}

const SHELL_WRITERS: [&str; 18] = [
    "python", "python2", "python3", "node", "nodejs", "perl", "ruby", "php", "dd", "install", "awk",
    "gawk", "bun", "deno", "truncate", "ed", "patch", "rsync",
];

fn names_a_shell_writer(command: &str) -> bool {
    command
        .split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-')))
        .any(|word| {
            SHELL_WRITERS.contains(&word)
                || (word.starts_with("python") && word[6..].chars().all(|c| c.is_ascii_digit() || c == '.'))
        })
}

fn mentions_a_memory_note(command: &str) -> bool {
    command.split(char::is_whitespace).any(|token| {
        token.contains(".claude/projects/")
            && token.contains("/memory/")
            && !token.trim_end_matches(|c| matches!(c, '"' | '\'' | ')' | ';')).ends_with("/MEMORY.md")
    })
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

pub(crate) fn memory_note_shell_denial(
    harness: &HarnessRoots,
    root: &str,
    cwd: &str,
    command: &str,
    targets: &[String],
) -> R<Option<String>> {
    let Some(home_root) = &harness.home_root else {
        return Ok(None);
    };
    let mut heredoc_hits: Vec<String> = Vec::new();
    for write in heredoc_writes(command) {
        let Some(resolved) =
            resolve_target_realpath(cwd, root, &Value::String(write.target.clone()))?
        else {
            continue;
        };
        if !is_memory_note_path(home_root, &resolved)? {
            continue;
        }
        let new = if write.append {
            let mut merged = std::fs::read_to_string(&resolved).unwrap_or_default();
            if !merged.is_empty() && !merged.ends_with('\n') {
                merged.push('\n');
            }
            merged.push_str(&write.body);
            merged
        } else {
            write.body.clone()
        };
        if lacks_home_line(&new) {
            return Ok(Some(memory_note_refusal(&resolved)));
        }
        heredoc_hits.push(resolved);
    }
    let mut note_targets: Vec<String> = Vec::new();
    for target in targets {
        let Some(resolved) = resolve_target_realpath(cwd, root, &Value::String(target.clone()))?
        else {
            continue;
        };
        if is_memory_note_path(home_root, &resolved)? {
            note_targets.push(resolved);
        }
    }
    for resolved in &note_targets {
        let covered = heredoc_hits.iter().filter(|h| *h == resolved).count();
        let seen = note_targets.iter().filter(|t| *t == resolved).count();
        if seen > covered {
            return Ok(Some(memory_note_shell_refusal(resolved)));
        }
    }
    if mentions_a_memory_note(command) && names_a_shell_writer(command) {
        return Ok(Some(memory_note_shell_refusal("a memory note named in this command")));
    }
    Ok(None)
}
