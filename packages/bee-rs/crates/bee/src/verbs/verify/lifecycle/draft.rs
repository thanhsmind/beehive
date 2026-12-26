use super::super::map::{any_match, Behavior as Mapped, Block, Body, Entry};
use super::super::packages::Graph;
use super::super::plan::Pages;
use super::proposal::{self, Behavior, CellRef, Proposal, Slug};
use super::symbols::{self, Text};
use crate::verbs::test_impact::is_code_path;
use crate::verbs::verdict::{git, History};
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const ENTRY_FILES: usize = 3;
const SMALL_WORDS: [&str; 6] = ["the", "and", "for", "with", "from", "into"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Rule {
    Named,
    DirectFiles,
    DependencyTitle,
    NewPage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    Code,
    Test,
    Docs,
}

pub(crate) struct CellFacts {
    pub(crate) cell: CellRef,
    pub(crate) role: Role,
    pub(crate) approved: bool,
    pub(crate) cleanup: bool,
    pub(crate) title: String,
    pub(crate) files: Vec<String>,
    pub(crate) truths: Vec<String>,
    pub(crate) text: String,
    pub(crate) map: Option<Proposal>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct Draft {
    pub(crate) page: String,
    pub(crate) rule: Rule,
    pub(crate) new_page: bool,
    pub(crate) title: String,
    pub(crate) proposal: Proposal,
    #[serde(skip)]
    pub(crate) cell: CellRef,
}

fn texts(value: &Value) -> Vec<String> {
    value.as_array().into_iter().flatten().filter_map(|v| v.as_str()).map(str::trim).filter(|t| !t.is_empty()).map(str::to_string).collect()
}

pub(crate) fn facts(cell: &Value) -> Result<CellFacts, String> {
    let text = |key: &str| cell[key].as_str().unwrap_or("").trim().to_string();
    let (feature, id, title) = (text("feature"), text("id"), text("title"));
    if id.is_empty() {
        return Err("the cell has no id".to_string());
    }
    let role = match cell["role"].as_str() {
        Some("test") => Role::Test,
        Some("docs") => Role::Docs,
        _ => Role::Code,
    };
    let map = match &cell["map"] {
        Value::Null => None,
        map => Some(proposal::parse(map)?),
    };
    let truths = texts(&cell["must_haves"]["truths"]);
    let words = format!("{title} {} {}", text("action"), truths.join(" "));
    Ok(CellFacts {
        cleanup: cell["behavior_change"] == false && map.is_none(),
        approved: matches!(cell["status"].as_str(), Some("claimed" | "capped")),
        cell: CellRef { feature, id },
        role,
        title,
        files: texts(&cell["files"]),
        truths,
        text: words,
        map,
    })
}

fn words(text: &str) -> BTreeSet<String> {
    text.split(|c: char| !c.is_alphanumeric()).map(str::to_lowercase).filter(|w| w.chars().count() >= 3 && !SMALL_WORDS.contains(&w.as_str())).collect()
}

fn block_of(pages: &Pages, name: &str) -> Option<Block> {
    match &pages.get(name)?.body {
        Body::Block(block) => Some(block.clone()),
        Body::NoData | Body::Invalid(_) => None,
    }
}

pub(crate) fn matched(block: &Block, path: &str) -> bool {
    any_match(&block.paths, path) || block.behaviors.iter().any(|b: &Mapped| any_match(&b.paths, path))
}

fn packages_of(block: &Block, graph: &Graph) -> BTreeSet<String> {
    block
        .paths
        .iter()
        .chain(block.behaviors.iter().flat_map(|b| &b.paths))
        .filter_map(|pattern| {
            let fixed = pattern.text.split('*').next().unwrap_or("");
            graph.package_of(&format!("{fixed}x")).map(str::to_string)
        })
        .collect()
}

pub(crate) struct Ground<'a> {
    pub(crate) pages: &'a Pages,
    pub(crate) titles: &'a BTreeMap<String, String>,
    pub(crate) graph: &'a Graph,
}

fn page_for(facts: &CellFacts, files: &[String], ground: &Ground) -> Option<(String, Rule)> {
    if let Some(name) = facts.map.as_ref().and_then(|m| m.feature.as_ref()) {
        return Some((name.to_string(), Rule::Named));
    }
    let blocks: Vec<(&String, Block)> = ground.pages.keys().filter_map(|name| Some((name, block_of(ground.pages, name)?))).collect();
    let mut best: Option<(&String, usize)> = None;
    for (name, block) in &blocks {
        let hits = files.iter().filter(|f| matched(block, f)).count();
        if hits > 0 && best.is_none_or(|(_, most)| hits > most) {
            best = Some((name, hits));
        }
    }
    if let Some((name, _)) = best {
        return Some((name.clone(), Rule::DirectFiles));
    }
    let said = words(&facts.text);
    let slug = Slug::from_text(&facts.cell.feature).or_else(|| Slug::from_text(&facts.cell.id))?;
    let mine: BTreeSet<&str> = files.iter().filter_map(|f| ground.graph.package_of(f)).collect();
    let mut near: Option<(&String, (bool, usize))> = None;
    for (name, block) in &blocks {
        let shared = ground.titles.get(*name).map_or(0, |title| words(title).intersection(&said).count());
        if shared == 0 {
            continue;
        }
        let own = packages_of(block, ground.graph);
        let dependency = files.iter().any(|f| any_match(&block.depends_on, f));
        let consumer = || files.iter().filter_map(|f| ground.graph.package_of(f)).any(|needed| own.iter().any(|package| ground.graph.chain(package, needed).is_some()));
        let neighbor = mine.iter().any(|package| own.contains(*package));
        if !(dependency || neighbor || consumer()) {
            continue;
        }
        let rank = (name.as_str() == slug.as_str(), shared);
        if near.is_none_or(|(_, best)| rank > best) {
            near = Some((name, rank));
        }
    }
    if let Some((name, _)) = near {
        return Some((name.clone(), Rule::DependencyTitle));
    }
    let theirs = block_of(ground.pages, slug.as_str()).map(|block| packages_of(&block, ground.graph)).unwrap_or_default();
    if !theirs.is_empty() && !mine.is_empty() && !mine.iter().any(|package| theirs.contains(*package)) {
        let package = mine.iter().next().copied().unwrap_or("");
        let front = package.rsplit('/').next().unwrap_or(package);
        let named = Slug::from_text(&format!("{front}-{slug}"))?;
        return Some((named.to_string(), Rule::NewPage));
    }
    Some((slug.to_string(), Rule::NewPage))
}

fn criteria(facts: &CellFacts, behaviors: &mut [Behavior]) {
    let lines: Vec<&String> = if facts.truths.is_empty() { vec![&facts.title] } else { facts.truths.iter().collect() };
    let alone = behaviors.len() == 1;
    let unnamed: Vec<String> = lines
        .into_iter()
        .enumerate()
        .filter(|(_, line)| !line.is_empty() && !behaviors.iter().any(|b| b.criteria.iter().any(|c| c.contains(line.as_str()))))
        .map(|(n, line)| format!("{}: {line}", facts.cell.key(n + 1)))
        .collect();
    let own = behaviors.first().is_some_and(|b| !b.criteria.is_empty());
    if let Some(first) = behaviors.first_mut()
        && (alone || !own || !unnamed.is_empty())
    {
        first.criteria.extend(unnamed);
    }
}

fn behaviors_of(facts: &CellFacts) -> Option<Vec<Behavior>> {
    let mut behaviors = facts.map.as_ref().map(|m| m.behaviors.clone()).unwrap_or_default();
    if behaviors.is_empty() {
        let id = Slug::from_text(&facts.title).or_else(|| Slug::from_text(&facts.cell.id))?;
        behaviors.push(Behavior::named(id));
    }
    criteria(facts, &mut behaviors);
    Some(behaviors)
}

pub(crate) fn keys(facts: &CellFacts) -> BTreeSet<String> {
    (!facts.cleanup)
        .then(|| behaviors_of(facts))
        .flatten()
        .into_iter()
        .flatten()
        .flat_map(|b| b.criteria)
        .filter_map(|line| line.split_once(':').map(|(key, _)| key.to_string()))
        .filter(|key| facts.cell.owns(key))
        .collect()
}

fn hunks(diff: &str) -> Vec<(usize, usize)> {
    diff.lines()
        .filter_map(|line| {
            let added = line.strip_prefix("@@ ")?.split(' ').find_map(|word| word.strip_prefix('+'))?;
            let (from, count) = added.split_once(',').unwrap_or((added, "1"));
            let (from, count): (usize, usize) = (from.parse().ok()?, count.parse().ok()?);
            Some(if count == 0 { (from, from + 1) } else { (from, from + count - 1) })
        })
        .collect()
}

fn entries_of(root: &Path, id: &str, files: &[String]) -> Vec<Entry> {
    let said = |args: &[&str]| git(root, History::AsShown, args).map(|out| String::from_utf8_lossy(&out).into_owned());
    let trailer = format!("--grep=^cell: {id}$");
    let worked = said(&["log", "-n", "20", "--format=%H", &trailer]).unwrap_or_default();
    let base = worked.lines().next_back().map_or_else(|| "HEAD".to_string(), |oldest| format!("{oldest}^"));
    files
        .iter()
        .filter(|file| is_code_path(file) && !file.contains(['*', '#']) && symbols::within(root, file) && root.join(file).is_file())
        .take(ENTRY_FILES)
        .map(|file| {
            let lines = hunks(&said(&["diff", "-U0", "--no-color", "--no-ext-diff", &base, "--", file]).unwrap_or_default());
            let text = match symbols::read_within(root, file) {
                text @ Text::Read(_) => text,
                Text::Gone | Text::Outside | Text::Unread(_) => Text::Gone,
            };
            Entry { file: file.clone(), symbol: symbols::holder(file, &text, &lines) }
        })
        .collect()
}

pub(crate) fn draft_entries(root: &Path, pages: &Pages, draft: &mut Draft, files: &[String], given: Option<&Proposal>) {
    let present = block_of(pages, &draft.page);
    let mut found = None;
    for behavior in &mut draft.proposal.behaviors {
        let exists = present.as_ref().is_some_and(|block| block.behaviors.iter().any(|b| b.id == behavior.id.as_str()));
        let told = given.is_some_and(|given| given.behaviors.iter().any(|b| b.id == behavior.id && !b.entry_points.is_empty()));
        if !exists && !told && behavior.entry_points.is_empty() {
            behavior.entry_points = found.get_or_insert_with(|| entries_of(root, &draft.cell.id, files)).clone();
        }
    }
}

pub(crate) fn draft(facts: &CellFacts, files: &[String], ground: &Ground) -> Option<Draft> {
    if facts.role != Role::Code || facts.cleanup {
        return None;
    }
    let code: Vec<String> = files.iter().filter(|f| is_code_path(f)).filter(|f| super::super::map::patterns(Some(vec![(*f).clone()])).is_ok()).cloned().collect();
    if code.is_empty() {
        return None;
    }
    let (page, rule) = page_for(facts, &code, ground)?;
    let mut proposal = facts.map.clone().unwrap_or_default();
    proposal.behaviors = behaviors_of(facts)?;
    let present = block_of(ground.pages, &page);
    let unmatched: Vec<String> = code.iter().filter(|f| present.as_ref().is_none_or(|block| !matched(block, f))).cloned().collect();
    match &present {
        None => {
            let more: Vec<String> = unmatched.iter().filter(|f| !proposal.paths.contains(f)).cloned().collect();
            proposal.paths.extend(more);
        }
        Some(block) => {
            for behavior in &mut proposal.behaviors {
                let exists = block.behaviors.iter().any(|b| b.id == behavior.id.as_str());
                let more = match (exists, unmatched.is_empty()) {
                    (false, true) if behavior.paths.is_empty() => code.clone(),
                    _ => unmatched.iter().filter(|f| !behavior.paths.contains(f)).cloned().collect(),
                };
                if exists || behavior.paths.is_empty() {
                    behavior.paths.extend(more);
                }
            }
        }
    }
    let title = proposal.title.clone().or_else(|| ground.titles.get(&page).cloned()).unwrap_or_else(|| facts.cell.feature.replace('-', " "));
    let new_page = present.is_none() && !ground.pages.contains_key(&page);
    Some(Draft { page, rule, new_page, title, proposal, cell: facts.cell.clone() })
}
