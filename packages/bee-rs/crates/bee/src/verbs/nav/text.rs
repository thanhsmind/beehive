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
