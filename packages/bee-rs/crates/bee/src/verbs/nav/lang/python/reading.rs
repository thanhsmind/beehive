use crate::verbs::nav::backend::Client;
use crate::verbs::nav::definition::{self, Declaration, Place, Question};
use crate::verbs::nav::lang::{Group, Language, Lexed, Mention, Proof, Settled, Settling};
use crate::verbs::nav::model::{Gap, Reason};
use crate::verbs::nav::references::{Confirmed, SCANNED};
use crate::verbs::nav::text::{Region, Source, Use};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const NAMES: usize = 20;
const ASKED: usize = 500;

pub(super) struct Python;

fn word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b >= 0x80
}

fn last_word(held: &[u8]) -> &[u8] {
    let start = held.iter().rposition(|b| !word_byte(*b)).map_or(0, |p| p + 1);
    &held[start..]
}

fn leading_word(held: &[u8]) -> &[u8] {
    let end = held.iter().position(|b| !word_byte(*b)).unwrap_or(held.len());
    &held[..end]
}

fn gap_trimmed(held: &[u8]) -> &[u8] {
    let start = held.iter().position(|b| !(b.is_ascii_whitespace() || *b == b'\\')).unwrap_or(held.len());
    &held[start..]
}

struct Scan {
    code: Vec<u8>,
    regions: Vec<(usize, usize, Region)>,
}

impl Scan {
    fn blank(&mut self, from: usize, to: usize, region: Region) {
        let to = to.min(self.code.len());
        if from >= to {
            return;
        }
        for byte in &mut self.code[from..to] {
            if *byte != b'\n' {
                *byte = b' ';
            }
        }
        self.regions.push((from, to, region));
    }

    fn code(&mut self, bytes: &[u8], from: usize, braced: bool) -> usize {
        let (mut at, mut depth) = (from, 0usize);
        while at < bytes.len() {
            match bytes[at] {
                b'#' if !braced => {
                    let end = bytes[at..].iter().position(|b| *b == b'\n').map_or(bytes.len(), |p| at + p);
                    if !gap_trimmed(&bytes[at + 1..end]).starts_with(b"type:") {
                        self.blank(at, end, Region::Comment);
                    }
                    at = end;
                }
                quote @ (b'\'' | b'"') => {
                    let prefix = last_word(&bytes[..at]);
                    let formatted = prefix.len() <= 2 && prefix.iter().any(|b| matches!(b, b'f' | b'F' | b't' | b'T'));
                    at = self.string(bytes, at, quote, formatted);
                }
                b'{' | b'(' | b'[' => {
                    depth += 1;
                    at += 1;
                }
                b'}' if braced && depth == 0 => return at + 1,
                b'}' | b')' | b']' => {
                    depth = depth.saturating_sub(1);
                    at += 1;
                }
                _ => at += 1,
            }
        }
        bytes.len()
    }

    fn string(&mut self, bytes: &[u8], open: usize, quote: u8, formatted: bool) -> usize {
        let long = bytes[open..].starts_with(&[quote; 3]);
        let mark = if long { 3 } else { 1 };
        let (mut at, mut from) = (open + mark, open + mark);
        while at < bytes.len() {
            match bytes[at] {
                b'\\' => at += 2,
                b'\n' if !long => break,
                b if b == quote && (!long || bytes[at..].starts_with(&[quote; 3])) => {
                    self.blank(from, at, Region::Quoted);
                    return at + mark;
                }
                b'{' if formatted && bytes.get(at + 1) == Some(&b'{') => at += 2,
                b'{' if formatted => {
                    self.blank(from, at, Region::Quoted);
                    at = self.code(bytes, at + 1, true);
                    from = at;
                }
                _ => at += 1,
            }
        }
        let end = at.min(bytes.len());
        self.blank(from, end, Region::Quoted);
        end
    }
}

struct Script {
    text: String,
    code: Vec<u8>,
    regions: Vec<(usize, usize, Region)>,
    statements: Vec<(usize, usize)>,
}

