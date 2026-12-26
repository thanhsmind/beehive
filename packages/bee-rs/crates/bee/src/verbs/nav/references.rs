use super::backend::{self, Client};
use super::cursor::{self, Cursor};
use super::definition::{self, Declaration, Found, Place, Question};
use super::model::{Answer, Gap, Reason, Verdict};
use super::overview::{Outline, Symbol};
use super::text::{Region, Script, Source};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::PathBuf;

const SCANNED: usize = 500;
const LINES_NAMED: usize = 5;
const EXTENDED: usize = 20;
const ENDINGS: [&str; 8] = ["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];
const FRAMEWORK_ENDINGS: [&str; 4] = ["vue", "svelte", "astro", "mdx"];

struct Group {
    head: Value,
    uses: Vec<Value>,
}

#[derive(Default)]
struct Confirmed {
    loaded: Option<HashSet<String>>,
    spans: BTreeMap<String, BTreeMap<usize, usize>>,
    outside: usize,
    ignored: usize,
}

fn enclosing(outline: &Outline, at: usize) -> Option<&Symbol> {
    outline
        .symbols
        .iter()
        .filter(|s| s.from <= at && at < s.to)
        .filter(|s| !s.gives_way())
        .min_by_key(|s| (s.to - s.from, usize::MAX - s.depth))
}

fn ending(path: &str) -> &str {
    path.rsplit_once('.').map_or("", |(_, ending)| ending)
}

fn bare(path: &str) -> &str {
    match path.rsplit_once('.') {
        Some((stem, ending)) if ENDINGS.contains(&ending) => stem,
        _ => path,
    }
}

fn folder(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

fn joined(base: &str, spec: &str) -> Option<String> {
    let mut parts: Vec<&str> = base.split('/').filter(|part| !part.is_empty()).collect();
    for part in spec.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    Some(parts.join("/"))
}

struct Alias {
    pattern: String,
    targets: Vec<String>,
}

impl Alias {
    fn taken<'a>(&self, spec: &'a str) -> Option<&'a str> {
        match self.pattern.split_once('*') {
            Some((head, tail)) => spec.strip_prefix(head)?.strip_suffix(tail),
            None => (spec == self.pattern).then_some(""),
        }
    }
}

struct Module {
    file: String,
    bases: Vec<String>,
    aliases: Vec<Alias>,
    packages: Vec<String>,
    suffixed: bool,
}

fn read_json(client: &mut Client, name: &str) -> Option<Value> {
    let file = client.load(name).ok()?;
    serde_json::from_str(&Script::of(file.content.text.trim_start_matches('\u{feff}')).without_comments()).ok()
}

fn strings(value: &Value, found: &mut Vec<String>) {
    match value {
        Value::String(text) => found.push(text.clone()),
        Value::Array(items) => items.iter().for_each(|item| strings(item, found)),
        Value::Object(map) => map.values().for_each(|item| strings(item, found)),
        _ => {}
    }
}

impl Module {
    fn of(client: &mut Client, file: &str) -> Module {
        let mut module = Module { file: file.to_string(), bases: Vec::new(), aliases: Vec::new(), packages: Vec::new(), suffixed: false };
        let mut configs: Vec<String> = backend::project_configs(&client.listed).into_iter().cloned().collect();
        let mut at = 0;
        while at < configs.len() {
            let name = configs[at].clone();
            at += 1;
            let Some(value) = read_json(client, &name) else { continue };
            let mut extended = Vec::new();
            strings(&value["extends"], &mut extended);
            for base in extended.iter().filter(|base| base.starts_with('.')) {
                let found = joined(folder(&name), base)
                    .into_iter()
                    .flat_map(|base| [base.clone(), format!("{base}.json")])
                    .find(|base| client.listed.contains(base));
                if let Some(found) = found.filter(|found| !configs.contains(found) && configs.len() < at + EXTENDED) {
                    configs.push(found);
                }
            }
            let options = &value["compilerOptions"];
            let mut suffixes = Vec::new();
            strings(&options["moduleSuffixes"], &mut suffixes);
            module.suffixed |= suffixes.iter().any(|suffix| !suffix.is_empty());
            let base = options["baseUrl"].as_str().and_then(|base| joined(folder(&name), base));
            let under = base.clone().unwrap_or_else(|| folder(&name).to_string());
            module.bases.extend(base);
            for (pattern, held) in options["paths"].as_object().into_iter().flatten() {
                let mut targets = Vec::new();
                strings(held, &mut targets);
                let targets = targets.iter().filter_map(|target| joined(&under, target)).collect();
                module.aliases.push(Alias { pattern: pattern.clone(), targets });
            }
        }
        let mut above = folder(file).to_string();
        loop {
            let manifest = if above.is_empty() { "package.json".to_string() } else { format!("{above}/package.json") };
            if client.listed.contains(&manifest)
                && let Some(value) = read_json(client, &manifest)
            {
                module.packages.extend(value["name"].as_str().map(str::to_string));
                for (pattern, held) in value["imports"].as_object().into_iter().flatten() {
                    let mut targets = Vec::new();
                    strings(held, &mut targets);
                    let targets = targets.iter().filter_map(|target| joined(&above, target)).collect();
                    module.aliases.push(Alias { pattern: pattern.clone(), targets });
                }
            }
            if above.is_empty() {
                break;
            }
            above = folder(&above).to_string();
        }
        module
    }

