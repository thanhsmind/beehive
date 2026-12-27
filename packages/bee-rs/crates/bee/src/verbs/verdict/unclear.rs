use super::fields as f;
use super::store;
use super::RUN_DIR;
use serde_json::{Map, Value};
use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

fn absent(e: &std::io::Error) -> bool {
    matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory)
}

fn unmarked(bytes: &[u8]) -> &[u8] {
    bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes)
}

pub(crate) fn value(bytes: &[u8]) -> serde_json::Result<Value> {
    serde_json::from_slice(unmarked(bytes))
}

pub(crate) fn rows(bytes: &[u8]) -> impl Iterator<Item = serde_json::Result<Value>> + '_ {
    unmarked(bytes).split(|b| *b == b'\n').filter(|row| !row.trim_ascii().is_empty()).map(serde_json::from_slice)
}

pub(crate) fn object(path: &Path) -> Result<Option<Map<String, Value>>, String> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if absent(&e) => return Ok(None),
        Err(e) => return Err(format!("cannot be read: {e}")),
    };
    let text = std::str::from_utf8(&bytes).map_err(|e| format!("is no text: {e}"))?;
    match value(text.as_bytes()) {
        Ok(Value::Object(map)) => Ok(Some(map)),
        Ok(_) => Err("is no JSON object".to_string()),
        Err(e) => Err(format!("is not JSON: {e}")),
    }
}

pub(crate) fn line(root: &Path, path: &Path, why: &str) -> String {
    let shown = crate::path_identity::strip_root_lexical(path, root).unwrap_or(path);
    format!("{} {why}; a person repairs or removes it", shown.display())
}

fn listed(root: &Path, dir: &Path, found: &mut BTreeSet<String>) -> Vec<PathBuf> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) => {
            if !absent(&e) {
                found.insert(line(root, dir, &format!("cannot be listed: {e}")));
            }
            return Vec::new();
        }
    };
    entries.flatten().map(|entry| entry.path()).collect()
}

pub(crate) fn live_workflow(root: &Path, feature: &str) -> Result<Option<Map<String, Value>>, String> {
    let mut unread = BTreeSet::new();
    for dir in listed(root, &root.join(".bee").join("runtime").join("workflows"), &mut unread) {
        let state = dir.join("state.json");
        match object(&state) {
            Ok(None) => {}
            Ok(Some(record)) => {
                let own = record.get("id").and_then(Value::as_str) == dir.file_name().and_then(|name| name.to_str());
                let named = record.get("feature").and_then(Value::as_str);
                if own && named == Some(feature) && record.get("status").and_then(Value::as_str) != Some("closed") {
                    return Ok(Some(record));
                }
                if !own && named.is_none_or(|other| other == feature) {
                    unread.insert(line(root, &state, "does not name its own workflow"));
                }
            }
            Err(why) => {
                unread.insert(line(root, &state, &why));
            }
        }
    }
    unread.pop_first().map_or(Ok(None), Err)
}

fn row_store(root: &Path, file: &str, found: &mut BTreeSet<String>) {
    let path = root.join(".bee").join(file);
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(e) => {
            if !absent(&e) {
                found.insert(line(root, &path, &format!("cannot be read: {e}")));
            }
            return;
        }
    };
    let whole = rows(&bytes).all(|row| row.is_ok_and(|row| row.is_object()));
    if !whole {
        found.insert(line(root, &path, "holds a line that cannot be read"));
    }
}

fn workflows(root: &Path, feature: Option<&str>, found: &mut BTreeSet<String>) {
    for dir in listed(root, &root.join(".bee").join("runtime").join("workflows"), found) {
        let state = dir.join("state.json");
        match object(&state) {
            Ok(None) => {}
            Ok(Some(record)) => {
                let own = record.get("id").and_then(Value::as_str) == dir.file_name().and_then(|name| name.to_str());
                let elsewhere = record.get("feature").and_then(Value::as_str).is_some_and(|other| Some(other) != feature);
                if !own && !elsewhere {
                    found.insert(line(root, &state, "does not name its own workflow"));
                }
            }
            Err(why) => {
                found.insert(line(root, &state, &why));
            }
        }
    }
}

fn records(root: &Path, commit: Option<&str>, found: &mut BTreeSet<String>) {
    for run in listed(root, &root.join(".bee").join(RUN_DIR), found) {
        let path = run.join("record.json");
        match object(&path) {
            Ok(None) => {}
            Ok(Some(record)) => {
                let elsewhere = record.get("commit").and_then(Value::as_str).is_some_and(|other| Some(other) != commit);
                if record.get(f::SCHEMA).and_then(Value::as_str) != Some(crate::verbs::verify::SCHEMA) && !elsewhere {
                    found.insert(line(root, &path, "is no record of a verify run"));
                }
            }
            Err(why) => {
                found.insert(line(root, &path, &why));
            }
        }
    }
}

pub(super) fn of<'a>(root: &Path, feature: Option<&str>, commit: Option<&str>, runs: impl Iterator<Item = &'a str>) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let bee = root.join(".bee");
    row_store(root, store::EVENT_FILE, &mut found);
    row_store(root, f::VERDICT_FILE, &mut found);
    let reviews = listed(root, &bee.join("reviews"), &mut found).into_iter().filter(|path| path.extension().is_some_and(|kind| kind == "json"));
    let runs = runs.map(|id| bee.join(RUN_DIR).join(id).join("run.json"));
    for path in reviews.chain(runs).chain([bee.join("state.json")]) {
        if let Err(why) = object(&path) {
            found.insert(line(root, &path, &why));
        }
    }
    workflows(root, feature, &mut found);
    records(root, commit, &mut found);
    found
}
