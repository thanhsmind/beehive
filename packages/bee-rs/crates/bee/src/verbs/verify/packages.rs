use super::toml::{self, Node, Table};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;

const NPM_KEYS: [&str; 4] = ["dependencies", "devDependencies", "peerDependencies", "optionalDependencies"];
const NPM_PATHS: [&str; 2] = ["file:", "portal:"];
const LINK_HOPS: usize = 40;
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

pub(crate) enum Kind {
    Absent,
    Folder,
    File,
}

pub(crate) enum Manifest {
    Absent,
    Unclear,
    Text(String),
}

pub(crate) enum Link {
    No,
    To(String),
    Lost,
}

pub(crate) trait Source {
    fn kind(&self, path: &str) -> Kind;
    fn link(&self, path: &str) -> Link;
    fn manifest(&self, path: &str) -> Manifest;
    fn tops(&self) -> Vec<PathBuf>;
    fn left_out(&self, path: &str) -> bool;
    fn outside(&self) -> Vec<(String, String)>;
}

#[derive(Debug, Clone)]
enum Spec {
    Elsewhere,
    Path(String),
    Link(String),
    Workspace(String),
    Named(String, bool),
}

#[derive(Debug, PartialEq)]
enum State {
    Resolved(String),
    Outside,
    Unclear,
}

#[derive(Debug, Default)]
struct Workspace {
    members: Vec<String>,
    exclude: Vec<String>,
    shared: BTreeMap<String, Spec>,
}

#[derive(Debug, Default)]
struct CargoManifest {
    name: Option<String>,
    deps: Vec<(String, Spec)>,
    patches: Vec<(String, Spec)>,
    root_at: Option<String>,
    workspace: Option<Workspace>,
}

