use super::claims::{inline_numbers, last_turn_assistant_text, parse_sources};
use serde_json::Value;
use std::path::Path;

pub(crate) fn citation_source_warnings(root: &Path, events: &[Value]) -> Vec<String> {
    let text = last_turn_assistant_text(events);
    let (reply_lines, source_lines) = parse_sources(&text);
    let commands = collect_shell_commands(events);
    let mut failures: Vec<(String, String, String)> = Vec::new();

    for (n, rest) in &source_lines {
        if rest.contains("http://") || rest.contains("https://") {
            continue;
        }

        if let Some(tok) = find_path_token(rest) {
            if let Some(reason) = check_path_source(root, n, rest, &reply_lines, &tok) {
                failures.push((format!("[{n}] "), tok.label, reason));
            }
            continue;
        }

        if let Some(cmd) = find_command_source(rest)
            && !command_was_run(&cmd, &commands)
        {
            failures.push((format!("[{n}] "), cmd, "command not run".to_string()));
        }
    }

    for span in reply_lines.iter().flat_map(|line| backtick_spans(line)) {
        if span.contains(char::is_whitespace) || span.contains("://") {
            continue;
        }
        let (path, Some(range)) = split_line_range(span) else {
            continue;
        };
        let unplaced = !path.contains('/') || path.starts_with('~');
        if looks_like_path(path)
            && !(unplaced && !root.join(path).exists())
            && !failures.iter().any(|(_, source, _)| source == span)
            && let Err(reason) = read_cited(root, path, Some(range))
        {
            failures.push((String::new(), span.to_string(), reason));
        }
    }

    failures
        .into_iter()
        .map(|(mark, source, reason)| {
            format!(
                "{mark}{source}: {reason} — rule agents-verify-before-agreeing: {}, or mark the claim [unverified].",
                fix_for(&reason)
            )
        })
        .collect()
}

fn fix_for(reason: &str) -> &'static str {
    if reason == "file not found" {
        "give the path from the repo root of a file that exists"
    } else if reason.contains("past end") {
        "cite a line that is in the file"
    } else if reason == "command not run" {
        "run the command, or cite one that ran"
    } else {
        "cite the line that holds that text, or name the file with no line number"
    }
}

pub(crate) fn has_plain_evidence(root: &Path, reply: &str, events: &[Value]) -> bool {
    let names_file = reply
        .split(|c: char| c.is_whitespace() || matches!(c, '`' | '(' | ')' | ',' | ';'))
        .any(|word| {
            let word = word
                .trim_start_matches(['[', '"', '\'', '*', '<', '{'])
                .trim_end_matches([']', '"', '\'', '*', '>', '}', '.', ':', '!', '?']);
            let (path, range) = split_line_range(word);
            looks_like_path(path) && !word.contains("://") && read_cited(root, path, range).is_ok()
        });
    if names_file {
        return true;
    }
    let commands = collect_shell_commands(events);
    reply.lines().flat_map(backtick_spans).any(|span| {
        if span.contains(char::is_whitespace) {
            !is_json_fragment(span) && command_was_run(span, &commands)
        } else {
            commands.iter().any(|ran| ran.split_whitespace().next() == Some(span))
        }
    })
}

fn backtick_spans(line: &str) -> impl Iterator<Item = &str> {
    let parts: Vec<&str> = line.split('`').collect();
    let closed = parts.len().saturating_sub(1) / 2;
    parts.into_iter().skip(1).step_by(2).take(closed).map(str::trim).filter(|span| !span.is_empty())
}

fn read_cited(root: &Path, path: &str, range: Option<(usize, usize)>) -> Result<String, String> {
    let Ok(bytes) = std::fs::read(root.join(path)) else {
        return Err("file not found".to_string());
    };
    let content = String::from_utf8_lossy(&bytes).into_owned();
    let line_count = content.lines().count();
    if let Some((start, end)) = range {
        for line in [start, end] {
            if line == 0 || line > line_count {
                return Err(format!("line {line} past end (file has {line_count} lines)"));
            }
        }
    }
    Ok(content)
}

