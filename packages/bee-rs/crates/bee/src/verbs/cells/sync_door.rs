// sync_door — the cap-time sync door (D3, D4)
//
// Refuses a cap that skips an owned skill, an applied_at target, or whose
// affects_skills prediction mismatches touched skills/** files.

#![allow(unused_imports)]

use super::*;
use crate::verbs::worktree::run_git;
use crate::verbs::knowledge::{
    anchor_covers, bee_of, commit_words, grade_bundle, load_areas, load_ownership, matches_owned, str_field, words_under, AreaOwnership, RuleHome, Words, ORPHAN, SUSPECT,
};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;

pub(crate) fn sync_refusal(
    root: &Path,
    history_root: &Path,
    cell: &Map<String, Value>,
    touched: &[String],
) -> Option<String> {
    let ownership = load_ownership(root);
    let id = cell.get("id").and_then(Value::as_str).unwrap_or("(unknown id)");

    // (a) ownership: for every area whose owns.code matches a touched path and whose owns.skills
    // is non-empty, at least one owns.skills path must be touched.
    let mut area_keys: Vec<&String> = ownership.areas.keys().collect();
    area_keys.sort();
    for area_name in area_keys {
        let area = &ownership.areas[area_name];
        if area.skills.is_empty() {
            continue;
        }
        let code_touched = touched.iter().any(|t| matches_owned(&area.code, t));
        if code_touched {
            let skill_touched = touched.iter().any(|t| matches_owned(&area.skills, t));
            if !skill_touched {
                return Some(format!(
                    "capCell: SYNC_DOOR — cell \"{id}\" touches code owned by area \"{}\", but touches none of its owned skills: {}. FIX: update at least one of the area's owned skills, or pass --sync-ack \"<reason>\" to cap anyway (the reason is recorded on trace.sync_ack and trace.deviations).",
                    area.area,
                    area.skills.join(", ")
                ));
            }
        }
    }

    // (b) applied_at: for every rule whose home is touched, every applied_at file must be touched.
    let mut rules: Vec<&RuleHome> = ownership.rules.iter().collect();
    rules.sort_by_key(|r| (&r.rule, &r.home));
    for rule in rules {
        let home_norm = normalize_cell_path(&rule.home);
        let home_touched = touched.iter().any(|t| normalize_cell_path(t) == home_norm);
        if home_touched {
            let mut untouched: Vec<String> = Vec::new();
            for app in &rule.applied_at {
                let app_norm = normalize_cell_path(app);
                let is_touched = touched.iter().any(|t| {
                    let t_norm = normalize_cell_path(t);
                    t_norm == app_norm || matches_owned(std::slice::from_ref(app), t)
                });
                if !is_touched {
                    untouched.push(app.to_string());
                }
            }
            if !untouched.is_empty() {
                return Some(format!(
                    "capCell: SYNC_DOOR — cell \"{id}\" touches rule home \"{}\" (rule \"{}\"), but does not touch all applied_at files. Missing: {}. FIX: update the missing applied_at files, or pass --sync-ack \"<reason>\" to cap anyway (the reason is recorded on trace.sync_ack and trace.deviations).",
                    rule.home,
                    rule.rule,
                    untouched.join(", ")
                ));
            }
        }
    }

    // (c) prediction: cell's affects_skills must equal the set of touched skills/** paths as a set.
    // Legacy cells (no affects_skills key) skip this check.
    if let Some(affects_skills_val) = cell.get("affects_skills") {
        let predicted: BTreeSet<String> = match affects_skills_val {
            Value::Array(arr) => arr
                .iter()
                .filter_map(Value::as_str)
                .map(normalize_cell_path)
                .filter(|s| !s.is_empty())
                .collect(),
            _ => BTreeSet::new(),
        };
        let touched_skills: BTreeSet<String> = touched
            .iter()
            .map(|s| normalize_cell_path(s))
            .filter(|p| path_under_root(p, "skills"))
            .collect();
        if predicted != touched_skills {
            let unpredicted: Vec<String> = touched_skills.difference(&predicted).cloned().collect();
            // The comparison is unchanged; only the WORDING is. A prediction
            // written as a bare skill name can never match a touched path, so
            // name it as the input error it is and print the path that would
            // have matched (belt and braces for cells written before `cells
            // add` began refusing the format).
            let unfulfilled: Vec<String> = predicted
                .difference(&touched_skills)
                .map(|p| match bare_skill_name_path(root, p) {
                    Some(path) => format!("{p} (a bare skill name, not a path — use \"{path}\")"),
                    None => p.clone(),
                })
                .collect();
            let mut diffs = Vec::new();
            if !unpredicted.is_empty() {
                diffs.push(format!("touched but unpredicted: {}", unpredicted.join(", ")));
            }
            if !unfulfilled.is_empty() {
                diffs.push(format!("predicted but untouched: {}", unfulfilled.join(", ")));
            }
            return Some(format!(
                "capCell: SYNC_DOOR — cell \"{id}\" affects_skills prediction does not match touched skills/** paths. Difference: {}. FIX: update affects_skills with `bee cells update --id {id} --stdin` (or touch the predicted skills), or pass --sync-ack \"<reason>\" to cap anyway (the reason is recorded on trace.sync_ack and trace.deviations).",
                diffs.join("; ")
            ));
        }
    }

    freshness_refusal(history_root, id, touched)
}

