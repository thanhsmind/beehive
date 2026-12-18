// checkBundle and the subject skeleton
//
// Split out of the single 4.4k-line verbs/knowledge.rs. Code unchanged; only module placement and item visibility moved.
#![allow(unused_imports)]

use super::*;
use crate::jsjson;
use crate::registry::check_manifest_drift;
use crate::roots::{resolve_store_root_any as resolve_store_root, Roots};
use crate::state::read_config_raw;
use crate::verbs::{emit_no_root_error, emit_unsupported_root};
use crate::verbs::reservations::{js_trim, keys_known, parse_flags, FlagV, Flags};
use serde_json::{json, Map, Number, Value};
use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

// ─── G14 layer 1: the subject SKELETON (knowledge.mjs foldEncoding /
//     normalizeSubject) ────────────────────────────────────────────────────
//
// Encoding must never be able to buy a fork: a trailing period and a Cyrillic
// 'е' homoglyph both used to buy a NEW concept sitting beside the owner, so
// `bee.authoritative_for` identity is a skeleton, not a string:
//
//   NFKC            -> fullwidth, ligature and math-alphanumeric forms
//   lowercase       -> case is not identity
//   NFD + strip \p{M} -> diacritics are not identity
//   confusable fold -> cross-script look-alikes (NFKC does NOT do this: a
//                      Cyrillic 'е' U+0435 and a Latin 'e' stay distinct
//                      codepoints forever, which is exactly the defeat)
//   non-letter/digit runs -> a single space, ends trimmed
//
// This replaces the ASCII-only subset the port shipped with (a non-ASCII
// claim used to DELEGATE the whole `knowledge check` rather than guess the
// fold), so the anti-fork gate now answers natively for every claim.

/// knowledge.mjs CONFUSABLE_FOLD — the UTS #39 skeleton fold, bounded to the
/// look-alikes that collide with ASCII. Transcribed key-for-key from the .mjs
/// map (Cyrillic then Greek); order is irrelevant, membership is not.
pub(crate) const CONFUSABLE_FOLD: [(char, char); 42] = [
    // Cyrillic -> Latin
    ('а', 'a'), ('в', 'b'), ('е', 'e'), ('ё', 'e'), ('з', '3'), ('к', 'k'),
    ('м', 'm'), ('н', 'h'), ('о', 'o'), ('р', 'p'), ('с', 'c'), ('т', 't'),
    ('у', 'y'), ('х', 'x'), ('ѕ', 's'), ('і', 'i'), ('ї', 'i'), ('ј', 'j'),
    ('ԁ', 'd'), ('ԛ', 'q'), ('ԝ', 'w'), ('ѵ', 'v'), ('ӏ', 'l'), ('ѡ', 'w'),
    ('ғ', 'f'),
    // Greek -> Latin
    ('α', 'a'), ('β', 'b'), ('γ', 'y'), ('ε', 'e'), ('ζ', 'z'), ('η', 'n'),
    ('ι', 'i'), ('κ', 'k'), ('ν', 'v'), ('ο', 'o'), ('ρ', 'p'), ('τ', 't'),
    ('υ', 'u'), ('χ', 'x'), ('ϲ', 'c'), ('ϳ', 'j'), ('ϱ', 'p'),
];

pub(crate) fn confusable_fold(c: char) -> char {
    match CONFUSABLE_FOLD.iter().find(|(from, _)| *from == c) {
        Some((_, to)) => *to,
        None => c,
    }
}

/// knowledge.mjs foldEncoding — `NFKC -> toLowerCase -> NFD -> strip \p{M} ->
/// confusable map`. Keeps punctuation (normalizeSubject strips it).
pub(crate) fn fold_encoding(text: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    let bare: String = text
        .nfkc()
        .collect::<String>()
        // JS String.prototype.toLowerCase is the full Unicode Default Case
        // Conversion (locale-independent), which is exactly str::to_lowercase.
        .to_lowercase()
        .nfd()
        .filter(|c| !unicode_normalization::char::is_combining_mark(*c))
        .collect();
    bare.chars().map(confusable_fold).collect()
}

/// knowledge.mjs normalizeSubject — the skeleton used for `authoritative_for`
/// ownership. `''` for a subject carrying no letters or digits at all (null,
/// '', '   ', '...'), which is the signal layer 2 refuses on.
///
/// `\p{L}|\p{N}` is spelled here as `is_alphabetic() || is_numeric()`. The two
/// sets differ only by Other_Alphabetic, which is made up of marks and of
/// enclosed/squared letter forms — the marks are already gone (NFD + \p{M}
/// strip above) and the enclosed forms are already folded to plain letters by
/// NFKC, so on the input this function actually sees the two spellings agree.
pub(crate) fn normalize_subject(subject: &str) -> String {
    let folded = fold_encoding(subject);
    let mut out = String::new();
    let mut in_run = false;
    for c in folded.chars() {
        if c.is_alphabetic() || c.is_numeric() {
            out.push(c);
            in_run = false;
        } else if !in_run {
            out.push(' ');
            in_run = true;
        }
    }
    // `.trim()` after the replacement: only ASCII spaces can remain at the ends.
    out.trim_matches(' ').to_string()
}

pub(crate) fn typeof_word(v: &Value) -> &'static str {
    match v {
        Value::Null => "object",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) | Value::Object(_) => "object",
    }
}

// ─── U2: dangling `bee.sources` paths (pointers rot when files move) ──────
//
// A sources entry is prose citation as often as it is a code pointer
// ("src/cli", "docs/specs/widgets.md#B5 (see the anchor table)", "See the
// gizmos spec"), so only the LEADING whitespace-delimited token of each
// entry is even a path candidate — everything after it is free text D4/U2
// never parses. Within that token: a URL or an ssh-style remote reads as a
// scheme (a ':' before the first '/' — `https://`, `git@host:org/repo`) and
// is never flagged; a rooted form (leading '/') is not repo-relative and is
// never flagged; a token carrying no '/' at all is prose. A trailing
// `#fragment` (a doc-anchor citation) is dropped before the existence check
// — the file is the pointer, the heading inside it is not.
pub(crate) fn dangling_source_candidate(entry: &str) -> Option<String> {
    let token = entry.split_whitespace().next()?;
    let token = token.split('#').next().unwrap_or("");
    if token.is_empty() || token.starts_with('/') {
        return None;
    }
    let slash = token.find('/')?;
    if let Some(colon) = token.find(':')
        && colon < slash {
            return None; // scheme-shaped prefix — a URL or an ssh remote, never a repo path
        }
    Some(token.to_string())
}

