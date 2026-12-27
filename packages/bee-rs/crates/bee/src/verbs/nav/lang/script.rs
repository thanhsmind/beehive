use super::{Group, Language, Lexed, Mention, Proof, Settled, Settling};
use crate::verbs::nav::backend::{self, Client};
use crate::verbs::nav::definition::{self, Declaration, Question};
use crate::verbs::nav::references::{Confirmed, SCANNED};
use crate::verbs::nav::model::{Gap, Reason};
use crate::verbs::nav::text::{Region, Use};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::PathBuf;

const ENDINGS: [&str; 8] = ["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];
const FRAMEWORK_ENDINGS: [&str; 4] = ["vue", "svelte", "astro", "mdx"];
const EXTENDED: usize = 20;

enum Naming {
    One,
    Second { declared: Option<String>, unnamed: bool },
}

pub(super) struct Reading;

impl Lexed for Script {
    fn region(&self, offset: usize) -> Option<Region> {
        Script::region(self, offset)
    }

    fn imported(&self, offset: usize) -> bool {
        Script::imported(self, offset)
    }

    fn kind(&self, start: usize, end: usize) -> Use {
        Script::kind(self, start, end)
    }

    fn local_names(&self, name: &str) -> Vec<String> {
        Script::local_names(self, name).into_iter().map(str::to_string).collect()
    }

    fn unnamed(&self, name_at: usize, name: &str) -> bool {
        self.unnamed_default(name_at, name)
    }

    fn clause_names(&self) -> Vec<String> {
        self.imports_of().into_iter().flat_map(|import| import.names).collect()
    }
}

impl Language for Reading {
    fn lex(&self, text: &str) -> Box<dyn Lexed> {
        Box::new(Script::of(text))
    }

    fn reads_as_text(&self, _: &str) -> bool {
        true
    }

    fn prepare(
        &self,
        client: &mut Client,
        ask: &Question,
        declaration: Option<&Declaration>,
        texts: &mut Vec<String>,
        gaps: &mut BTreeSet<Gap>,
    ) -> Result<Box<dyn Proof>, Reason> {
        let texts_cut = texts.len() > SCANNED;
        texts.truncate(SCANNED);
        let naming = match declaration {
            Some(declaration) => {
                let file = client.load(&declaration.file)?;
                let script = Script::of(&file.content.text);
                let unnamed = script.unnamed_default(declaration.name_at, ask.name());
                let second = script.default_export(declaration.name_at, ask.name())
                    || texts_cut
                    || renamed_somewhere(client, ask.name(), texts);
                match second {
                    true => Naming::Second { declared: Some(declaration.file.clone()), unnamed },
                    false => Naming::One,
                }
            }
            None if gaps.contains(&Gap::NoDeclaration) => Naming::One,
            None => Naming::Second { declared: None, unnamed: false },
        };
        if matches!(naming, Naming::Second { unnamed: true, .. }) {
            texts.clear();
        } else if texts_cut {
            gaps.insert(Gap::OpenLimit);
        }
        let importing = match &naming {
            Naming::Second { declared: Some(declared), .. } => importers(client, declared)?,
            _ => Importers { files: BTreeMap::new(), cut: false, suffixed: false },
        };
        if importing.cut {
            gaps.insert(Gap::OpenLimit);
        }
        let loose = backend::project_files(client.spec.root, &client.listed, Group::Script).is_empty();
        Ok(Box::new(Second { naming, importing, loose }))
    }
}

struct Second {
    naming: Naming,
    importing: Importers,
    loose: bool,
}

impl Proof for Second {
    fn open(&self) -> Vec<String> {
        self.importing.files.keys().filter(|name| Group::Script.owns(name)).cloned().collect()
    }

    fn bound(&self, file: &str) -> Option<&BTreeSet<String>> {
        self.importing.files.get(file)
    }

    fn takes_clause_names(&self) -> bool {
        matches!(self.naming, Naming::Second { unnamed: true, .. })
    }

    fn wants_loaded(&self) -> bool {
        matches!(self.naming, Naming::Second { .. }) && !self.loose
    }

    fn mention(&self, region: Option<Region>, known: bool) -> Mention {
        match (region == Some(Region::Quoted), known) {
            (true, true) => Mention::Quoted,
            (true, false) => Mention::DynamicUnconfirmed,
            (false, true) => Mention::Accounted,
            (false, false) => Mention::Unconfirmed,
        }
    }

    fn settle(
        &mut self,
        client: &mut Client,
        settling: Settling,
        found: &mut Confirmed,
        gaps: &mut BTreeSet<Gap>,
    ) -> Result<Settled, Reason> {
        let proven = !self.importing.suffixed && found.loaded.as_ref().is_some_and(|loaded| {
            let opened = settling.open.iter().map(String::as_str).chain([settling.ask.file]).chain(settling.asked_at).collect();
            every_file_held(client, loaded, &opened)
        });
        if self.loose {
            gaps.insert(Gap::NoProjectConfig);
        }
        let second = matches!(self.naming, Naming::Second { .. });
        let unfollowed = self.importing.files.keys().any(|name| !found.spans.contains_key(name));
        let declared = match &self.naming {
            Naming::Second { declared, .. } => declared.clone(),
            Naming::One => None,
        };
        let aliased = match &declared {
            Some(declared) if !self.loose => named_without_a_use(client, declared, found, gaps)?,
            _ => false,
        };
        let unsure = second && (self.loose || unfollowed || aliased || !proven);
        if (unfollowed || aliased || (second && !proven)) && !self.loose {
            gaps.insert(Gap::DefaultExport);
        }
        let module = match &declared {
            Some(declared) if unsure => Some(Module::of(client, declared).name().to_string()),
            _ => None,
        };
        Ok(Settled { names: vec![settling.ask.name().to_string()], files: Vec::new(), accounted: BTreeSet::new(), unsure, module })
    }
}

fn leading_word(held: &[u8]) -> &[u8] {
    let end = held.iter().position(|b| !word_byte(*b)).unwrap_or(held.len());
    &held[..end]
}

fn without_word(held: &[u8]) -> &[u8] {
    held[..held.len() - last_word(held).len()].trim_ascii_end()
}

fn opening(held: &[u8], open: u8, close: u8) -> Option<usize> {
    let mut depth = 0usize;
    for (at, byte) in held.iter().enumerate().rev() {
        if *byte == close && !(close == b'>' && at > 0 && held[at - 1] == b'=') {
            depth += 1;
        } else if *byte == open {
            depth = depth.checked_sub(1)?;
            if depth == 0 {
                return Some(at);
            }
        }
    }
    None
}

fn term_start(held: &[u8]) -> usize {
    let mut held = held.trim_ascii_end();
    loop {
        let shorter = match held.last() {
            Some(b'>') => opening(held, b'<', b'>'),
            Some(b']') if held.ends_with(b"[]") => Some(held.len() - 2),
            Some(b']') => return opening(held, b'[', b']').unwrap_or(0),
            Some(b')') => return opening(held, b'(', b')').unwrap_or(0),
            Some(b'}') => return opening(held, b'{', b'}').unwrap_or(0),
            _ => return held.len() - last_word(held).len(),
        };
        match shorter {
            Some(at) => held = held[..at].trim_ascii_end(),
            None => return 0,
        }
    }
}

fn enclosure(held: &[u8]) -> (Option<usize>, bool) {
    let (mut depth, mut ternary, mut segment) = (0usize, false, true);
    for (at, byte) in held.iter().enumerate().rev() {
        match byte {
            b')' | b']' | b'}' => depth += 1,
            b'(' | b'[' | b'{' if depth == 0 => return (Some(at), ternary),
            b'(' | b'[' | b'{' => depth -= 1,
            b',' | b';' if depth == 0 => segment = false,
            b'?' if depth == 0 && segment => {
                let chained = matches!(held.get(at + 1), Some(b'.' | b':' | b'?' | b')' | b',')) || (at > 0 && held[at - 1] == b'?');
                ternary |= !chained;
            }
            _ => {}
        }
    }
    (None, ternary)
}

fn colon_annotates(held: &[u8]) -> bool {
    let held = held.trim_ascii_end();
    if held.ends_with(b"?") {
        return true;
    }
    let lead = held[..term_start(held)].trim_ascii_end();
    if matches!(last_word(lead), b"const" | b"let" | b"var") {
        return true;
    }
    let (open, ternary) = enclosure(held);
    if ternary {
        return false;
    }
    if held.ends_with(b")") {
        return true;
    }
    match open.map(|at| (held[at], at)) {
        Some((b'(', _)) => true,
        Some((b'{', at)) => type_braces(&held[..at]),
        _ => false,
    }
}

fn type_braces(head: &[u8]) -> bool {
    let head = head.trim_ascii_end();
    if let Some(before) = head.strip_suffix(b":") {
        return colon_annotates(before);
    }
    if head.ends_with(b"||") || head.ends_with(b"&&") {
        return false;
    }
    if head.ends_with(b"|") || head.ends_with(b"&") || head.ends_with(b"<") {
        return true;
    }
    if let Some(before) = head.strip_suffix(b"=") {
        let name = &before[..term_start(before)];
        return last_word(name.trim_ascii_end()) == b"type";
    }
    let from = head.iter().rposition(|b| matches!(b, b';' | b'{' | b'}')).map_or(0, |at| at + 1);
    head[from..].split(|b| !word_byte(*b)).any(|word| matches!(word, b"interface" | b"class"))
}

fn annotated(before: &[u8]) -> bool {
    let mut held = before.trim_ascii_end();
    loop {
        if let Some(rest) = held.strip_suffix(b":") {
            return colon_annotates(rest);
        }
        if held.ends_with(b"||") || held.ends_with(b"&&") {
            return false;
        }
        let next = if let Some(rest) = held.strip_suffix(b"|").or_else(|| held.strip_suffix(b"&")) {
            let rest = rest.trim_ascii_end();
            if rest.ends_with(b":") { rest } else { &rest[..term_start(rest)] }
        } else if let Some(rest) = held.strip_suffix(b".").or_else(|| held.strip_suffix(b"<")) {
            &rest[..term_start(rest)]
        } else if held.ends_with(b",") {
            match generic_open(held) {
                Some(at) => &held[..term_start(&held[..at])],
                None => return false,
            }
        } else if matches!(last_word(held), b"keyof" | b"readonly") {
            without_word(held)
        } else {
            return false;
        };
        held = next.trim_ascii_end();
    }
}

fn generic_open(held: &[u8]) -> Option<usize> {
    let (mut angles, mut others) = (0usize, 0usize);
    for (at, byte) in held.iter().enumerate().rev() {
        match byte {
            b'>' if !(at > 0 && held[at - 1] == b'=') => angles += 1,
            b'<' if angles == 0 => return (others == 0).then_some(at),
            b'<' => angles -= 1,
            b')' | b']' | b'}' => others += 1,
            b'(' | b'[' | b'{' => others = others.checked_sub(1)?,
            b';' if others == 0 => return None,
            _ => {}
        }
    }
    None
}

fn in_clause(code: &[u8], at: usize) -> bool {
    let Some(brace) = code[..at].iter().rposition(|b| matches!(b, b'{' | b'}' | b';' | b'(' | b')' | b'=')) else { return false };
    if code[brace] != b'{' {
        return false;
    }
    let mut head = code[..brace].trim_ascii_end();
    if let Some(rest) = head.strip_suffix(b",") {
        head = without_word(rest.trim_ascii_end());
    }
    if last_word(head) == b"type" {
        head = without_word(head);
    }
    matches!(last_word(head), b"import" | b"export")
}

struct Script {
    text: String,
    code: Vec<u8>,
    regions: Vec<(usize, usize, Region)>,
    imports: Vec<(usize, usize)>,
}

fn word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'$' || b >= 0x80
}

