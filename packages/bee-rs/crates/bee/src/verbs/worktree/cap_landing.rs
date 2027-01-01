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

pub(crate) enum CapCommit {
    Recorded(String),
    Unrecorded(String),
}

pub(crate) struct CappedCell {
    pub(crate) id: String,
    pub(crate) commit: CapCommit,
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
        match &cell.commit {
            CapCommit::Unrecorded(word) => out.warnings.push(Note {
                cell: cell.id.clone(),
                reason: format!("no commit of this cell is recorded ({word}), so only its listed paths were checked"),
            }),
            CapCommit::Recorded(commit) => match place(commit, cell.patch_id.as_deref(), facts, lookups) {
                Placement::OnMain => continue,
                Placement::Unknown => {
                    out.warnings.push(Note {
                        cell: cell.id.clone(),
                        reason: format!(
                            "could not tell whether commit {commit} is on main or on the branch, so its listed paths were not checked"
                        ),
                    });
                    continue;
                }
                Placement::Nowhere => out.warnings.push(Note {
                    cell: cell.id.clone(),
                    reason: format!(
                        "recorded commit {commit} is on neither main nor the branch (a rebase or an amend can do this)"
                    ),
                }),
                Placement::OnBranch => {}
            },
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

fn place(commit: &str, patch_id: Option<&str>, facts: &Facts, lookups: &dyn Lookups) -> Placement {
    let on_main = lookups.commit_on_main(commit);
    if on_main == Tri::Yes {
        return Placement::OnMain;
    }
    let on_branch = lookups.commit_on_branch(commit);
    let patch_on_branch = match (patch_id, facts.branch_patch_ids) {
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
