use super::model::{Answer, Gap, Reason};
use super::paths;
use super::text::{Source, Unit};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeSet;

#[derive(Serialize)]
struct Symbol {
    path: String,
    kind: &'static str,
    start_line: usize,
    end_line: usize,
    depth: usize,
}

fn kind(number: u64) -> &'static str {
    const KINDS: [&str; 26] = [
        "file", "module", "namespace", "package", "class", "method", "property", "field", "constructor", "enum", "interface", "function",
        "variable", "constant", "string", "number", "boolean", "array", "object", "key", "null", "enum_member", "struct", "event",
        "operator", "type_parameter",
    ];
    usize::try_from(number).ok().and_then(|n| KINDS.get(n.checked_sub(1)?)).copied().unwrap_or("symbol")
}

fn unnamed(name: &str) -> bool {
    name.is_empty() || name.starts_with('<') || name.ends_with(" callback")
}

struct Walk<'a> {
    source: Source<'a>,
    unit: Unit,
    symbols: Vec<Symbol>,
    unnamed: usize,
    mismatch: bool,
}

impl Walk<'_> {
    fn span(&self, range: &Value) -> Option<(usize, usize)> {
        let point = |end: &str| {
            let at = range.get(end)?;
            let line = usize::try_from(at.get("line")?.as_u64()?).ok()?;
            let character = usize::try_from(at.get("character")?.as_u64()?).ok()?;
            self.source.offset(self.unit, line, character)
        };
        Some((point("start")?, point("end")?))
    }

    fn visit(&mut self, nodes: &Value, parents: &mut Vec<String>) -> Result<(), Reason> {
        let mut ordered: Vec<(usize, usize, &Value)> = Vec::new();
        for node in nodes.as_array().into_iter().flatten() {
            let name = node.get("name").and_then(Value::as_str).ok_or(Reason::BackendFailed)?;
            match self.span(node.get("range").ok_or(Reason::BackendFailed)?) {
                Some((start, end)) => ordered.push((start, end, node)),
                None if unnamed(name) => self.unnamed += 1,
                None => self.mismatch = true,
            }
        }
        ordered.sort_by_key(|(start, end, _)| (*start, *end));
        for (start, end, node) in ordered {
            let name = node["name"].as_str().unwrap_or_default();
            let children = node.get("children").unwrap_or(&Value::Null);
            if unnamed(name) {
                self.unnamed += 1;
                self.visit(children, parents)?;
                continue;
            }
            let named = node
                .get("selectionRange")
                .and_then(|r| self.span(r))
                .and_then(|(from, to)| self.source.slice(from, to))
                .is_some_and(|slice| slice.contains(name));
            if !named {
                self.mismatch = true;
                continue;
            }
            parents.push(name.to_string());
            self.symbols.push(Symbol {
                path: parents.join("."),
                kind: kind(node.get("kind").and_then(Value::as_u64).unwrap_or(0)),
                start_line: self.source.line(start),
                end_line: self.source.last_line(start, end),
                depth: parents.len() - 1,
            });
            self.visit(children, parents)?;
            parents.pop();
        }
        Ok(())
    }
}

fn query_digest(file: &str) -> String {
    paths::digest(file.as_bytes()).chars().take(16).collect()
}

pub(crate) struct Page {
    offset: usize,
}

impl Page {
    pub(crate) fn of(cursor: Option<&str>, file: &str, version: &str) -> Result<Page, Reason> {
        let Some(cursor) = cursor else { return Ok(Page { offset: 0 }) };
        let parts: Vec<&str> = cursor.split('.').collect();
        let ["c1", "overview", query, offset, seen] = parts.as_slice() else { return Err(Reason::BadCursor) };
        if *query != query_digest(file) {
            return Err(Reason::BadCursor);
        }
        let offset = offset.parse().map_err(|_| Reason::BadCursor)?;
        if *seen != version {
            return Err(Reason::CursorExpired);
        }
        Ok(Page { offset })
    }
}

pub(crate) fn answer(
    raw: &Value,
    text: &str,
    unit: Unit,
    page: Page,
    page_bytes: u64,
    file: &str,
    version: &str,
) -> Result<Answer, Reason> {
    if !raw.is_array() && !raw.is_null() {
        return Err(Reason::BackendFailed);
    }
    let mut walk = Walk { source: Source::new(text), unit, symbols: Vec::new(), unnamed: 0, mismatch: false };
    walk.visit(raw, &mut Vec::new())?;
    let total = walk.symbols.len();
    if page.offset > total {
        return Err(Reason::BadCursor);
    }
    let mut bytes = 0;
    let mut shown = Vec::new();
    for symbol in walk.symbols.iter().skip(page.offset) {
        bytes += serde_json::to_string(symbol).map_or(0, |s| s.len() as u64 + 1);
        if bytes > page_bytes && !shown.is_empty() {
            break;
        }
        shown.push(symbol);
    }
    let next = page.offset + shown.len();
    let cursor = (next < total).then(|| format!("c1.overview.{}.{next}.{version}", query_digest(file)));
    let mut gaps = BTreeSet::new();
    if cursor.is_some() {
        gaps.insert(Gap::PageLimit);
    }
    if walk.mismatch {
        gaps.insert(Gap::PositionMismatch);
    }
    Ok(Answer { data: json!({"symbols": shown, "unnamed": walk.unnamed}), gaps, cursor })
}
