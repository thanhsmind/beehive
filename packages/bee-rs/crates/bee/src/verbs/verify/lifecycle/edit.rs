use super::super::decided::Token;
use super::super::judge::can_give_pass;
use super::super::map::{self, Body, Entry, ENTRY_LIMIT};
use super::super::plan::only_adds;
use super::proposal::{Behavior, Check, Decided, Origin, Proposal};
use super::symbols::Unclear;
use serde::Serialize;
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;
use std::ops::Range;

const DEPRECATED: &str = "deprecated:";
pub(crate) const NOTE_ONLY: &str = "a logged decision is a note and no approval, so acceptance stays unverified";
const SUB_FEATURES: &str = "Sub-features";
const HOW_TO: &str = "How to get to it";
const DRIVING: &str = "Driving it";
const GOTCHAS: &str = "Gotchas";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Act {
    Create,
    Update,
    Keep,
    MarkStale,
    Deprecate,
    NeedsDecision,
    Blocked,
    NeedsReview,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct Action {
    pub(crate) action: Act,
    pub(crate) feature: String,
    pub(crate) behavior: Option<String>,
    pub(crate) why: String,
    pub(crate) fields: Vec<String>,
    pub(crate) from: Value,
    pub(crate) to: Value,
    pub(crate) token: Option<String>,
    pub(crate) written: bool,
}

impl Action {
    pub(crate) fn new(action: Act, feature: &str, behavior: Option<&str>, why: impl Into<String>) -> Action {
        Action { action, feature: feature.to_string(), behavior: behavior.map(str::to_string), why: why.into(), fields: Vec::new(), from: Value::Null, to: Value::Null, token: None, written: false }
    }
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct MapGap {
    pub(crate) feature: String,
    pub(crate) behavior: Option<String>,
    pub(crate) detail: String,
    #[serde(skip)]
    pub(crate) note: Note,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Note {
    Plain,
    DeadCheck,
    NoCost,
    Missing(Vec<String>),
    Waits { fields: Vec<String>, token: Option<String> },
}

pub(crate) struct Merged {
    pub(crate) text: Option<String>,
    pub(crate) actions: Vec<Action>,
    pub(crate) gaps: Vec<MapGap>,
}

struct Node {
    span: Range<usize>,
    kind: Kind,
}

enum Kind {
    Object(Vec<(String, usize, Node)>),
    Array(Vec<Node>),
    Scalar,
}

fn skip(text: &str, mut at: usize) -> usize {
    while text.as_bytes().get(at).is_some_and(u8::is_ascii_whitespace) {
        at += 1;
    }
    at
}

fn string_end(text: &str, at: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut i = at + 1;
    while let Some(byte) = bytes.get(i) {
        match byte {
            b'\\' => i += 2,
            b'"' => return Some(i + 1),
            _ => i += 1,
        }
    }
    None
}

fn node(text: &str, at: usize) -> Option<Node> {
    let start = skip(text, at);
    match *text.as_bytes().get(start)? {
        open @ (b'{' | b'[') => {
            let close = if open == b'{' { b'}' } else { b']' };
            let (mut members, mut items) = (Vec::new(), Vec::new());
            let mut i = skip(text, start + 1);
            while *text.as_bytes().get(i)? != close {
                if open == b'{' {
                    let key_end = string_end(text, i)?;
                    let key: String = serde_json::from_str(text.get(i..key_end)?).ok()?;
                    let colon = skip(text, key_end);
                    let value = node(text, colon + 1)?;
                    let end = value.span.end;
                    members.push((key, i, value));
                    i = skip(text, end);
                } else {
                    let value = node(text, i)?;
                    i = skip(text, value.span.end);
                    items.push(value);
                }
                if text.as_bytes().get(i) == Some(&b',') {
                    i = skip(text, i + 1);
                }
            }
            let kind = if open == b'{' { Kind::Object(members) } else { Kind::Array(items) };
            Some(Node { span: start..i + 1, kind })
        }
        b'"' => Some(Node { span: start..string_end(text, start)?, kind: Kind::Scalar }),
        _ => {
            let len = text[start..].find(|c: char| c.is_ascii_whitespace() || matches!(c, ',' | '}' | ']')).unwrap_or(text.len() - start);
            Some(Node { span: start..start + len, kind: Kind::Scalar })
        }
    }
}

struct Patch<'a> {
    text: &'a str,
    unit: String,
    edits: Vec<(Range<usize>, String)>,
}

fn indent_of(text: &str, at: usize) -> &str {
    let line = &text[text[..at].rfind('\n').map_or(0, |i| i + 1)..];
    &line[..line.len() - line.trim_start_matches([' ', '\t']).len()]
}

fn render(value: &Value, multiline: bool, indent: &str, unit: &str) -> String {
    if !multiline {
        return value.to_string();
    }
    let pretty = serde_json::to_string_pretty(value).unwrap_or_else(|_| value.to_string());
    let lines: Vec<String> = pretty
        .lines()
        .enumerate()
        .map(|(n, line)| {
            let body = line.trim_start_matches(' ');
            let depth = (line.len() - body.len()) / 2;
            let lead = if n == 0 { "" } else { indent };
            format!("{lead}{}{body}", unit.repeat(depth))
        })
        .collect();
    lines.join("\n")
}

fn identity(value: &Value) -> Value {
    value.get("id").cloned().unwrap_or_else(|| value.clone())
}

impl Patch<'_> {
    fn replace(&mut self, node: &Node, value: &Value) {
        let was = &self.text[node.span.clone()];
        let multiline = was.contains('\n');
        let text = render(value, multiline, indent_of(self.text, node.span.start), &self.unit);
        self.edits.push((node.span.clone(), text));
    }

    fn value(&mut self, node: &Node, old: &Value, new: &Value) {
        if old == new {
            return;
        }
        match (&node.kind, old, new) {
            (Kind::Object(members), Value::Object(old), Value::Object(new)) if !members.is_empty() && members.iter().any(|(k, ..)| new.contains_key(k)) => {
                let mut kept = Vec::new();
                for (key, key_start, child) in members {
                    match (old.get(key), new.get(key)) {
                        (Some(was), Some(now)) => {
                            self.value(child, was, now);
                            kept.push(true);
                        }
                        _ => kept.push(false),
                    }
                    let _ = key_start;
                }
                let starts: Vec<usize> = members.iter().map(|(_, at, _)| *at).collect();
                let ends: Vec<usize> = members.iter().map(|(_, _, child)| child.span.end).collect();
                let added: Vec<(Option<&String>, &Value)> = new.iter().filter(|(k, _)| !old.contains_key(*k)).map(|(k, v)| (Some(k), v)).collect();
                self.remove(&starts, &ends, &kept);
                self.append(node, &starts, &ends, &added);
            }
            (Kind::Array(items), Value::Array(old), Value::Array(new)) if !items.is_empty() => {
                let wanted: Vec<Value> = new.iter().map(identity).collect();
                let shrinks = new.len() < old.len();
                let kept: Vec<bool> = old.iter().map(|was| !shrinks || wanted.contains(&identity(was))).collect();
                if !kept.contains(&true) {
                    self.replace(node, &Value::Array(new.clone()));
                    return;
                }
                let mut next = new.iter();
                for ((child, was), keep) in items.iter().zip(old).zip(&kept) {
                    if *keep && let Some(now) = next.next() {
                        self.value(child, was, now);
                    }
                }
                let starts: Vec<usize> = items.iter().map(|child| child.span.start).collect();
                let ends: Vec<usize> = items.iter().map(|child| child.span.end).collect();
                let added: Vec<(Option<&String>, &Value)> = next.map(|v| (None, v)).collect();
                self.remove(&starts, &ends, &kept);
                self.append(node, &starts, &ends, &added);
            }
            _ => self.replace(node, new),
        }
    }

    fn remove(&mut self, starts: &[usize], ends: &[usize], kept: &[bool]) {
        let first_kept = kept.iter().position(|k| *k);
        for (i, keep) in kept.iter().enumerate() {
            if *keep {
                continue;
            }
            match first_kept {
                Some(first) if i < first => self.edits.push((starts[i]..starts[i + 1], String::new())),
                _ => self.edits.push((ends[i.saturating_sub(1)]..ends[i], String::new())),
            }
        }
    }

    fn append(&mut self, node: &Node, starts: &[usize], ends: &[usize], added: &[(Option<&String>, &Value)]) {
        let (Some(first), Some(last)) = (starts.first(), ends.last()) else { return };
        if added.is_empty() {
            return;
        }
        let multiline = self.text[node.span.clone()].contains('\n');
        let indent = indent_of(self.text, *first).to_string();
        let mut text = String::new();
        for (key, value) in added {
            text.push(',');
            if multiline {
                text.push('\n');
                text.push_str(&indent);
            }
            if let Some(key) = key {
                text.push_str(&Value::String((*key).clone()).to_string());
                text.push_str(if multiline { ": " } else { ":" });
            }
            text.push_str(&render(value, multiline, &indent, &self.unit));
        }
        self.edits.push((*last..*last, text));
    }
}

fn patched(json: &str, new: &Value) -> Option<String> {
    let old: Value = serde_json::from_str(json).ok()?;
    let root = node(json, 0)?;
    let unit = json.lines().map(|l| &l[..l.len() - l.trim_start_matches([' ', '\t']).len()]).filter(|i| !i.is_empty()).min_by_key(|i| i.len()).unwrap_or("  ");
    let mut patch = Patch { text: json, unit: unit.to_string(), edits: Vec::new() };
    patch.value(&root, &old, new);
    let mut edits = patch.edits;
    edits.sort_by_key(|(range, _)| (range.start, range.end));
    let mut out = json.to_string();
    for (range, text) in edits.into_iter().rev() {
        let text = text.replace('\n', line_end(json, range.start));
        out.replace_range(range, &text);
    }
    (serde_json::from_str::<Value>(&out).ok()? == *new).then_some(out)
}

fn newline(page: &str) -> &'static str {
    if page.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    }
}

