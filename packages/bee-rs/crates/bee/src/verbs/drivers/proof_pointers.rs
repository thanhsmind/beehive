use std::path::Path;

use serde_json::{json, Value};

use crate::verbs::cells::{evidence_bases, named_faults, NamedFault};

pub(crate) fn candidate_paths(proof: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for raw in proof.split_whitespace() {
        let token = raw
            .trim_matches(|c: char| matches!(c, '"' | '\'' | '`' | ',' | '(' | ')'))
            .trim_end_matches([':', '.']);
        let token = strip_line_suffix(token);
        if token.is_empty()
            || !token.contains('/')
            || token.starts_with("http://")
            || token.starts_with("https://")
            || token.starts_with('-')
            || token.starts_with('/')
            || token.chars().any(|c| matches!(c, '$' | '*' | '{' | '='))
        {
            continue;
        }
        if !out.iter().any(|p| p == token) {
            out.push(token.to_string());
        }
    }
    out
}

fn strip_line_suffix(token: &str) -> &str {
    let Some((head, tail)) = token.rsplit_once(':') else {
        return token;
    };
    let numeric = !tail.is_empty()
        && tail.split('-').count() <= 2
        && tail.split('-').all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    if numeric {
        head
    } else {
        token
    }
}

pub(crate) fn missing_paths(root: &Path, proof: &str) -> Vec<String> {
    candidate_paths(proof)
        .into_iter()
        .filter(|p| !root.join(p).exists())
        .collect()
}

pub(crate) fn dead_proof_pointers(root: &Path, feature: &str) -> Vec<Value> {
    let Ok(cells) = crate::verbs::drivers::list_cells_including_archive(root, feature, Some("capped"))
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let bases = evidence_bases(root, Some(feature));
    for cell in cells {
        let id = cell.get("id").and_then(Value::as_str).unwrap_or("");
        let proof = cell
            .get("trace")
            .and_then(|t| t.get("report"))
            .and_then(|r| r.get("tests"))
            .and_then(Value::as_str);
        let Some(proof) = proof else { continue };
        let mut paths = missing_paths(root, proof);
        let gone = named_faults(&bases, &cell).into_iter().filter(NamedFault::gone).map(|named| named.path);
        for path in gone {
            if !paths.contains(&path) {
                paths.push(path);
            }
        }
        for path in paths {
            out.push(json!({"cell": id, "path": path}));
        }
    }
    out
}
