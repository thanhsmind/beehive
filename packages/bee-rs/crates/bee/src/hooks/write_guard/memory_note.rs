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

const SHELL_READERS: [&str; 17] = [
    "cat", "rg", "head", "tail", "wc", "sha256sum", "sha1sum", "md5sum", "test", "ls", "grep", "stat", "diff",
    "cmp", "file", "true", "echo",
];

const COMMAND_WRAPPERS: [&str; 4] = ["sudo", "env", "time", "nice"];

fn names_a_memory_path(token: &str) -> bool {
    let trimmed = token.trim_end_matches(['"', '\'', ')', ';', '/']);
    token.contains(".claude/projects/")
        && (token.contains("/memory/") || trimmed.ends_with("/memory"))
        && !trimmed.ends_with("/MEMORY.md")
}

fn strip_heredoc_bodies(command: &str) -> String {
    let mut kept: Vec<&str> = Vec::new();
    let mut delimiter: Option<String> = None;
    for line in command.lines() {
        if let Some(end) = &delimiter {
            if line.trim() == end {
                delimiter = None;
            }
            continue;
        }
        kept.push(line);
        if let Some(at) = line.find("<<") {
            let word = line[at + 2..]
                .trim_start_matches('-')
                .split_whitespace()
                .next()
                .unwrap_or("")
                .trim_matches(|c| matches!(c, '"' | '\''));
            if !word.is_empty() {
                delimiter = Some(word.to_string());
            }
        }
    }
    kept.join("\n")
}

fn redirect_target_allowed(target: &str, is_cat: bool, has_heredoc: bool, heredoc_targets: &[String]) -> bool {
    let bare = target.trim_matches(|c| matches!(c, '"' | '\''));
    !names_a_memory_path(bare) || (is_cat && has_heredoc && heredoc_targets.iter().any(|t| t == bare))
}

fn segment_only_reads(segment: &str, heredoc_targets: &[String]) -> bool {
    if segment.contains("$(") || segment.contains('`') {
        return false;
    }
    let tokens: Vec<&str> = segment.split_whitespace().collect();
    if tokens.is_empty() {
        return true;
    }
    let command_word = tokens.iter().find(|t| {
        !COMMAND_WRAPPERS.contains(t) && !(t.contains('=') && !t.starts_with('-') && !t.contains('/'))
    });
    let reads = command_word.is_some_and(|w| SHELL_READERS.contains(w));
    let copies = command_word.is_some_and(|w| *w == "cp")
        && !tokens.iter().any(|t| *t == "-t" || t.starts_with("--target-directory"));
    if !(reads || copies) {
        return false;
    }
    let is_cat = command_word.is_some_and(|w| *w == "cat");
    let has_heredoc = segment.contains("<<");
    let last_positional = tokens.iter().rposition(|t| !t.starts_with('-'));
    for (i, token) in tokens.iter().enumerate() {
        let mut redirect_target: Option<&str> = None;
        if let Some(at) = token.find('>') {
            let rest = token[at..].trim_start_matches('>').trim_start_matches('|');
            redirect_target = if rest.is_empty() { tokens.get(i + 1).copied() } else { Some(rest) };
            let Some(target) = redirect_target else {
                return false;
            };
            if !redirect_target_allowed(target, is_cat, has_heredoc, heredoc_targets) {
                return false;
            }
        }
        if !names_a_memory_path(token) {
            continue;
        }
        let after_redirect_op = i > 0 && tokens[i - 1].ends_with(['>', '|']);
        if redirect_target.is_some() || after_redirect_op {
            if after_redirect_op && !redirect_target_allowed(token, is_cat, has_heredoc, heredoc_targets) {
                return false;
            }
            continue;
        }
        let copy_source = copies && Some(i) != last_positional;
        if !(reads || copy_source) {
            return false;
        }
        if copies && !copy_source {
            return false;
        }
    }
    true
}

fn command_writes_into_memory(command: &str, heredoc_targets: &[String]) -> bool {
    if !command.split_whitespace().any(names_a_memory_path) {
        return false;
    }
    let judged = strip_heredoc_bodies(&command.replace("2>&1", " ").replace(">&2", " "));
    judged
        .split(['\n', ';', '|', '&'])
        .any(|segment| !segment_only_reads(segment, heredoc_targets))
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
    let heredoc_targets: Vec<String> = heredoc_writes(command).into_iter().map(|w| w.target).collect();
    if command_writes_into_memory(command, &heredoc_targets) {
        return Ok(Some(memory_note_shell_refusal("a memory note named in this command")));
    }
    Ok(None)
}
