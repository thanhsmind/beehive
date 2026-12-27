use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::path::{Component, Path};
use unicode_normalization::char::is_combining_mark;

pub(crate) const SOURCE_LIMIT: u64 = 1024 * 1024;
const NEST_LIMIT: usize = 200;
const CANDIDATE_LIMIT: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SymbolName(Vec<String>);

impl SymbolName {
    pub(crate) fn parse(text: &str) -> Option<SymbolName> {
        let parts: Vec<String> = text.split("::").flat_map(|part| part.split(['.', '/'])).map(str::to_string).collect();
        parts.iter().all(|p| !p.is_empty() && !p.chars().any(char::is_whitespace)).then_some(SymbolName(parts))
    }

    fn last(&self) -> &str {
        self.0.last().map_or("", String::as_str)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sort {
    Type,
    Module,
    Impl,
    Function,
}

#[derive(Debug, Clone)]
pub(crate) struct Declaration {
    pub(crate) full: String,
    name: SymbolName,
    sort: Sort,
    span: Range<usize>,
    own: Vec<Range<usize>>,
    sure: bool,
}

impl Declaration {
    fn shape<'a>(&self, text: &'a str) -> Vec<&'a str> {
        let mut at = self.span.start;
        let mut out = Vec::new();
        for own in &self.own {
            out.push(&text[at..own.start]);
            at = own.end;
        }
        out.push(&text[at..self.span.end]);
        out
    }

    fn lines(&self, text: &str) -> (usize, usize) {
        let line = |at: usize| text.as_bytes()[..at].iter().filter(|b| **b == b'\n').count() + 1;
        (line(self.span.start), line(self.span.end.saturating_sub(1).max(self.span.start)))
    }
}

#[derive(Debug)]
pub(crate) enum Scan {
    Read(Vec<Declaration>),
    Unknown(&'static str),
}

#[derive(Debug, Clone, Copy)]
enum Language {
    Script { jsx: bool },
    Python,
    Rust,
}

fn language(file: &str) -> Option<Language> {
    match Path::new(file).extension()?.to_str()? {
        "ts" | "mts" | "cts" => Some(Language::Script { jsx: false }),
        "tsx" | "js" | "jsx" | "mjs" | "cjs" => Some(Language::Script { jsx: true }),
        "py" | "pyi" => Some(Language::Python),
        "rs" => Some(Language::Rust),
        _ => None,
    }
}

pub(crate) fn declarations(file: &str, text: &str) -> Scan {
    let Some(language) = language(file) else { return Scan::Unknown("the language of the file is not read") };
    if text.len() as u64 > SOURCE_LIMIT {
        return Scan::Unknown("the file is above 1 MiB");
    }
    let found = match language {
        Language::Script { jsx } => script(text, jsx),
        Language::Python => python(text),
        Language::Rust => rust(text),
    };
    match found {
        Ok(found) => Scan::Read(found),
        Err(why) => Scan::Unknown(why),
    }
}

const UNBALANCED: &str = "the scanner cannot balance the file";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Word,
    Mark(u8),
    Arrow,
    Literal,
}

#[derive(Debug, Clone, Copy)]
struct Tok {
    kind: Kind,
    start: usize,
    end: usize,
    broke: bool,
}

struct Cursor<'a> {
    text: &'a str,
    at: usize,
}

impl<'a> Cursor<'a> {
    fn rest(&self) -> &'a str {
        &self.text[self.at..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn second(&self) -> Option<char> {
        self.rest().chars().nth(1)
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.at += c.len_utf8();
        Some(c)
    }

    fn eat(&mut self, what: &str) -> bool {
        let there = self.rest().starts_with(what);
        if there {
            self.at += what.len();
        }
        there
    }

    fn while_is(&mut self, wanted: impl Fn(char) -> bool) {
        while self.peek().is_some_and(&wanted) {
            self.bump();
        }
    }

    fn line_rest(&mut self) {
        self.while_is(|c| !matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}'));
    }

    fn quoted(&mut self, quote: char, lines: bool) -> Result<(), &'static str> {
        loop {
            match self.bump().ok_or(UNBALANCED)? {
                '\\' => {
                    if self.bump() == Some('\r') {
                        self.eat("\n");
                    }
                }
                '\n' | '\r' if !lines => return Err(UNBALANCED),
                c if c == quote => return Ok(()),
                _ => {}
            }
        }
    }
}

fn starts_word(c: char) -> bool {
    c.is_alphabetic() || c == '_' || c == '$'
}

fn in_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$' || c == '\u{200c}' || c == '\u{200d}' || is_combining_mark(c)
}

fn mates(toks: &[Tok]) -> Result<Vec<usize>, &'static str> {
    let mut mate = vec![0; toks.len()];
    let mut open: Vec<(u8, usize)> = Vec::new();
    for (i, tok) in toks.iter().enumerate() {
        match tok.kind {
            Kind::Mark(b @ (b'(' | b'[' | b'{')) => {
                open.push((b, i));
                if open.len() > NEST_LIMIT {
                    return Err("the file nests too deep");
                }
            }
            Kind::Mark(b @ (b')' | b']' | b'}')) => {
                let wanted = match b {
                    b')' => b'(',
                    b']' => b'[',
                    _ => b'{',
                };
                match open.pop() {
                    Some((was, at)) if was == wanted => {
                        mate[at] = i;
                        mate[i] = at;
                    }
                    _ => return Err(UNBALANCED),
                }
            }
            _ => {}
        }
    }
    if open.is_empty() {
        Ok(mate)
    } else {
        Err(UNBALANCED)
    }
}

const VALUE_WORDS: [&str; 14] = ["return", "typeof", "case", "do", "else", "in", "of", "new", "delete", "void", "throw", "instanceof", "yield", "await"];

struct ScriptLex<'a> {
    cursor: Cursor<'a>,
    toks: Vec<Tok>,
    broke: bool,
    jsx: bool,
    closed: bool,
    depth: usize,
}

