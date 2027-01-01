use super::filter;
use super::sources::{self, Role};
use super::store::Store;
use crate::hooks::session_close::js_date_parse;
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

const MIN_SPAN: usize = 12;
const LATE_MS: f64 = 10.0 * 60.0 * 1000.0;

#[derive(Serialize, Clone)]
pub(super) struct Confirmed {
    pub(super) words: String,
    pub(super) decision: String,
    pub(super) session: String,
    pub(super) turn: String,
    pub(super) at: String,
    pub(super) origin: String,
}

#[derive(Default)]
pub(super) struct Recall {
    pub(super) confirmed: Vec<Confirmed>,
    pub(super) unproven: usize,
}

pub(super) fn spaced(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn quoted(text: &str) -> Vec<String> {
    let flat = text.replace("\\\"", "\"");
    let mut spans: Vec<String> = flat.split('"').skip(1).step_by(2).map(str::to_string).collect();
    for (open, close) in [('«', '»'), ('“', '”')] {
        spans.extend(flat.split(open).skip(1).filter_map(|part| part.split_once(close).map(|(span, _)| span.to_string())));
    }
    spans.iter().map(|s| spaced(s)).filter(|s| s.chars().count() >= MIN_SPAN).collect()
}

fn verbatim(turn: &str, span: &str) -> Option<String> {
    let mut flat = String::new();
    let mut origin: Vec<usize> = Vec::new();
    for (at, c) in turn.char_indices() {
        let c = if c.is_whitespace() { ' ' } else { c };
        if c == ' ' && (flat.is_empty() || flat.ends_with(' ')) {
            continue;
        }
        origin.extend(std::iter::repeat_n(at, c.len_utf8()));
        flat.push(c);
    }
    let found = flat.find(span)?;
    let last = origin[found + span.len() - 1];
    let end = last + turn[last..].chars().next().map_or(0, char::len_utf8);
    Some(turn[origin[found]..end].to_string())
}

pub(super) fn recall(main: &Path, feature: &str, store: &Store) -> Recall {
    let rows = sources::decision_rows(main, feature);
    if rows.is_empty() {
        return Recall::default();
    }
    let mut dropped = BTreeMap::new();
    let mut said = Vec::new();
    for bound in sources::bind(main, feature, store, true).sessions {
        if matches!(bound.role, Role::Leader { .. }) {
            let transcript = sources::read_transcript(&bound.path);
            said.extend(sources::turns(feature, &bound, &transcript, &mut dropped).into_iter().filter(|t| t.owner()));
        }
    }
    said.sort_by(|a, b| a.at_ms.total_cmp(&b.at_ms));

    let mut out = Recall::default();
    for row in &rows {
        let part = |key: &str| row.get(key).and_then(Value::as_str).unwrap_or_default();
        let latest = js_date_parse(part("date")).map(|at| at + LATE_MS);
        let before = out.confirmed.len();
        let mut spans = quoted(part("decision"));
        spans.extend(quoted(part("rationale")));
        spans.dedup();
        for span in spans {
            let found = said
                .iter()
                .filter(|t| latest.is_some_and(|latest| t.at_ms <= latest))
                .find_map(|t| verbatim(&t.source.text, &span).map(|words| (t, words)));
            let Some((turn, words)) = found else { continue };
            if filter::hit(&words, true).is_some() || out.confirmed[before..].iter().any(|c| c.words == words) {
                continue;
            }
            out.confirmed.push(Confirmed {
                words,
                decision: sources::decision_id(row),
                session: turn.source.session.clone().unwrap_or_default(),
                turn: turn.source.id.clone(),
                at: turn.source.at.clone(),
                origin: turn.source.origin.clone(),
            });
        }
        if out.confirmed.len() == before {
            out.unproven += 1;
        }
    }
    out
}

pub(super) fn block(confirmed: &[Confirmed]) -> Option<String> {
    if confirmed.is_empty() {
        return None;
    }
    let mut out = "Confirmed owner words (verbatim)".to_string();
    for c in confirmed {
        out.push_str(&format!(
            "\n- \"{}\"\n  source: decision {}, session {}, {}, {}",
            c.words, c.decision, c.session, c.at, c.origin
        ));
    }
    Some(out)
}
