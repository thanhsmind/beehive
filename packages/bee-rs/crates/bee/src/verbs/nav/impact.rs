use super::annotate;
use super::backend::{Client, Reach};
use super::config;
use super::lang::Group;
use super::log;
use super::model::{Mode, Op, Outcome, Reason, Reply, Verdict};
use super::paths::{self, Root};
use super::text::Source;
use super::{reads, Call, Target};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const DECLARATIONS: usize = 20;

pub(crate) struct Candidate<'a> {
    pub(crate) project: &'a Path,
    pub(crate) base: Option<&'a str>,
    pub(crate) commit: Option<&'a str>,
    pub(crate) files: &'a [String],
}

pub(crate) struct Use {
    pub(crate) file: String,
    pub(crate) line: u64,
    pub(crate) source: String,
    pub(crate) coverage: String,
}

pub(crate) struct Impact {
    pub(crate) uses: Vec<Use>,
    pub(crate) gaps: Vec<(Option<String>, String)>,
    pub(crate) declarations: usize,
    pub(crate) elapsed_ms: u64,
}

struct Changed {
    argument: String,
    name: String,
    before: String,
    group: Group,
}

enum Lines {
    All,
    Hunks(Vec<(usize, usize)>),
}

#[derive(Clone)]
struct Declared {
    path: String,
    line: usize,
    column: usize,
}

fn git(root: &Path, args: &[&str]) -> Option<Vec<u8>> {
    paths::git(root, args).ok()
}

fn ancestor(root: &Path, older: &str, newer: &str) -> bool {
    git(root, &["merge-base", "--is-ancestor", older, newer]).is_some()
}

fn renames(root: &Path, base: &str, commit: Option<&str>) -> BTreeMap<String, String> {
    let mut args = vec!["diff", "-M", "-l0", "--name-status", "--diff-filter=R", "--no-relative", "-z", base];
    args.extend(commit);
    args.push("--");
    let out = git(root, &args).unwrap_or_default();
    let fields: Vec<String> = out.split(|b| *b == 0).map(|field| String::from_utf8_lossy(field).into_owned()).collect();
    fields.as_chunks::<3>().0.iter().map(|[_, old, new]| (new.clone(), old.clone())).collect()
}

fn hunk(line: &str) -> Option<(usize, usize)> {
    let new = line.strip_prefix("@@ -")?.split_once(" +")?.1.split_once(' ')?.0;
    let (first, count) = new.split_once(',').unwrap_or((new, "1"));
    Some((first.parse().ok()?, count.parse().ok()?))
}

fn changed_lines(root: &Path, base: &str, commit: Option<&str>, file: &Changed) -> Option<Lines> {
    let at_base = format!("{base}:{}", file.before);
    if git(root, &["cat-file", "-e", &at_base]).is_none() {
        return Some(Lines::All);
    }
    let mut args = vec!["--literal-pathspecs", "diff", "-M", "--unified=0", "--no-color", "--no-ext-diff", "--no-textconv", base];
    args.extend(commit);
    args.extend(["--", &file.before, &file.name]);
    let out = git(root, &args)?;
    Some(Lines::Hunks(String::from_utf8_lossy(&out).lines().filter_map(hunk).collect()))
}

fn declared(client: &mut Client, files: &[(String, Lines)]) -> Result<BTreeMap<String, Vec<Declared>>, Reason> {
    let names: Vec<String> = files.iter().map(|(name, _)| name.clone()).collect();
    let outlines = annotate::outlines(client, &names)?;
    let mut found = BTreeMap::new();
    for (name, lines) in files {
        let Some(outline) = outlines.get(name) else { continue };
        let file = client.load(name)?;
        let source = Source::new(&file.content.text);
        let held = |line: usize| annotate::holding(outline, line);
        let symbols: Vec<_> = match lines {
            Lines::All => {
                let last = outline.symbols.iter().map(|s| s.end_line).max().unwrap_or(0);
                (1..=last).filter_map(held).collect()
            }
            Lines::Hunks(hunks) => hunks
                .iter()
                .flat_map(|&(first, count)| match count {
                    0 => {
                        let inside = held(first).filter(|symbol| held(first + 1).is_some_and(|next| std::ptr::eq(*symbol, next)));
                        inside.into_iter().collect::<Vec<_>>()
                    }
                    _ => (first..first + count).filter_map(held).collect(),
                })
                .collect(),
        };
        let mut seen = BTreeSet::new();
        let declarations = symbols.into_iter().filter(|symbol| seen.insert(symbol.name_at)).map(|symbol| Declared {
            path: symbol.path.clone(),
            line: source.line(symbol.name_at),
            column: source.column(symbol.name_at),
        });
        found.insert(name.clone(), declarations.collect());
    }
    Ok(found)
}

