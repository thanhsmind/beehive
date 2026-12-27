use super::toml::{self, Node, Table};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const NPM_KEYS: [&str; 3] = ["dependencies", "devDependencies", "peerDependencies"];
const CARGO_TABLES: [&str; 5] = ["dependencies", "dev-dependencies", "build-dependencies", "dev_dependencies", "build_dependencies"];

#[derive(Debug, Default, Clone)]
struct Package {
    name: String,
    needs: BTreeSet<String>,
}

#[derive(Debug, Default, Clone)]
pub(crate) struct Graph {
    packages: BTreeMap<String, Package>,
}

pub(crate) fn is_manifest(path: &str) -> bool {
    matches!(path.rsplit('/').next(), Some("package.json" | "Cargo.toml")) && !path.split('/').any(|part| part == "node_modules")
}

fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

pub(crate) fn join(dir: &str, rel: &str) -> String {
    let mut parts: Vec<&str> = dir.split('/').filter(|p| !p.is_empty()).collect();
    for part in rel.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

#[derive(Debug)]
enum CargoDep {
    Path(String),
    Workspace(String),
}

#[derive(Debug, Default)]
struct CargoManifest {
    name: Option<String>,
    deps: Vec<CargoDep>,
    workspace_paths: BTreeMap<String, String>,
}

fn text(node: &Node) -> Option<&str> {
    match node {
        Node::Text(text) => Some(text),
        _ => None,
    }
}

fn section(node: &Node) -> Option<&Table> {
    match node {
        Node::Table(table) => Some(table),
        _ => None,
    }
}

fn needed(table: &Table, out: &mut CargoManifest) -> Option<()> {
    for key in CARGO_TABLES {
        let Some(deps) = table.get(key) else { continue };
        for (name, spec) in section(deps)? {
            let Node::Table(spec) = spec else {
                text(spec)?;
                continue;
            };
            match (spec.get("path"), spec.get("workspace")) {
                (Some(path), _) => out.deps.push(CargoDep::Path(text(path)?.to_string())),
                (None, Some(Node::Flag(true))) => out.deps.push(CargoDep::Workspace(name.clone())),
                (None, None) => {}
                (None, Some(_)) => return None,
            }
        }
    }
    Some(())
}

fn cargo(source: &str) -> Option<CargoManifest> {
    let root = toml::parse(source)?;
    let mut out = CargoManifest::default();
    let package = root.get("package").or_else(|| root.get("project"));
    if let Some(package) = package {
        out.name = Some(text(section(package)?.get("name")?)?.to_string());
    }
    needed(&root, &mut out)?;
    if let Some(targets) = root.get("target") {
        for target in section(targets)?.values() {
            needed(section(target)?, &mut out)?;
        }
    }
    if let Some(workspace) = root.get("workspace") {
        let workspace = section(workspace)?;
        if let Some(members) = workspace.get("members") {
            let Node::List(members) = members else { return None };
            members.iter().try_for_each(|member| text(member).map(drop))?;
        }
        if let Some(shared) = workspace.get("dependencies") {
            for (name, spec) in section(shared)? {
                match spec {
                    Node::Table(spec) => {
                        if let Some(path) = spec.get("path") {
                            out.workspace_paths.insert(name.clone(), text(path)?.to_string());
                        }
                    }
                    spec => {
                        text(spec)?;
                    }
                }
            }
        }
    } else if package.is_none() && !out.deps.is_empty() {
        return None;
    }
    Some(out)
}

pub(crate) fn build(manifests: &[(String, String)]) -> (Graph, Vec<String>) {
    let mut graph = Graph::default();
    let mut unreadable = Vec::new();
    let mut names: BTreeMap<String, String> = BTreeMap::new();
    let mut npm: Vec<(String, Vec<String>)> = Vec::new();
    let mut crates: Vec<(String, CargoManifest)> = Vec::new();
    for (path, text) in manifests {
        let dir = parent(path).to_string();
        if path.ends_with("package.json") {
            let Ok(Value::Object(json)) = serde_json::from_str::<Value>(text) else {
                unreadable.push(path.clone());
                continue;
            };
            let name = json.get("name").and_then(Value::as_str);
            let needs: Vec<String> = NPM_KEYS.iter().filter_map(|k| json.get(*k).and_then(Value::as_object)).flat_map(|m| m.keys().cloned()).collect();
            if name.is_none() && needs.is_empty() {
                continue;
            }
            let package = graph.packages.entry(dir.clone()).or_default();
            if let Some(name) = name {
                package.name = name.to_string();
                names.insert(name.to_string(), dir.clone());
            }
            npm.push((dir, needs));
        } else {
            match cargo(text) {
                Some(manifest) => crates.push((dir, manifest)),
                None => unreadable.push(path.clone()),
            }
        }
    }
    let mut workspaces: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for (dir, manifest) in &crates {
        if !manifest.workspace_paths.is_empty() {
            workspaces.insert(dir.clone(), manifest.workspace_paths.iter().map(|(k, v)| (k.clone(), join(dir, v))).collect());
        }
        if let Some(name) = &manifest.name {
            graph.packages.entry(dir.clone()).or_default().name = name.clone();
        }
    }
    for (dir, needs) in npm {
        let found: Vec<String> = needs.iter().filter_map(|n| names.get(n).cloned()).collect();
        graph.packages.entry(dir).or_default().needs.extend(found);
    }
    for (dir, manifest) in crates {
        if manifest.name.is_none() {
            continue;
        }
        let found: Vec<String> = manifest
            .deps
            .iter()
            .filter_map(|dep| match dep {
                CargoDep::Path(path) => Some(join(&dir, path)),
                CargoDep::Workspace(name) => {
                    let mut at = dir.as_str();
                    loop {
                        if let Some(path) = workspaces.get(at).and_then(|w| w.get(name)) {
                            break Some(path.clone());
                        }
                        if at.is_empty() {
                            break None;
                        }
                        at = parent(at);
                    }
                }
            })
            .collect();
        graph.packages.entry(dir).or_default().needs.extend(found);
    }
    (graph, unreadable)
}

impl Graph {
    pub(crate) fn union(mut self, other: Graph) -> Graph {
        for (dir, package) in other.packages {
            let own = self.packages.entry(dir).or_default();
            if own.name.is_empty() {
                own.name = package.name;
            }
            own.needs.extend(package.needs);
        }
        self
    }

    pub(crate) fn package_of(&self, path: &str) -> Option<&str> {
        let mut dir = parent(path);
        loop {
            if let Some((found, _)) = self.packages.get_key_value(dir) {
                return Some(found);
            }
            if dir.is_empty() {
                return None;
            }
            dir = parent(dir);
        }
    }

    pub(crate) fn dir_of(&self, name: &str) -> Option<&str> {
        self.packages.iter().find(|(_, p)| p.name == name).map(|(dir, _)| dir.as_str())
    }

    fn label(&self, dir: &str) -> String {
        match self.packages.get(dir) {
            Some(package) if !package.name.is_empty() => package.name.clone(),
            _ => dir.to_string(),
        }
    }

    pub(crate) fn chain(&self, consumer: &str, needed: &str) -> Option<Vec<String>> {
        let mut came_from: BTreeMap<&str, &str> = BTreeMap::new();
        let mut queue = VecDeque::from([consumer]);
        while let Some(at) = queue.pop_front() {
            for next in self.packages.get(at).into_iter().flat_map(|p| &p.needs) {
                if next == consumer || came_from.contains_key(next.as_str()) {
                    continue;
                }
                came_from.insert(next, at);
                if next == needed {
                    let mut path = vec![self.label(needed)];
                    let mut step = needed;
                    while let Some(&previous) = came_from.get(step) {
                        path.push(self.label(previous));
                        step = previous;
                    }
                    return Some(path);
                }
                queue.push_back(next);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::cargo;
    use std::path::{Path, PathBuf};

    fn needs(source: &str) -> Option<Vec<String>> {
        let found = cargo(source)?;
        Some(found.deps.iter().map(|dep| format!("{dep:?}")).collect())
    }

    #[test]
    fn each_form_of_the_toml_text_is_read() {
        let path = Some(vec!["Path(\"../a\")".to_string()]);
        let head = "[package]\nname = \"b\"\n";
        for tail in [
            "[dependencies]\na = { path = \"../a\" }\n",
            "[dependencies]\r\na = { path = '../a' } # note\r\n",
            "[dependencies.a]\npath = \"../a\"\n",
            "[dev-dependencies]\na.path = \"../a\"\n",
            "[build_dependencies]\n\"a\" . \"path\" = \"..\\u002Fa\"\n",
            "[ dependencies ]\na={version=\"1\",path=\"../a\",features=[\n  \"x\", # y\n  \"z\",\n]}\n",
            "[dependencies]\na = {\n  path = \"../a\",\n}\n",
            "[target.'cfg(any(unix, windows))'.dependencies]\na = { path = \"../a\" }\n",
            "[target.x86_64-unknown-linux-gnu.dependencies.a]\npath = \"../a\"\n",
            "[dependencies]\nrenamed = { package = \"a\", path = \"../a\" }\n",
            "[dependencies]\na = { path = \"\"\"\n../a\"\"\" }\nc = '1'\n",
            "[dependencies]\na = { path = '''../a''' }\n",
            "[dependencies]\na = { path = \"\"\"..\\\n   /a\"\"\" }\n",
            "[[bin]]\nname = \"x\"\n[[bin]]\nname = \"y\"\n[dependencies]\na = { path = \"../a\" }\n",
            "[package.metadata]\nwhen = 1979-05-27 07:32:00\nfloat = -1.5e+3\nhex = 0xdead_BEEF\nnot = nan\nmixed = [1, \"a\", [{ x = true }]]\n[dependencies]\na = { path = \"../a\" }\n",
            "description = \"\"\"a \"quoted\" word\"\"\"\"\n[dependencies]\na = { path = \"../a\" }\n",
        ] {
            assert_eq!(needs(&format!("{head}{tail}")), path, "{tail}");
        }
        assert_eq!(needs("package = { name = \"b\" }\ndependencies.a.path = \"../a\"\n"), path);
        assert_eq!(needs("\u{feff}[package]\nname = \"b\"\n[dependencies]\na = { path = \"../a\" }"), path);
        let shared = Some(vec!["Workspace(\"a\")".to_string()]);
        for tail in ["a.workspace = true\n", "a = { workspace = true, features = [] }\n", "[dependencies.a]\nworkspace = true\n"] {
            assert_eq!(needs(&format!("{head}[dependencies]\n{tail}")), shared, "{tail}");
        }
        let root = cargo("[workspace]\nmembers = [\n  \"x/*\",\n]\n[workspace.dependencies]\na = { path = \"a\" }\nc = \"1\"\n[workspace.dependencies.d]\npath = \"d\"\n").expect("a workspace");
        assert_eq!(root.workspace_paths.keys().collect::<Vec<_>>(), ["a", "d"]);
        assert_eq!(needs(""), Some(Vec::new()));
    }

    #[test]
    fn a_text_that_is_not_understood_or_not_closed_is_not_called_empty() {
        for source in [
            "[package]\nname = \"b\"\n[dependencies]\na = { path = \"../a\"\n",
            "[package]\nname = \"b\"\n[dependencies\n",
            "[package]\nname = \"b\n",
            "[package]\nname = \"b\"\n[features]\nx = [\"y\",\n",
            "[package]\nname = \"b\"\n[dependencies]\na = { path = ../a }\n",
            "[package]\nname = \"b\"\n[dependencies]\na\n",
            "[package]\nname = \"b\"\n[dependencies]\na = \"1\" b = \"2\"\n",
            "[package]\nname = \"b\"\n<<<<<<< HEAD\n",
            "[package]\nname = \"b\"\nname = \"c\"\n",
            "[package]\nname = \"b\"\n[package]\n",
            "[package]\nversion = \"1\"\n",
            "[package]\nname.workspace = true\n",
            "[package]\nname = \"b\"\n[dependencies]\na = { path = 1 }\n",
            "[package]\nname = \"b\"\n[dependencies]\na = { workspace = \"yes\" }\n",
            "[package]\nname = \"b\"\ndescription = \"\"\"open\n[dependencies]\n",
            "[workspace]\nmembers = \"x\"\n",
            "[dependencies]\na = { path = \"../a\" }\n",
        ] {
            assert_eq!(needs(source), None, "{source}");
        }
    }

    fn manifests(dir: &Path, found: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let Ok(kind) = entry.file_type() else { continue };
            let name = entry.file_name();
            if kind.is_dir() && !["target", "node_modules", ".git", "worktrees"].iter().any(|skipped| name == *skipped) {
                manifests(&entry.path(), found);
            } else if kind.is_file() && name == "Cargo.toml" {
                found.push(entry.path());
            }
        }
    }

    #[test]
    #[ignore]
    fn the_manifests_of_this_machine_are_read() {
        let home = std::env::var_os("CARGO_HOME").map_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cargo"), PathBuf::from);
        let repository = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(4).expect("the repository");
        for (what, top) in [("repository", repository.to_path_buf()), ("registry", home.join("registry").join("src"))] {
            let mut found = Vec::new();
            manifests(&top, &mut found);
            let refused: Vec<&PathBuf> = found.iter().filter(|path| std::fs::read_to_string(path).is_ok_and(|text| cargo(&text).is_none())).collect();
            println!("{what}: {} read, {} refused: {refused:#?}", found.len(), refused.len());
        }
    }
}
