use super::backend::Client;
use super::model::{Answer, Gap, Reason, Verdict};
use super::overview::{Outline, Symbol};
use super::paths;
use super::Hit;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(crate) const INPUT_LIMIT: u64 = 1024 * 1024;
const LOCATIONS: usize = 200;
const HOOK_LOCATIONS: usize = 20;
const CONTEXT_BYTES: usize = 1500;
const CONTEXT_HEAD: &str = "bee nav, the symbols around these search hits:";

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

pub(crate) fn confirmed(client: &mut Client, cwd: &Path, hits: Vec<Hit>) -> Vec<(String, usize)> {
    let limit = usize::try_from(client.spec.settings.max_open).unwrap_or(usize::MAX);
    let mut names: BTreeMap<String, Option<String>> = BTreeMap::new();
    let mut files: BTreeSet<String> = BTreeSet::new();
    let mut places: Vec<(String, usize)> = Vec::new();
    for hit in hits {
        if places.len() == HOOK_LOCATIONS {
            break;
        }
        let name = names.entry(hit.file).or_insert_with_key(|argument| {
            paths::inside(client.spec.root, cwd, argument).ok().map(|(_, name)| name).filter(|name| super::language(name))
        });
        let Some(name) = name.clone() else { continue };
        if !files.contains(&name) && files.len() >= limit {
            continue;
        }
        let Ok(file) = client.load(&name) else { continue };
        let held = hit.line.checked_sub(1).and_then(|at| file.content.text.split('\n').nth(at));
        if held.is_some_and(|held| held.trim() == hit.text.trim()) && !places.contains(&(name.clone(), hit.line)) {
            files.insert(name.clone());
            places.push((name, hit.line));
        }
    }
    places
}

fn holding(outline: &Outline, line: usize) -> Option<&Symbol> {
    outline
        .symbols
        .iter()
        .filter(|s| s.start_line <= line && line <= s.end_line && !s.gives_way())
        .min_by_key(|s| (s.end_line - s.start_line, usize::MAX - s.depth))
}

pub(crate) fn around(client: &mut Client, places: Vec<(String, usize)>) -> Result<(Option<String>, Answer), Reason> {
    let files: Vec<String> = places.iter().map(|(file, _)| file.clone()).collect::<BTreeSet<_>>().into_iter().collect();
    let outlines = client.outlines(&files)?;
    client.unchanged()?;
    let mut groups: Vec<((&str, &Symbol), Vec<String>)> = Vec::new();
    for (file, line) in &places {
        let Some(symbol) = outlines.get(file).and_then(|o| holding(o, *line)) else { continue };
        match groups.iter_mut().find(|((name, held), _)| *name == file && std::ptr::eq(*held, symbol)) {
            Some((_, lines)) => lines.push(line.to_string()),
            None => groups.push(((file, symbol), vec![line.to_string()])),
        }
    }
    let mut context = CONTEXT_HEAD.to_string();
    let mut gaps = BTreeSet::new();
    for ((file, symbol), lines) in groups {
        let row = format!(
            "\n{file}:{} in {} ({}, lines {}-{})",
            lines.join(","),
            symbol.path,
            symbol.kind,
            symbol.start_line,
            symbol.end_line
        );
        if context.len() + row.len() > CONTEXT_BYTES {
            gaps.insert(Gap::PageLimit);
            continue;
        }
        context.push_str(&row);
    }
    if outlines.values().any(|o| o.mismatch) {
        gaps.insert(Gap::PositionMismatch);
    }
    let context = (context.len() > CONTEXT_HEAD.len()).then_some(context);
    Ok((context, Answer { data: Value::Null, gaps, cursor: None, verdict: Verdict::Found, module: None }))
}

pub(crate) fn answer(client: &mut Client, cwd: &Path, input: Input, closed: bool) -> Result<Answer, Reason> {
    let mut gaps = BTreeSet::new();
    let mut skipped = input.unread;
    let none = closed && input.locations.is_empty();
    if !closed {
        gaps.insert(Gap::PageLimit);
    }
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
    let verdict = if none { Verdict::NoLocation } else { Verdict::Found };
    Ok(Answer { data: json!({"annotations": annotations, "skipped": skipped}), gaps, cursor: None, verdict, module: None })
}