fn quoted_end(bytes: &[u8], from: usize, quote: u8) -> usize {
    let mut at = from;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' => at += 2,
            b'\n' => return at,
            b if b == quote => return at,
            _ => at += 1,
        }
    }
    bytes.len()
}

fn regex_end(bytes: &[u8], from: usize) -> Option<usize> {
    let mut at = from;
    let mut class = false;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' => at += 1,
            b'\n' => return None,
            b'[' => class = true,
            b']' => class = false,
            b'/' if !class => return Some(at),
            _ => {}
        }
        at += 1;
    }
    None
}

fn value_before(code: &[u8]) -> bool {
    let held = code.trim_ascii_end();
    match held.last() {
        Some(b')' | b']') => true,
        Some(b) if word_byte(*b) => {
            let start = held.iter().rposition(|b| !word_byte(*b)).map_or(0, |p| p + 1);
            !matches!(
                &held[start..],
                b"return" | b"typeof" | b"instanceof" | b"in" | b"of" | b"new" | b"delete" | b"void" | b"throw" | b"case" | b"yield" | b"await"
            )
        }
        _ => false,
    }
}

fn last_word(held: &[u8]) -> &[u8] {
    let start = held.iter().rposition(|b| !word_byte(*b)).map_or(0, |p| p + 1);
    &held[start..]
}