fn statements(code: &[u8]) -> Vec<(usize, usize)> {
    let (mut found, mut from, mut depth) = (Vec::new(), 0usize, 0usize);
    for (at, byte) in code.iter().enumerate() {
        match byte {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth = depth.saturating_sub(1),
            b'\n' if depth == 0 && !code[..at].trim_ascii_end().ends_with(b"\\") => {
                found.push((from, at));
                from = at + 1;
            }
            b';' | b':' if depth == 0 => {
                found.push((from, at + 1));
                from = at + 1;
            }
            _ => {}
        }
    }
    found.push((from, code.len()));
    found
}

impl Script {
    fn of(text: &str) -> Script {
        let bytes = text.as_bytes();
        let mut scan = Scan { code: bytes.to_vec(), regions: Vec::new() };
        scan.code(bytes, 0, false);
        let statements = statements(&scan.code);
        Script { text: text.to_string(), code: scan.code, regions: scan.regions, statements }
    }

    fn statement(&self, offset: usize) -> (usize, usize) {
        let index = self.statements.partition_point(|(from, _)| *from <= offset);
        self.statements.get(index.saturating_sub(1)).copied().unwrap_or((0, self.code.len()))
    }

    fn annotated(&self, start: usize) -> bool {
        let (from, _) = self.statement(start);
        let previous = self.statement(from.saturating_sub(1)).0;
        let mut held = self.code[..start].trim_ascii_end();
        loop {
            if held.ends_with(b"->") {
                return true;
            }
            if let Some(rest) = held.strip_suffix(b":") {
                let head = if rest.len() >= from { &self.code[from..rest.len()] } else { &self.code[previous..rest.len()] };
                let head = head.trim_ascii();
                return head.iter().all(|b| word_byte(*b) || *b == b'.') && !head.is_empty()
                    && !matches!(head, b"else" | b"try" | b"finally" | b"except" | b"lambda");
            }
            if held.ends_with(b":") || !(held.ends_with(b"[") || held.ends_with(b"|") || held.ends_with(b",")) {
                break;
            }
            held = held[..held.len() - 1].trim_ascii_end();
            while held.last().is_some_and(|b| word_byte(*b) || matches!(b, b'.' | b']')) {
                held = &held[..held.len() - 1];
            }
            held = held.trim_ascii_end();
        }
        let head = self.code[from..start].trim_ascii_start();
        let defines = head.starts_with(b"def ") || head.starts_with(b"async def ");
        defines && held.ends_with(b":")
    }
}

impl Lexed for Script {
    fn region(&self, offset: usize) -> Option<Region> {
        let index = self.regions.partition_point(|(from, _, _)| *from <= offset);
        let (_, to, region) = self.regions.get(index.checked_sub(1)?)?;
        (offset < *to).then_some(*region)
    }

    fn imported(&self, offset: usize) -> bool {
        let (from, to) = self.statement(offset);
        let head = self.code[from..to].trim_ascii_start();
        matches!(leading_word(head), b"import" | b"from") && offset < to
    }

    fn kind(&self, start: usize, end: usize) -> Use {
        if self.imported(start) {
            return Use::Import;
        }
        let after = self.code[end..].trim_ascii_start();
        let head = self.code[self.statement(start).0..start].trim_ascii_start();
        if leading_word(head) == b"class" || self.annotated(start) {
            return Use::Type;
        }
        if after.starts_with(b"(") {
            return Use::Call;
        }
        let assigns = (after.starts_with(b"=") && !after.starts_with(b"=="))
            || [&b"+="[..], b"-=", b"*=", b"/=", b"//=", b"%=", b"**=", b"&=", b"|=", b"^=", b">>=", b"<<=", b"@="]
                .iter()
                .any(|op| after.starts_with(op));
        if assigns { Use::Write } else { Use::Reference }
    }

    fn local_names(&self, name: &str) -> Vec<String> {
        let code = &self.code;
        let mut found = Vec::new();
        for (at, _) in self.text.match_indices(name) {
            let end = at + name.len();
            if code.get(at..end) != Some(name.as_bytes()) || (at > 0 && word_byte(code[at - 1])) || !self.imported(at) {
                continue;
            }
            let rest = gap_trimmed(&code[end..]);
            if end < code.len() && word_byte(code[end]) || leading_word(rest) != b"as" {
                continue;
            }
            let after = gap_trimmed(&rest[2..]);
            let from = code.len() - after.len();
            if let Some(local) = self.text.get(from..from + leading_word(after).len()).filter(|local| !local.is_empty()) {
                found.push(local.to_string());
            }
        }
        found
    }
}