#[derive(Debug, Default)]
struct NpmManifest {
    name: Option<String>,
    deps: Vec<(String, Spec)>,
    overrides: Vec<(String, Spec)>,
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

fn texts(node: Option<&Node>) -> Option<Vec<String>> {
    match node {
        None => Some(Vec::new()),
        Some(Node::List(all)) => all.iter().map(|one| text(one).map(str::to_string)).collect(),
        Some(_) => None,
    }
}

fn spec(name: &str, node: &Node) -> Option<Spec> {
    let Node::Table(table) = node else { return text(node).map(|_| Spec::Elsewhere) };
    match (table.get("path"), table.get("workspace")) {
        (Some(path), _) => Some(Spec::Path(text(path)?.to_string())),
        (None, Some(Node::Flag(true))) => Some(Spec::Workspace(name.to_string())),
        (None, Some(_)) => None,
        (None, None) => ["version", "git", "registry", "registry-index"].iter().any(|key| table.contains_key(*key)).then_some(Spec::Elsewhere),
    }
}

fn specs(node: &Node, out: &mut Vec<(String, Spec)>) -> Option<()> {
    for (name, one) in section(node)? {
        out.push((name.clone(), spec(name, one)?));
    }
    Some(())
}

fn scopes(root: &Table) -> Option<Vec<&Table>> {
    let mut all = vec![root];
    if let Some(targets) = root.get("target") {
        for target in section(targets)?.values() {
            all.push(section(target)?);
        }
    }
    Some(all)
}

fn workspace(node: &Node) -> Option<Workspace> {
    let table = section(node)?;
    let mut out = Workspace { members: texts(table.get("members"))?, exclude: texts(table.get("exclude"))?, shared: BTreeMap::new() };
    if let Some(shared) = table.get("dependencies") {
        for (name, one) in section(shared)? {
            let found = match one {
                Node::Table(spec) => match spec.get("path") {
                    Some(path) => Spec::Path(text(path)?.to_string()),
                    None => Spec::Elsewhere,
                },
                one => text(one).map(|_| Spec::Elsewhere)?,
            };
            out.shared.insert(name.clone(), found);
        }
    }
    Some(out)
}

fn cargo(source: &str) -> Option<CargoManifest> {
    let root = toml::parse(source)?;
    let mut out = CargoManifest::default();
    if let Some(package) = root.get("package").or_else(|| root.get("project")) {
        let package = section(package)?;
        out.name = Some(text(package.get("name")?)?.to_string());
        if let Some(at) = package.get("workspace") {
            out.root_at = Some(text(at)?.to_string());
        }
    }
    out.workspace = match root.get("workspace") {
        Some(node) => Some(workspace(node)?),
        None => None,
    };
    let mut named = false;
    for scope in scopes(&root)? {
        for key in CARGO_TABLES {
            if let Some(table) = scope.get(key) {
                named = true;
                specs(table, &mut out.deps)?;
            }
        }
    }
    if out.name.is_none() && (out.workspace.is_none() || named) {
        return None;
    }
    if let Some(sources) = root.get("patch") {
        for table in section(sources)?.values() {
            specs(table, &mut out.patches)?;
        }
    }
    if let Some(table) = root.get("replace") {
        specs(table, &mut out.patches)?;
    }
    Some(out)
}

fn npm(source: &str) -> Result<NpmManifest, String> {
    let Ok(Value::Object(json)) = serde_json::from_str::<Value>(source) else { return Err("is not a JSON object".to_string()) };
    let unreadable = |key: &str| format!("is a package.json whose {key} bee cannot read reliably");
    let mut out = NpmManifest { name: json.get("name").and_then(Value::as_str).map(str::to_string), deps: Vec::new(), overrides: Vec::new() };
    let pnpm = json.get("pnpm").and_then(|pnpm| pnpm.get("overrides"));
    for (key, found) in [("overrides", json.get("overrides")), ("resolutions", json.get("resolutions")), ("pnpm.overrides", pnpm)] {
        match found {
            None | Some(Value::Null) => {}
            Some(Value::Object(map)) => local_sources(map, &mut out.overrides).ok_or_else(|| unreadable(key))?,
            Some(_) => return Err(unreadable(key)),
        }
    }
    for key in NPM_KEYS {
        let map = match json.get(key) {
            None | Some(Value::Null) => continue,
            Some(Value::Object(map)) => map,
            Some(_) => return Err(unreadable(key)),
        };
        for (name, value) in map {
            let value = value.as_str().ok_or_else(|| unreadable(key))?;
            out.deps.push((name.clone(), npm_spec(name, value)));
        }
    }
    Ok(out)
}

fn local_sources(map: &serde_json::Map<String, Value>, out: &mut Vec<(String, Spec)>) -> Option<()> {
    for (name, value) in map {
        match value {
            Value::Object(inner) => local_sources(inner, out)?,
            value => {
                let spec = npm_spec(name, value.as_str()?);
                if matches!(spec, Spec::Path(_) | Spec::Link(_)) {
                    out.push((name.clone(), spec));
                }
            }
        }
    }
    Some(())
}

fn npm_spec(name: &str, value: &str) -> Spec {
    if let Some(path) = value.strip_prefix("link:") {
        return Spec::Link(path.to_string());
    }
    if let Some(path) = NPM_PATHS.iter().find_map(|scheme| value.strip_prefix(scheme)) {
        return Spec::Path(path.to_string());
    }
    let bare = value.strip_prefix("workspace:").unwrap_or(value);
    let is_path = matches!(bare, "." | "..") || ["/", "./", "../", "~/"].iter().any(|start| bare.starts_with(start));
    if is_path {
        return Spec::Path(bare.to_string());
    }
    match value.strip_prefix("workspace:") {
        Some(_) => Spec::Named(bare.rfind('@').filter(|at| *at > 0).map_or(name, |at| &bare[..at]).to_string(), true),
        None => Spec::Named(name.to_string(), false),
    }
}

fn outside_names(source: &dyn Source) -> BTreeMap<String, BTreeSet<String>> {
    let mut names: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (path, text) in source.outside() {
        let Ok(json) = serde_json::from_str::<Value>(&text) else { continue };
        if let Some(name) = json.get("name").and_then(Value::as_str) {
            names.entry(name.to_string()).or_default().insert(parent(&path).to_string());
        }
    }
    names
}

fn under(dir: &str, base: &str) -> bool {
    base.is_empty() || dir == base || dir.strip_prefix(base).is_some_and(|rest| rest.starts_with('/'))
}

fn excluded(workspace: &Workspace, root: &str, dir: &str) -> Option<bool> {
    let mut out = false;
    for entry in &workspace.exclude {
        match entry.find(['*', '?', '[']) {
            Some(end) => {
                let fixed = entry[..end].rsplit_once('/').map_or("", |(fixed, _)| fixed);
                if under(dir, &join(root, fixed)) {
                    return None;
                }
            }
            None => out |= under(dir, &join(root, entry)),
        }
    }
    Some(out && !workspace.members.iter().any(|member| under(dir, &join(root, member))))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Eco {
    Npm,
    Cargo,
}

impl Eco {
    fn file(self) -> &'static str {
        match self {
            Eco::Npm => "package.json",
            Eco::Cargo => "Cargo.toml",
        }
    }

    fn manifest(self, dir: &str) -> String {
        join(dir, self.file())
    }
}

enum Loaded<T> {
    Absent,
    Unclear,
    Read(Rc<T>),
}

impl<T> Clone for Loaded<T> {
    fn clone(&self) -> Loaded<T> {
        match self {
            Loaded::Absent => Loaded::Absent,
            Loaded::Unclear => Loaded::Unclear,
            Loaded::Read(found) => Loaded::Read(found.clone()),
        }
    }
}

enum Walked {
    Unclear,
    Outside,
    At(String),
}

struct Loader<'a> {
    source: &'a dyn Source,
    cargo: BTreeMap<String, Loaded<CargoManifest>>,
    npm: BTreeMap<String, Loaded<NpmManifest>>,
    unreadable: BTreeMap<String, String>,
    queue: VecDeque<(Eco, String)>,
    queued: BTreeSet<(Eco, String)>,
    around: BTreeSet<(String, String)>,
}