struct Imported {
    spec: String,
    names: Vec<String>,
    reexports: bool,
}

impl Script {
    fn of(text: &str) -> Script {
        let bytes = text.as_bytes();
        let mut script = Script { text: text.to_string(), code: bytes.to_vec(), regions: Vec::new(), imports: Vec::new() };
        let mut templates: Vec<usize> = Vec::new();
        let mut at = 0;
        while at < bytes.len() {
            let next = bytes.get(at + 1).copied();
            match bytes[at] {
                b'/' if next == Some(b'/') => {
                    let end = bytes[at..].iter().position(|b| *b == b'\n').map_or(bytes.len(), |p| at + p);
                    script.blank(at, end, Region::Comment);
                    at = end;
                }
                b'/' if next == Some(b'*') => {
                    let end = text[at + 2..].find("*/").map_or(bytes.len(), |p| at + 2 + p + 2);
                    script.blank(at, end, Region::Comment);
                    at = end;
                }
                b'/' if !value_before(&script.code[..at]) => match regex_end(bytes, at + 1) {
                    Some(end) => {
                        script.blank(at + 1, end, Region::Quoted);
                        at = end + 1;
                    }
                    None => at += 1,
                },
                quote @ (b'\'' | b'"') => {
                    let end = quoted_end(bytes, at + 1, quote).min(bytes.len());
                    script.blank(at + 1, end, Region::Quoted);
                    at = end + 1;
                }
                b'`' => at = script.template(bytes, at + 1, &mut templates),
                b'{' => {
                    if let Some(depth) = templates.last_mut() {
                        *depth += 1;
                    }
                    at += 1;
                }
                b'}' => match templates.last_mut() {
                    Some(0) => {
                        templates.pop();
                        at = script.template(bytes, at + 1, &mut templates);
                    }
                    Some(depth) => {
                        *depth -= 1;
                        at += 1;
                    }
                    None => at += 1,
                },
                _ => at += 1,
            }
        }
        script.find_imports();
        script
    }