// ─── evidence-ladder: optional `bee.evidence` state (el-1) ─────────────────
//
// A pattern concept may carry `bee.evidence: present|wired|exercised` — a
// self-reported rung on the ladder from "written down" (present, the
// default) through "cited by a live enforcer" (wired) to "a passing test
// exercises it" (exercised). Optional, and NEVER guessed: absent reads as
// `present` and stays valid; anything else (a typo, a stray boolean, a list)
// is a profile WARNING naming the file and the value, never a bundle error —
// the same never-block-on-a-SHOULD posture every other profile warning
// takes (B2 above).

pub(crate) const EVIDENCE_STATES: [&str; 3] = ["present", "wired", "exercised"];

pub(crate) const MAX_CONCEPT_BODY_LINES: usize = 300;

pub(crate) const READ_WHEN_PREFIX: &str = "Read when:";

pub(crate) const READ_WHEN_SCAN_LINES: usize = 10;

pub(crate) fn read_when_line(body: &str) -> Option<&str> {
    body.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .take(READ_WHEN_SCAN_LINES)
        .find(|line| line.starts_with(READ_WHEN_PREFIX))
}

fn evidence_ref_path_tokens(reference: &str) -> Vec<String> {
    reference
        .split(|c: char| c.is_whitespace() || matches!(c, ';' | '(' | ')'))
        .map(|raw| {
            let trimmed = raw.trim_matches(|c| matches!(c, '"' | '\'' | '`'));
            let trimmed = trimmed.split('#').next().unwrap_or("");
            trimmed
                .trim_end_matches([':', ','])
                .trim_matches(|c| matches!(c, '"' | '\'' | '`'))
                .to_string()
        })
        .filter(|token| {
            token.contains('/')
                && token
                    .rsplit('/')
                    .next()
                    .and_then(|name| name.rsplit_once('.'))
                    .is_some_and(|(_, ext)| !ext.is_empty() && ext.chars().all(|c| c.is_ascii_alphanumeric()))
        })
        .collect()
}

fn evidence_path_exists(root: &Path, token: &str) -> bool {
    [
        root.to_path_buf(),
        root.join("packages/bee-rs/crates/bee/src"),
        root.join("packages/bee-rs/crates/bee"),
    ]
    .iter()
    .any(|base| base.join(token).exists())
}

fn anchor_names_a_directory(anchor: &str, repo_root: Option<&Path>) -> bool {
    anchor.trim().ends_with('/') || repo_root.is_some_and(|root| root.join(anchor.trim()).is_dir())
}

// ─── body link scanning (dangling_md_link / dangling_wiki_link) ───────────
//
// A concept body is free prose, not a spec grammar — these two extractors
// are lightweight bracket scans (matching dangling_source_candidate's
// token-first-then-filter style above), never a full CommonMark engine.

/// Every `[text](target)` link destination in a body, in appearance order.
/// A `<target>` angle-bracket wrapper is unwrapped; a space-separated
/// `"title"` suffix is dropped — only the destination itself is a candidate.
pub(crate) fn markdown_link_targets(body: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cursor = 0usize;
    while let Some(rel_start) = body[cursor..].find('[') {
        let bracket = cursor + rel_start;
        let after_bracket = bracket + 1;
        let Some(rel_close) = body[after_bracket..].find(']') else { break };
        let close = after_bracket + rel_close;
        let paren_start = close + 1;
        if body.as_bytes().get(paren_start) == Some(&b'(') {
            let after_paren = paren_start + 1;
            if let Some(rel_end) = body[after_paren..].find(')') {
                let end = after_paren + rel_end;
                let inner = body[after_paren..end].trim();
                let inner = inner.strip_prefix('<').and_then(|s| s.strip_suffix('>')).unwrap_or(inner);
                let target = inner.split_whitespace().next().unwrap_or("");
                if !target.is_empty() {
                    out.push(target.to_string());
                }
                cursor = end + 1;
                continue;
            }
        }
        cursor = after_bracket;
    }
    out
}

/// A link target is a dangling_md_link CANDIDATE only when it is relative
/// and names a `.md` file: http(s)/mailto schemes, absolute (`/…`) paths and
/// anchor-only (`#…`) targets are never a repo path and are never flagged. A
/// trailing `#fragment` is dropped before the `.md` check, matching
/// dangling_source's fragment handling.
pub(crate) fn md_link_candidate(target: &str) -> Option<String> {
    let target = target.trim();
    if target.is_empty()
        || target.starts_with("http://")
        || target.starts_with("https://")
        || target.starts_with("mailto:")
        || target.starts_with('/')
        || target.starts_with('#')
    {
        return None;
    }
    let path = target.split('#').next().unwrap_or("");
    if path.is_empty() || !path.ends_with(".md") {
        return None;
    }
    Some(path.to_string())
}

/// Every `[[target]]` wiki link target in a body, in appearance order. A
/// `[[target|display]]` or `[[target#anchor]]` form only offers the leading
/// token as the target candidate.
pub(crate) fn wiki_link_targets(body: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cursor = 0usize;
    while let Some(rel_start) = body[cursor..].find("[[") {
        let start = cursor + rel_start + 2;
        let Some(rel_end) = body[start..].find("]]") else { break };
        let end = start + rel_end;
        let target = body[start..end].trim().split(['|', '#']).next().unwrap_or("").trim();
        if !target.is_empty() {
            out.push(target.to_string());
        }
        cursor = end + 2;
    }
    out
}

/// Code regions are quotation, not linkage: a fenced block (``` / ~~~) or an
/// inline backtick span quoting `[[syntax]]` or `](file.md)` must never feed
/// the link extractors. Fenced lines are dropped whole; inline spans are
/// blanked to spaces so byte offsets elsewhere stay honest.
pub(crate) fn strip_code_regions(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut in_fence = false;
    for line in body.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            out.push('\n');
            continue;
        }
        if in_fence {
            out.push('\n');
            continue;
        }
        let mut in_span = false;
        for c in line.chars() {
            if c == '`' {
                in_span = !in_span;
                out.push(' ');
            } else if in_span {
                out.push(' ');
            } else {
                out.push(c);
            }
        }
        out.push('\n');
    }
    out
}

/// A wiki link resolves when `target`, or `target` minus an optional
/// `pattern-` prefix, matches the file stem of any `.md` in the bundle.
pub(crate) fn wiki_link_resolves(target: &str, stems: &[&str]) -> bool {
    if stems.contains(&target) {
        return true;
    }
    match target.strip_prefix("pattern-") {
        Some(stripped) => stems.contains(&stripped),
        None => false,
    }
}

