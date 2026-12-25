use crate::state::read_config_raw;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;

const VI_LABELS: [&str; 6] = [
    "**Là gì:**",
    "**Vì sao:**",
    "**Nguồn gốc:**",
    "**Chi phí và rủi ro:**",
    "**Anh cần làm:**",
    "**Chuẩn xong:**",
];
const EN_LABELS: [&str; 6] = [
    "**What:**",
    "**Why:**",
    "**Origin:**",
    "**Cost and risk:**",
    "**Your call:**",
    "**Done when:**",
];
const AUDIENCES: [&str; 2] = ["owner", "internal"];
const SIZES: [&str; 3] = ["S", "M", "L"];
const ASKS: [&str; 5] = ["build", "park", "drop", "answer", "test"];
const FILE_EXTENSIONS: [&str; 11] =
    [".rs", ".md", ".json", ".js", ".mjs", ".ts", ".py", ".sh", ".toml", ".yml", ".yaml"];
const MAX_TITLE: usize = 80;
const MIN_WORDS: usize = 120;
const MAX_WORDS: usize = 220;

pub(crate) fn brief_rel(id: &str) -> String {
    format!("docs/briefs/{id}.md")
}

pub(crate) fn brief_language(root: &Path) -> (String, Option<String>) {
    let config = read_config_raw(root);
    match config.get("brief").and_then(|b| b.get("language")) {
        None | Some(Value::Null) => ("vi".into(), None),
        Some(Value::String(s)) if s == "vi" || s == "en" => (s.clone(), None),
        Some(Value::String(s)) => ("vi".into(), Some(s.clone())),
        Some(other) => ("vi".into(), Some(other.to_string())),
    }
}

type Frontmatter<'a> = (Vec<(String, String)>, Vec<&'a str>, Vec<String>);

fn split_frontmatter(text: &str) -> Result<Frontmatter<'_>, String> {
    let lines: Vec<&str> = text.split('\n').collect();
    if lines.first() != Some(&"---") {
        return Err("the brief does not start with a --- frontmatter line".into());
    }
    let Some(close) = lines.iter().skip(1).position(|l| *l == "---").map(|p| p + 1) else {
        return Err("the frontmatter has no closing --- line".into());
    };
    let mut pairs = Vec::new();
    let mut defects = Vec::new();
    for line in &lines[1..close] {
        if line.trim().is_empty() {
            continue;
        }
        if line.starts_with(char::is_whitespace) {
            defects.push(format!("the frontmatter line \"{line}\" is indented; nested keys are not allowed"));
            continue;
        }
        match line.split_once(':') {
            Some((key, value)) if !key.trim().is_empty() => {
                pairs.push((key.trim().to_string(), value.trim().to_string()))
            }
            _ => defects.push(format!("the frontmatter line \"{line}\" is not a key: value pair")),
        }
    }
    Ok((pairs, lines[close + 1..].to_vec(), defects))
}

fn frontmatter_title(text: &str) -> Option<String> {
    let text = text.replace("\r\n", "\n");
    let (pairs, _, _) = split_frontmatter(&text).ok()?;
    pairs.into_iter().find(|(k, _)| k == "title").map(|(_, v)| v).filter(|v| !v.is_empty())
}

fn check_enum(pairs: &[(String, String)], key: &str, allowed: &[&str], defects: &mut Vec<String>) {
    match pairs.iter().find(|(k, _)| k == key) {
        None => defects.push(format!("the frontmatter has no {key} key")),
        Some((_, v)) if !allowed.contains(&v.as_str()) => {
            defects.push(format!("{key} is \"{v}\"; it must be one of {}", allowed.join("|")))
        }
        _ => {}
    }
}

fn forbidden_tokens(body: &str, defects: &mut Vec<String>) {
    for token in body.split_whitespace() {
        if token.contains('`') {
            defects.push(format!("the body holds a backtick (code): {token}"));
        }
        let bytes = token.as_bytes();
        if bytes.iter().enumerate().any(|(i, b)| {
            *b == b'(' && i > 0 && (bytes[i - 1].is_ascii_alphabetic() || bytes[i - 1] == b'_')
        }) {
            defects.push(format!("the body holds a function call shape: {token}"));
        }
        let stripped = token.trim_matches(|c: char| "()[]{},.;:!?\"'".contains(c));
        if has_pbi_id(stripped) {
            defects.push(format!("the body names a backlog id: {stripped}"));
        }
        if stripped.contains('/') {
            defects.push(format!("the body holds a file path: {stripped}"));
        }
        let lower = stripped.to_ascii_lowercase();
        if FILE_EXTENSIONS.iter().any(|ext| lower.ends_with(ext)) {
            defects.push(format!("the body names a file: {stripped}"));
        }
    }
}