    fn template(&mut self, bytes: &[u8], from: usize, open: &mut Vec<usize>) -> usize {
        let mut at = from;
        while at < bytes.len() {
            match bytes[at] {
                b'\\' => at += 2,
                b'`' => {
                    self.blank(from, at, Region::Quoted);
                    return at + 1;
                }
                b'$' if bytes.get(at + 1) == Some(&b'{') => {
                    self.blank(from, at, Region::Quoted);
                    open.push(0);
                    return at + 2;
                }
                _ => at += 1,
            }
        }
        self.blank(from, bytes.len(), Region::Quoted);
        bytes.len()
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

    fn find_imports(&mut self) {
        let code = &self.code;
        let mut found = Vec::new();
        for (at, window) in code.windows(6).enumerate() {
            let export = window == b"export";
            if !(export || window == b"import") || (at > 0 && (word_byte(code[at - 1]) || code[at - 1] == b'.')) {
                continue;
            }
            if code.get(at + 6).is_some_and(|b| word_byte(*b)) {
                continue;
            }
            let rest = code[at + 6..].trim_ascii_start();
            let rest = rest.strip_prefix(b"type ").map_or(rest, <[u8]>::trim_ascii_start);
            if export && !matches!(rest.first(), Some(b'{' | b'*')) {
                continue;
            }
            if !export && matches!(rest.first(), Some(b'(' | b'.')) {
                continue;
            }
            let mut end = at + 6;
            while end < code.len() && !matches!(code[end], b';' | b'\'' | b'"') {
                if code[end] == b'}' && export && !code[end + 1..].trim_ascii_start().starts_with(b"from") {
                    end = at;
                    break;
                }
                end += 1;
            }
            if end > at && end < code.len() && code[end] != b';' {
                found.push((at, end));
            }
        }
        self.imports = found;
    }

    fn local_names(&self, name: &str) -> Vec<&str> {
        let code = &self.code;
        let name = name.as_bytes();
        if name.is_empty() {
            return Vec::new();
        }
        let mut found = Vec::new();
        for (at, window) in code.windows(name.len()).enumerate() {
            let end = at + name.len();
            if window != name || (at > 0 && word_byte(code[at - 1])) || code.get(end).is_some_and(|b| word_byte(*b)) {
                continue;
            }
            let rest = code[end..].trim_ascii_start();
            if leading_word(rest) != b"as" || !in_clause(code, at) {
                continue;
            }
            let after = rest[2..].trim_ascii_start();
            let start = code.len() - after.len();
            if let Some(local) = self.text.get(start..start + leading_word(after).len()).filter(|local| !local.is_empty()) {
                found.push(local);
            }
        }
        found
    }

    fn imports_of(&self) -> Vec<Imported> {
        let mut found = Vec::new();
        for (from, to, region) in &self.regions {
            let quoted = *region == Region::Quoted && *from > 0 && matches!(self.code[from - 1], b'\'' | b'"' | b'`');
            if !quoted {
                continue;
            }
            let Some(spec) = self.text.get(*from..*to) else { continue };
            let before = self.code[..from - 1].trim_ascii_end();
            let (statement, called) = match before.strip_suffix(b"(") {
                Some(rest) if matches!(last_word(rest.trim_ascii_end()), b"require" | b"import") => (rest, true),
                Some(_) => continue,
                None if matches!(last_word(before), b"from" | b"import") => (before, false),
                None => continue,
            };
            let openers: &[&[u8]] = if called { &[b"const", b"let", b"var", b"import", b"export"] } else { &[b"import", b"export"] };
            let mut at = statement.len();
            let mut opened = None;
            while at > 0 && !(called && statement[at - 1] == b';') {
                at -= 1;
                let starts = at == 0 || !(word_byte(statement[at - 1]) || statement[at - 1] == b'.');
                if starts && openers.contains(&leading_word(&statement[at..])) {
                    opened = Some(at);
                    break;
                }
            }
            let start = opened.unwrap_or(statement.len());
            let clause = &statement[start..];
            let star = clause.strip_prefix(b"export").map(<[u8]>::trim_ascii_start).and_then(|rest| rest.strip_prefix(b"*"));
            let reexports = leading_word(clause) == b"export" && !star.is_some_and(|rest| leading_word(rest.trim_ascii_start()) != b"as");
            let mut names: Vec<String> = self
                .words(start, statement.len())
                .filter(|word| !matches!(*word, "import" | "export" | "from" | "const" | "let" | "var" | "as" | "type" | "require" | "await"))
                .map(str::to_string)
                .collect();
            names.push("default".to_string());
            found.push(Imported { spec: spec.to_string(), names, reexports });
        }
        found
    }

    fn words(&self, from: usize, to: usize) -> impl Iterator<Item = &str> {
        let mut at = from;
        std::iter::from_fn(move || {
            while at < to && !word_byte(self.code[at]) {
                at += 1;
            }
            if at >= to {
                return None;
            }
            let start = at;
            at += leading_word(&self.code[at..to]).len();
            self.text.get(start..at)
        })
    }

    fn hands_on(&self, names: &[String]) -> bool {
        let code = &self.code;
        let holds = |word: &[u8]| word != b"default" && names.iter().any(|name| name.as_bytes() == word);
        (0..code.len()).any(|at| {
            if at > 0 && (word_byte(code[at - 1]) || code[at - 1] == b'.') {
                return false;
            }
            let word = leading_word(&code[at..]);
            let rest = code[at + word.len()..].trim_ascii_start();
            if word == b"module" {
                let value = rest.strip_prefix(b".exports").map(<[u8]>::trim_ascii_start).and_then(|r| r.strip_prefix(b"="));
                return value.is_some_and(|value| holds(leading_word(value.trim_ascii_start())));
            }
            if word != b"export" {
                return false;
            }
            if let Some(value) = rest.strip_prefix(b"=") {
                return holds(leading_word(value.trim_ascii_start()));
            }
            if leading_word(rest) == b"default" {
                return holds(leading_word(rest[b"default".len()..].trim_ascii_start()));
            }
            let Some(list) = rest.strip_prefix(b"{") else { return false };
            let end = list.iter().position(|b| *b == b'}').unwrap_or(list.len());
            list[..end].split(|b| !word_byte(*b)).any(holds) && leading_word(list.get(end + 1..).unwrap_or_default().trim_ascii_start()) != b"from"
        })
    }

    fn without_comments(&self) -> String {
        let mut held = self.text.clone().into_bytes();
        for (from, to, region) in &self.regions {
            if *region == Region::Comment {
                held[*from..*to].fill(b' ');
            }
        }
        for at in 0..held.len() {
            if self.code[at] == b',' {
                let next = self.code[at + 1..].iter().find(|b| !b.is_ascii_whitespace());
                if matches!(next, Some(b'}' | b']')) {
                    held[at] = b' ';
                }
            }
        }
        String::from_utf8_lossy(&held).into_owned()
    }

    fn exported_by_value(&self, name_at: usize, name: &str) -> bool {
        let code = &self.code;
        let name = name.as_bytes();
        (0..code.len()).any(|at| {
            if !code[at..].starts_with(name) || (at > 0 && (word_byte(code[at - 1]) || code[at - 1] == b'.')) {
                return false;
            }
            let after = &code[at + name.len()..];
            if after.first().is_some_and(|b| word_byte(*b)) || at == name_at {
                return false;
            }
            let rest = after.iter().position(|b| !matches!(b, b' ' | b'\t' | b'\r')).map_or(&after[after.len()..], |p| &after[p..]);
            let ends = matches!(rest.first(), None | Some(b';' | b'\n')) || matches!(leading_word(rest), b"as" | b"satisfies");
            let before = code[..at].trim_ascii_end();
            let assigned = before.strip_suffix(b"=").map(<[u8]>::trim_ascii_end);
            let by_default = last_word(before) == b"default" && last_word(without_word(before)) == b"export";
            let by_assignment = assigned.is_some_and(|left| last_word(left) == b"export" || left.ends_with(b"module.exports"));
            ends && (by_default || by_assignment)
        })
    }

    fn unnamed_default(&self, name_at: usize, name: &str) -> bool {
        name == "default" && self.code.get(..name_at).is_some_and(|before| last_word(before.trim_ascii_end()) == b"export")
    }

    fn renames(&self, name: &str) -> bool {
        let code = &self.code;
        let locals: Vec<String> = self.local_names(name).into_iter().filter(|local| *local != name).map(str::to_string).collect();
        let held = |word: &[u8]| word == name.as_bytes() || locals.iter().any(|local| local.as_bytes() == word);
        let words = (0..code.len()).filter(|at| word_byte(code[*at]) && (*at == 0 || !word_byte(code[*at - 1])));
        for at in words {
            let word = leading_word(&code[at..]);
            let rest = code[at + word.len()..].trim_ascii_start();
            if word == b"exports" {
                return true;
            }
            if word == b"export" {
                let by_default = leading_word(rest) == b"default" && held(leading_word(rest[b"default".len()..].trim_ascii_start()));
                if rest.starts_with(b"=") || by_default {
                    return true;
                }
            }
            if word == name.as_bytes() && leading_word(rest) == b"as" && leading_word(rest[2..].trim_ascii_start()) != word {
                let clause = code[..at].iter().rposition(|b| *b == b'{').map(|brace| code[..brace].trim_ascii_end());
                let exported = clause.is_some_and(|before| {
                    let before = if last_word(before) == b"type" { without_word(before) } else { before };
                    last_word(before) == b"export"
                });
                if exported {
                    return true;
                }
            }
        }
        !locals.is_empty() && self.hands_on(&locals)
    }

    fn default_export(&self, name_at: usize, name: &str) -> bool {
        if self.unnamed_default(name_at, name) || self.local_names(name).contains(&"default") || self.exported_by_value(name_at, name) {
            return true;
        }
        let mut before = self.code[..name_at].trim_ascii_end();
        loop {
            if let Some(rest) = before.strip_suffix(b"*") {
                before = rest.trim_ascii_end();
            } else if matches!(last_word(before), b"async" | b"abstract" | b"function" | b"class" | b"interface" | b"enum") {
                before = without_word(before);
            } else {
                break;
            }
        }
        last_word(before) == b"default" && last_word(without_word(before)) == b"export"
    }

    fn region(&self, offset: usize) -> Option<Region> {
        let index = self.regions.partition_point(|(from, _, _)| *from <= offset);
        let (_, to, region) = self.regions.get(index.checked_sub(1)?)?;
        (offset < *to).then_some(*region)
    }

    fn imported(&self, offset: usize) -> bool {
        self.imports.iter().any(|(from, to)| *from < offset && offset < *to)
    }

    fn kind(&self, start: usize, end: usize) -> Use {
        if self.imported(start) {
            return Use::Import;
        }
        let after = self.code[end..].trim_ascii_start();
        let before = self.code[..start].trim_ascii_end();
        let renamed = last_word(before) == b"as" && in_clause(&self.code, start);
        if !renamed && (matches!(last_word(before), b"extends" | b"implements" | b"keyof" | b"satisfies" | b"infer" | b"as") || annotated(before)) {
            return Use::Type;
        }
        if after.starts_with(b"(") || after.starts_with(b"?.(") || last_word(before) == b"new" {
            return Use::Call;
        }
        if after.starts_with(b"<") {
            let mut depth = 0;
            for (at, byte) in after.iter().enumerate() {
                match byte {
                    b'<' => depth += 1,
                    b'>' => depth -= 1,
                    b';' | b'\n' => break,
                    _ => {}
                }
                if depth == 0 {
                    if after[at + 1..].starts_with(b"(") {
                        return Use::Call;
                    }
                    break;
                }
            }
        }
        let assigns = (after.starts_with(b"=") && !after.starts_with(b"==") && !after.starts_with(b"=>"))
            || [&b"+="[..], b"-=", b"*=", b"/=", b"%=", b"&=", b"|=", b"^=", b"??=", b"||=", b"&&=", b"++", b"--"]
                .iter()
                .any(|op| after.starts_with(op));
        if assigns || before.ends_with(b"++") || before.ends_with(b"--") {
            return Use::Write;
        }
        Use::Reference
    }
}

fn ending(path: &str) -> &str {
    path.rsplit_once('.').map_or("", |(_, ending)| ending)
}

fn bare(path: &str) -> &str {
    match path.rsplit_once('.') {
        Some((stem, ending)) if ENDINGS.contains(&ending) => stem,
        _ => path,
    }
}

fn folder(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

fn joined(base: &str, spec: &str) -> Option<String> {
    let mut parts: Vec<&str> = base.split('/').filter(|part| !part.is_empty()).collect();
    for part in spec.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    Some(parts.join("/"))
}

struct Alias {
    pattern: String,
    targets: Vec<String>,
}

impl Alias {
    fn taken<'a>(&self, spec: &'a str) -> Option<&'a str> {
        match self.pattern.split_once('*') {
            Some((head, tail)) => spec.strip_prefix(head)?.strip_suffix(tail),
            None => (spec == self.pattern).then_some(""),
        }
    }
}