fn tracked_paths(root: &Path) -> Option<HashSet<String>> {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["ls-files", "-z"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let mut set = HashSet::new();
    for file in String::from_utf8_lossy(&out.stdout).split('\0').filter(|f| !f.is_empty()) {
        let mut end = 0;
        while let Some(i) = file[end..].find('/') {
            end += i;
            set.insert(file[..end].to_string());
            end += 1;
        }
        set.insert(file.to_string());
    }
    Some(set)
}

fn repo_path_present(
    tracked: &mut Option<Option<HashSet<String>>>,
    root: &Path,
    path: &str,
) -> bool {
    match tracked.get_or_insert_with(|| tracked_paths(root)) {
        Some(set) => set.contains(path.trim_start_matches("./").trim_end_matches('/')),
        None => root.join(path).exists(),
    }
}

pub(crate) fn code_path_candidates(body: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut in_fence = false;
    let mut in_superseded = false;
    for line in body.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        if line.trim().is_empty() {
            in_superseded = false;
            continue;
        }
        if line.contains("SUPERSEDED") {
            in_superseded = true;
        }
        if in_superseded {
            continue;
        }
        for (i, span) in line.split('`').enumerate() {
            if i % 2 == 0 {
                continue;
            }
            if let Some(path) = code_path_of_span(span)
                && !out.contains(&path)
            {
                out.push(path);
            }
        }
    }
    out
}

fn code_path_of_span(span: &str) -> Option<String> {
    let span = span.trim();
    if span.is_empty()
        || span.contains(|c: char| c.is_whitespace() || matches!(c, '*' | '<' | '>' | '{' | '}' | '?' | '$' | '|'))
        || span.contains("://")
        || span.starts_with('/')
        || span.starts_with('~')
    {
        return None;
    }
    let path = span.split(['#', ':']).next().unwrap_or("").trim_end_matches(['.', ',', ';']);
    if path.is_empty() {
        return None;
    }
    let rooted = ["scripts/", "packages/", "skills/", "docs/"].iter().any(|p| path.starts_with(p));
    let last = path.rsplit('/').next().unwrap_or(path);
    let has_ext = last
        .rfind('.')
        .is_some_and(|i| i > 0 && i + 1 < last.len() && last[i + 1..].chars().all(|c| c.is_ascii_alphanumeric()));
    if rooted || (path.contains('/') && has_ext) {
        Some(path.to_string())
    } else {
        None
    }
}

pub(crate) fn is_exempt_tree(path: &str) -> bool {
    let p = path.trim_start_matches('/');
    p.starts_with("docs/history/")
        || p.starts_with("docs/discovery/")
        || p.starts_with("docs/specs/")
        || p.starts_with(".bee/")
        || p == "docs/history"
        || p == "docs/discovery"
        || p == "docs/specs"
        || p == ".bee"
        || p.starts_with("history/")
        || p.starts_with("discovery/")
        || p.starts_with("specs/")
}

pub(crate) fn match_glob_segment(segment: &str, name: &str) -> bool {
    if segment == "*" || segment == "**" {
        return true;
    }
    if !segment.contains('*') {
        return segment == name;
    }
    if segment.starts_with('*') && segment.ends_with('*') && segment.len() > 2 {
        let sub = &segment[1..segment.len() - 1];
        return name.contains(sub);
    }
    if let Some(rest) = segment.strip_prefix('*') {
        return name.ends_with(rest);
    }
    if let Some(prefix) = segment.strip_suffix('*') {
        return name.starts_with(prefix);
    }
    if let Some(star_pos) = segment.find('*') {
        let prefix = &segment[..star_pos];
        let suffix = &segment[star_pos + 1..];
        return name.starts_with(prefix)
            && name.ends_with(suffix)
            && name.len() >= prefix.len() + suffix.len();
    }
    false
}

pub(crate) fn collect_dirs_recursive(dir: &Path, out: &mut Vec<PathBuf>) {
    out.push(dir.to_path_buf());
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect_dirs_recursive(&path, out);
            }
        }
    }
}

pub(crate) fn resolve_glob_paths(base: &Path, pattern: &str) -> Vec<PathBuf> {
    let mut current_paths = vec![base.to_path_buf()];
    let segments: Vec<&str> = pattern
        .split(['/', '\\'])
        .filter(|s| !s.is_empty() && *s != ".")
        .collect();

    for (i, &segment) in segments.iter().enumerate() {
        let is_last = i + 1 == segments.len();
        let mut next_paths = Vec::new();

        if segment == "**" {
            let mut all_dirs = Vec::new();
            for p in current_paths {
                if p.is_dir() {
                    collect_dirs_recursive(&p, &mut all_dirs);
                }
            }
            if is_last {
                let mut found = Vec::new();
                for d in all_dirs {
                    if let Ok(entries) = std::fs::read_dir(&d) {
                        for entry in entries.flatten() {
                            found.push(entry.path());
                        }
                    }
                }
                return found;
            } else {
                current_paths = all_dirs;
                continue;
            }
        }

        for p in current_paths {
            if !p.is_dir() {
                continue;
            }
            if let Ok(entries) = std::fs::read_dir(&p) {
                for entry in entries.flatten() {
                    let file_name = entry.file_name();
                    let name_str = file_name.to_string_lossy();
                    if match_glob_segment(segment, &name_str) {
                        let path = entry.path();
                        if is_last || path.is_dir() {
                            next_paths.push(path);
                        }
                    }
                }
            }
        }
        current_paths = next_paths;
        if current_paths.is_empty() {
            return Vec::new();
        }
    }
    current_paths
}

pub(crate) fn glob_resolves(base: &Path, pattern: &str) -> bool {
    !resolve_glob_paths(base, pattern).is_empty()
}

pub(crate) fn target_resolves(
    dir: &Path,
    repo_root: Option<&Path>,
    target: &str,
    notes: &mut Vec<String>,
) -> bool {
    // 1. Bundle-first
    if target.contains('*') {
        if glob_resolves(dir, target) {
            return true;
        }
    } else if let Ok(Some(p)) = resolve_inside_bundle(dir, target)
        && p.exists() {
            return true;
        }
    // 2. Repo-root
    if let Some(root) = repo_root {
        if target.contains('*') {
            if glob_resolves(root, target) {
                return true;
            }
        } else if root.join(target).exists() {
            return true;
        }
        false
    } else {
        let note = "out-of-bundle targets skipped (no repo root)".to_string();
        if !notes.contains(&note) {
            notes.push(note);
        }
        true
    }
}

