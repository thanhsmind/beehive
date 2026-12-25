use crate::comments;
use crate::fsutil::{self, ReadJson};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

pub(crate) const REMEDY: &str = "bee dev comment-baseline --write lowers a count, never raises \
                                 one. A count that rose from a merge is fixed by deleting the \
                                 merged comment lines.";

pub(crate) type Counts = BTreeMap<String, usize>;

pub(crate) struct Report {
    pub(crate) lines: Vec<String>,
    pub(crate) failed: bool,
}

pub(crate) fn baseline_path(root: &Path) -> PathBuf {
    root.join(".bee").join("comment-baseline.json")
}

pub(crate) fn load_baseline(root: &Path) -> Counts {
    let mut out = Counts::new();
    let ReadJson::Parsed(value) = fsutil::read_json(&baseline_path(root)) else {
        return out;
    };
    let Some(files) = value.get("files").and_then(Value::as_object) else {
        return out;
    };
    for (rel, count) in files {
        if let Some(number) = count.as_u64() {
            out.insert(rel.clone(), number as usize);
        }
    }
    out
}

pub(crate) fn write_baseline(root: &Path, baseline: &Counts) -> std::io::Result<()> {
    let mut files = Map::new();
    for (rel, count) in baseline {
        files.insert(rel.clone(), Value::from(*count as u64));
    }
    let mut doc = Map::new();
    doc.insert("files".to_string(), Value::Object(files));
    fsutil::write_json_atomic(&baseline_path(root), &Value::Object(doc))
}

pub(crate) fn current_counts(root: &Path) -> Counts {
    let mut out = Counts::new();
    for (rel, lang) in comments::walk_code_files(root) {
        let Ok(text) = std::fs::read_to_string(root.join(&rel)) else {
            continue;
        };
        out.insert(rel, comments::count_comment_lines(lang, &text));
    }
    out
}

pub(crate) fn over_baseline(counts: &Counts, baseline: &Counts) -> Vec<String> {
    let mut out = Vec::new();
    for (rel, count) in counts {
        let base = baseline.get(rel).copied().unwrap_or(0);
        if *count > base {
            out.push(format!("{rel}: {count} comment line(s), baseline {base}"));
        }
    }
    out
}

struct Live {
    counts: Counts,
    branches: Vec<String>,
    gap: Option<String>,
}

fn git(root: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git").arg("-C").arg(root).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout).ok()
}

fn unmerged_branches(root: &Path) -> Option<Vec<String>> {
    let current = git(root, &["rev-parse", "--abbrev-ref", "HEAD"])?.trim().to_string();
    let listed = git(root, &["branch", "--no-merged", "main", "--format=%(refname:short)"])?;
    Some(
        listed
            .lines()
            .map(str::trim)
            .filter(|branch| branch.starts_with("wt/") && *branch != current)
            .map(str::to_string)
            .collect(),
    )
}

fn branch_counts(root: &Path, branch: &str) -> Option<Counts> {
    let listing = git(root, &["ls-tree", "-r", "--name-only", branch])?;
    let mut out = Counts::new();
    for rel in listing.lines() {
        let rel = rel.trim();
        if rel.is_empty() || !comments::under_code_root(rel) {
            continue;
        }
        let by_name = comments::code_lang(rel, "");
        let name = rel.rsplit('/').next().unwrap_or(rel);
        if by_name.is_none() && name.contains('.') {
            continue;
        }
        let text = git(root, &["show", &format!("{branch}:{rel}")])?;
        let lang = match by_name {
            Some(lang) => lang,
            None => match comments::code_lang(rel, text.lines().next().unwrap_or("")) {
                Some(lang) => lang,
                None => continue,
            },
        };
        out.insert(rel.to_string(), comments::count_comment_lines(lang, &text));
    }
    Some(out)
}