fn line_end(text: &str, at: usize) -> &'static str {
    let next = text[at..].find('\n').map(|i| at + i);
    match next.or_else(|| text[..at].rfind('\n')) {
        Some(end) if text[..end].ends_with('\r') => "\r\n",
        Some(_) => "\n",
        None => newline(text),
    }
}

fn blank_before(head: &str, nl: &str) -> String {
    match head.split_inclusive('\n').next_back() {
        None => String::new(),
        Some(last) if !last.ends_with('\n') => format!("{nl}{nl}"),
        Some(last) if last.trim().is_empty() => String::new(),
        Some(_) => nl.to_string(),
    }
}

fn block_of(page: &str) -> Option<Range<usize>> {
    map::fence_spans(page).ok()?.into_iter().next()
}

pub(crate) fn with_block(page: &str, value: &Value) -> Option<String> {
    let nl = newline(page);
    if let Some(span) = block_of(page) {
        let body = patched(&page[span.clone()], value)?;
        let mut out = page.to_string();
        out.replace_range(span, &body);
        return Some(out);
    }
    let json = serde_json::to_string_pretty(value).ok()?;
    let fence = format!("```json bee-map\n{json}\n```\n").replace('\n', nl);
    let at = sections(page).into_iter().find(|s| s.title.starts_with(&DRIVING.to_lowercase())).map_or(page.len(), |s| s.end);
    let (head, tail) = page.split_at(at);
    let lead = blank_before(head, nl);
    let gap = if tail.is_empty() { "" } else { nl };
    Some(format!("{head}{lead}{fence}{gap}{tail}"))
}

struct Section {
    title: String,
    level: usize,
    body: usize,
    end: usize,
}

fn lines_of(page: &str) -> impl Iterator<Item = (usize, &str, bool)> {
    let mut at = 0;
    let mut fenced = false;
    page.split_inclusive('\n').map(move |line| {
        let start = at;
        at += line.len();
        let fence = line.trim_start().starts_with("```");
        let inside = fenced || fence;
        if fence {
            fenced = !fenced;
        }
        (start, line, inside)
    })
}

fn sections(page: &str) -> Vec<Section> {
    let mut out: Vec<Section> = Vec::new();
    for (start, line, fenced) in lines_of(page) {
        let level = line.len() - line.trim_start_matches('#').len();
        if fenced || level == 0 || !line[level..].starts_with(' ') {
            continue;
        }
        for open in out.iter_mut().filter(|s| s.end == page.len() && s.level >= level) {
            open.end = start;
        }
        out.push(Section { title: line[level..].trim().to_lowercase(), level, body: start + line.len(), end: page.len() });
    }
    out
}

