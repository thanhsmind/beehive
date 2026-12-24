use crate::hooks::write_guard::{glob_match, glob_tokens};
use crate::verbs::worktree::run_git;
use serde_json::{Map, Value};
use std::collections::BTreeSet;
use std::path::Path;

const CONFIG_PATH: &str = ".bee/config.json";

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Selection {
    Nothing,
    Affected { commands: Vec<String> },
    Full { reason: String },
}

#[derive(Debug)]
pub(crate) struct Change {
    pub(crate) base: String,
    pub(crate) files: Vec<String>,
}

struct ImpactMap {
    always: Vec<String>,
    shared: Vec<String>,
    rules: Vec<Rule>,
}

struct Rule {
    paths: Vec<String>,
    commands: Vec<String>,
}

pub(crate) fn select(config: &Map<String, Value>, declared: &[String], files: &[String]) -> Selection {
    if declared.is_empty() {
        return Selection::Nothing;
    }
    let map = match parse_map(config.get("test_impact")) {
        Ok(Some(map)) => map,
        Ok(None) => return full("the project has no test_impact map".to_string()),
        Err(cause) => return full(format!("test_impact is malformed: {cause}")),
    };
    if let Some(file) = files.iter().find(|f| *f == CONFIG_PATH || matches_any(&map.shared, f)) {
        return full(format!("a shared path changed: {file}"));
    }
    let mut hit = vec![false; map.rules.len()];
    let mut unmapped: Vec<&str> = Vec::new();
    for file in files {
        let mut mapped = false;
        for (rule, hit) in map.rules.iter().zip(hit.iter_mut()) {
            if matches_any(&rule.paths, file) {
                *hit = true;
                mapped = true;
            }
        }
        if !mapped && is_code_path(file) {
            unmapped.push(file);
        }
    }
    if !unmapped.is_empty() {
        return full(format!("no test_impact rule matches: {}", unmapped.join(", ")));
    }
    if !hit.contains(&true) {
        return Selection::Nothing;
    }
    let matched = map.rules.iter().zip(hit).filter(|(_, hit)| *hit).flat_map(|(rule, _)| &rule.commands);
    let mut commands: Vec<String> = Vec::new();
    for command in map.always.iter().chain(matched) {
        if !commands.contains(command) {
            commands.push(command.clone());
        }
    }
    Selection::Affected { commands }
}

fn full(reason: String) -> Selection {
    Selection::Full { reason }
}

pub(crate) fn is_code_path(path: &str) -> bool {
    !(path.starts_with(".bee/") || path.starts_with("docs/") || path.ends_with(".md"))
}

fn matches_any(globs: &[String], path: &str) -> bool {
    let input: Vec<char> = path.chars().collect();
    globs.iter().any(|g| glob_match(&glob_tokens(g), &input))
}

fn parse_map(raw: Option<&Value>) -> Result<Option<ImpactMap>, String> {
    let raw = match raw {
        None | Some(Value::Null) => return Ok(None),
        Some(raw) => raw,
    };
    let map = object_with_keys(raw, "test_impact", &["always", "shared", "rules"])?;
    let rules = match map.get("rules") {
        None => Vec::new(),
        Some(Value::Array(rows)) => rows
            .iter()
            .enumerate()
            .map(|(i, row)| parse_rule(row, &format!("rules[{i}]")))
            .collect::<Result<_, _>>()?,
        Some(_) => return Err("rules is not an array".to_string()),
    };
    Ok(Some(ImpactMap {
        always: strings(map, "always", "always")?,
        shared: strings(map, "shared", "shared")?,
        rules,
    }))
}

fn parse_rule(raw: &Value, name: &str) -> Result<Rule, String> {
    let rule = object_with_keys(raw, name, &["paths", "commands"])?;
    let paths = strings(rule, "paths", &format!("{name}.paths"))?;
    let commands = strings(rule, "commands", &format!("{name}.commands"))?;
    if paths.is_empty() {
        return Err(format!("{name} has no paths"));
    }
    if commands.is_empty() {
        return Err(format!("{name} has no commands"));
    }
    Ok(Rule { paths, commands })
}

fn object_with_keys<'a>(raw: &'a Value, name: &str, keys: &[&str]) -> Result<&'a Map<String, Value>, String> {
    let map = raw.as_object().ok_or_else(|| format!("{name} is not an object"))?;
    match map.keys().find(|k| !k.starts_with('_') && !keys.contains(&k.as_str())) {
        Some(unknown) => Err(format!("{name} has the unknown key \"{unknown}\"")),
        None => Ok(map),
    }
}