struct Saved {
    uses: Vec<(String, u64)>,
    coverage: Vec<String>,
}

struct History<'a> {
    root: &'a Root,
    base: &'a str,
    head: &'a str,
    records: Vec<Value>,
}

impl<'a> History<'a> {
    fn read(root: &'a Root, base: &'a str, head: &'a str) -> History<'a> {
        let folder = root.path().join(".bee/tmp/nav/evidence");
        let mut files: Vec<PathBuf> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()).collect();
        files.sort();
        let records = files
            .iter()
            .filter(|file| file.extension().is_some_and(|ending| ending == "json"))
            .filter_map(|file| serde_json::from_slice::<Value>(&std::fs::read(file).ok()?).ok())
            .filter(|record| record["root"].as_str() == root.text())
            .collect();
        History { root, base, head, records }
    }

    fn fits(&self, record: &Value, names: [&str; 2], path: &str) -> bool {
        let declaration = &record["result"]["declaration"];
        let Some(file) = declaration["file"].as_str().filter(|file| names.contains(file)) else { return false };
        let Some(head) = record["head"].as_str() else { return false };
        let version = || {
            let bytes = git(self.root.path(), &["cat-file", "blob", &format!("{head}:{file}")])?;
            Some(paths::digest(&bytes)[..16].to_string())
        };
        declaration["path"].as_str() == Some(path)
            && record["document"]["file"].as_str() == Some(file)
            && ancestor(self.root.path(), self.base, head)
            && ancestor(self.root.path(), head, self.head)
            && record["document"]["version"].as_str().map(str::to_string) == version()
    }

