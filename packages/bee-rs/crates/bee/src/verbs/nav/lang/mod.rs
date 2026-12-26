mod go;
mod python;
mod rust;
#[cfg(unix)]
mod script;

#[cfg(unix)]
use super::backend::Client;
#[cfg(unix)]
use super::definition::{Declaration, Question};
#[cfg(unix)]
use super::references::Confirmed;
#[cfg(unix)]
use super::model::{Gap, Reason};
#[cfg(unix)]
use super::overview::{Container, Member};
#[cfg(unix)]
use super::text::{Region, Use};
#[cfg(unix)]
use std::collections::{BTreeSet, HashSet};
use std::ffi::OsString;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
pub(crate) enum Group {
    #[default]
    Script,
    Python,
    Rust,
    Go,
}

pub(crate) enum Pin {
    Package(&'static str),
    Beside(&'static str),
    Printed(&'static str),
    Any,
}

pub(crate) enum ProjectFiles {
    Listed(fn(&str) -> bool),
    OnDisk(&'static [&'static str]),
}

pub(crate) struct Key {
    pub(crate) name: &'static str,
    pub(crate) pin: Pin,
    pub(crate) asks: &'static [&'static str],
    pub(crate) linked: bool,
    pub(crate) rustup_refused: bool,
}

pub(crate) struct Spec {
    pub(crate) word: &'static str,
    pub(crate) languages: &'static [(&'static str, &'static [&'static str])],
    pub(crate) keys: &'static [Key],
    pub(crate) server: &'static str,
    pub(crate) project_files: ProjectFiles,
    pub(crate) search_path: fn(&Path, &[(&'static str, &Path)]) -> OsString,
    pub(crate) private_path: bool,
    pub(crate) environment: fn(&Path) -> Vec<(&'static str, OsString)>,
    pub(crate) home_files: &'static [(&'static str, &'static str)],
    pub(crate) outline_search: &'static str,
    #[cfg(unix)]
    pub(crate) reader: Option<&'static dyn Language>,
}

impl Group {
    pub(crate) const ALL: [Group; 4] = [Group::Script, Group::Python, Group::Rust, Group::Go];

    pub(crate) fn spec(self) -> &'static Spec {
        match self {
            Group::Script => &script_spec::SPEC,
            Group::Python => &python::SPEC,
            Group::Rust => &rust::SPEC,
            Group::Go => &go::SPEC,
        }
    }

    pub(crate) fn word(self) -> &'static str {
        self.spec().word
    }

    pub(crate) fn of(file: &str) -> Option<Group> {
        let ending = Path::new(file).extension().and_then(|e| e.to_str())?.to_ascii_lowercase();
        Group::ALL.into_iter().find(|group| group.spec().languages.iter().any(|(_, ends)| ends.contains(&ending.as_str())))
    }

    pub(crate) fn owns(self, file: &str) -> bool {
        Group::of(file) == Some(self)
    }
}

#[cfg(unix)]
pub(crate) trait Lexed {
    fn region(&self, offset: usize) -> Option<Region>;
    fn imported(&self, offset: usize) -> bool;
    fn kind(&self, start: usize, end: usize) -> Use;
    fn local_names(&self, name: &str) -> Vec<String>;
    fn unnamed(&self, _name_at: usize, _name: &str) -> bool {
        false
    }
    fn clause_names(&self) -> Vec<String> {
        Vec::new()
    }
}

#[cfg(unix)]
pub(crate) trait Language: Sync {
    fn lex(&self, text: &str) -> Box<dyn Lexed>;

    fn reads_as_text(&self, file: &str) -> bool;

    fn serves(&self, _listed: &HashSet<String>, _project_files: &[String]) -> bool {
        true
    }

    fn container(&self) -> Container {
        |_| None
    }

    fn member(&self) -> Member {
        |_| None
    }

    fn originals(&self, _text: &str, _name: &str) -> Option<Vec<String>> {
        None
    }

    fn module_place(&self, _text: &str, _at: usize, _empty: bool) -> bool {
        false
    }

    fn prepare(
        &self,
        client: &mut Client,
        ask: &Question,
        declaration: Option<&Declaration>,
        texts: &mut Vec<String>,
        gaps: &mut BTreeSet<Gap>,
    ) -> Result<Box<dyn Proof>, Reason>;
}

#[cfg(unix)]
pub(crate) struct Settling<'a> {
    pub(crate) ask: &'a Question<'a>,
    pub(crate) declaration: Option<&'a Declaration>,
    pub(crate) open: &'a [String],
    pub(crate) asked_at: Option<&'a str>,
    pub(crate) declared: &'a BTreeSet<(String, usize)>,
    pub(crate) texts: &'a [String],
}

#[cfg(unix)]
pub(crate) struct Settled {
    pub(crate) names: Vec<String>,
    pub(crate) files: Vec<String>,
    pub(crate) accounted: BTreeSet<(String, usize)>,
    pub(crate) unsure: bool,
    pub(crate) module: Option<String>,
}

#[cfg(unix)]
pub(crate) enum Mention {
    Accounted,
    Unconfirmed,
    Quoted,
    DynamicUnconfirmed,
}

#[cfg(unix)]
pub(crate) trait Proof {
    fn open(&self) -> Vec<String> {
        Vec::new()
    }

    fn bound(&self, _file: &str) -> Option<&BTreeSet<String>> {
        None
    }

    fn takes_clause_names(&self) -> bool {
        false
    }

    fn wants_loaded(&self) -> bool {
        false
    }

    fn mention(&self, region: Option<Region>, known: bool) -> Mention;

    fn settle(
        &mut self,
        client: &mut Client,
        settling: Settling,
        found: &mut Confirmed,
        gaps: &mut BTreeSet<Gap>,
    ) -> Result<Settled, Reason>;
}

mod script_spec {
    use super::{Key, Pin, ProjectFiles, Spec};
    use std::ffi::OsString;
    use std::path::Path;

    fn configs(name: &str) -> bool {
        name == "jsconfig.json" || (name.starts_with("tsconfig") && name.ends_with(".json"))
    }

    fn search_path(_: &Path, programs: &[(&'static str, &Path)]) -> OsString {
        let node = programs.iter().find(|(key, _)| *key == "node").and_then(|(_, path)| path.parent());
        let mut found = node.map(|p| p.as_os_str().to_os_string()).unwrap_or_default();
        found.push(":/usr/bin:/bin");
        found
    }

    fn environment(_: &Path) -> Vec<(&'static str, OsString)> {
        Vec::new()
    }

    pub(super) const SPEC: Spec = Spec {
        word: "script",
        languages: &[("typescript", &["ts", "tsx", "mts", "cts"]), ("javascript", &["js", "jsx", "mjs", "cjs"])],
        keys: &[
            Key { name: "node", pin: Pin::Any, asks: &["--version"], linked: false, rustup_refused: false },
            Key { name: "typescript_language_server", pin: Pin::Package("5.1.3"), asks: &[], linked: false, rustup_refused: false },
            Key { name: "tsserver", pin: Pin::Package("5.9.3"), asks: &[], linked: false, rustup_refused: false },
        ],
        server: "typescript-language-server 5.1.3, typescript 5.9.3",
        project_files: ProjectFiles::Listed(configs),
        search_path,
        private_path: false,
        environment,
        home_files: &[],
        outline_search: r"^\s*(export\s+)?(default\s+)?(declare\s+)?(async\s+)?(abstract\s+)?(function|class|interface|type|enum|const|let)\b",
        #[cfg(unix)]
        reader: Some(&super::script::Reading),
    };
}
