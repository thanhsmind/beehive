use super::backend::Client;
use super::model::{Answer, Gap, Reason, Verdict};
use super::overview::{Outline, Symbol};
use super::paths;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(crate) const INPUT_LIMIT: u64 = 1024 * 1024;
const LOCATIONS: usize = 200;

pub(crate) struct Input {
    locations: Vec<(String, usize)>,
    unread: usize,
}

fn row(line: &str) -> Option<(String, usize)> {
    let mut from = 0;
    while let Some(colon) = line[from..].find(':').map(|p| from + p) {
        let rest = &line[colon + 1..];
        let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        if digits > 0 && matches!(rest[digits..].chars().next(), None | Some(':')) {
            let number = rest[..digits].parse().ok().filter(|n| *n > 0)?;
            return (colon > 0).then(|| (line[..colon].to_string(), number));
        }
        from = colon + 1;
    }
    None
}

impl Input {
    pub(crate) fn parse(text: &str) -> Input {
        let mut input = Input { locations: Vec::new(), unread: 0 };
        if text.trim_start().starts_with('[') {
            match serde_json::from_str::<Vec<Value>>(text) {
                Ok(rows) => {
                    for entry in rows {
                        let line = entry["line"].as_u64().and_then(|n| usize::try_from(n).ok()).filter(|n| *n > 0);
                        match (entry["file"].as_str(), line) {
                            (Some(file), Some(line)) => input.locations.push((file.to_string(), line)),
                            _ => input.unread += 1,
                        }
                    }
                }
                Err(_) => input.unread = 1,
            }
            return input;
        }
        for line in text.lines().filter(|l| !l.trim().is_empty()) {
            match row(line) {
                Some(found) => input.locations.push(found),
                None => input.unread += 1,
            }
        }
        input
    }
}

fn innermost(outline: &Outline, line: usize) -> Option<&Symbol> {
    outline
        .symbols
        .iter()
        .filter(|s| s.start_line <= line && line <= s.end_line)
        .min_by_key(|s| (s.end_line - s.start_line, usize::MAX - s.depth))
}

pub(crate) fn answer(client: &mut Client, cwd: &Path, input: Input) -> Result<Answer, Reason> {
    let mut gaps = BTreeSet::new();
    let mut skipped = input.unread;
    let none = input.locations.is_empty();
    let mut locations = input.locations;
    if locations.len() > LOCATIONS {
        skipped += locations.len() - LOCATIONS;
        locations.truncate(LOCATIONS);
        gaps.insert(Gap::PageLimit);
    }
    let limit = usize::try_from(client.spec.settings.max_open).unwrap_or(usize::MAX);
    let mut files: Vec<String> = Vec::new();
    let mut wanted = Vec::new();
    for (argument, line) in locations {
        let name = paths::inside(client.spec.root, cwd, &argument).ok().map(|(_, name)| name);
        let Some(name) = name.filter(|name| super::language(name)) else {
            skipped += 1;
            continue;
        };
        if !files.contains(&name) {
            if files.len() >= limit {
                gaps.insert(Gap::OpenLimit);
                skipped += 1;
                continue;
            }
            if client.load(&name).is_err() {
                skipped += 1;
                continue;
            }
            files.push(name.clone());
        }
        wanted.push((name, line));
    }
    let outlines: BTreeMap<String, Outline> = client.outlines(&files)?;
    let annotations: Vec<Value> = wanted
        .into_iter()
        .map(|(file, line)| {
            let symbol = outlines.get(&file).and_then(|o| innermost(o, line));
            json!({
                "file": file,
                "line": line,
                "symbol": symbol.map(|s| &s.path),
                "kind": symbol.map(|s| s.kind),
                "start_line": symbol.map(|s| s.start_line),
                "end_line": symbol.map(|s| s.end_line),
            })
        })
        .collect();
    if outlines.values().any(|o| o.mismatch) {
        gaps.insert(Gap::PositionMismatch);
    }
    let verdict = if none && skipped == 0 { Verdict::NoLocation } else { Verdict::Found };
    Ok(Answer { data: json!({"annotations": annotations, "skipped": skipped}), gaps, cursor: None, verdict })
}
