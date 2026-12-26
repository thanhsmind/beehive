use crate::verbs::nav::backend::Client;
use crate::verbs::nav::definition::{self, Declaration, Place, Question};
use crate::verbs::nav::lang::{Group, Language, Lexed, Mention, Proof, Settled, Settling};
use crate::verbs::nav::model::{Gap, Reason};
use crate::verbs::nav::overview::{Member, Outline};
use crate::verbs::nav::references::{Confirmed, SCANNED};
use crate::verbs::nav::text::{Region, Source, Use};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

const ASKED: usize = 500;

pub(super) struct Go;

fn word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b >= 0x80
}

fn line_region(rest: &[u8]) -> Region {
    let directive = [&b"//go:"[..], b"//export "].iter().any(|mark| rest.starts_with(mark));
    if directive { Region::Quoted } else { Region::Comment }
}

fn closing(bytes: &[u8], open: usize, quote: u8) -> usize {
    let mut at = open + 1;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' if quote != b'`' => at += 2,
            b if b == quote => return at,
            b'\n' if quote != b'`' => return at,
            _ => at += 1,
        }
    }
    bytes.len()
}

struct Script {
    code: Vec<u8>,
    regions: Vec<(usize, usize, Region)>,
}

impl Script {
    fn of(text: &str) -> Script {
        let bytes = text.as_bytes();
        let mut script = Script { code: bytes.to_vec(), regions: Vec::new() };
        let mut at = 0;
        while at < bytes.len() {
            let rest = &bytes[at..];
            at = if rest.starts_with(b"//") {
                let end = rest.iter().position(|b| *b == b'\n').map_or(bytes.len(), |p| at + p);
                script.blank(at, end, line_region(rest));
                end
            } else if rest.starts_with(b"/*") {
                let end = rest[2..].windows(2).position(|pair| pair == b"*/").map_or(bytes.len(), |p| at + p + 4);
                script.blank(at, end, Region::Comment);
                end
            } else if matches!(rest[0], b'"' | b'\'' | b'`') {
                let end = closing(bytes, at, rest[0]);
                script.blank(at + 1, end, Region::Quoted);
                end + 1
            } else {
                at + 1
            };
        }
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
}

impl Lexed for Script {
    fn region(&self, offset: usize) -> Option<Region> {
        let index = self.regions.partition_point(|(from, _, _)| *from <= offset);
        let (_, to, region) = self.regions.get(index.checked_sub(1)?)?;
        (offset < *to).then_some(*region)
    }

    fn imported(&self, _offset: usize) -> bool {
        false
    }

    fn kind(&self, start: usize, end: usize) -> Use {
        let after = self.code[end..].trim_ascii_start();
        let mut before = self.code[..start].trim_ascii_end();
        if let Some(qualified) = before.strip_suffix(b".") {
            let head = qualified.iter().rposition(|b| !word_byte(*b)).map_or(0, |p| p + 1);
            before = qualified[..head].trim_ascii_end();
        }
        if after.starts_with(b"(") {
            return Use::Call;
        }
        let literal = after.starts_with(b"{") && [&b"&"[..], b"=", b"return", b")"].iter().any(|mark| before.ends_with(mark));
        if literal || before.ends_with(b"]") {
            return Use::Type;
        }
        let assigns = (after.starts_with(b"=") && !after.starts_with(b"=="))
            || [&b":="[..], b"++", b"--", b"+=", b"-=", b"*=", b"/=", b"%=", b"&=", b"|=", b"^=", b">>=", b"<<="]
                .iter()
                .any(|op| after.starts_with(op));
        if assigns { Use::Write } else { Use::Reference }
    }