fn list_line(line: &str) -> bool {
    let line = line.trim_start();
    if line.starts_with("- ") || line.starts_with("* ") || line.starts_with("+ ") {
        return true;
    }
    let digits = line.len() - line.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    digits > 0 && (line[digits..].starts_with(". ") || line[digits..].starts_with(") "))
}

pub(crate) fn add_item(page: &str, heading: &str, item: &str) -> String {
    let nl = newline(page);
    let wanted = heading.to_lowercase();
    let Some(section) = sections(page).into_iter().find(|s| s.title.starts_with(&wanted)) else {
        let lead = blank_before(page, nl);
        return format!("{page}{lead}## {heading}{nl}{nl}{item}{nl}");
    };
    let mut after_list = None;
    let mut open = false;
    for (start, line, fenced) in lines_of(page).filter(|(start, ..)| *start >= section.body && *start < section.end) {
        if fenced || line.trim().is_empty() {
            open = false;
        } else if list_line(line) || (open && line.starts_with(char::is_whitespace)) {
            after_list = Some(start + line.len());
            open = true;
        } else {
            open = false;
        }
    }
    let mut out = page.to_string();
    if let Some(at) = after_list {
        let lead = if out[..at].ends_with('\n') { "" } else { nl };
        out.insert_str(at, &format!("{lead}{item}{nl}"));
        return out;
    }
    let mut at = section.body;
    let blank = page[at..].split_inclusive('\n').next().filter(|l| l.trim().is_empty() && l.ends_with('\n'));
    let lead = match blank {
        Some(line) => {
            at += line.len();
            String::new()
        }
        None => nl.to_string(),
    };
    let tail = if page[at..].is_empty() || page[at..].starts_with(['\r', '\n']) { "" } else { nl };
    let start = if out[..at].ends_with('\n') { "" } else { nl };
    out.insert_str(at, &format!("{start}{lead}{item}{nl}{tail}"));
    out
}

fn holds(page: &str, heading: &str, text: &str) -> bool {
    let plain = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    let wanted = heading.to_lowercase();
    let needle = plain(text);
    sections(page).into_iter().filter(|s| s.title.starts_with(&wanted)).any(|s| plain(&page[s.body..s.end]).contains(&needle))
}

fn strings(value: Option<&Value>) -> Vec<String> {
    value.and_then(Value::as_array).into_iter().flatten().filter_map(|v| v.as_str().map(str::to_string)).collect()
}

fn union(object: &mut Map<String, Value>, key: &str, more: &[String]) -> bool {
    let mut have = strings(object.get(key));
    let before = have.len();
    for text in more {
        if !have.contains(text) {
            have.push(text.clone());
        }
    }
    if have.len() == before {
        return false;
    }
    object.insert(key.to_string(), json!(have));
    true
}

fn criterion_key(line: &str) -> Option<&str> {
    let (key, _) = line.split_once(": ")?;
    (key.contains('/') && key.contains('#') && !key.contains(char::is_whitespace)).then_some(key)
}

fn parsed(value: &Value) -> Option<map::Behavior> {
    let page = map::parse(&format!("```json bee-map\n{}\n```\n", json!({"behaviors": [value]})));
    match page.body {
        Body::Block(block) => block.behaviors.into_iter().next(),
        Body::NoData | Body::Invalid(_) => None,
    }
}

fn dead_checks(name: &str, before: &Map<String, Value>, after: &Map<String, Value>) -> Vec<MapGap> {
    let listed = |block: &Map<String, Value>| block.get("behaviors").and_then(Value::as_array).cloned().unwrap_or_default();
    let old = listed(before);
    let mut out = Vec::new();
    for value in listed(after) {
        let Some(now) = parsed(&value) else { continue };
        let known: Vec<String> = old.iter().find(|was| was["id"] == value["id"]).and_then(parsed).into_iter().flat_map(|b| b.checks).map(|c| c.id).collect();
        for check in now.checks.iter().filter(|c| !known.contains(&c.id) && !can_give_pass(Some(c.method), &c.expect)) {
            let detail = format!("check {} can never pass: an exit code alone proves nothing; add `contains`, `json` with `equals`, or `same_as` to its expect", check.id);
            out.push(MapGap { feature: name.to_string(), behavior: Some(now.id.clone()), detail, note: Note::DeadCheck });
        }
    }
    out
}

fn filled(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::String(text)) => !text.trim().is_empty(),
        Some(Value::Array(items)) => !items.is_empty(),
        Some(_) => true,
    }
}

struct Change {
    object: Map<String, Value>,
    fields: Vec<String>,
}

impl Change {
    fn set(&mut self, key: &str, value: Value) {
        if self.object.get(key) != Some(&value) {
            self.object.insert(key.to_string(), value);
            self.fields.push(key.to_string());
        }
    }
}

struct Held {
    field: String,
    from: Value,
    to: Value,
}

struct Sorted {
    free: Change,
    all: Change,
    held: Vec<Held>,
    notes: Vec<String>,
}

impl Sorted {
    fn free(&mut self, key: &str, value: Value) {
        self.free.set(key, value.clone());
        self.all.set(key, value);
    }

    fn hold(&mut self, field: &str, key: &str, from: Value, to: Value, whole: Value) {
        self.all.set(key, whole);
        self.held.push(Held { field: field.to_string(), from, to });
    }
}

fn number(checks: &[Value], wanted: &Check) -> Option<usize> {
    match &wanted.id {
        Some(id) => checks.iter().enumerate().position(|(i, c)| c["id"].as_str().map(str::trim).map_or_else(|| (i + 1).to_string() == id.trim(), |have| have == id.trim())),
        None => wanted.run.as_ref().and_then(|run| checks.iter().position(|c| c["run"].as_str() == Some(run))),
    }
}

fn same_items(a: &[Value], b: &[Value]) -> bool {
    a.len() == b.len() && a.iter().all(|item| b.contains(item)) && b.iter().all(|item| a.contains(item))
}

fn added_to(old: &[Value], new: &[Value]) -> Option<Value> {
    let (was, now) = (map::expects(Some(old.to_vec())).ok()?, map::expects(Some(new.to_vec())).ok()?);
    only_adds(&now, &was).then(|| {
        let added = new.iter().zip(&now).filter(|(_, item)| !was.contains(item)).map(|(value, _)| value);
        Value::Array(old.iter().chain(added).cloned().collect())
    })
}