fn original_names(text: &str, name: &str) -> Vec<String> {
    let script = Script::of(text);
    let code = &script.code;
    let mut found = Vec::new();
    for (at, _) in script.text.match_indices(name) {
        let end = at + name.len();
        let bounded = code.get(at..end) == Some(name.as_bytes())
            && !(at > 0 && word_byte(code[at - 1]))
            && !(end < code.len() && word_byte(code[end]));
        if !bounded || !script.imported(at) {
            continue;
        }
        let spaced = |b: &u8| b.is_ascii_whitespace() || *b == b'\\';
        let before = &code[..code[..at].iter().rposition(|b| !spaced(b)).map_or(0, |p| p + 1)];
        if last_word(before) != b"as" {
            continue;
        }
        let before = &before[..before.len() - 2];
        let before = &before[..before.iter().rposition(|b| !spaced(b)).map_or(0, |p| p + 1)];
        let original = last_word(before);
        let from = before.len() - original.len();
        if let Some(original) = script.text.get(from..before.len()).filter(|original| !original.is_empty()) {
            found.push(original.to_string());
        }
    }
    found
}

fn holders(client: &Client, name: &str, gaps: &mut BTreeSet<Gap>) -> Result<Vec<String>, Reason> {
    let mut found = definition::holders(client.spec.root, name)?;
    found.retain(|file| Group::Python.owns(file) && client.listed.contains(file) && !file.starts_with(".bee/"));
    if found.len() > SCANNED {
        found.truncate(SCANNED);
        gaps.insert(Gap::OpenLimit);
    }
    Ok(found)
}

impl Language for Python {
    fn lex(&self, text: &str) -> Box<dyn Lexed> {
        Box::new(Script::of(text))
    }

    fn reads_as_text(&self, file: &str) -> bool {
        Group::of(file).is_none_or(|group| group == Group::Python)
    }

    fn originals(&self, text: &str, name: &str) -> Option<Vec<String>> {
        Some(original_names(text, name))
    }

    fn module_place(&self, _text: &str, at: usize, empty: bool) -> bool {
        empty && at == 0
    }

    fn prepare(
        &self,
        client: &mut Client,
        ask: &Question,
        _: Option<&Declaration>,
        texts: &mut Vec<String>,
        gaps: &mut BTreeSet<Gap>,
    ) -> Result<Box<dyn Proof>, Reason> {
        if texts.len() > SCANNED {
            texts.truncate(SCANNED);
            gaps.insert(Gap::OpenLimit);
        }
        let mut names = vec![ask.name().to_string()];
        let mut files = BTreeSet::new();
        let mut at = 0;
        while at < names.len() {
            let name = names[at].clone();
            for file in holders(client, &name, gaps)? {
                let Ok(held) = client.load(&file) else {
                    gaps.insert(Gap::OpenLimit);
                    continue;
                };
                for local in Script::of(Source::new(&held.content.text).text()).local_names(&name) {
                    if names.contains(&local) {
                        continue;
                    }
                    if names.len() < NAMES {
                        names.push(local);
                    } else {
                        gaps.insert(Gap::Renamed);
                    }
                }
                if at > 0 {
                    files.insert(file);
                }
            }
            at += 1;
        }
        files.retain(|file| !texts.contains(file));
        Ok(Box::new(Follow { names, files: files.into_iter().collect() }))
    }
}

struct Follow {
    names: Vec<String>,
    files: Vec<String>,
}

fn twin(declared: &str, target: &str) -> bool {
    let stem = |path: &str| Path::new(path).file_stem().map(|s| s.to_os_string());
    stem(declared) == stem(target) && (declared.ends_with(".pyi") || target.ends_with(".pyi"))
}

fn same_module(declared: &str, uri: &str) -> bool {
    let stem = |path: &str| Path::new(path).file_stem().map(|s| s.to_os_string());
    stem(declared) == stem(uri)
}

