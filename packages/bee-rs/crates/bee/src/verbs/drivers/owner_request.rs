use std::ops::Range;
use std::path::Path;

use serde_json::{Map, Value};

use crate::verbs::session_learning::secret_kind;

const WHOLE_LIMIT: usize = 1500;
const HEADER: &str = "=== OWNER REQUEST — the words of the owner, word for word; each left-out part is marked ===";
const FOOTER: &str = "=== END OWNER REQUEST ===";
const RECORDED: &str = "Terms the Leader recorded with the request, not the words of the owner:";
const NONE_STORED: &str = "Owner request: none is stored for this feature, so the cell below is the reading of the Leader.";
const GAP: &str = "[...]";

pub(crate) fn block(anchor: Option<(&Map<String, Value>, &Path)>, quotes: &[String]) -> String {
    let Some((anchor, full_path)) = anchor else { return NONE_STORED.to_string() };
    let text = |key: &str| anchor.get(key).and_then(Value::as_str).unwrap_or_default();
    let list = |key: &str| {
        let items = anchor.get(key).and_then(Value::as_array).into_iter().flatten();
        items.filter_map(Value::as_str).collect::<Vec<_>>().join("\n")
    };
    let mut out = vec![HEADER.to_string(), excerpts(text("request"), quotes, full_path), FOOTER.to_string()];
    let recorded: Vec<String> = [
        ("acceptance", text("acceptance").to_string()),
        ("do_not_reverse", list("do_not_reverse")),
        ("stop_conditions", list("stop_conditions")),
    ]
    .into_iter()
    .filter(|(_, terms)| !terms.trim().is_empty())
    .map(|(label, terms)| format!("{label}:\n{}", redact(&terms)))
    .collect();
    if !recorded.is_empty() {
        out.push(RECORDED.to_string());
        out.extend(recorded);
    }
    out.join("\n")
}

pub(crate) fn redact(text: &str) -> String {
    shown(text, &flags(text), 0..text.len())
}

fn excerpts(request: &str, quotes: &[String], full_path: &Path) -> String {
    let flags = flags(request);
    let mut spans = Vec::new();
    let mut missing = Vec::new();
    for (index, quote) in quotes.iter().enumerate() {
        let quote = quote.trim();
        match request.find(quote).filter(|_| !quote.is_empty()) {
            Some(at) => spans.push(at..at + quote.len()),
            None => missing.push((index + 1).to_string()),
        }
    }
    let mut lines = if spans.is_empty() {
        vec![opening(request, &flags, full_path)]
    } else {
        chosen(request, &flags, spans)
    };
    if !missing.is_empty() {
        lines.push(format!(
            "Left out: owner_words quote {} is not in the stored request, so it is not the words of the owner.",
            missing.join(", ")
        ));
    }
    lines.join("\n")
}

fn chosen(request: &str, flags: &[Option<&str>], mut spans: Vec<Range<usize>>) -> Vec<String> {
    spans.sort_by_key(|span| span.start);
    let mut merged: Vec<Range<usize>> = Vec::new();
    for span in spans {
        match merged.last_mut() {
            Some(last) if span.start <= last.end || request[last.end..span.start].trim().is_empty() => {
                last.end = last.end.max(span.end);
            }
            _ => merged.push(span),
        }
    }
    let mut lines = Vec::new();
    let mut end = 0;
    for span in merged {
        if !request[end..span.start].trim().is_empty() {
            lines.push(GAP.to_string());
        }
        end = span.end;
        lines.push(shown(request, flags, span));
    }
    if !request[end..].trim().is_empty() {
        lines.push(GAP.to_string());
    }
    lines
}

fn opening(request: &str, flags: &[Option<&str>], full_path: &Path) -> String {
    let total = request.chars().count();
    if total <= WHOLE_LIMIT {
        return shown(request, flags, 0..request.len());
    }
    let limit = request.char_indices().nth(WHOLE_LIMIT).map_or(request.len(), |(at, _)| at);
    let mut offset = 0;
    let mut paragraph_end = None;
    let mut open_end = None;
    for line in request.split_inclusive('\n') {
        if line.trim().is_empty() {
            paragraph_end = open_end.filter(|end| *end <= limit).or(paragraph_end);
            open_end = None;
        } else {
            open_end = Some(offset + line.trim_end().len());
        }
        offset += line.len();
    }
    paragraph_end = open_end.filter(|end| *end <= limit).or(paragraph_end);
    let cut = paragraph_end
        .unwrap_or_else(|| request[..limit].rfind(char::is_whitespace).unwrap_or(limit));
    format!(
        "{}\n{GAP} {} characters left out; full text: {}",
        shown(request, flags, 0..cut),
        total - request[..cut].chars().count(),
        full_path.display()
    )
}