impl ScriptLex<'_> {
    fn push(&mut self, kind: Kind, start: usize) {
        self.toks.push(Tok { kind, start, end: self.cursor.at, broke: self.broke });
        self.broke = false;
    }

    fn text_of(&self, tok: &Tok) -> &str {
        &self.cursor.text[tok.start..tok.end]
    }

    fn value_comes(&self) -> bool {
        let n = self.toks.len();
        let Some(last) = self.toks.last() else { return true };
        match last.kind {
            Kind::Literal => false,
            Kind::Word => VALUE_WORDS.contains(&self.text_of(last)) && !(n > 1 && self.toks[n - 2].kind == Kind::Mark(b'.')),
            Kind::Mark(b')' | b'}') => self.closed,
            Kind::Mark(b']') => false,
            Kind::Mark(b @ (b'+' | b'-')) => !(n > 1 && self.toks[n - 2].kind == Kind::Mark(b) && self.toks[n - 2].end == last.start),
            Kind::Mark(b'!') => !(n > 1 && self.toks[n - 2].end == last.start && matches!(self.toks[n - 2].kind, Kind::Word | Kind::Mark(b')' | b']'))),
            Kind::Mark(_) | Kind::Arrow => true,
        }
    }

    fn head_of_statement(&self) -> bool {
        let n = self.toks.len();
        n > 0 && matches!(self.text_of(&self.toks[n - 1]), "if" | "while" | "for" | "with" | "await")
    }

    fn block_comes(&self) -> bool {
        match self.toks.last() {
            None => true,
            Some(last) => match last.kind {
                Kind::Word => !matches!(self.text_of(last), "return" | "default" | "yield" | "throw" | "await"),
                Kind::Arrow | Kind::Mark(b')' | b'{' | b'}' | b';') => true,
                _ => false,
            },
        }
    }

    fn code(&mut self, until_brace: bool) -> Result<(), &'static str> {
        self.depth += 1;
        if self.depth > NEST_LIMIT {
            return Err("the file nests too deep");
        }
        let mut open: Vec<bool> = Vec::new();
        loop {
            let start = self.cursor.at;
            let Some(c) = self.cursor.peek() else {
                return if until_brace { Err(UNBALANCED) } else { Ok(()) };
            };
            if matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}') {
                self.broke = true;
                self.cursor.bump();
            } else if c.is_whitespace() || c == '\u{feff}' {
                self.cursor.bump();
            } else if self.cursor.eat("//") {
                self.cursor.line_rest();
            } else if self.cursor.eat("/*") {
                let end = self.cursor.rest().find("*/").ok_or(UNBALANCED)?;
                self.broke |= self.cursor.rest()[..end].contains(['\n', '\r']);
                self.cursor.at += end + 2;
            } else if c == '\'' || c == '"' {
                self.cursor.bump();
                self.cursor.quoted(c, false)?;
                self.push(Kind::Literal, start);
            } else if c == '`' {
                self.cursor.bump();
                self.template(start)?;
            } else if c == '/' && self.value_comes() {
                self.cursor.bump();
                self.regex()?;
                self.push(Kind::Literal, start);
            } else if c == '<' && self.jsx && self.value_comes() && self.opens_element() {
                self.element()?;
            } else if c.is_ascii_digit() {
                self.cursor.while_is(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.');
                self.push(Kind::Literal, start);
            } else if starts_word(c) || (c == '#' && self.cursor.second().is_some_and(starts_word)) {
                self.cursor.bump();
                self.cursor.while_is(in_word);
                self.push(Kind::Word, start);
            } else if c == '\\' {
                return Err("an escape outside a string is not read");
            } else if self.cursor.eat("=>") {
                self.push(Kind::Arrow, start);
            } else {
                self.cursor.bump();
                let mark = if c.is_ascii() { c as u8 } else { 0 };
                match mark {
                    b'(' => open.push(self.head_of_statement()),
                    b'[' => open.push(false),
                    b'{' => open.push(self.block_comes()),
                    b')' | b']' => self.closed = open.pop().ok_or(UNBALANCED)?,
                    b'}' => match open.pop() {
                        Some(block) => self.closed = block,
                        None if until_brace => {
                            self.depth -= 1;
                            return Ok(());
                        }
                        None => return Err(UNBALANCED),
                    },
                    _ => {}
                }
                self.push(Kind::Mark(mark), start);
            }
        }
    }

    fn hole(&mut self) -> Result<(), &'static str> {
        let start = self.cursor.at;
        self.push(Kind::Mark(b'('), start);
        self.code(true)?;
        let end = self.cursor.at;
        self.push(Kind::Mark(b')'), end);
        self.closed = false;
        Ok(())
    }

    fn template(&mut self, start: usize) -> Result<(), &'static str> {
        let mut from = start;
        loop {
            if self.cursor.eat("${") {
                self.push(Kind::Literal, from);
                self.hole()?;
                from = self.cursor.at;
                continue;
            }
            match self.cursor.bump().ok_or(UNBALANCED)? {
                '\\' => {
                    self.cursor.bump();
                }
                '`' => {
                    self.push(Kind::Literal, from);
                    return Ok(());
                }
                _ => {}
            }
        }
    }

    fn regex(&mut self) -> Result<(), &'static str> {
        let mut class = false;
        loop {
            match self.cursor.bump().ok_or(UNBALANCED)? {
                '\\' => {
                    if matches!(self.cursor.bump(), Some('\n' | '\r') | None) {
                        return Err(UNBALANCED);
                    }
                }
                '\n' | '\r' => return Err(UNBALANCED),
                '[' => class = true,
                ']' => class = false,
                '/' if !class => break,
                _ => {}
            }
        }
        self.cursor.while_is(in_word);
        Ok(())
    }

    fn opens_element(&self) -> bool {
        let rest = &self.cursor.rest()[1..];
        if rest.starts_with('>') {
            return true;
        }
        if !rest.chars().next().is_some_and(starts_word) {
            return false;
        }
        let after = rest.trim_start_matches(|c| in_word(c) || matches!(c, '.' | '-' | ':')).trim_start();
        !(after.starts_with(',') || after.starts_with("extends ") || after.starts_with('='))
    }

    fn blank(&mut self) -> Result<(), &'static str> {
        loop {
            self.cursor.while_is(char::is_whitespace);
            if self.cursor.eat("//") {
                self.cursor.line_rest();
            } else if self.cursor.eat("/*") {
                let end = self.cursor.rest().find("*/").ok_or(UNBALANCED)?;
                self.cursor.at += end + 2;
            } else {
                return Ok(());
            }
        }
    }

    fn tag_name(&mut self) {
        self.cursor.while_is(|c| in_word(c) || matches!(c, '.' | '-' | ':'));
    }

    fn element(&mut self) -> Result<(), &'static str> {
        self.depth += 1;
        if self.depth > NEST_LIMIT {
            return Err("the file nests too deep");
        }
        let start = self.cursor.at;
        self.push(Kind::Mark(b'('), start);
        self.cursor.bump();
        self.tag_name();
        if self.cursor.peek() == Some('<') {
            let mut angles = 0usize;
            loop {
                match self.cursor.bump().ok_or(UNBALANCED)? {
                    '<' => angles += 1,
                    '>' => angles -= 1,
                    _ => {}
                }
                if angles == 0 {
                    break;
                }
            }
        }
        loop {
            self.blank()?;
            if self.cursor.eat("/>") {
                break;
            }
            if self.cursor.eat(">") {
                self.children()?;
                break;
            }
            if self.cursor.eat("{") {
                self.hole()?;
            } else if self.cursor.eat("=") {
                self.blank()?;
                match self.cursor.peek() {
                    Some(quote @ ('"' | '\'')) => {
                        self.cursor.bump();
                        let end = self.cursor.rest().find(quote).ok_or(UNBALANCED)?;
                        self.cursor.at += end + 1;
                    }
                    Some('{') => {
                        self.cursor.bump();
                        self.hole()?;
                    }
                    Some('<') => self.element()?,
                    _ => return Err(UNBALANCED),
                }
            } else if self.cursor.peek().is_some_and(starts_word) {
                self.tag_name();
            } else {
                return Err(UNBALANCED);
            }
        }
        let end = self.cursor.at;
        self.push(Kind::Mark(b')'), end);
        self.closed = false;
        self.depth -= 1;
        Ok(())
    }

    fn children(&mut self) -> Result<(), &'static str> {
        loop {
            if self.cursor.eat("</") {
                self.blank()?;
                self.tag_name();
                self.blank()?;
                return if self.cursor.eat(">") { Ok(()) } else { Err(UNBALANCED) };
            }
            match self.cursor.peek().ok_or(UNBALANCED)? {
                '{' => {
                    self.cursor.bump();
                    self.hole()?;
                }
                '<' => self.element()?,
                _ => {
                    self.cursor.bump();
                }
            }
        }
    }
}

struct Source<'a> {
    text: &'a str,
    toks: Vec<Tok>,
    mate: Vec<usize>,
    out: Vec<Declaration>,
    depth: usize,
}

impl<'a> Source<'a> {
    fn new(text: &'a str, toks: Vec<Tok>) -> Result<Source<'a>, &'static str> {
        let mate = mates(&toks)?;
        Ok(Source { text, toks, mate, out: Vec::new(), depth: 0 })
    }

    fn kind(&self, i: usize) -> Option<Kind> {
        self.toks.get(i).map(|t| t.kind)
    }

