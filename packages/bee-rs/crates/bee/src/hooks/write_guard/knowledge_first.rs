use super::*;
use crate::hooks::adapter::HookContext;
use crate::verbs::knowledge::{
    bee_of, bundle_root, checkout_of, grade_files, join_rel, list_bundle_markdown, parse_frontmatter, read_file_lossy,
    Fm, Grade, CONFIRMED, MOVED, SUSPECT,
};
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const READ_VERBS: &[&str] = &["rg", "grep", "cat", "sed", "head", "tail", "fd", "find", "less", "bat"];
const SOURCE_EXTENSIONS: &[&str] = &[
    "rs", "mjs", "js", "ts", "tsx", "py", "go", "sh", "java", "kt", "swift", "rb", "c", "h", "cpp",
];
const NON_CODE_PREFIXES: &[&str] = &["docs/", ".bee/", "skills/"];
const CODE_PREFIXES: &[&str] = &["packages/", "src/"];
const PAGE_MAX: usize = 2;
const NAME_MAX: usize = 6;

pub(crate) fn session_key(payload: &Map<String, Value>) -> String {
    let sid = str_trim_nonempty(payload.get("session_id")).unwrap_or_else(|| "default".to_string());
    sid.chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect()
}

fn state_path(store_root: &Path, key: &str) -> PathBuf {
    store_root.join(".bee").join("cache").join(format!("knowledge-first-{key}.json"))
}