fn live_counts(root: &Path) -> Live {
    let tree = current_counts(root);
    let Some(branches) = unmerged_branches(root) else {
        return Live {
            counts: tree,
            branches: Vec::new(),
            gap: Some("git could not list the unmerged branches".to_string()),
        };
    };
    let mut counts = tree.clone();
    for branch in &branches {
        let Some(other) = branch_counts(root, branch) else {
            return Live {
                counts: tree,
                branches: Vec::new(),
                gap: Some(format!("branch {branch} could not be read")),
            };
        };
        for (rel, count) in other {
            let slot = counts.entry(rel).or_insert(0);
            if count > *slot {
                *slot = count;
            }
        }
    }
    Live { counts, branches, gap: None }
}

pub(crate) fn check(root: &Path) -> Report {
    let counts = current_counts(root);
    let baseline = load_baseline(root);
    let mut lines = over_baseline(&counts, &baseline);
    if lines.is_empty() {
        let total = counts.len();
        return Report {
            lines: vec![format!("comment-baseline --check: {total} file(s) at or below baseline")],
            failed: false,
        };
    }
    lines.push(REMEDY.to_string());
    Report { lines, failed: true }
}

pub(crate) fn write(root: &Path) -> Report {
    let seeding = !baseline_path(root).is_file();
    let baseline = load_baseline(root);
    let live = live_counts(root);
    if !seeding {
        let mut lines = over_baseline(&live.counts, &baseline);
        if !lines.is_empty() {
            lines.push(REMEDY.to_string());
            return Report { lines, failed: true };
        }
    }
    if let Err(error) = write_baseline(root, &live.counts) {
        let path = baseline_path(root).display().to_string();
        return Report {
            lines: vec![format!("comment-baseline --write: could not write {path}: {error}")],
            failed: true,
        };
    }
    let total = live.counts.len();
    let mut lines = Vec::new();
    if seeding {
        match &live.gap {
            Some(gap) => lines.push(format!(
                "comment-baseline --write: seeded {total} file(s) from the working tree only — \
                 {gap}"
            )),
            None => {
                let count = live.branches.len();
                let names = if live.branches.is_empty() {
                    "none".to_string()
                } else {
                    live.branches.join(", ")
                };
                lines.push(format!(
                    "comment-baseline --write: seeded {total} file(s) from main plus {count} \
                     unmerged branch(es) ({names})"
                ));
            }
        }
        return Report { lines, failed: false };
    }
    let mut lowered = 0usize;
    let mut dropped = 0usize;
    for (rel, base) in &baseline {
        match live.counts.get(rel) {
            Some(count) if count < base => lowered += 1,
            Some(_) => {}
            None => dropped += 1,
        }
    }
    lines.push(format!(
        "comment-baseline --write: {total} file(s) recorded, {lowered} lowered, {dropped} dropped"
    ));
    if let Some(gap) = &live.gap {
        lines.push(format!(
            "comment-baseline --write: the unmerged branches were not folded in — {gap}"
        ));
    }
    Report { lines, failed: false }
}

pub(super) fn run(args: &[&str]) -> Option<ExitCode> {
    let root = super::bee_source_root()?;
    let flags: Vec<&str> =
        ["--check", "--write"].into_iter().filter(|flag| args.contains(flag)).collect();
    if flags.len() != 1 {
        eprintln!("usage: bee dev comment-baseline (--check | --write)");
        return Some(ExitCode::FAILURE);
    }
    let report = if flags[0] == "--check" { check(&root) } else { write(&root) };
    for line in &report.lines {
        if report.failed {
            eprintln!("{line}");
        } else {
            println!("{line}");
        }
    }
    Some(if report.failed { ExitCode::FAILURE } else { ExitCode::SUCCESS })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_code_file_is_at_or_below_its_comment_baseline() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).ancestors().nth(4).unwrap().to_path_buf();
        let counts = current_counts(&root);
        assert!(
            !counts.is_empty(),
            "the comment ratchet walked {} and found no code file — the repo root moved and this \
             test is now vacuous",
            root.display()
        );
        let over = over_baseline(&counts, &load_baseline(&root));
        assert!(over.is_empty(), "{}\n{REMEDY}", over.join("\n"));
    }
}