pub(crate) fn resolve_target_files(
    dir: &Path,
    repo_root: Option<&Path>,
    target: &str,
) -> Vec<PathBuf> {
    if target.contains('*') {
        let bundle_matches: Vec<PathBuf> = resolve_glob_paths(dir, target)
            .into_iter()
            .filter(|p| p.is_file())
            .collect();
        if !bundle_matches.is_empty() {
            return bundle_matches;
        }
    } else if let Ok(Some(p)) = resolve_inside_bundle(dir, target)
        && p.is_file() {
            return vec![p];
        }
    if let Some(root) = repo_root {
        if target.contains('*') {
            return resolve_glob_paths(root, target)
                .into_iter()
                .filter(|p| p.is_file())
                .collect();
        } else {
            let p = root.join(target);
            if p.is_file() {
                return vec![p];
            }
        }
    }
    Vec::new()
}

/// A rule marker inside a code region is quotation, not a home: docs that
/// teach the marker syntax spell `<!-- rule: <id> -->` inside backticks or a
/// fence, and reading those as homes invents duplicate homes out of examples
/// (D4). Strip code regions first, then scan.
pub(crate) fn extract_rule_markers(text: &str) -> Vec<String> {
    let scannable = strip_code_regions(text);
    let text: &str = &scannable;
    let mut out = Vec::new();
    let mut cursor = 0usize;
    while let Some(rel_start) = text[cursor..].find("<!--") {
        let start = cursor + rel_start + 4;
        let Some(rel_end) = text[start..].find("-->") else { break };
        let end = start + rel_end;
        let inner = text[start..end].trim();
        if let Some(rest) = inner.strip_prefix("rule:") {
            let id = rest.trim();
            if !id.is_empty() && !id.starts_with('/') {
                out.push(id.to_string());
            }
        }
        cursor = end + 3;
    }
    out
}

/// Same exclusion as `extract_rule_markers`: a `(rule: <id>)` spelled inside
/// backticks or a fence is an example of the syntax, not a reference to a
/// rule, so it must not register as one (D4).
pub(crate) fn extract_rule_refs(text: &str) -> Vec<String> {
    let scannable = strip_code_regions(text);
    let text: &str = &scannable;
    let mut out = Vec::new();
    let mut cursor = 0usize;
    while let Some(rel_start) = text[cursor..].find("(rule:") {
        let start = cursor + rel_start + 6;
        let Some(rel_end) = text[start..].find(')') else { break };
        let end = start + rel_end;
        let id = text[start..end].trim();
        if !id.is_empty() && !id.contains('\n') && !id.contains(' ') {
            out.push(id.to_string());
        }
        cursor = end + 1;
    }
    out
}

fn leader_doctrine_files(root: &Path) -> Vec<(String, PathBuf)> {
    let base = if root.join("packages").join("bee").join("LEADER.md").is_file() {
        "packages/bee"
    } else {
        ".bee"
    };
    let mut out = Vec::new();
    let leader = root.join(base).join("LEADER.md");
    if leader.is_file() {
        out.push((format!("{base}/LEADER.md"), leader));
    }
    let mut playbooks: Vec<PathBuf> = std::fs::read_dir(root.join(base).join("playbooks"))
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| p.is_file() && p.extension().is_some_and(|x| x == "md"))
                .collect()
        })
        .unwrap_or_default();
    playbooks.sort();
    for path in playbooks {
        if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
            out.push((format!("{base}/playbooks/{name}"), path.clone()));
        }
    }
    out
}

pub(crate) fn collect_files_recursive(dir: &Path, root: &Path, out: &mut Vec<(String, PathBuf)>) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect_files_recursive(&path, root, out);
            } else if path.is_file()
                && let Some(rel) = crate::path_identity::strip_root_lexical(&path, root) {
                    let rel_str = rel.to_string_lossy().replace('\\', "/");
                    if !is_exempt_tree(&rel_str) {
                        out.push((rel_str, path));
                    }
                }
        }
    }
}