fn has_pbi_id(token: &str) -> bool {
    let b = token.as_bytes();
    (0..b.len()).any(|i| {
        b[i..].starts_with(b"p-")
            && (i == 0 || !b[i - 1].is_ascii_alphanumeric())
            && b.len() >= i + 10
            && b[i + 2..i + 10].iter().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(c))
    })
}

pub(crate) fn validate_brief(text: &str, language: &str) -> Vec<String> {
    let text = text.replace("\r\n", "\n");
    let (pairs, body, mut defects) = match split_frontmatter(&text) {
        Ok(parts) => parts,
        Err(defect) => return vec![defect],
    };
    match pairs.iter().find(|(k, _)| k == "title") {
        None => defects.push("the frontmatter has no title key".into()),
        Some((_, t)) if t.is_empty() => defects.push("title is empty".into()),
        Some((_, t)) if t.chars().count() > MAX_TITLE => defects.push(format!(
            "title is {} characters, over the {MAX_TITLE}-character limit",
            t.chars().count()
        )),
        _ => {}
    }
    check_enum(&pairs, "audience", &AUDIENCES, &mut defects);
    check_enum(&pairs, "size", &SIZES, &mut defects);
    check_enum(&pairs, "ask", &ASKS, &mut defects);

    let labels = if language == "en" { EN_LABELS } else { VI_LABELS };
    let mut found: Vec<(usize, usize)> = Vec::new();
    for (n, line) in body.iter().enumerate() {
        if !line.starts_with("**") {
            continue;
        }
        match labels.iter().position(|l| line.starts_with(l)) {
            Some(k) => found.push((n, k)),
            None => defects.push(format!("the line \"{line}\" starts with ** but is not one of the six labels")),
        }
    }
    let mut labels_sound = true;
    for (k, label) in labels.iter().enumerate() {
        match found.iter().filter(|(_, f)| *f == k).count() {
            0 => {
                defects.push(format!("the label {label} is missing"));
                labels_sound = false;
            }
            1 => {}
            c => {
                defects.push(format!("the label {label} starts {c} lines; it must start exactly one"));
                labels_sound = false;
            }
        }
    }
    if labels_sound && found.windows(2).any(|w| w[0].1 > w[1].1) {
        defects.push(format!("the labels are out of order; the order is {}", labels.join(" ")));
        labels_sound = false;
    }
    match body.iter().find(|l| !l.trim().is_empty()) {
        Some(first) if first.starts_with(labels[0]) => {}
        _ => defects.push(format!("the body does not open with the label {}", labels[0])),
    }
    if labels_sound {
        for (i, (line, k)) in found.iter().enumerate() {
            let end = found.get(i + 1).map_or(body.len(), |(n, _)| *n);
            let rest = &body[line + 1..end];
            let head = &body[*line][labels[*k].len()..];
            if head.trim().is_empty() && rest.iter().all(|l| l.trim().is_empty()) {
                defects.push(format!("the {} section is empty", labels[*k]));
            }
            if *k == labels.len() - 1 {
                let bullets = rest.iter().filter(|l| l.starts_with("- ")).count();
                if !(2..=4).contains(&bullets) {
                    defects.push(format!(
                        "the {} section holds {bullets} bullet line(s); it needs 2 to 4",
                        labels[*k]
                    ));
                }
            }
        }
    }

    let body_text = body.join("\n");
    let words =
        body_text.split_whitespace().filter(|t| t.chars().any(char::is_alphanumeric)).count();
    if !(MIN_WORDS..=MAX_WORDS).contains(&words) {
        defects.push(format!("the body has {words} words; it needs {MIN_WORDS} to {MAX_WORDS}"));
    }
    forbidden_tokens(&body_text, &mut defects);

    let mut seen = std::collections::HashSet::new();
    defects.retain(|d| seen.insert(d.clone()));
    defects
}

pub(crate) enum BriefStatus {
    Ok,
    Missing,
    Malformed(Vec<String>),
}