    fn index(&self) -> bool {
        bare(&self.file).rsplit('/').next() == Some("index")
    }

    fn name(&self) -> &str {
        let stem = bare(&self.file);
        let stem = if self.index() && !folder(stem).is_empty() { folder(stem) } else { stem };
        stem.rsplit('/').next().unwrap_or(stem)
    }

    fn is(&self, path: &str) -> bool {
        let stem = bare(&self.file);
        path == self.file || path == stem || bare(path) == stem || (self.index() && path == folder(stem))
    }

    fn named_by(&self, importer: &str, spec: &str) -> bool {
        let spec = spec.split(['?', '#']).next().filter(|s| !s.is_empty()).unwrap_or(spec);
        if spec == "." || spec == ".." || spec.starts_with("./") || spec.starts_with("../") {
            return joined(folder(importer), spec).is_some_and(|path| self.is(&path));
        }
        if self.bases.iter().filter_map(|base| joined(base, spec)).any(|path| self.is(&path)) {
            return true;
        }
        let aliased = self.aliases.iter().any(|alias| {
            alias.taken(spec).is_some_and(|taken| alias.targets.iter().any(|target| self.is(&target.replace('*', taken))))
        });
        if aliased {
            return true;
        }
        if self.packages.iter().any(|name| spec.strip_prefix(name.as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))) {
            return true;
        }
        let parts: Vec<&str> = spec.split('/').collect();
        let marked = spec.starts_with(['@', '~', '#', '$']);
        let tails = [Some(&parts[..]), marked.then(|| &parts[1..])];
        tails.into_iter().flatten().filter(|tail| tail.len() > usize::from(!marked)).any(|tail| {
            let tail = tail.join("/");
            let stem = bare(&self.file);
            let ends = |path: &str| path == bare(&tail) || path.ends_with(&format!("/{}", bare(&tail)));
            ends(stem) || (self.index() && ends(folder(stem)))
        })
    }

    fn patterns(&self) -> Vec<String> {
        let mut found = vec![self.name().to_string()];
        if self.index() {
            for near in [".", "..", "./", "../"] {
                found.extend([format!("'{near}'"), format!("\"{near}\"")]);
            }
        }
        for alias in &self.aliases {
            if alias.targets.iter().any(|target| target.contains('*') || self.is(target)) {
                found.push(alias.pattern.split('*').next().unwrap_or_default().to_string());
            }
        }
        found.extend(self.packages.iter().cloned());
        found.retain(|pattern| !pattern.is_empty());
        found
    }
}

struct Importers {
    files: BTreeMap<String, BTreeSet<String>>,
    cut: bool,
    suffixed: bool,
}

