use super::util::{join_rel, read_json_if_exists, write_file_atomic};
use crate::jsjson;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

const PATH: &str = ".bee/cache/onboard-copy-journal.json";
const VERSION: u64 = 1;

#[derive(Default)]
pub(super) struct Journal {
    copies: Map<String, Value>,
}

fn path(repo_root: &Path) -> PathBuf {
    join_rel(repo_root, PATH)
}

impl Journal {
    pub(super) fn read(repo_root: &Path) -> Self {
        let copies = read_json_if_exists(&path(repo_root))
            .filter(|v| v["version"] == VERSION)
            .and_then(|v| v["copies"].as_object().cloned())
            .unwrap_or_default();
        Self { copies }
    }

    pub(super) fn holds_copy(&self, copy: &str) -> bool {
        self.copies.contains_key(copy)
    }

    pub(super) fn holds(&self, copy: &str, file: &str, hash: &str) -> bool {
        self.copies
            .get(copy)
            .and_then(|files| files.get(file))
            .and_then(Value::as_array)
            .is_some_and(|hashes| hashes.iter().any(|h| h == hash))
    }

    fn add(&mut self, copy: &str, files: &[(&str, &str)]) {
        let entry = self.copies.entry(copy).or_insert_with(|| json!({}));
        let Some(entry) = entry.as_object_mut() else {
            return;
        };
        for (file, hash) in files {
            let hashes = entry.entry(*file).or_insert_with(|| json!([]));
            if let Some(hashes) = hashes.as_array_mut()
                && !hashes.iter().any(|h| h == hash)
            {
                hashes.push(json!(hash));
            }
        }
    }

    fn store(&self, repo_root: &Path) -> std::io::Result<()> {
        let file = path(repo_root);
        if self.copies.is_empty() {
            return match std::fs::remove_file(file) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            };
        }
        let body = json!({"version": VERSION, "copies": self.copies});
        write_file_atomic(&file, format!("{}\n", jsjson::stringify_pretty(&body)).as_bytes())
    }
}

pub(super) fn announce(repo_root: &Path, copy: &str, files: &[(&str, &str)]) -> Result<(), String> {
    if files.is_empty() {
        return Ok(());
    }
    let mut journal = Journal::read(repo_root);
    journal.add(copy, files);
    journal
        .store(repo_root)
        .map_err(|e| format!("{PATH} cannot be written, so {copy} is not touched - {e}"))
}

pub(super) fn settle<'a>(repo_root: &Path, recorded: impl IntoIterator<Item = &'a String>) -> std::io::Result<()> {
    let mut journal = Journal::read(repo_root);
    let before = journal.copies.len();
    for copy in recorded {
        journal.copies.remove(copy);
    }
    if journal.copies.len() == before {
        return Ok(());
    }
    journal.store(repo_root)
}