fn strings(map: &Map<String, Value>, key: &str, name: &str) -> Result<Vec<String>, String> {
    let Some(raw) = map.get(key) else { return Ok(Vec::new()) };
    raw.as_array()
        .and_then(|items| {
            items
                .iter()
                .map(|v| v.as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string))
                .collect()
        })
        .ok_or_else(|| format!("{name} is not an array of non-empty strings"))
}

pub(crate) fn changed_files(root: &Path, base_ref: &str, committed: bool) -> Result<Change, String> {
    if base_ref.starts_with('-') {
        return Err(format!("\"{base_ref}\" is not a ref"));
    }
    let base = git_stdout(root, &["merge-base", base_ref, "HEAD"])?.trim().to_string();
    let diff = ["diff", "--name-only", "--no-renames", "--no-relative", "-z"];
    let mut listings = vec![git_stdout(root, &[&diff[..], &[&base, "HEAD", "--"]].concat())?];
    if !committed {
        listings.push(git_stdout(root, &[&diff[..], &["HEAD", "--"]].concat())?);
        listings.push(git_stdout(
            root,
            &["ls-files", "--others", "--exclude-standard", "--full-name", "-z", "--", ":/"],
        )?);
    }
    let files: BTreeSet<&str> = listings.iter().flat_map(|l| l.split('\0')).filter(|p| !p.is_empty()).collect();
    Ok(Change { base, files: files.into_iter().map(str::to_string).collect() })
}

fn git_stdout(root: &Path, args: &[&str]) -> Result<String, String> {
    let out = run_git(root, args);
    if out.status != Some(0) {
        return Err(format!("git {} failed: {}", args.join(" "), out.fail_text()));
    }
    Ok(out.stdout.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn pick(files: &[&str]) -> Selection {
        let config = json!({"test_impact": {
            "always": ["lint"],
            "rules": [
                {"paths": ["b/**"], "commands": ["test-b"]},
                {"paths": ["a/**"], "commands": ["test-a", "lint"]},
                {"paths": ["c/**"], "commands": ["test-c"]},
            ],
        }});
        let files: Vec<String> = files.iter().map(|f| f.to_string()).collect();
        select(config.as_object().unwrap(), &["suite".to_string()], &files)
    }

    #[test]
    fn mapped_areas_run_always_and_their_commands_in_config_order() {
        let commands = ["lint", "test-b", "test-a"].map(str::to_string).to_vec();
        assert_eq!(pick(&["a/x.rs", "b/y.rs"]), Selection::Affected { commands });
    }

    #[test]
    fn an_unmapped_code_file_runs_the_full_suite_and_is_named() {
        assert_eq!(
            pick(&["a/x.rs", "z/new.rs"]),
            full("no test_impact rule matches: z/new.rs".to_string())
        );
    }

    #[test]
    fn unmapped_records_and_documents_select_nothing() {
        assert_eq!(pick(&["docs/x.txt", "README.md", ".bee/state.json"]), Selection::Nothing);
    }

    #[test]
    fn a_shared_path_or_the_config_wins_over_a_matching_rule() {
        let config = json!({"test_impact": {
            "shared": ["a/shared.rs", "notes/**"],
            "rules": [{"paths": ["a/**", "guide.md", ".bee/config.json"], "commands": ["test-a"]}],
        }});
        let pick = |files: &[&str]| {
            let files: Vec<String> = files.iter().map(|f| f.to_string()).collect();
            select(config.as_object().unwrap(), &["suite".to_string()], &files)
        };
        for file in ["a/shared.rs", "notes/x.md", ".bee/config.json"] {
            assert_eq!(pick(&["a/x.rs", file]), full(format!("a shared path changed: {file}")));
        }
        let mapped = Selection::Affected { commands: vec!["test-a".to_string()] };
        assert_eq!(pick(&["guide.md", "docs/other.md"]), mapped);
    }

    #[test]
    fn a_malformed_map_is_the_full_suite_and_never_an_empty_selection() {
        let files = ["docs/x.md".to_string()];
        for map in [json!("x"), json!({"rules": [{"paths": ["a/**"], "commands": []}]}), json!({"always": [1]})] {
            let config = json!({"test_impact": map});
            let got = select(config.as_object().unwrap(), &["suite".to_string()], &files);
            assert!(matches!(&got, Selection::Full { reason } if reason.contains("malformed")), "{map}: {got:?}");
        }
    }
}