fn importers(client: &mut Client, declared: &str) -> Result<Importers, Reason> {
    let mut found = Importers { files: BTreeMap::new(), cut: false, suffixed: false };
    let mut modules = vec![declared.to_string()];
    let mut at = 0;
    while at < modules.len() {
        let module = Module::of(client, &modules[at]);
        at += 1;
        found.suffixed |= module.suffixed;
        let patterns = module.patterns();
        let patterns: Vec<&str> = patterns.iter().map(String::as_str).collect();
        let mut names = definition::matching(client.spec.root, &[], &patterns)?;
        names.retain(|name| {
            (ENDINGS.contains(&ending(name)) || FRAMEWORK_ENDINGS.contains(&ending(name)))
                && client.listed.contains(name)
                && !name.starts_with(".bee/tmp/")
                && !name.starts_with(".bee/logs/")
                && name != declared
        });
        if names.len() > SCANNED {
            names.truncate(SCANNED);
            found.cut = true;
        }
        for name in names {
            let Ok(file) = client.load(&name) else {
                found.cut = true;
                continue;
            };
            let script = Script::of(&file.content.text);
            let mut bound = BTreeSet::new();
            let mut passes_on = false;
            for import in script.imports_of() {
                if !module.named_by(&name, &import.spec) {
                    continue;
                }
                passes_on |= import.reexports || script.hands_on(&import.names);
                bound.extend(import.names);
            }
            if bound.is_empty() {
                continue;
            }
            found.files.entry(name.clone()).or_default().extend(bound);
            if passes_on && !modules.contains(&name) {
                modules.push(name);
            }
        }
    }
    Ok(found)
}

fn confirmed(
    client: &mut Client,
    ask: &Question,
    (at, anchor): (&str, usize),
    open: &[String],
    bound: &BTreeMap<String, BTreeSet<String>>,
    (projects, unnamed): (bool, bool),
    gaps: &mut BTreeSet<Gap>,
) -> Result<Confirmed, Reason> {
    let mut open = open.to_vec();
    if at != ask.file && !open.iter().any(|name| name == at) {
        open.push(at.to_string());
    }
    let file = client.load(at)?;
    let source = Source::new(&file.content.text);
    let (line, character) = source.position(client.unit, anchor);
    let request = json!({"op": "references", "file": ask.file, "at": at, "open": open, "line": line, "character": character, "projects": projects});
    let value = client.ask(request)?;
    let loaded = value["loaded"].as_array().map(|list| list.iter().filter_map(|name| name.as_str().map(str::to_string)).collect());
    let mut found = Confirmed { loaded, ..Confirmed::default() };
    let mut held: BTreeMap<String, Vec<&Value>> = BTreeMap::new();
    let raw = &value["raw"];
    if !raw.is_array() && !raw.is_null() {
        return Err(Reason::BackendFailed);
    }
    for location in raw.as_array().into_iter().flatten() {
        match definition::place(client, location["uri"].as_str().unwrap_or_default()) {
            Place::Inside(name) => held.entry(name).or_default().push(&location["range"]),
            Place::Outside => found.outside += 1,
            Place::Unlisted => found.ignored += 1,
        }
    }
    for (name, ranges) in held {
        let Ok(file) = client.load(&name) else {
            found.ignored += ranges.len();
            continue;
        };
        let source = Source::new(&file.content.text);
        let point = |at: &Value| {
            let line = usize::try_from(at["line"].as_u64()?).ok()?;
            let character = usize::try_from(at["character"].as_u64()?).ok()?;
            source.offset(client.unit, line, character)
        };
        let script = Script::of(source.text());
        let local = script.local_names(ask.name());
        let imported = bound.get(&name);
        let clauses: BTreeSet<String> = match unnamed {
            true => script.imports_of().into_iter().flat_map(|import| import.names).collect(),
            false => BTreeSet::new(),
        };
        let named = |held: &str| {
            held == ask.name() || local.contains(&held) || clauses.contains(held) || imported.is_some_and(|names| names.contains(held))
        };
        for range in ranges {
            let span = point(&range["start"]).zip(point(&range["end"]));
            match span.filter(|(from, to)| source.slice(*from, *to).is_some_and(named)) {
                Some((from, to)) => {
                    found.spans.entry(name.clone()).or_default().insert(from, to);
                }
                None => {
                    gaps.insert(Gap::PositionMismatch);
                }
            }
        }
    }
    Ok(found)
}

