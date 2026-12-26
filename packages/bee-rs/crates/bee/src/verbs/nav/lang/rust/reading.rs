use crate::verbs::nav::backend::Client;
use crate::verbs::nav::definition::{self, Declaration, Place, Question};
use crate::verbs::nav::lang::{Group, Language, Lexed, Mention, Proof, Settled, Settling};
use crate::verbs::nav::model::{Gap, Reason};
use crate::verbs::nav::overview::Container;
use crate::verbs::nav::references::{Confirmed, SCANNED};
use crate::verbs::nav::text::{Region, Source, Use};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashSet};

const NAMES: usize = 20;
const ASKED: usize = 500;
const SELF_TYPE: &str = "Self";

pub(super) struct Rust;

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

fn line_region(rest: &[u8]) -> Region {
    let doc = rest.starts_with(b"//!") || (rest.starts_with(b"///") && !rest.starts_with(b"////"));
    if doc { Region::Quoted } else { Region::Comment }
}

fn block(rest: &[u8]) -> (usize, Region) {
    let doc = rest.starts_with(b"/*!") || (rest.starts_with(b"/**") && !rest.starts_with(b"/***") && !rest.starts_with(b"/**/"));
    let (mut at, mut depth) = (2, 1usize);
    while at < rest.len() && depth > 0 {
        if rest[at..].starts_with(b"/*") {
            (at, depth) = (at + 2, depth + 1);
        } else if rest[at..].starts_with(b"*/") {
            (at, depth) = (at + 2, depth - 1);
        } else {
            at += 1;
        }
    }
    (at.min(rest.len()), if doc { Region::Quoted } else { Region::Comment })
}

fn quoted(bytes: &[u8], open: usize, quote: u8) -> usize {
    let mut at = open + 1;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' => at += 2,
            b if b == quote => return at,
            _ => at += 1,
        }
    }
    bytes.len()
}

fn raw_string(bytes: &[u8], at: usize) -> Option<(usize, usize, usize)> {
    let prefix = last_word(&bytes[..at]);
    if !matches!(prefix, b"r" | b"br" | b"cr") {
        return None;
    }
    let hashes = bytes[at..].iter().take_while(|b| **b == b'#').count();
    if bytes.get(at + hashes) != Some(&b'"') {
        return None;
    }
    let from = at + hashes + 1;
    let mut end = from;
    while end < bytes.len() {
        if bytes[end] == b'"' && bytes[end + 1..].iter().take(hashes).filter(|b| **b == b'#').count() == hashes {
            return Some((from, end, end + 1 + hashes));
        }
        end += 1;
    }
    Some((from, bytes.len(), bytes.len()))
}

fn character(bytes: &[u8], open: usize) -> Option<usize> {
    let next = *bytes.get(open + 1)?;
    if next == b'\\' {
        return Some(quoted(bytes, open, b'\''));
    }
    let width = match next {
        b if b < 0x80 => 1,
        b if b >= 0xf0 => 4,
        b if b >= 0xe0 => 3,
        _ => 2,
    };
    (bytes.get(open + 1 + width) == Some(&b'\'')).then_some(open + 1 + width)
}

struct Script {
    text: String,
    code: Vec<u8>,
    regions: Vec<(usize, usize, Region)>,
    uses: Vec<(usize, usize)>,
}

impl Script {
    fn of(text: &str) -> Script {
        let bytes = text.as_bytes();
        let mut script = Script { text: text.to_string(), code: bytes.to_vec(), regions: Vec::new(), uses: Vec::new() };
        let mut at = 0;
        while at < bytes.len() {
            let rest = &bytes[at..];
            at = if rest.starts_with(b"//") {
                let end = rest.iter().position(|b| *b == b'\n').map_or(bytes.len(), |p| at + p);
                script.blank(at, end, line_region(rest));
                end
            } else if rest.starts_with(b"/*") {
                let (length, region) = block(rest);
                script.blank(at, at + length, region);
                at + length
            } else if let Some((from, to, end)) = raw_string(bytes, at) {
                script.blank(from, to, Region::Quoted);
                end
            } else if rest[0] == b'"' {
                let end = quoted(bytes, at, b'"');
                script.blank(at + 1, end, Region::Quoted);
                end + 1
            } else if let Some(end) = (rest[0] == b'\'').then(|| character(bytes, at)).flatten() {
                script.blank(at + 1, end, Region::Quoted);
                end + 1
            } else {
                at + 1
            };
        }
        script.uses = script.use_items();
        script
    }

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

    fn words<'a>(&'a self, name: &'a str) -> impl Iterator<Item = usize> + 'a {
        self.text.match_indices(name).map(|(at, _)| at).filter(move |at| {
            let end = at + name.len();
            self.code.get(*at..end) == Some(name.as_bytes())
                && !(*at > 0 && word_byte(self.code[at - 1]))
                && !(end < self.code.len() && word_byte(self.code[end]))
        })
    }