    fn word(&self, i: usize) -> Option<&'a str> {
        let tok = self.toks.get(i).filter(|t| t.kind == Kind::Word)?;
        Some(&self.text[tok.start..tok.end])
    }

    fn is(&self, i: usize, mark: u8) -> bool {
        self.kind(i) == Some(Kind::Mark(mark))
    }

    fn opens(&self, i: usize) -> bool {
        matches!(self.kind(i), Some(Kind::Mark(b'(' | b'[' | b'{')))
    }

    fn closes(&self, i: usize) -> bool {
        matches!(self.kind(i), Some(Kind::Mark(b')' | b']' | b'}')))
    }

    fn past(&self, i: usize) -> usize {
        if self.opens(i) {
            self.mate[i] + 1
        } else {
            i + 1
        }
    }

    fn broke(&self, i: usize) -> bool {
        self.toks.get(i).is_some_and(|t| t.broke)
    }

    fn declare(&mut self, scope: &[String], name: &[&str], sort: Sort, first: usize, last: usize, separator: &str) {
        let parts: Vec<String> = scope.iter().cloned().chain(name.iter().map(|n| n.to_string())).collect();
        let (Some(first), Some(last)) = (self.toks.get(first), self.toks.get(last)) else { return };
        let span = first.start..last.end.max(first.start);
        let simple = name.last().copied().unwrap_or("");
        let from = self.toks.partition_point(|t| t.start < span.start);
        let own = self.toks[from..]
            .iter()
            .take_while(|t| t.end <= span.end)
            .filter(|t| t.kind == Kind::Word && &self.text[t.start..t.end] == simple)
            .map(|t| t.start..t.end)
            .collect();
        self.out.push(Declaration { full: parts.join(separator), name: SymbolName(parts), sort, span, own, sure: true });
    }

    fn generics(&self, i: usize) -> usize {
        let mut angles = 0usize;
        let mut j = i;
        while j < self.toks.len() {
            if self.is(j, b'<') {
                angles += 1;
            } else if self.is(j, b'>') {
                angles = angles.saturating_sub(1);
                if angles == 0 {
                    return j + 1;
                }
            } else if self.opens(j) {
                j = self.mate[j];
            } else if self.closes(j) || self.is(j, b';') {
                return i + 1;
            }
            j += 1;
        }
        i + 1
    }

    fn inline_generics(&self, i: usize) -> Option<usize> {
        if i == 0 || !self.is(i, b'<') || self.kind(i - 1) != Some(Kind::Word) || self.toks[i - 1].end != self.toks[i].start {
            return None;
        }
        let mut angles = 0usize;
        for j in i..self.toks.len() {
            if j > i && self.broke(j) {
                return None;
            }
            match self.toks[j].kind {
                Kind::Mark(b'<') => angles += 1,
                Kind::Mark(b'>') => {
                    angles -= 1;
                    if angles == 0 {
                        return Some(j + 1);
                    }
                }
                Kind::Word | Kind::Mark(b',' | b'.' | b'[' | b']' | b'|') => {}
                _ => return None,
            }
        }
        None
    }

    fn ends_line(&self, i: usize) -> bool {
        if i == 0 || !self.broke(i) {
            return false;
        }
        let before = match self.toks[i - 1].kind {
            Kind::Word | Kind::Literal | Kind::Mark(b')' | b']' | b'}') => true,
            Kind::Mark(b'>') => true,
            Kind::Mark(_) | Kind::Arrow => false,
        };
        let after = match self.toks[i].kind {
            Kind::Word => !matches!(self.word(i), Some("instanceof" | "in" | "of" | "as" | "satisfies" | "extends" | "is")),
            Kind::Mark(b'@') => true,
            _ => false,
        };
        before && after
    }

    fn expression_end(&self, from: usize, to: usize) -> usize {
        let mut i = from;
        while i < to {
            if self.closes(i) || self.is(i, b';') || self.is(i, b',') || (i > from && self.ends_line(i)) {
                break;
            }
            i = self.inline_generics(i).unwrap_or_else(|| self.past(i));
        }
        i.min(to)
    }

    fn body_after(&self, from: usize, to: usize) -> Result<usize, usize> {
        let mut j = from;
        if self.is(j, b'{') {
            return Ok(j);
        }
        if !self.is(j, b':') {
            return Err(from);
        }
        let mut angles = 0usize;
        j += 1;
        while j < to {
            if self.is(j, b'<') {
                angles += 1;
            } else if self.is(j, b'>') {
                angles = angles.saturating_sub(1);
            } else if self.is(j, b'{') {
                let before = j - 1;
                let opening = matches!(self.kind(before), Some(Kind::Arrow | Kind::Mark(b':' | b'|' | b'&' | b'?' | b'<' | b',')))
                    || matches!(self.word(before), Some("extends" | "is" | "keyof" | "typeof" | "asserts" | "new" | "readonly" | "infer" | "unique"));
                if angles == 0 && !opening {
                    return Ok(j);
                }
                j = self.mate[j];
            } else if self.closes(j) || (angles == 0 && (self.is(j, b';') || self.ends_line(j))) {
                return Err(j);
            } else if self.opens(j) {
                j = self.mate[j];
            }
            j += 1;
        }
        Err(j.min(to))
    }

    fn head_start(&self, from: usize, at: usize) -> usize {
        let mut s = at;
        while s > from {
            let before = s - 1;
            if matches!(self.word(before), Some("export" | "default" | "declare" | "abstract" | "async" | "public" | "private" | "protected" | "static" | "override" | "readonly" | "get" | "set" | "accessor")) || self.is(before, b'*') {
                s = before;
                continue;
            }
            let mut name = before;
            if self.is(before, b')') {
                name = self.mate[before];
                if name == 0 {
                    break;
                }
                name -= 1;
            }
            while name >= 2 && self.word(name).is_some() && self.is(name - 1, b'.') {
                name -= 2;
            }
            if name > from && self.word(name).is_some() && self.is(name - 1, b'@') {
                s = name - 1;
                continue;
            }
            break;
        }
        s
    }

    fn function_value(&self, i: usize) -> bool {
        let mut j = i;
        if self.word(j) == Some("async") && !matches!(self.kind(j + 1), Some(Kind::Arrow) | None) {
            j += 1;
        }
        if self.word(j) == Some("function") {
            return true;
        }
        if self.is(j, b'<') {
            j = self.generics(j);
        }
        if self.is(j, b'(') {
            let after = self.mate[j] + 1;
            return self.kind(after) == Some(Kind::Arrow) || self.is(after, b':');
        }
        self.word(j).is_some() && self.kind(j + 1) == Some(Kind::Arrow)
    }

    fn value_end(&self, from: usize, to: usize) -> usize {
        let mut i = from;
        while i < to {
            if self.kind(i) == Some(Kind::Arrow) {
                return if self.is(i + 1, b'{') { self.mate[i + 1] + 1 } else { self.expression_end(i + 1, to) };
            }
            if self.word(i) == Some("function") {
                let mut j = i + 1;
                while j < to && !self.is(j, b'(') {
                    j = if self.is(j, b'<') { self.generics(j) } else { j + 1 };
                }
                if j >= to {
                    return to;
                }
                return match self.body_after(self.mate[j] + 1, to) {
                    Ok(body) => self.mate[body] + 1,
                    Err(end) => end,
                };
            }
            if self.closes(i) || self.is(i, b';') {
                return i;
            }
            i = if self.is(i, b'<') { self.generics(i) } else { self.past(i) };
        }
        to
    }

    fn nest(&mut self) -> Result<(), &'static str> {
        self.depth += 1;
        if self.depth > NEST_LIMIT {
            return Err("the file nests too deep");
        }
        Ok(())
    }

    fn block_brace(&self, i: usize) -> bool {
        if i == 0 {
            return true;
        }
        let before = i - 1;
        match self.toks[before].kind {
            Kind::Arrow | Kind::Literal | Kind::Mark(b')' | b']' | b'{' | b'}' | b';' | b'>') => true,
            Kind::Word => !matches!(self.word(before), Some("return" | "default" | "yield" | "throw" | "await")),
            Kind::Mark(b':' | b'?') => {
                let end = self.mate[i];
                let mut j = i + 1;
                while j < end {
                    if self.is(j, b';') {
                        return true;
                    }
                    j = self.past(j);
                }
                matches!(self.word(i + 1), Some("const" | "let" | "var" | "return" | "if" | "for" | "while" | "switch" | "try" | "throw" | "function" | "class" | "break"))
            }
            _ => false,
        }
    }

    fn statements(&mut self, from: usize, to: usize, scope: &[String]) -> Result<(), &'static str> {
        self.nest()?;
        let mut i = from;
        while i < to {
            i = self.statement(from, i, to, scope)?;
        }
        self.depth -= 1;
        Ok(())
    }

    fn statement(&mut self, from: usize, i: usize, to: usize, scope: &[String]) -> Result<usize, &'static str> {
        if self.is(i, b'{') {
            let end = self.mate[i];
            if self.block_brace(i) {
                self.statements(i + 1, end, scope)?;
            } else {
                self.object(i + 1, end, scope)?;
            }
            return Ok(end + 1);
        }
        if self.opens(i) {
            let end = self.mate[i];
            self.statements(i + 1, end, scope)?;
            return Ok(end + 1);
        }
        let Some(word) = self.word(i) else { return Ok(i + 1) };
        if (i > 0 && self.is(i - 1, b'.')) || self.is(i + 1, b':') {
            return Ok(i + 1);
        }
        let start = self.head_start(from, i);
        match word {
            "function" => {
                let mut j = i + 1;
                if self.is(j, b'*') {
                    j += 1;
                }
                let name = self.word(j);
                if name.is_some() {
                    j += 1;
                }
                if self.is(j, b'<') {
                    j = self.generics(j);
                }
                let Some(name) = name.filter(|_| self.is(j, b'(')) else { return Ok(i + 1) };
                let params = self.mate[j];
                self.statements(j + 1, params, scope)?;
                match self.body_after(params + 1, to) {
                    Ok(body) => {
                        let end = self.mate[body];
                        self.declare(scope, &[name], Sort::Function, start, end, ".");
                        self.statements(body + 1, end, &inner(scope, &[name]))?;
                        Ok(end + 1)
                    }
                    Err(stop) => {
                        self.declare(scope, &[name], Sort::Function, start, stop.max(params + 1) - 1, ".");
                        Ok(stop.max(params + 1))
                    }
                }
            }
            "class" => self.class(start, i, to, scope, None),
            "interface" | "enum" => {
                let Some(name) = self.word(i + 1) else { return Ok(i + 1) };
                let mut j = i + 2;
                while j < to && !self.is(j, b'{') {
                    if self.closes(j) || self.is(j, b';') || self.is(j, b'=') {
                        return Ok(i + 1);
                    }
                    j = if self.is(j, b'<') { self.generics(j) } else { self.past(j) };
                }
                if j >= to {
                    return Ok(i + 1);
                }
                let end = self.mate[j];
                self.declare(scope, &[name], Sort::Type, start, end, ".");
                Ok(end + 1)
            }
            "type" => {
                let Some(name) = self.word(i + 1) else { return Ok(i + 1) };
                let mut j = i + 2;
                if self.is(j, b'<') {
                    j = self.generics(j);
                }
                if !self.is(j, b'=') || self.broke(i + 1) {
                    return Ok(i + 1);
                }
                let end = self.expression_end(j + 1, to).max(j + 1);
                self.declare(scope, &[name], Sort::Type, start, end - 1, ".");
                Ok(end)
            }
            "namespace" | "module" => {
                let mut names = Vec::new();
                let mut j = i + 1;
                while let Some(name) = self.word(j) {
                    names.push(name);
                    j += 1;
                    if !self.is(j, b'.') {
                        break;
                    }
                    j += 1;
                }
                if names.is_empty() || !self.is(j, b'{') || self.broke(i + 1) {
                    return Ok(i + 1);
                }
                let end = self.mate[j];
                self.declare(scope, &names, Sort::Module, start, end, ".");
                self.statements(j + 1, end, &inner(scope, &names))?;
                Ok(end + 1)
            }
            "const" | "let" | "var" => self.declarators(start, i + 1, to, scope),
            _ => Ok(i + 1),
        }
    }

    fn declarators(&mut self, start: usize, from: usize, to: usize, scope: &[String]) -> Result<usize, &'static str> {
        let mut i = from;
        let mut head = Some(start);
        loop {
            let Some(name) = self.word(i) else { return Ok(i) };
            if name == "enum" {
                return Ok(i);
            }
            let first = head.take().unwrap_or(i);
            let mut j = i + 1;
            if self.is(j, b'!') {
                j += 1;
            }
            if self.is(j, b':') {
                j += 1;
                while j < to && !(self.is(j, b'=') || self.is(j, b';') || self.is(j, b',') || self.closes(j) || self.ends_line(j)) {
                    j = if self.is(j, b'<') { self.generics(j) } else { self.past(j) };
                }
            }
            if !self.is(j, b'=') {
                if self.is(j, b',') {
                    i = j + 1;
                    continue;
                }
                return Ok(j);
            }
            let value = j + 1;
            let end = if self.function_value(value) {
                let end = self.value_end(value, to).max(value + 1);
                self.declare(scope, &[name], Sort::Function, first, end - 1, ".");
                self.statements(value, end, &inner(scope, &[name]))?;
                end
            } else if self.word(value) == Some("class") {
                self.class(first, value, to, scope, Some(name))?
            } else {
                let end = self.expression_end(value, to);
                if self.is(value, b'{') {
                    self.object(value + 1, self.mate[value], &inner(scope, &[name]))?;
                    let after = self.mate[value] + 1;
                    self.statements(after, end.max(after), scope)?;
                } else {
                    self.statements(value, end, scope)?;
                }
                end
            };
            if !self.is(end, b',') {
                return Ok(end);
            }
            i = end + 1;
        }
    }

    fn class(&mut self, start: usize, keyword: usize, to: usize, scope: &[String], bound: Option<&str>) -> Result<usize, &'static str> {
        let written = self.word(keyword + 1).filter(|w| !matches!(*w, "extends" | "implements"));
        let mut j = keyword + 1 + usize::from(written.is_some());
        while j < to && !self.is(j, b'{') {
            if self.closes(j) || self.is(j, b';') {
                return Ok(keyword + 1);
            }
            j = if self.is(j, b'<') { self.generics(j) } else { self.past(j) };
        }
        if j >= to {
            return Ok(keyword + 1);
        }
        let end = self.mate[j];
        let name = bound.or(written);
        if let Some(name) = name {
            self.declare(scope, &[name], Sort::Type, start, end, ".");
        }
        self.statements(keyword + 1, j, scope)?;
        let scope = name.map_or_else(|| scope.to_vec(), |name| inner(scope, &[name]));
        self.members(j + 1, end, &scope)?;
        Ok(end + 1)
    }

    fn member_name(&self, i: usize) -> Option<&'a str> {
        match self.kind(i)? {
            Kind::Word => self.word(i),
            Kind::Literal => {
                let tok = &self.toks[i];
                let text = &self.text[tok.start..tok.end];
                let bare = text.trim_matches(['\'', '"']);
                (!bare.is_empty() && !bare.chars().any(|c| c.is_whitespace() || matches!(c, '.' | '/' | ':' | '`'))).then_some(bare)
            }
            Kind::Mark(_) | Kind::Arrow => None,
        }
    }

    fn method(&mut self, first: usize, paren: usize, to: usize, scope: &[String], name: Option<&str>) -> Result<usize, &'static str> {
        let params = self.mate[paren];
        self.statements(paren + 1, params, scope)?;
        let own = name.map_or_else(|| scope.to_vec(), |name| inner(scope, &[name]));
        let (last, next) = match self.body_after(params + 1, to) {
            Ok(body) => {
                let end = self.mate[body];
                self.statements(body + 1, end, &own)?;
                (end, end + 1)
            }
            Err(stop) => {
                let stop = stop.max(params + 1);
                (stop - 1, stop)
            }
        };
        if let Some(name) = name {
            self.declare(scope, &[name], Sort::Function, first, last, ".");
        }
        Ok(next)
    }

    fn property(&mut self, first: usize, value: usize, to: usize, scope: &[String], name: Option<&str>) -> Result<usize, &'static str> {
        let own = name.map_or_else(|| scope.to_vec(), |name| inner(scope, &[name]));
        if self.function_value(value) {
            let end = self.value_end(value, to).max(value + 1);
            if let Some(name) = name {
                self.declare(scope, &[name], Sort::Function, first, end - 1, ".");
            }
            self.statements(value, end, &own)?;
            return Ok(end);
        }
        if self.word(value) == Some("class") {
            return self.class(first, value, to, scope, name);
        }
        let end = self.expression_end(value, to);
        if self.is(value, b'{') {
            self.object(value + 1, self.mate[value], &own)?;
            let after = self.mate[value] + 1;
            self.statements(after, end.max(after), scope)?;
        } else {
            self.statements(value, end, scope)?;
        }
        Ok(end)
    }

    fn members(&mut self, from: usize, to: usize, scope: &[String]) -> Result<(), &'static str> {
        self.nest()?;
        let mut i = from;
        while i < to {
            if self.is(i, b'@') {
                i += 2;
                while self.is(i, b'.') {
                    i += 2;
                }
                if self.is(i, b'(') {
                    self.statements(i + 1, self.mate[i], scope)?;
                    i = self.mate[i] + 1;
                }
                continue;
            }
            if self.word(i) == Some("static") && self.is(i + 1, b'{') {
                self.statements(i + 2, self.mate[i + 1], scope)?;
                i = self.mate[i + 1] + 1;
                continue;
            }
            let modifier = matches!(self.word(i), Some("public" | "private" | "protected" | "static" | "readonly" | "abstract" | "override" | "declare" | "async" | "get" | "set" | "accessor"))
                && (self.word(i + 1).is_some() || self.is(i + 1, b'[') || self.is(i + 1, b'*') || self.kind(i + 1) == Some(Kind::Literal));
            if modifier || self.is(i, b'*') || self.is(i, b';') {
                i += 1;
                continue;
            }
            let first = self.head_start(from, i);
            let (name, mut j) = if self.is(i, b'[') { (None, self.mate[i] + 1) } else { (self.member_name(i), i + 1) };
            if self.is(j, b'?') || self.is(j, b'!') {
                j += 1;
            }
            if self.is(j, b'<') {
                j = self.generics(j);
            }
            if self.is(j, b'(') {
                i = self.method(first, j, to, scope, name)?;
                continue;
            }
            if self.is(j, b':') {
                j += 1;
                while j < to && !(self.is(j, b'=') || self.is(j, b';') || self.ends_line(j)) {
                    j = if self.is(j, b'<') { self.generics(j) } else { self.past(j) };
                }
            }
            if self.is(j, b'=') {
                i = self.property(first, j + 1, to, scope, name)?.max(j + 1);
                continue;
            }
            i = j.max(i + 1);
        }
        self.depth -= 1;
        Ok(())
    }

    fn object(&mut self, from: usize, to: usize, scope: &[String]) -> Result<(), &'static str> {
        self.nest()?;
        let mut i = from;
        while i < to {
            let first = i;
            while (matches!(self.word(i), Some("async" | "get" | "set")) && (self.word(i + 1).is_some() || self.is(i + 1, b'[') || self.is(i + 1, b'*'))) || self.is(i, b'*') {
                i += 1;
            }
            let (name, mut j) = if self.is(i, b'[') { (None, self.mate[i] + 1) } else { (self.member_name(i), i + 1) };
            if name.is_some() && self.is(j, b'<') {
                j = self.generics(j);
            }
            let next = if (name.is_some() || self.is(i, b'[')) && self.is(j, b'(') && j < to {
                self.method(first, j, to, scope, name)?
            } else if (name.is_some() || self.is(i, b'[')) && self.is(j, b':') && j < to {
                self.property(first, j + 1, to, scope, name)?
            } else {
                let end = self.expression_end(i, to);
                self.statements(i, end, scope)?;
                end
            };
            i = next.max(first + 1);
            while i < to && !self.is(i, b',') {
                i = self.statement(from, i, to, scope)?;
            }
            i += 1;
        }
        self.depth -= 1;
        Ok(())
    }
}