fn every_file_held(client: &Client, loaded: &HashSet<String>, opened: &BTreeSet<&str>) -> bool {
    let root = client.spec.root.path();
    let missed: Vec<PathBuf> = client
        .listed
        .iter()
        .filter(|name| super::language(name) && !opened.contains(name.as_str()))
        .map(|name| root.join(name))
        .filter(|full| !full.to_str().is_some_and(|full| loaded.contains(full)))
        .filter_map(|full| full.canonicalize().ok())
        .collect();
    if missed.is_empty() {
        return true;
    }
    let real: HashSet<PathBuf> = loaded.iter().filter_map(|name| std::fs::canonicalize(name).ok()).collect();
    missed.iter().all(|full| real.contains(full))
}

fn renamed_somewhere(client: &mut Client, name: &str, texts: &[String]) -> bool {
    texts.iter().filter(|file| super::language(file)).any(|file| match client.load(file) {
        Ok(file) => Script::of(&file.content.text).renames(name),
        Err(_) => true,
    })
}

enum Naming {
    One,
    Second { declared: Option<String>, unnamed: bool },
}

pub(crate) fn answer(client: &mut Client, ask: &Question, page: &Cursor, save: Option<&Saving>) -> Result<Answer, Reason> {
    let resolution = definition::resolve(client, ask)?;
    let mut gaps = resolution.gaps;
    let declaration: Option<Declaration> = match resolution.found {
        Found::Many { candidates, verdict } => {
            let data = json!({
                "declaration": null, "total": 0, "groups": [], "unconfirmed": [],
                "outside": 0, "ignored": 0, "saved": null, "candidates": candidates,
            });
            return Ok(Answer { data, gaps, cursor: None, verdict, module: None });
        }
        Found::One { declaration, .. } => Some(declaration),
        Found::Nothing => None,
    };
    let asked_at = match &declaration {
        Some(declaration) => Some((declaration.file.as_str(), declaration.name_at)),
        None => resolution.anchor.map(|anchor| (ask.file, anchor)),
    };
    let mut texts: Vec<String> = definition::holders(client.spec.root, ask.name())?
        .into_iter()
        .filter(|name| client.listed.contains(name) && !name.starts_with(".bee/tmp/") && !name.starts_with(".bee/logs/"))
        .collect();
    texts = definition::ordered(texts, ask.file);
    let texts_cut = texts.len() > SCANNED;
    texts.truncate(SCANNED);
    let naming = match &declaration {
        Some(declaration) => {
            let file = client.load(&declaration.file)?;
            let script = Script::of(&file.content.text);
            let unnamed = script.unnamed_default(declaration.name_at, ask.name());
            let second = script.default_export(declaration.name_at, ask.name())
                || texts_cut
                || renamed_somewhere(client, ask.name(), &texts);
            match second {
                true => Naming::Second { declared: Some(declaration.file.clone()), unnamed },
                false => Naming::One,
            }
        }
        None if gaps.contains(&Gap::NoDeclaration) => Naming::One,
        None => Naming::Second { declared: None, unnamed: false },
    };
    let (second, unnamed) = match &naming {
        Naming::One => (false, false),
        Naming::Second { unnamed, .. } => (true, *unnamed),
    };
    if unnamed {
        texts.clear();
    } else if texts_cut {
        gaps.insert(Gap::OpenLimit);
    }
    let importing = match &naming {
        Naming::Second { declared: Some(declared), .. } => importers(client, declared)?,
        _ => Importers { files: BTreeMap::new(), cut: false, suffixed: false },
    };
    if importing.cut {
        gaps.insert(Gap::OpenLimit);
    }
    let loose = backend::project_configs(&client.listed).is_empty();
    let mut open = resolution.open;
    let limit = usize::try_from(client.spec.settings.max_open).unwrap_or(usize::MAX).saturating_sub(1);
    for name in importing.files.keys().filter(|name| super::language(name)) {
        if name == ask.file || open.contains(name) {
            continue;
        }
        if open.len() >= limit {
            gaps.insert(Gap::OpenLimit);
            continue;
        }
        open.push(name.clone());
    }
    let mut found = match asked_at {
        Some(asked_at) => confirmed(client, ask, asked_at, &open, &importing.files, (second && !loose, unnamed), &mut gaps)?,
        None => Confirmed::default(),
    };
    let proven = !importing.suffixed
        && found.loaded.as_ref().is_some_and(|loaded| {
            let opened = open.iter().map(String::as_str).chain([ask.file]).chain(asked_at.map(|(file, _)| file)).collect();
            every_file_held(client, loaded, &opened)
        });

    let mut declared: BTreeSet<(String, usize)> = BTreeSet::new();
    if let Some(declaration) = &declaration {
        let outlines = client.outlines(std::slice::from_ref(&declaration.file))?;
        declared.insert((declaration.file.clone(), declaration.name_at));
        for symbol in outlines.values().flat_map(|o| &o.symbols).filter(|s| s.path == declaration.path) {
            declared.insert((declaration.file.clone(), symbol.name_at));
        }
    }
    for (name, spans) in &mut found.spans {
        spans.retain(|at, _| !declared.contains(&(name.clone(), *at)));
    }
    found.spans.retain(|_, spans| !spans.is_empty());

    let files = definition::ordered(found.spans.keys().cloned().collect(), ask.file);
    let outlines = client.outlines(&files)?;
    let mut groups: Vec<Group> = Vec::new();
    let mut total = 0;
    for name in &files {
        let file = client.load(name)?;
        let source = Source::new(&file.content.text);
        let script = Script::of(source.text());
        let outline = outlines.get(name).ok_or(Reason::BackendFailed)?;
        let first = groups.len();
        for (at, end) in &found.spans[name] {
            let symbol = enclosing(outline, *at);
            let head = json!({
                "file": name,
                "symbol": symbol.map(|s| &s.path),
                "start_line": symbol.map(|s| s.start_line),
                "end_line": symbol.map(|s| s.end_line),
            });
            let line = source.line(*at);
            let used = json!({
                "line": line,
                "column": source.column(*at),
                "kind": script.kind(*at, *end).word(),
                "text": definition::line_shown(&source, line),
            });
            total += 1;
            match groups[first..].iter_mut().find(|g| g.head == head) {
                Some(group) => group.uses.push(used),
                None => groups.push(Group { head, uses: vec![used] }),
            }
        }
    }

    let mut unconfirmed = Vec::new();
    for name in &texts {
        let Ok(file) = client.load(name) else {
            gaps.insert(Gap::OpenLimit);
            continue;
        };
        let source = Source::new(&file.content.text);
        let script = super::language(name).then(|| Script::of(source.text()));
        let known = found.spans.get(name);
        let mut lines = Vec::new();
        let mut count = 0;
        for at in source.occurrences(ask.name()) {
            if script.as_ref().is_some_and(|s| s.region(at) == Some(Region::Quoted)) {
                gaps.insert(Gap::DynamicName);
            }
            if known.is_some_and(|k| k.contains_key(&at)) || declared.contains(&(name.clone(), at)) {
                continue;
            }
            count += 1;
            let line = source.line(at);
            if lines.len() < LINES_NAMED && lines.last() != Some(&line) {
                lines.push(line);
            }
        }
        if count > 0 {
            unconfirmed.push(json!({"file": name, "count": count, "lines": lines}));
        }
    }

    for (seen, gap) in [(!unconfirmed.is_empty(), Gap::TextOnlyMatches), (found.outside > 0, Gap::OutsideRoot), (found.ignored > 0, Gap::IgnoredFile)] {
        if seen {
            gaps.insert(gap);
        }
    }
    if loose {
        gaps.insert(Gap::NoProjectConfig);
    }
    let unfollowed = importing.files.keys().any(|name| !found.spans.contains_key(name));
    let unsettled = second && (loose || unfollowed || !proven);
    if (unfollowed || (second && !proven)) && !loose {
        gaps.insert(Gap::DefaultExport);
    }
    if client.config_limit {
        gaps.insert(Gap::ConfigLimit);
    }
    let unsure = unsettled
        || [Gap::OpenLimit, Gap::PositionMismatch, Gap::DynamicName, Gap::NoDeclaration].iter().any(|g| gaps.contains(g));
    let module = match &naming {
        Naming::Second { declared: Some(declared), .. } if unsettled => Some(Module::of(client, declared).name().to_string()),
        _ => None,
    };
    let nothing = total == 0 && unconfirmed.is_empty() && found.outside == 0 && found.ignored == 0 && !unsure;
    let verdict = if nothing { Verdict::NoReference } else { Verdict::Found };

    client.unchanged()?;
    let versions = cursor::versions(client.seen());
    let offset = page.offset(&versions)?;
    let count = total + unconfirmed.len();
    if offset > count {
        return Err(Reason::BadCursor);
    }
    let saved = match save {
        Some(saving) => {
            let all: Vec<Value> = groups.iter().map(|g| group_value(g, &g.uses)).collect();
            let result = json!({
                "declaration": declaration, "total": total, "groups": all, "unconfirmed": unconfirmed,
                "outside": found.outside, "ignored": found.ignored,
                "coverage": gaps.iter().map(|g| g.word()).collect::<Vec<_>>(),
            });
            match saving.write(client, page.query(), &versions, result) {
                Some(path) => Some(path),
                None => {
                    client.notes.push("the result was not saved: .bee/tmp/nav/evidence is not writable".to_string());
                    None
                }
            }
        }
        None => None,
    };

    let settings = client.spec.settings;
    let (mut bytes, mut taken, mut index, mut shown_groups) = (0u64, 0usize, 0usize, 0u64);
    let mut page_groups = Vec::new();
    let mut page_unconfirmed = Vec::new();
    let mut full = false;
    for group in &groups {
        let mut shown = Vec::new();
        for used in &group.uses {
            index += 1;
            if index <= offset || full {
                continue;
            }
            let header = if shown.is_empty() { group.head.to_string().len() as u64 } else { 0 };
            bytes += used.to_string().len() as u64 + header + 1;
            let too_many = shown.is_empty() && shown_groups >= settings.max_groups;
            if taken > 0 && (bytes > settings.page_bytes || too_many) {
                full = true;
                continue;
            }
            if shown.is_empty() {
                shown_groups += 1;
            }
            shown.push(used.clone());
            taken += 1;
        }
        if !shown.is_empty() {
            page_groups.push(group_value(group, &shown));
        }
    }
    for entry in &unconfirmed {
        index += 1;
        if index <= offset || full {
            continue;
        }
        bytes += entry.to_string().len() as u64 + 1;
        if taken > 0 && (bytes > settings.page_bytes || shown_groups >= settings.max_groups) {
            full = true;
            continue;
        }
        shown_groups += 1;
        page_unconfirmed.push(entry.clone());
        taken += 1;
    }
    let mut next = None;
    if offset + taken < count {
        gaps.insert(Gap::PageLimit);
        next = Some(page.next(offset + taken, &versions));
    }
    let data = json!({
        "declaration": declaration, "total": total, "groups": page_groups, "unconfirmed": page_unconfirmed,
        "outside": found.outside, "ignored": found.ignored, "saved": saved,
    });
    Ok(Answer { data, gaps, cursor: next, verdict, module })
}