struct Module {
    file: String,
    bases: Vec<String>,
    aliases: Vec<Alias>,
    packages: Vec<String>,
    suffixed: bool,
}

fn read_json(client: &mut Client, name: &str) -> Option<Value> {
    let file = client.load(name).ok()?;
    serde_json::from_str(&Script::of(file.content.text.trim_start_matches('\u{feff}')).without_comments()).ok()
}

fn strings(value: &Value, found: &mut Vec<String>) {
    match value {
        Value::String(text) => found.push(text.clone()),
        Value::Array(items) => items.iter().for_each(|item| strings(item, found)),
        Value::Object(map) => map.values().for_each(|item| strings(item, found)),
        _ => {}
    }
}

impl Module {
    fn of(client: &mut Client, file: &str) -> Module {
        let mut module = Module { file: file.to_string(), bases: Vec::new(), aliases: Vec::new(), packages: Vec::new(), suffixed: false };
        let mut configs: Vec<String> = backend::project_files(client.spec.root, &client.listed, Group::Script);
        let mut at = 0;
        while at < configs.len() {
            let name = configs[at].clone();
            at += 1;
            let Some(value) = read_json(client, &name) else { continue };
            let mut extended = Vec::new();
            strings(&value["extends"], &mut extended);
            for base in extended.iter().filter(|base| base.starts_with('.')) {
                let found = joined(folder(&name), base)
                    .into_iter()
                    .flat_map(|base| [base.clone(), format!("{base}.json")])
                    .find(|base| client.listed.contains(base));
                if let Some(found) = found.filter(|found| !configs.contains(found) && configs.len() < at + EXTENDED) {
                    configs.push(found);
                }
            }
            let options = &value["compilerOptions"];
            let mut suffixes = Vec::new();
            strings(&options["moduleSuffixes"], &mut suffixes);
            module.suffixed |= suffixes.iter().any(|suffix| !suffix.is_empty());
            let base = options["baseUrl"].as_str().and_then(|base| joined(folder(&name), base));
            let under = base.clone().unwrap_or_else(|| folder(&name).to_string());
            module.bases.extend(base);
            for (pattern, held) in options["paths"].as_object().into_iter().flatten() {
                let mut targets = Vec::new();
                strings(held, &mut targets);
                let targets = targets.iter().filter_map(|target| joined(&under, target)).collect();
                module.aliases.push(Alias { pattern: pattern.clone(), targets });
            }
        }
        let mut above = folder(file).to_string();
        loop {
            let manifest = if above.is_empty() { "package.json".to_string() } else { format!("{above}/package.json") };
            if client.listed.contains(&manifest)
                && let Some(value) = read_json(client, &manifest)
            {
                module.packages.extend(value["name"].as_str().map(str::to_string));
                for (pattern, held) in value["imports"].as_object().into_iter().flatten() {
                    let mut targets = Vec::new();
                    strings(held, &mut targets);
                    let targets = targets.iter().filter_map(|target| joined(&above, target)).collect();
                    module.aliases.push(Alias { pattern: pattern.clone(), targets });
                }
            }
            if above.is_empty() {
                break;
            }
            above = folder(&above).to_string();
        }
        module
    }