fn inner(scope: &[String], names: &[&str]) -> Vec<String> {
    scope.iter().cloned().chain(names.iter().map(|n| n.to_string())).collect()
}

fn script(text: &str, jsx: bool) -> Result<Vec<Declaration>, &'static str> {
    let mut lex = ScriptLex { cursor: Cursor { text, at: 0 }, toks: Vec::new(), broke: false, jsx, closed: false, depth: 0 };
    if lex.cursor.rest().starts_with("#!") {
        lex.cursor.line_rest();
    }
    lex.code(false)?;
    let mut source = Source::new(text, lex.toks)?;
    let count = source.toks.len();
    source.statements(0, count, &[])?;
    Ok(source.out)
}

struct PythonLine<'a> {
    indent: &'a str,
    start: usize,
    end: usize,
    words: Vec<Tok>,
}

fn python_prefix(word: &str) -> bool {
    word.len() <= 2 && !word.is_empty() && word.chars().all(|c| "rRbBuUfFtT".contains(c))
}

fn python_string(cursor: &mut Cursor, prefix: &str, depth: usize) -> Result<(), &'static str> {
    if depth > NEST_LIMIT {
        return Err("the file nests too deep");
    }
    let Some(quote) = cursor.bump() else { return Err(UNBALANCED) };
    let double = String::from_iter([quote, quote]);
    let triple = cursor.eat(&double);
    let close = if triple { String::from_iter([quote, quote, quote]) } else { quote.to_string() };
    let fields = prefix.contains(['f', 'F', 't', 'T']);
    loop {
        if cursor.eat(&close) {
            return Ok(());
        }
        if fields && (cursor.eat("{{") || cursor.eat("}}")) {
            continue;
        }
        match cursor.bump().ok_or(UNBALANCED)? {
            '\\' => {
                if fields && matches!(cursor.peek(), Some('{' | '}')) {
                    continue;
                }
                if cursor.bump() == Some('\r') {
                    cursor.eat("\n");
                }
            }
            '\n' | '\r' if !triple => return Err(UNBALANCED),
            '{' if fields => python_field(cursor, quote, depth + 1)?,
            _ => {}
        }
    }
}