fn group_value(group: &Group, uses: &[Value]) -> Value {
    let mut value = group.head.clone();
    value["uses"] = json!(uses);
    value
}

pub(crate) struct Saving {
    pub(crate) session: Option<String>,
}

impl Saving {
    fn write(&self, client: &Client, query: &str, versions: &str, result: Value) -> Option<String> {
        let root = client.spec.root.path();
        let mut folder = root.to_path_buf();
        for part in [".bee", "tmp", "nav", "evidence"] {
            folder.push(part);
            match std::fs::symlink_metadata(&folder) {
                Ok(meta) if meta.is_dir() => {}
                Ok(_) => return None,
                Err(_) => std::fs::create_dir(&folder).ok()?,
            }
        }
        let git = |args: &[&str]| super::paths::git(root, args).ok().map(|out| String::from_utf8_lossy(&out).trim().to_string());
        let name = format!("{}.json", &super::paths::digest(format!("{query}\0{versions}").as_bytes())[..16]);
        let record = json!({
            "session": self.session,
            "root": root.to_str(),
            "branch": git(&["symbolic-ref", "--quiet", "--short", "HEAD"]),
            "head": git(&["rev-parse", "--verify", "--quiet", "HEAD"]),
            "result": result,
        });
        crate::fsutil::write_json_atomic(&folder.join(&name), &record).ok()?;
        Some(format!(".bee/tmp/nav/evidence/{name}"))
    }
}
