use super::{Feature, Refusal};
use std::path::{Path, PathBuf};

const RUNS: [&str; 2] = [".bee", "test-runs"];
const IGNORE: &str = "*\n";

#[derive(Debug, Clone)]
pub(crate) struct Store {
    pub(crate) checkout: PathBuf,
    pub(crate) main: PathBuf,
    pub(crate) repository: PathBuf,
}

fn real(path: &Path) -> PathBuf {
    dunce::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

fn pointer(file: &Path, prefix: &str) -> Option<PathBuf> {
    let text = std::fs::read_to_string(file).ok()?;
    let named = text.trim().strip_prefix(prefix)?.trim();
    (!named.is_empty()).then(|| PathBuf::from(named))
}

fn common_dir(checkout: &Path) -> Option<PathBuf> {
    let marker = checkout.join(".git");
    if std::fs::metadata(&marker).ok()?.is_dir() {
        return Some(real(&marker));
    }
    let gitdir = checkout.join(pointer(&marker, "gitdir:")?);
    let common = pointer(&gitdir.join("commondir"), "").map_or_else(|| gitdir.clone(), |named| gitdir.join(named));
    Some(real(&common))
}

impl Store {
    pub(crate) fn of(checkout: &Path) -> Store {
        let checkout = real(checkout);
        let repository = common_dir(&checkout).unwrap_or_else(|| checkout.clone());
        let main = repository
            .parent()
            .filter(|_| repository.file_name().is_some_and(|name| name == ".git"))
            .map_or_else(|| checkout.clone(), Path::to_path_buf);
        Store { checkout, main, repository }
    }

    pub(crate) fn checkouts(&self) -> Vec<PathBuf> {
        let mut found = vec![self.checkout.clone(), self.main.clone()];
        if let Ok(listing) = std::fs::read_dir(self.repository.join("worktrees")) {
            for entry in listing.flatten() {
                let linked = pointer(&entry.path().join("gitdir"), "").map(|marker| entry.path().join(marker));
                if let Some(checkout) = linked.as_deref().and_then(Path::parent).filter(|dir| dir.is_dir()) {
                    found.push(real(checkout));
                }
            }
        }
        found.sort();
        found.dedup();
        found
    }

    pub(crate) fn runs_of(checkout: &Path) -> PathBuf {
        checkout.join(RUNS[0]).join(RUNS[1])
    }

    pub(crate) fn audit_file(&self) -> PathBuf {
        Store::runs_of(&self.main).join("audit.jsonl")
    }

    pub(crate) fn prepare(checkout: &Path) -> Result<PathBuf, Refusal> {
        let failed = |e: std::io::Error| Refusal::new("degraded", format!("bee cannot write the run folder of {}: {e}", checkout.display()));
        let mut dir = checkout.to_path_buf();
        for part in RUNS {
            dir.push(part);
            match std::fs::create_dir(&dir) {
                Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => return Err(failed(e)),
                _ => {}
            }
            plain_folder(&dir)?;
        }
        let ignore = dir.join(".gitignore");
        if std::fs::symlink_metadata(&ignore).is_err() {
            std::fs::write(&ignore, IGNORE).map_err(failed)?;
        }
        Ok(dir)
    }

    pub(crate) fn features(&self) -> Vec<Feature> {
        let mut found: Vec<Feature> = self
            .checkouts()
            .iter()
            .flat_map(|checkout| children(&Store::runs_of(checkout)))
            .filter(|path| std::fs::symlink_metadata(path).is_ok_and(|meta| !meta.is_file()))
            .filter_map(|path| Feature::parse(path.file_name()?.to_str()?).ok())
            .collect();
        found.sort();
        found.dedup();
        found
    }

    pub(crate) fn run_dirs(&self, feature: &Feature) -> Vec<(PathBuf, PathBuf)> {
        let mut found = Vec::new();
        for checkout in self.checkouts() {
            let runs = Store::runs_of(&checkout);
            let folder = runs.join(feature.as_str());
            if [checkout.join(RUNS[0]), runs].iter().any(|dir| plain_folder(dir).is_err()) {
                continue;
            }
            match std::fs::symlink_metadata(&folder) {
                Ok(meta) if meta.is_dir() => found.extend(children(&folder).into_iter().map(|dir| (checkout.clone(), dir))),
                Ok(_) => found.push((checkout.clone(), folder)),
                Err(_) => {}
            }
        }
        found
    }
}

pub(crate) fn children(dir: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir).map(|listing| listing.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    found.sort();
    found
}

pub(crate) fn plain_folder(dir: &Path) -> Result<(), Refusal> {
    match std::fs::symlink_metadata(dir) {
        Ok(meta) if meta.is_dir() => Ok(()),
        Ok(_) => Err(Refusal::new("link_refused", format!("{} is a link or is not a folder", dir.display()))),
        Err(e) => Err(Refusal::new("unreadable", format!("bee cannot read {}: {e}", dir.display()))),
    }
}
