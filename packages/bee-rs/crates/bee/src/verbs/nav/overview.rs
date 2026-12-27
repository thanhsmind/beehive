use super::cursor::Cursor;
use super::model::{Answer, Gap, Reason};
use super::text::{Source, Unit};
use serde::Serialize;
use serde_json::{json, Value};

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Symbol {
    pub(crate) path: String,
    pub(crate) kind: &'static str,
    pub(crate) start_line: usize,
    pub(crate) end_line: usize,
    pub(crate) depth: usize,
    #[serde(skip)]
    pub(crate) name_at: usize,
    #[serde(skip)]
    pub(crate) name_end: usize,
    #[serde(skip)]
    pub(crate) from: usize,
    #[serde(skip)]
    pub(crate) to: usize,
}

impl Symbol {
    pub(crate) fn gives_way(&self) -> bool {
        self.depth > 0 && self.start_line == self.end_line && matches!(self.kind, "variable" | "constant" | "property")
    }

    pub(crate) fn named_by(&self, names: &[&str]) -> bool {
        let mut own = self.path.rsplit('.');
        names.iter().rev().all(|name| own.next() == Some(*name))
    }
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

const OBJECT: u64 = 19;

pub(crate) type Container = fn(&str) -> Option<&str>;

pub(crate) type Member = fn(&str) -> Option<(&str, &str)>;

const METHOD: u64 = 6;

struct Walk<'a> {
    container: Container,
    member: Member,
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

    fn assigned(&self, name: &str, start: usize) -> Option<usize> {
        let line = self.source.line_start(self.source.line(start))?;
        let before = self.source.slice(line, start)?.trim_end();
        let target = before.strip_suffix('=').or_else(|| before.strip_suffix(':'))?.trim_end();
        let at = line + target.strip_suffix(name).map(str::len)?;
        self.source.names(at, name).then_some(at)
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
            let written = node["name"].as_str().unwrap_or_default();
            let method = node.get("kind").and_then(Value::as_u64) == Some(METHOD);
            let (receiver, name) = match method.then(|| (self.member)(written)).flatten() {
                Some((receiver, own)) => (Some(receiver), own),
                None => (None, written),
            };
            let children = node.get("children").unwrap_or(&Value::Null);
            if unnamed(name) {
                self.unnamed += 1;
                self.visit(children, parents)?;
                continue;
            }
            let holder = (node.get("kind").and_then(Value::as_u64) == Some(OBJECT)).then(|| (self.container)(name)).flatten();
            if let Some(holder) = holder {
                parents.push(holder.to_string());
                self.visit(children, parents)?;
                parents.pop();
                continue;
            }
            let selected = node.get("selectionRange").and_then(|r| self.span(r)).and_then(|(from, to)| {
                let held = self.source.slice(from, to)?.find(name)?;
                Some(from + held)
            });
            let named = selected.or_else(|| self.assigned(name, start));
            let Some(name_at) = named else {
                self.mismatch = true;
                continue;
            };
            let outer = parents.len();
            parents.extend(receiver.map(str::to_string));
            parents.push(name.to_string());
            self.symbols.push(Symbol {
                path: parents.join("."),
                kind: kind(node.get("kind").and_then(Value::as_u64).unwrap_or(0)),
                start_line: self.source.line(start),
                end_line: self.source.last_line(start, end),
                depth: parents.len() - 1,
                name_at,
                name_end: name_at + name.len(),
                from: start,
                to: end,
            });
            self.visit(children, parents)?;
            parents.truncate(outer);
        }
        Ok(())
    }
}

pub(crate) struct Outline {
    pub(crate) symbols: Vec<Symbol>,
    pub(crate) unnamed: usize,
    pub(crate) mismatch: bool,
}

pub(crate) fn outline(raw: &Value, text: &str, unit: Unit, (container, member): (Container, Member)) -> Result<Outline, Reason> {
    if !raw.is_array() && !raw.is_null() {
        return Err(Reason::BackendFailed);
    }
    let mut walk = Walk { container, member, source: Source::new(text), unit, symbols: Vec::new(), unnamed: 0, mismatch: false };
    walk.visit(raw, &mut Vec::new())?;
    Ok(Outline { symbols: walk.symbols, unnamed: walk.unnamed, mismatch: walk.mismatch })
}

pub(crate) fn answer(outline: Outline, page: Cursor, page_bytes: u64, version: &str) -> Result<Answer, Reason> {
    let offset = page.offset(version)?;
    let total = outline.symbols.len();
    if offset > total {
        return Err(Reason::BadCursor);
    }
    let mut bytes = 0;
    let mut shown = Vec::new();
    for symbol in outline.symbols.iter().skip(offset) {
        bytes += serde_json::to_string(symbol).map_or(0, |s| s.len() as u64 + 1);
        if bytes > page_bytes && !shown.is_empty() {
            break;
        }
        shown.push(symbol);
    }
    let next = offset + shown.len();
    let mut answer = Answer::complete(json!({"symbols": shown, "unnamed": outline.unnamed}));
    if next < total {
        answer.cursor = Some(page.next(next, version));
        answer.gaps.insert(Gap::PageLimit);
    }
    if outline.mismatch {
        answer.gaps.insert(Gap::PositionMismatch);
    }
    Ok(answer)
}