fn python_field(cursor: &mut Cursor, quote: char, depth: usize) -> Result<(), &'static str> {
    if depth > NEST_LIMIT {
        return Err("the file nests too deep");
    }
    let mut open = 0usize;
    let mut spec = false;
    loop {
        let c = cursor.peek().ok_or(UNBALANCED)?;
        if spec && c == quote {
            return Err(UNBALANCED);
        }
        if !spec && (c == '"' || c == '\'') {
            python_string(cursor, "", depth + 1)?;
            continue;
        }
        cursor.bump();
        if spec {
            match c {
                '{' => python_field(cursor, quote, depth + 1)?,
                '}' => return Ok(()),
                _ => {}
            }
            continue;
        }
        if starts_word(c) {
            let from = cursor.at - c.len_utf8();
            cursor.while_is(in_word);
            let word = &cursor.text[from..cursor.at];
            if python_prefix(word) && matches!(cursor.peek(), Some('"' | '\'')) {
                python_string(cursor, word, depth + 1)?;
            }
            continue;
        }
        match c {
            '(' | '[' | '{' => open += 1,
            ')' | ']' => open = open.checked_sub(1).ok_or(UNBALANCED)?,
            '}' if open == 0 => return Ok(()),
            '}' => open -= 1,
            ':' if open == 0 => spec = true,
            '#' => cursor.line_rest(),
            _ => {}
        }
    }
}

