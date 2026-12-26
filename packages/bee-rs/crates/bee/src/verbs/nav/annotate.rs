use super::backend::Client;
use super::lang::Group;
use super::model::{Answer, Gap, Outcome, Reason, Verdict};
use super::overview::{Outline, Symbol};
use super::paths::{self, Root};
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

pub(crate) fn confirmed(client: &mut Client, cwd: &Path, hits: &[Hit], room: usize) -> Vec<(String, usize)> {
    let limit = usize::try_from(client.spec.settings.max_open).unwrap_or(usize::MAX);
    let group = client.group();
    let mut names: BTreeMap<&str, Option<String>> = BTreeMap::new();
    let mut files: BTreeSet<String> = BTreeSet::new();
    let mut places: Vec<(String, usize)> = Vec::new();
    for hit in hits {
        if places.len() == room {
            break;
        }
        let name = names.entry(hit.file.as_str()).or_insert_with_key(|argument| {
            paths::inside(client.spec.root, cwd, argument).ok().map(|(_, name)| name).filter(|name| group.owns(name))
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

pub(crate) fn holding(outline: &Outline, line: usize) -> Option<&Symbol> {
    outline
        .symbols
        .iter()
        .filter(|s| s.start_line <= line && line <= s.end_line && !s.gives_way())
        .min_by_key(|s| (s.end_line - s.start_line, usize::MAX - s.depth))
}

#[derive(Default)]
pub(crate) struct Rows {
    context: String,
    taken: usize,
    gaps: BTreeSet<Gap>,
    pub(crate) refused: Option<Reason>,
}

impl Rows {
    pub(crate) fn room(&self) -> usize {
        HOOK_LOCATIONS.saturating_sub(self.taken)
    }

    pub(crate) fn finish(self) -> Option<(Option<String>, Outcome)> {
        if self.taken == 0 {
            return self.refused.map(|reason| (None, Outcome::Refused(reason)));
        }
        let context = (!self.context.is_empty()).then(|| format!("{CONTEXT_HEAD}{}", self.context));
        let answer = Answer { data: Value::Null, gaps: self.gaps, cursor: None, verdict: Verdict::Found, module: None };
        Some((context, Outcome::Answered(answer)))
    }
}

pub(crate) fn around(client: &mut Client, places: Vec<(String, usize)>, rows: &mut Rows) -> Result<(), Reason> {
    let files: Vec<String> = places.iter().map(|(file, _)| file.clone()).collect::<BTreeSet<_>>().into_iter().collect();
    let outlines = client.outlines(&files)?;
    client.unchanged()?;
    rows.taken += places.len();
    let mut groups: Vec<((&str, &Symbol), Vec<String>)> = Vec::new();
    for (file, line) in &places {
        let Some(symbol) = outlines.get(file).and_then(|o| holding(o, *line)) else { continue };
        match groups.iter_mut().find(|((name, held), _)| *name == file && std::ptr::eq(*held, symbol)) {
            Some((_, lines)) => lines.push(line.to_string()),
            None => groups.push(((file, symbol), vec![line.to_string()])),
        }
    }
    for ((file, symbol), lines) in groups {
        let row = format!(
            "\n{file}:{} in {} ({}, lines {}-{})",
            lines.join(","),
            symbol.path,
            symbol.kind,
            symbol.start_line,
            symbol.end_line
        );
        if CONTEXT_HEAD.len() + rows.context.len() + row.len() > CONTEXT_BYTES {
            rows.gaps.insert(Gap::PageLimit);
            continue;
        }
        rows.context.push_str(&row);
    }
    if outlines.values().any(|o| o.mismatch) {
        rows.gaps.insert(Gap::PositionMismatch);
    }
    Ok(())
}

pub(crate) struct Plan {
    wanted: Vec<(Group, String, usize)>,
    skipped: usize,
    none: bool,
    pub(crate) gaps: BTreeSet<Gap>,
}

impl Plan {
    pub(crate) fn of(root: &Root, cwd: &Path, input: Input, closed: bool, max_open: u64) -> Plan {
        let mut plan = Plan {
            wanted: Vec::new(),
            skipped: input.unread,
            none: closed && input.locations.is_empty(),
            gaps: BTreeSet::new(),
        };
        if !closed {
            plan.gaps.insert(Gap::PageLimit);
        }
        let mut locations = input.locations;
        if locations.len() > LOCATIONS {
            plan.skipped += locations.len() - LOCATIONS;
            locations.truncate(LOCATIONS);
            plan.gaps.insert(Gap::PageLimit);
        }
        let limit = usize::try_from(max_open).unwrap_or(usize::MAX);
        let mut files: BTreeSet<String> = BTreeSet::new();
        for (argument, line) in locations {
            let name = paths::inside(root, cwd, &argument).ok().map(|(_, name)| name);
            let Some((group, name)) = name.and_then(|name| Some((Group::of(&name)?, name))) else {
                plan.skipped += 1;
                continue;
            };
            if !files.contains(&name) && files.len() >= limit {
                plan.gaps.insert(Gap::OpenLimit);
                plan.skipped += 1;
                continue;
            }
            files.insert(name.clone());
            plan.wanted.push((group, name, line));
        }
        plan
    }

    pub(crate) fn groups(&self) -> Vec<Group> {
        self.wanted.iter().map(|(group, _, _)| *group).collect::<BTreeSet<_>>().into_iter().collect()
    }

    pub(crate) fn files(&self, group: Group) -> Vec<String> {
        let held = self.wanted.iter().filter(|(owner, _, _)| *owner == group).map(|(_, name, _)| name.clone());
        held.collect::<BTreeSet<_>>().into_iter().collect()
    }

    pub(crate) fn answer(mut self, outlines: &BTreeMap<String, Outline>) -> Answer {
        let mut annotations: Vec<Value> = Vec::new();
        for (_, file, line) in &self.wanted {
            let Some(outline) = outlines.get(file) else {
                self.skipped += 1;
                continue;
            };
            let symbol = innermost(outline, *line);
            annotations.push(json!({
                "file": file,
                "line": line,
                "symbol": symbol.map(|s| &s.path),
                "kind": symbol.map(|s| s.kind),
                "start_line": symbol.map(|s| s.start_line),
                "end_line": symbol.map(|s| s.end_line),
            }));
        }
        if outlines.values().any(|o| o.mismatch) {
            self.gaps.insert(Gap::PositionMismatch);
        }
        let verdict = if self.none { Verdict::NoLocation } else { Verdict::Found };
        let data = json!({"annotations": annotations, "skipped": self.skipped});
        Answer { data, gaps: self.gaps, cursor: None, verdict, module: None }
    }
}

pub(crate) fn outlines(client: &mut Client, files: &[String]) -> Result<BTreeMap<String, Outline>, Reason> {
    let held: Vec<String> = files.iter().filter(|name| client.load(name).is_ok()).cloned().collect();
    client.outlines(&held)
}
