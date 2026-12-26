use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const NPM_KEYS: [&str; 3] = ["dependencies", "devDependencies", "peerDependencies"];
const CARGO_TABLES: [&str; 3] = ["dependencies", "dev-dependencies", "build-dependencies"];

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

fn unquote(text: &str) -> &str {
    text.trim().trim_matches(|c| c == '"' || c == '\'')
}

fn inline_value<'a>(table: &'a str, key: &str) -> Option<&'a str> {
    table.trim().trim_start_matches('{').trim_end_matches('}').split(',').find_map(|pair| {
        let (name, value) = pair.split_once('=')?;
        (name.trim() == key).then(|| unquote(value))
    })
}

#[derive(Clone)]
enum Table {
    Package,
    Deps,
    WorkspaceDeps,
    OneDep(String),
    OneWorkspaceDep(String),
    Other,
}

fn table(header: &str) -> Table {
    if header == "package" {
        return Table::Package;
    }
    if header == "workspace.dependencies" {
        return Table::WorkspaceDeps;
    }
    if let Some(name) = header.strip_prefix("workspace.dependencies.") {
        return Table::OneWorkspaceDep(unquote(name).to_string());
    }
    let own = match header.strip_prefix("target.") {
        Some(rest) => CARGO_TABLES.iter().find_map(|t| rest.rfind(&format!(".{t}")).map(|i| &rest[i + 1..])).unwrap_or(""),
        None => header,
    };
    for kind in CARGO_TABLES {
        if own == kind {
            return Table::Deps;
        }
        if let Some(name) = own.strip_prefix(kind).and_then(|r| r.strip_prefix('.')) {
            return Table::OneDep(unquote(name).to_string());
        }
    }
    Table::Other
}

fn cargo(text: &str) -> CargoManifest {
    let mut out = CargoManifest::default();
    let mut at = Table::Other;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            at = table(line.split('#').next().unwrap_or("").trim().trim_matches(|c| c == '[' || c == ']'));
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        let (key, value) = (key.trim(), value.trim());
        match &at {
            Table::Package if key == "name" => out.name = Some(unquote(value).to_string()),
            Table::Deps => {
                if let Some(name) = key.strip_suffix(".workspace") {
                    out.deps.push(CargoDep::Workspace(unquote(name).to_string()));
                } else if key.ends_with(".path") {
                    out.deps.push(CargoDep::Path(unquote(value).to_string()));
                } else if let Some(path) = inline_value(value, "path") {
                    out.deps.push(CargoDep::Path(path.to_string()));
                } else if inline_value(value, "workspace") == Some("true") {
                    out.deps.push(CargoDep::Workspace(unquote(key).to_string()));
                }
            }
            Table::OneDep(_) if key == "path" => out.deps.push(CargoDep::Path(unquote(value).to_string())),
            Table::OneDep(name) if key == "workspace" => out.deps.push(CargoDep::Workspace(name.clone())),
            Table::WorkspaceDeps => {
                if let Some(name) = key.strip_suffix(".path") {
                    out.workspace_paths.insert(unquote(name).to_string(), unquote(value).to_string());
                } else if let Some(path) = inline_value(value, "path") {
                    out.workspace_paths.insert(unquote(key).to_string(), path.to_string());
                }
            }
            Table::OneWorkspaceDep(name) if key == "path" => {
                out.workspace_paths.insert(name.clone(), unquote(value).to_string());
            }
            _ => {}
        }
    }
    out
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
            crates.push((dir, cargo(text)));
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
