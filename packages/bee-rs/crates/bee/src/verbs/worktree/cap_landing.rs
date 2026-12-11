use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tri {
    Yes,
    No,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Blob {
    File(String),
    Tree,
    Absent,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    MainHead,
    BranchTip,
}

pub(crate) trait Lookups {
    fn commit_on_main(&self, commit: &str) -> Tri;
    fn commit_on_branch(&self, commit: &str) -> Tri;
    fn blob_at(&self, side: Side, path: &str) -> Blob;
}

pub(crate) struct CappedCell {
    pub(crate) id: String,
    pub(crate) commit: String,
    pub(crate) patch_id: Option<String>,
    pub(crate) files: Vec<String>,
}

pub(crate) struct Facts<'a> {
    pub(crate) cells: &'a [CappedCell],
    pub(crate) branch_patch_ids: Option<&'a [String]>,
    pub(crate) branch_changed: Option<&'a BTreeSet<String>>,
    pub(crate) bookkeeping_roots: &'a [String],
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Unlanded {
    pub(crate) cell: String,
    pub(crate) paths: Vec<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Note {
    pub(crate) cell: String,
    pub(crate) reason: String,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Landing {
    pub(crate) failures: Vec<Unlanded>,
    pub(crate) warnings: Vec<Note>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Placement {
    OnMain,
    OnBranch,
    Nowhere,
    Unknown,
}

enum Carried {
    Yes,
    No,
    Warn(String),
}

pub(crate) fn classify(facts: &Facts, lookups: &dyn Lookups) -> Landing {
    let mut out = Landing::default();
    for cell in facts.cells {
        match place(cell, facts, lookups) {
            Placement::OnMain => continue,
            Placement::Unknown => {
                out.warnings.push(Note {
                    cell: cell.id.clone(),
                    reason: format!(
                        "could not tell whether commit {} is on main or on the branch, so its listed paths were not checked",
                        cell.commit
                    ),
                });
                continue;
            }
            Placement::Nowhere => out.warnings.push(Note {
                cell: cell.id.clone(),
                reason: format!(
                    "recorded commit {} is on neither main nor the branch (a rebase or an amend can do this)",
                    cell.commit
                ),
            }),
            Placement::OnBranch => {}
        }
        let mut missing = Vec::new();
        for raw in &cell.files {
            let path = normalise(raw);
            if path.is_empty() || under_roots(path, facts.bookkeeping_roots) {
                continue;
            }
            if let Some(why) = not_a_file_path(path) {
                out.warnings.push(Note {
                    cell: cell.id.clone(),
                    reason: format!("`{raw}` {why}, so it was not checked"),
                });
                continue;
            }
            match carried(path, facts, lookups) {
                Carried::Yes => {}
                Carried::No => missing.push(path.to_string()),
                Carried::Warn(why) => out.warnings.push(Note {
                    cell: cell.id.clone(),
                    reason: format!("`{path}` {why}, so it was not checked"),
                }),
            }
        }
        if !missing.is_empty() {
            out.failures.push(Unlanded { cell: cell.id.clone(), paths: missing });
        }
    }
    out
}

fn place(cell: &CappedCell, facts: &Facts, lookups: &dyn Lookups) -> Placement {
    let on_main = lookups.commit_on_main(&cell.commit);
    if on_main == Tri::Yes {
        return Placement::OnMain;
    }
    let on_branch = lookups.commit_on_branch(&cell.commit);
    let patch_on_branch = match (&cell.patch_id, facts.branch_patch_ids) {
        (Some(pid), Some(ids)) => ids.iter().any(|id| id == pid),
        _ => false,
    };
    if on_branch == Tri::Yes || patch_on_branch {
        return Placement::OnBranch;
    }
    if on_main == Tri::No && on_branch == Tri::No {
        Placement::Nowhere
    } else {
        Placement::Unknown
    }
}

fn normalise(raw: &str) -> &str {
    let mut path = raw.trim();
    while let Some(rest) = path.strip_prefix("./") {
        path = rest;
    }
    path
}

fn under_roots(path: &str, roots: &[String]) -> bool {
    roots.iter().any(|root| {
        let root = root.trim_end_matches('/');
        path == root || path.strip_prefix(root).is_some_and(|rest| rest.starts_with('/'))
    })
}

fn not_a_file_path(path: &str) -> Option<&'static str> {
    if path.starts_with('/') || path.starts_with('\\') || path.as_bytes().get(1) == Some(&b':') {
        Some("is an absolute path")
    } else if path.ends_with('/') {
        Some("is a directory")
    } else if path.contains(['*', '?', '[', '{']) {
        Some("is a glob")
    } else {
        None
    }
}

fn carried(path: &str, facts: &Facts, lookups: &dyn Lookups) -> Carried {
    if facts.branch_changed.is_some_and(|changed| changed.contains(path)) {
        return Carried::Yes;
    }
    let tip = lookups.blob_at(Side::BranchTip, path);
    let head = lookups.blob_at(Side::MainHead, path);
    match (tip, head) {
        (Blob::Tree, _) | (_, Blob::Tree) => Carried::Warn("names a directory at a ref".to_string()),
        (Blob::Unknown, _) | (_, Blob::Unknown) => Carried::Warn("could not be read at a ref".to_string()),
        (Blob::Absent, Blob::Absent) => Carried::Yes,
        (Blob::File(a), Blob::File(b)) if a == b => Carried::Yes,
        _ if facts.branch_changed.is_none() => {
            Carried::Warn("differs from main and the branch's changed paths could not be read".to_string())
        }
        _ => Carried::No,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct Fake {
        on_main: HashMap<&'static str, Tri>,
        on_branch: HashMap<&'static str, Tri>,
        tip: HashMap<&'static str, Blob>,
        head: HashMap<&'static str, Blob>,
    }

    impl Lookups for Fake {
        fn commit_on_main(&self, commit: &str) -> Tri {
            self.on_main.get(commit).copied().unwrap_or(Tri::No)
        }

        fn commit_on_branch(&self, commit: &str) -> Tri {
            self.on_branch.get(commit).copied().unwrap_or(Tri::No)
        }

        fn blob_at(&self, side: Side, path: &str) -> Blob {
            let map = match side {
                Side::MainHead => &self.head,
                Side::BranchTip => &self.tip,
            };
            map.get(path).cloned().unwrap_or(Blob::Absent)
        }
    }

    fn cell(id: &str, commit: &str, files: &[&str]) -> CappedCell {
        CappedCell {
            id: id.to_string(),
            commit: commit.to_string(),
            patch_id: None,
            files: files.iter().map(|f| f.to_string()).collect(),
        }
    }

    fn on_branch() -> Fake {
        let mut fake = Fake::default();
        fake.on_branch.insert("c1", Tri::Yes);
        fake
    }

    fn differing(fake: &mut Fake, path: &'static str) {
        fake.tip.insert(path, Blob::File("tip".to_string()));
        fake.head.insert(path, Blob::File("head".to_string()));
    }

    fn run(cells: &[CappedCell], changed: &[&str], fake: &Fake) -> Landing {
        let changed: BTreeSet<String> = changed.iter().map(|p| p.to_string()).collect();
        let roots = vec![".bee/".to_string(), "docs/knowledge/".to_string(), "docs/history/f".to_string()];
        classify(
            &Facts { cells, branch_patch_ids: Some(&[]), branch_changed: Some(&changed), bookkeeping_roots: &roots },
            fake,
        )
    }

    fn failure(cell: &str, paths: &[&str]) -> Unlanded {
        Unlanded { cell: cell.to_string(), paths: paths.iter().map(|p| p.to_string()).collect() }
    }

    #[test]
    fn a_commit_already_on_main_exempts_the_cell_from_the_path_check() {
        let mut fake = Fake::default();
        fake.on_main.insert("c1", Tri::Yes);
        fake.on_branch.insert("c1", Tri::Yes);
        differing(&mut fake, "src/a.rs");
        assert_eq!(run(&[cell("t-1", "c1", &["src/a.rs"])], &[], &fake), Landing::default());
    }

    #[test]
    fn a_path_the_branch_changed_is_carried() {
        let mut fake = on_branch();
        differing(&mut fake, "src/a.rs");
        assert_eq!(run(&[cell("t-1", "c1", &["src/a.rs"])], &["src/a.rs"], &fake), Landing::default());
    }

    #[test]
    fn a_commit_that_landed_nowhere_with_every_path_carried_only_warns() {
        let fake = Fake::default();
        let landing = run(&[cell("t-1", "gone", &["src/a.rs", "src/b.rs"])], &["src/a.rs"], &fake);
        assert!(landing.failures.is_empty(), "{landing:?}");
        assert_eq!(landing.warnings.len(), 1, "{landing:?}");
        assert_eq!(landing.warnings[0].cell, "t-1");
        assert!(landing.warnings[0].reason.contains("gone"), "{landing:?}");
    }

    #[test]
    fn a_patch_id_found_on_the_branch_places_a_rewritten_commit_on_the_branch() {
        let fake = Fake::default();
        let mut moved = cell("t-1", "gone", &["src/a.rs"]);
        moved.patch_id = Some("pid".to_string());
        let changed: BTreeSet<String> = ["src/a.rs".to_string()].into();
        let ids = vec!["pid".to_string()];
        let landing = classify(
            &Facts { cells: &[moved], branch_patch_ids: Some(&ids), branch_changed: Some(&changed), bookkeeping_roots: &[] },
            &fake,
        );
        assert_eq!(landing, Landing::default());
    }

    #[test]
    fn an_unchanged_path_whose_tip_blob_equals_main_is_carried() {
        let mut fake = on_branch();
        fake.tip.insert("src/a.rs", Blob::File("same".to_string()));
        fake.head.insert("src/a.rs", Blob::File("same".to_string()));
        assert_eq!(run(&[cell("t-1", "c1", &["src/a.rs"])], &[], &fake), Landing::default());
    }

    #[test]
    fn a_path_absent_at_the_tip_and_at_main_is_carried() {
        let fake = on_branch();
        assert_eq!(run(&[cell("t-1", "c1", &["src/deleted.rs"])], &[], &fake), Landing::default());
    }

    #[test]
    fn an_unchanged_path_whose_blobs_differ_fails_naming_the_cell_and_path() {
        let mut fake = on_branch();
        differing(&mut fake, "src/a.rs");
        let mut only_main = on_branch();
        only_main.head.insert("src/b.rs", Blob::File("head".to_string()));
        differing(&mut only_main, "src/a.rs");
        let landing = run(&[cell("t-1", "c1", &["src/a.rs", "src/b.rs", "src/c.rs"])], &["src/c.rs"], &only_main);
        assert_eq!(landing.failures, vec![failure("t-1", &["src/a.rs", "src/b.rs"])]);
        assert!(landing.warnings.is_empty(), "{landing:?}");
        let landing = run(&[cell("t-1", "c1", &["src/a.rs"])], &[], &fake);
        assert_eq!(landing.failures, vec![failure("t-1", &["src/a.rs"])]);
    }

    #[test]
    fn every_failing_cell_is_named_in_one_pass() {
        let mut fake = on_branch();
        fake.on_branch.insert("c2", Tri::Yes);
        differing(&mut fake, "src/a.rs");
        differing(&mut fake, "src/b.rs");
        let landing = run(&[cell("t-1", "c1", &["src/a.rs"]), cell("t-2", "c2", &["src/b.rs"])], &[], &fake);
        assert_eq!(landing.failures, vec![failure("t-1", &["src/a.rs"]), failure("t-2", &["src/b.rs"])]);
    }

    #[test]
    fn a_leading_dot_slash_is_removed_before_the_check() {
        let mut fake = on_branch();
        differing(&mut fake, "src/a.rs");
        differing(&mut fake, "src/b.rs");
        let landing = run(&[cell("t-1", "c1", &["./src/a.rs", "././src/b.rs"])], &["src/a.rs"], &fake);
        assert_eq!(landing.failures, vec![failure("t-1", &["src/b.rs"])]);
        assert!(landing.warnings.is_empty(), "{landing:?}");
    }

    #[test]
    fn a_path_under_a_bookkeeping_root_is_not_checked() {
        let mut fake = on_branch();
        differing(&mut fake, "docs/knowledge/a.md");
        differing(&mut fake, ".bee/cells/t-1.json");
        differing(&mut fake, "./docs/history/f/plan.md");
        differing(&mut fake, "docs/history/f");
        let files = ["docs/knowledge/a.md", ".bee/cells/t-1.json", "./docs/history/f/plan.md", "docs/history/f"];
        assert_eq!(run(&[cell("t-1", "c1", &files)], &[], &fake), Landing::default());
    }

    #[test]
    fn a_sibling_of_a_bookkeeping_root_is_still_checked() {
        let mut fake = on_branch();
        differing(&mut fake, "docs/knowledge-old/a.md");
        differing(&mut fake, "docs/history/feature-two/plan.md");
        let files = ["docs/knowledge-old/a.md", "docs/history/feature-two/plan.md"];
        let landing = run(&[cell("t-1", "c1", &files)], &[], &fake);
        assert_eq!(landing.failures, vec![failure("t-1", &files)]);
    }

    #[test]
    fn a_directory_a_glob_or_an_absolute_entry_warns_and_never_fails() {
        let mut fake = on_branch();
        for path in ["src/", "src/*.rs", "/abs/a.rs", "C:/a.rs"] {
            differing(&mut fake, path);
        }
        fake.tip.insert("src/dir", Blob::Tree);
        fake.head.insert("src/dir", Blob::Tree);
        let landing = run(&[cell("t-1", "c1", &["src/", "src/*.rs", "/abs/a.rs", "C:/a.rs", "src/dir"])], &[], &fake);
        assert!(landing.failures.is_empty(), "{landing:?}");
        assert_eq!(landing.warnings.len(), 5, "{landing:?}");
        assert!(landing.warnings.iter().all(|w| w.cell == "t-1"), "{landing:?}");
        assert!(landing.warnings[0].reason.contains("directory"), "{landing:?}");
        assert!(landing.warnings[1].reason.contains("glob"), "{landing:?}");
        assert!(landing.warnings[2].reason.contains("absolute"), "{landing:?}");
        assert!(landing.warnings[3].reason.contains("absolute"), "{landing:?}");
        assert!(landing.warnings[4].reason.contains("directory"), "{landing:?}");
    }

    #[test]
    fn unknown_ancestry_only_warns_even_over_a_path_that_would_fail() {
        let mut fake = Fake::default();
        fake.on_main.insert("bad", Tri::Unknown);
        fake.on_branch.insert("bad", Tri::Unknown);
        differing(&mut fake, "src/a.rs");
        let landing = run(&[cell("t-1", "bad", &["src/a.rs"])], &[], &fake);
        assert!(landing.failures.is_empty(), "{landing:?}");
        assert_eq!(landing.warnings.len(), 1, "{landing:?}");
        assert_eq!(landing.warnings[0].cell, "t-1");
    }

    #[test]
    fn an_unreadable_blob_or_an_unknown_changed_set_only_warns() {
        let mut fake = on_branch();
        fake.tip.insert("src/a.rs", Blob::Unknown);
        fake.head.insert("src/a.rs", Blob::File("head".to_string()));
        let landing = run(&[cell("t-1", "c1", &["src/a.rs"])], &[], &fake);
        assert!(landing.failures.is_empty(), "{landing:?}");
        assert_eq!(landing.warnings.len(), 1, "{landing:?}");

        let mut fake = on_branch();
        differing(&mut fake, "src/a.rs");
        let cells = [cell("t-1", "c1", &["src/a.rs"])];
        let landing = classify(
            &Facts { cells: &cells, branch_patch_ids: None, branch_changed: None, bookkeeping_roots: &[] },
            &fake,
        );
        assert!(landing.failures.is_empty(), "{landing:?}");
        assert_eq!(landing.warnings.len(), 1, "{landing:?}");
    }
}