struct PathToken {
    label: String,
    path: String,
    range: Option<(usize, usize)>,
}

fn find_path_token(rest: &str) -> Option<PathToken> {
    if let Some(after) = rest.strip_prefix('`')
        && let Some(end) = after.find('`')
        && after[..end].chars().any(char::is_whitespace)
    {
        return None;
    }
    let word = rest.split_whitespace().next()?;
    let cleaned = word
        .trim_start_matches('`')
        .trim_end_matches([',', '.', ';', ')', ':', '`']);
    if cleaned.is_empty() {
        return None;
    }
    let (path_part, range) = split_line_range(cleaned);
    if looks_like_path(path_part) {
        return Some(PathToken {
            label: cleaned.to_string(),
            path: path_part.to_string(),
            range,
        });
    }
    None
}

fn split_line_range(token: &str) -> (&str, Option<(usize, usize)>) {
    let Some((left, right)) = token.rsplit_once(':') else {
        return (token, None);
    };
    if left.is_empty() || right.is_empty() {
        return (token, None);
    }
    if let Some((a, b)) = right.split_once('-') {
        if !a.is_empty()
            && !b.is_empty()
            && a.bytes().all(|c| c.is_ascii_digit())
            && b.bytes().all(|c| c.is_ascii_digit())
            && let (Ok(start), Ok(end)) = (a.parse::<usize>(), b.parse::<usize>())
        {
            return (left, Some((start, end)));
        }
    } else if right.bytes().all(|c| c.is_ascii_digit())
        && let Ok(n) = right.parse::<usize>()
    {
        return (left, Some((n, n)));
    }
    (token, None)
}

fn looks_like_path(s: &str) -> bool {
    if s.is_empty() || s == "/" {
        return false;
    }
    if s.contains('/') {
        return true;
    }
    Path::new(s)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| {
            !e.is_empty()
                && e.chars().all(|c| c.is_ascii_alphanumeric())
                && e.chars().any(|c| c.is_ascii_alphabetic())
        })
}

fn check_path_source(
    root: &Path,
    n: &str,
    rest: &str,
    reply_lines: &[&str],
    tok: &PathToken,
) -> Option<String> {
    let content = match read_cited(root, &tok.path, tok.range) {
        Ok(content) => content,
        Err(reason) => return Some(reason),
    };
    let (start, end) = tok.range?;
    let lines: Vec<&str> = content.lines().collect();
    let win_start = start.min(end).saturating_sub(21);
    let win_end = start.max(end).saturating_add(20).min(lines.len());
    let window = &lines[win_start..win_end];

    let tokens = collect_tokens(n, rest, reply_lines, &tok.label, &tok.path);
    if tokens.is_empty() {
        return None;
    }

    let found = tokens.iter().any(|t| {
        let lower = t.to_lowercase();
        window.iter().any(|line| line.to_lowercase().contains(&lower))
    });

    (!found).then(|| format!("text not found near line {start}: `{}`", tokens[0]))
}

fn collect_tokens(
    n: &str,
    rest: &str,
    reply_lines: &[&str],
    source_label: &str,
    path_part: &str,
) -> Vec<String> {
    let mut tokens = Vec::new();
    push_backtick_tokens(rest, source_label, path_part, &mut tokens);
    for line in reply_lines {
        if inline_numbers(line).contains(&n) {
            for sentence in marker_sentences(line) {
                if inline_numbers(sentence).contains(&n) {
                    push_backtick_tokens(sentence, source_label, path_part, &mut tokens);
                }
            }
        }
    }
    tokens
}