fn merge_check(have: &mut Value, wanted: &Check, origin: &Origin, held: &mut Vec<Held>, all: &mut Value, notes: &mut Vec<String>) {
    let Ok(Value::Object(wanted_map)) = serde_json::to_value(wanted) else { return };
    let name = have["id"].as_str().unwrap_or("?").to_string();
    for (key, value) in wanted_map {
        let was = have.get(&key).cloned().unwrap_or(Value::Null);
        if was == value {
            continue;
        }
        match key.as_str() {
            "id" => {}
            "expect" => {
                let old = was.as_array().cloned().unwrap_or_default();
                let new = value.as_array().cloned().unwrap_or_default();
                if same_items(&old, &new) {
                    continue;
                }
                all[&key] = value.clone();
                if old.is_empty() && matches!(origin, Origin::Cell(_)) {
                    have[&key] = value;
                } else if let Some(joined) = added_to(&old, &new) {
                    have[&key] = joined.clone();
                    all[&key] = joined;
                } else {
                    held.push(Held { field: format!("checks.{name}.expect"), from: was, to: value });
                }
            }
            "method" | "stage" => match origin {
                Origin::Cell(_) => {
                    have[&key] = value.clone();
                    all[&key] = value;
                }
                Origin::Report | Origin::Survey => notes.push(format!("checks.{name}.{key} of a report is not written over the present one")),
            },
            _ => {
                have[&key] = value.clone();
                all[&key] = value;
            }
        }
    }
}

fn sort_changes(present: &Map<String, Value>, block_paths: &[String], wanted: &Behavior, origin: &Origin) -> Sorted {
    let start = || Change { object: present.clone(), fields: Vec::new() };
    let mut out = Sorted { free: start(), all: start(), held: Vec::new(), notes: Vec::new() };
    let cell = match origin {
        Origin::Cell(cell) => Some(cell),
        Origin::Report | Origin::Survey => None,
    };
    if let Some(line) = &wanted.line {
        out.free("line", json!(line));
    }
    if let Some(observe) = &wanted.observe {
        out.free("observe", json!(observe));
    }
    if !wanted.paths.is_empty() {
        let own = strings(present.get("paths"));
        let mut paths = if own.is_empty() { block_paths.to_vec() } else { own.clone() };
        let before = paths.len();
        for path in &wanted.paths {
            if !paths.contains(path) {
                paths.push(path.clone());
            }
        }
        if paths.len() > before {
            out.free("paths", json!(paths));
        }
    }
    let had = strings(present.get("criteria"));
    let (mut free, mut all) = (had.clone(), had.clone());
    for line in &wanted.criteria {
        if had.contains(line) {
            continue;
        }
        match cell {
            Some(cell) => {
                let own = criterion_key(line).filter(|key| cell.owns(key));
                let place = own.and_then(|key| free.iter().position(|have| criterion_key(have) == Some(key)));
                for list in [&mut free, &mut all] {
                    match place {
                        Some(at) => list[at] = line.clone(),
                        None => list.push(line.clone()),
                    }
                }
            }
            None => {
                all.push(line.clone());
                out.held.push(Held { field: "criteria".to_string(), from: json!(had), to: json!(line) });
            }
        }
    }
    if free != had {
        out.free.set("criteria", json!(free));
    }
    if all != had {
        out.all.set("criteria", json!(all));
    }
    let business = [
        ("result", wanted.result.as_ref().map(|v| json!(v))),
        ("risk", wanted.risk.map(|v| json!(v))),
        ("e2e", wanted.e2e.as_ref().map(|v| json!(v))),
    ];
    for (key, value) in business {
        let Some(value) = value else { continue };
        let was = present.get(key).cloned().unwrap_or(Value::Null);
        if was == value {
            continue;
        }
        if was.is_null() && cell.is_some() {
            out.free(key, value);
        } else {
            out.hold(key, key, was, value.clone(), value);
        }
    }
    if !wanted.checks.is_empty() {
        let had: Vec<Value> = present.get("checks").and_then(Value::as_array).cloned().unwrap_or_default();
        let (mut free, mut all) = (had.clone(), had.clone());
        for check in &wanted.checks {
            match number(&had, check) {
                Some(at) => merge_check(&mut free[at], check, origin, &mut out.held, &mut all[at], &mut out.notes),
                None => {
                    let mut new = check.clone();
                    if new.id.is_none() {
                        new.id = Some((free.len() + 1..).map(|n| n.to_string()).find(|n| !free.iter().any(|c| c["id"].as_str() == Some(n))).unwrap_or_default());
                    }
                    free.push(json!(new));
                    all.push(json!(new));
                }
            }
        }
        if free != had {
            out.free.set("checks", json!(free));
        }
        if all != had {
            out.all.set("checks", json!(all));
        }
    }
    out
}

pub(crate) enum Settled {
    Named(String),
    Bare,
    Outside,
    Unclear(Unclear),
}

pub(crate) struct Page<'a> {
    pub(crate) name: &'a str,
    pub(crate) text: Option<&'a str>,
}

pub(crate) struct Offer<'a> {
    pub(crate) proposal: &'a Proposal,
    pub(crate) retire: Vec<&'a Decided>,
    pub(crate) origin: &'a Origin,
    pub(crate) covered: &'a BTreeSet<String>,
    pub(crate) title: &'a str,
    pub(crate) outward: &'a dyn Fn(&str) -> Option<String>,
    pub(crate) settle: &'a dyn Fn(&Entry) -> Settled,
}

fn skeleton(title: &str, summary: Option<&str>) -> String {
    let summary = summary.map_or_else(String::new, |text| format!("{}\n\n", text.trim()));
    format!("# {}\n\n{summary}## {SUB_FEATURES}\n\n## {HOW_TO} (user POV)\n\n## {DRIVING}\n\n## {GOTCHAS}\n\n- None known yet.\n", title.trim())
}

struct Merge<'a> {
    name: &'a str,
    offer: &'a Offer<'a>,
    block: Map<String, Value>,
    actions: Vec<Action>,
    gaps: Vec<MapGap>,
    lines: Vec<String>,
    subs: Vec<(String, Option<String>)>,
}

