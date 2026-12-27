use super::plan::{HarnessFile, Id, NonEmpty};
use regex::Regex;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Stdio;

pub(crate) const PAGE_DIR: &str = ".bee/verify/verify-app/features";
const PAGE_HEADING: &str = "how to get to it";

#[derive(Debug, Clone)]
pub(crate) struct Glob(Regex);

impl Glob {
    pub(crate) fn parse(text: &str) -> Option<Glob> {
        let text = text.strip_prefix("./").unwrap_or(text);
        if text.is_empty() || text.starts_with('/') || text.split('/').any(|part| part == "..") {
            return None;
        }
        let mut pattern = String::from("^");
        let mut rest = text;
        while let Some(c) = rest.chars().next() {
            let (piece, used) = if rest.starts_with("**/") {
                ("(?:.*/)?".to_string(), 3)
            } else if rest.starts_with("**") {
                (".*".to_string(), 2)
            } else if c == '*' {
                ("[^/]*".to_string(), 1)
            } else {
                (regex::escape(&c.to_string()), c.len_utf8())
            };
            pattern.push_str(&piece);
            rest = &rest[used..];
        }
        pattern.push('$');
        Regex::new(&pattern).ok().map(Glob)
    }

    pub(crate) fn matches(&self, path: &str) -> bool {
        self.0.is_match(path)
    }
}

#[derive(Debug, Clone)]
pub(super) enum EntryProof {
    Cases(NonEmpty<String>),
    OutOfScope(String),
}

#[derive(Debug, Clone)]
pub(super) struct EntryPoint {
    pub id: String,
    pub line: Option<String>,
    pub proof: EntryProof,
}

#[derive(Debug, Clone)]
pub(super) enum Item {
    Feature { feature: Id, paths: NonEmpty<Glob>, entry_points: NonEmpty<EntryPoint> },
    NoEffect { paths: NonEmpty<Glob> },
}

impl Item {
    fn paths(&self) -> &NonEmpty<Glob> {
        match self {
            Item::Feature { paths, .. } | Item::NoEffect { paths } => paths,
        }
    }
}

pub(super) struct PlanCases<'a> {
    pub all: &'a BTreeSet<String>,
    pub required: &'a BTreeSet<String>,
}

fn word(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

fn words<'a>(v: &'a Value, key: &str) -> BTreeSet<&'a str> {
    list(v, key).iter().filter_map(Value::as_str).map(str::trim).collect()
}

fn present(v: &Value, key: &str) -> bool {
    v.get(key).is_some_and(|x| !x.is_null())
}

fn paths(item: &Value, at: &str, problems: &mut Vec<String>) -> Option<NonEmpty<Glob>> {
    let mut globs = Vec::new();
    for path in list(item, "paths") {
        match path.as_str().and_then(|p| Glob::parse(p.trim())) {
            Some(glob) => globs.push(glob),
            None => problems.push(format!("{at}path {path} must be a glob inside the project")),
        }
    }
    let globs = NonEmpty::from_vec(globs);
    if globs.is_none() {
        problems.push(format!("{at}`paths` needs at least one glob"));
    }
    globs
}

fn entry_point(entry: &Value, at: &str, cases: &PlanCases, problems: &mut Vec<String>) -> Option<EntryPoint> {
    let Some(id) = word(entry, "id") else {
        problems.push(format!("{at}each entry point needs an `id`"));
        return None;
    };
    let at = format!("{at}entry point {id}: ");
    let proof = match (present(entry, "cases"), present(entry, "out_of_scope")) {
        (true, false) => {
            let named: Vec<String> = list(entry, "cases").iter().filter_map(Value::as_str).map(|c| c.trim().to_string()).collect();
            if named.len() != list(entry, "cases").len() {
                problems.push(format!("{at}`cases` holds only strings"));
            }
            for case in &named {
                if !cases.all.contains(case) {
                    problems.push(format!("{at}case `{case}` is not a case of the plan"));
                } else if !cases.required.contains(case) {
                    problems.push(format!("{at}case `{case}` belongs to no required criterion"));
                }
            }
            let named = NonEmpty::from_vec(named);
            if named.is_none() {
                problems.push(format!("{at}`cases` needs at least one case"));
            }
            named.map(EntryProof::Cases)
        }
        (false, true) => {
            let reason = word(entry, "out_of_scope");
            if reason.is_none() {
                problems.push(format!("{at}`out_of_scope` needs a text"));
            }
            reason.map(EntryProof::OutOfScope)
        }
        _ => {
            problems.push(format!("{at}give exactly one of `cases` and `out_of_scope`"));
            None
        }
    };
    Some(EntryPoint { line: word(entry, "line"), proof: proof?, id })
}