impl Proof for Follow {
    fn open(&self) -> Vec<String> {
        self.files.clone()
    }

    fn mention(&self, region: Option<Region>, known: bool) -> Mention {
        match region {
            _ if known => Mention::Accounted,
            Some(Region::Comment) => Mention::Accounted,
            Some(Region::Quoted) => Mention::DynamicUnconfirmed,
            None => Mention::Unconfirmed,
        }
    }

    fn settle(
        &mut self,
        client: &mut Client,
        settling: Settling,
        found: &mut Confirmed,
        gaps: &mut BTreeSet<Gap>,
    ) -> Result<Settled, Reason> {
        let mut accounted = BTreeSet::new();
        if let Some(declaration) = settling.declaration {
            let mut budget = ASKED;
            let all: Vec<&String> = settling.texts.iter().chain(&self.files).filter(|file| Group::Python.owns(file)).collect();
            for name in all {
                let Ok(file) = client.load(name) else { continue };
                let source = Source::new(&file.content.text);
                let script = Script::of(source.text());
                let mut asked: BTreeMap<usize, &str> = BTreeMap::new();
                for wanted in &self.names {
                    for at in source.occurrences(wanted) {
                        let known = found.spans.get(name).is_some_and(|k| k.contains_key(&at))
                            || settling.declared.contains(&(name.clone(), at));
                        if !known && script.region(at).is_none() {
                            asked.insert(at, wanted);
                        }
                    }
                }
                if asked.len() > budget {
                    gaps.insert(Gap::OpenLimit);
                }
                let asked: Vec<(usize, &str)> = asked.into_iter().take(budget).collect();
                if asked.is_empty() {
                    continue;
                }
                budget -= asked.len();
                let positions: Vec<Value> = asked
                    .iter()
                    .map(|(at, _)| {
                        let (line, character) = source.position(client.unit, *at);
                        json!([line, character])
                    })
                    .collect();
                let mut open = settling.open.to_vec();
                if name != settling.ask.file && !open.contains(name) {
                    open.push(name.clone());
                }
                let request = json!({"op": "definition", "file": settling.ask.file, "at": name, "open": open, "positions": positions});
                let value = client.ask(request)?;
                let targets = definition::targets(&value["raw"]);
                for (index, (at, wanted)) in asked.iter().enumerate() {
                    let renamed = *wanted != settling.ask.name();
                    let (mut used, mut doubt, mut led) = (false, false, false);
                    for target in targets.iter().filter(|target| target.asked == index) {
                        led = true;
                        match definition::place(client, &target.uri) {
                            Place::Inside(other) => {
                                let held = client.load(&other)?;
                                let text = Source::new(&held.content.text);
                                let landed = text.offset(client.unit, target.line, target.character);
                                match landed {
                                    Some(landed) if settling.declared.contains(&(other.clone(), landed)) => used = true,
                                    Some(landed) => {
                                        doubt |= twin(&declaration.file, &other) || Script::of(text.text()).imported(landed);
                                    }
                                    None => doubt = true,
                                }
                            }
                            Place::Unlisted => doubt |= same_module(&declaration.file, &target.uri),
                            Place::Outside => doubt |= twin(&declaration.file, &target.uri),
                        }
                    }
                    if used {
                        found.spans.entry(name.clone()).or_default().insert(*at, at + wanted.len());
                    } else if led && !doubt {
                        accounted.insert((name.clone(), *at));
                    } else if renamed {
                        gaps.insert(Gap::Renamed);
                    }
                }
            }
            for (name, spans) in &mut found.spans {
                if !twin(&declaration.file, name) {
                    continue;
                }
                let file = client.load(name)?;
                let code = Script::of(Source::new(&file.content.text).text()).code;
                spans.retain(|at, _| {
                    let declares = matches!(last_word(code[..*at].trim_ascii_end()), b"def" | b"class");
                    if declares {
                        accounted.insert((name.clone(), *at));
                    }
                    !declares
                });
            }
            found.spans.retain(|_, spans| !spans.is_empty());
        }
        Ok(Settled {
            names: self.names.clone(),
            files: self.files.clone(),
            accounted,
            unsure: gaps.contains(&Gap::Renamed),
            module: None,
        })
    }
}