    fn index(&self) -> bool {
        bare(&self.file).rsplit('/').next() == Some("index")
    }

    fn name(&self) -> &str {
        let stem = bare(&self.file);
        let stem = if self.index() && !folder(stem).is_empty() { folder(stem) } else { stem };
        stem.rsplit('/').next().unwrap_or(stem)
    }

    fn file_names(&self) -> BTreeSet<String> {
        let stem = bare(&self.file);
        BTreeSet::from([self.name().to_string(), stem.rsplit('/').next().unwrap_or(stem).to_string()])
    }

    fn is(&self, path: &str) -> bool {
        let stem = bare(&self.file);
        path == self.file || path == stem || bare(path) == stem || (self.index() && path == folder(stem))
    }

    fn named_by(&self, importer: &str, spec: &str) -> bool {
        let spec = spec.split(['?', '#']).next().filter(|s| !s.is_empty()).unwrap_or(spec);
        if spec == "." || spec == ".." || spec.starts_with("./") || spec.starts_with("../") {
            return joined(folder(importer), spec).is_some_and(|path| self.is(&path));
        }
        if self.bases.iter().filter_map(|base| joined(base, spec)).any(|path| self.is(&path)) {
            return true;
        }
        let aliased = self.aliases.iter().any(|alias| {
            alias.taken(spec).is_some_and(|taken| alias.targets.iter().any(|target| self.is(&target.replace('*', taken))))
        });
        if aliased {
            return true;
        }
        if self.packages.iter().any(|name| spec.strip_prefix(name.as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))) {
            return true;
        }
        let parts: Vec<&str> = spec.split('/').collect();
        let marked = spec.starts_with(['@', '~', '#', '$']);
        let tails = [Some(&parts[..]), marked.then(|| &parts[1..])];
        tails.into_iter().flatten().filter(|tail| tail.len() > usize::from(!marked)).any(|tail| {
            let tail = tail.join("/");
            let stem = bare(&self.file);
            let ends = |path: &str| path == bare(&tail) || path.ends_with(&format!("/{}", bare(&tail)));
            ends(stem) || (self.index() && ends(folder(stem)))
        })
    }

    fn patterns(&self) -> Vec<String> {
        let mut found = vec![self.name().to_string()];
        if self.index() {
            for near in [".", "..", "./", "../"] {
                found.extend([format!("'{near}'"), format!("\"{near}\"")]);
            }
        }
        for alias in &self.aliases {
            if alias.targets.iter().any(|target| target.contains('*') || self.is(target)) {
                found.push(alias.pattern.split('*').next().unwrap_or_default().to_string());
            }
        }
        found.extend(self.packages.iter().cloned());
        found.retain(|pattern| !pattern.is_empty());
        found
    }
}