    fn use_items(&self) -> Vec<(usize, usize)> {
        let ends = |from: usize| self.code[from..].iter().position(|b| *b == b';').map_or(self.code.len(), |p| from + p);
        let plain = self.words("use").filter(|at| !self.code[at + 3..].trim_ascii_start().starts_with(b"<"));
        let external = self.words("extern").filter(|at| leading_word(self.code[at + 6..].trim_ascii_start()) == b"crate");
        let mut found: Vec<(usize, usize)> = plain.chain(external).map(|at| (at, ends(at))).collect();
        found.sort();
        found
    }

    fn renamed(&self, at: usize) -> Option<&str> {
        let rest = self.code[at..].trim_ascii_start();
        if leading_word(rest) != b"as" {
            return None;
        }
        let after = rest[2..].trim_ascii_start();
        let from = self.code.len() - after.len();
        self.text.get(from..from + leading_word(after).len()).filter(|local| !local.is_empty() && *local != "_")
    }

    fn group_head(&self, at: usize) -> Option<&str> {
        let mut depth = 0usize;
        for open in (0..at).rev() {
            match self.code[open] {
                b'}' => depth += 1,
                b'{' if depth > 0 => depth -= 1,
                b'{' => {
                    let before = self.code[..open].trim_ascii_end().strip_suffix(b"::")?.trim_ascii_end();
                    let head = last_word(before);
                    return self.text.get(before.len() - head.len()..before.len());
                }
                _ => {}
            }
        }
        None
    }

    fn originals(&self, name: &str) -> Vec<String> {
        let mut found = Vec::new();
        for at in self.words(name).filter(|at| self.imported(*at)) {
            let before = self.code[..at].trim_ascii_end();
            if last_word(before) != b"as" {
                continue;
            }
            let before = before[..before.len() - 2].trim_ascii_end();
            let original = last_word(before);
            let from = before.len() - original.len();
            let original = match original {
                b"self" => self.group_head(from),
                _ => self.text.get(from..before.len()),
            };
            if let Some(original) = original.filter(|original| !original.is_empty()) {
                found.push(original.to_string());
            }
        }
        found
    }

    fn trait_member(&self, at: usize) -> bool {
        let mut depth = 0usize;
        for open in (0..at.min(self.code.len())).rev() {
            match self.code[open] {
                b'}' => depth += 1,
                b'{' if depth > 0 => depth -= 1,
                b'{' => {
                    let from = self.code[..open].iter().rposition(|b| matches!(b, b'{' | b'}' | b';')).map_or(0, |p| p + 1);
                    let words: Vec<&[u8]> = self.code[from..open].split(|b| !word_byte(*b)).filter(|w| !w.is_empty()).collect();
                    let implements = words.contains(&b"impl".as_slice()) && words.contains(&b"for".as_slice());
                    if implements || words.contains(&b"trait".as_slice()) {
                        return true;
                    }
                }
                _ => {}
            }
        }
        false
    }
}

impl Lexed for Script {
    fn region(&self, offset: usize) -> Option<Region> {
        let index = self.regions.partition_point(|(from, _, _)| *from <= offset);
        let (_, to, region) = self.regions.get(index.checked_sub(1)?)?;
        (offset < *to).then_some(*region)
    }

    fn imported(&self, offset: usize) -> bool {
        let index = self.uses.partition_point(|(from, _)| *from <= offset);
        index.checked_sub(1).and_then(|i| self.uses.get(i)).is_some_and(|(_, to)| offset < *to)
    }

    fn kind(&self, start: usize, end: usize) -> Use {
        if self.imported(start) {
            return Use::Import;
        }
        let after = self.code[end..].trim_ascii_start();
        let before = self.code[..start].trim_ascii_end();
        let annotated = before.ends_with(b":") && !before.ends_with(b"::");
        if annotated || before.ends_with(b"->") || matches!(last_word(before), b"impl" | b"dyn" | b"as") {
            return Use::Type;
        }
        if after.starts_with(b"(") || (after.starts_with(b"!") && !after.starts_with(b"!=")) {
            return Use::Call;
        }
        let assigns = (after.starts_with(b"=") && !after.starts_with(b"==") && !after.starts_with(b"=>"))
            || [&b"+="[..], b"-=", b"*=", b"/=", b"%=", b"&=", b"|=", b"^=", b">>=", b"<<="].iter().any(|op| after.starts_with(op));
        if assigns { Use::Write } else { Use::Reference }
    }

    fn local_names(&self, name: &str) -> Vec<String> {
        let mut found = Vec::new();
        for at in self.words(name).filter(|at| self.imported(*at)) {
            let end = at + name.len();
            found.extend(self.renamed(end).map(str::to_string));
            let Some(group) = self.code[end..].trim_ascii_start().strip_prefix(b"::").map(<[u8]>::trim_ascii_start) else {
                continue;
            };
            if !group.starts_with(b"{") {
                continue;
            }
            let from = self.code.len() - group.len();
            let to = group.iter().position(|b| *b == b'}').map_or(self.code.len(), |p| from + p);
            for held in self.words("self").filter(|held| (from..to).contains(held)) {
                found.extend(self.renamed(held + 4).map(str::to_string));
            }
        }
        found
    }
}

