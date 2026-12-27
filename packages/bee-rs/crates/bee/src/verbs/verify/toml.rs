use std::collections::{BTreeMap, BTreeSet};

pub(super) type Table = BTreeMap<String, Node>;

const DEPTH: usize = 64;

#[derive(Debug)]
pub(super) enum Node {
    Text(String),
    Flag(bool),
    Scalar,
    List(Vec<Node>),
    Table(Table),
}

struct Reader<'a> {
    rest: &'a str,
}

impl Reader<'_> {
    fn peek(&self) -> Option<char> {
        self.rest.chars().next()
    }

    fn next(&mut self) -> Option<char> {
        let found = self.peek()?;
        self.rest = &self.rest[found.len_utf8()..];
        Some(found)
    }

    fn eat(&mut self, word: &str) -> bool {
        let found = self.rest.strip_prefix(word);
        self.rest = found.unwrap_or(self.rest);
        found.is_some()
    }

    fn blanks(&mut self) {
        self.rest = self.rest.trim_start_matches([' ', '\t']);
    }

    fn newline(&mut self) -> bool {
        self.eat("\n") || self.eat("\r\n")
    }

    fn comment(&mut self) {
        if self.peek() == Some('#') {
            let end = self.rest.find('\n').unwrap_or(self.rest.len());
            self.rest = &self.rest[end..];
        }
    }

    fn space(&mut self) {
        loop {
            self.blanks();
            self.comment();
            if !self.newline() {
                return;
            }
        }
    }

    fn line_end(&mut self) -> Option<()> {
        self.blanks();
        self.comment();
        (self.rest.is_empty() || self.newline()).then_some(())
    }

    fn hex(&mut self, digits: usize) -> Option<char> {
        let hex = self.rest.get(..digits).filter(|hex| hex.bytes().all(|b| b.is_ascii_hexdigit()))?;
        let found = char::from_u32(u32::from_str_radix(hex, 16).ok()?)?;
        self.rest = &self.rest[digits..];
        Some(found)
    }

    fn escape(&mut self) -> Option<char> {
        match self.next()? {
            'b' => Some('\u{8}'),
            't' => Some('\t'),
            'n' => Some('\n'),
            'f' => Some('\u{c}'),
            'r' => Some('\r'),
            'e' => Some('\u{1b}'),
            '"' => Some('"'),
            '\\' => Some('\\'),
            'x' => self.hex(2),
            'u' => self.hex(4),
            'U' => self.hex(8),
            _ => None,
        }
    }

    fn quoted(&mut self, quote: char, long: bool) -> Option<String> {
        let mut out = String::new();
        let fence: String = std::iter::repeat_n(quote, 3).collect();
        if long {
            self.newline();
        }
        loop {
            if long && self.rest.starts_with(&fence) {
                let run = self.rest.chars().take_while(|c| *c == quote).count();
                if run > 5 {
                    return None;
                }
                out.extend(std::iter::repeat_n(quote, run - 3));
                self.rest = &self.rest[run..];
                return Some(out);
            }
            match self.next()? {
                found if found == quote && !long => return Some(out),
                '\\' if quote == '"' => {
                    let after = self.rest.trim_start_matches([' ', '\t']);
                    if long && (after.starts_with('\n') || after.starts_with("\r\n")) {
                        self.rest = after.trim_start_matches([' ', '\t', '\r', '\n']);
                    } else {
                        out.push(self.escape()?);
                    }
                }
                '\n' | '\r' if !long => return None,
                found => out.push(found),
            }
        }
    }

    fn string(&mut self) -> Option<String> {
        for quote in ['"', '\''] {
            let fence: String = std::iter::repeat_n(quote, 3).collect();
            if self.eat(&fence) {
                return self.quoted(quote, true);
            }
            if self.peek() == Some(quote) {
                self.next();
                return self.quoted(quote, false);
            }
        }
        None
    }

    fn word(&mut self, fits: impl Fn(char) -> bool) -> &str {
        let end = self.rest.find(|c| !fits(c)).unwrap_or(self.rest.len());
        let (word, rest) = self.rest.split_at(end);
        self.rest = rest;
        word
    }

    fn part(&mut self) -> Option<String> {
        self.blanks();
        let part = match self.peek()? {
            '"' | '\'' => {
                let quote = self.next()?;
                self.quoted(quote, false)?
            }
            _ => Some(self.word(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')).filter(|word| !word.is_empty())?.to_string(),
        };
        self.blanks();
        Some(part)
    }

    fn key(&mut self) -> Option<Vec<String>> {
        let mut parts = vec![self.part()?];
        while self.eat(".") {
            parts.push(self.part()?);
        }
        (parts.len() <= DEPTH).then_some(parts)
    }

    fn scalar(&mut self) -> Option<Node> {
        let fits = |c: char| c.is_ascii_alphanumeric() || "_+-.:".contains(c);
        let word = self.word(fits).to_string();
        let date = word.len() == 10 && word.bytes().filter(|b| *b == b'-').count() == 2;
        if date && self.rest.strip_prefix(' ').is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit())) {
            self.next();
            self.word(fits);
        }
        match word.as_str() {
            "true" => Some(Node::Flag(true)),
            "false" => Some(Node::Flag(false)),
            "inf" | "nan" => Some(Node::Scalar),
            other => other.starts_with(|c: char| c.is_ascii_digit() || c == '+' || c == '-').then_some(Node::Scalar),
        }
    }

    fn value(&mut self, depth: usize) -> Option<Node> {
        if depth > DEPTH {
            return None;
        }
        self.blanks();
        match self.peek()? {
            '"' | '\'' => self.string().map(Node::Text),
            '[' => {
                self.next();
                let mut found = Vec::new();
                loop {
                    self.space();
                    if self.eat("]") {
                        return Some(Node::List(found));
                    }
                    found.push(self.value(depth + 1)?);
                    self.space();
                    if !self.eat(",") {
                        return self.eat("]").then_some(Node::List(found));
                    }
                }
            }
            '{' => {
                self.next();
                let mut found = Table::new();
                loop {
                    self.space();
                    if self.eat("}") {
                        return Some(Node::Table(found));
                    }
                    self.pair(&mut found, depth + 1)?;
                    self.space();
                    if !self.eat(",") {
                        return self.eat("}").then_some(Node::Table(found));
                    }
                }
            }
            _ => self.scalar(),
        }
    }

    fn pair(&mut self, into: &mut Table, depth: usize) -> Option<()> {
        let mut key = self.key()?;
        if !self.eat("=") {
            return None;
        }
        let value = self.value(depth)?;
        let last = key.pop()?;
        let mut at = into;
        for part in key {
            let Node::Table(next) = at.entry(part).or_insert_with(|| Node::Table(Table::new())) else { return None };
            at = next;
        }
        at.insert(last, value).is_none().then_some(())
    }
}

