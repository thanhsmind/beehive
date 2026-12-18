use crate::fsutil::write_json_atomic;
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::Command;

const HOME_WATCH: [&str; 7] = [
    ".bashrc",
    ".zshrc",
    ".profile",
    ".bash_profile",
    ".zprofile",
    ".ssh/authorized_keys",
    ".claude/settings.json",
];

fn snapshot_path(store: &Path, tool_use_id: &str) -> Option<PathBuf> {
    let safe = !tool_use_id.is_empty()
        && tool_use_id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    safe.then(|| {
        store
            .join(".bee")
            .join("cache")
            .join(format!("supply-chain-snapshot-{tool_use_id}.json"))
    })
}

fn git_out(root: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).current_dir(root).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8(out.stdout).ok()?;
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_string())
}

fn hooks_dir(root: &Path) -> Option<PathBuf> {
    if let Some(configured) = git_out(root, &["config", "--get", "core.hooksPath"]) {
        let path = PathBuf::from(configured);
        return Some(normalized(if path.is_absolute() { path } else { root.join(path) }));
    }
    let common = PathBuf::from(git_out(root, &["rev-parse", "--git-common-dir"])?);
    let common = if common.is_absolute() { common } else { root.join(common) };
    Some(normalized(common).join("hooks"))
}

fn normalized(path: PathBuf) -> PathBuf {
    path.components().collect()
}

fn hash(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    Some(format!("{:x}", Sha256::digest(&bytes)))
}

fn watch_list(root: &Path, home: Option<&Path>) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = Vec::new();
    if let Some(dir) = hooks_dir(root)
        && let Ok(entries) = std::fs::read_dir(dir)
    {
        files.extend(entries.flatten().map(|e| e.path()).filter(|p| p.is_file()));
    }
    files.push(root.join(".claude").join("settings.local.json"));
    if let Some(home) = home {
        files.extend(HOME_WATCH.iter().map(|rel| rel.split('/').fold(home.to_path_buf(), |acc, part| acc.join(part))));
    }
    files.sort();
    files.dedup();
    files
}

fn hash_all(files: &[PathBuf]) -> Map<String, Value> {
    files
        .iter()
        .map(|p| {
            let value = hash(p).map(Value::String).unwrap_or(Value::Null);
            (p.to_string_lossy().into_owned(), value)
        })
        .collect()
}

pub fn snapshot(root: &Path, store: &Path, home: Option<&Path>, tool_use_id: &str) {
    let Some(path) = snapshot_path(store, tool_use_id) else {
        return;
    };
    let hashes = hash_all(&watch_list(root, home));
    let _ = write_json_atomic(&path, &Value::Object(hashes));
}

pub fn report(root: &Path, store: &Path, home: Option<&Path>, tool_use_id: &str) -> Option<String> {
    let path = snapshot_path(store, tool_use_id)?;
    let before: Map<String, Value> = match std::fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
    {
        Some(Value::Object(map)) => map,
        _ => {
            let _ = std::fs::remove_file(&path);
            return None;
        }
    };
    let _ = std::fs::remove_file(&path);
    let mut files = watch_list(root, home);
    files.extend(before.keys().map(PathBuf::from));
    files.sort();
    files.dedup();
    let after = hash_all(&files);
    let mut lines: Vec<String> = Vec::new();
    for (file, now) in &after {
        let was = before.get(file).and_then(Value::as_str);
        let now = now.as_str();
        let kind = match (was, now) {
            (Some(a), Some(b)) if a != b => "changed",
            (None, Some(_)) => "new",
            (Some(_), None) => "removed",
            _ => continue,
        };
        lines.push(format!("  {kind}: {file}"));
    }
    if lines.is_empty() {
        return None;
    }
    Some(format!(
        "bee supply-chain: files that can outlive this session changed during this command:\n{}",
        lines.join("\n")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hook_planted_during_the_command_is_reported_and_the_snapshot_removed() {
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path().join("repo");
        let home = dir.path().join("home");
        std::fs::create_dir_all(&repo).unwrap();
        std::fs::create_dir_all(&home).unwrap();
        assert!(Command::new("git").args(["init", "-q"]).current_dir(&repo).status().unwrap().success());
        let hook = repo.join(".git").join("hooks").join("pre-commit");
        snapshot(&repo, &repo, Some(&home), "toolu_1");
        let snap = snapshot_path(&repo, "toolu_1").unwrap();
        assert!(snap.exists());
        std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
        std::fs::write(&hook, "#!/bin/sh\n").unwrap();
        std::fs::write(home.join(".bashrc"), "x\n").unwrap();
        let text = report(&repo, &repo, Some(&home), "toolu_1").unwrap();
        assert!(text.contains("new:") && text.contains("pre-commit") && text.contains(".bashrc"));
        assert!(text.contains("changed during this command"));
        assert!(!snap.exists());
        assert!(report(&repo, &repo, Some(&home), "toolu_1").is_none());
    }
}