fn item(raw: &Value, cases: &PlanCases, problems: &mut Vec<String>) -> Option<Item> {
    match (present(raw, "feature"), present(raw, "no_effect")) {
        (false, true) => {
            if word(raw, "no_effect").is_none() {
                problems.push("scope: `no_effect` needs a text".to_string());
            }
            if present(raw, "entry_points") {
                problems.push("scope: a `no_effect` item has no `entry_points`".to_string());
            }
            Some(Item::NoEffect { paths: paths(raw, "scope: ", problems)? })
        }
        (true, false) => {
            let name = word(raw, "feature").unwrap_or_default();
            let at = format!("scope {name}: ");
            let feature = Id::parse(&name);
            if feature.is_none() {
                problems.push(format!("{at}`feature` holds only letters, digits, `-`, `_` and `.`, and does not start with `.`"));
            }
            let globs = paths(raw, &at, problems);
            let mut ids = BTreeSet::new();
            let mut entries = Vec::new();
            for raw_entry in list(raw, "entry_points") {
                if let Some(id) = word(raw_entry, "id")
                    && !ids.insert(id.clone())
                {
                    problems.push(format!("{at}entry point {id} appears twice"));
                }
                entries.extend(entry_point(raw_entry, &at, cases, problems));
            }
            if !entries.iter().any(|e| matches!(e.proof, EntryProof::Cases(_))) {
                problems.push(format!("{at}at least one entry point needs `cases`"));
            }
            Some(Item::Feature { feature: feature?, paths: globs?, entry_points: NonEmpty::from_vec(entries)? })
        }
        _ => {
            problems.push("scope: each item has exactly one of `feature` and `no_effect`".to_string());
            None
        }
    }
}

pub(super) fn parse(plan: &Value, cases: &PlanCases, problems: &mut Vec<String>) -> Vec<Item> {
    match plan.get("scope") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(raw)) => {
            let mut features = BTreeSet::new();
            for name in raw.iter().filter_map(|i| word(i, "feature")) {
                if !features.insert(name.clone()) {
                    problems.push(format!("scope {name}: a feature has one item"));
                }
            }
            raw.iter().filter_map(|i| item(i, cases, problems)).collect()
        }
        Some(_) => {
            problems.push("`scope` must be a list".to_string());
            Vec::new()
        }
    }
}

fn plain(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

fn list_text(line: &str) -> Option<&str> {
    let line = line.trim_start();
    if let Some(rest) = ["- ", "* ", "+ "].iter().find_map(|mark| line.strip_prefix(mark)) {
        return Some(rest);
    }
    let rest = line.trim_start_matches(|c: char| c.is_ascii_digit());
    if rest.len() == line.len() {
        return None;
    }
    rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") "))
}

pub(crate) fn page_items(page: &str) -> Vec<String> {
    let mut items: Vec<String> = Vec::new();
    let (mut section, mut open, mut blank, mut fenced) = (None, false, false, false);
    for line in page.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            open = false;
            continue;
        }
        if fenced {
            continue;
        }
        let level = line.len() - line.trim_start_matches('#').len();
        if level > 0 && line[level..].starts_with(' ') {
            if plain(&line[level..]).starts_with(PAGE_HEADING) {
                section = Some(level);
            } else if section.is_some_and(|own| level <= own) {
                section = None;
            }
            open = false;
            continue;
        }
        if section.is_none() {
            continue;
        }
        if line.trim().is_empty() {
            blank = true;
            continue;
        }
        if let Some(text) = list_text(line) {
            items.push(text.trim().to_string());
            open = true;
        } else if open && (!blank || line.starts_with(char::is_whitespace)) {
            if let Some(last) = items.last_mut() {
                last.push(' ');
                last.push_str(line.trim());
            }
        } else {
            open = false;
        }
        blank = false;
    }
    items
}

fn claim(item: usize, holds: &[Vec<usize>], owner: &mut [Option<usize>], seen: &mut [bool]) -> bool {
    for &line in &holds[item] {
        if std::mem::replace(&mut seen[line], true) {
            continue;
        }
        if owner[line].is_none_or(|other| claim(other, holds, owner, seen)) {
            owner[line] = Some(item);
            return true;
        }
    }
    false
}

