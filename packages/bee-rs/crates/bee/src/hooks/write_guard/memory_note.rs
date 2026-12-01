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

const PROJECTS_MARK: &str = ".claude/projects/";

const QUIET_REDIRECTS: [&str; 5] = ["2>&1", "&>/dev/null", "2>/dev/null", ">/dev/null", "> /dev/null"];

fn projects_paths(command: &str) -> Vec<&str> {
    let mut paths = Vec::new();
    let mut from = 0;
    while let Some(at) = command[from..].find(PROJECTS_MARK) {
        let start = from + at + PROJECTS_MARK.len();
        let end = command[start..].find(char::is_whitespace).map_or(command.len(), |n| start + n);
        paths.push(&command[start..end]);
        from = start;
    }
    paths
}

fn plain_segment(segment: &str) -> bool {
    segment.starts_with(|c: char| c.is_ascii_alphanumeric())
        && segment.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

fn names_the_index_or_elsewhere(path: &str) -> bool {
    let trimmed = path.trim_end_matches(['"', '\'', ')', ';']);
    if trimmed.ends_with("/memory/MEMORY.md") && !trimmed.contains(['?', '*', '[', '{', '\\']) {
        return true;
    }
    if trimmed.split('/').any(|s| matches!(s, "." | "..")) {
        return false;
    }
    let mut segments = trimmed.split('/');
    let project = segments.next().unwrap_or("");
    let area = segments.next().unwrap_or("");
    plain_segment(project) && plain_segment(area) && area != "memory"
}

fn only_names_the_index(paths: &[&str]) -> bool {
    paths.iter().all(|path| names_the_index_or_elsewhere(path))
}

fn unquoted(token: &str) -> String {
    token.chars().filter(|c| !matches!(c, '\'' | '"' | '\\')).collect()
}

fn is_assignment(token: &str) -> bool {
    token.split_once('=').is_some_and(|(name, _)| {
        name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

fn reader_option_runs_a_program(token: &str) -> bool {
    token.starts_with('-')
        && (token.starts_with("--pre")
            || token.contains("config")
            || token == "--search-zip"
            || (!token.starts_with("--") && token[1..].contains('z')))
}

fn segment_only_reads(segment: &str) -> bool {
    let tokens: Vec<String> = segment.split_whitespace().map(unquoted).collect();
    if tokens.iter().any(|t| is_assignment(t)) {
        return false;
    }
    let command_word = tokens.iter().find(|t| !COMMAND_WRAPPERS.contains(&t.as_str()));
    match command_word {
        None => true,
        Some(word) => {
            SHELL_READERS.contains(&word.as_str())
                && !tokens.iter().any(|t| reader_option_runs_a_program(t))
        }
    }
}

fn without_heredoc_bodies(command: &str) -> String {
    let mut kept = Vec::new();
    let mut closing: Option<String> = None;
    for line in command.lines() {
        if let Some(delimiter) = &closing {
            if line.trim() == delimiter {
                closing = None;
            }
            continue;
        }
        kept.push(line);
        if let Some(at) = line.find("<<") {
            let word = line[at + 2..].trim_start_matches('-').trim_start();
            let word = word.split_whitespace().next().unwrap_or("");
            closing = Some(word.trim_matches(['"', '\'']).to_string());
        }
    }
    kept.join("\n")
}

fn index_command_is_plain(command: &str) -> bool {
    if command.contains("$(") || command.contains('`') || command.contains("<(") {
        return false;
    }
    let mut stripped = without_heredoc_bodies(command).replace(">|", ">");
    for token in QUIET_REDIRECTS {
        stripped = stripped.replace(token, " ");
    }
    if stripped.split_whitespace().any(|t| matches!(t, "eval" | "xargs")) {
        return false;
    }
    stripped.split(['\n', ';', '|', '&']).all(|segment| {
        segment_only_reads(segment)
            || segment
                .split_whitespace()
                .find(|t| !COMMAND_WRAPPERS.contains(t))
                .is_some_and(|word| matches!(word, "sed" | "tee" | "printf" | "cp" | "mv" | "install"))
    })
}

fn command_writes_into_memory(command: &str) -> bool {
    let paths = projects_paths(command);
    if paths.is_empty() {
        return false;
    }
    if only_names_the_index(&paths) && index_command_is_plain(command) {
        return false;
    }
    if paths.iter().any(|path| path.contains(['?', '*', '[', '{', '\\'])) {
        return true;
    }
    if command.contains("<<") || command.contains("$(") || command.contains('`') || command.contains("<(") {
        return true;
    }
    let mut judged = command.to_string();
    for token in QUIET_REDIRECTS {
        judged = judged.replace(token, " ");
    }
    if judged.contains('>') {
        return true;
    }
    if judged.split_whitespace().any(|t| matches!(t, "eval" | "xargs")) {
        return true;
    }
    judged
        .split(['\n', ';', '|', '&'])
        .any(|segment| !segment_only_reads(segment))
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
    for write in heredoc_writes(command) {
        let Some(resolved) =
            resolve_target_realpath(cwd, root, &Value::String(write.target.clone()))?
        else {
            continue;
        };
        if is_memory_note_path(home_root, &resolved)? {
            return Ok(Some(memory_note_shell_refusal(&resolved)));
        }
    }
    for target in targets {
        let Some(resolved) = resolve_target_realpath(cwd, root, &Value::String(target.clone()))?
        else {
            continue;
        };
        if is_memory_note_path(home_root, &resolved)? {
            return Ok(Some(memory_note_shell_refusal(&resolved)));
        }
    }
    if command_writes_into_memory(command) {
        return Ok(Some(memory_note_shell_refusal("a memory note named in this command")));
    }
    Ok(None)
}