struct Importers {
    files: BTreeMap<String, BTreeSet<String>>,
    cut: bool,
    suffixed: bool,
}

fn importing_files(client: &Client, patterns: &[&str], declared: &str) -> Result<Vec<String>, Reason> {
    let mut names = definition::matching(client.spec.root, &[], patterns)?;
    names.retain(|name| {
        (ENDINGS.contains(&ending(name)) || FRAMEWORK_ENDINGS.contains(&ending(name)))
            && client.listed.contains(name)
            && !name.starts_with(".bee/tmp/")
            && !name.starts_with(".bee/logs/")
            && name != declared
    });
    Ok(names)
}

fn named_without_a_use(client: &mut Client, declared: &str, found: &Confirmed, gaps: &mut BTreeSet<Gap>) -> Result<bool, Reason> {
    let wanted = Module::of(client, declared).file_names();
    let patterns: Vec<&str> = wanted.iter().map(String::as_str).collect();
    let mut names = importing_files(client, &patterns, declared)?;
    names.retain(|name| !found.spans.contains_key(name));
    if names.len() > SCANNED {
        names.truncate(SCANNED);
        gaps.insert(Gap::OpenLimit);
    }
    Ok(names.iter().any(|name| {
        let Ok(file) = client.load(name) else { return true };
        Script::of(&file.content.text).imports_of().iter().any(|import| {
            let spec = import.spec.split(['?', '#']).next().unwrap_or_default();
            let last = spec.trim_end_matches('/').rsplit('/').next().unwrap_or_default();
            wanted.contains(bare(last))
        })
    }))
}