impl Merge<'_> {
    fn gap(&mut self, behavior: &str, detail: String, note: Note) {
        self.gaps.push(MapGap { feature: self.name.to_string(), behavior: Some(behavior.to_string()), detail, note });
    }

    fn waits(&mut self, behavior: &str, fields: Vec<String>, token: Option<String>) {
        let detail = format!("{} come only from an approved cell; token {}; {NOTE_ONLY}", fields.join(", "), token.as_deref().unwrap_or_default());
        self.gap(behavior, detail, Note::Waits { fields, token });
    }

    fn behaviors(&self) -> Vec<Value> {
        self.block.get("behaviors").and_then(Value::as_array).cloned().unwrap_or_default()
    }

    fn put(&mut self, at: Option<usize>, value: Value) {
        let mut behaviors = self.behaviors();
        match at {
            Some(at) => behaviors[at] = value,
            None => behaviors.push(value),
        }
        self.block.insert("behaviors".to_string(), Value::Array(behaviors));
    }

    fn find(&self, id: &str) -> Option<usize> {
        self.behaviors().iter().position(|b| b["id"].as_str().map(str::trim) == Some(id))
    }

    fn allowed(&mut self, wanted: &Behavior) -> Behavior {
        let mut wanted = wanted.clone();
        let id = wanted.id.to_string();
        let mut kept = Vec::new();
        for check in std::mem::take(&mut wanted.checks) {
            let refused = [&check.run, &check.ready].into_iter().flatten().find_map(|command| (self.offer.outward)(command).map(|what| (what, command.clone())));
            match refused {
                None => kept.push(check),
                Some((what, command)) => {
                    let mut action = Action::new(Act::Blocked, self.name, Some(&id), format!("run_refused: `{what}` acts outside the project, so the check is not written"));
                    action.fields = vec!["checks".to_string()];
                    action.to = json!(command);
                    self.actions.push(action);
                }
            }
        }
        wanted.checks = kept;
        wanted
    }

    fn entries(&mut self, id: &str, wanted: &[Entry], present: &[Entry]) -> Vec<Entry> {
        let mut added: Vec<Entry> = Vec::new();
        for entry in wanted {
            let held = |added: &[Entry], entry: &Entry| present.iter().chain(added).any(|have| have.same(entry));
            if held(&added, entry) {
                continue;
            }
            let bare = Entry { file: entry.file.clone(), symbol: None };
            let found = match (self.offer.settle)(entry) {
                Settled::Named(full) => Entry { file: entry.file.clone(), symbol: Some(full) },
                Settled::Bare => bare,
                Settled::Outside => {
                    let why = format!("invalid_proposal: entry_points file \"{}\" leads outside the project", entry.file);
                    self.actions.push(Action::new(Act::Blocked, self.name, Some(id), why));
                    continue;
                }
                Settled::Unclear(unclear) => {
                    let named: Vec<&Entry> = present.iter().chain(&added).filter(|have| have.file == entry.file && have.symbol.is_some()).collect();
                    if !named.is_empty() {
                        let mut action = Action::new(Act::NeedsReview, self.name, Some(id), format!("{}: {}", entry.label(), unclear.detail()));
                        action.fields = vec!["entry_points".to_string()];
                        action.from = json!(named);
                        action.to = json!(entry);
                        self.actions.push(action);
                        continue;
                    }
                    self.gap(id, format!("entry_points {} is written without the symbol: {}", entry.label(), unclear.detail()), Note::Plain);
                    bare
                }
            };
            if held(&added, &found) {
                continue;
            }
            if present.len() + added.len() >= ENTRY_LIMIT {
                self.gap(id, format!("entry_points {} is not written: a behavior holds at most {ENTRY_LIMIT} items", found.label()), Note::Plain);
                continue;
            }
            added.push(found);
        }
        added
    }

    fn create(&mut self, wanted: Behavior) {
        let id = wanted.id.to_string();
        let mut new = wanted.clone();
        new.entry_points = self.entries(&id, &wanted.entry_points, &[]);
        let mut left: Vec<String> = Vec::new();
        if !matches!(self.offer.origin, Origin::Cell(_)) {
            let token = parsed(&json!(new)).map(|full| {
                let mut bare = full.clone();
                bare.criteria.clear();
                bare.result = None;
                bare.risk = None;
                bare.e2e = None;
                Token::changed(self.name, &bare, &full).to_string()
            });
            if !token.as_ref().is_some_and(|t| self.offer.covered.contains(t)) {
                if !std::mem::take(&mut new.criteria).is_empty() {
                    left.push("criteria".to_string());
                }
                if new.result.take().is_some() {
                    left.push("result".to_string());
                }
                if new.risk.take().is_some() {
                    left.push("risk".to_string());
                }
                if new.e2e.take().is_some() {
                    left.push("e2e".to_string());
                }
                if !left.is_empty() {
                    self.waits(&id, left.clone(), token);
                }
            }
        }
        let mut action = Action::new(Act::Create, self.name, Some(&id), "a new behavior");
        let value = json!(new);
        action.fields = value.as_object().into_iter().flatten().map(|(k, _)| k.clone()).filter(|k| k != "id").collect();
        action.to = value.clone();
        self.actions.push(action);
        let missing: Vec<String> = ["line", "criteria", "result", "risk", "checks"].into_iter().filter(|k| !filled(value.get(*k)) && !left.iter().any(|l| l == k)).map(str::to_string).collect();
        if !missing.is_empty() {
            self.gap(&id, format!("nobody gave {}", missing.join(", ")), Note::Missing(missing));
        }
        if let Some(line) = &new.line {
            self.lines.push(line.clone());
        }
        let said = new.criteria.first().map(|c| criterion_key(c).and_then(|key| c[key.len()..].strip_prefix(": ")).unwrap_or(c).to_string());
        self.subs.push((id, said.or_else(|| new.result.clone())));
        self.put(None, value);
    }

    fn update(&mut self, at: usize, wanted: Behavior) {
        let id = wanted.id.to_string();
        let Some(Value::Object(present)) = self.behaviors().get(at).cloned() else { return };
        let block_paths = strings(self.block.get("paths"));
        let mut sorted = sort_changes(&present, &block_paths, &wanted, self.offer.origin);
        let mut held: Vec<Value> = present.get("entry_points").and_then(Value::as_array).cloned().unwrap_or_default();
        let known: Vec<Entry> = held.iter().filter_map(|item| serde_json::from_value(item.clone()).ok()).collect();
        let added = self.entries(&id, &wanted.entry_points, &known);
        if !added.is_empty() {
            held.extend(added.iter().map(|entry| json!(entry)));
            sorted.free("entry_points", Value::Array(held));
        }
        for note in &sorted.notes {
            self.gap(&id, note.clone(), Note::Plain);
        }
        let token = (!sorted.held.is_empty())
            .then(|| Some(Token::changed(self.name, &parsed(&Value::Object(present.clone()))?, &parsed(&Value::Object(sorted.all.object.clone()))?)))
            .flatten()
            .map(|token| token.to_string());
        let covered = token.as_ref().is_some_and(|t| self.offer.covered.contains(t));
        let change = if covered { sorted.all } else { sorted.free };
        let changes = sorted.held.iter().any(|h| filled(Some(&h.from)));
        if !covered && !changes && !sorted.held.is_empty() {
            self.waits(&id, sorted.held.iter().map(|h| h.field.clone()).collect(), token.clone());
        }
        if changes && !covered {
            let mut action = Action::new(Act::NeedsDecision, self.name, Some(&id), "a business value is not written from a report; only the owner confirms it, and bee has no channel for that now");
            action.fields = sorted.held.iter().map(|h| h.field.clone()).collect();
            action.from = sorted.held.iter().map(|h| (h.field.clone(), h.from.clone())).collect::<Map<_, _>>().into();
            action.to = sorted.held.iter().map(|h| (h.field.clone(), h.to.clone())).collect::<Map<_, _>>().into();
            action.token = token.clone();
            self.actions.push(action);
        }
        if change.fields.is_empty() {
            if covered || !changes {
                self.actions.push(Action::new(Act::Keep, self.name, Some(&id), "the page holds it"));
            }
            return;
        }
        let mut action = Action::new(Act::Update, self.name, Some(&id), if covered { NOTE_ONLY } else { "new or technical values" });
        action.from = change.fields.iter().map(|k| (k.clone(), present.get(k).cloned().unwrap_or(Value::Null))).collect::<Map<_, _>>().into();
        action.to = change.fields.iter().map(|k| (k.clone(), change.object[k].clone())).collect::<Map<_, _>>().into();
        action.fields = change.fields.clone();
        action.token = covered.then_some(token).flatten();
        self.actions.push(action);
        if change.fields.iter().any(|f| f == "line")
            && let Some(line) = &wanted.line
        {
            self.lines.push(line.clone());
        }
        self.put(Some(at), Value::Object(change.object));
    }

    fn retire(&mut self, decided: &Decided) {
        let id = decided.behavior.behavior.to_string();
        let Some(at) = self.find(&id) else {
            self.actions.push(Action::new(Act::Blocked, self.name, Some(&id), "decided names a behavior that the page does not hold"));
            return;
        };
        let Some(Value::Object(mut present)) = self.behaviors().get(at).cloned() else { return };
        let mut criteria = strings(present.get("criteria"));
        if criteria.iter().any(|c| c.trim_start().starts_with(DEPRECATED)) {
            self.actions.push(Action::new(Act::Keep, self.name, Some(&id), "the behavior is deprecated already"));
            return;
        }
        let Some(base) = parsed(&Value::Object(present.clone())) else { return };
        let token = Token::lost(self.name, &base).to_string();
        let covered = self.offer.covered.contains(&token);
        let why = if covered { format!("{}; {NOTE_ONLY}", decided.why.trim()) } else { decided.why.trim().to_string() };
        let mut action = Action::new(if covered { Act::Deprecate } else { Act::NeedsDecision }, self.name, Some(&id), why);
        action.fields = vec!["criteria".to_string()];
        action.from = json!(criteria);
        criteria.push(format!("{DEPRECATED} {}", decided.why.trim()));
        action.to = json!(criteria);
        action.token = Some(token);
        self.actions.push(action);
        if covered {
            present.insert("criteria".to_string(), json!(criteria));
            self.put(Some(at), Value::Object(present));
        }
    }
}