fn reminded_files(path: &Path) -> BTreeSet<String> {
    let parsed: Option<Value> = std::fs::read_to_string(path).ok().and_then(|text| serde_json::from_str(&text).ok());
    parsed
        .as_ref()
        .and_then(|v| v.get("files"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}

fn write_reminded(path: &Path, files: &BTreeSet<String>) -> bool {
    if let Some(dir) = path.parent()
        && std::fs::create_dir_all(dir).is_err() {
            return false;
        }
    std::fs::write(path, format!("{}\n", json!({ "files": files }))).is_ok()
}

fn is_subagent(payload: &Map<String, Value>) -> bool {
    str_trim_nonempty(payload.get("agent_id")).is_some()
        || str_trim_nonempty(payload.get("agent_type")).is_some()
}

fn relative_to_root(root: &str, raw: &str) -> Option<String> {
    let mut p = raw.replace('\\', "/");
    if p.starts_with('/') {
        let base = format!("{}/", root.replace('\\', "/").trim_end_matches('/'));
        p = p.strip_prefix(&base)?.to_string();
    }
    while let Some(rest) = p.strip_prefix("./") {
        p = rest.to_string();
    }
    Some(p)
}

fn is_code_path(root: &str, raw: &str) -> bool {
    let Some(rel) = relative_to_root(root, raw) else { return false };
    if rel.ends_with(".md") || NON_CODE_PREFIXES.iter().any(|p| rel.starts_with(p)) {
        return false;
    }
    if CODE_PREFIXES.iter().any(|p| rel.starts_with(p)) {
        return true;
    }
    let name = rel.rsplit('/').next().unwrap_or("");
    name.rsplit_once('.')
        .is_some_and(|(_, ext)| SOURCE_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()))
}

fn command_basename(token: &str) -> &str {
    token.rsplit(['/', '\\']).next().unwrap_or("")
}

fn source_file(checkout: &Path, raw: &str) -> Option<String> {
    let root = checkout.to_string_lossy();
    if !is_code_path(&root, raw) {
        return None;
    }
    relative_to_root(&root, raw).filter(|rel| checkout.join(rel).is_file())
}

fn bash_read_files(checkout: &Path, tokens: &[String]) -> BTreeSet<String> {
    let mut files = BTreeSet::new();
    let mut i = 0usize;
    while i < tokens.len() {
        if !READ_VERBS.contains(&command_basename(&tokens[i])) {
            i += 1;
            continue;
        }
        i += 1;
        while i < tokens.len() && !is_separator(&tokens[i]) && !tokens[i].starts_with('>') {
            if !tokens[i].starts_with('-') {
                files.extend(source_file(checkout, &tokens[i]));
            }
            i += 1;
        }
    }
    files
}

fn read_target(checkout: &Path, tool_name: &str, tool_input: &Map<String, Value>) -> Option<String> {
    match tool_name {
        "Read" => source_file(checkout, &str_trim_nonempty(tool_input.get("file_path"))?),
        "Bash" | "exec" => {
            let Some(Value::String(command)) = first_truthy(tool_input, &["command", "cmd"]) else { return None };
            let mut files = bash_read_files(checkout, &tokenize_deep(&fence_heredocs(command)).tokens);
            if files.len() != 1 {
                return None;
            }
            files.pop_first()
        }
        _ => None,
    }
}

fn pages_of(dir: &Path, file: &str) -> Vec<(usize, String, Map<String, Value>)> {
    let mut pages: Vec<(usize, String, Map<String, Value>)> = Vec::new();
    for rel in list_bundle_markdown(dir).unwrap_or_default() {
        if !rel.starts_with("areas/") && !rel.starts_with("patterns/") {
            continue;
        }
        let Ok(text) = read_file_lossy(&join_rel(dir, &rel)) else { continue };
        if !text.contains(file) {
            continue;
        }
        let Fm::Parsed { data, .. } = parse_frontmatter(&text) else { continue };
        let bee = bee_of(&data);
        let Some(anchors) = bee.get("anchors").and_then(Value::as_array) else { continue };
        if anchors.iter().filter_map(Value::as_str).any(|a| a.trim().trim_start_matches("./") == file) {
            pages.push((anchors.len(), rel, bee));
        }
    }
    pages.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    pages.truncate(PAGE_MAX);
    for (_, _, bee) in &mut pages {
        bee.insert("anchors".into(), json!([file]));
    }
    pages
}

fn page_line(file: &str, rel: &str, grade: &Grade) -> String {
    let name = file.rsplit('/').next().unwrap_or(file);
    let verified = grade.verified_at.as_deref().map_or("never verified".to_string(), |at| format!("verified {at}"));
    let state = match grade.grade {
        CONFIRMED => " The page is up to date for this file.".to_string(),
        SUSPECT => format!(
            " Since then it changed in: {}. Check these against the code; the rest of the page holds.",
            grade.changed.iter().flat_map(|c| &c.names).take(NAME_MAX).cloned().collect::<Vec<_>>().join(", ")
        ),
        MOVED => " Since then the file changed, but no name of the page did. Check the page against the code.".to_string(),
        _ => String::new(),
    };
    format!("bee: {name} is explained in docs/knowledge/{rel} ({verified}).{state}")
}

pub(crate) fn observe(
    ctx: &HookContext,
    root: &str,
    store_root: &Path,
    tool_name: &str,
    tool_input: &Map<String, Value>,
) -> Option<String> {
    if crate::hooks::herding_worker_marker_set() || is_subagent(&ctx.payload) {
        return None;
    }
    let dir = bundle_root(Path::new(root), None);
    let checkout = checkout_of(&dir)?;
    let file = read_target(checkout, tool_name, tool_input)?;
    let state = state_path(store_root, &session_key(&ctx.payload));
    let mut reminded = reminded_files(&state);
    if reminded.contains(&file) {
        return None;
    }
    let pages = pages_of(&dir, &file);
    if pages.is_empty() {
        return None;
    }
    let refs: Vec<(&str, &Map<String, Value>)> = pages.iter().map(|(_, rel, bee)| (rel.as_str(), bee)).collect();
    let graded = grade_files(checkout, &refs);
    let lines: Vec<String> = pages
        .iter()
        .filter_map(|(_, rel, _)| graded.get(rel).map(|grade| page_line(&file, rel, grade)))
        .collect();
    reminded.insert(file);
    write_reminded(&state, &reminded).then(|| lines.join("\n"))
}
