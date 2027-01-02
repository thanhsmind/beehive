use super::rigor_floor::{feature_lanes, rigor_floor_hits, rigor_lane_rank, route_flags};
use crate::hooks::write_guard::{glob_match, glob_tokens};
use crate::verbs::state_group::HARD_GATE_ROUTE_FLAGS;
use crate::verbs::test_impact::{changed_files, changed_line_counts, commit_line_counts, LineCount};
use crate::verbs::worktree::run_git;
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};
use std::path::Path;

pub(crate) const CHECK_RULE_KEY: &str = "check_rule";
pub(crate) const CHECK_RULE: u64 = 1;
pub(crate) const SMALL_DIFF_LINES: u64 = 30;

const PROTECTED_WORDS: [&str; 34] = [
    "hook", "guard", "gate", "proof", "verdict", "permission", "auth", "authn", "authz", "authentication",
    "authorization", "security", "secret", "credential", "password", "crypto", "acl", "rbac", "policy", "sandbox",
    "lock", "lease", "store", "storage", "database", "db", "sql", "schema", "migration", "migrate", "backup",
    "release", "publish", "deploy",
];

const HARNESS_GLOBS: [&str; 14] = [
    ".bee/config.json",
    ".bee/verify/**",
    ".githooks/**",
    ".husky/**",
    ".claude/settings*.json",
    ".codex/config.toml",
    ".github/workflows/**",
    "packages/bee-rs/crates/bee/src/verbs/cells/**",
    "packages/bee-rs/crates/bee/src/verbs/state_group/**",
    "packages/bee-rs/crates/bee/src/verbs/worktree/**",
    "packages/bee-rs/crates/bee/src/verbs/drivers/**",
    "packages/bee-rs/crates/bee/src/hooks/**",
    "packages/bee-rs/crates/bee/src/herding/**",
    "packages/bee/**",
];