pub(crate) fn merge(page: &Page, offer: &Offer) -> Merged {
    let name = page.name;
    let blocked = |why: String| Merged { text: None, actions: vec![Action::new(Act::Blocked, name, None, why)], gaps: Vec::new() };
    let block = match page.text.map(map::parse).map(|p| p.body) {
        Some(Body::Invalid(why)) => return blocked(format!("the page cannot be read, so it is not touched: {why}")),
        Some(Body::Block(_)) => match page.text.and_then(|t| block_of(t).map(|span| &t[span])).and_then(|json| serde_json::from_str::<Value>(json).ok()) {
            Some(Value::Object(block)) => block,
            _ => return blocked("the page cannot be read, so it is not touched".to_string()),
        },
        Some(Body::NoData) | None => Map::new(),
    };
    let before = block.clone();
    let mut merge = Merge { name, offer, block, actions: Vec::new(), gaps: Vec::new(), lines: Vec::new(), subs: Vec::new() };
    let proposal = offer.proposal;
    match offer.origin {
        Origin::Survey => return Merged { text: None, actions: Vec::new(), gaps: Vec::new() },
        Origin::Cell(_) | Origin::Report => {}
    }
    let mut page_fields = Vec::new();
    for (key, more) in [("paths", &proposal.paths), ("depends_on", &proposal.depends_on)] {
        if union(&mut merge.block, key, more) {
            page_fields.push(key.to_string());
        }
    }
    for wanted in &proposal.behaviors {
        let wanted = merge.allowed(wanted);
        match merge.find(wanted.id.as_str()) {
            Some(at) => merge.update(at, wanted),
            None => merge.create(wanted),
        }
    }
    for decided in &offer.retire {
        merge.retire(decided);
    }
    let Merge { block, mut actions, mut gaps, lines, subs, .. } = merge;
    gaps.extend(dead_checks(name, &before, &block));
    if page.text.is_none() {
        if proposal.behaviors.is_empty() && proposal.paths.is_empty() && proposal.depends_on.is_empty() {
            return Merged { text: None, actions, gaps };
        }
        actions.insert(0, Action::new(Act::Create, name, None, "a new page"));
    } else if !page_fields.is_empty() {
        let mut action = Action::new(Act::Update, name, None, "new paths of the page");
        action.fields = page_fields;
        actions.push(action);
    }
    if block == before && page.text.is_some() {
        return Merged { text: None, actions, gaps };
    }
    let mut text = page.text.map_or_else(|| skeleton(offer.title, proposal.summary.as_deref()), str::to_string);
    for (id, what) in &subs {
        if !holds(&text, SUB_FEATURES, &format!("`{id}`")) {
            let what = what.as_ref().map_or_else(String::new, |w| format!(" {}", w.replace(['\r', '\n'], " ")));
            text = add_item(&text, SUB_FEATURES, &format!("- `{id}`{what}"));
        }
    }
    for line in &lines {
        if !holds(&text, HOW_TO, line) {
            text = add_item(&text, HOW_TO, &format!("- {}", line.replace(['\r', '\n'], " ")));
        }
    }
    match with_block(&text, &Value::Object(block)).filter(|out| matches!(map::parse(out).body, Body::Block(_))) {
        Some(out) => Merged { text: Some(out), actions, gaps },
        None => {
            gaps.retain(|gap| gap.note != Note::DeadCheck);
            gaps.push(MapGap { feature: name.to_string(), behavior: None, detail: "the merged block is not readable".to_string(), note: Note::Plain });
            blocked("bee cannot write a readable block from this proposal, so the page is not touched".to_string())
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct Conflict {
    pub(crate) field: String,
    pub(crate) ours: Value,
    pub(crate) theirs: Value,
}

fn keyed(items: &[Value]) -> Vec<(String, Value)> {
    items.iter().enumerate().map(|(i, item)| (item.get("id").and_then(Value::as_str).map_or_else(|| (i + 1).to_string(), str::to_string), item.clone())).collect()
}

fn three(path: &str, base: Option<&Value>, ours: Option<&Value>, theirs: Option<&Value>, out: &mut Vec<Conflict>) -> Option<Value> {
    if ours == theirs || theirs == base {
        return ours.cloned();
    }
    if ours == base {
        return theirs.cloned();
    }
    let key = path.rsplit('.').next().unwrap_or(path);
    let conflict = |out: &mut Vec<Conflict>| {
        out.push(Conflict { field: path.to_string(), ours: ours.cloned().unwrap_or(Value::Null), theirs: theirs.cloned().unwrap_or(Value::Null) });
        ours.cloned()
    };
    match (ours, theirs) {
        (Some(Value::Object(a)), Some(Value::Object(b))) => {
            let was = base.and_then(Value::as_object);
            let mut merged = Map::new();
            let mut keys: Vec<&String> = a.keys().collect();
            keys.extend(b.keys().filter(|k| !a.contains_key(*k)));
            for key in keys {
                let at = if path.is_empty() { key.clone() } else { format!("{path}.{key}") };
                if let Some(value) = three(&at, was.and_then(|w| w.get(key)), a.get(key), b.get(key), out) {
                    merged.insert(key.clone(), value);
                }
            }
            Some(Value::Object(merged))
        }
        (Some(Value::Array(a)), Some(Value::Array(b))) if matches!(key, "behaviors" | "checks") => {
            let was = keyed(base.and_then(Value::as_array).map_or(&[][..], Vec::as_slice));
            let (a, b) = (keyed(a), keyed(b));
            let get = |list: &[(String, Value)], id: &str| list.iter().find(|(k, _)| k == id).map(|(_, v)| v.clone());
            let mut ids: Vec<&String> = a.iter().map(|(k, _)| k).collect();
            ids.extend(b.iter().map(|(k, _)| k).filter(|k| get(&a, k).is_none()));
            let merged = ids
                .into_iter()
                .filter_map(|id| three(&format!("{path}[{id}].{key}-item"), get(&was, id).as_ref(), get(&a, id).as_ref(), get(&b, id).as_ref(), out))
                .collect();
            Some(Value::Array(merged))
        }
        (Some(Value::Array(a)), Some(Value::Array(b))) if matches!(key, "criteria" | "paths" | "depends_on" | "entry_points") => {
            let was: Vec<Value> = base.and_then(Value::as_array).cloned().unwrap_or_default();
            let keyed_line = |v: &Value| v.as_str().and_then(criterion_key).map(str::to_string);
            let added = |side: &[Value], other: &[Value]| side.iter().any(|v| !was.contains(v) && !other.contains(v));
            let rewrote_one_line = was.iter().any(|v| keyed_line(v).is_none() && !a.contains(v) && !b.contains(v));
            if key == "criteria" && rewrote_one_line && added(a, b) && added(b, a) {
                return conflict(out);
            }
            let mut merged: Vec<Value> = a.iter().filter(|v| !was.contains(v) || b.contains(v)).cloned().collect();
            for value in b.iter().filter(|v| !was.contains(v) && !a.contains(v)) {
                if keyed_line(value).is_some_and(|key| merged.iter().any(|m| keyed_line(m).as_deref() == Some(key.as_str()))) {
                    return conflict(out);
                }
                merged.push(value.clone());
            }
            if key == "entry_points" && merged.len() > ENTRY_LIMIT {
                return conflict(out);
            }
            Some(Value::Array(merged))
        }
        _ => conflict(out),
    }
}

fn prose(page: &str) -> String {
    let mut out = page.to_string();
    if let Some(span) = block_of(page) {
        let start = page[..span.start].trim_end_matches(['\r', '\n']).rfind('\n').map_or(0, |i| i + 1);
        let end = page[span.end..].find('\n').map_or(page.len(), |i| span.end + i + 1);
        out.replace_range(start..end, "");
    }
    out
}

fn words(text: &str) -> Vec<&str> {
    text.lines().map(str::trim_end).filter(|l| !l.is_empty()).collect()
}

fn keeps_all(base: &str, side: &str) -> bool {
    let mut lines = words(side).into_iter();
    words(base).into_iter().all(|wanted| lines.any(|line| line == wanted))
}

fn join_lists(base: &str, ours: &str, theirs: &str) -> Option<String> {
    if !keeps_all(base, ours) || !keeps_all(base, theirs) {
        return None;
    }
    let was = words(base);
    let mut out = ours.to_string();
    let mut heading = String::new();
    for (_, line, fenced) in lines_of(theirs) {
        let line = line.trim_end();
        let level = line.len() - line.trim_start_matches('#').len();
        if !fenced && level > 0 && line[level..].starts_with(' ') {
            heading = line[level..].trim().to_string();
            continue;
        }
        if line.is_empty() || was.contains(&line) || words(&out).contains(&line) {
            continue;
        }
        if fenced || !list_line(line) || heading.is_empty() {
            return None;
        }
        out = add_item(&out, &heading, line);
    }
    Some(out)
}

pub(crate) fn merge_pages(base: &str, ours: &str, theirs: &str) -> Result<String, Vec<Conflict>> {
    if ours == theirs || theirs == base {
        return Ok(ours.to_string());
    }
    if ours == base {
        return Ok(theirs.to_string());
    }
    let whole = |field: &str| vec![Conflict { field: field.to_string(), ours: json!(ours), theirs: json!(theirs) }];
    let value = |page: &str| -> Result<Option<Value>, Vec<Conflict>> {
        let spans = map::fence_spans(page).map_err(|_| whole("page"))?;
        match spans.as_slice() {
            [] => Ok(None),
            [one] => serde_json::from_str(&page[one.clone()]).map(Some).map_err(|_| whole("block")),
            _ => Err(whole("block")),
        }
    };
    let (was, mine, other) = (value(base)?, value(ours)?, value(theirs)?);
    let mut conflicts = Vec::new();
    let block = three("", was.as_ref(), mine.as_ref(), other.as_ref(), &mut conflicts);
    let text = if prose(theirs) == prose(base) {
        ours.to_string()
    } else if prose(ours) == prose(base) {
        theirs.to_string()
    } else {
        match join_lists(&prose(base), ours, &prose(theirs)) {
            Some(text) => text,
            None => {
                conflicts.push(Conflict { field: "text".to_string(), ours: json!(prose(ours)), theirs: json!(prose(theirs)) });
                ours.to_string()
            }
        }
    };
    if !conflicts.is_empty() {
        return Err(conflicts);
    }
    match block {
        Some(block) => with_block(&text, &block).ok_or_else(|| whole("block")),
        None => Ok(text),
    }
}

pub(crate) struct UpkeepFacts {
    pub(crate) gaps: Vec<(String, String)>,
    pub(crate) old_pages: Vec<String>,
    pub(crate) stale: Vec<String>,
    pub(crate) checked: usize,
    pub(crate) failed: Vec<String>,
    pub(crate) missing: Vec<String>,
    pub(crate) full_passed: bool,
    pub(crate) content: Vec<(String, Vec<u8>)>,
}

fn passed_full(store: &std::path::Path) -> bool {
    let runs = store.join(".bee").join(crate::verbs::verdict::RUN_DIR);
    std::fs::read_dir(runs).into_iter().flatten().flatten().any(|run| {
        std::fs::read(run.path().join("record.json"))
            .ok()
            .and_then(|raw| serde_json::from_slice::<Value>(&raw).ok())
            .is_some_and(|r| r["stage"] == "full" && matches!(super::super::conclusion_of(&r), Some("local_pass" | "verified")))
    })
}

impl UpkeepFacts {
    pub(crate) fn open_points(&self) -> Vec<(Option<String>, String)> {
        let gaps = self.gaps.iter().map(|(at, detail)| (Some(at.clone()), format!("gap {at}: {detail}")));
        let stale = self.stale.iter().map(|at| (Some(at.clone()), format!("stale {at}")));
        let failed = self.failed.iter().map(|at| ((!at.starts_with("conclusion ")).then(|| at.clone()), format!("failed {at}")));
        let missing = self.missing.iter().map(|at| (Some(at.clone()), format!("missing {at}")));
        gaps.chain(stale).chain(failed).chain(missing).collect()
    }
}

fn missing_in(store: &std::path::Path, run_id: &str) -> Vec<String> {
    let path = store.join(".bee").join(crate::verbs::verdict::RUN_DIR).join(run_id).join("record.json");
    let record = std::fs::read(path).ok().and_then(|raw| serde_json::from_slice::<Value>(&raw).ok()).unwrap_or_default();
    let text = |item: &Value, key: &str| item[key].as_str().unwrap_or("?").to_string();
    record["missing"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|item| item["state"] != "failed")
        .map(|item| format!("{}/{}/{}", text(item, "feature"), text(item, "behavior"), text(item, "check")))
        .collect()
}

impl super::Overview {
    pub(crate) fn upkeep_facts(root: &std::path::Path) -> UpkeepFacts {
        let tree = super::apply::read(root);
        let store = super::main_of(root);
        let (_, behaviors) = super::state::states(root, &store, &tree.pages, &tree.files, None);
        let gaps: Vec<(String, String)> = super::open_quality(&tree).into_iter().map(|g| (g.behavior.map_or_else(|| g.feature.clone(), |b| format!("{}/{b}", g.feature)), g.detail)).collect();
        let checked = behaviors
            .iter()
            .filter(|state| state.state != super::State::Deprecated)
            .filter(|state| matches!(tree.pages.get(&state.feature).map(|page| &page.body), Some(map::Body::Block(block)) if block.behaviors.iter().any(|b| b.id == state.behavior && !b.checks.is_empty())))
            .count();
        let dir = format!("{}/", super::apply::skill_dir());
        let full = super::super::upkeep::newest_full(&store);
        let (failed, missing) = full.map(|run| (run.failed, missing_in(&store, &run.run_id))).unwrap_or_default();
        let stale: Vec<String> = behaviors.iter().filter(|b| b.state == super::State::Stale).map(|b| format!("{}/{}", b.feature, b.behavior)).collect();
        let open: Vec<(&str, Option<&str>)> = gaps
            .iter()
            .map(|(at, _)| at)
            .chain(stale.iter().chain(&failed).chain(&missing))
            .map(|at| {
                let mut parts = at.split('/');
                (parts.next().unwrap_or_default(), parts.next())
            })
            .collect();
        let mut watched: Vec<&map::Pattern> = Vec::new();
        for (name, page) in &tree.pages {
            let map::Body::Block(block) = &page.body else { continue };
            for behavior in &block.behaviors {
                if open.iter().any(|(feature, id)| feature == name && id.is_none_or(|id| id == behavior.id)) {
                    watched.extend(block.paths_of(behavior));
                }
            }
        }
        let counted = |file: &str| file.starts_with(&dir) || (!file.starts_with(".bee/") && watched.iter().any(|p| p.matches(file)));
        let content = tree.files.iter().filter(|f| counted(f)).map(|f| (f.clone(), std::fs::read(root.join(f)).unwrap_or_default())).collect();
        let old_pages = super::old_pages(&tree).cloned().collect();
        UpkeepFacts { gaps, old_pages, stale, checked, failed, missing, full_passed: passed_full(&store), content }
    }
}
