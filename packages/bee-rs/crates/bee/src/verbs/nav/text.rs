#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unit {
    Utf8,
    Utf16,
    Utf32,
}

impl Unit {
    pub(crate) fn parse(name: &str) -> Option<Unit> {
        match name {
            "utf-8" => Some(Unit::Utf8),
            "utf-16" => Some(Unit::Utf16),
            "utf-32" => Some(Unit::Utf32),
            _ => None,
        }
    }

    fn width(self, c: char) -> usize {
        match self {
            Unit::Utf8 => c.len_utf8(),
            Unit::Utf16 => c.len_utf16(),
            Unit::Utf32 => 1,
        }
    }
}

fn server_break(c: char, next: Option<char>) -> bool {
    match c {
        '\n' | '\u{2028}' | '\u{2029}' => true,
        '\r' => next != Some('\n'),
        _ => false,
    }
}

pub(crate) struct Source<'a> {
    text: &'a str,
    server_lines: Vec<usize>,
    public_lines: Vec<usize>,
}

impl<'a> Source<'a> {
    pub(crate) fn new(text: &'a str) -> Source<'a> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let mut server_lines = vec![0];
        let mut public_lines = vec![0];
        let mut chars = text.char_indices().peekable();
        while let Some((at, c)) = chars.next() {
            let after = at + c.len_utf8();
            if server_break(c, chars.peek().map(|(_, n)| *n)) {
                server_lines.push(after);
            }
            if c == '\n' {
                public_lines.push(after);
            }
        }
        Source { text, server_lines, public_lines }
    }

    pub(crate) fn offset(&self, unit: Unit, line: usize, character: usize) -> Option<usize> {
        let start = *self.server_lines.get(line)?;
        let mut units = 0;
        for (at, c) in self.text[start..].char_indices() {
            if units >= character || matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}') {
                return Some(start + at);
            }
            units += unit.width(c);
        }
        Some(self.text.len())
    }

    pub(crate) fn line(&self, offset: usize) -> usize {
        self.public_lines.partition_point(|start| *start <= offset)
    }

    pub(crate) fn last_line(&self, start: usize, end: usize) -> usize {
        self.line(if end > start { end - 1 } else { start })
    }

    pub(crate) fn slice(&self, start: usize, end: usize) -> Option<&'a str> {
        self.text.get(start..end)
    }

    pub(crate) fn text(&self) -> &'a str {
        self.text
    }

    pub(crate) fn lines(&self) -> usize {
        match self.public_lines.last() {
            Some(start) if *start == self.text.len() => self.public_lines.len() - 1,
            _ => self.public_lines.len(),
        }
    }

    pub(crate) fn line_start(&self, line: usize) -> Option<usize> {
        self.public_lines.get(line.checked_sub(1)?).copied()
    }

    pub(crate) fn line_end(&self, line: usize) -> usize {
        self.line_start(line).map_or(self.text.len(), |start| start + self.line_text(line).len())
    }

    pub(crate) fn line_text(&self, line: usize) -> &'a str {
        let Some(start) = self.line_start(line) else { return "" };
        let end = self.public_lines.get(line).map_or(self.text.len(), |next| next - 1);
        let held = &self.text[start..end];
        held.strip_suffix('\r').unwrap_or(held)
    }

    pub(crate) fn column(&self, offset: usize) -> usize {
        let start = self.line_start(self.line(offset)).unwrap_or(0);
        self.text[start..offset].chars().count() + 1
    }

    pub(crate) fn at(&self, line: usize, column: usize) -> Option<usize> {
        if line > self.lines() {
            return None;
        }
        let start = self.line_start(line)?;
        let (at, _) = self.line_text(line).char_indices().nth(column.checked_sub(1)?)?;
        Some(start + at)
    }

    pub(crate) fn position(&self, unit: Unit, offset: usize) -> (usize, usize) {
        let line = self.server_lines.partition_point(|start| *start <= offset) - 1;
        let start = self.server_lines[line];
        (line, self.text[start..offset].chars().map(|c| unit.width(c)).sum())
    }

    pub(crate) fn names(&self, offset: usize, name: &str) -> bool {
        self.text.get(offset..).is_some_and(|rest| rest.starts_with(name))
            && !self.text[..offset].chars().next_back().is_some_and(name_part)
            && !self.text[offset + name.len()..].chars().next().is_some_and(name_part)
    }

    pub(crate) fn occurrences<'s>(&'s self, name: &'s str) -> impl Iterator<Item = usize> + 's {
        self.text.match_indices(name).map(|(at, _)| at).filter(move |at| self.names(*at, name))
    }
}

fn name_part(c: char) -> bool {
    c.is_alphanumeric()
        || matches!(c, '_' | '$' | '\u{200c}' | '\u{200d}')
        || matches!(c, '\u{300}'..='\u{36f}' | '\u{1ab0}'..='\u{1aff}' | '\u{1dc0}'..='\u{1dff}' | '\u{20d0}'..='\u{20ff}' | '\u{fe20}'..='\u{fe2f}')
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Region {
    Comment,
    Quoted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Use {
    Import,
    Call,
    Type,
    Write,
    Reference,
}

impl Use {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Use::Import => "import",
            Use::Call => "call",
            Use::Type => "type",
            Use::Write => "write",
            Use::Reference => "reference",
        }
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

pub(crate) struct Script {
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

pub(crate) struct Imported {
    pub(crate) spec: String,
    pub(crate) names: Vec<String>,
    pub(crate) reexports: bool,
}

impl Script {
    pub(crate) fn of(text: &str) -> Script {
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

    pub(crate) fn local_names(&self, name: &str) -> Vec<&str> {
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

    pub(crate) fn imports_of(&self) -> Vec<Imported> {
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

    pub(crate) fn hands_on(&self, names: &[String]) -> bool {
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

    pub(crate) fn without_comments(&self) -> String {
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

    pub(crate) fn unnamed_default(&self, name_at: usize, name: &str) -> bool {
        name == "default" && self.code.get(..name_at).is_some_and(|before| last_word(before.trim_ascii_end()) == b"export")
    }

    pub(crate) fn renames(&self, name: &str) -> bool {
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

    pub(crate) fn default_export(&self, name_at: usize, name: &str) -> bool {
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

    pub(crate) fn region(&self, offset: usize) -> Option<Region> {
        let index = self.regions.partition_point(|(from, _, _)| *from <= offset);
        let (_, to, region) = self.regions.get(index.checked_sub(1)?)?;
        (offset < *to).then_some(*region)
    }

    pub(crate) fn imported(&self, offset: usize) -> bool {
        self.imports.iter().any(|(from, to)| *from < offset && offset < *to)
    }

    pub(crate) fn kind(&self, start: usize, end: usize) -> Use {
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