fn open<'a>(mut at: &'a mut Table, key: &[String], seen: &mut Vec<String>) -> Option<&'a mut Table> {
    for part in key {
        seen.push(part.clone());
        at = match at.entry(part.clone()).or_insert_with(|| Node::Table(Table::new())) {
            Node::Table(next) => next,
            Node::List(all) => {
                seen.push(all.len().to_string());
                match all.last_mut()? {
                    Node::Table(next) => next,
                    _ => return None,
                }
            }
            _ => return None,
        };
    }
    Some(at)
}

pub(super) fn parse(text: &str) -> Option<Table> {
    if text.split('\r').skip(1).any(|after| !after.starts_with('\n')) {
        return None;
    }
    let mut reader = Reader { rest: text.strip_prefix('\u{feff}').unwrap_or(text) };
    let mut root = Table::new();
    let mut headers: BTreeSet<Vec<String>> = BTreeSet::new();
    let mut current: Vec<String> = Vec::new();
    loop {
        reader.space();
        if reader.rest.is_empty() {
            return Some(root);
        }
        if reader.eat("[") {
            let many = reader.eat("[");
            current = reader.key()?;
            if !reader.eat(if many { "]]" } else { "]" }) {
                return None;
            }
            let (last, before) = current.split_last()?;
            let mut seen = Vec::new();
            let parent = open(&mut root, before, &mut seen)?;
            seen.push(last.clone());
            if many {
                let Node::List(all) = parent.entry(last.clone()).or_insert_with(|| Node::List(Vec::new())) else { return None };
                all.push(Node::Table(Table::new()));
            } else {
                let Node::Table(_) = parent.entry(last.clone()).or_insert_with(|| Node::Table(Table::new())) else { return None };
                if !headers.insert(seen) {
                    return None;
                }
            }
        } else {
            let at = open(&mut root, &current, &mut Vec::new())?;
            reader.pair(at, 0)?;
        }
        reader.line_end()?;
    }
}