fn python_lines(text: &str) -> Result<Vec<PythonLine<'_>>, &'static str> {
    let mut cursor = Cursor { text, at: 0 };
    cursor.eat("\u{feff}");
    let mut lines: Vec<PythonLine> = Vec::new();
    let mut open: Vec<char> = Vec::new();
    let mut fresh = true;
    let mut from = cursor.at;
    while let Some(c) = cursor.peek() {
        let start = cursor.at;
        if c == '\n' || c == '\r' {
            cursor.bump();
            if open.is_empty() {
                fresh = true;
                from = cursor.at;
            }
            continue;
        }
        if c.is_whitespace() {
            cursor.bump();
            continue;
        }
        if c == '#' {
            cursor.line_rest();
            continue;
        }
        if c == '\\' {
            cursor.bump();
            if cursor.eat("\r\n") || cursor.eat("\n") || cursor.eat("\r") {
                continue;
            }
            return Err(UNBALANCED);
        }
        if fresh {
            fresh = false;
            lines.push(PythonLine { indent: text[from..start].trim_start_matches('\u{c}'), start, end: start, words: Vec::new() });
        }
        let mut kind = Kind::Literal;
        if starts_word(c) {
            cursor.bump();
            cursor.while_is(in_word);
            let word = &text[start..cursor.at];
            if python_prefix(word) && matches!(cursor.peek(), Some('"' | '\'')) {
                python_string(&mut cursor, word, 0)?;
            } else {
                kind = Kind::Word;
            }
        } else if c == '"' || c == '\'' {
            python_string(&mut cursor, "", 0)?;
        } else {
            cursor.bump();
            match c {
                '(' | '[' | '{' => open.push(c),
                ')' | ']' | '}' => {
                    let wanted = match c {
                        ')' => '(',
                        ']' => '[',
                        _ => '{',
                    };
                    if open.pop() != Some(wanted) {
                        return Err(UNBALANCED);
                    }
                }
                _ => {}
            }
            kind = Kind::Mark(if c.is_ascii() { c as u8 } else { 0 });
        }
        if let Some(line) = lines.last_mut() {
            line.end = cursor.at;
            line.words.push(Tok { kind, start, end: cursor.at, broke: false });
        }
    }
    if open.is_empty() {
        Ok(lines)
    } else {
        Err(UNBALANCED)
    }
}

fn python(text: &str) -> Result<Vec<Declaration>, &'static str> {
    struct Open {
        indent: usize,
        name: String,
        at: Option<usize>,
    }
    let lines = python_lines(text)?;
    let mut out: Vec<Declaration> = Vec::new();
    let mut open: Vec<Open> = Vec::new();
    let mut levels: Vec<&str> = vec![""];
    let mut decorated: Option<(usize, &str)> = None;
    let mut last_end = 0;
    for line in &lines {
        let top = levels.last().copied().unwrap_or("");
        if line.indent.len() > top.len() && line.indent.starts_with(top) {
            levels.push(line.indent);
        } else {
            while levels.last().is_some_and(|level| *level != line.indent) {
                levels.pop();
            }
            if levels.is_empty() {
                return Err("the indentation of the file is not read");
            }
        }
        while let Some(done) = open.pop_if(|o| o.indent >= line.indent.len()) {
            if let Some(at) = done.at {
                out[at].span.end = last_end;
            }
        }
        last_end = line.end;
        let word = |n: usize| line.words.get(n).filter(|t| t.kind == Kind::Word).map(|t| &text[t.start..t.end]);
        if line.words.first().is_some_and(|t| t.kind == Kind::Mark(b'@')) {
            decorated = decorated.filter(|(_, indent)| *indent == line.indent).or(Some((line.start, line.indent)));
            continue;
        }
        let at = usize::from(word(0) == Some("async"));
        let sort = match word(at) {
            Some("def") => Some(Sort::Function),
            Some("class") if at == 0 => Some(Sort::Type),
            _ => None,
        };
        let start = decorated.take().map_or(line.start, |(start, _)| start);
        let (Some(sort), Some(name)) = (sort, word(at + 1)) else { continue };
        let parts: Vec<String> = open.iter().map(|o| o.name.clone()).chain(std::iter::once(name.to_string())).collect();
        out.push(Declaration { full: parts.join("."), name: SymbolName(parts), sort, span: start..line.end, own: Vec::new(), sure: true });
        open.push(Open { indent: line.indent.len(), name: name.to_string(), at: Some(out.len() - 1) });
    }
    for done in open {
        if let Some(at) = done.at {
            out[at].span.end = last_end;
        }
    }
    for declaration in &mut out {
        let simple = declaration.name.last().to_string();
        declaration.own = lines
            .iter()
            .flat_map(|line| &line.words)
            .filter(|t| t.kind == Kind::Word && t.start >= declaration.span.start && t.end <= declaration.span.end && text[t.start..t.end] == simple)
            .map(|t| t.start..t.end)
            .collect();
    }
    Ok(out)
}

fn rust_tokens(text: &str) -> Result<Vec<Tok>, &'static str> {
    let mut cursor = Cursor { text, at: 0 };
    cursor.eat("\u{feff}");
    if cursor.rest().starts_with("#!") && !cursor.rest()[2..].trim_start().starts_with('[') {
        cursor.line_rest();
    }
    let mut toks = Vec::new();
    while let Some(c) = cursor.peek() {
        let start = cursor.at;
        let kind = if c.is_whitespace() {
            cursor.bump();
            continue;
        } else if cursor.eat("//") {
            cursor.line_rest();
            continue;
        } else if cursor.eat("/*") {
            let mut depth = 1usize;
            while depth > 0 {
                if cursor.eat("*/") {
                    depth -= 1;
                } else if cursor.eat("/*") {
                    depth += 1;
                } else {
                    cursor.bump().ok_or(UNBALANCED)?;
                }
            }
            continue;
        } else if c == '"' {
            cursor.bump();
            cursor.quoted('"', true)?;
            Kind::Literal
        } else if c == '\'' {
            cursor.bump();
            if cursor.peek() == Some('\\') {
                cursor.quoted('\'', false)?;
                Kind::Literal
            } else if cursor.second() == Some('\'') {
                cursor.bump();
                cursor.bump();
                Kind::Literal
            } else {
                cursor.while_is(in_word);
                Kind::Literal
            }
        } else if c.is_ascii_digit() {
            cursor.while_is(|c| c.is_ascii_alphanumeric() || c == '_');
            Kind::Literal
        } else if starts_word(c) {
            cursor.bump();
            cursor.while_is(in_word);
            let word = &text[start..cursor.at];
            let hashes = cursor.rest().len() - cursor.rest().trim_start_matches('#').len();
            if matches!(word, "r" | "br" | "cr") && cursor.rest()[hashes..].starts_with('"') {
                cursor.at += hashes + 1;
                let close = format!("\"{}", "#".repeat(hashes));
                let end = cursor.rest().find(&close).ok_or(UNBALANCED)?;
                cursor.at += end + close.len();
                Kind::Literal
            } else if matches!(word, "b" | "c") && cursor.peek() == Some('"') {
                cursor.bump();
                cursor.quoted('"', true)?;
                Kind::Literal
            } else if word == "b" && cursor.peek() == Some('\'') {
                cursor.bump();
                cursor.quoted('\'', false)?;
                Kind::Literal
            } else {
                if word == "r" && hashes == 1 && cursor.second().is_some_and(starts_word) {
                    cursor.bump();
                    cursor.while_is(in_word);
                }
                Kind::Word
            }
        } else if cursor.eat("->") || cursor.eat("=>") {
            Kind::Arrow
        } else {
            cursor.bump();
            Kind::Mark(if c.is_ascii() { c as u8 } else { 0 })
        };
        toks.push(Tok { kind, start, end: cursor.at, broke: false });
    }
    Ok(toks)
}