fn flags(text: &str) -> Vec<Option<&'static str>> {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let mut flags: Vec<Option<&'static str>> = lines.iter().map(|line| secret_kind(line)).collect();
    for first in 0..lines.len() {
        if flags[first].is_some() && lines[first].contains("-----BEGIN ") {
            let kind = flags[first];
            for next in first + 1..lines.len() {
                flags[next] = kind;
                if lines[next].contains("-----END ") {
                    break;
                }
            }
        }
        let Some(next) = (first + 1..lines.len()).find(|at| !lines[*at].trim().is_empty()) else {
            continue;
        };
        if flags[first].is_none()
            && flags[next].is_none()
            && let Some(kind) = secret_kind(&lines[first..=next].concat())
        {
            flags[first..=next].fill(Some(kind));
        }
    }
    flags
}

fn shown(text: &str, flags: &[Option<&str>], span: Range<usize>) -> String {
    let mut out = String::new();
    let mut offset = 0;
    for (line, flag) in text.split_inclusive('\n').zip(flags) {
        let from = span.start.max(offset);
        let to = span.end.min(offset + line.len());
        offset += line.len();
        if from >= to {
            continue;
        }
        let part = &text[from..to];
        match flag {
            Some(kind) => {
                out.push_str(&format!("[left out: {kind}]"));
                if part.ends_with('\n') {
                    out.push('\n');
                }
            }
            None => out.push_str(part),
        }
    }
    out.trim_end_matches(['\n', '\r']).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn brief(request: &str, quotes: &[&str]) -> String {
        let anchor = json!({"request": request, "acceptance": "", "do_not_reverse": ["keep the role id"], "stop_conditions": []});
        let quotes: Vec<String> = quotes.iter().map(|quote| quote.to_string()).collect();
        block(Some((anchor.as_object().unwrap(), Path::new("intent/demo.json"))), &quotes)
    }

    #[test]
    fn chosen_quotes_keep_request_order_and_mark_each_left_out_part() {
        let out = brief("one two three four five", &["four", "two", "invented"]);
        assert!(out.contains("[...]\ntwo\n[...]\nfour\n[...]"), "{out}");
        assert!(out.contains("owner_words quote 3 is not in the stored request"));
        assert!(!out.contains("invented"));
        let (owner, leader) = out.split_once(FOOTER).expect("the owner block closes");
        assert!(!owner.contains("keep the role id"), "{out}");
        assert!(leader.contains("the Leader recorded"), "{out}");
        assert!(leader.contains("do_not_reverse:\nkeep the role id"), "{out}");
        assert!(!out.contains("stop_conditions"));
    }

    #[test]
    fn a_secret_line_is_left_out_even_when_a_quote_cuts_into_it() {
        let request = "use the store\npassword: hunter2\nthen stop";
        for out in [brief(request, &[]), brief(request, &["hunter2"])] {
            assert!(!out.contains("hunter2"), "{out}");
            assert!(out.contains("[left out: "), "{out}");
        }
        assert!(!brief("password:\nhunter2", &[]).contains("hunter2"));
    }

    #[test]
    fn a_long_request_shows_whole_paragraphs_and_counts_the_rest() {
        let request = format!("{}\n\n{}", "a".repeat(1000), "b".repeat(1000));
        let out = brief(&request, &[]);
        assert!(out.contains("[...] 1002 characters left out; full text: intent/demo.json"), "{out}");
        assert!(!out.contains("bbb"));
    }

    fn put(file: std::path::PathBuf, body: &str) {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, body).unwrap();
    }

    #[test]
    fn the_granted_worktree_of_the_feature_is_read_when_the_main_store_has_no_anchor() {
        let dir = tempfile::tempdir().unwrap();
        let (main, tree) = (dir.path().join("main"), dir.path().join("tree"));
        let admin = main.join(".git/worktrees/w1");
        put(admin.join("gitdir"), &tree.join(".git").display().to_string());
        put(tree.join(".git"), &format!("gitdir: {}", admin.display()));
        put(main.join(".bee/runtime/worktree-grants.json"), r#"{"w1": true}"#);
        put(tree.join(".bee/runtime/worktree-identity.json"), r#"{"feature": "demo"}"#);
        put(tree.join(".bee/intent/default.json"), r#"{"request": "unrelated words"}"#);
        let read = |feature: &str| crate::verbs::intent_group::dispatch_anchor(&main, Some(feature));

        assert!(read("demo").is_none(), "the default key is never read");
        put(tree.join(".bee/intent/demo.json"), r#"{"request": "words in the worktree"}"#);
        let (anchor, path) = read("demo").expect("the anchor of the granted worktree");
        assert_eq!(anchor["request"], "words in the worktree");
        assert_eq!(path, tree.join(".bee/intent/demo.json"));
        assert!(read("other").is_none());

        put(main.join(".bee/intent/demo.json"), r#"{"request": "words in the main store"}"#);
        let (anchor, path) = read("demo").unwrap();
        assert_eq!(anchor["request"], "words in the main store");
        assert_eq!(path, main.join(".bee/intent/demo.json"));
    }

    #[test]
    fn no_stored_request_is_said() {
        assert_eq!(block(None, &[]), NONE_STORED);
    }
}