fn freshness_refusal(history_root: &Path, id: &str, touched: &[String]) -> Option<String> {
    let concepts = load_areas(&history_root.join("docs").join("knowledge"))?;
    let touched_norm: BTreeSet<String> = touched.iter().map(|t| normalize_cell_path(t)).collect();
    let covers = |bee: &Map<String, Value>| {
        bee.get("anchors").and_then(Value::as_array).is_some_and(|anchors| {
            anchors.iter().filter_map(Value::as_str).any(|a| touched_norm.iter().any(|t| anchor_covers(a.trim(), t)))
        })
    };
    let bees: Vec<(String, Map<String, Value>)> = concepts
        .iter()
        .map(|c| (c.rel.clone(), bee_of(&c.data)))
        .filter(|(rel, bee)| !touched_norm.contains(&format!("docs/knowledge/{rel}")) && covers(bee))
        .collect();
    let refs: Vec<(&str, &Map<String, Value>)> = bees.iter().map(|(rel, bee)| (rel.as_str(), bee)).collect();
    let graded = grade_bundle(history_root, &refs);
    let anchored: BTreeSet<String> = touched_norm
        .iter()
        .filter(|t| {
            bees.iter()
                .filter_map(|(_, bee)| bee.get("anchors").and_then(Value::as_array))
                .flatten()
                .filter_map(Value::as_str)
                .any(|a| anchor_covers(a.trim(), t))
        })
        .cloned()
        .collect();
    let own_commits: BTreeSet<String> = cell_commits(history_root, id).unwrap_or_default().into_iter().collect();
    let mut cell_words = Words::new();
    for (file, set) in commit_words(history_root, &run_git, &own_commits, &anchored).into_values().flatten() {
        cell_words.entry(file).or_default().extend(set);
    }

    let mut paths: BTreeSet<String> = BTreeSet::new();
    let mut named: Vec<String> = Vec::new();
    let mut remedies: Vec<String> = Vec::new();
    let mut orphan_remedy = false;
    for (rel, bee) in &bees {
        let concept_path = format!("docs/knowledge/{rel}");
        let Some(grade) = graded.get(rel) else { continue };
        if grade.grade == ORPHAN {
            paths.extend(touched_norm.iter().filter(|t| grade.anchors.iter().any(|a| anchor_covers(a, t))).cloned());
            named.push(format!("{concept_path} (orphan)"));
            orphan_remedy = true;
            continue;
        }
        if grade.grade != SUSPECT {
            continue;
        }
        let mut names: BTreeSet<&str> = BTreeSet::new();
        for changed in &grade.changed {
            for file in touched_norm.iter().filter(|t| anchor_covers(&changed.anchor, t)) {
                let Some(words) = words_under(&cell_words, file) else { continue };
                let hit: Vec<&str> =
                    changed.names.iter().map(String::as_str).filter(|n| words.contains(n)).collect();
                if !hit.is_empty() {
                    paths.insert(file.clone());
                    names.extend(hit);
                }
            }
        }
        if names.is_empty() {
            continue;
        }
        named.push(format!("{concept_path} ({SUSPECT}: {})", names.into_iter().collect::<Vec<_>>().join(", ")));
        let confirm = match str_field(bee, "id") {
            Some(bee_id) => format!("--id {bee_id}"),
            None => format!("--path {concept_path}"),
        };
        remedies.push(format!("bee knowledge confirm {confirm}"));
    }
    if named.is_empty() {
        return None;
    }
    let mut fixes: Vec<String> = Vec::new();
    if !remedies.is_empty() {
        fixes.push(format!(
            "check these names against the page, then run {}, add the concept file to the cell's files and reservation and commit it with the cell",
            remedies.join("; ")
        ));
    }
    if orphan_remedy {
        fixes.push("for orphan, fix the concept's bee.anchors".to_string());
    }
    Some(format!(
        "capCell: SYNC_DOOR — cell \"{id}\" touches {} anchored by knowledge concept(s): {}. FIX: {}; or pass --sync-ack \"<reason>\" to cap anyway (the reason is recorded on trace.sync_ack and trace.deviations).",
        paths.into_iter().collect::<Vec<_>>().join(", "),
        named.join(", "),
        fixes.join("; ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::verbs::test_inputs::tests::{git, repo, write};

    fn commit(root: &Path, cell: &str, path: &str, text: &str) {
        write(root, path, text);
        git(root, &["add", path]);
        git(root, &["commit", "-qm", &format!("work\n\ncell: {cell}")]);
    }

    #[test]
    fn sync_door_own_words_come_from_the_commits_of_the_cell() {
        let dir = repo(&[("a.rs", "fn old_limit() {}\n"), ("b.rs", "one\n")]);
        let root = dir.path();
        let verified = git(root, &["rev-parse", "HEAD"]);
        write(
            root,
            "docs/knowledge/areas/x/page.md",
            &format!("---\ntype: Concept\ntitle: Page\ndescription: d\nbee:\n  id: x-page\n  anchors: [a.rs]\n  verified_commit: {verified}\n---\n\nThe cap reads `old_limit`.\n"),
        );
        git(root, &["add", "docs"]);
        git(root, &["commit", "-qm", "page"]);
        commit(root, "c-1", "a.rs", "fn new_limit() {}\n");
        commit(root, "c-2", "b.rs", "two\n");

        let refused = freshness_refusal(root, "c-1", &["a.rs".to_string()]).unwrap();
        assert!(refused.contains("docs/knowledge/areas/x/page.md (suspect: old_limit)"), "{refused}");

        commit(root, "c-3", "a.rs", "fn new_limit() {}\nfn other() {}\n");
        assert_eq!(freshness_refusal(root, "c-3", &["a.rs".to_string()]), None);
        assert_eq!(freshness_refusal(root, "c-4", &["a.rs".to_string()]), None);
    }
}
