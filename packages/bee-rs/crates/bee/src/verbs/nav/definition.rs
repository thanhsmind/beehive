use super::backend::Client;
use crate::onboard::templates::GITATTRIBUTES_BLOCK_PATTERNS;
use super::cursor::{self, Cursor};
use super::model::{Answer, Gap, Reason, Verdict};
use super::overview::{Outline, Symbol};
use super::paths::{Root, Running, GIT_LIMIT};
use super::lang::Group;
use super::text::Source;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::process::Command;

const USES_ASKED: usize = 20;
const SHOWN_CHARS: usize = 160;

pub(crate) struct Question<'a> {
    pub(crate) file: &'a str,
    pub(crate) symbol: &'a str,
    pub(crate) position: Option<(usize, usize)>,
}

impl<'a> Question<'a> {
    pub(crate) fn names(&self) -> Vec<&'a str> {
        self.symbol.split(['.', '/', ':']).filter(|part| !part.is_empty()).collect()
    }

    pub(crate) fn name(&self) -> &'a str {
        self.names().last().copied().unwrap_or(self.symbol)
    }

    pub(crate) fn parts(&self) -> [String; 3] {
        let position = self.position.map_or(String::new(), |(line, column)| format!("{line}:{column}"));
        [self.file.to_string(), self.symbol.to_string(), position]
    }
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Declaration {
    pub(crate) file: String,
    pub(crate) path: String,
    pub(crate) kind: &'static str,
    pub(crate) line: usize,
    pub(crate) column: usize,
    pub(crate) start_line: usize,
    pub(crate) end_line: usize,
    #[serde(skip)]
    pub(crate) name_at: usize,
    #[serde(skip)]
    pub(crate) renamed: Option<String>,
}

