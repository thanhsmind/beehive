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
}