impl BriefStatus {
    pub(crate) fn word(&self) -> &'static str {
        match self {
            BriefStatus::Ok => "ok",
            BriefStatus::Missing => "missing",
            BriefStatus::Malformed(_) => "malformed",
        }
    }

    pub(crate) fn mark(&self) -> &'static str {
        match self {
            BriefStatus::Ok => "ok",
            BriefStatus::Missing => "MISSING",
            BriefStatus::Malformed(_) => "MALFORMED",
        }
    }

    pub(crate) fn defects(&self) -> &[String] {
        match self {
            BriefStatus::Malformed(d) => d,
            _ => &[],
        }
    }
}

pub(crate) fn brief_status(root: &Path, id: &str) -> BriefStatus {
    let Ok(bytes) = std::fs::read(root.join(brief_rel(id))) else {
        return BriefStatus::Missing;
    };
    let Ok(text) = String::from_utf8(bytes) else {
        return BriefStatus::Malformed(vec!["the brief is not UTF-8 text".into()]);
    };
    let defects = validate_brief(&text, &brief_language(root).0);
    if defects.is_empty() {
        BriefStatus::Ok
    } else {
        BriefStatus::Malformed(defects)
    }
}

fn read_record(path: &Path) -> Option<(String, String)> {
    let value: Value = serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
    let feature = value.get("feature")?.as_str()?.to_string();
    let phase = value.get("phase").and_then(Value::as_str).unwrap_or("").to_string();
    (!feature.is_empty()).then_some((feature, phase))
}

fn active_features(root: &Path) -> BTreeMap<String, String> {
    let bee = root.join(".bee");
    let mut records: Vec<(String, String)> = read_record(&bee.join("state.json")).into_iter().collect();
    if let Ok(entries) = std::fs::read_dir(bee.join("lanes")) {
        let mut paths: Vec<_> = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "json"))
            .collect();
        paths.sort();
        records.extend(paths.iter().filter_map(|p| read_record(p)));
    }
    let mut active = BTreeMap::new();
    for (feature, phase) in records {
        if phase != "idle" && phase != "compounding-complete" {
            active.entry(feature).or_insert(phase);
        }
    }
    active
}

fn brief_value(id: &str, status: &BriefStatus) -> Value {
    json!({"status": status.word(), "path": brief_rel(id), "defects": status.defects()})
}

pub(crate) fn owner_view(store_root: &Path, docs_root: &Path) -> Value {
    let (language, unknown) = brief_language(docs_root);
    let features = active_features(store_root);
    let pbis = super::backlog::fold_pbi_records(store_root).unwrap_or_default();
    let field = |p: &Value, k: &str| p.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let folds_into = |p: &Value| {
        field(p, "status") == "in-flight" && features.contains_key(&field(p, "feature"))
    };
    let mut items = Vec::new();
    let mut problems = 0usize;
    for (slug, phase) in &features {
        let status = brief_status(docs_root, slug);
        let title = match status {
            BriefStatus::Ok => std::fs::read_to_string(docs_root.join(brief_rel(slug)))
                .ok()
                .and_then(|t| frontmatter_title(&t))
                .unwrap_or_else(|| slug.clone()),
            _ => slug.clone(),
        };
        let folded: Vec<Value> = pbis
            .iter()
            .filter(|p| folds_into(p) && field(p, "feature") == *slug)
            .map(|p| json!({"id": field(p, "id"), "title": field(p, "title")}))
            .collect();
        problems += usize::from(!matches!(status, BriefStatus::Ok));
        items.push(json!({
            "kind": "feature",
            "id": slug,
            "title": title,
            "status": phase,
            "brief": brief_value(slug, &status),
            "folded": folded,
        }));
    }
    for p in &pbis {
        let status_word = field(p, "status");
        if !(status_word == "proposed" || status_word == "in-flight") || folds_into(p) {
            continue;
        }
        let id = field(p, "id");
        let status = brief_status(docs_root, &id);
        problems += usize::from(!matches!(status, BriefStatus::Ok));
        items.push(json!({
            "kind": "pbi",
            "id": id,
            "title": field(p, "title"),
            "status": status_word,
            "brief": brief_value(&id, &status),
        }));
    }
    json!({"language": language, "unknown_language": unknown, "items": items, "problems": problems})
}
