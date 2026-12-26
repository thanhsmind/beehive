use super::model::{Op, Reason};
use super::paths;

#[derive(Debug)]
pub(crate) struct Cursor {
    op: Op,
    query: String,
    held: Option<(usize, String)>,
}

fn short(bytes: &[u8]) -> String {
    paths::digest(bytes).chars().take(16).collect()
}

pub(crate) fn versions<'a>(files: impl Iterator<Item = (&'a str, &'a str)>) -> String {
    let mut all: Vec<(&str, &str)> = files.collect();
    all.sort_unstable();
    all.dedup();
    match all.as_slice() {
        [(_, version)] => version.to_string(),
        _ => short(all.iter().map(|(file, version)| format!("{file}\0{version}\n")).collect::<String>().as_bytes()),
    }
}

impl Cursor {
    pub(crate) fn of(op: Op, parts: &[&str], text: Option<&str>) -> Result<Cursor, Reason> {
        let query = short(parts.join("\0").as_bytes());
        let Some(text) = text else { return Ok(Cursor { op, query, held: None }) };
        let fields: Vec<&str> = text.split('.').collect();
        let ["c1", named, asked, offset, seen] = fields.as_slice() else { return Err(Reason::BadCursor) };
        if *named != op.word() || *asked != query {
            return Err(Reason::BadCursor);
        }
        let offset = offset.parse().map_err(|_| Reason::BadCursor)?;
        Ok(Cursor { op, query, held: Some((offset, seen.to_string())) })
    }

    pub(crate) fn query(&self) -> &str {
        &self.query
    }

    pub(crate) fn offset(&self, versions: &str) -> Result<usize, Reason> {
        match &self.held {
            None => Ok(0),
            Some((_, seen)) if seen != versions => Err(Reason::CursorExpired),
            Some((offset, _)) => Ok(*offset),
        }
    }

    pub(crate) fn next(&self, offset: usize, versions: &str) -> String {
        format!("c1.{}.{}.{offset}.{versions}", self.op.word(), self.query)
    }
}
