use crate::verbs::verdict::{git, History};
use std::collections::BTreeMap;
use std::path::Path;

pub(super) struct Entry {
    link: bool,
    module: bool,
    text: bool,
    pub(super) oid: String,
}

pub(super) enum Located<'a> {
    Absent,
    Files(Vec<&'a str>),
    Folder,
    Module,
    Unclear(&'static str),
}

pub(super) struct Listing(BTreeMap<String, Vec<Entry>>);

impl Listing {
    pub(super) fn of(root: &Path, rev: &str) -> Option<Listing> {
        let out = git(root, History::AsCommitted, &["ls-tree", "-r", "-z", "--full-tree", rev])?;
        let mut entries: BTreeMap<String, Vec<Entry>> = BTreeMap::new();
        for row in out.split(|b| *b == 0).filter(|row| !row.is_empty()) {
            let tab = row.iter().position(|b| *b == b'\t')?;
            let about = std::str::from_utf8(&row[..tab]).ok()?;
            let mut words = about.split(' ');
            let (mode, kind, oid) = (words.next()?, words.next()?, words.next()?);
            let name = &row[tab + 1..];
            let entry = Entry { link: mode == "120000", module: kind == "commit", text: std::str::from_utf8(name).is_ok(), oid: oid.to_string() };
            entries.entry(String::from_utf8_lossy(name).into_owned()).or_default().push(entry);
        }
        Some(Listing(entries))
    }

    pub(super) fn of_worktree(top: &Path) -> Option<Listing> {
        let out = git(top, History::AsShown, &["ls-files", "-z", "--cached", "--others", "--exclude-standard"])?;
        let mut entries: BTreeMap<String, Vec<Entry>> = BTreeMap::new();
        for name in out.split(|b| *b == 0).filter(|name| !name.is_empty()) {
            let path = String::from_utf8_lossy(name).into_owned();
            let path = path.trim_end_matches('/').to_string();
            let Ok(found) = top.join(&path).symlink_metadata() else { continue };
            let entry = Entry { link: found.is_symlink(), module: found.is_dir(), text: std::str::from_utf8(name).is_ok(), oid: String::new() };
            entries.insert(path, vec![entry]);
        }
        Some(Listing(entries))
    }

    pub(super) fn paths(&self) -> impl Iterator<Item = &String> {
        self.0.keys()
    }

    pub(super) fn odd_names(&self) -> impl Iterator<Item = &String> {
        self.0.iter().filter(|(_, found)| found.iter().any(|entry| !entry.text)).map(|(path, _)| path)
    }

    pub(super) fn link(&self, full: &str) -> Option<&str> {
        match self.0.get(full)?.as_slice() {
            [entry] if entry.link => Some(entry.oid.as_str()),
            _ => None,
        }
    }

    pub(super) fn locate(&self, full: &str) -> Located<'_> {
        if let Some(found) = self.0.get(full) {
            return if found.iter().any(|entry| entry.link) {
                Located::Unclear("is a link, no file")
            } else if found.iter().any(|entry| entry.module) {
                Located::Module
            } else {
                Located::Files(found.iter().map(|entry| entry.oid.as_str()).collect())
            };
        }
        for (end, _) in full.match_indices('/') {
            let Some(found) = self.0.get(&full[..end]) else { continue };
            return if found.iter().any(|entry| entry.link) {
                Located::Unclear("lies behind a link")
            } else if found.iter().any(|entry| entry.module) {
                Located::Module
            } else {
                Located::Absent
            };
        }
        let inside = format!("{full}/");
        if self.0.range(inside.clone()..).next().is_some_and(|(path, _)| path.starts_with(&inside)) {
            Located::Folder
        } else {
            Located::Absent
        }
    }
}

fn repository_top(project: &Path) -> Option<&Path> {
    project.ancestors().find(|dir| {
        let marker = dir.join(".git");
        marker.is_file() || marker.join("HEAD").exists()
    })
}

pub(super) fn place(root: &Path) -> (String, Option<String>) {
    let project = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let Some(top) = repository_top(&project) else { return (String::new(), Some(format!("git cannot say where the project stands: no .git is at or above {}", project.display()))) };
    let inner: Option<Vec<&str>> = crate::path_identity::strip_root_lexical(&project, top).and_then(|inner| inner.components().map(|part| part.as_os_str().to_str()).collect());
    let Some(inner) = inner else {
        return (String::new(), Some(format!("git cannot say where the project stands: the path from {} to it is no text", top.display())));
    };
    let prefix: String = inner.iter().map(|part| format!("{part}/")).collect();
    let said = git(&project, History::AsShown, &["rev-parse", "--is-inside-work-tree", "--show-prefix"]);
    let agrees = said.is_some_and(|out| out == format!("true\n{prefix}\n").into_bytes());
    let doubt = (!agrees).then(|| format!("git cannot say where the project stands: its answer does not match the repository at {}; look at core.bare and core.worktree", top.display()));
    (prefix, doubt)
}