impl Declaration {
    fn of(file: &str, source: &Source, symbol: &Symbol) -> Declaration {
        Declaration {
            file: file.to_string(),
            path: symbol.path.clone(),
            kind: symbol.kind,
            line: source.line(symbol.name_at),
            column: source.column(symbol.name_at),
            start_line: symbol.start_line,
            end_line: symbol.end_line,
            name_at: symbol.name_at,
            renamed: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Via {
    Declaration,
    Use,
    Position,
}

pub(crate) enum Found {
    One { declaration: Declaration, via: Via },
    Many { candidates: Vec<Value>, verdict: Verdict },
    Nothing,
}

pub(crate) struct Resolution {
    pub(crate) found: Found,
    pub(crate) anchor: Option<usize>,
    pub(crate) open: Vec<String>,
    pub(crate) external: usize,
    pub(crate) gaps: BTreeSet<Gap>,
}

pub(crate) enum Place {
    Outside,
    Unlisted,
    Inside(String),
}

fn decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let pair = (bytes[at] == b'%').then(|| text.get(at + 1..at + 3)).flatten();
        match pair.and_then(|hex| u8::from_str_radix(hex, 16).ok()) {
            Some(byte) => {
                out.push(byte);
                at += 3;
            }
            None => {
                out.push(bytes[at]);
                at += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub(crate) fn place(client: &Client, uri: &str) -> Place {
    let root: &Root = client.spec.root;
    let Some(path) = uri.strip_prefix("file://") else { return Place::Outside };
    let path = std::path::PathBuf::from(decoded(path));
    let Ok(real) = path.canonicalize() else { return Place::Outside };
    let Some(relative) = crate::path_identity::strip_root_lexical(&real, root.path()) else { return Place::Outside };
    match relative.to_str() {
        Some(name) if root.member(&client.listed, name).is_some() => Place::Inside(name.to_string()),
        _ => Place::Unlisted,
    }
}

pub(crate) fn holders(root: &Root, name: &str) -> Result<Vec<String>, Reason> {
    matching(root, &["-w"], &[name])
}

pub(crate) fn matching(root: &Root, how: &[&str], patterns: &[&str]) -> Result<Vec<String>, Reason> {
    let search = |others: &[&str]| {
        let mut command = Command::new("git");
        command.current_dir(root.path()).args(["grep", "-l", "-z", "-I", "-F"]).args(how).args(others);
        for pattern in patterns {
            command.args(["-e", pattern]);
        }
        Running::of(command.arg("--")).ok_or(Reason::BackendFailed)
    };
    let mut found = BTreeSet::new();
    for child in [search(&[])?, search(&["--untracked"])?] {
        let (code, out) = child.within(GIT_LIMIT).ok_or(Reason::GitHung)?;
        if !matches!(code, Some(0 | 1)) {
            return Err(Reason::BackendFailed);
        }
        found.extend(out.split(|b| *b == 0).filter(|p| !p.is_empty()).filter_map(|p| String::from_utf8(p.to_vec()).ok()).filter(|name| !written_by_bee(name)));
    }
    Ok(found.into_iter().collect())
}

fn written_by_bee(name: &str) -> bool {
    let appended = GITATTRIBUTES_BLOCK_PATTERNS.iter().any(|line| line.split(' ').next() == Some(name));
    appended || (name.starts_with(".bee/cells/") && name.ends_with(".json"))
}

pub(crate) fn ordered(mut names: Vec<String>, first: &str, group: Group) -> Vec<String> {
    names.sort_by_key(|name| (name != first, !group.owns(name), name.clone()));
    names
}

fn position(client: &Client, source: &Source, offset: usize) -> Value {
    let (line, character) = source.position(client.unit, offset);
    json!([line, character])
}

fn shown(line: &str) -> String {
    line.trim().chars().take(SHOWN_CHARS).collect()
}

pub(crate) fn line_shown(source: &Source, line: usize) -> String {
    shown(source.line_text(line))
}

fn candidate(client: &mut Client, declaration: &Declaration) -> Result<Value, Reason> {
    let file = client.load(&declaration.file)?;
    let source = Source::new(&file.content.text);
    let mut value = json!({
        "file": declaration.file,
        "path": declaration.path,
        "kind": declaration.kind,
        "line": declaration.line,
        "column": declaration.column,
    });
    value["text"] = json!(line_shown(&source, declaration.start_line));
    Ok(value)
}

fn many(client: &mut Client, declarations: &[Declaration], verdict: Verdict) -> Result<Found, Reason> {
    let candidates = declarations.iter().map(|d| candidate(client, d)).collect::<Result<_, _>>()?;
    Ok(Found::Many { candidates, verdict })
}

pub(crate) struct Target {
    pub(crate) uri: String,
    pub(crate) line: usize,
    pub(crate) character: usize,
    lines: Option<(usize, usize)>,
    pub(crate) asked: usize,
    empty: bool,
}

pub(crate) fn targets(raw: &Value) -> Vec<Target> {
    let mut found = Vec::new();
    for (asked, answer) in raw.as_array().into_iter().flatten().enumerate() {
        let items = match answer {
            Value::Array(items) => items.iter().collect(),
            Value::Null => Vec::new(),
            one => vec![one],
        };
        for item in items {
            let uri = item["uri"].as_str().or_else(|| item["targetUri"].as_str());
            let range = item.get("targetSelectionRange").or_else(|| item.get("range"));
            let number = |value: &Value| value.as_u64().and_then(|n| usize::try_from(n).ok());
            let start = range.and_then(|r| Some((number(&r["start"]["line"])?, number(&r["start"]["character"])?)));
            let lines = item.get("targetRange").and_then(|r| Some((number(&r["start"]["line"])?, number(&r["end"]["line"])?)));
            let empty = range.is_some_and(|r| r["start"] == r["end"]);
            if let (Some(uri), Some((line, character))) = (uri, start) {
                found.push(Target { uri: uri.to_string(), line, character, lines, asked, empty });
            }
        }
    }
    found
}

const ORIGINALS: usize = 20;

fn originals(client: &mut Client, name: &str, gaps: &mut BTreeSet<Gap>) -> Result<Vec<String>, Reason> {
    let group = client.group();
    let mut names = vec![name.to_string()];
    let mut next = 0;
    while next < names.len() {
        let held = names[next].clone();
        next += 1;
        for file in holders(client.spec.root, &held)? {
            if !group.owns(&file) || !client.listed.contains(&file) {
                continue;
            }
            let Ok(loaded) = client.load(&file) else {
                gaps.insert(Gap::OpenLimit);
                continue;
            };
            let Some(found) = client.reader.originals(Source::new(&loaded.content.text).text(), &held) else {
                return Ok(Vec::new());
            };
            for original in found {
                if names.contains(&original) {
                    continue;
                }
                if names.len() < ORIGINALS {
                    names.push(original);
                } else {
                    gaps.insert(Gap::Renamed);
                }
            }
        }
    }
    names.remove(0);
    Ok(names)
}

struct Followed {
    declarations: Vec<Declaration>,
    anchor: Option<usize>,
}

fn follow(client: &mut Client, ask: &Question, offsets: &[usize], resolution: &mut Resolution) -> Result<Followed, Reason> {
    let mut followed = Followed { declarations: Vec::new(), anchor: offsets.first().copied() };
    if offsets.is_empty() {
        return Ok(followed);
    }
    let file = client.load(ask.file)?;
    let source = Source::new(&file.content.text);
    let positions: Vec<Value> = offsets.iter().map(|at| position(client, &source, *at)).collect();
    let value = client.ask(json!({"op": "definition", "file": ask.file, "open": resolution.open, "positions": positions}))?;
    let mut inside: BTreeMap<String, Vec<Target>> = BTreeMap::new();
    let mut away = BTreeSet::new();
    for target in targets(&value["raw"]) {
        let gap = match place(client, &target.uri) {
            Place::Inside(name) => {
                inside.entry(name).or_default().push(target);
                continue;
            }
            Place::Outside => Gap::OutsideRoot,
            Place::Unlisted => Gap::IgnoredFile,
        };
        resolution.gaps.insert(gap);
        away.insert((target.uri.clone(), target.line, target.character));
    }
    let names: Vec<String> = inside.keys().cloned().collect();
    let outlines = client.outlines(&names)?;
    let mut asked = None;
    let mut others = None;
    for (name, held) in inside {
        let file = client.load(&name)?;
        let source = Source::new(&file.content.text);
        let script = client.reader.lex(source.text());
        let outline: &Outline = outlines.get(&name).ok_or(Reason::BackendFailed)?;
        for target in held {
            let landed = source.offset(client.unit, target.line, target.character);
            if landed.is_some_and(|at| client.reader.module_place(source.text(), at, target.empty)) {
                continue;
            }
            let mut renamed = None;
            let mut at = landed.filter(|at| source.names(*at, ask.name()));
            if let Some(landed) = landed.filter(|_| at.is_none() && ask.names().len() == 1) {
                if others.is_none() {
                    others = Some(originals(client, ask.name(), &mut resolution.gaps)?);
                }
                renamed = others.iter().flatten().find(|other| source.names(landed, other)).cloned();
                at = renamed.as_ref().map(|_| landed);
            }
            let Some(at) = at else {
                resolution.gaps.insert(Gap::PositionMismatch);
                continue;
            };
            let wanted = renamed.as_deref().map_or_else(|| ask.names(), |other| vec![other]);
            if script.imported(at) {
                resolution.gaps.insert(Gap::TextOnlyMatches);
                away.insert((target.uri.clone(), target.line, target.character));
                continue;
            }
            let declaration = match outline.symbols.iter().find(|s| s.name_at <= at && at < s.name_end) {
                Some(symbol) if symbol.named_by(&wanted) => Declaration { renamed, ..Declaration::of(&name, &source, symbol) },
                Some(_) => continue,
                None if ask.names().len() > 1 => continue,
                None => {
                    let line = source.line(at);
                    let (start_line, end_line) = target.lines.map_or((line, line), |(from, to)| {
                        let public = |server| source.offset(client.unit, server, 0).map_or(line, |o| source.line(o));
                        (public(from), public(to))
                    });
                    Declaration {
                        file: name.clone(),
                        path: wanted.last().copied().unwrap_or_default().to_string(),
                        kind: "symbol",
                        line,
                        column: source.column(at),
                        start_line,
                        end_line,
                        name_at: at,
                        renamed: renamed.clone(),
                    }
                }
            };
            asked = Some(asked.map_or(target.asked, |held: usize| held.min(target.asked)));
            if !followed.declarations.iter().any(|d| d.file == declaration.file && d.name_at == declaration.name_at) {
                followed.declarations.push(declaration);
            }
        }
    }
    resolution.external = away.len();
    if let Some(asked) = asked {
        followed.anchor = offsets.get(asked).copied();
    }
    Ok(followed)
}

pub(crate) fn resolve(client: &mut Client, ask: &Question) -> Result<Resolution, Reason> {
    let file = client.load(ask.file)?;
    let source = Source::new(&file.content.text);
    let at = match ask.position {
        Some((line, column)) => Some(source.at(line, column).ok_or(Reason::PositionOutsideFile)?),
        None => None,
    };
    let mut resolution = Resolution { found: Found::Nothing, anchor: None, open: Vec::new(), external: 0, gaps: BTreeSet::new() };
    let mut own = client.outlines(&[ask.file.to_string()])?;
    let own = own.remove(ask.file).ok_or(Reason::BackendFailed)?;
    if own.mismatch {
        resolution.gaps.insert(Gap::PositionMismatch);
    }
    let script = client.reader.lex(source.text());
    let matches: Vec<&Symbol> = own.symbols.iter().filter(|s| s.named_by(&ask.names())).collect();
    let unnamed = matches.iter().any(|s| script.unnamed(s.name_at, ask.name()));
    let held = if unnamed { Vec::new() } else { holders(client.spec.root, ask.name())? };
    let holders: Vec<String> = held
        .into_iter()
        .filter(|name| name != ask.file && client.group().owns(name) && client.listed.contains(name))
        .collect();
    let limit = usize::try_from(client.spec.settings.max_open).unwrap_or(usize::MAX).saturating_sub(1);
    for name in ordered(holders, ask.file, client.group()) {
        if resolution.open.len() >= limit || client.load(&name).is_err() {
            resolution.gaps.insert(Gap::OpenLimit);
            continue;
        }
        resolution.open.push(name);
    }
    let direct = match at {
        Some(at) => matches.iter().find(|s| s.name_at <= at && at < s.name_end).map(|s| (*s, Via::Position)),
        None if matches.len() == 1 => Some((matches[0], Via::Declaration)),
        None => None,
    };
    if let Some((symbol, via)) = direct {
        resolution.anchor = Some(symbol.name_at);
        resolution.found = Found::One { declaration: Declaration::of(ask.file, &source, symbol), via };
        return Ok(resolution);
    }
    if at.is_none() && !matches.is_empty() {
        let all: Vec<Declaration> = matches.iter().map(|s| Declaration::of(ask.file, &source, s)).collect();
        resolution.found = many(client, &all, Verdict::Declarations)?;
        return Ok(resolution);
    }
    let (offsets, via) = match at {
        Some(at) => (vec![at], Via::Position),
        None => {
            let mut found: Vec<usize> = source.occurrences(ask.name()).filter(|at| script.region(*at).is_none()).collect();
            if found.len() > USES_ASKED {
                found.truncate(USES_ASKED);
                resolution.gaps.insert(Gap::OpenLimit);
            }
            (found, Via::Use)
        }
    };
    if offsets.is_empty() {
        resolution.gaps.insert(Gap::NoDeclaration);
    }
    let followed = follow(client, ask, &offsets, &mut resolution)?;
    resolution.anchor = followed.anchor;
    resolution.found = match followed.declarations.as_slice() {
        [] => Found::Nothing,
        [one] => Found::One { declaration: one.clone(), via },
        all => many(client, all, Verdict::Targets)?,
    };
    Ok(resolution)
}

pub(crate) fn answer(client: &mut Client, ask: &Question, page: &Cursor) -> Result<Answer, Reason> {
    let resolution = resolve(client, ask)?;
    let mut data = json!({"declaration": null, "body": null, "via": null, "external": resolution.external, "candidates": []});
    let mut gaps = resolution.gaps;
    let mut verdict = Verdict::Found;
    let mut next = None;
    match resolution.found {
        Found::Many { candidates, verdict: why } => {
            data["candidates"] = json!(candidates);
            verdict = why;
        }
        Found::Nothing => {
            if !gaps.contains(&Gap::NoDeclaration) || !resolution.open.is_empty() {
                gaps.insert(Gap::TextOnlyMatches);
            }
        }
        Found::One { declaration, via } => {
            let file = client.load(&declaration.file)?;
            let source = Source::new(&file.content.text);
            let versions = cursor::versions(client.seen());
            let offset = page.offset(&versions)?;
            let first = declaration.start_line.max(1);
            let last = declaration.end_line.clamp(first, source.lines().max(first));
            let total = last - first + 1;
            if offset >= total {
                return Err(Reason::BadCursor);
            }
            let from = source.line_start(first + offset).ok_or(Reason::BadCursor)?;
            let (mut shown, mut to) = (0, from);
            for line in first + offset..=last {
                let end = source.line_end(line);
                if (end - from) as u64 > client.spec.settings.page_bytes && shown > 0 {
                    break;
                }
                (shown, to) = (shown + 1, end);
            }
            let remaining = total - offset - shown;
            if remaining > 0 {
                gaps.insert(Gap::PageLimit);
                next = Some(page.next(offset + shown, &versions));
            }
            data["body"] = json!({
                "lines": [first + offset, first + offset + shown - 1],
                "of_lines": total,
                "remaining_lines": remaining,
                "text": source.slice(from, to),
            });
            data["declaration"] = json!(declaration);
            data["via"] = json!(via);
        }
    }
    Ok(Answer { data, gaps, cursor: next, verdict, module: None })
}