fn marker_sentences(line: &str) -> Vec<&str> {
    let mut sentences = Vec::new();
    let mut start = 0;
    let mut in_span = false;
    let mut chars = line.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if c == '`' {
            in_span = !in_span;
            continue;
        }
        let stop = !in_span && matches!(c, '.' | '?' | '!' | ';');
        if stop && chars.peek().is_none_or(|(_, next)| next.is_whitespace()) {
            let end = skip_trailing_markers(line, i + c.len_utf8());
            sentences.push(&line[start..end]);
            start = end;
            while chars.peek().is_some_and(|(j, _)| *j < end) {
                chars.next();
            }
        }
    }
    if start < line.len() {
        sentences.push(&line[start..]);
    }
    sentences
}

fn skip_trailing_markers(line: &str, from: usize) -> usize {
    let mut end = from;
    loop {
        let rest = &line[end..];
        let trimmed = rest.trim_start();
        let Some(after_open) = trimmed.strip_prefix('[') else {
            return end;
        };
        let Some((inner, _)) = after_open.split_once(']') else {
            return end;
        };
        if inner.is_empty() || !inner.bytes().all(|b| b.is_ascii_digit()) {
            return end;
        }
        end += (rest.len() - trimmed.len()) + inner.len() + 2;
    }
}

fn push_backtick_tokens(text: &str, source_label: &str, path_part: &str, out: &mut Vec<String>) {
    let mut rest = text;
    while let Some(start) = rest.find('`') {
        let after_start = &rest[start + 1..];
        let Some(end) = after_start.find('`') else {
            break;
        };
        let span = &after_start[..end];
        if span.chars().count() >= 3 && span != source_label && span != path_part {
            out.push(span.to_string());
        }
        rest = &after_start[end + 1..];
    }
}

fn is_json_fragment(span: &str) -> bool {
    span.starts_with(['{', '[']) || span.contains("\":")
}

fn find_command_source(rest: &str) -> Option<String> {
    let mut remaining = rest;
    while let Some(start) = remaining.find('`') {
        let after_start = &remaining[start + 1..];
        let Some(end) = after_start.find('`') else {
            break;
        };
        let span = after_start[..end].trim();
        if !span.is_empty() && !is_json_fragment(span) {
            return Some(span.to_string());
        }
        remaining = &after_start[end + 1..];
    }
    if let Some((before, _)) = rest.split_once(" — ") {
        let cmd = before.trim();
        if !cmd.is_empty() && !is_json_fragment(cmd.trim_matches('`').trim()) {
            return Some(cmd.to_string());
        }
    }
    None
}

fn collect_shell_commands(events: &[Value]) -> Vec<String> {
    let mut commands = Vec::new();
    for event in events {
        match event.get("type").and_then(Value::as_str).unwrap_or("") {
            "assistant" => {
                let blocks = event.get("message").and_then(|m| m.get("content")).and_then(Value::as_array);
                for block in blocks.into_iter().flatten() {
                    if block.get("type").and_then(Value::as_str) == Some("tool_use")
                        && let Some(cmd) = block.get("input").and_then(|i| i.get("command")).and_then(Value::as_str)
                    {
                        commands.push(cmd.to_string());
                    }
                }
            }
            "response_item" => {
                let Some(payload) = event.get("payload") else { continue };
                if payload.get("type").and_then(Value::as_str) != Some("function_call") {
                    continue;
                }
                let Some(args_str) = payload.get("arguments").and_then(Value::as_str) else { continue };
                let Ok(args) = serde_json::from_str::<Value>(args_str) else { continue };
                match args.get("cmd").or_else(|| args.get("command")) {
                    Some(Value::String(s)) => commands.push(s.clone()),
                    Some(Value::Array(arr)) => {
                        let joined: Vec<&str> = arr.iter().filter_map(Value::as_str).collect();
                        if !joined.is_empty() {
                            commands.push(joined.join(" "));
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    commands
}

fn command_was_run(cited: &str, commands: &[String]) -> bool {
    let words: Vec<&str> = cited.split_whitespace().collect();
    let Some(&first) = words.first() else {
        return true;
    };
    let rest = &words[1..];
    commands.iter().any(|ran| {
        ran.contains(first) && (rest.is_empty() || rest.iter().any(|w| ran.contains(w)))
    })
}