pub(crate) fn check_bundle(dir: &Path, strict: bool) -> Option<CheckReport> {
    let mut errors: Vec<Value> = Vec::new();
    let mut warnings: Vec<Value> = Vec::new();
    let mut profile_errors: Vec<Value> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    // bundle_dir always builds `dir` as `root/docs/knowledge` — the two
    // parents recover the repo root that `sources` paths are relative to
    // (unlike `required_context`, which is bundle-relative, D19).
    let repo_root = if dir.ends_with("docs/knowledge") {
        dir.parent().and_then(Path::parent)
    } else {
        None
    };
    let mut tracked: Option<Option<HashSet<String>>> = None;
    let files = list_bundle_markdown(dir)?;
    // Wiki-link resolution target set: every `.md` file's bare stem, reserved
    // files (index.md/log.md) included — "any .md in the bundle" (not just
    // concepts).
    let md_stems: Vec<&str> = files
        .iter()
        .map(|f| {
            let base = f.rsplit('/').next().unwrap_or(f);
            base.strip_suffix(".md").unwrap_or(base)
        })
        .collect();
    let mut parsed_concepts: Vec<Concept> = Vec::new();
    let mut concept_bodies: Vec<String> = Vec::new();
    let mut concept_count = 0usize;

    for rel in &files {
        let base = rel.rsplit('/').next().unwrap_or(rel);
        let text = match read_file_lossy(&join_rel(dir, rel)) {
            Ok(t) => t,
            // checkBundle's own catch: push an `unreadable` finding and keep
            // walking. Node interpolated the libuv message; this carries the
            // Rust io message in the same sentence. CUTOVER: this arm used to
            // delegate purely because of those bytes.
            Err(e) => {
                errors.push(finding(rel, "unreadable", format!("could not read file: {e}")));
                continue;
            }
        };
        if is_reserved_basename(base) {
            if base == "index.md" {
                check_index_file(rel, &text, &mut errors)?;
            } else {
                check_log_file(rel, &text, &mut errors);
            }
            continue;
        }

        concept_count += 1;
        let parsed = parse_frontmatter(&text);
        let (data, block, body) = match parsed {
            Fm::Absent => {
                errors.push(finding(
                    rel,
                    "missing_frontmatter",
                    "a non-reserved .md inside the bundle is a concept and must carry frontmatter (D23; OKF §4)"
                        .to_string(),
                ));
                continue;
            }
            Fm::Failed { code, message, line } => {
                errors.push(finding(
                    rel,
                    "unparseable_frontmatter",
                    format!("frontmatter is unparseable — {code}: {message} (line {line})"),
                ));
                continue;
            }
            Fm::Parsed { data, block, body } => (data, block, body),
        };

        match data.get("type") {
            Some(Value::String(s)) if !js_trim(s).is_empty() => {
                if !CONCEPT_TYPES.contains(&s.as_str()) {
                    warnings.push(finding(
                        rel,
                        "unknown_type",
                        format!(
                            "type \"{s}\" is outside the profile's nine types (D18); OKF consumers tolerate it, bee flags it"
                        ),
                    ));
                }
            }
            _ => {
                errors.push(finding(
                    rel,
                    "empty_type",
                    "type is required and must be a non-empty string (OKF §4.1 MUST)".to_string(),
                ));
            }
        }

        for key_path in PROFILE_REQUIRED {
            // readPath: walk objects; anything non-object mid-walk => undefined.
            let mut value: Option<&Value> = None;
            let mut cursor: Option<&Map<String, Value>> = Some(&data);
            for (i, key) in key_path.iter().enumerate() {
                let Some(map) = cursor else {
                    value = None;
                    break;
                };
                let v = map.get(*key);
                if i + 1 == key_path.len() {
                    value = v;
                } else {
                    cursor = match v {
                        Some(Value::Object(m)) => Some(m),
                        _ => None, // arrays have no such string key; primitives stop the walk
                    };
                }
            }
            let present = matches!(value, Some(Value::String(s)) if !js_trim(s).is_empty());
            if !present {
                warnings.push(finding(
                    rel,
                    "missing_profile_field",
                    format!(
                        "profile-required field \"{}\" is missing or empty (D10: never invented — author it)",
                        key_path.join(".")
                    ),
                ));
            }
        }

        let re_emitted = emit_frontmatter(&data).ok();
        if re_emitted.as_deref() != Some(block.as_str()) {
            warnings.push(finding(
                rel,
                "not_canonical",
                "frontmatter parse→re-emit differs byte-wise from the file (hand-edited colon/#/CRLF/key-order outside the canonical emitted form) — normalize by re-emitting"
                    .to_string(),
            ));
        }

        if matches!(str_field(&data, "type"), Some("bee.area") | Some("bee.pattern"))
            && read_when_line(&body).is_none()
        {
            warnings.push(finding(
                rel,
                "missing_read_when",
                format!(
                    "body carries no \"{READ_WHEN_PREFIX} <situation>\" line among its first {READ_WHEN_SCAN_LINES} non-blank, non-heading lines — every area and pattern concept opens with one line naming the situation the reader is in (D2)"
                ),
            ));
        }

        let bee = bee_of(&data);
        for key in ["verified_at", "expires_at"] {
            if let Some(value) = bee.get(key)
                && !matches!(value, Value::String(s) if parse_iso_date(s).is_some())
            {
                errors.push(finding(
                    rel,
                    "malformed_date",
                    format!("bee.{key} must be one YYYY-MM-DD calendar date (got {})", jsjson::stringify(value)),
                ));
            }
        }
        if let Some(value) = bee.get("confidence")
            && !matches!(value, Value::String(s) if CONFIDENCE_LEVELS.contains(&s.as_str()))
        {
            errors.push(finding(
                rel,
                "malformed_confidence",
                format!("bee.confidence must be one of low|medium|high (got {})", jsjson::stringify(value)),
            ));
        }
        if let Some(value) = bee.get("scope")
            && !matches!(value, Value::String(s) if !js_trim(s).is_empty())
        {
            errors.push(finding(
                rel,
                "malformed_scope",
                format!("bee.scope must be one non-empty string (got {})", jsjson::stringify(value)),
            ));
        }
        if let Some(Value::Array(anchors)) = bee.get("anchors") {
            for anchor in anchors {
                let Value::String(anchor) = anchor else { continue };
                if anchor_names_a_directory(anchor, repo_root) {
                    warnings.push(finding(
                        rel,
                        "directory_anchor",
                        format!(
                            "bee.anchors entry \"{anchor}\" names a directory — anchors name files, never directories (D4): a directory anchor grades the concept suspect on almost every commit"
                        ),
                    ));
                }
            }
        }

        let body_lines = body.lines().count();
        if body_lines > MAX_CONCEPT_BODY_LINES {
            warnings.push(finding(
                rel,
                "long_concept",
                format!(
                    "body is {body_lines} lines, past the {MAX_CONCEPT_BODY_LINES}-line limit — split the concept along its lifecycles (D4)"
                ),
            ));
        }

        // Optional bee.evidence: an absent field stays valid (reads as
        // `present`, D-el-1); anything present that is not one of the three
        // enum states warns by file and value, never errors the bundle.
        if let Some(value) = bee.get("evidence") {
            let valid = matches!(value, Value::String(s) if EVIDENCE_STATES.contains(&s.as_str()));
            if !valid {
                warnings.push(finding(
                    rel,
                    "invalid_evidence_state",
                    format!(
                        "bee.evidence \"{}\" is not one of present|wired|exercised (absent reads as present)",
                        jsjson::js_to_string(value)
                    ),
                ));
            }
        }

        if let Some(root) = repo_root {
            let wired = matches!(bee.get("evidence"), Some(Value::String(s)) if s == "wired" || s == "exercised");
            let reference = match bee.get("evidence_ref") {
                Some(Value::String(s)) => s.trim().to_string(),
                _ => String::new(),
            };
            if wired && reference.is_empty() {
                warnings.push(finding(
                    rel,
                    "evidence_without_ref",
                    "bee.evidence is wired or exercised but bee.evidence_ref names nothing".to_string(),
                ));
            }
            for token in evidence_ref_path_tokens(&reference) {
                if !evidence_path_exists(root, &token) {
                    warnings.push(finding(
                        rel,
                        "evidence_ref_missing_path",
                        format!("bee.evidence_ref names \"{token}\", which exists under no checkout base"),
                    ));
                }
            }
        }

        // ── D4-style body link checks (dangling_md_link / dangling_wiki_link) ──
        // Quoted syntax is not linkage: code fences and inline spans are
        // stripped before extraction (strip_code_regions).
        let scannable = strip_code_regions(&body);
        for target in markdown_link_targets(&scannable) {
            let Some(candidate) = md_link_candidate(&target) else { continue };
            // Resolved against the CONTAINING FILE's directory, not the
            // bundle root — a body link is authored relative to where it
            // lives, exactly like a filesystem link would be.
            let file_dir = dir_of(rel);
            let combined =
                if file_dir.is_empty() { candidate.clone() } else { format!("{file_dir}/{candidate}") };
            let resolved = match resolve_inside_bundle(dir, &combined) {
                Ok(r) => r,
                Err(()) => return None,
            };
            let exists = resolved.map(|p| p.exists()).unwrap_or(false);
            if !exists {
                warnings.push(finding(
                    rel,
                    "dangling_md_link",
                    format!(
                        "body link target \"{target}\" does not resolve to an existing file inside the bundle"
                    ),
                ));
            }
        }
        for target in wiki_link_targets(&scannable) {
            if !wiki_link_resolves(&target, &md_stems) {
                warnings.push(finding(
                    rel,
                    "dangling_wiki_link",
                    format!(
                        "wiki link target \"[[{target}]]\" matches no concept's file stem in the bundle"
                    ),
                ));
            }
        }

        if let Some(root) = repo_root {
            for path in code_path_candidates(&body) {
                if !repo_path_present(&mut tracked, root, &path) {
                    warnings.push(finding(
                        rel,
                        "dangling_code_path",
                        format!("body names the repo path \"{path}\", which does not exist on disk"),
                    ));
                }
            }
        }

        if let Some(Value::Array(areas)) = bee.get("areas") {
            for area in areas {
                let Value::String(area) = area else { continue };
                let slug = area.trim();
                if slug.is_empty() || slug.contains('/') || !dir.join("areas").join(slug).is_dir() {
                    warnings.push(finding(
                        rel,
                        "unknown_area",
                        format!("bee.areas entry \"{area}\" is not a directory under docs/knowledge/areas/"),
                    ));
                }
            }
        }

        parsed_concepts.push(Concept { path: rel.clone(), data });
        concept_bodies.push(body);
    }

    // ── bundle-level profile checks (D31 uniqueness, D4 dangling targets) ──
    let mut by_id: Vec<(String, Vec<String>)> = Vec::new();
    let mut by_authority: Vec<(String, Vec<(String, String)>)> = Vec::new();
    for concept in &parsed_concepts {
        let bee = bee_of(&concept.data);
        if let Some(id) = str_field(&bee, "id") {
            match by_id.iter_mut().find(|(k, _)| k == id) {
                Some((_, holders)) => holders.push(concept.path.clone()),
                None => by_id.push((id.to_string(), vec![concept.path.clone()])),
            }
        }
        if let Some(claim_v) = bee.get("authoritative_for") {
            let claim_ok = matches!(claim_v, Value::String(s) if !js_trim(s).is_empty());
            if !claim_ok {
                let got = match claim_v {
                    Value::Null => "null",
                    Value::Array(_) => "array",
                    other => typeof_word(other),
                };
                profile_errors.push(finding(
                    &concept.path,
                    "malformed_authoritative_for",
                    format!(
                        "bee.authoritative_for must be one non-empty string (got {got}) — a claim bee cannot read is an owner the anti-fork gate cannot see (D31)"
                    ),
                ));
            } else if let Value::String(claim) = claim_v {
                // The HARDENED skeleton, not the raw string: two claims that
                // differ only by punctuation, case or ENCODING are one
                // subject with two authorities.
                let key = normalize_subject(claim);
                match by_authority.iter_mut().find(|(k, _)| *k == key) {
                    Some((_, holders)) => holders.push((concept.path.clone(), claim.clone())),
                    None => by_authority.push((key, vec![(concept.path.clone(), claim.clone())])),
                }
            }
        }
    }
    for (id, holders) in &by_id {
        if holders.len() > 1 {
            warnings.push(finding(
                &holders[0],
                "duplicate_id",
                format!(
                    "bee.id \"{id}\" is claimed by {} concepts ({}) — ids are globally unique (D31)",
                    holders.len(),
                    holders.join(", ")
                ),
            ));
        }
    }
    for (_, holders) in &by_authority {
        if holders.len() > 1 {
            let mut subjects: Vec<String> = Vec::new();
            for (_, claim) in holders {
                if !subjects.contains(claim) {
                    subjects.push(claim.clone());
                }
            }
            let quoted: Vec<String> = subjects.iter().map(|s| format!("\"{s}\"")).collect();
            profile_errors.push(finding(
                &holders[0].0,
                "duplicate_authoritative_for",
                format!(
                    "bee.authoritative_for {} {} claimed by {} concepts ({}) — one subject, one authority (D31). Two authorities on one subject both parse and both index, and no reader can tell which is true.",
                    quoted.join(" / "),
                    if quoted.len() > 1 { "name one subject and are" } else { "is" },
                    holders.len(),
                    holders.iter().map(|(f, _)| f.as_str()).collect::<Vec<_>>().join(", ")
                ),
            ));
        }
    }
    for concept in &parsed_concepts {
        let bee = bee_of(&concept.data);
        if let Some(Value::Array(targets)) = bee.get("required_context") {
            for target in targets {
                // Bundle-relative first (D19's own rule); a promote-generated
                // history anchor (docs/history/<f>/CONTEXT.md, docs/history/<f>/plan.md)
                // is repo-root-relative instead, so a miss inside the bundle
                // falls back to the repo root before calling it dangling — the
                // same two-root order dangling_source already uses below.
                let exists = match target {
                    Value::String(s) => {
                        let in_bundle = match resolve_inside_bundle(dir, s) {
                            Ok(r) => r,
                            Err(()) => return None,
                        }
                        .map(|p| p.exists())
                        .unwrap_or(false);
                        in_bundle
                            || repo_root
                                .map(|root| repo_path_present(&mut tracked, root, s))
                                .unwrap_or(false)
                    }
                    _ => false,
                };
                if !exists {
                    warnings.push(finding(
                        &concept.path,
                        "dangling_required_context",
                        format!(
                            "required_context target \"{}\" does not resolve inside the bundle or at the repo root (D19)",
                            jsjson::js_to_string(target)
                        ),
                    ));
                }
            }
        }
        if let Some(sup) = str_field(&bee, "supersedes")
            && !by_id.iter().any(|(k, _)| k == sup) {
                warnings.push(finding(
                    &concept.path,
                    "dangling_supersedes",
                    format!("supersedes target id \"{sup}\" matches no concept's bee.id in the bundle"),
                ));
            }
        if let (Some(root), Some(Value::Array(sources))) = (repo_root, bee.get("sources")) {
            for source in sources {
                let Value::String(s) = source else { continue };
                let Some(candidate) = dangling_source_candidate(s) else { continue };
                if !repo_path_present(&mut tracked, root, &candidate) {
                    warnings.push(finding(
                        &concept.path,
                        "dangling_source",
                        format!(
                            "sources entry \"{s}\" names path \"{candidate}\" that does not exist on disk (U2: pointers rot when files move)"
                        ),
                    ));
                }
            }
        }
    }

    // ── D4: owns_missing (area overview carrying none of the owns.* keys) ──
    let has_decision_link = |data: &Map<String, Value>| {
        matches!(bee_of(data).get("decisions"), Some(Value::Array(ids)) if !ids.is_empty())
    };
    let is_area = |data: &Map<String, Value>| str_field(data, "type") == Some("bee.area");
    let decision_link_armed = parsed_concepts
        .iter()
        .any(|c| is_area(&c.data) && has_decision_link(&c.data));
    for concept in &parsed_concepts {
        if decision_link_armed && is_area(&concept.data) && !has_decision_link(&concept.data) {
            profile_errors.push(finding(
                &concept.path,
                "missing_decision_link",
                format!(
                    "area concept \"{}\" carries no decision link — run bee decisions search --text \"<topic>\", then bee decisions log, and put the decision id in this concept's bee.decisions list",
                    concept.path
                ),
            ));
        }
        let is_area_overview = concept.path.starts_with("areas/")
            && concept.path.ends_with("/overview.md")
            && concept.path.matches('/').count() == 2;
        if is_area_overview {
            let bee = bee_of(&concept.data);
            let has_owns = bee.keys().any(|k| k.starts_with("owns."));
            if !has_owns {
                profile_errors.push(finding(
                    &concept.path,
                    "owns_missing",
                    format!(
                        "area overview \"{}\" carries none of the owns.* keys (D3/D4)",
                        concept.path
                    ),
                ));
            }
        }
    }

    // ── D4: dangling_applied_at and dangling_owns ──
    for concept in &parsed_concepts {
        let bee = bee_of(&concept.data);
        if let Some(Value::Array(targets)) = bee.get("applied_at") {
            for target in targets {
                let Value::String(s) = target else { continue };
                if !target_resolves(dir, repo_root, s, &mut notes) {
                    profile_errors.push(finding(
                        &concept.path,
                        "dangling_applied_at",
                        format!(
                            "applied_at target \"{}\" does not resolve inside the bundle or at the repo root (D4)",
                            jsjson::js_to_string(target)
                        ),
                    ));
                }
            }
        }
        for (key, val) in &bee {
            if key.starts_with("owns.")
                && let Value::Array(targets) = val {
                    for target in targets {
                        let Value::String(s) = target else { continue };
                        if !target_resolves(dir, repo_root, s, &mut notes) {
                            profile_errors.push(finding(
                                &concept.path,
                                "dangling_owns",
                                format!(
                                    "owns target \"{}\" does not resolve inside the bundle or at the repo root (D4)",
                                    jsjson::js_to_string(target)
                                ),
                            ));
                        }
                    }
                }
        }
    }

    // ── D4: rule markers & references (duplicate_rule_home, unknown_rule_ref) ──
    let mut scanned_files: Vec<(String, PathBuf)> = Vec::new();
    for rel in &files {
        if !is_exempt_tree(rel) {
            scanned_files.push((rel.clone(), join_rel(dir, rel)));
        }
    }
    if let Some(root) = repo_root {
        let agents_md = root.join("AGENTS.md");
        if agents_md.is_file() && !is_exempt_tree("AGENTS.md") {
            scanned_files.push(("AGENTS.md".to_string(), agents_md));
        }
        scanned_files.extend(leader_doctrine_files(root));
        let skills_dir = root.join("skills");
        if skills_dir.is_dir() {
            collect_files_recursive(&skills_dir, root, &mut scanned_files);
        }
    }

    let mut homed_rules_by_id: Vec<(String, Vec<String>)> = Vec::new();
    let mut all_rule_refs: Vec<(String, String)> = Vec::new();

    for (display_path, abs_path) in &scanned_files {
        if let Ok(text) = read_file_lossy(abs_path) {
            for marker_id in extract_rule_markers(&text) {
                match homed_rules_by_id.iter_mut().find(|(k, _)| *k == marker_id) {
                    Some((_, holders)) => {
                        if !holders.contains(display_path) {
                            holders.push(display_path.clone());
                        }
                    }
                    None => homed_rules_by_id.push((marker_id, vec![display_path.clone()])),
                }
            }
            for ref_id in extract_rule_refs(&text) {
                all_rule_refs.push((display_path.clone(), ref_id));
            }
        }
    }

    for (id, holders) in &homed_rules_by_id {
        if holders.len() > 1 {
            profile_errors.push(finding(
                &holders[0],
                "duplicate_rule_home",
                format!(
                    "rule marker \"<!-- rule: {id} -->\" is homed in {} files ({}) — rules must have exactly one home (D4)",
                    holders.len(),
                    holders.join(", ")
                ),
            ));
        }
    }

    let mut seen_unknown = HashSet::new();
    for (display_path, ref_id) in &all_rule_refs {
        let homed = homed_rules_by_id.iter().any(|(k, _)| k == ref_id);
        if !homed && seen_unknown.insert((display_path.clone(), ref_id.clone())) {
            profile_errors.push(finding(
                display_path,
                "unknown_rule_ref",
                format!(
                    "rule reference \"(rule: {ref_id})\" matches no homed rule marker in the bundle or AGENTS.md (D4)"
                ),
            ));
        }
    }

    // ── D4: applied_at_unlinked ──
    for (concept, body) in parsed_concepts.iter().zip(concept_bodies.iter()) {
        let homed = extract_rule_markers(body);
        let bee = bee_of(&concept.data);
        if let Some(Value::Array(targets)) = bee.get("applied_at") {
            for target in targets {
                let Value::String(s) = target else { continue };
                let target_files = resolve_target_files(dir, repo_root, s);
                if target_files.is_empty() {
                    continue; // handled by dangling_applied_at
                }
                let mut linked = false;
                for f in &target_files {
                    if let Ok(content) = read_file_lossy(f) {
                        let refs = extract_rule_refs(&content);
                        if refs.iter().any(|r| homed.contains(r)) {
                            linked = true;
                            break;
                        }
                    }
                }
                if !linked {
                    profile_errors.push(finding(
                        &concept.path,
                        "applied_at_unlinked",
                        format!(
                            "file \"{s}\" listed in applied_at contains no (rule: <id>) reference for any rule homed in this concept (D4)"
                        ),
                    ));
                }
            }
        }
    }

    // ── orphan concepts: an area or pattern concept nobody links to is found by
    // search and the index alone. Area overviews are roots and the
    // feature-history types (work-item, plan, delivery, ...) only link out, so
    // the scan grades the two authored kinds only. Informational, never a
    // warning: measured 207 of 351 concepts unlinked on 2026-09-06, so a
    // warning would drown --strict; the list is for the author of a NEW file.
    let mut orphans: Vec<String> = Vec::new();
    for concept in parsed_concepts.iter() {
        let kind = str_field(&concept.data, "type").unwrap_or("");
        if kind != "bee.area" && kind != "bee.pattern" {
            continue;
        }
        if concept.path.rsplit('/').next() == Some("overview.md") {
            continue;
        }
        let linked = parsed_concepts
            .iter()
            .zip(concept_bodies.iter())
            .any(|(other, body)| other.path != concept.path && links_to(&other.path, &other.data, body, &concept.path));
        if !linked {
            orphans.push(concept.path.clone());
        }
    }
    if !orphans.is_empty() {
        notes.push(format!(
            "orphan_concept: {} area/pattern concept(s) have no inbound link from another concept (--json lists them under profile.orphans); a NEW concept must not be one of them — link it from its area or a sibling pattern",
            orphans.len()
        ));
    }

    let mut freshness: Vec<(String, Grade)> = Vec::new();
    if let Some(checkout) = repo_root {
        let area_bees: Vec<(&str, Map<String, Value>)> = parsed_concepts
            .iter()
            .filter(|c| c.path.starts_with("areas/"))
            .map(|c| (c.path.as_str(), bee_of(&c.data)))
            .collect();
        freshness = grade_areas(checkout, &area_bees);
        for (path, grade) in &freshness {
            let bee = area_bees.iter().find(|(p, _)| p == path).map(|(_, b)| b);
            let id = bee.and_then(|b| str_field(b, "id")).unwrap_or("<bee.id>");
            if grade.grade == SUSPECT {
                warnings.push(finding(path, "stale_anchor", stale_anchor_message(grade, id)));
            } else if grade.grade == ORPHAN {
                warnings.push(finding(path, "orphan_anchor", orphan_anchor_message(grade)));
            }
        }
        if !freshness.is_empty() && freshness.iter().all(|(_, g)| g.anchors.is_empty()) {
            notes.push("no concept carries bee.anchors — run bee knowledge seed-anchors once".to_string());
        }
    }

    if !decision_link_armed && parsed_concepts.iter().any(|c| is_area(&c.data)) {
        notes.push(
            "no area concept links a decision (bee.decisions) — the missing_decision_link rule arms on the first link"
                .to_string(),
        );
    }

    let ok = errors.is_empty() && profile_errors.is_empty() && (!strict || warnings.is_empty());
    Some(CheckReport {
        okf_errors: errors,
        profile_errors,
        warnings,
        files: files.len(),
        concepts: concept_count,
        ok,
        notes,
        orphans,
        freshness,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(areas: &str, body: &str) -> (tempfile::TempDir, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("docs").join("knowledge");
        std::fs::create_dir_all(dir.join("areas").join("real-area")).unwrap();
        std::fs::create_dir_all(tmp.path().join("scripts")).unwrap();
        std::fs::write(tmp.path().join("scripts").join("here.sh"), "").unwrap();
        std::fs::create_dir_all(dir.join("patterns")).unwrap();
        let text = format!(
            "---\ntype: bee.pattern\ntitle: T\ndescription: D\nbee:\n  id: t-1\n  lifecycle: active\n  areas: [{areas}]\n---\nRead when: testing.\n\n{body}\n"
        );
        std::fs::write(dir.join("patterns").join("t.md"), text).unwrap();
        (tmp, dir)
    }

    fn hits(dir: &Path, code: &str) -> Vec<String> {
        check_bundle(dir, false)
            .unwrap()
            .warnings
            .iter()
            .filter(|f| f["code"] == code)
            .map(|f| f["message"].as_str().unwrap().to_string())
            .collect()
    }

    #[test]
    fn dangling_code_path_fires_on_a_missing_path() {
        let (_tmp, dir) = fixture("real-area", "See `scripts/gone.mjs` and `crates/x/lib.rs:12`.");
        let got = hits(&dir, "dangling_code_path");
        assert_eq!(got.len(), 2, "{got:?}");
        assert!(got[0].contains("scripts/gone.mjs"));
        assert!(got[1].contains("crates/x/lib.rs"));
    }

    #[test]
    fn dangling_code_path_stays_silent_on_good_glob_placeholder_and_superseded_forms() {
        let body = "Real `scripts/here.sh`, plain `foo` and `a.b`, glob `scripts/*.sh`, placeholder `docs/<slug>.md` and `docs/{a,b}.md`.\n\n> **SUPERSEDED — was** `scripts/gone.mjs`\n> still `docs/old/dead.md`\n\n```\n`scripts/fenced.mjs`\n```";
        let (_tmp, dir) = fixture("real-area", body);
        assert!(hits(&dir, "dangling_code_path").is_empty());
    }

    #[test]
    fn dangling_code_path_judges_against_tracked_files_not_untracked_ones() {
        let (tmp, dir) = fixture("real-area", "See `scripts/here.sh`, `./scripts/here.sh` and `scripts/local.log`.");
        let git = |args: &[&str]| {
            let ok = std::process::Command::new("git")
                .arg("-C")
                .arg(tmp.path())
                .args(args)
                .status()
                .unwrap()
                .success();
            assert!(ok, "{args:?}");
        };
        git(&["init", "-q"]);
        git(&["add", "scripts/here.sh"]);
        std::fs::write(tmp.path().join("scripts").join("local.log"), "").unwrap();
        let got = hits(&dir, "dangling_code_path");
        assert_eq!(got.len(), 1, "{got:?}");
        assert!(got[0].contains("scripts/local.log"));
    }

    #[test]
    fn unknown_area_fires_on_a_slug_with_no_directory_and_stays_silent_on_a_real_one() {
        let (_tmp, bad) = fixture("real-area, fake-area", "Body.");
        let got = hits(&bad, "unknown_area");
        assert_eq!(got.len(), 1, "{got:?}");
        assert!(got[0].contains("fake-area"));
        let (_tmp2, good) = fixture("real-area", "Body.");
        assert!(hits(&good, "unknown_area").is_empty());
    }
}