impl Source<'_> {
    fn rust_stop(&self, from: usize, to: usize) -> usize {
        let mut angles = 0usize;
        let mut j = from;
        while j < to {
            if self.is(j, b'<') {
                angles += 1;
            } else if self.is(j, b'>') {
                angles = angles.saturating_sub(1);
            } else if (self.is(j, b'{') || self.is(j, b';')) && angles == 0 {
                return j;
            } else if self.opens(j) {
                j = self.mate[j];
            }
            j += 1;
        }
        to
    }

    fn rust_start(&self, from: usize, at: usize) -> usize {
        let mut s = at;
        while s > from {
            let before = s - 1;
            if matches!(self.word(before), Some("pub" | "async" | "unsafe" | "const" | "extern" | "default" | "safe")) || (self.kind(before) == Some(Kind::Literal) && before > from && self.word(before - 1) == Some("extern")) {
                s = before;
            } else if self.closes(before) && self.mate[before] > from && ((self.is(before, b')') && self.word(self.mate[before] - 1) == Some("pub")) || (self.is(before, b']') && self.is(self.mate[before] - 1, b'#'))) {
                s = self.mate[before] - 1;
            } else {
                break;
            }
        }
        s
    }

    fn rust_implemented(&self, from: usize, to: usize) -> Option<String> {
        let mut j = from;
        if self.is(j, b'<') {
            j = self.generics(j);
        }
        let mut head = j;
        let mut angles = 0usize;
        let mut end = j;
        while end < to && !(angles == 0 && self.word(end) == Some("where")) {
            if self.is(end, b'<') {
                angles += 1;
            } else if self.is(end, b'>') {
                angles = angles.saturating_sub(1);
            } else if angles == 0 && self.word(end) == Some("for") && !self.is(end + 1, b'<') {
                head = end + 1;
            }
            end = self.past(end);
        }
        let mut name = None;
        let mut k = head;
        if matches!(self.word(k), Some("dyn")) || !(self.word(k).is_some() || self.is(k, b':')) {
            return None;
        }
        while k < end {
            if self.is(k, b'<') {
                k = self.generics(k);
                continue;
            }
            match self.word(k) {
                Some(word) => name = Some(word),
                None if self.is(k, b':') => {}
                None => return None,
            }
            k += 1;
        }
        name.map(str::to_string)
    }

    fn rust_items(&mut self, from: usize, to: usize, scope: &[String], sure: bool) -> Result<(), &'static str> {
        self.nest()?;
        let mut i = from;
        while i < to {
            i = self.rust_item(from, i, to, scope, sure)?;
        }
        self.depth -= 1;
        Ok(())
    }

    fn rust_declare(&mut self, scope: &[String], name: &str, sort: Sort, first: usize, last: usize, sure: bool) {
        let count = self.out.len();
        self.declare(scope, &[name], sort, first, last, "::");
        if let Some(added) = self.out.get_mut(count) {
            added.sure = sure;
        }
    }

    fn rust_item(&mut self, from: usize, i: usize, to: usize, scope: &[String], sure: bool) -> Result<usize, &'static str> {
        if self.opens(i) {
            self.rust_items(i + 1, self.mate[i], scope, sure)?;
            return Ok(self.mate[i] + 1);
        }
        let Some(word) = self.word(i) else { return Ok(i + 1) };
        if self.is(i + 1, b'!') {
            if word == "macro_rules" {
                let group = i + 2 + usize::from(self.word(i + 2).is_some());
                return Ok(if self.opens(group) { self.mate[group] + 1 } else { i + 1 });
            }
            if self.opens(i + 2) {
                self.rust_items(i + 3, self.mate[i + 2], scope, false)?;
                return Ok(self.mate[i + 2] + 1);
            }
        }
        let start = self.rust_start(from, i);
        let Some(name) = self.word(i + 1) else {
            if word != "impl" {
                return Ok(i + 1);
            }
            return self.rust_impl(start, i, to, scope, sure);
        };
        match word {
            "impl" => self.rust_impl(start, i, to, scope, sure),
            "fn" | "struct" | "enum" | "union" | "trait" | "type" | "mod" => {
                let mut stop = self.rust_stop(i + 2, to);
                if word == "type" {
                    while stop < to && self.is(stop, b'{') {
                        stop = self.rust_stop(self.mate[stop] + 1, to);
                    }
                }
                let body = (stop < to && self.is(stop, b'{')).then_some(stop);
                let last = body.map_or_else(|| stop.min(to.saturating_sub(1)), |body| self.mate[body]);
                let sort = match word {
                    "fn" => Sort::Function,
                    "mod" => Sort::Module,
                    _ => Sort::Type,
                };
                self.rust_declare(scope, name, sort, start, last, sure);
                if let Some(body) = body
                    && matches!(word, "fn" | "trait" | "mod")
                {
                    self.rust_items(body + 1, self.mate[body], &inner(scope, &[name]), sure)?;
                }
                Ok(last + 1)
            }
            _ => Ok(i + 1),
        }
    }

    fn rust_impl(&mut self, start: usize, i: usize, to: usize, scope: &[String], sure: bool) -> Result<usize, &'static str> {
        let item = start == 0 || matches!(self.kind(start - 1), Some(Kind::Mark(b'{' | b'}' | b';' | b']' | b'(' | b')'))) || self.word(i.saturating_sub(1)) == Some("unsafe");
        if !item {
            return Ok(i + 1);
        }
        let body = self.rust_stop(i + 1, to);
        if body >= to || !self.is(body, b'{') {
            return Ok(i + 1);
        }
        let end = self.mate[body];
        if let Some(name) = self.rust_implemented(i + 1, body) {
            self.rust_declare(scope, &name, Sort::Impl, start, end, sure);
            self.rust_items(body + 1, end, &inner(scope, &[&name]), sure)?;
        }
        Ok(end + 1)
    }
}

fn rust(text: &str) -> Result<Vec<Declaration>, &'static str> {
    let mut source = Source::new(text, rust_tokens(text)?)?;
    let count = source.toks.len();
    source.rust_items(0, count, &[], true)?;
    Ok(source.out)
}

fn inside(file: &str) -> bool {
    !file.is_empty() && !file.contains('\0') && Path::new(file).components().all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
}

pub(crate) fn within(root: &Path, file: &str) -> bool {
    if !inside(file) {
        return false;
    }
    let Ok(home) = root.canonicalize() else { return false };
    let mut at = home.clone();
    for part in Path::new(file).components() {
        at.push(part);
        match std::fs::symlink_metadata(&at) {
            Ok(meta) if meta.is_symlink() => match at.canonicalize() {
                Ok(target) if target.starts_with(&home) => at = target,
                _ => return false,
            },
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return true,
            Err(_) => return false,
        }
    }
    true
}

#[derive(Debug, Clone)]
pub(crate) enum Text {
    Gone,
    Outside,
    Unread(&'static str),
    Read(String),
}

pub(crate) fn read_within(root: &Path, file: &str) -> Text {
    if !within(root, file) {
        return Text::Outside;
    }
    let full = root.join(file);
    match std::fs::metadata(&full) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Text::Gone,
        Err(_) => Text::Unread("the file cannot be read"),
        Ok(meta) if !meta.is_file() => Text::Unread("it is not a regular file"),
        Ok(meta) if meta.len() > SOURCE_LIMIT => Text::Unread("the file is above 1 MiB"),
        Ok(_) => std::fs::read_to_string(full).map_or(Text::Unread("the file cannot be read as text"), Text::Read),
    }
}