    fn of(&self, names: [&str; 2], path: &str) -> Vec<Saved> {
        self.records
            .iter()
            .filter(|record| self.fits(record, names, path))
            .map(|record| {
                let result = &record["result"];
                let uses = result["groups"].as_array().into_iter().flatten().flat_map(used).collect();
                let coverage = result["coverage"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
                Saved { uses, coverage }
            })
            .collect()
    }
}

fn used(group: &Value) -> Vec<(String, u64)> {
    let Some(file) = group["file"].as_str() else { return Vec::new() };
    let lines = group["uses"].as_array().into_iter().flatten().filter_map(|used| used["line"].as_u64());
    lines.map(|line| (file.to_string(), line)).collect()
}

fn coverage(reasons: &[impl AsRef<str>]) -> String {
    match reasons {
        [] => "complete".to_string(),
        held => format!("partial ({})", held.iter().map(AsRef::as_ref).collect::<Vec<_>>().join(", ")),
    }
}

fn blank(call: &Call, op: Op) -> Reply {
    Reply {
        op,
        mode: call.loaded.settings.mode,
        outcome: Outcome::Refused(Reason::BackendFailed),
        document: None,
        backend: None,
        notes: Vec::new(),
        file: None,
        symbol: None,
        way_up: String::new(),
        search_tracked: false,
        elapsed_ms: 0,
    }
}

pub(crate) fn impact(candidate: &Candidate) -> Option<Impact> {
    let root = Root::of(candidate.project);
    let loaded = config::load(root.as_ref().map_or(candidate.project, |root| root.path()));
    if loaded.settings.mode != Mode::Auto {
        return None;
    }
    let mut held = Impact { uses: Vec::new(), gaps: Vec::new(), declarations: 0, elapsed_ms: 0 };
    let code = |file: &&String| crate::verbs::test_impact::is_code_path(file) && Group::of(file).is_some_and(reads);
    let wanted: Vec<&String> = candidate.files.iter().filter(code).collect();
    if wanted.is_empty() {
        return None;
    }
    let (Ok(root), Some(base)) = (root, candidate.base) else {
        held.gaps.push((None, "bee nav asked nothing: the project has no git root or no base".to_string()));
        return Some(held);
    };
    let started = Instant::now();
    let settings = loaded.settings;
    let limit = Duration::from_secs(settings.start_secs.saturating_add(settings.query_secs));
    let project = std::fs::canonicalize(candidate.project).unwrap_or_else(|_| candidate.project.to_path_buf());
    let call = Call { cwd: project.clone(), root: Ok(root), loaded, leave: started.checked_add(limit) };
    let Ok(root) = call.root() else { return Some(held) };
    let inner = crate::path_identity::relative_to(&project, root.path());
    let prefix = inner.as_deref().and_then(Path::to_str).filter(|p| !p.is_empty()).map(|p| format!("{p}/"));
    let renamed = renames(root.path(), base, candidate.commit);
    let changed: Vec<Changed> = wanted
        .into_iter()
        .filter_map(|argument| {
            let (_, name) = paths::inside(root, &project, argument).ok()?;
            let before = renamed.get(&name).cloned().unwrap_or_else(|| name.clone());
            Some(Changed { argument: argument.clone(), group: Group::of(&name)?, name, before })
        })
        .collect();

    let mut by_group: BTreeMap<Group, Vec<(String, Lines)>> = BTreeMap::new();
    for file in &changed {
        let Ok(bytes) = std::fs::read(root.path().join(&file.name)) else { continue };
        if let Some(commit) = candidate.commit
            && git(root.path(), &["cat-file", "blob", &format!("{commit}:{}", file.name)]).as_ref() != Some(&bytes)
        {
            held.gaps.push((Some(file.argument.clone()), "the file on disk differs from the candidate, so bee nav did not read it".to_string()));
            continue;
        }
        match changed_lines(root.path(), base, candidate.commit, file) {
            Some(lines) => by_group.entry(file.group).or_default().push((file.name.clone(), lines)),
            None => held.gaps.push((Some(file.argument.clone()), "git gave no changed lines of the file".to_string())),
        }
    }

    let mut declared_in: BTreeMap<String, Vec<Declared>> = BTreeMap::new();
    let mut unloaded: BTreeSet<Group> = BTreeSet::new();
    for (group, files) in &by_group {
        let mut reply = blank(&call, Op::Annotate);
        let mut cost = log::Cost::default();
        match call.run((root, *group, Reach::Start), &mut reply, &mut cost, |client| declared(client, files)) {
            Ok(found) => declared_in.extend(found),
            Err(reason) => {
                if reason == Reason::Loading {
                    unloaded.insert(*group);
                }
                for (name, _) in files {
                    let argument = changed.iter().find(|file| file.name == *name).map(|file| file.argument.clone());
                    held.gaps.push((argument, format!("bee nav gave no symbols for the changed lines: {}", reason.word())));
                }
            }
        }
    }

    let head = candidate.commit.unwrap_or("HEAD");
    let history = History::read(root, base, head);
    let local = |file: &str| match &prefix {
        Some(prefix) => file.strip_prefix(prefix.as_str()).map(str::to_string),
        None => Some(file.to_string()),
    };
    let mut over = 0usize;
    for file in &changed {
        for declaration in declared_in.get(&file.name).into_iter().flatten() {
            if held.declarations == DECLARATIONS {
                over += 1;
                continue;
            }
            held.declarations += 1;
            let source = format!("{}#{}", file.argument, declaration.path);
            let mut take = |uses: Vec<(String, u64)>, source: &str, coverage: &str| {
                held.uses.extend(uses.into_iter().filter_map(|(name, line)| {
                    Some(Use { file: local(&name)?, line, source: source.to_string(), coverage: coverage.to_string() })
                }));
            };
            let gap = |text: String| (Some(file.argument.clone()), format!("{}: {text}", declaration.path));
            let mut gaps = Vec::new();

            let mut reply = blank(&call, Op::References);
            let answer = if unloaded.contains(&file.group) {
                Err(Reason::Loading)
            } else {
                let target = Target {
                    file: file.argument.clone(),
                    symbol: declaration.path.clone(),
                    position: Some((declaration.line, declaration.column)),
                    cursor: None,
                };
                call.symbol(&target, Op::References, false, &mut reply, &mut log::Cost::default())
            };
            match answer {
                Err(reason) => {
                    if reason == Reason::Loading {
                        unloaded.insert(file.group);
                    }
                    gaps.push(gap(format!("bee nav gave no references: {}", reason.word())));
                }
                Ok(answer) => {
                    let reasons: Vec<&str> = answer.gaps.iter().map(|gap| gap.word()).collect();
                    let coverage = coverage(&reasons);
                    if !matches!(answer.verdict, Verdict::Found | Verdict::NoReference) {
                        gaps.push(gap("bee nav found more than one declaration".to_string()));
                    } else if !reasons.is_empty() {
                        gaps.push(gap(format!("the references are {coverage}")));
                    }
                    if answer.cursor.is_some() {
                        gaps.push(gap("only the first page of the references was read".to_string()));
                    }
                    take(answer.data["groups"].as_array().into_iter().flatten().flat_map(used).collect(), &source, &coverage);
                }
            }

            let saved = history.of([&file.name, &file.before], &declaration.path);
            if saved.is_empty() {
                gaps.push(gap("no saved answer from before the change fits".to_string()));
            }
            for answer in saved {
                let coverage = coverage(&answer.coverage);
                if !answer.coverage.is_empty() {
                    gaps.push(gap(format!("the saved answer from before the change is {coverage}")));
                }
                take(answer.uses, &format!("{source} before the change"), &coverage);
            }
            held.gaps.extend(gaps);
        }
    }
    if over > 0 {
        held.gaps.push((None, format!("{over} more changed declaration(s) were not asked; one command asks at most {DECLARATIONS}")));
    }
    held.elapsed_ms = started.elapsed().as_millis() as u64;
    Some(held)
}