    fn local_names(&self, _name: &str) -> Vec<String> {
        Vec::new()
    }
}

fn member(name: &str) -> Option<(&str, &str)> {
    let (receiver, own) = name.strip_prefix('(')?.split_once(").")?;
    let receiver = receiver.trim_start_matches('*');
    let receiver = receiver.split('[').next().unwrap_or(receiver);
    (!receiver.is_empty() && !own.is_empty()).then_some((receiver, own))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Declared {
    Method,
    InterfaceMethod,
    Other,
    Local,
}

fn declared_at(outline: &Outline, at: usize) -> Declared {
    let Some(symbol) = outline.symbols.iter().find(|s| s.name_at <= at && at < s.name_end) else {
        return Declared::Local;
    };
    if symbol.kind != "method" {
        return Declared::Other;
    }
    let holder = symbol.path.rsplit_once('.').map(|(holder, _)| holder);
    let interface = outline.symbols.iter().any(|s| s.kind == "interface" && Some(s.path.as_str()) == holder);
    if interface { Declared::InterfaceMethod } else { Declared::Method }
}

impl Language for Go {
    fn lex(&self, text: &str) -> Box<dyn Lexed> {
        Box::new(Script::of(text))
    }

    fn reads_as_text(&self, file: &str) -> bool {
        Group::of(file).is_none_or(|group| group == Group::Go)
    }

    fn member(&self) -> Member {
        member
    }

    fn prepare(
        &self,
        _: &mut Client,
        ask: &Question,
        _: Option<&Declaration>,
        texts: &mut Vec<String>,
        gaps: &mut BTreeSet<Gap>,
    ) -> Result<Box<dyn Proof>, Reason> {
        if texts.len() > SCANNED {
            texts.truncate(SCANNED);
            gaps.insert(Gap::OpenLimit);
        }
        Ok(Box::new(Follow { name: ask.name().to_string() }))
    }
}

struct Follow {
    name: String,
}

impl Follow {
    fn loaded(&self, client: &mut Client, settling: &Settling, gaps: &mut BTreeSet<Gap>) -> Result<(), Reason> {
        let asked = settling.ask.file.to_string();
        let held: BTreeSet<&String> = settling
            .texts
            .iter()
            .chain([&asked])
            .chain(settling.declaration.map(|declaration| &declaration.file))
            .filter(|file| Group::Go.owns(file))
            .collect();
        let request = json!({"op": "definition", "file": settling.ask.file, "open": [], "positions": [], "load": held});
        let value = client.ask(request)?;
        let load = &value["load"];
        if load["reduced"] != false || load["orphans"].as_array().is_none_or(|orphans| !orphans.is_empty()) {
            gaps.insert(Gap::NotLoaded);
        }
        Ok(())
    }

    fn follow(
        &self,
        client: &mut Client,
        settling: &Settling,
        declaration: &Declaration,
        found: &mut Confirmed,
    ) -> Result<(BTreeSet<(String, usize)>, bool), Reason> {
        let own = client.outlines(std::slice::from_ref(&declaration.file))?;
        let wanted = own.get(&declaration.file).map_or(Declared::Local, |outline| declared_at(outline, declaration.name_at));
        let mut accounted = BTreeSet::new();
        let mut outlines: BTreeMap<String, Outline> = BTreeMap::new();
        let mut budget = ASKED;
        let mut cut = false;
        for name in settling.texts.iter().filter(|file| Group::Go.owns(file)) {
            let Ok(file) = client.load(name) else { continue };
            let source = Source::new(&file.content.text);
            let script = Script::of(source.text());
            let mut asked: Vec<usize> = source
                .occurrences(&self.name)
                .filter(|at| script.region(*at).is_none())
                .filter(|at| !found.spans.get(name).is_some_and(|k| k.contains_key(at)))
                .filter(|at| !settling.declared.contains(&(name.clone(), *at)))
                .collect();
            cut |= asked.len() > budget;
            asked.truncate(budget);
            if asked.is_empty() {
                continue;
            }
            budget -= asked.len();
            let positions: Vec<Value> = asked
                .iter()
                .map(|at| {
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
            for (index, at) in asked.iter().enumerate() {
                let (mut used, mut doubt, mut led) = (false, false, false);
                for target in targets.iter().filter(|target| target.asked == index) {
                    led = true;
                    match definition::place(client, &target.uri) {
                        Place::Inside(other) => {
                            let held = client.load(&other)?;
                            let text = Source::new(&held.content.text);
                            let Some(landed) = text.offset(client.unit, target.line, target.character) else {
                                doubt = true;
                                continue;
                            };
                            if settling.declared.contains(&(other.clone(), landed)) {
                                used = true;
                                continue;
                            }
                            if !matches!(wanted, Declared::Method) {
                                continue;
                            }
                            if !outlines.contains_key(&other) {
                                outlines.extend(client.outlines(std::slice::from_ref(&other))?);
                            }
                            let met = outlines.get(&other).map_or(Declared::Local, |outline| declared_at(outline, landed));
                            doubt |= matches!(met, Declared::InterfaceMethod | Declared::Local);
                        }
                        Place::Unlisted => doubt = true,
                        Place::Outside => doubt |= wanted == Declared::Method,
                    }
                }
                if used {
                    found.spans.entry(name.clone()).or_default().insert(*at, at + self.name.len());
                } else if led && !doubt {
                    accounted.insert((name.clone(), *at));
                }
            }
        }
        Ok((accounted, cut))
    }
}

impl Proof for Follow {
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
            let (seen, cut) = self.follow(client, &settling, declaration, found)?;
            accounted = seen;
            if cut {
                gaps.insert(Gap::OpenLimit);
            }
        }
        Ok(Settled { names: vec![self.name.clone()], files: Vec::new(), accounted, unsure: false, module: None })
    }
}