fn path_words(path: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let chars: Vec<char> = path.chars().collect();
    for (i, c) in chars.iter().copied().enumerate() {
        let camel = c.is_uppercase()
            && i > 0
            && (chars[i - 1].is_lowercase()
                || chars[i - 1].is_ascii_digit()
                || (chars[i - 1].is_uppercase() && chars.get(i + 1).is_some_and(|n| n.is_lowercase())));
        let separator = !c.is_alphanumeric();
        if (camel || separator) && !word.is_empty() {
            words.push(std::mem::take(&mut word));
        }
        if !separator {
            word.extend(c.to_lowercase());
        }
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
}

fn protected_word(word: &str) -> bool {
    PROTECTED_WORDS.iter().any(|listed| {
        word.strip_prefix(listed).is_some_and(|rest| matches!(rest, "" | "s" | "es"))
            || listed.strip_suffix('y').is_some_and(|stem| word.strip_prefix(stem) == Some("ies"))
    })
}

pub(crate) fn docs_page(path: &str) -> bool {
    let path = super::normalize_cell_path(path);
    path.starts_with("docs/")
        && path.ends_with(".md")
        && !path.contains(['*', '?', '['])
        && !path.split('/').any(|part| part == "..")
}

fn docs_glob(path: &str) -> bool {
    path.starts_with("docs/") && path.contains(['*', '?', '['])
}

fn pages_only(files: &[String]) -> bool {
    !files.is_empty() && files.iter().all(|file| docs_page(file))
}

pub(crate) fn protected_path(path: &str) -> bool {
    let path = super::normalize_cell_path(path);
    if docs_page(&path) {
        return false;
    }
    let chars: Vec<char> = path.chars().collect();
    HARNESS_GLOBS
        .iter()
        .any(|glob| glob_match(&glob_tokens(glob), &chars))
        || path_words(&path).iter().any(|word| protected_word(word))
}

pub(crate) fn risky_path(root: &Path, files: &[String]) -> Option<String> {
    files
        .iter()
        .find(|file| protected_path(file))
        .cloned()
        .or_else(|| rigor_floor_hits(root, files).into_iter().find(|hit| hit.min_lane == "high-risk").map(|hit| hit.path))
}

pub(crate) fn high_risk_work(root: &Path, feature: &str, cell: &Value, files: &[String]) -> bool {
    let lanes = feature_lanes(root, feature);
    let own = cell.get("lane").and_then(Value::as_str).unwrap_or("");
    let unknown_or_high = |lane: &str| lane == "high-risk" || rigor_lane_rank(lane).is_none();
    lanes.is_empty()
        || unknown_or_high(own)
        || lanes.iter().any(|lane| unknown_or_high(lane))
        || route_flags(root, feature)
            .is_none_or(|flags| flags.iter().any(|f| HARD_GATE_ROUTE_FLAGS.contains(&f.as_str())))
        || !rigor_floor_hits(root, files).is_empty()
}

pub(crate) fn counted_path(path: &str) -> bool {
    let bookkeeping = path.starts_with(".bee/") && path != ".bee/config.json" && !path.starts_with(".bee/verify/");
    !path.is_empty() && !bookkeeping && !path.starts_with("docs/history/")
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Why {
    Lane(String),
    HardFlag(String),
    NoRoute,
    RouteFlag(String),
    Protected(String),
    Diff(String),
    LargeDiff(u64),
    NoMergeDoor,
}

impl Why {
    pub(crate) fn decided_by_the_diff(&self) -> bool {
        matches!(self, Why::Diff(_) | Why::LargeDiff(_) | Why::NoMergeDoor)
    }

    pub(crate) fn text(&self) -> String {
        match self {
            Why::Lane(lane) => format!("the lane of the cell or of the feature is {lane}"),
            Why::HardFlag(flag) => format!("the route carries the hard-gate flag {flag}"),
            Why::NoRoute => "the feature has no readable route".to_string(),
            Why::RouteFlag(flag) => format!("the route carries the flag {flag}"),
            Why::Protected(path) => format!("it changes the protected path {path}"),
            Why::Diff(cause) => format!("low risk is not proven: {cause}"),
            Why::LargeDiff(lines) => {
                format!("the final diff has {lines} changed lines, and a small diff has under {SMALL_DIFF_LINES}")
            }
            Why::NoMergeDoor => "the merge door holds no test record for it".to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Facts {
    pub(crate) lane: String,
    pub(crate) feature_lanes: Vec<String>,
    pub(crate) route_flags: Option<Vec<String>>,
    pub(crate) own_files: Vec<String>,
    pub(crate) protected: Option<String>,
    pub(crate) lines: Result<u64, String>,
    pub(crate) unreadable: Option<String>,
    pub(crate) merge_door: bool,
}

pub(crate) fn decide(facts: &Facts) -> Option<Why> {
    if facts.own_files.is_empty() && facts.unreadable.is_none() {
        return None;
    }
    if facts.feature_lanes.is_empty() {
        return Some(Why::Lane("missing".to_string()));
    }
    let lanes = || std::iter::once(&facts.lane).chain(&facts.feature_lanes).map(String::as_str);
    if let Some(lane) = lanes().find(|lane| *lane == "high-risk" || rigor_lane_rank(lane).is_none()) {
        return Some(Why::Lane(if lane.is_empty() { "missing".to_string() } else { lane.to_string() }));
    }
    let flags = facts.route_flags.as_deref().unwrap_or_default();
    if let Some(flag) = flags.iter().find(|flag| HARD_GATE_ROUTE_FLAGS.contains(&flag.as_str())) {
        return Some(Why::HardFlag(flag.clone()));
    }
    let standard = lanes().any(|lane| lane == "standard");
    let pages = pages_only(&facts.own_files);
    if standard {
        match &facts.route_flags {
            None => return Some(Why::NoRoute),
            Some(flags) => {
                if let Some(flag) = flags.first().filter(|_| !pages) {
                    return Some(Why::RouteFlag(flag.clone()));
                }
            }
        }
    }
    if let Some(path) = &facts.protected {
        return Some(Why::Protected(path.clone()));
    }
    if let Some(cause) = &facts.unreadable {
        return Some(Why::Diff(cause.clone()));
    }
    if standard {
        match &facts.lines {
            Err(cause) => return Some(Why::Diff(cause.clone())),
            Ok(lines) if *lines >= SMALL_DIFF_LINES => return Some(Why::LargeDiff(*lines)),
            Ok(_) => {}
        }
    }
    let code = !facts.own_files.iter().all(|file| super::proof::is_docs_path(file));
    (((standard && !pages) || code) && !facts.merge_door).then_some(Why::NoMergeDoor)
}

pub(crate) struct Evidence {
    feature_lanes: Vec<String>,
    route_flags: Option<Vec<String>>,
    worktree: Option<Result<Vec<LineCount>, String>>,
    commits: Result<HashMap<String, Vec<String>>, String>,
    root: std::path::PathBuf,
}

fn worktree_diff(root: &Path, worktree: &Path) -> Result<Vec<LineCount>, String> {
    let head = run_git(root, &["rev-parse", "HEAD"]);
    let head = head
        .stdout
        .as_deref()
        .filter(|_| head.status == Some(0))
        .map(str::trim)
        .ok_or("the HEAD of the main checkout cannot be read")?;
    let change = changed_files(worktree, head, true)?;
    changed_line_counts(worktree, &change.base)
}

fn trailer_commits(roots: &[&Path]) -> Result<HashMap<String, Vec<String>>, String> {
    let mut found: HashMap<String, Vec<String>> = HashMap::new();
    for root in roots {
        let out = run_git(root, &["log", "--grep=^cell: ", "--format=%H%n%B%x00"]);
        if out.status != Some(0) {
            return Err("the commit history cannot be read".to_string());
        }
        for record in out.stdout.unwrap_or_default().split('\u{0}') {
            let Some((sha, body)) = record.trim_start().split_once('\n') else { continue };
            for id in body.lines().filter_map(|line| line.trim().strip_prefix("cell: ")) {
                let shas = found.entry(id.to_string()).or_default();
                if !shas.iter().any(|known| known == sha) {
                    shas.push(sha.to_string());
                }
            }
        }
    }
    Ok(found)
}

pub(crate) fn collect_evidence(root: &Path, feature: &str, worktree: Option<&Path>) -> Evidence {
    let roots: Vec<&Path> = std::iter::once(root).chain(worktree).collect();
    Evidence {
        feature_lanes: feature_lanes(root, feature),
        route_flags: route_flags(root, feature),
        worktree: worktree.map(|worktree| worktree_diff(root, worktree)),
        commits: trailer_commits(&roots),
        root: root.to_path_buf(),
    }
}

fn strings(value: Option<&Value>) -> impl Iterator<Item = &str> {
    value.and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str)
}

impl Evidence {
    fn committed(&self, id: &str) -> Result<Vec<LineCount>, String> {
        let commits = self.commits.as_ref().map_err(String::clone)?;
        let mut counts = Vec::new();
        for sha in commits.get(id).into_iter().flatten() {
            counts.extend(commit_line_counts(&self.root, sha)?);
        }
        Ok(counts)
    }

    fn cell_changes(&self, cell: &Value, committed: &[LineCount], declared: bool) -> Vec<String> {
        let declared = declared.then(|| strings(cell.get("files"))).into_iter().flatten();
        let files: BTreeSet<String> = declared
            .chain(strings(cell.get("trace").and_then(|t| t.get("files_changed"))))
            .chain(committed.iter().map(|count| count.path.as_str()))
            .map(super::normalize_cell_path)
            .filter(|file| counted_path(file))
            .collect();
        files.into_iter().collect()
    }

    pub(crate) fn unnamed_protected(&self, named: &BTreeSet<String>) -> Option<String> {
        let unnamed: Vec<String> = self
            .worktree
            .iter()
            .flatten()
            .flatten()
            .map(|count| count.path.clone())
            .filter(|file| counted_path(file) && !named.contains(file))
            .collect();
        risky_path(&self.root, &unnamed)
    }

    pub(crate) fn cell_files(&self, cell: &Value) -> Result<Vec<String>, String> {
        let id = cell.get("id").and_then(Value::as_str).unwrap_or("");
        Ok(self.cell_changes(cell, &self.committed(id)?, true))
    }

    pub(crate) fn own_changes(&self, cell: &Value) -> Vec<String> {
        let id = cell.get("id").and_then(Value::as_str).unwrap_or("");
        let committed = self.committed(id).unwrap_or_default();
        self.cell_changes(cell, &committed, false)
    }

    pub(crate) fn changed_code(&self, cell: &Value) -> bool {
        self.own_changes(cell).iter().any(|file| !super::proof::is_docs_path(file))
    }

    pub(crate) fn facts(&self, cell: &Value, merge_door: bool) -> Facts {
        let id = cell.get("id").and_then(Value::as_str).unwrap_or("");
        let committed = self.committed(id);
        let counts = committed.as_deref().unwrap_or_default();
        let real = self.cell_changes(cell, counts, false);
        let mut own_files = self.cell_changes(cell, counts, true);
        if !real.is_empty() {
            own_files.retain(|file| real.contains(file) || !docs_glob(file));
        }
        let pages = pages_only(&own_files);
        let in_diff = self.worktree.iter().flatten().flatten().map(|count| count.path.clone());
        let in_scope = in_diff.filter(|file| counted_path(file) && !pages);
        let union: Vec<String> = own_files.iter().cloned().chain(in_scope).collect();
        let protected = if pages {
            rigor_floor_hits(&self.root, &own_files).into_iter().next().map(|hit| hit.path)
        } else {
            risky_path(&self.root, &union)
        };
        let diff = self.worktree.as_ref().map(|diff| {
            diff.as_ref().map(|counts| {
                counts.iter().filter(|count| !pages || own_files.contains(&count.path)).cloned().collect()
            })
        });
        let diff: Option<Result<Vec<LineCount>, String>> = diff.map(|diff| diff.map_err(String::clone));
        let unreadable = self.worktree.as_ref().and_then(|diff| diff.as_ref().err()).or(committed.as_ref().err()).cloned();
        Facts {
            lane: cell.get("lane").and_then(Value::as_str).unwrap_or("").to_string(),
            feature_lanes: self.feature_lanes.clone(),
            route_flags: self.route_flags.clone(),
            protected,
            lines: final_diff_lines(diff.as_ref(), committed.as_deref()),
            own_files,
            unreadable,
            merge_door,
        }
    }
}

fn counted_lines(counts: &[LineCount]) -> Result<Option<u64>, String> {
    let mut total = None;
    for count in counts.iter().filter(|count| counted_path(&count.path)) {
        let lines = count.lines.ok_or_else(|| format!("the lines of {} cannot be counted", count.path))?;
        total = Some(total.unwrap_or(0) + lines);
    }
    Ok(total)
}

fn final_diff_lines(
    worktree: Option<&Result<Vec<LineCount>, String>>,
    committed: Result<&[LineCount], &String>,
) -> Result<u64, String> {
    let committed = counted_lines(committed.map_err(String::clone)?)?;
    let pending = match worktree {
        Some(Err(cause)) => return Err(cause.clone()),
        Some(Ok(counts)) => counted_lines(counts)?,
        None => None,
    };
    committed.max(pending).ok_or_else(|| "no final diff or commit of the cell is readable".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> Facts {
        Facts {
            lane: "standard".into(),
            feature_lanes: vec!["standard".into()],
            route_flags: Some(Vec::new()),
            own_files: vec!["src/label.rs".into()],
            protected: None,
            lines: Ok(SMALL_DIFF_LINES - 1),
            unreadable: None,
            merge_door: true,
        }
    }

    #[test]
    fn check_duty_frees_standard_work_only_with_proof_of_low_risk() {
        assert_eq!(decide(&facts()), None);
        let keeps: [fn(&mut Facts); 7] = [
            |f| f.lines = Ok(SMALL_DIFF_LINES),
            |f| f.lines = Err("git diff failed".into()),
            |f| f.route_flags = None,
            |f| f.route_flags = Some(vec!["multi-domain".into()]),
            |f| f.feature_lanes = Vec::new(),
            |f| f.lane = String::new(),
            |f| f.merge_door = false,
        ];
        for (case, change) in keeps.iter().enumerate() {
            let mut kept = facts();
            change(&mut kept);
            assert!(decide(&kept).is_some(), "case {case}");
        }
        let mut page = facts();
        page.own_files = vec!["docs/knowledge/gates.md".into()];
        page.route_flags = Some(vec!["multi-domain".into()]);
        page.merge_door = false;
        assert_eq!(decide(&page), None);
        page.lines = Ok(SMALL_DIFF_LINES);
        assert_eq!(decide(&page), Some(Why::LargeDiff(SMALL_DIFF_LINES)));
        page.lines = Ok(1);
        page.route_flags = None;
        assert_eq!(decide(&page), Some(Why::NoRoute));
    }

    #[test]
    fn check_duty_keeps_high_risk_and_risky_changes_in_each_lane() {
        for lane in ["tiny", "small", "docs", "spike", "standard"] {
            let mut light = facts();
            light.lane = lane.into();
            light.feature_lanes = vec![lane.into()];
            light.protected = Some("src/hooks/a.rs".into());
            assert_eq!(decide(&light), Some(Why::Protected("src/hooks/a.rs".into())), "{lane}");
            light.protected = None;
            light.unreadable = Some("git log failed".into());
            assert_eq!(decide(&light), Some(Why::Diff("git log failed".into())), "{lane}");
            light.unreadable = None;
            light.route_flags = Some(vec!["audit-security".into()]);
            assert_eq!(decide(&light), Some(Why::HardFlag("audit-security".into())), "{lane}");
        }
        let mut high = facts();
        high.feature_lanes = vec!["high-risk".into()];
        high.lane = "tiny".into();
        assert_eq!(decide(&high), Some(Why::Lane("high-risk".into())));
    }

    #[test]
    fn check_duty_protected_paths_match_words_and_harness_control() {
        for path in [
            "src/hooks/write_guard.rs",
            "app/authPolicies.ts",
            "lib/ACLStore.go",
            "db/0001_init.py",
            "src/user-passwords.js",
            ".bee/config.json",
            ".claude/settings.local.json",
            ".github/workflows/ci.yml",
            "packages/bee/prompts/worker-cell.md",
            "packages/bee-rs/crates/bee/src/verbs/drivers/close.rs",
        ] {
            assert!(protected_path(path), "{path}");
        }
        for path in ["src/label.rs", "src/author.rs", "src/investigate.rs", "README.md", "src/blocking.rs", "docs/knowledge/gate-guard.md"] {
            assert!(!protected_path(path), "{path}");
        }
    }

    #[test]
    fn check_duty_at_the_door_reads_the_final_diff_and_keeps_old_cells() {
        use crate::verbs::test_inputs::tests::{git, repo, write};
        use serde_json::json;
        let dir = repo(&[("src/label.rs", "one"), (".gitignore", ".bee/\n")]);
        let root = dir.path();
        let outside = tempfile::tempdir().unwrap();
        let tree = outside.path().join("wt");
        git(root, &["worktree", "add", "-q", "-b", "wt", tree.to_str().unwrap()]);
        write(root, ".bee/config.json", r#"{"commands":{"test":"true"}}"#);
        let route = json!({"feature": "f", "lane": "standard", "flags": []});
        write(root, ".bee/state.json", &json!({"feature": "f", "mode": "standard", "route": route}).to_string());
        let cell = |id: &str, extra: serde_json::Value| {
            let mut cell = json!({"id": id, "feature": "f", "status": "capped", "lane": "standard", "role": "code",
                "tester_rule": true, "check_rule": 1, "files": ["src/label.rs"]});
            cell.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            write(root, &format!(".bee/cells/{id}.json"), &cell.to_string());
        };
        let commit = |path: &str, message: &str| {
            write(&tree, path, message);
            git(&tree, &["add", "-A"]);
            git(&tree, &["commit", "-qm", message]);
        };
        let door = || crate::verbs::cells::feature_proof_check_at(root, "f", &tree).ok().unwrap();

        cell("a", json!({}));
        commit("src/label.rs", "label\n\ncell: a");
        assert_eq!(door().unpaired, Vec::<String>::new());

        cell("old", json!({"check_rule": null}));
        assert_eq!(door().unpaired, ["old"]);

        cell("page", json!({"files": ["docs/knowledge/gate-guard.md"]}));
        commit("docs/knowledge/gate-guard.md", "page\n\ncell: page");
        commit("src/hooks/write_guard.rs", "guard with no cell");
        let mut owed = door().unpaired;
        owed.sort();
        assert_eq!(owed, ["a", "old"]);

        cell("glob", json!({"files": ["docs/knowledge/**", "docs/history/f/delivery.md"]}));
        commit("docs/knowledge/globbed.md", "globbed\n\ncell: glob");
        cell("mixed", json!({"files": ["docs/knowledge/**", "src/other.rs"]}));
        commit("docs/knowledge/mixed.md", "mixed page\n\ncell: mixed");
        commit("src/other.rs", "mixed code\n\ncell: mixed");
        let mut owed = door().unpaired;
        owed.sort();
        assert_eq!(owed, ["a", "mixed", "old"]);

        cell("t", json!({"role": "test", "files": [], "trace": {"files_changed": ["tests/x.rs"]}}));
        assert_eq!(door().unread, ["t"]);
        cell("r", json!({"role": "review", "files": [], "deps": ["t"]}));
        assert_eq!(door().unread, Vec::<String>::new());

        let route = json!({"feature": "g", "lane": "tiny", "flags": []});
        write(root, ".bee/state.json", &json!({"feature": "g", "mode": "tiny", "route": route}).to_string());
        cell("light", json!({"feature": "g", "lane": "tiny"}));
        let owed_in = |tree: &Path| crate::verbs::cells::feature_proof_check_at(root, "g", tree).ok().unwrap();
        let clean = outside.path().join("clean");
        git(root, &["worktree", "add", "-q", "-b", "clean", clean.to_str().unwrap()]);
        assert_eq!(owed_in(&clean).unpaired, Vec::<String>::new());
        assert_eq!(owed_in(outside.path()).unpaired, ["light"]);

        let route = json!({"feature": "h", "lane": "tiny", "flags": []});
        write(root, ".bee/state.json", &json!({"feature": "h", "mode": "tiny", "route": route}).to_string());
        let unnamed = |feature: &str| {
            let proof = crate::verbs::cells::feature_proof_check_at(root, feature, &tree).ok().unwrap();
            proof.blocking && proof.debt_summary().contains("src/hooks/write_guard.rs")
        };
        cell("old-only", json!({"feature": "i", "lane": "tiny", "files": [], "check_rule": null}));
        assert!(!unnamed("i"), "cells without the stamp alone");
        cell("empty", json!({"feature": "h", "lane": "tiny", "files": [], "status": "open"}));
        assert!(unnamed("h"), "no capped cell");
        cell("empty", json!({"feature": "h", "lane": "tiny", "files": []}));
        assert!(unnamed("h"), "the capped cell names no file");
        cell("reader", json!({"feature": "h", "lane": "tiny", "role": "review", "files": ["src/hooks/write_guard.rs"]}));
        assert!(unnamed("h"), "a reader does not name it for the product");
        cell("namer", json!({"feature": "h", "lane": "tiny", "files": ["src/hooks/write_guard.rs"]}));
        cell("namer-t", json!({"feature": "h", "lane": "tiny", "role": "test", "files": [], "deps": ["namer"]}));
        let named = crate::verbs::cells::feature_proof_check_at(root, "h", &tree).ok().unwrap();
        assert!(!named.debt_summary().contains("no capped product cell names"), "{}", named.debt_summary());

        let test_file = "tests/write_guard.txt";
        commit(test_file, "guard test\n\ncell: jt");
        let cell_in_j = |id: &str, extra: serde_json::Value| {
            let mut all = json!({"feature": "j", "lane": "tiny", "files": []});
            all.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            cell(id, all);
        };
        let unnamed_in_j = || crate::verbs::cells::feature_proof_check_at(root, "j", &tree).ok().unwrap().unnamed;
        cell_in_j("jn", json!({"files": ["src/hooks/write_guard.rs"]}));
        cell_in_j("jt", json!({"role": "test", "deps": ["jn"]}));
        cell_in_j("jl", json!({"role": "test", "files": [test_file], "deps": ["jn"]}));
        cell_in_j("jlr", json!({"role": "review", "deps": ["jl"]}));
        assert_eq!(unnamed_in_j().as_deref(), Some(test_file), "no reader, and a check cell that only lists it");
        cell_in_j("jr", json!({"role": "review", "deps": ["jt"], "status": "open"}));
        assert_eq!(unnamed_in_j().as_deref(), Some(test_file), "the reader is not capped");
        cell_in_j("jr", json!({"role": "review", "deps": ["jt"]}));
        assert_eq!(unnamed_in_j(), None);
    }
}