fn unaccounted(page: &str, lines: &[String]) -> Vec<String> {
    let items = page_items(page);
    let lines: Vec<String> = lines.iter().map(|l| plain(l)).collect();
    let holds: Vec<Vec<usize>> = items
        .iter()
        .map(|item| {
            let item = plain(item);
            lines.iter().enumerate().filter(|(_, line)| item.contains(line.as_str())).map(|(i, _)| i).collect()
        })
        .collect();
    let mut owner = vec![None; lines.len()];
    let left: Vec<usize> = (0..items.len()).filter(|&i| !claim(i, &holds, &mut owner, &mut vec![false; lines.len()])).collect();
    left.into_iter().map(|i| items[i].clone()).collect()
}

pub(super) fn check_pages(project: &Path, scope: &[Item]) -> Result<Vec<String>, Vec<String>> {
    let mut mapped = Vec::new();
    let mut problems = Vec::new();
    for item in scope {
        let Item::Feature { feature, entry_points, .. } = item else { continue };
        let name = feature.as_str();
        let page = match std::fs::read_to_string(project.join(PAGE_DIR).join(format!("{name}.md"))) {
            Ok(page) => page,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => {
                problems.push(format!("scope {name}: cannot read the feature page: {e}"));
                continue;
            }
        };
        mapped.push(name.to_string());
        let lines: Vec<String> = entry_points.iter().filter_map(|e| e.line.clone()).collect();
        problems.extend(entry_points.iter().filter(|e| e.line.is_none()).map(|e| format!("scope {name}: entry point {} needs a `line`, because the feature page exists", e.id)));
        problems.extend(unaccounted(&page, &lines).into_iter().map(|item| format!("scope {name}: no entry point accounts for the page item \"{item}\"")));
    }
    if problems.is_empty() {
        Ok(mapped)
    } else {
        Err(problems)
    }
}

#[derive(Clone, Copy)]
pub(crate) enum History {
    AsShown,
    AsCommitted,
}

impl History {
    fn env(self) -> &'static [(&'static str, &'static str)] {
        match self {
            History::AsShown => &[],
            History::AsCommitted => &[("GIT_NO_REPLACE_OBJECTS", "1"), ("GIT_GRAFT_FILE", "/dev/null")],
        }
    }
}

pub(crate) fn git(dir: &Path, history: History, args: &[&str]) -> Option<Vec<u8>> {
    let out = crate::verbs::worktree::git_in(dir).args(args).envs(history.env().iter().copied()).stdin(Stdio::null()).output().ok()?;
    out.status.success().then_some(out.stdout)
}

pub(super) fn git_code(dir: &Path, history: History, args: &[&str]) -> Option<i32> {
    let mut command = crate::verbs::worktree::git_in(dir);
    command.args(args).envs(history.env().iter().copied()).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().ok()?.code()
}

pub(super) fn exists_at(project: &Path, base: &str, path: &str) -> bool {
    !crate::verbs::verify::absent_at(project, base, path)
}

pub(super) fn contained(project: &Path, base: &str, candidate: &str) -> bool {
    git(project, History::AsCommitted, &["merge-base", "--is-ancestor", candidate, base]).is_some()
}

pub(crate) fn changed_files(project: &Path, base: &str, candidate: &str) -> Option<Vec<String>> {
    let candidate = super::runner::rev_parse(project, &format!("{candidate}^{{commit}}"))?;
    let mut changed = BTreeSet::new();
    for history in [History::AsShown, History::AsCommitted] {
        let forks = git(project, history, &["merge-base", "--all", base, &candidate])?;
        for fork in String::from_utf8_lossy(&forks).split_whitespace() {
            if fork == candidate {
                return None;
            }
            let out = git(project, history, &["diff", "--name-only", "--no-renames", "--relative", "--ignore-submodules=none", "-z", fork, &candidate, "--"])?;
            changed.extend(out.split(|b| *b == 0).filter(|p| !p.is_empty()).map(|p| String::from_utf8_lossy(p).into_owned()));
        }
    }
    Some(changed.into_iter().collect())
}

fn within(path: &str, folder: &str) -> bool {
    path.strip_prefix(folder).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

pub(super) fn planned(scope: &[Item], path: &str) -> bool {
    scope.iter().any(|item| item.paths().iter().any(|glob| glob.matches(path)))
}

pub(super) fn unplanned(changed: &[String], scope: &[Item], harness: &[String]) -> Vec<String> {
    changed
        .iter()
        .filter(|path| !path.starts_with(".bee/") || path.starts_with(".bee/verify/"))
        .filter(|path| !harness.iter().any(|folder| within(path, folder)))
        .filter(|path| !planned(scope, path))
        .cloned()
        .collect()
}

fn keyed<'a>(v: &'a Value, list_key: &str, id: &str) -> BTreeMap<&'a str, &'a Value> {
    list(v, list_key).iter().filter_map(|row| Some((row.get(id)?.as_str()?.trim(), row))).collect()
}

