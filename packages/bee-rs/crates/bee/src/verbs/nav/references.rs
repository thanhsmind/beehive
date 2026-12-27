use super::backend::Client;
use super::cursor::{self, Cursor};
use super::definition::{self, Declaration, Found, Place, Question};
use super::lang::{Mention, Proof, Settling};
use super::model::{Answer, BackendId, Gap, Reason, Verdict};
use super::overview::{Outline, Symbol};
use super::text::Source;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashSet};

pub(crate) const SCANNED: usize = 500;
const LINES_NAMED: usize = 5;

struct Group {
    head: Value,
    uses: Vec<Value>,
}

#[derive(Default)]
pub(crate) struct Confirmed {
    pub(crate) loaded: Option<HashSet<String>>,
    pub(crate) spans: BTreeMap<String, BTreeMap<usize, usize>>,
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

fn confirmed(
    client: &mut Client,
    ask: &Question,
    (at, anchor): (&str, usize),
    open: &[String],
    proof: &dyn Proof,
    gaps: &mut BTreeSet<Gap>,
) -> Result<Confirmed, Reason> {
    let mut open = open.to_vec();
    if at != ask.file && !open.iter().any(|name| name == at) {
        open.push(at.to_string());
    }
    let file = client.load(at)?;
    let source = Source::new(&file.content.text);
    let (line, character) = source.position(client.unit, anchor);
    let request = json!({"op": "references", "file": ask.file, "at": at, "open": open, "line": line, "character": character, "projects": proof.wants_loaded()});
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
        let script = client.reader.lex(source.text());
        let local = script.local_names(ask.name());
        let imported = proof.bound(&name);
        let clauses: Vec<String> = match proof.takes_clause_names() {
            true => script.clause_names(),
            false => Vec::new(),
        };
        let named = |held: &str| {
            held == ask.name() || local.iter().any(|l| l == held) || clauses.iter().any(|c| c == held) || imported.is_some_and(|names| names.contains(held))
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

pub(crate) fn answer(client: &mut Client, ask: &Question, page: &Cursor, save: Option<&Saving>) -> Result<Answer, Reason> {
    let mut resolution = definition::resolve(client, ask)?;
    let declared_as = match &resolution.found {
        Found::One { declaration: Declaration { renamed: Some(name), file, line, column, .. }, .. } => {
            Some((name.clone(), file.clone(), (*line, *column)))
        }
        _ => None,
    };
    let own;
    let ask = match &declared_as {
        Some((name, file, position)) => {
            own = Question { file, symbol: name, position: Some(*position) };
            let held = std::mem::take(&mut resolution.gaps);
            resolution = definition::resolve(client, &own)?;
            resolution.gaps.extend(held);
            &own
        }
        None => ask,
    };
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
    let group = client.group();
    let reader = client.reader;
    let mut texts: Vec<String> = definition::holders(client.spec.root, ask.name())?
        .into_iter()
        .filter(|name| client.listed.contains(name) && !name.starts_with(".bee/tmp/") && !name.starts_with(".bee/logs/"))
        .filter(|name| reader.reads_as_text(name))
        .collect();
    texts = definition::ordered(texts, ask.file, group);
    let mut proof = reader.prepare(client, ask, declaration.as_ref(), &mut texts, &mut gaps)?;
    let mut open = resolution.open;
    let limit = usize::try_from(client.spec.settings.max_open).unwrap_or(usize::MAX).saturating_sub(1);
    for name in proof.open() {
        if name == ask.file || open.contains(&name) {
            continue;
        }
        if open.len() >= limit {
            gaps.insert(Gap::OpenLimit);
            continue;
        }
        open.push(name);
    }
    let mut found = match asked_at {
        Some(asked_at) => confirmed(client, ask, asked_at, &open, proof.as_ref(), &mut gaps)?,
        None => Confirmed::default(),
    };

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
    let settling = Settling {
        ask,
        declaration: declaration.as_ref(),
        open: &open,
        asked_at: asked_at.map(|(file, _)| file),
        declared: &declared,
        texts: &texts,
    };
    let settled = proof.settle(client, settling, &mut found, &mut gaps)?;

    let files = definition::ordered(found.spans.keys().cloned().collect(), ask.file, group);
    let outlines = client.outlines(&files)?;
    let mut groups: Vec<Group> = Vec::new();
    let mut total = 0;
    for name in &files {
        let file = client.load(name)?;
        let source = Source::new(&file.content.text);
        let script = reader.lex(source.text());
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
    for file_name in &settled.files {
        if !texts.contains(file_name) {
            texts.push(file_name.clone());
        }
    }
    for name in &texts {
        let Ok(file) = client.load(name) else {
            gaps.insert(Gap::OpenLimit);
            continue;
        };
        let source = Source::new(&file.content.text);
        let script = group.owns(name).then(|| reader.lex(source.text()));
        let known = found.spans.get(name);
        let mut lines = Vec::new();
        let mut count = 0;
        let occurrences: BTreeSet<usize> = settled.names.iter().flat_map(|wanted| source.occurrences(wanted)).collect();
        for at in occurrences {
            let region = script.as_ref().and_then(|s| s.region(at));
            let held = known.is_some_and(|k| k.contains_key(&at))
                || declared.contains(&(name.clone(), at))
                || settled.accounted.contains(&(name.clone(), at));
            match proof.mention(region, held) {
                Mention::Accounted => continue,
                Mention::Quoted => {
                    gaps.insert(Gap::DynamicName);
                    continue;
                }
                Mention::DynamicUnconfirmed => {
                    gaps.insert(Gap::DynamicName);
                }
                Mention::Unconfirmed => {}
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
    if client.config_limit {
        gaps.insert(Gap::ConfigLimit);
    }
    let unsure = settled.unsure
        || [Gap::OpenLimit, Gap::PositionMismatch, Gap::DynamicName, Gap::NoDeclaration, Gap::Renamed, Gap::NotLoaded]
            .iter()
            .any(|g| gaps.contains(g));
    let module = settled.module;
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
    pub(crate) document: Value,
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
        let backend = client.commits.as_ref().map(|held| BackendId::of(held, client.group()));
        let record = json!({
            "backend": backend,
            "document": self.document,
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