fn importers(client: &mut Client, declared: &str) -> Result<Importers, Reason> {
    let mut found = Importers { files: BTreeMap::new(), cut: false, suffixed: false };
    let mut modules = vec![declared.to_string()];
    let mut at = 0;
    while at < modules.len() {
        let module = Module::of(client, &modules[at]);
        at += 1;
        found.suffixed |= module.suffixed;
        let patterns = module.patterns();
        let patterns: Vec<&str> = patterns.iter().map(String::as_str).collect();
        let mut names = importing_files(client, &patterns, declared)?;
        if names.len() > SCANNED {
            names.truncate(SCANNED);
            found.cut = true;
        }
        for name in names {
            let Ok(file) = client.load(&name) else {
                found.cut = true;
                continue;
            };
            let script = Script::of(&file.content.text);
            let mut bound = BTreeSet::new();
            let mut passes_on = false;
            for import in script.imports_of() {
                if !module.named_by(&name, &import.spec) {
                    continue;
                }
                passes_on |= import.reexports || script.hands_on(&import.names);
                bound.extend(import.names);
            }
            if bound.is_empty() {
                continue;
            }
            found.files.entry(name.clone()).or_default().extend(bound);
            if passes_on && !modules.contains(&name) {
                modules.push(name);
            }
        }
    }
    Ok(found)
}

fn every_file_held(client: &Client, loaded: &HashSet<String>, opened: &BTreeSet<&str>) -> bool {
    let root = client.spec.root.path();
    let missed: Vec<PathBuf> = client
        .listed
        .iter()
        .filter(|name| Group::Script.owns(name) && !opened.contains(name.as_str()))
        .map(|name| root.join(name))
        .filter(|full| !full.to_str().is_some_and(|full| loaded.contains(full)))
        .filter_map(|full| full.canonicalize().ok())
        .collect();
    if missed.is_empty() {
        return true;
    }
    let real: HashSet<PathBuf> = loaded.iter().filter_map(|name| std::fs::canonicalize(name).ok()).collect();
    missed.iter().all(|full| real.contains(full))
}

fn renamed_somewhere(client: &mut Client, name: &str, texts: &[String]) -> bool {
    texts.iter().filter(|file| Group::Script.owns(file)).any(|file| match client.load(file) {
        Ok(file) => Script::of(&file.content.text).renames(name),
        Err(_) => true,
    })
}