fn same_but(old: &Value, new: &Value, except: &str) -> bool {
    let strip = |v: &Value| {
        let mut map: Map<String, Value> = v.as_object().cloned().unwrap_or_default();
        map.remove(except);
        map
    };
    strip(old) == strip(new)
}

fn criteria_only_add(old: &Value, new: &Value) -> bool {
    let (old, new) = (keyed(old, "criteria", "criterion_id"), keyed(new, "criteria", "criterion_id"));
    old.iter().all(|(id, was)| new.get(id).is_some_and(|is| same_but(was, is, "cases") && words(was, "cases").is_subset(&words(is, "cases"))))
        && new.iter().all(|(id, is)| old.contains_key(id) || !words(is, "cases").is_empty())
}

fn journeys_only_add(old_plan: &Value, new_plan: &Value) -> bool {
    let old_criteria = keyed(old_plan, "criteria", "criterion_id");
    let (old, new) = (keyed(old_plan, "journeys", "id"), keyed(new_plan, "journeys", "id"));
    old.iter().all(|(id, was)| {
        new.get(id).is_some_and(|is| {
            let (before, after) = (words(was, "covers"), words(is, "covers"));
            same_but(was, is, "covers") && before.is_subset(&after) && after.difference(&before).all(|name| !old_criteria.contains_key(name))
        })
    })
}

fn entry_only_adds(was: &Value, is: &Value) -> bool {
    if was == is {
        return true;
    }
    let strip = |v: &Value| {
        let mut map: Map<String, Value> = v.as_object().cloned().unwrap_or_default();
        map.remove("cases");
        map.remove("out_of_scope");
        map
    };
    present(was, "out_of_scope") && present(is, "cases") && strip(was) == strip(is)
}

fn scope_only_adds(old: &Value, new: &Value) -> bool {
    let (old_items, new_items) = (list(old, "scope"), list(new, "scope"));
    let (old_features, new_features) = (keyed(old, "scope", "feature"), keyed(new, "scope", "feature"));
    let no_effect = |items: &[Value]| items.iter().filter(|i| !present(i, "feature")).map(Value::to_string).collect::<BTreeSet<_>>();
    no_effect(old_items) == no_effect(new_items)
        && old_features.iter().all(|(name, was)| {
            new_features.get(name).is_some_and(|is| {
                let (before, after) = (keyed(was, "entry_points", "id"), keyed(is, "entry_points", "id"));
                same_but(was, is, "entry_points")
                    && before.iter().all(|(id, entry)| after.get(id).is_some_and(|now| entry_only_adds(entry, now)))
                    && after.iter().all(|(id, entry)| before.contains_key(id) || present(entry, "cases"))
            })
        })
}

fn harness_only_adds(old: &[String], new: &[String], old_files: &[HarnessFile], new_files: &[HarnessFile], scope: &[Item], at_base: impl Fn(&str) -> bool) -> bool {
    old.iter().all(|path| new.contains(path))
        && new.iter().filter(|path| !old.contains(path)).all(|path| !old.iter().any(|was| within(path, was) || within(was, path)))
        && old_files.iter().all(|file| new_files.contains(file))
        && new_files
            .iter()
            .filter(|file| !old_files.iter().any(|was| was.path == file.path))
            .all(|file| !old.iter().any(|was| within(&file.path, was)) && !at_base(&file.path) && !planned(scope, &file.path))
}

pub(super) struct Side<'a> {
    pub plan: &'a Value,
    pub harness: &'a [String],
    pub files: &'a [HarnessFile],
}

pub(super) fn only_adds(old: Side, new: Side, scope: &[Item], at_base: impl Fn(&str) -> bool) -> bool {
    let keys = |v: &Value| v.as_object().into_iter().flatten().map(|(k, _)| k.clone()).collect::<BTreeSet<_>>();
    let same_rest = keys(old.plan)
        .union(&keys(new.plan))
        .filter(|k| !matches!(k.as_str(), "criteria" | "journeys" | "harness" | "scope"))
        .all(|k| old.plan.get(k) == new.plan.get(k));
    same_rest
        && criteria_only_add(old.plan, new.plan)
        && journeys_only_add(old.plan, new.plan)
        && scope_only_adds(old.plan, new.plan)
        && harness_only_adds(old.harness, new.harness, old.files, new.files, scope, at_base)
}