fn unreliable(name: &str) -> String {
    format!("is a Cargo.toml that bee cannot read reliably{name}; a file that must stay broken, such as a template or a fixture, needs another name on the default branch, for example Cargo.toml.in")
}

fn components(path: &Path) -> Vec<String> {
    path.components().filter_map(|part| match part {
        std::path::Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
        _ => None,
    }).collect()
}

fn settled(path: &Path) -> PathBuf {
    for base in path.ancestors() {
        if let Ok(real) = base.canonicalize() {
            return crate::path_identity::strip_root_lexical(path, base).map_or_else(|| path.to_path_buf(), |rest| real.join(rest));
        }
    }
    path.to_path_buf()
}

impl<'a> Loader<'a> {
    fn new(source: &'a dyn Source) -> Loader<'a> {
        Loader { source, cargo: BTreeMap::new(), npm: BTreeMap::new(), unreadable: BTreeMap::new(), queue: VecDeque::new(), queued: BTreeSet::new(), around: BTreeSet::new() }
    }

    fn flag(&mut self, path: String, why: String) {
        self.unreadable.entry(path).or_insert(why);
    }

    fn parsed_cargo(&mut self, dir: &str, source: &str) -> Loaded<CargoManifest> {
        let found = match cargo(source) {
            Some(manifest) => Loaded::Read(Rc::new(manifest)),
            None => {
                self.flag(Eco::Cargo.manifest(dir), unreliable(""));
                Loaded::Unclear
            }
        };
        self.cargo.insert(dir.to_string(), found.clone());
        found
    }

    fn parsed_npm(&mut self, dir: &str, source: &str) -> Loaded<NpmManifest> {
        let found = match npm(source) {
            Ok(manifest) => Loaded::Read(Rc::new(manifest)),
            Err(why) => {
                self.flag(Eco::Npm.manifest(dir), why);
                Loaded::Unclear
            }
        };
        self.npm.insert(dir.to_string(), found.clone());
        found
    }

    fn cargo_at(&mut self, dir: &str) -> Loaded<CargoManifest> {
        if let Some(found) = self.cargo.get(dir) {
            return found.clone();
        }
        let found = match self.source.manifest(&Eco::Cargo.manifest(dir)) {
            Manifest::Text(source) => return self.parsed_cargo(dir, &source),
            Manifest::Absent => Loaded::Absent,
            Manifest::Unclear => Loaded::Unclear,
        };
        self.cargo.insert(dir.to_string(), found.clone());
        found
    }

    fn npm_at(&mut self, dir: &str) -> Loaded<NpmManifest> {
        if let Some(found) = self.npm.get(dir) {
            return found.clone();
        }
        let found = match self.source.manifest(&Eco::Npm.manifest(dir)) {
            Manifest::Text(source) => return self.parsed_npm(dir, &source),
            Manifest::Absent => Loaded::Absent,
            Manifest::Unclear => Loaded::Unclear,
        };
        self.npm.insert(dir.to_string(), found.clone());
        found
    }

    fn enqueue(&mut self, eco: Eco, dir: &str) {
        if self.queued.insert((eco, dir.to_string())) {
            self.queue.push_back((eco, dir.to_string()));
        }
    }

    fn walk(&self, from: &str, rel: &str) -> Walked {
        let tops = self.source.tops();
        let Some(top) = tops.first().map(|top| components(top)) else { return Walked::Unclear };
        let mut at: Vec<String> = top.iter().cloned().chain(from.split('/').filter(|p| !p.is_empty()).map(str::to_string)).collect();
        let mut rest: VecDeque<String> = VecDeque::new();
        let mut next = Some(rel.to_string());
        let mut hops = 0;
        loop {
            if let Some(path) = next.take() {
                let path = if path.starts_with('/') {
                    let real = settled(Path::new(&path));
                    let Some(inner) = tops.iter().find_map(|top| crate::path_identity::strip_root_lexical(&real, top)) else { return Walked::Outside };
                    at = top.clone();
                    components(inner).join("/")
                } else {
                    path
                };
                path.split('/').rev().for_each(|part| rest.push_front(part.to_string()));
            }
            let Some(part) = rest.pop_front() else { break };
            match part.as_str() {
                "" | "." => {}
                ".." => {
                    at.pop();
                }
                _ => {
                    at.push(part);
                    if at.len() <= top.len() || !at.starts_with(&top) {
                        continue;
                    }
                    match self.source.link(&at[top.len()..].join("/")) {
                        Link::No => {}
                        Link::Lost => return Walked::Unclear,
                        Link::To(target) => {
                            hops += 1;
                            if hops > LINK_HOPS {
                                return Walked::Unclear;
                            }
                            at.pop();
                            next = Some(target);
                        }
                    }
                }
            }
        }
        match at.starts_with(&top) {
            true => Walked::At(at[top.len()..].join("/")),
            false => Walked::Outside,
        }
    }

    fn folder(&mut self, eco: Eco, from: &str, rel: &str, link: bool) -> State {
        let dir = match self.walk(from, rel) {
            Walked::At(dir) => dir,
            Walked::Outside => return State::Outside,
            Walked::Unclear => return State::Unclear,
        };
        match self.source.kind(&dir) {
            Kind::Absent if eco == Eco::Cargo && !self.source.left_out(&dir) => return State::Unclear,
            Kind::Absent => return State::Outside,
            Kind::File if eco == Eco::Npm => return self.node(parent(&dir)),
            Kind::File => return State::Unclear,
            Kind::Folder => {}
        }
        let read = match eco {
            Eco::Cargo => matches!(self.cargo_at(&dir), Loaded::Read(found) if found.name.is_some()),
            Eco::Npm => match self.npm_at(&dir) {
                Loaded::Read(found) if found.name.is_some() => true,
                Loaded::Read(_) => return self.node(&dir),
                Loaded::Absent if link => return self.node(&dir),
                _ => false,
            },
        };
        if !read {
            return State::Unclear;
        }
        self.enqueue(eco, &dir);
        State::Resolved(dir)
    }

    fn package_at(&mut self, dir: &str) -> Result<Option<(Eco, bool)>, ()> {
        match self.npm_at(dir) {
            Loaded::Unclear => return Err(()),
            Loaded::Read(found) if found.name.is_some() || !found.deps.is_empty() => return Ok(Some((Eco::Npm, found.name.is_some()))),
            _ => {}
        }
        match self.cargo_at(dir) {
            Loaded::Unclear => Err(()),
            Loaded::Read(found) if found.name.is_some() => Ok(Some((Eco::Cargo, true))),
            _ => Ok(None),
        }
    }

    fn node(&mut self, dir: &str) -> State {
        let Ok(own) = self.package_at(dir) else { return State::Unclear };
        if let Some((eco, named)) = own {
            self.enqueue(eco, dir);
            if named {
                return State::Resolved(dir.to_string());
            }
        }
        let mut at = dir;
        while !at.is_empty() {
            at = parent(at);
            let Ok(found) = self.package_at(at) else { return State::Unclear };
            if let Some((eco, _)) = found {
                self.enqueue(eco, at);
                self.around.insert((dir.to_string(), at.to_string()));
                break;
            }
        }
        State::Resolved(dir.to_string())
    }

    fn state(&mut self, eco: Eco, from: &str, spec: &Spec) -> State {
        match spec {
            Spec::Elsewhere | Spec::Named(..) => State::Outside,
            Spec::Path(path) => self.folder(eco, from, path, false),
            Spec::Link(path) => self.folder(eco, from, path, true),
            Spec::Workspace(name) => {
                let Ok(Some(root)) = self.root_of(from) else { return State::Unclear };
                let Loaded::Read(manifest) = self.cargo_at(&root) else { return State::Unclear };
                match manifest.workspace.as_ref().and_then(|w| w.shared.get(name)) {
                    Some(Spec::Path(path)) => self.folder(eco, &root, path, false),
                    Some(_) => State::Outside,
                    None => State::Unclear,
                }
            }
        }
    }

    fn named_root(&mut self, from: &str, rel: &str) -> Result<Option<String>, ()> {
        let Walked::At(root) = self.walk(from, rel) else { return Err(()) };
        match self.cargo_at(&root) {
            Loaded::Read(found) if found.workspace.is_some() => Ok(Some(root)),
            _ => Err(()),
        }
    }

    fn root_of(&mut self, dir: &str) -> Result<Option<String>, ()> {
        if let Loaded::Read(own) = self.cargo_at(dir) {
            if own.workspace.is_some() {
                return Ok(Some(dir.to_string()));
            }
            if let Some(at) = &own.root_at {
                return self.named_root(dir, at);
            }
        }
        let mut above = dir;
        while !above.is_empty() {
            above = parent(above);
            match self.cargo_at(above) {
                Loaded::Absent => {}
                Loaded::Unclear => return Err(()),
                Loaded::Read(found) => match (&found.workspace, &found.root_at) {
                    (Some(workspace), _) => {
                        if !excluded(workspace, above, dir).ok_or(())? {
                            return Ok(Some(above.to_string()));
                        }
                    }
                    (None, Some(at)) => return self.named_root(above, at),
                    (None, None) => {}
                },
            }
        }
        Ok(None)
    }

    fn scope(&mut self, dir: &str) -> String {
        self.root_of(dir).ok().flatten().unwrap_or_else(|| dir.to_string())
    }
}

pub(crate) fn build(manifests: &[(String, String)], source: &dyn Source) -> (Graph, Vec<(String, String)>) {
    let mut loader = Loader::new(source);
    for (path, text) in manifests {
        let dir = parent(path);
        if path.ends_with("package.json") {
            loader.parsed_npm(dir, text);
            loader.enqueue(Eco::Npm, dir);
        } else {
            loader.parsed_cargo(dir, text);
            loader.enqueue(Eco::Cargo, dir);
        }
    }
    let mut graph = Graph::default();
    let mut names: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut by_name: Vec<(String, String, bool)> = Vec::new();
    let mut scopes: Vec<(String, String)> = Vec::new();
    let mut patched: BTreeSet<String> = BTreeSet::new();
    let mut patches: Vec<(String, String)> = Vec::new();
    let mut members: BTreeSet<String> = BTreeSet::new();
    let mut overridden: BTreeSet<String> = BTreeSet::new();
    let mut overrides: Vec<(String, String)> = Vec::new();
    let mut beside: Option<BTreeMap<String, BTreeSet<String>>> = None;
    let mut looked = 0;
    loop {
        while let Some((eco, dir)) = loader.queue.pop_front() {
            let (name, deps) = match eco {
                Eco::Npm => match loader.npm_at(&dir) {
                    Loaded::Read(found) if found.name.is_some() || !found.deps.is_empty() || !found.overrides.is_empty() => {
                        members.insert(dir.clone());
                        (found.name.clone(), found.deps.clone())
                    }
                    Loaded::Read(_) if manifests.iter().all(|(path, _)| *path != eco.manifest(&dir)) => (None, Vec::new()),
                    _ => continue,
                },
                Eco::Cargo => match loader.cargo_at(&dir) {
                    Loaded::Read(found) if found.name.is_some() => {
                        match loader.root_of(&dir) {
                            Ok(root) => scopes.push((dir.clone(), root.unwrap_or_else(|| dir.clone()))),
                            Err(()) => loader.flag(eco.manifest(&dir), unreliable(" (its workspace root)")),
                        }
                        (found.name.clone(), found.deps.clone())
                    }
                    _ => continue,
                },
            };
            let package = graph.packages.entry(dir.clone()).or_default();
            if let Some(name) = name {
                if eco == Eco::Npm {
                    names.entry(name.clone()).or_default().insert(dir.clone());
                }
                package.name = name;
            }
            for (dependency, spec) in deps {
                if let Spec::Named(name, member) = spec {
                    by_name.push((dir.clone(), name, member));
                    continue;
                }
                match loader.state(eco, &dir, &spec) {
                    State::Resolved(needed) => {
                        graph.packages.entry(needed.clone()).or_default();
                        graph.packages.entry(dir.clone()).or_default().needs.insert(needed);
                    }
                    State::Outside => {}
                    State::Unclear => {
                        let why = match eco {
                            Eco::Cargo => unreliable(&format!(" (dependency {dependency})")),
                            Eco::Npm => format!("is a package.json with a dependency that bee cannot resolve ({dependency})"),
                        };
                        loader.flag(eco.manifest(&dir), why);
                    }
                }
            }
        }
        let found: Vec<(String, Rc<CargoManifest>)> = loader
            .cargo
            .iter()
            .filter_map(|(dir, loaded)| match loaded {
                Loaded::Read(manifest) if !manifest.patches.is_empty() && !patched.contains(dir) => Some((dir.clone(), manifest.clone())),
                _ => None,
            })
            .collect();
        for (dir, manifest) in found {
            patched.insert(dir.clone());
            let scope = loader.scope(&dir);
            for (dependency, spec) in &manifest.patches {
                match loader.state(Eco::Cargo, &dir, spec) {
                    State::Resolved(needed) => patches.push((scope.clone(), needed)),
                    State::Outside => {}
                    State::Unclear => loader.flag(Eco::Cargo.manifest(&dir), unreliable(&format!(" (patch {dependency})"))),
                }
            }
        }
        let found: Vec<(String, Rc<NpmManifest>)> = loader
            .npm
            .iter()
            .filter_map(|(dir, loaded)| match loaded {
                Loaded::Read(manifest) if !manifest.overrides.is_empty() && !overridden.contains(dir) => Some((dir.clone(), manifest.clone())),
                _ => None,
            })
            .collect();
        for (dir, manifest) in found {
            overridden.insert(dir.clone());
            for (dependency, spec) in &manifest.overrides {
                match loader.state(Eco::Npm, &dir, spec) {
                    State::Resolved(needed) => overrides.push((dir.clone(), needed)),
                    State::Outside => {}
                    State::Unclear => loader.flag(Eco::Npm.manifest(&dir), format!("is a package.json with an override that bee cannot resolve ({dependency})")),
                }
            }
        }
        for (_, name, _) in &by_name[looked..] {
            for dir in beside.get_or_insert_with(|| outside_names(source)).get(name).into_iter().flatten() {
                loader.enqueue(Eco::Npm, dir);
            }
        }
        looked = by_name.len();
        if loader.queue.is_empty() {
            break;
        }
    }
    for (dir, name, member) in by_name {
        match names.get(&name) {
            Some(found) => graph.packages.entry(dir).or_default().needs.extend(found.iter().cloned()),
            None if member => loader.flag(Eco::Npm.manifest(&dir), format!("is a package.json with a workspace dependency that bee finds in no package.json ({name})")),
            None => {}
        }
    }
    for (dir, scope) in scopes {
        let needs = patches.iter().filter(|(of, _)| *of == scope).map(|(_, needed)| needed.clone());
        graph.packages.entry(dir).or_default().needs.extend(needs);
    }
    for dir in members {
        let needs: Vec<String> = overrides.iter().filter(|(of, _)| under(&dir, of)).map(|(_, needed)| needed.clone()).collect();
        for needed in &needs {
            graph.packages.entry(needed.clone()).or_default();
        }
        graph.packages.entry(dir).or_default().needs.extend(needs);
    }
    for (node, at) in &loader.around {
        for package in graph.packages.values_mut() {
            if package.needs.contains(node) {
                package.needs.insert(at.clone());
            }
        }
        graph.packages.entry(at.clone()).or_default().needs.insert(node.clone());
    }
    for (node, at) in &loader.around {
        let needs = graph.packages.entry(at.clone()).or_default().needs.clone();
        graph.packages.entry(node.clone()).or_default().needs.extend(needs);
    }
    (graph, loader.unreadable.into_iter().collect())
}

impl Graph {
    pub(crate) fn moved(self, place: impl Fn(&str) -> String) -> Graph {
        let packages = self.packages.into_iter().map(|(dir, package)| (place(&dir), Package { name: package.name, needs: package.needs.iter().map(|need| place(need)).collect() })).collect();
        Graph { packages }
    }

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
        Some(found.deps.iter().filter(|(_, spec)| !matches!(spec, super::Spec::Elsewhere)).map(|(_, spec)| format!("{spec:?}")).collect())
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
        let shared = root.workspace.expect("a workspace table").shared;
        assert_eq!(shared.iter().filter(|(_, spec)| matches!(spec, super::Spec::Path(_))).map(|(name, _)| name).collect::<Vec<_>>(), ["a", "d"]);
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
            "",
            "# only a comment\n",
            "[features]\nx = []\n",
            "[workspace]\n[dependencies]\n",
            "[workspace]\n[target.'cfg(unix)'.dev-dependencies]\na = \"1\"\n",
            "# note\r[package]\rname = \"b\"\r",
            "[package]\nname = \"b\"\n# note\r[dependencies]\na = { path = \"../a\" }\n",
            "[package]\nname = \"b\"\n[dependencies]\na = { features = [] }\n",
        ] {
            assert_eq!(needs(source), None, "{source}");
        }
    }

    struct Disk(PathBuf);

    impl super::Source for Disk {
        fn kind(&self, path: &str) -> super::Kind {
            match std::fs::metadata(self.0.join(path)) {
                Ok(found) if found.is_dir() => super::Kind::Folder,
                Ok(_) => super::Kind::File,
                Err(_) => super::Kind::Absent,
            }
        }

        fn link(&self, path: &str) -> super::Link {
            std::fs::read_link(self.0.join(path)).map_or(super::Link::No, |to| super::Link::To(to.to_string_lossy().into_owned()))
        }

        fn manifest(&self, path: &str) -> super::Manifest {
            std::fs::read_to_string(self.0.join(path)).map_or(super::Manifest::Absent, super::Manifest::Text)
        }

        fn tops(&self) -> Vec<PathBuf> {
            vec![self.0.clone()]
        }

        fn outside(&self) -> Vec<(String, String)> {
            Vec::new()
        }

        fn left_out(&self, _: &str) -> bool {
            false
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

    fn refused(top: &Path) -> (usize, Vec<String>) {
        let mut found = Vec::new();
        manifests(top, &mut found);
        let read: Vec<(String, String)> = found.iter().filter_map(|path| Some((crate::path_identity::strip_root_lexical(path, top)?.to_str()?.to_string(), std::fs::read_to_string(path).ok()?))).collect();
        let (_, unreadable) = super::build(&read, &Disk(top.to_path_buf()));
        (read.len(), unreadable.into_iter().map(|(path, why)| format!("{}/{path} {}", top.display(), why.split(';').next().unwrap_or_default())).collect())
    }

    #[test]
    #[ignore]
    fn the_manifests_of_this_machine_are_read() {
        let home = std::env::var_os("CARGO_HOME").map_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cargo"), PathBuf::from);
        let repository = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(4).expect("the repository").canonicalize().unwrap();
        let folders = |dir: &Path| std::fs::read_dir(dir).into_iter().flatten().flatten().map(|entry| entry.path()).filter(|path| path.is_dir()).collect::<Vec<_>>();
        let crates: Vec<PathBuf> = folders(&home.join("registry").join("src")).iter().flat_map(|index| folders(index)).collect();
        for (what, tops) in [("repository", vec![repository]), ("registry", crates)] {
            let (mut read, mut all) = (0, Vec::new());
            for top in tops {
                let (count, unread) = refused(&top.canonicalize().unwrap());
                read += count;
                all.extend(unread);
            }
            println!("{what}: {read} read, {} refused: {all:#?}", all.len());
        }
    }
}