fn holders(client: &Client, name: &str, gaps: &mut BTreeSet<Gap>) -> Result<Vec<String>, Reason> {
    let mut found = definition::holders(client.spec.root, name)?;
    found.retain(|file| Group::Rust.owns(file) && client.listed.contains(file) && !file.starts_with(".bee/"));
    if found.len() > SCANNED {
        found.truncate(SCANNED);
        gaps.insert(Gap::OpenLimit);
    }
    Ok(found)
}

fn container(name: &str) -> Option<&str> {
    let mut rest = name.strip_prefix("impl").filter(|rest| rest.starts_with([' ', '<']))?;
    if rest.starts_with('<') {
        let mut depth = 0usize;
        let close = rest.char_indices().find(|(at, c)| {
            match c {
                '<' => depth += 1,
                '>' if !rest[..*at].ends_with('-') => depth -= 1,
                _ => {}
            }
            depth == 0
        })?;
        rest = &rest[close.0 + 1..];
    }
    let target = rest.rsplit(" for ").next()?.trim();
    let target = target.trim_start_matches('&').trim_start();
    let target = match target.strip_prefix('\'') {
        Some(lifetime) => lifetime.split_once(' ').map_or(target, |(_, after)| after),
        None => target,
    };
    let target = target.trim_start_matches("mut ").trim_start_matches("dyn ");
    let target = target.split('<').next().unwrap_or(target);
    target.rsplit("::").next().filter(|word| !word.is_empty())
}

impl Language for Rust {
    fn lex(&self, text: &str) -> Box<dyn Lexed> {
        Box::new(Script::of(text))
    }

    fn reads_as_text(&self, file: &str) -> bool {
        Group::of(file).is_none_or(|group| group == Group::Rust)
    }

    fn serves(&self, listed: &HashSet<String>, project_files: &[String]) -> bool {
        let named = |path: &str, name: &str| path.rsplit('/').next() == Some(name);
        listed.iter().any(|path| named(path, "Cargo.toml")) || !project_files.iter().any(|path| named(path, "rust-project.json"))
    }

    fn container(&self) -> Container {
        container
    }

    fn originals(&self, text: &str, name: &str) -> Option<Vec<String>> {
        Some(Script::of(text).originals(name))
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
        let accepted = names.iter().cloned().chain([SELF_TYPE.to_string()]).collect();
        Ok(Box::new(Follow { names, accepted, files: files.into_iter().collect() }))
    }
}

struct Follow {
    names: Vec<String>,
    accepted: BTreeSet<String>,
    files: Vec<String>,
}

impl Follow {
    fn loaded(&self, client: &mut Client, settling: &Settling, gaps: &mut BTreeSet<Gap>) -> Result<(), Reason> {
        let held: BTreeSet<&String> = settling
            .texts
            .iter()
            .chain(&self.files)
            .chain(settling.declaration.map(|declaration| &declaration.file))
            .filter(|file| Group::Rust.owns(file))
            .collect();
        let request = json!({"op": "definition", "file": settling.ask.file, "open": [], "positions": [], "load": held});
        let value = client.ask(request)?;
        let load = &value["load"];
        if load["reduced"] != false || load["orphans"].as_array().is_none_or(|orphans| !orphans.is_empty()) {
            gaps.insert(Gap::NotLoaded);
        }
        Ok(())
    }
}

impl Proof for Follow {
    fn open(&self) -> Vec<String> {
        self.files.clone()
    }

    fn bound(&self, _file: &str) -> Option<&BTreeSet<String>> {
        Some(&self.accepted)
    }

    fn mention(&self, region: Option<Region>, known: bool) -> Mention {
        match region {
            _ if known => Mention::Accounted,
            Some(Region::Comment) => Mention::Accounted,
            _ => Mention::Unconfirmed,
        }
    }

    fn settle(
        &mut self,
        client: &mut Client,
        settling: Settling,
        found: &mut Confirmed,
        gaps: &mut BTreeSet<Gap>,
    ) -> Result<Settled, Reason> {
        self.loaded(client, &settling, gaps)?;
        let mut accounted = BTreeSet::new();
        if let Some(declaration) = settling.declaration {
            let dispatched = {
                let file = client.load(&declaration.file)?;
                Script::of(Source::new(&file.content.text).text()).trait_member(declaration.name_at)
            };
            let mut budget = ASKED;
            let all: BTreeSet<&String> = settling.texts.iter().chain(&self.files).filter(|file| Group::Rust.owns(file)).collect();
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
                                match text.offset(client.unit, target.line, target.character) {
                                    Some(landed) if settling.declared.contains(&(other.clone(), landed)) => used = true,
                                    Some(landed) => doubt |= dispatched || Script::of(text.text()).imported(landed),
                                    None => doubt = true,
                                }
                            }
                            Place::Unlisted => doubt = true,
                            Place::Outside => doubt |= dispatched,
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
