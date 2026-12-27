use super::super::packages;
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;
use std::time::{Duration, Instant};

const AREA_LIMIT: usize = 40;
const BYTE_LIMIT: usize = 16 * 1024;
const TIME_LIMIT: Duration = Duration::from_secs(2);
const MANIFEST_LIMIT: u64 = 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
pub(crate) struct Area {
    pub(crate) path: String,
    pub(crate) why: String,
}

#[derive(Debug, Default)]
pub(crate) struct Survey {
    pub(crate) areas: Vec<Area>,
    pub(crate) left_out: usize,
    pub(crate) files_read: usize,
}

impl Area {
    pub(crate) fn line(&self) -> String {
        format!("- `{}`: {}", self.path, self.why)
    }
}

fn clean(text: &str) -> String {
    text.chars().filter(|c| !c.is_control() && *c != '`').take(80).collect()
}

fn package_json(text: &str) -> Option<String> {
    let json: Value = serde_json::from_str(text).ok()?;
    let mut parts: Vec<String> = json["name"].as_str().map(|n| format!("package {}", clean(n))).into_iter().collect();
    let entries: Vec<String> = match &json["bin"] {
        Value::String(path) => vec![clean(path)],
        Value::Object(map) => map.keys().map(|k| clean(k)).collect(),
        _ => json["main"].as_str().map(clean).into_iter().collect(),
    };
    if !entries.is_empty() {
        parts.push(format!("entry {}", entries.into_iter().take(4).collect::<Vec<_>>().join(", ")));
    }
    (!parts.is_empty()).then(|| parts.join(", "))
}

fn cargo_toml(text: &str, dir: &str, files: &BTreeSet<String>) -> Option<String> {
    let mut table = "";
    let mut name = None;
    let mut bins = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            table = line.trim_matches(['[', ']']);
        } else if let Some((key, value)) = line.split_once('=')
            && key.trim() == "name"
        {
            let value = clean(value.trim().trim_matches(['"', '\'']));
            match table {
                "package" => name = Some(value),
                "bin" => bins.push(value),
                _ => {}
            }
        }
    }
    let mut parts: Vec<String> = name.map(|n| format!("crate {n}")).into_iter().collect();
    if bins.is_empty() && files.contains(&packages::join(dir, "src/main.rs")) {
        bins.push("src/main.rs".to_string());
    }
    if !bins.is_empty() {
        parts.push(format!("entry {}", bins.into_iter().take(4).collect::<Vec<_>>().join(", ")));
    }
    (!parts.is_empty()).then(|| parts.join(", "))
}

pub(crate) fn survey(root: &Path, files: &BTreeSet<String>) -> Survey {
    let start = Instant::now();
    let mut out = Survey::default();
    let mut bytes = 0;
    let mut manifests: Vec<&String> = files.iter().filter(|f| packages::is_manifest(f) && !f.starts_with(".bee/") && !f.starts_with("../")).collect();
    manifests.sort_by_key(|f| (f.matches('/').count(), (*f).clone()));
    for (index, file) in manifests.iter().enumerate() {
        if out.areas.len() == AREA_LIMIT || start.elapsed() >= TIME_LIMIT {
            out.left_out += manifests.len() - index;
            break;
        }
        let full = root.join(file);
        if !std::fs::symlink_metadata(&full).is_ok_and(|m| m.is_file() && m.len() <= MANIFEST_LIMIT) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&full) else { continue };
        out.files_read += 1;
        let dir = file.rsplit_once('/').map_or("", |(dir, _)| dir);
        let why = if file.ends_with("package.json") { package_json(&text) } else { cargo_toml(&text, dir, files) };
        let Some(why) = why else { continue };
        let area = Area { path: clean(if dir.is_empty() { "." } else { dir }), why };
        bytes += area.line().len() + 1;
        if bytes > BYTE_LIMIT {
            out.left_out += manifests.len() - index;
            break;
        }
        out.areas.push(area);
    }
    out
}