fn scanned(file: &str, text: &Text) -> Scan {
    match text {
        Text::Gone => Scan::Unknown("the file is not there"),
        Text::Outside => Scan::Unknown("the path leads outside the project"),
        Text::Unread(why) => Scan::Unknown(why),
        Text::Read(text) => declarations(file, text),
    }
}

fn named<'d>(found: &'d [Declaration], wanted: &SymbolName) -> Vec<&'d Declaration> {
    found.iter().filter(|d| d.name == *wanted).collect()
}

fn listed<'d>(found: impl Iterator<Item = &'d Declaration>, text: &str) -> Vec<String> {
    found.take(CANDIDATE_LIMIT).map(|d| format!("{} (line {})", d.full, d.lines(text).0)).collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Unclear {
    pub(crate) why: String,
    pub(crate) candidates: Vec<String>,
}

impl Unclear {
    pub(crate) fn detail(&self) -> String {
        if self.candidates.is_empty() {
            self.why.clone()
        } else {
            format!("{}; candidates: {}", self.why, self.candidates.join(", "))
        }
    }
}

pub(crate) fn one(file: &str, text: &Text, wanted: &str) -> Result<String, Unclear> {
    let none = |why: String| Unclear { why, candidates: Vec::new() };
    let Some(wanted) = SymbolName::parse(wanted) else { return Err(none("it is no symbol name".to_string())) };
    let found = match scanned(file, text) {
        Scan::Read(found) => found,
        Scan::Unknown(why) => return Err(none(format!("unknown: {why}"))),
    };
    let source = match text {
        Text::Read(source) => source.as_str(),
        Text::Gone | Text::Outside | Text::Unread(_) => "",
    };
    let same = named(&found, &wanted);
    match same.as_slice() {
        [only] if only.sure => Ok(only.full.clone()),
        [only] => Err(Unclear { why: "unknown: the declaration stands inside a macro".to_string(), candidates: listed(std::iter::once(*only), source) }),
        [] => Err(Unclear { why: "no declaration has this full name".to_string(), candidates: listed(found.iter().filter(|d| d.name.last() == wanted.last()), source) }),
        many => Err(Unclear { why: format!("{} declarations have this full name", many.len()), candidates: listed(many.iter().copied(), source) }),
    }
}

pub(crate) fn holder(file: &str, text: &Text, lines: &[(usize, usize)]) -> Option<String> {
    let Text::Read(source) = text else { return None };
    let Scan::Read(found) = scanned(file, text) else { return None };
    if lines.is_empty() {
        return None;
    }
    let inner = found
        .iter()
        .filter(|d| {
            let (first, last) = d.lines(source);
            lines.iter().all(|(from, to)| *from >= first && *to <= last)
        })
        .min_by_key(|d| d.span.len())?;
    one(file, text, &inner.full).ok()
}

pub(crate) struct Sides<'a> {
    pub(crate) before: &'a dyn Fn(&str) -> Text,
    pub(crate) now: &'a dyn Fn(&str) -> Text,
    pub(crate) renames: &'a BTreeMap<String, String>,
    pub(crate) changed: &'a BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Follow {
    Holds,
    Moved { file: String, symbol: Option<String> },
    Lost(Unclear),
}

fn lost(why: impl Into<String>, candidates: Vec<String>) -> Follow {
    Follow::Lost(Unclear { why: why.into(), candidates })
}

pub(crate) fn follow(file: &str, symbol: Option<&str>, sides: &Sides) -> Follow {
    let now = (sides.now)(file);
    if matches!(now, Text::Outside) {
        return lost("the path leads outside the project", Vec::new());
    }
    let renamed = sides.renames.get(file);
    let Some(wanted) = symbol.and_then(SymbolName::parse) else {
        return match (now, renamed) {
            (Text::Gone, Some(new)) if !matches!((sides.now)(new), Text::Gone | Text::Outside) => Follow::Moved { file: new.clone(), symbol: None },
            (Text::Gone, _) if !matches!((sides.before)(file), Text::Gone) => lost("the file is gone and git shows no new name", Vec::new()),
            _ => Follow::Holds,
        };
    };
    let before = (sides.before)(file);
    let Text::Read(before_text) = &before else { return Follow::Holds };
    let Scan::Read(before_found) = scanned(file, &before) else { return Follow::Holds };
    let had = named(&before_found, &wanted);
    if had.is_empty() {
        return Follow::Holds;
    }
    let here = match &now {
        Text::Gone => Vec::new(),
        _ => match scanned(file, &now) {
            Scan::Read(found) => found,
            Scan::Unknown(why) => return lost(format!("unknown: {why}"), Vec::new()),
        },
    };
    let stays = named(&here, &wanted);
    if !stays.is_empty() {
        return if stays.len() == had.len() { Follow::Holds } else { lost(format!("{} declarations have this name now, before there were {}", stays.len(), had.len()), stays.iter().map(|d| format!("{file}#{}", d.full)).collect()) };
    }
    let [was] = had.as_slice() else { return lost("more than one declaration had this name", Vec::new()) };
    if let Some(new) = renamed {
        let text = (sides.now)(new);
        if let Scan::Read(found) = scanned(new, &text) {
            match named(&found, &wanted).as_slice() {
                [only] if only.sure => return Follow::Moved { file: new.clone(), symbol: Some(only.full.clone()) },
                [] => {}
                many => return lost("the renamed file does not hold the name exactly once", many.iter().map(|d| format!("{new}#{}", d.full)).collect()),
            }
        }
    }
    let shape = was.shape(before_text);
    let mut targets: Vec<(String, String)> = Vec::new();
    let mut rivals = 0usize;
    let mut look: BTreeSet<&String> = sides.changed.iter().filter(|f| language(f).is_some()).collect();
    look.extend(renamed);
    let old_of: BTreeMap<&String, &String> = sides.renames.iter().map(|(old, new)| (new, old)).collect();
    for path in look {
        let text = (sides.now)(path);
        let old = old_of.get(path).map_or(path.as_str(), |old| old.as_str());
        let old_text = (sides.before)(old);
        let old_found = match scanned(old, &old_text) {
            Scan::Read(found) => found,
            Scan::Unknown(_) => Vec::new(),
        };
        let found = match scanned(path, &text) {
            Scan::Read(found) => found,
            Scan::Unknown(_) if matches!(text, Text::Gone) => Vec::new(),
            Scan::Unknown(why) => return lost(format!("unknown: {path}: {why}"), Vec::new()),
        };
        if let Text::Read(old_source) = &old_text {
            rivals += old_found
                .iter()
                .filter(|d| !(old == file && d.name == was.name))
                .filter(|d| d.sort == was.sort && d.shape(old_source) == shape && named(&found, &d.name).is_empty())
                .count();
        }
        if let Text::Read(source) = &text {
            targets.extend(found.iter().filter(|d| d.sort == was.sort && d.shape(source) == shape && named(&old_found, &d.name).is_empty()).map(|d| (path.clone(), d.full.clone())));
        }
    }
    let candidates = || targets.iter().take(CANDIDATE_LIMIT).map(|(path, full)| format!("{path}#{full}")).collect::<Vec<_>>();
    match targets.as_slice() {
        [(path, full)] if rivals == 0 => Follow::Moved { file: path.clone(), symbol: Some(full.clone()) },
        [] => lost("the declaration is gone and no new declaration has its body", Vec::new()),
        [_] => lost("another removed declaration has the same body", candidates()),
        _ => lost("more than one new declaration has the same body", candidates()),
    }
}
